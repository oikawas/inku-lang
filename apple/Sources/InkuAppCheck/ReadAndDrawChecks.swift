import Foundation
import InkuCore
import InkuHost
import InkuPersistence
import InkuUI

@MainActor func runReadAndDrawChecks() async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-read-draw-" + UUID().uuidString)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    for composed in [false, true] {
        let provider = ReadAndDrawCheckProvider(composed: composed)
        let app = AppModel(databaseURL: folder.appendingPathComponent("\(composed).sqlite"), transport: provider)
        await app.initialize()
        let model = ProviderModelSettings(id: "fixture")
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid")!, requiresAPIKey: false, models: [model])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:fixture", stage2Model: "fixture:fixture")))
        try? await app.selectSharedDrawingModel("fixture:fixture")
        app.inputMode = "description"; app.descriptionText = "🌙 紫の にほへる妹 [大海人皇子] 人妻ゆゑに"; app.language = "ja"; app.seedText = "42"
        app.catalogMode = "fixed"
        app.descriptionComposition = composed
        guard app.drawRoute == "read_and_draw", app.sketchMode == "on" else { throw CheckFailure.message("read and draw defaults") }
        let request = try app.requestForCurrentInput()
        guard request.descriptionReview == true else { throw CheckFailure.message("Missing route-based review") }
        await app.generate()
        let calls = await provider.actions
        let tags = calls.compactMap { $0["tag"].string }
        let expected = composed ? ["read_description", "compose_description", "write_description_ddl", "review_description_ddl", "choose_colors"] : ["read_description", "write_description_ddl", "review_description_ddl"]
        guard tags == expected else { throw CheckFailure.message("read and draw stages: \(tags); \(calls.last?["payload"]["prompt"]["message"].string ?? ""); \(app.errorText ?? app.status)") }
        let firstMessage = try ExactJSON(data: Data((calls[0]["payload"]["prompt"]["message"].string ?? "").utf8))
        guard firstMessage["source_label"].string == "大海人皇子" else { throw CheckFailure.message("Unicode scalar source label") }
        for call in calls {
            let images = call["_transient_images"].array ?? []
            guard call["tag"].string == "review_description_ddl" ? (images.count == 1 && images[0].string?.hasPrefix("data:image/png;base64,") == true) : images.isEmpty else {
                throw CheckFailure.message("only review receives one PNG")
            }
        }
        let events = try ExactJSON(data: Data((await app.outputSnapshot()).events.utf8)).array ?? []
        guard events.contains(where: { $0["tag"].string == "visible_ddl_ready" && $0["payload"]["reason"].string == "description_ddl" }) else { throw CheckFailure.message("description commit reason missing") }
        guard let work = app.selectedWork else { throw CheckFailure.message("read and draw did not save") }
        let context = try await app.savedConfiguration(workID: work.id)
        guard context.drawRoute == "read_and_draw", let data = context.descriptionDDL,
              try ExactJSON(data: data)["reading_text"].string != nil, work.sketchText != nil else { throw CheckFailure.message("read and draw saved record") }
        let database = try InkuDatabase(url: folder.appendingPathComponent("\(composed).sqlite"))
        let before = try await database.work(id: work.id)
        guard let separator = work.id.lastIndex(of: "_"),
              let ack = try await database.acknowledgement(executionID: String(work.id[..<separator]), effectID: "save-render:" + String(work.id[work.id.index(after: separator)...])) else { throw CheckFailure.message("missing saved performance") }
        let performance = try ExactJSON(data: ack)["performance"]
        let expectedElapsed = composed ? "4" : "3"
        guard performance["host"]["elapsed_read_and_draw_ms"].number == expectedElapsed else { throw CheckFailure.message("read and draw elapsed not saved") }
        if !composed {
            let host = PipelineHost(database: database, transport: provider)
            let axis: ExactJSON = .object(["value": .string("none"), "quote": .string("")])
            let reading: ExactJSON = .object(["reading": .object(["note": .string(""), "brightness": axis,
                "vividness": axis, "warmth": axis, "colors": .array([])]), "dropped_axes": .integer(0),
                "dropped_colors": .integer(0), "reading_text": .string("")])
            // The acknowledgement keeps the v2 record without definition bodies; core derive needs the restored one.
            guard let restored = try await database.performanceContext(workID: work.id) else { throw CheckFailure.message("missing saved performance context") }
            let parentExecution = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
            let parentID = parentExecution + "_0"
            let derivedRequest: ExactJSON = .object(["action": .string("derive"), "parent": .string(try ExactJSON(data: restored).text),
                "changes": .object(["variation_id": .string(parentExecution),
                    "records": .object(["catalog_reading": reading])])])
            let derived = try ExactJSON(data: InkuCore.savedWork(derivedRequest.data))
            guard derived["outcome"].string == "ok", let bytes = derived["bytes"].string else {
                throw CheckFailure.message("catalog reading fixture refused: \(derived["reason"].string ?? "")")
            }
            var source = work
            source.id = parentID
            source.lineageNodeID = UUID().uuidString
            let parentNode = LineageNode(id: source.lineageNodeID!, historyID: parentID, at: source.at)
            let snapshot = Data("{}".utf8)
            let initial = try await database.compareAndSwapExecution(id: parentExecution, expectedRevision: nil, snapshot: snapshot)
            let acknowledgement = ExactJSON.object(["tag": .string("saved_work_committed"), "work_id": .string(parentID),
                "performance": try ExactJSON(data: Data(bytes.utf8))]).data
            _ = try await database.commitEffect(id: parentExecution, expectedRevision: initial.revision, effectID: "save-render:0",
                snapshot: snapshot, acknowledgement: acknowledgement, work: source, node: parentNode)
            let parentContext = try await host.savedAuthoringContext(workID: parentID)
            var retained = request
            retained.authoring = .directDDL(work.ddl ?? "")
            retained.parentWorkID = parentID
            retained.derivationKind = "layout_change"
            retained.retainedDocument = parentContext.document
            retained.retainedAuthority = parentContext.authorityJSON
            retained.configuration = parentContext.configuration
            retained.renderOptions = parentContext.renderOptions
            retained.clipPolicy = parentContext.clipPolicy
            let result = try await host.generate(retained)
            guard let childID = result.savedWorkID else { throw CheckFailure.message("retained child not saved") }
            let child = try await host.savedAuthoringContext(workID: childID)
            guard child.descriptionDDL != nil, child.drawRoute == "read_and_draw",
                  child.catalogReading == parentContext.catalogReading, child.catalogReading != nil else {
                throw CheckFailure.message("retained child lost the reading or catalog record")
            }
        }
        await app.selectWork(work)
        guard app.drawRoute == "read_and_draw", app.descriptionComposition == composed,
              try await database.work(id: work.id) == before else { throw CheckFailure.message("opening changed saved work or route") }
        let comparison = try await app.makeRefinementRequest(work: work, kind: "model_comparison", modelReference: "fixture:fixture")
        guard comparison.descriptionReview == true else { throw CheckFailure.message("Missing comparison review") }
        let batch = try app.requestForCurrentInput(inputMode: "description", source: "", description: "紫の にほへる妹", catalogModeOverride: app.catalogMode, sketchOverride: .on)
        let demo = try app.requestForDemoDescription("紫の にほへる妹", sketchMode: "on")
        guard batch.drawRoute == "read_and_draw", batch.descriptionComposition == composed,
              demo.drawRoute == "read_and_draw", demo.descriptionComposition == composed else { throw CheckFailure.message("batch or demo did not capture drawing conditions") }
        app.selectDrawRoute("stages")
        let nextDemo = try app.makeDemoRequest(template: demo, description: "次の作品", randomizeSeed: false)
        guard nextDemo.drawRoute == "read_and_draw", nextDemo.descriptionComposition == composed else { throw CheckFailure.message("demo template did not retain drawing conditions") }
        let stages = try app.requestForCurrentInput(parentWorkID: nil)
        guard stages.drawRoute == nil, stages.descriptionComposition == nil, stages.descriptionReview == nil else { throw CheckFailure.message("legacy stages gained route settings") }
        if composed { try await checkCompositionForm(app: app, work: work, provider: provider, database: database) }
    }
    try await checkProcessWords(folder: folder)
    try await checkLegacyBatchNotation(folder: folder.appendingPathComponent("legacy-batch"))
    print("Read and draw: 3/5 fake calls without model-purpose fields, review PNG, saved reading and route, reopening; no provider calls.")
}

