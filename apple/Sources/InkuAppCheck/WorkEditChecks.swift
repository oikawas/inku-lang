import Foundation
import InkuHost
import InkuPersistence
import InkuUI
import SQLite3

@MainActor
func runWorkEditChecks(nativeFixtureURL: URL? = nil) async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-work-edit-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let databaseURL = folder.appendingPathComponent("inku.sqlite")
    let transport = WorkEditProvider()
    let app = AppModel(databaseURL: databaseURL, transport: transport)
    await app.initialize()
    app.selectDrawRoute("stages"); app.sketchMode = "off"
    let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                                   models: ["original", "pinned-drawing"].map { ProviderModelSettings(id: $0, purposes: ["llm"]) })
    let settings = HostSettings(providers: [provider], models: ModelSelection(stage1Model: "check:original", stage2Model: "check:original"))
    try await app.updateHostSettings(settings)
    try? await app.selectSharedDrawingModel("check:original")
    app.inputMode = "description"; app.catalogMode = "fixed"
    app.descriptionText = "a red circle in an open field"
    app.sketchMode = "on"
    app.seedText = "42"
    app.wild = true
    await app.generate()
    guard app.errorText == nil, let first = app.selectedWork, first.sketchState == "supplemented" else {
        throw CheckFailure.message("Work-edit parent fixture did not draw: \(app.errorText ?? app.status)")
    }
    let parent = first
    let reopened = AppModel(databaseURL: databaseURL, transport: transport)
    await reopened.initialize()
    reopened.selectDrawRoute("stages"); reopened.sketchMode = "off"
    await reopened.selectWork(parent)
    guard !reopened.sourceLocked else {
        throw CheckFailure.message("Fixture must reopen a description-authoritative saved work without a live editor execution")
    }
    let database = try InkuDatabase(url: databaseURL)
    let sourceContext = try await reopened.savedConfiguration(workID: parent.id)
    let sourceConfiguration = try ExactJSON(data: sourceContext.configuration)
    let sourceOptions = try ExactJSON(data: sourceContext.renderOptions)
    let sourceDocument = try ExactJSON(data: sourceContext.document ?? Data("{}".utf8))
    guard sourceConfiguration["definitions"].array?.count == 7, sourceDocument["macro_locks"].array?.count == 7 else {
        throw CheckFailure.message("Work-edit fixture requires complete bundled plugin locks")
    }
    if let nativeFixtureURL {
        guard nativeFixtureURL.isFileURL, nativeFixtureURL.standardizedFileURL.path.hasPrefix("/private/tmp/") else {
            throw CheckFailure.message("Native work-edit fixture must stay under /private/tmp")
        }
        try FileManager.default.createDirectory(at: nativeFixtureURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        guard await reopened.backup(to: nativeFixtureURL) else { throw CheckFailure.message("Native work-edit fixture backup failed") }
        try JSONEncoder().encode(settings).write(to: nativeFixtureURL.deletingLastPathComponent().appendingPathComponent("providers.json"), options: .atomic)
        print("Native modal fixture: \(nativeFixtureURL.path); description-authoritative parent \(parent.id). Mock provider localhost:1; no real transport/auth.")
    }

    // Failure: a saved work with neither a route record nor description_ddl recorded a nil route in its model_comparison child.
    // The parent's route is cleared in the file (the shape DB v15 leaves for a context without description_ddl).
    var handle: OpaquePointer?
    guard sqlite3_open(databaseURL.path, &handle) == SQLITE_OK,
          sqlite3_exec(handle, "UPDATE history SET draw_route = NULL WHERE id = '\(parent.id)'", nil, nil, nil) == SQLITE_OK else {
        throw CheckFailure.message("Could not clear the draw route of the fixture work")
    }
    sqlite3_close(handle)
    guard let legacy = try await database.work(id: parent.id), legacy.drawRoute == nil,
          try await reopened.savedConfiguration(workID: parent.id).descriptionDDL == nil else {
        throw CheckFailure.message("Legacy-shaped fixture still has a route record or description_ddl")
    }
    let legacyComparison = try await reopened.makeRefinementRequest(work: legacy, kind: "model_comparison")
    guard legacyComparison.drawRoute == "stages", legacyComparison.recordsDrawOptions == true else {
        throw CheckFailure.message("model_comparison request for a work without a route record did not record stages: \(String(describing: legacyComparison.drawRoute))")
    }
    guard sqlite3_open(databaseURL.path, &handle) == SQLITE_OK,
          sqlite3_exec(handle, "UPDATE history SET draw_route = '\(parent.drawRoute ?? "stages")' WHERE id = '\(parent.id)'", nil, nil, nil) == SQLITE_OK else {
        throw CheckFailure.message("Could not restore the draw route of the fixture work")
    }
    sqlite3_close(handle)

    // Reopened edits retain saved drawing settings but use current plugin preferences.
    var next = settings
    next.models.stage1Model = "check:pinned-drawing"
    next.models.stage2Model = "check:pinned-drawing"
    next.plugins = PluginPreferences(disabledPackageIDs: Set(reopened.pluginWords.compactMap(\.packageID)))
    try await reopened.updateHostSettings(next)
    try? await reopened.selectSharedDrawingModel("check:pinned-drawing")
    reopened.canvasID = reopened.canvases.first(where: { $0.id != parent.renderCanvasAspectID })!.id
    reopened.catalogID = reopened.catalogs.first(where: { $0.id != parent.catalogID })!.id
    reopened.seedText = "999"
    reopened.wild = false
    try? await reopened.selectSharedDrawingModel("check:original")
    let windowEdit = WorkEditModel(work: parent, mode: .description)
    let windowSketch = WorkEditModel(work: parent, mode: .sketch)
    let windowForm = CompositionFormModel(work: parent)
    await windowEdit.initialize(app: reopened)
    await windowSketch.initialize(app: reopened)
    await windowForm.initialize(app: reopened)
    guard windowEdit.modelReference == reopened.nextDrawingModelReference,
          windowSketch.modelReference == reopened.nextDrawingModelReference,
          windowForm.modelReference == reopened.nextDrawingModelReference else {
        throw CheckFailure.message("Refinement windows did not initialize from the next drawing model")
    }
    windowEdit.modelReference = "check:pinned-drawing"
    windowSketch.modelReference = "check:pinned-drawing"
    windowForm.modelReference = "check:pinned-drawing"
    let descriptionRequest = try await reopened.makeSavedWorkEditRequest(work: parent, mode: .description,
        description: parent.effectiveSourceText, drawingSettings: reopened.refinementHostSettings(modelReference: windowEdit.modelReference))
    let sketchRequest = try await reopened.makeSavedWorkEditRequest(work: parent, mode: .sketch,
        description: parent.effectiveSourceText, drawingSettings: reopened.refinementHostSettings(modelReference: windowSketch.modelReference))
    let selectedFormRequest = try await reopened.makeRefinementRequest(work: parent, kind: CompositionForm.derivationKind,
        modelReference: windowForm.modelReference, compositionForm: "grid")
    guard parent.stage1Model != windowForm.modelReference,
          [descriptionRequest, sketchRequest, selectedFormRequest].allSatisfy({
              $0.models.stage1Model == "check:pinned-drawing" && $0.models.stage2Model == "check:pinned-drawing"
          }), reopened.nextDrawingModelReference == "check:original" else {
        throw CheckFailure.message("Refinement request did not retain its window model independently of the next model and parent")
    }
    try? await reopened.selectSharedDrawingModel("check:pinned-drawing")
    let unchanged = try await reopened.makeSavedWorkEditRequest(work: parent, mode: .description, description: parent.effectiveSourceText)
    guard case .description(_, false, .supplied(let prose)) = unchanged.authoring, prose == parent.sketchText else {
        throw CheckFailure.message("Unchanged description did not preserve its saved sketch prose")
    }
    let edgedUnchanged = try await reopened.makeSavedWorkEditRequest(work: parent, mode: .description,
        description: "\u{FEFF}　" + parent.effectiveSourceText + "　\u{FEFF}")
    guard case .description(let unchangedText, false, .supplied(let prose)) = edgedUnchanged.authoring,
          unchangedText == parent.effectiveSourceText, edgedUnchanged.description == unchangedText, prose == parent.sketchText else {
        throw CheckFailure.message("Description edge whitespace changed the saved sketch comparison")
    }
    let edgedChanged = try await reopened.makeSavedWorkEditRequest(work: parent, mode: .description,
        description: "\u{FEFF} \u{200B}snow\u{200B} \u{FEFF}")
    guard case .description("\u{200B}snow\u{200B}", false, .on) = edgedChanged.authoring,
          edgedChanged.description == "\u{200B}snow\u{200B}" else {
        throw CheckFailure.message("Saved edit did not trim description edges using core whitespace")
    }
    let edit = WorkEditModel(work: parent, mode: .description)
    await edit.initialize(app: reopened)
    guard !edit.inheritWild, edit.wildOverride == (parent.renderWild ?? false) else { throw CheckFailure.message("Work edit did not use the recorded wild value") }
    var otherParent = parent
    otherParent.renderWild = false
    let otherEdit = WorkEditModel(work: otherParent, mode: .description)
    await otherEdit.initialize(app: reopened)
    guard !otherEdit.inheritWild, !otherEdit.wildOverride else { throw CheckFailure.message("Work edit did not use the parent's off value") }
    edit.wildOverride = parent.renderWild ?? false
    edit.draftText = "  a blue square in the same open field  "
    let request = try await reopened.makeSavedWorkEditRequest(work: parent, mode: .description, description: edit.draftText)
    let configuration = try ExactJSON(data: request.configuration)
    guard configuration["definitions"].array?.isEmpty == true,
          configuration["macro_summaries"].array?.isEmpty == true,
          configuration["compiler"]["hard_resource_policy"] == sourceConfiguration["compiler"]["hard_resource_policy"],
          configuration["compiler"]["operational_resource_budget"] == sourceConfiguration["compiler"]["operational_resource_budget"],
          try ExactJSON(data: request.renderOptions)["catalog_id"].string == reopened.catalogID,
          try ExactJSON(data: request.renderOptions)["canvas_aspect_id"] == sourceOptions["canvas_aspect_id"],
          request.clipPolicy == sourceContext.clipPolicy,
          request.models.stage1Model == "check:pinned-drawing", request.models.stage2Model == "check:pinned-drawing",
          request.parentWorkID == parent.id, request.derivationKind == "description_edit",
          case .description("a blue square in the same open field", false, .on) = request.authoring else {
        throw CheckFailure.message("Saved edit did not use current plugins and retain parent drawing settings, models and exact child authoring")
    }
    guard await edit.draw(app: reopened), let edited = edit.result, edited.id != parent.id,
          edited.effectiveSourceText == "a blue square in the same open field", edited.sketchState == "supplemented",
          edited.stage1Model == "check:pinned-drawing", edited.stage2Model == "check:pinned-drawing",
          edited.drawRoute == "stages", edited.sketchRequested == "1", edited.compositionRequested == "1", edited.koteiRequested == "0", edited.catalogMode == reopened.catalogMode,
          try await database.edge(childNodeID: edited.lineageNodeID!)?.derivationKind == "description_edit",
          try await database.edge(childNodeID: edited.lineageNodeID!)?.parentNodeID == parent.lineageNodeID,
          try await database.work(id: parent.id) == parent else {
        throw CheckFailure.message("Reopened saved description edit failed to create an immutable-parent child: \(edit.errorText ?? reopened.errorText ?? reopened.status)")
    }
    let editedContext = try await reopened.savedConfiguration(workID: edited.id)
    guard try ExactJSON(data: editedContext.document!)["macro_locks"].array?.isEmpty == true,
          try await reopened.savedConfiguration(workID: parent.id).configuration == sourceContext.configuration else {
        throw CheckFailure.message("Saved description edit retained disabled plugin locks or changed the parent configuration")
    }

    // Failure: a sketch on/off action replayed stored prose instead of asking or dropping the layer.
    let without = WorkEditModel(work: parent, mode: .sketch)
    await without.initialize(app: reopened)
    guard without.sketchMode == "off", await without.draw(app: reopened), let off = without.result,
          off.sketchText == nil, off.sketchState == "off",
          try await database.edge(childNodeID: off.lineageNodeID!)?.derivationKind == "sketch_grain_change" else {
        throw CheckFailure.message("Sketch-off saved action did not drop the layer")
    }
    // Failure: an edit drawn with "draw by stages" recorded no draw options, so the child kept sketch "1" with the
    // sketch off and no catalog mode (the Server records every child's `host_options`).
    guard off.drawRoute == "stages", off.sketchRequested == "0", off.compositionRequested == "1",
          off.koteiRequested == "0", off.catalogMode == reopened.catalogMode else {
        throw CheckFailure.message("Sketch-off stages edit recorded route \(off.drawRoute ?? "nil"), sketch \(off.sketchRequested ?? "nil"), "
            + "composition \(off.compositionRequested ?? "nil"), kotei \(off.koteiRequested ?? "nil"), "
            + "catalog mode \(off.catalogMode ?? "nil") (chosen \(reopened.catalogMode))")
    }
    // The process words stay "0" for "draw by stages" when the parent recorded "1" (core `saved_row` decides).
    guard sqlite3_open(databaseURL.path, &handle) == SQLITE_OK,
          sqlite3_exec(handle, "UPDATE history SET kotei_requested = '1' WHERE id = '\(parent.id)'", nil, nil, nil) == SQLITE_OK else {
        throw CheckFailure.message("Could not mark the fixture work's process words")
    }
    sqlite3_close(handle)
    guard let koteiParent = try await database.work(id: parent.id), koteiParent.koteiRequested == "1" else {
        throw CheckFailure.message("Fixture work did not read back its process words")
    }
    let koteiEdit = WorkEditModel(work: koteiParent, mode: .sketch)
    await koteiEdit.initialize(app: reopened)
    guard await koteiEdit.draw(app: reopened), let koteiChild = koteiEdit.result, koteiChild.drawRoute == "stages",
          koteiChild.koteiRequested == "0", koteiChild.sketchRequested == "0" else {
        throw CheckFailure.message("Stages edit of a parent with the process words recorded route \(koteiEdit.result?.drawRoute ?? "nil"), "
            + "kotei \(koteiEdit.result?.koteiRequested ?? "nil"): \(koteiEdit.errorText ?? reopened.errorText ?? reopened.status)")
    }
    guard sqlite3_open(databaseURL.path, &handle) == SQLITE_OK,
          sqlite3_exec(handle, "UPDATE history SET kotei_requested = '\(parent.koteiRequested ?? "0")' WHERE id = '\(parent.id)'", nil, nil, nil) == SQLITE_OK,
          try await database.work(id: parent.id) == parent else {
        throw CheckFailure.message("Could not restore the fixture work's process words")
    }
    sqlite3_close(handle)
    let with = WorkEditModel(work: parent, mode: .sketch)
    await with.initialize(app: reopened)
    with.sketchMode = "on"
    guard await with.draw(app: reopened), let on = with.result, on.sketchState == "supplemented",
          on.sketchText != parent.sketchText, on.effectiveSourceText == parent.effectiveSourceText,
          on.renderWild == (parent.renderWild ?? false), await transport.sketchCalls == 3,
          try await database.edge(childNodeID: on.lineageNodeID!)?.parentNodeID == parent.lineageNodeID else {
        throw CheckFailure.message("Sketch-on saved action reused its old supplement or lost parent conditions")
    }
    reopened.ddlText = "place one green circle at horizontal 0.5, vertical 0.5."
    await reopened.commitDDL()
    guard reopened.errorText == nil, let locked = reopened.selectedWork, locked.id != on.id,
          locked.ddl == reopened.ddlText, reopened.sourceLocked,
          try await database.edge(childNodeID: locked.lineageNodeID!)?.parentNodeID == on.lineageNodeID else {
        throw CheckFailure.message("Post-dialog DDL edit did not commit a source-authoritative child: \(reopened.errorText ?? reopened.status)")
    }
    let count = try await database.list().count
    let calls = await transport.calls
    do {
        _ = try await reopened.makeSavedWorkEditRequest(work: locked, mode: .sketch, description: locked.effectiveSourceText, sketchMode: "on")
        throw CheckFailure.message("Locked saved source accepted sketch regeneration")
    } catch let error as HostError where error.code == "description_source_locked" { }
    // Composition form (Server `fork_*`): a locked parent is refused even when the description is the same, and a form
    // goes only with drawing in words with composition on.
    do {
        _ = try await reopened.makeRefinementRequest(work: locked, kind: CompositionForm.derivationKind, compositionForm: "grid")
        throw CheckFailure.message("Locked saved source accepted a composition-form request")
    } catch let error as HostError where error.code == "description_source_locked" { }
    let formRequest = try await reopened.makeRefinementRequest(work: on, kind: CompositionForm.derivationKind, compositionForm: "grid")
    let formHost = PipelineHost(database: database, transport: transport)
    var lockedParent = formRequest; lockedParent.parentWorkID = locked.id
    var staged = formRequest; staged.drawRoute = "stages"
    var plain = formRequest; plain.descriptionComposition = false
    var unknown = formRequest; unknown.descriptionCompositionForm = "spiral"
    for (request, code) in [(lockedParent, "description_source_locked"), (staged, "invalid_authoring_options"),
                            (plain, "invalid_authoring_options"), (unknown, "invalid_authoring_options")] {
        do {
            _ = try await formHost.generate(request) { _ in }
            throw CheckFailure.message("Host accepted a composition form it must refuse (\(code))")
        } catch let error as HostError where error.code == code { }
    }
    guard formRequest.drawRoute == "read_and_draw", formRequest.descriptionComposition == true,
          formRequest.descriptionCompositionForm == "grid", formRequest.derivationKind == CompositionForm.derivationKind else {
        throw CheckFailure.message("Composition-form request lost its route, composition or form")
    }
    guard await transport.calls == calls, try await database.list().count == count else {
        throw CheckFailure.message("Locked saved edit sent a request or added a child")
    }

    // Failure: closing/stopping a saved edit allowed a late provider answer to change selection or save.
    let stopped = WorkEditModel(work: parent, mode: .description)
    await stopped.initialize(app: reopened)
    stopped.draftText = "another reading of the open field"
    await transport.blockNextCall()
    let displayed = reopened.selectedWork
    let displayedSVG = reopened.currentSVG
    let displayedDDL = reopened.visibleDDL
    let drawing = Task { @MainActor in await stopped.draw(app: reopened) }
    try await transport.started.wait()
    let stopping = Task { @MainActor in await stopped.stop(app: reopened) }
    try await transport.cancelled.wait()
    guard stopped.running, stopped.stopping, reopened.isBusy, reopened.selectedWork == displayed else {
        await transport.releaseLateAnswer()
        throw CheckFailure.message("Work-edit stop released its controller before provider completion")
    }
    await transport.releaseLateAnswer()
    guard !(await drawing.value) else { throw CheckFailure.message("Stopped work edit reported a committed child") }
    await stopping.value
    guard !stopped.running, !stopped.stopping, !reopened.isBusy, stopped.result == nil,
          reopened.selectedWork == displayed, reopened.currentSVG == displayedSVG, reopened.visibleDDL == displayedDDL,
          try await database.list().count == count, try await database.work(id: parent.id) == parent else {
        throw CheckFailure.message("Late saved-edit completion changed the workspace or saved a child")
    }
    try await checkReadAndDrawEditRoute()
    print("Work edit passed: reopened saved description child; current plugin preferences, preserved parent configuration and pinned drawing models; fresh sketch on and omitted sketch off; locked source refusal; cancellation drains with no late child or workspace change. Mock transport + real Rust core only.")
}

