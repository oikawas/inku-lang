import Foundation
import InkuHost
import InkuPersistence
import InkuUI

/// Approved ordinary holes feed placement. Editing their words later must issue just one placement request.
@MainActor func runCompletionRangeChecks() async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-completion-ranges-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let databaseURL = folder.appendingPathComponent("works.sqlite")
    let transport = CompletionRangeProvider()
    let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                                    models: [ProviderModelSettings(id: "m")])
    let app = AppModel(databaseURL: databaseURL, transport: transport)
    await app.initialize()
    try await app.updateHostSettings(HostSettings(providers: [provider], models: ModelSelection(stage1Model: "check:m", stage2Model: "check:m")))
    try await app.selectSharedDrawingModel("check:m")

    // core focused_flow A3 (T5): the completion writes a range after the place words; the author approves it.
    _ = await app.drawNewDDL("scatter 10 orange circles diameter 0.12 randomly at the bottom right.")
    guard !app.patchProposalJSON.isEmpty else {
        throw CheckFailure.message("The completion proposal did not wait for approval: \(app.authoringPhase) \(app.errorText ?? app.status)")
    }
    await app.approvePatch()
    guard let saved = app.displayedWork, let ddl = saved.ddl, ddl.contains("(horizontal 2/3 to 1, vertical 2/3 to 1)") else {
        throw CheckFailure.message("Approving the completion did not save its range: \(app.errorText ?? app.status)")
    }
    let database = try InkuDatabase(url: databaseURL)
    try await database.setAnnotation(id: saved.id, note: "test data")
    let context = try await app.savedConfiguration(workID: saved.id)
    guard context.completionRanges == nil, let data = context.placementRecord,
          try ExactJSON(data: data)["placements"].array?.count == 1 else {
        throw CheckFailure.message("Expected a single placement record after approval")
    }
    let numbers = ddl.replacingOccurrences(of: "horizontal 2/3 to 1", with: "horizontal 1/2 to 1")
    let words = ddl.replacingOccurrences(of: "the bottom right", with: "the top left")
    func check(_ model: AppModel) async throws {
        for (source, state, pending) in [(ddl, "placed", 0), (numbers, "numbers_changed", 0),
                                         (words, "words_changed", 1),
                                         (numbers.replacingOccurrences(of: "the bottom right", with: "the top left"), "numbers_changed", 0)] {
            let input = try await model.placementQuery(source: source, workID: saved.id, draft: nil)
            let answer = try input.states()
            guard answer.pending == pending, (model.placementNotice(pending: answer.pending) != nil) == (pending > 0),
                  answer.rows.map(\.state) == [state],
                  answer.rows.first?.hasPlacementWords == true, answer.rows.first?.quoted == false else {
                throw CheckFailure.message("Wrong placement state or pending count for \(state)")
            }
        }
    }
    try await check(app)
    let reopened = AppModel(databaseURL: databaseURL, transport: transport)
    await reopened.initialize()
    try await reopened.updateHostSettings(HostSettings(providers: [provider], models: ModelSelection(stage1Model: "check:m", stage2Model: "check:m")))
    try await reopened.selectSharedDrawingModel("check:m")
    // `works` holds the lightweight recent-metadata projection; opening an editor needs the complete saved work.
    guard reopened.works.contains(where: { $0.id == saved.id }),
          let again = try await InkuDatabase(url: databaseURL).work(id: saved.id) else {
        throw CheckFailure.message("Saved work missing after reopening")
    }
    await reopened.selectWork(again)
    try await check(reopened)
    guard await transport.effects == ["complete_visible_ddl_holes"] else {
        throw CheckFailure.message("Showing the placement notice triggered a request")
    }
    let editor = DdlEditingSession(work: again, draft: words)
    let accepted = await editor.commit(to: reopened)
    guard accepted, let child = reopened.displayedWork, child.id != saved.id,
          let rewritten = child.ddl, rewritten.contains("the top left"), rewritten != words,
          reopened.patchProposalJSON.isEmpty, await transport.effects == ["complete_visible_ddl_holes", "place_words"] else {
        throw CheckFailure.message("Expected one placement without approval: \(await transport.effects) \(reopened.errorText ?? reopened.status)")
    }
    try await database.setAnnotation(id: child.id, note: "test data")
    let childContext = try await reopened.savedConfiguration(workID: child.id)
    let childQuery = try await reopened.placementQuery(source: rewritten, workID: child.id, draft: nil)
    guard childContext.completionRanges == nil, childContext.placementRecord != nil,
          try childQuery.states().rows.map(\.state) == ["placed"] else { throw CheckFailure.message("Child lost placement") }
    let pack = folder.appendingPathComponent("ranges.inkupack")
    try await database.exportWorkPack(ids: [saved.id, child.id], to: pack, host: "macos", appVersion: "test", build: 0)
    let records = try Data(contentsOf: pack).split(separator: 10).map { try ExactJSON(data: Data($0)) }
        .filter { $0["kind"].string == "refinement" }
    guard records.count == 2, records.allSatisfy({ $0["placement_record"].object != nil && $0.object?["completion_ranges"] == nil })
        else { throw CheckFailure.message("Work pack did not export placement alone") }
    let imported = try InkuDatabase(url: folder.appendingPathComponent("imported.sqlite"))
    let options = try ExactJSON(data: context.renderOptions)
    let defaults = ExactJSON.object(["canvas_height": options["canvas"]["height"], "clip": try ExactJSON(data: context.clipPolicy)])
    let plan = try await imported.importWorkPack(WorkPackReader(url: pack), renderDefaults: defaults.data)
    let host = PipelineHost(database: imported, transport: transport)
    guard Set(plan.workIDs) == [saved.id, child.id], plan.refinementContextsSkipped == 0 else {
        throw CheckFailure.message("Range pack import lost a work or context")
    }
    for (id, expected) in [(saved.id, context), (child.id, childContext)] {
        let restored = try await host.savedAuthoringContext(workID: id)
        guard restored.placementRecord == expected.placementRecord, restored.completionRanges == nil else {
            throw CheckFailure.message("Range pack import changed placement")
        }
    }
    if let path = ProcessInfo.processInfo.environment["INKU_RANGE_FIXTURE"] {
        try FileManager.default.copyItem(at: pack, to: URL(fileURLWithPath: path))
    }
    print("Named ranges passed: approved completion, live and saved states, notice without sending, one editor commit placed edited words once without approval, child and round-tripped pack with placement only.")
}