/// Reopen a pre-A20 journal with one pending request and a current preference of words.
@MainActor private func checkLegacyBatchNotation(folder: URL) async throws {
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let url = folder.appendingPathComponent("works.sqlite")
    let app = AppModel(databaseURL: url, transport: ReadAndDrawCheckProvider(composed: false))
    await app.initialize()
    let service = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid")!,
        requiresAPIKey: false, models: [.init(id: "writer")])
    try await app.updateHostSettings(HostSettings(providers: [service],
        models: .init(stage1Model: "fixture:writer", stage2Model: "fixture:writer")))
    app.activeDrawTab = "batch_text"
    try await app.selectSharedDrawingModel("fixture:writer")
    app.drawRoute = "read_and_draw"
    app.catalogMode = "fixed"
    app.descriptionComposition = false
    app.sketchMode = "on"
    let batch = AutomationModel()
    await batch.connect(app: app)
    batch.batchText = "紫の にほへる妹"
    await batch.startBatch(app: app)
    let header = folder.appendingPathComponent("batch-journal.json")
    var journal = try ExactJSON(data: Data(contentsOf: header))
    guard let id = journal["id"].string, let request = batch.rows.first?.request,
          batch.observedWork?.positionNotation == "words",
          var writer = try ExactJSON(data: request.configuration)["description_ddl"].object else {
        throw CheckFailure.message("Missing initial batch notation")
    }
    writer.removeValue(forKey: "placement")
    var config = try ExactJSON(data: request.configuration)
    config["description_ddl"] = .object(writer)
    journal["baseRequest"]["configuration"] = .string(config.data.base64EncodedString())
    try journal.data.write(to: header, options: .atomic)
    let row = folder.appendingPathComponent("batch-journal-v2-\(id)/row-0.json")
    try Data(#"{"state":"waiting","attempts":0}"#.utf8).write(to: row, options: .atomic)
    let reopened = AutomationModel()
    await reopened.connect(app: app)
    await reopened.resumeBatch(app: app)
    let database = try InkuDatabase(url: url)
    guard let saved = reopened.observedWork, saved.id != batch.observedWork?.id,
          try await database.work(id: saved.id)?.positionNotation == "numbers" else {
        throw CheckFailure.message("Resumed batch did not record coordinates only")
    }
    print("Legacy batch resumed and saved with explicit numbers.")
}