private actor WorkEditSignal {
    private var fired = false
    private var waiter: CheckedContinuation<Void, Error>?
    private var deadline: Task<Void, Never>?
    func fire() { fired = true; deadline?.cancel(); deadline = nil; waiter?.resume(); waiter = nil }
    func wait() async throws {
        if fired { return }
        try await withCheckedThrowingContinuation { continuation in
            waiter = continuation
            deadline = Task {
                do { try await Task.sleep(for: .seconds(5)) } catch { return }
                self.timeout()
            }
        }
    }
    private func timeout() { waiter?.resume(throwing: CheckFailure.message("Work-edit cancellation boundary timed out")); waiter = nil; deadline = nil }
}

private actor WorkEditProvider: ProviderTransport {
    nonisolated let started = WorkEditSignal()
    nonisolated let cancelled = WorkEditSignal()
    private(set) var calls = 0
    private(set) var sketchCalls = 0
    private var blockNext = false
    private var blockedAction: ExactJSON?
    private var continuation: CheckedContinuation<Data, Never>?

    func blockNextCall() { blockNext = true }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        calls += 1
        let input = try ExactJSON(data: action)
        if blockNext {
            blockNext = false; blockedAction = input
            return await withTaskCancellationHandler {
                await withCheckedContinuation { continuation in
                    self.continuation = continuation
                    Task { await started.fire() }
                }
            } onCancel: { Task { await self.cancelled.fire() } }
        }
        return response(input)
    }
    func releaseLateAnswer() {
        guard let continuation, let action = blockedAction else { return }
        self.continuation = nil; blockedAction = nil
        continuation.resume(returning: response(action))
    }
    private func response(_ action: ExactJSON) -> Data {
        let isSketch = action["tag"].string == "generate_sketch"
        if isSketch { sketchCalls += 1 }
        let body = isSketch ? ExactJSON.object(["sketch": .string("An open field extends into distant light \(sketchCalls).")]).text
            : #"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#
        return ExactJSON.object(["tag": .string(isSketch ? "sketch_generated" : "normalized_ddl_generated"),
            "identity": action["identity"], "response": .string(body), "elapsed_ms": .string("1")]).data
    }
}