private actor CompletionRangeProvider: ObservedProviderTransport {
    private(set) var effects: [String] = []
    func performObserved(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                         observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                         didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let input = try ExactJSON(data: action)
        let tag = try input.requiredString("tag")
        guard let stage = ProviderObservationStage(action: tag), let timeout = input["timeout_ms"].string.flatMap(UInt64.init)
            else { throw HostError("unexpected_stage") }
        var metric = ProviderAttemptMetric(identity: try ProviderActionIdentity(action: action), action: tag, stage: stage,
            requestedModelReference: models.stage1Model, providerID: "check", model: "m", timeoutMS: timeout)
        try await willSend(.init(metric: metric, raw: nil))
        let result = try await perform(action: action, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
        metric.elapsedMS = 1; metric.sent = true; metric.httpStatus = 200; metric.outcome = .completed
        try await didFinish(.init(metric: metric, raw: nil))
        return result
    }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        effects.append(try value.requiredString("tag"))
        if effects == ["complete_visible_ddl_holes", "place_words"] {
            let prompt = try ExactJSON(data: Data(value["payload"]["prompt"].requiredString("message").utf8))
            guard prompt["targets"].array?.count == 1, prompt["targets"].array?.first?["words"].string == "the top left"
                else { throw HostError("unexpected_range_target") }
            let response = #"{"placements":[{"id":1,"kind":"range","numbers":[0,0.3,0,0.3],"refs":[]}]}"#
            return ExactJSON.object(["identity": value["identity"], "tag": .string("words_placed"),
                "elapsed_ms": .string("1"), "response": .string(response)]).data
        }
        guard value["tag"].string == "complete_visible_ddl_holes",
              let message = value["payload"]["prompt"]["message"].string.flatMap({ try? ExactJSON(data: Data($0.utf8)) }),
              let hole = message["selected_holes"].array?.first else { throw HostError("unexpected_completion_range_effect") }
        guard effects.count == 1, let id = hole["id"].string, let source = hole["source"].string else {
            throw HostError("completion_range_fixture_done")
        }
        let replacement = source.replacingOccurrences(of: " randomly", with: "")
            .replacingOccurrences(of: "at the bottom right", with: "at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)")
        let answer: ExactJSON = .object(["results": .array([.object(["id": .string(id), "status": .string("proposed"), "replacement": .string(replacement)])])])
        return ExactJSON.object(["tag": .string("visible_ddl_hole_patch_generated"), "identity": value["identity"],
            "response": .string(answer.text), "elapsed_ms": .string("1")]).data
    }
}