/// P9 (2026-12-06): the process words go to the writer of a new work from the tab's default and are recorded as they
/// took effect; opening a work keeps the tab's default; a description edit carries its parent's record.
@MainActor private func checkProcessWords(folder: URL) async throws {
    let provider = ReadAndDrawCheckProvider(composed: false)
    let app = AppModel(databaseURL: folder.appendingPathComponent("kotei.sqlite"), transport: provider)
    await app.initialize()
    let model = ProviderModelSettings(id: "fixture")
    let service = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid")!, requiresAPIKey: false, models: [model])
    try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:fixture", stage2Model: "fixture:fixture")))
    try? await app.selectSharedDrawingModel("fixture:fixture")
    var defaults = app.drawDefaults
    // Keep catalog selection out of this writer-only fixture.
    defaults["describe"]?.catalog.mode = "fixed"
    defaults["describe"]?.placement = "words"
    // The fixture answers the uncomposed writer, so composition is off here.
    defaults["describe"]?.kotei = "on"; defaults["describe"]?.composition = "off"; defaults["describe"]?.route = "read_and_draw"
    try app.saveDrawDefaults(defaults)
    app.activeDrawTab = "describe"; app.newWork()
    app.inputMode = "description"; app.descriptionText = "紫の にほへる妹"; app.language = "ja"; app.seedText = "42"
    let request = try app.requestForCurrentInput()
    guard app.drawRoute == "read_and_draw", request.kotei == true,
          try ExactJSON(data: request.configuration)["description_ddl"]["kotei"].bool == true else {
        throw CheckFailure.message("process words: a new work did not take the tab's on")
    }
    await app.generate()
    guard app.errorText == nil, let parent = app.selectedWork, parent.koteiRequested == "1" else {
        throw CheckFailure.message("process words: the new work did not record on: \(app.errorText ?? app.status)")
    }
    guard parent.positionNotation == "words" else { throw CheckFailure.message("Parent notation: \(parent.positionNotation ?? "-"), request \(try request.savedPositionNotation())") }
    defaults["describe"]?.placement = "numbers"
    defaults["describe"]?.kotei = "off"
    try app.saveDrawDefaults(defaults)
    await app.selectWork(parent)
    let next = try app.requestForCurrentInput(parentWorkID: nil)
    guard next.kotei == nil, try ExactJSON(data: next.configuration)["description_ddl"]["kotei"].bool == nil else {
        throw CheckFailure.message("process words: opening a work changed the next new work's")
    }
    let edit = WorkEditModel(work: parent, mode: .description)
    await edit.initialize(app: app)
    edit.draftText = "紫の にほへる妹 人妻ゆゑに"
    guard await edit.draw(app: app), let child = edit.result, child.id != parent.id, child.koteiRequested == "1" else {
        throw CheckFailure.message("process words: a description edit did not carry its parent's on: \(edit.errorText ?? app.errorText ?? app.status)")
    }
    // The input box's 描く on an opened work (`generate` → `requestForCurrentInput` with the parent) records the route,
    // sketch, composition and process words it drew with, as the Server records a child's `host_options`.
    await app.selectWork(parent)
    app.descriptionText = "紫の にほへる妹 人妻ゆゑに 恋ひめやも"
    await app.generate()
    guard app.errorText == nil, let typed = app.selectedWork, typed.id != parent.id, typed.id != child.id else {
        throw CheckFailure.message("process words: the input box did not draw a child: \(app.errorText ?? app.status)")
    }
    let database = try InkuDatabase(url: folder.appendingPathComponent("kotei.sqlite"))
    let pack = folder.appendingPathComponent("notation.inkupack")
    let ids = [parent.id, child.id, typed.id]
    for id in ids { try await database.setAnnotation(id: id, note: "test data") }
    try await database.exportWorkPack(ids: ids, to: pack, host: "macos", appVersion: "test", build: 0)
    let imported = try InkuDatabase(url: folder.appendingPathComponent("notation.sqlite"))
    let context = try await app.savedConfiguration(workID: parent.id)
    let options = try ExactJSON(data: context.renderOptions)
    let render = ExactJSON.object(["canvas_height": options["canvas"]["height"], "clip": try ExactJSON(data: context.clipPolicy)])
    let plan = try await imported.importWorkPack(WorkPackReader(url: pack), renderDefaults: render.data)
    guard Set(plan.workIDs) == Set(ids), let node = parent.lineageNodeID else {
        throw CheckFailure.message("Position notation pack missing parent or child")
    }
    for store in [database, imported] {
        let graph = try await store.lineage(focusNodeID: node)
        let page = try await store.libraryPage()
        for id in ids {
            let expected = id == parent.id ? "words" : "numbers"
            guard try await store.work(id: id)?.positionNotation == expected,
                  graph?.nodes.first(where: { $0.work?.id == id })?.work?.positionNotation == expected,
                  page.items.first(where: { $0.id == id })?.work.positionNotation == expected else {
                throw CheckFailure.message("Position notation missing on work, lineage or page: \(expected)")
            }
        }
    }
    if let path = ProcessInfo.processInfo.environment["INKU_NOTATION_FIXTURE"] {
        try FileManager.default.copyItem(at: pack, to: URL(fileURLWithPath: path))
    }
    print("Position notation: words parent, numbers children, lineage and work pack round trip.")
    guard typed.drawRoute == "read_and_draw", typed.koteiRequested == "1", typed.compositionRequested == "0",
          typed.sketchRequested == parent.sketchRequested else {
        throw CheckFailure.message("process words: the input box's child recorded route \(typed.drawRoute ?? "nil"), "
            + "kotei \(typed.koteiRequested ?? "nil"), composition \(typed.compositionRequested ?? "nil"), "
            + "sketch \(typed.sketchRequested ?? "nil") (parent \(parent.sketchRequested ?? "nil"))")
    }
    app.newWork()
    app.inputMode = "description"; app.descriptionText = "黒い点を散らす"
    await app.generate()
    guard app.errorText == nil, let off = app.selectedWork, off.id != parent.id, off.id != child.id, off.koteiRequested == "0" else {
        throw CheckFailure.message("process words: a new work with the default off did not record off: \(app.errorText ?? app.status)")
    }
}
/// Web `generateCompositionFormCandidates` and `save_composition_form`: a candidate of a decided form is drawn unsaved,
/// with the work's sketch, models, catalog and seed, and saving it keeps that execution as the child (no new drawing).
@MainActor private func checkCompositionForm(app: AppModel, work: SavedWork, provider: ReadAndDrawCheckProvider,
                                             database: InkuDatabase) async throws {
    var defaults = app.drawDefaults
    defaults["describe"]?.placement = "numbers"
    defaults["batch_text"]?.placement = "words"
    try app.saveDrawDefaults(defaults)
    app.activeDrawTab = "batch_text"
    app.drawRoute = "read_and_draw"
    try await app.selectSharedDrawingModel("fixture:fixture")
    let edit = try await app.makeSavedWorkEditRequest(work: work, mode: .description, description: "紫の にほへる妹")
    let sketch = try await app.makeSavedWorkEditRequest(work: work, mode: .sketch, description: "", sketchMode: "off")
    let comparison = try await app.makeRefinementRequest(work: work, kind: "model_comparison", modelReference: "fixture:fixture")
    guard app.drawSelections["batch_text"]?.placement == "words",
          try [edit, sketch, comparison].allSatisfy({
              try ExactJSON(data: $0.configuration)["description_ddl"]["placement"].string == "numbers"
          }) else {
        throw CheckFailure.message("Single-work actions used the batch or parent notation")
    }
    let form = CompositionFormModel(work: work)
    await form.initialize(app: app)
    guard form.contextAvailable, !form.sourceIsLocked, form.currentForm == "one_corner", !form.switchesComposition,
          form.selectedForm == "one_corner" else {
        throw CheckFailure.message("composition form did not open on the work's own form: \(form.errorText ?? "")")
    }
    form.selectedForm = "grid"
    let asked = await provider.actions.count
    let listed = try await database.list().count
    await form.generate(app: app, count: 1)
    let calls = Array(await provider.actions.dropFirst(asked))
    let compose = calls.first { $0["tag"].string == "compose_description" }
    let message = try ExactJSON(data: Data((compose?["payload"]["prompt"]["message"].string ?? "").utf8))
    guard form.candidates.count == 1, form.failures.isEmpty, form.errorText == nil, message["composition_form"].string == "grid",
          try await database.list().count == listed, app.selectedWork?.id == work.id else {
        throw CheckFailure.message("composition form candidate: \(form.failures) \(form.errorText ?? "") \(calls.compactMap { $0["tag"].string })")
    }
    let candidate = form.candidates[0]
    guard candidate.work.positionNotation == "numbers", candidate.work.renderSeed == work.renderSeed, candidate.work.stage1Model == work.stage1Model,
          candidate.work.sketchText == work.sketchText,
          (candidate.work.renderColorCatalogID ?? candidate.work.catalogID) == (work.renderColorCatalogID ?? work.catalogID) else {
        throw CheckFailure.message("composition form candidate lost the work's seed, model, sketch or catalog")
    }
    form.selectCandidate(candidate.id, selected: true)
    let sent = await provider.actions.count
    guard await form.saveSelected(app: app), let child = form.candidates.first?.savedWork,
          await provider.actions.count == sent, try await database.list().count == listed + 1,
          let node = child.lineageNodeID, let edge = try await database.edge(childNodeID: node),
          edge.derivationKind == "composition_form_change", edge.parentNodeID == work.lineageNodeID else {
        throw CheckFailure.message("composition form save drew again or lost its edge: \(form.errorText ?? form.status)")
    }
    let metadata = try ExactJSON(data: Data(edge.metadataJSON.utf8))
    let context = try await app.savedConfiguration(workID: child.id)
    let record = try context.descriptionDDL.map(ExactJSON.init(data:))
    guard child.positionNotation == "numbers", metadata["form_from"].string == "one_corner", metadata["form_to"].string == "grid",
          record?["composition"]["requested_form"].string == "grid", context.drawRoute == "read_and_draw" else {
        throw CheckFailure.message("composition form child record: \(edge.metadataJSON), projection \(child.positionNotation ?? "-"), config \(try ExactJSON(data: context.configuration)["description_ddl"]["placement"].string ?? "-"), route \(context.drawRoute ?? "-"), form \(record?["composition"]["requested_form"].string ?? "-")")
    }
}