/// Failure: a saved description work edited by "read and draw" was recorded as `stages` (the child row lacked the draw options).
@MainActor private func checkReadAndDrawEditRoute() async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-work-edit-route-" + UUID().uuidString)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    for composed in [false, true] {
        let provider = ReadAndDrawCheckProvider(composed: composed)
        let app = AppModel(databaseURL: folder.appendingPathComponent("\(composed).sqlite"), transport: provider)
        await app.initialize()
        let model = ProviderModelSettings(id: "fixture", purposes: ["llm", "vision"])
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid")!, requiresAPIKey: false, models: [model])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:fixture", stage2Model: "fixture:fixture")))
        try? await app.selectSharedDrawingModel("fixture:fixture")
        app.catalogMode = "fixed"; app.inputMode = "description"; app.descriptionText = "紫の にほへる妹 人妻ゆゑに"; app.language = "ja"; app.seedText = "42"
        app.descriptionComposition = composed
        await app.generate()
        guard app.errorText == nil, let parent = app.selectedWork, parent.drawRoute == "read_and_draw" else {
            throw CheckFailure.message("Read-and-draw edit parent did not draw: \(app.errorText ?? app.status)")
        }
        let edit = WorkEditModel(work: parent, mode: .description)
        await edit.initialize(app: app)
        edit.draftText = "紫の にほへる妹 人妻ゆゑに 野守は見ずや"
        guard await edit.draw(app: app), let child = edit.result, child.id != parent.id,
              child.drawRoute == "read_and_draw", child.compositionRequested == (composed ? "1" : "0"),
              // The process words are off by default; the child carries its parent's record (P9).
              parent.koteiRequested == "0", child.koteiRequested == "0" else {
            throw CheckFailure.message("Read-and-draw edit child did not record its route: \(edit.errorText ?? app.errorText ?? app.status)")
        }
    }
    print("Work edit route: a read-and-draw edit records read_and_draw with the chosen composition (on and off); fake provider, no sends.")
}
