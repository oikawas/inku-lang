import Foundation
import InkuCore
import InkuHost
import InkuPersistence
import InkuUI

@MainActor
func runAuthoringChecks() async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-authoring-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let transport = AuthoringProvider()
    let model = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"), transport: transport)
    await model.initialize()
    guard model.errorText == nil else { throw CheckFailure.message("Authoring initialization: \(model.errorText ?? model.status)") }

    // Failure: the installation sent an empty macro registry, silently omitting Nature's words.
    model.inputMode = "ddl"
    model.language = "ja"
    model.ddlText = "｛若葉｝を置く"
    model.seedText = "42"
    await model.generate()
    guard model.errorText == nil, let macroWork = model.selectedWork,
          model.pluginWords.count == 7, !model.saijiki.isEmpty else {
        throw CheckFailure.message("Bundled macro did not draw: \(model.errorText ?? model.status)")
    }
    let savedContext = try await model.savedConfiguration(workID: macroWork.id)
    let config = try ExactJSON(data: savedContext.configuration)
    let document = try ExactJSON(data: savedContext.document ?? Data("{}".utf8))
    guard config["definitions"].array?.count == 7, document["macro_locks"].array?.count == 7,
          try ExactJSON(data: Data(macroWork.score.utf8))["instructions"].array?.isEmpty == false,
          await transport.calls == 0 else {
        throw CheckFailure.message("Bundled definitions, pinned digests or pure DDL drawing missing")
    }
    let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
    guard try await db.work(id: macroWork.id) == macroWork else { throw CheckFailure.message("Replay changed its canonical parent") }

    // Failure: committing a generated draft lost its revision, source lock or immediate lineage parent.
    model.newWork()
    model.inputMode = "description"; model.catalogMode = "fixed"
    model.drawRoute = "stages"
    model.sketchMode = "off"
    model.descriptionText = "a red circle"
    model.language = "en"
    model.catalogID = "default"
    model.canvasID = "square"
    model.wild = false
    let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                                    models: [ProviderModelSettings(id: "model")])
    try await model.updateHostSettings(HostSettings(providers: [provider],
        models: ModelSelection(stage1Model: "check:model", stage2Model: "check:model")))
    try? await model.selectSharedDrawingModel("check:model")
    await model.generate()
    guard let parent = model.selectedWork, model.errorText == nil, !model.sourceLocked else {
        throw CheckFailure.message("Description did not retain authoring authority: \(model.errorText ?? model.status), transport calls \(await transport.calls), tag \(await transport.lastTag), route \(model.drawRoute), busy \(model.isBusy)")
    }
    let stageOnePrompt = await transport.stageOnePrompt
    guard let stageOnePrompt, !stageOnePrompt.contains("Nature."), !stageOnePrompt.contains("young leaves"),
          !stageOnePrompt.contains("若葉"), !stageOnePrompt.contains("# Plugin words") else {
        throw CheckFailure.message("An unmentioned bundled plugin appeared in the Stage 1 prompt")
    }
    let withoutTransport = AuthoringProvider()
    let without = AppModel(databaseURL: folder.appendingPathComponent("without-plugin/works.sqlite"), transport: withoutTransport)
    await without.initialize()
    without.inputMode = "description"; without.catalogMode = "fixed"; without.drawRoute = "stages"; without.sketchMode = "off"
    without.descriptionText = "a red circle"; without.language = "en"; without.catalogID = "default"
    without.canvasID = "square"; without.wild = false; without.seedText = model.seedText
    var withoutSettings = HostSettings(providers: [provider], models: ModelSelection(stage1Model: "check:model", stage2Model: "check:model"))
    withoutSettings.plugins = PluginPreferences(disabledPackageIDs: ["Nature.leaves"])
    try await without.updateHostSettings(withoutSettings)
    try? await without.selectSharedDrawingModel("check:model")
    await without.generate()
    guard await withoutTransport.stageOnePrompt == stageOnePrompt else {
        throw CheckFailure.message("Unmentioned plugin changed Stage 1 prompt bytes")
    }
    model.ddlText = "place one blue circle at horizontal 0.5, vertical 0.5."
    await model.commitDDL()
    guard let edited = model.selectedWork, model.errorText == nil, edited.id != parent.id,
          model.sourceLocked, edited.ddl == model.ddlText,
          let nodeID = edited.lineageNodeID else {
        throw CheckFailure.message("Committed mutation did not lock/save its revision: \(model.errorText ?? model.status)")
    }
    let edge = try await db.edge(childNodeID: nodeID)
    guard edge?.parentNodeID == parent.lineageNodeID, try await db.work(id: parent.id) == parent,
          await transport.calls == 1 else { throw CheckFailure.message("DDL mutation lost lineage or sent an unnecessary model request") }

    // Failure: hole proposals changed visible DDL before approval, or decline could not be retried explicitly.
    model.newWork()
    model.inputMode = "ddl"
    try await model.updateHostSettings(HostSettings(providers: [ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
        models: [ProviderModelSettings(id: "m")])], models: ModelSelection(stage1Model: "check:m", stage2Model: "check:m")))
    try await model.selectSharedDrawingModel("check:m")
    model.ddlText = "place one red circle at horizontal 0.5, vertical 0.5. many square."
    await model.generate()
    guard model.errorText == nil, model.authoringPhase == "awaiting_patch_approval",
          model.visibleDDL.contains("many"), model.patchCandidate.contains("8") else {
        throw CheckFailure.message("Hole proposal did not await approval: \(model.errorText ?? model.status)")
    }
    await model.approvePatch()
    guard model.errorText == nil, model.authoringPhase == "completed", model.selectedWork?.ddl?.contains("8 square") == true,
          model.sourceLocked, !(await model.outputSnapshot()).prompt.isEmpty else {
        throw CheckFailure.message("Approved patch did not commit/render: \(model.errorText ?? model.status)")
    }
    print("Authoring passed: 7 canonical macros and digest locks; committed revision/source lock/lineage; hole proposal and approval; sent prompts. No external provider calls.")
}

private actor AuthoringProvider: ProviderTransport {
    private(set) var calls = 0
    private(set) var stageOnePrompt: String?
    private(set) var lastTag = ""
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        calls += 1
        let input = try ExactJSON(data: action)
        lastTag = input["tag"].string ?? ""
        let isHole = input["tag"].string == "complete_visible_ddl_holes"
        if !isHole, input["payload"]["prompt"] != .null { stageOnePrompt = input["payload"]["prompt"].text }
        let response = isHole ? #"{"results":[{"id":"h1","status":"proposed","replacement":"8"}]}"#
            : #"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#
        return ExactJSON.object(["tag": .string(isHole ? "visible_ddl_hole_patch_generated" : "normalized_ddl_generated"),
            "identity": input["identity"], "response": .string(response), "elapsed_ms": .string("1")]).data
    }
}