actor ReadAndDrawCheckProvider: ProviderTransport {
    let composed: Bool
    private(set) var actions: [ExactJSON] = []
    init(composed: Bool) { self.composed = composed }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action), tag = try value.requiredString("tag")
        captureParityPrompt(value)
        actions.append(value)
        let response: String, result: String
        switch tag {
        case "read_description":
            result = "description_read"
            response = #"{"viewpoint":{"speaker":"我","speaker_quote":"我","eye":"妹の姿を見る。","addressee_quote":"妹","speaker_seen_quote":""},"core":["紫の姿"],"items":[{"kind":"scene","quote":"紫の にほへる妹","image":"紫の円"}],"reading":"紫の姿を読んだ。"}"#
        case "compose_description":
            result = "description_composed"
            // A decided form (the composition-form refinement) is the only one the answer may name.
            let message = try? ExactJSON(data: Data((value["payload"]["prompt"]["message"].string ?? "").utf8))
            let form = message?["composition_form"].string ?? "one_corner"
            response = #"{"thesis":"紫の妹を左上に置く。","form":""# + form + #"","#
                + #""things":[{"thing":1,"what":"妹","role":"focal","kind":"cluster","quote":"妹"},{"thing":2,"what":"紫の影","role":"accent","kind":"cluster","quote":"紫"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"妹を画の中心にする。"}"#
        case "write_description_ddl", "review_description_ddl":
            result = tag == "write_description_ddl" ? "description_ddl_written" : "description_ddl_reviewed"
            response = composed ? #"{"sentences":[{"thing":0,"text":"背景を白で埋める。"},{"thing":1,"text":"画面の横0.381966、縦0.381966の位置に、直径0.3の紫の塗りの円を1個置く。"},{"thing":2,"text":"画面の横0.6、縦0.6の位置に、幅0.2、高さ0.15の青の薄い塗りの三角を1個置く。"}],"figures":[]}"# : #"{"ddl":"赤い円を1個置く。","figures":[]}"#
        case "choose_colors":
            result = "colors_chosen"
            response = #"{"main_law":"C8","laws":{"C8":{"chord":"complement","assignments":[{"layer":1,"color":"yellow"}]}},"reason":"影を黄にする。"}"#
        default: throw HostError("unexpected_fixture_action")
        }
        return ExactJSON.object(["tag": .string(result), "identity": value["identity"], "response": .string(response), "elapsed_ms": .string("1")]).data
    }
}
