import Foundation
import InkuCore
import InkuPersistence
import InkuUI
import InkuHost

func captureParityPrompt(_ action: ExactJSON) {
    guard ProcessInfo.processInfo.environment["INKU_PARITY_CAPTURE"] == "1" else { return }
    let value: ExactJSON = .object(["tag": action["tag"], "prompt": action["payload"]["prompt"]])
    print("INKU_PARITY_PROMPT " + value.data.base64EncodedString())
}

@main
struct AppCheck {
    @MainActor
    static func main() async throws {
        if let index = CommandLine.arguments.firstIndex(of: "--ddl-marks-dump") {
            guard CommandLine.arguments.indices.contains(index + 2) else { throw CheckFailure.message("Expected disposable database and output") }
            try await dumpDdlMarks(databaseURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]),
                                   outputURL: URL(fileURLWithPath: CommandLine.arguments[index + 2]))
            return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--saved-context-upgrade-dry-run") {
            guard CommandLine.arguments.indices.contains(index + 1) else {
                throw CheckFailure.message("Expected database path")
            }
            let url = URL(fileURLWithPath: CommandLine.arguments[index + 1])
            let report = try InkuDatabase.savedContextUpgradeDryRun(at: url)
            print(String(decoding: report, as: UTF8.self))
            return
        }
        if CommandLine.arguments.contains("--plugin-name-migration-only") {
            try await runPluginNameMigrationChecks(); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--read-and-draw-replay-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Expected temporary baseline database") }
            try await runReadAndDrawBaselineReplay(databaseURL: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if CommandLine.arguments.contains("--read-and-draw-only") { try await runReadAndDrawChecks(); return }
        if CommandLine.arguments.contains("--lineage-migration-only") { try await runLineageMigrationReplayChecks(); return }
        if let index = CommandLine.arguments.firstIndex(of: "--chatgpt-policy-only") {
            guard CommandLine.arguments.indices.contains(index + 2) else { throw CheckFailure.message("Expected ChatGPT wire and addendum cases") }
            try runChatGPTPolicyChecks(wireURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]),
                                      addendumURL: URL(fileURLWithPath: CommandLine.arguments[index + 2])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--provider-admission-only") {
            guard CommandLine.arguments.indices.contains(index + 2) else { throw CheckFailure.message("Expected admission cases and sequence") }
            try runProviderAdmissionChecks(casesURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]),
                                           sequenceURL: URL(fileURLWithPath: CommandLine.arguments[index + 2])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--provider-settings-core-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing shared provider settings cases") }
            try await runProviderCoreSettingsChecks(url: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--plugin-package-check") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Expected package path") }
            try await checkPluginPackageFile(url: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--plugin-package-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Expected PLUGIN.ja.md path") }
            try await runPluginPackageChecks(specURL: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if CommandLine.arguments.contains("--image-run-only") {
            try await runImageChecks(); return
        }
        if CommandLine.arguments.contains("--image-opus-only") {
            try await runImageChecks(realOpus: true); return
        }
        if CommandLine.arguments.contains("--core-version-only") {
            print(InkuCore.versionReport); return
        }
        if CommandLine.arguments.contains("--canvas-ratio-authoring-only") {
            try await runCanvasRatioAuthoringChecks(); return
        }
        if CommandLine.arguments.contains("--colors-ground-host-only") {
            try await runColorsGroundHostCheck(); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--provider-wire-ui-fixture") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Expected a fresh provider-wire fixture folder") }
            try await makeProviderWireUIFixture(folder: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--shared-saved-variants-only") {
            guard CommandLine.arguments.indices.contains(index + 2) else { throw CheckFailure.message("Expected shared corpus and fresh fixture folder") }
            try await runSharedSavedVariantChecks(casesURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]),
                folder: URL(fileURLWithPath: CommandLine.arguments[index + 2])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--saved-variants-inventory") {
            guard CommandLine.arguments.indices.contains(index + 3) else { throw CheckFailure.message("Expected disposable database, product root and fresh output") }
            try await runSavedVariantsInventory(databaseURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]),
                productURL: URL(fileURLWithPath: CommandLine.arguments[index + 2]),
                outputURL: URL(fileURLWithPath: CommandLine.arguments[index + 3])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--shared-core-step1-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing shared case directory") }
            try await runSharedCoreStep1Checks(casesDirectory: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--work-identity-inventory") {
            guard CommandLine.arguments.indices.contains(index + 2) else {
                throw CheckFailure.message("Expected a disposable identity-check.sqlite copy and an output JSON path")
            }
            try await runWorkIdentityInventory(databaseURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]),
                outputURL: URL(fileURLWithPath: CommandLine.arguments[index + 2])); return
        }
        if CommandLine.arguments.contains("--png-preferences-parity-only") {
            try runPNGPreferencesParityChecks(); return
        }
        if CommandLine.arguments.contains("--fanout-demo-parity-only") {
            try await runFanoutDemoParityChecks(); return
        }
        if CommandLine.arguments.contains("--saijiki-v3-only") {
            try runSaijikiV3Checks(); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--saijiki-v3-display-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing isolated display fixture folder") }
            try await runSaijikiV3DisplayChecks(folder: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if CommandLine.arguments.contains("--library-parity-only") {
            try await runLibraryParityChecks(); return
        }
        if CommandLine.arguments.contains("--backup-schedule-parity-only") {
            try await runBackupScheduleParityChecks(); return
        }
        if CommandLine.arguments.contains("--thumbnail-memory-only") {
            try await runThumbnailMemoryChecks(); return
        }
        if CommandLine.arguments.contains("--library-pagination-only") {
            try await runLibraryPaginationChecks(); return
        }
        if CommandLine.arguments.contains("--library-paging-perf-only") {
            try await runLibraryPagingPerformance(arguments: CommandLine.arguments); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--library-pagination-benchmark") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Expected a disposable identity-check.sqlite copy") }
            try await runLibraryPaginationBenchmark(url: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--sign-in-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing shared sign-in cases") }
            try runSignInChecks(casesURL: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--model-catalog-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing shared model catalog cases") }
            try await runModelCatalogChecks(casesURL: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if CommandLine.arguments.contains("--palette-alias-parity-only") {
            func path(_ argument: String) throws -> URL? {
                guard let index = CommandLine.arguments.firstIndex(of: argument) else { return nil }
                guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing palette fixture path") }
                return URL(fileURLWithPath: CommandLine.arguments[index + 1])
            }
            guard let expected = try path("--expected-color-map") else { throw CheckFailure.message("Missing observed Server color map") }
            try await runPaletteAliasParityChecks(expectedMap: Data(contentsOf: expected),
                fixtureDirectory: path("--parity-native-fixture"), legacyDirectory: path("--previous-parity-native-fixture")); return
        }
        if CommandLine.arguments.contains("--resource-policy-parity-only") {
            let folder: URL?
            if let index = CommandLine.arguments.firstIndex(of: "--parity-native-fixture") {
                guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing resource policy fixture path") }
                folder = URL(fileURLWithPath: CommandLine.arguments[index + 1])
            } else { folder = nil }
            try await runResourcePolicyParityChecks(fixtureDirectory: folder); return
        }
        if CommandLine.arguments.contains("--app-parity-contract-only") {
            let folder: URL?
            if let index = CommandLine.arguments.firstIndex(of: "--parity-native-fixture"), CommandLine.arguments.indices.contains(index + 1) {
                folder = URL(fileURLWithPath: CommandLine.arguments[index + 1])
            } else { folder = nil }
            try await runAppParityContractChecks(fixtureDirectory: folder); return
        }
        if CommandLine.arguments.contains("--canvas-detail-only") {
            try runCanvasDetailChecks(); return
        }
        if CommandLine.arguments.contains("--canvas-fit-only") {
            try runCanvasFitChecks(); return
        }
        if CommandLine.arguments.contains("--catalog-reading-host-only") {
            try await runCatalogReadingHostCheck(); return
        }
        if CommandLine.arguments.contains("--server-host-parity-only") {
            try await runServerHostParityChecks(); return
        }
        if CommandLine.arguments.contains("--json-highlight-only") {
            try runJSONHighlightChecks(); return
        }
        if CommandLine.arguments.contains("--release-parity-only") {
            try await runReleaseParityChecks(); return
        }
        if CommandLine.arguments.contains("--drawing-failure-log-only") {
            try await runDrawingFailureLogChecks(); return
        }
        if CommandLine.arguments.contains("--mascot-only") {
            try runMascotChecks(); return
        }
        if CommandLine.arguments.contains("--model-settings-ui-only") {
            try await runModelSettingsUIChecks(); return
        }
        if CommandLine.arguments.contains("--provider-defaults-only") {
            try await runProviderDefaultsChecks(); return
        }
        if CommandLine.arguments.contains("--batch-ui-only") {
            try await runBatchUIPresentationChecks(); return
        }
        if CommandLine.arguments.contains("--batch-failure-notice-only") {
            try await runBatchUIPresentationChecks(failureNoticeOnly: true); return
        }
        if CommandLine.arguments.contains("--library-release-only") { try await runLibraryReleaseChecks(); return }
        if CommandLine.arguments.contains("--input-aids-only") { try await runInputAidChecks(); return }
        if CommandLine.arguments.contains("--tooltips-leftovers-only") { try await runTooltipAndLeftoverChecks(); return }
        if CommandLine.arguments.contains("--ddl-title-only") { try await runDdlTitleChecks(); return }
        if CommandLine.arguments.contains("--library-browsing-only") {
            try await runLibraryBrowsingChecks(); return
        }
        if CommandLine.arguments.contains("--startup-work-only") {
            try await runStartupWorkChecks(); return
        }
        if CommandLine.arguments.contains("--history-model-name-only") {
            try runHistoryModelNameChecks(); return
        }
        if CommandLine.arguments.contains("--lineage-presentation-only") {
            try await runLineagePresentationChecks(); return
        }
        if CommandLine.arguments.contains("--ddl-editor-cancel-only") {
            try await runDdlEditorCancelChecks(); return
        }
        if CommandLine.arguments.contains("--drawing-limits-editing-only") {
            try await runDrawingLimitsEditingChecks(); return
        }
        if CommandLine.arguments.contains("--canvas-wheel-only") {
            try runCanvasWheelChecks(); return
        }
        if CommandLine.arguments.contains("--ddl3d-only") {
            try await runDdl3DChecks(arguments: CommandLine.arguments); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--display-only"), CommandLine.arguments.indices.contains(index + 1) {
            let fixture = URL(fileURLWithPath: CommandLine.arguments[index + 1])
            try runDisplayChecks(fixtureURL: fixture)
            try await runDisplayCanvasChecks(svg: String(contentsOf: fixture, encoding: .utf8))
            try await runDisplayGPUChecks(svg: String(contentsOf: fixture, encoding: .utf8), helper: displayGPUHelper())
            return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--thumbnails-only"), CommandLine.arguments.indices.contains(index + 1) {
            try await runThumbnailChecks(svg: String(contentsOf: URL(fileURLWithPath: CommandLine.arguments[index + 1]), encoding: .utf8))
            return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--raster-only"), CommandLine.arguments.indices.contains(index + 1) {
            try await runRasterChecks(fixtureURL: URL(fileURLWithPath: CommandLine.arguments[index + 1]))
            return
        }
        if CommandLine.arguments.contains("--authoring-only") {
            try await runAuthoringChecks()
            return
        }
        if CommandLine.arguments.contains("--saved-output-availability-only") {
            try await runSavedOutputAvailabilityChecks()
            return
        }
        if CommandLine.arguments.contains("--saved-annotation-selection-only") {
            try await runSavedAnnotationSelectionChecks()
            return
        }
        if CommandLine.arguments.contains("--comparison-only") {
            try await runComparisonChecks()
            return
        }
        if CommandLine.arguments.contains("--composition-ranges-only") {
            try runCompositionRangeReadChecks(); return
        }
        if CommandLine.arguments.contains("--ddl-box-only") {
            try await runDdlBoxChecks(); return
        }
        if CommandLine.arguments.contains("--recompose-only") {
            try await runRecomposeChecks(); return
        }
        if CommandLine.arguments.contains("--completion-ranges-only") {
            try await runCompletionRangeChecks(); return
        }
        if CommandLine.arguments.contains("--completion-approval-only") {
            try await runCompletionApprovalChecks(); return
        }
        if CommandLine.arguments.contains("--completion-issues-only") {
            try runCompletionIssueChecks(); return
        }
        if CommandLine.arguments.contains("--automation-only") {
            try await runAutomationChecks()
            return
        }
        if CommandLine.arguments.contains("--model-selection-only") {
            try await runModelSelectionChecks()
            return
        }
        if CommandLine.arguments.contains("--work-edit-only") {
            let fixtureURL: URL?
            if let index = CommandLine.arguments.firstIndex(of: "--work-edit-native-fixture") {
                guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing work-edit fixture path") }
                fixtureURL = URL(fileURLWithPath: CommandLine.arguments[index + 1])
            } else { fixtureURL = nil }
            try await runWorkEditChecks(nativeFixtureURL: fixtureURL)
            return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--tool-change-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing isolated touch fixture folder") }
            try await runToolChangeChecks(folder: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--saved-score-variants-only") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing isolated variant fixture folder") }
            try await runSavedScoreVariantChecks(folder: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if let index = CommandLine.arguments.firstIndex(of: "--refinement-ui-fixture") {
            guard CommandLine.arguments.indices.contains(index + 1) else { throw CheckFailure.message("Missing isolated UI fixture folder") }
            try await makeRefinementUIFixture(folder: URL(fileURLWithPath: CommandLine.arguments[index + 1])); return
        }
        if CommandLine.arguments.contains("--refinement-only") {
            try await runRefinementChecks()
            return
        }
        if CommandLine.arguments.contains("--replay-comparison-only") {
            try await runReplayComparisonChecks()
            return
        }
        if CommandLine.arguments.contains("--provider-progress-only") {
            try await runProviderProgressChecks()
            return
        }
        if CommandLine.arguments.contains("--model-guidance-only") {
            try await runModelGuidanceChecks()
            return
        }
        if CommandLine.arguments.contains("--composition-host-only") {
            try await runCompositionHostChecks()
            return
        }
        if CommandLine.arguments.contains("--composition-personal-plan-gate-only") {
            try await runCompositionPersonalPlanGateChecks()
            return
        }
        if CommandLine.arguments.contains("--laws-colors-host-only") {
            try await runLawsColorsHostChecks()
            return
        }
        if CommandLine.arguments.contains("--composition-progress-only") {
            try await runCompositionProgressChecks()
            return
        }
        if CommandLine.arguments.contains("--provider-observation-only") {
            try await runProviderObservationChecks()
            return
        }
        if CommandLine.arguments.contains("--plugin-only") {
            try await runPluginChecks()
            return
        }
        if CommandLine.arguments.contains("--cancel-only") {
            try await checkControllerCancellation()
            return
        }
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-app-check-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let databaseURL = directory.appendingPathComponent("inku.sqlite")
        let model = AppModel(databaseURL: databaseURL)
        await model.initialize()
        model.inputMode = "ddl"
        model.ddlText = "place one green square at center."
        model.seedText = "42"
        guard model.canvases.count == 11, !model.catalogs.isEmpty, model.canGenerate else {
            throw CheckFailure.message("Bundled Server defaults or Rust registry failed: \(model.errorText ?? model.status)")
        }
        await model.generate()
        guard model.errorText == nil, model.works.count == 1, let work = model.selectedWork,
              !work.svg.isEmpty, !work.score.isEmpty, work.renderSeed == "42" else {
            throw CheckFailure.message("App DDL pipeline did not save: \(model.errorText ?? model.status)")
        }
        let frame = try await model.renderer.image(svg: work.svg, targetWidth: 128)
        guard frame.width > 0, frame.height > 0 else { throw CheckFailure.message("Native frame missing") }
        let recreated = AppModel(databaseURL: databaseURL)
        await recreated.initialize()
        guard recreated.works == model.works else { throw CheckFailure.message("Restart changed canonical saved values") }
        let exportURL = directory.appendingPathComponent("work.svg")
        await model.exportSVG(to: exportURL)
        guard try String(contentsOf: exportURL, encoding: .utf8) == work.svg else {
            throw CheckFailure.message("Export changed canonical SVG")
        }
        print("App pipeline passed: DDL → Score/SVG → SQLite → restart; native \(frame.width)×\(frame.height); canonical SVG export.")
        print("Artifacts: \(directory.path)")
    }

    @MainActor
    private static func checkControllerCancellation() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-controller-cancel-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let databaseURL = directory.appendingPathComponent("inku.sqlite")
        let provider = ProviderSettings(id: "local", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                                        models: [.init(id: "boundary-check")])
        let settings = HostSettings(providers: [provider], models: ModelSelection(stage1Model: "local:boundary-check", stage2Model: "local:boundary-check"))
        try JSONEncoder().encode(settings).write(to: directory.appendingPathComponent("providers.json"), options: .atomic)

        // A valid backup with a sentinel makes an accidental restore observable.
        let restoreSource = try InkuDatabase(url: directory.appendingPathComponent("restore-source.sqlite"))
        let sentinel = SavedWork(id: "restore-sentinel", at: 1, input: "sentinel", score: "{}", svg: "<svg/>", lineageNodeID: "restore-sentinel-node")
        try await restoreSource.save(sentinel, node: LineageNode(id: "restore-sentinel-node", historyID: sentinel.id, at: 1))
        let restoreURL = directory.appendingPathComponent("restore.sqlite")
        try await restoreSource.backup(to: restoreURL)

        let transport = DelayedControllerProvider()
        let model = AppModel(databaseURL: databaseURL, transport: transport)
        await model.initialize()
        model.inputMode = "description"
        model.selectNextDrawingModel("local:boundary-check")
        model.descriptionText = "a red circle"
        model.seedText = "42"
        guard model.errorText == nil, model.canGenerate else {
            throw CheckFailure.message("Cancellation fixture did not initialize: \(model.errorText ?? model.status)")
        }
        let generationFinished = BoundedSignal()
        let generation = Task { @MainActor in
            await model.generate()
            await generationFinished.fire()
        }
        try await transport.started.wait()
        let cancelFinished = BoundedSignal()
        let cancellation = Task { @MainActor in
            await model.cancel()
            await cancelFinished.fire()
        }
        try await transport.cancelled.wait()
        guard model.isBusy, !model.canGenerate, model.status == "停止中" else {
            await transport.releaseLateAnswer()
            throw CheckFailure.message("Stop released the controller before its provider task completed")
        }
        // Both entry points must stay closed while the cancelled task is still draining.
        await model.generate()
        await model.restore(from: restoreURL)
        let callsWhileStopping = await transport.calls
        let inspection = try InkuDatabase(url: databaseURL)
        let rowsWhileStopping = try await inspection.list()
        guard model.isBusy, !model.canGenerate, model.errorText == nil,
              model.status == "停止中", callsWhileStopping == 1, rowsWhileStopping.isEmpty else {
            await transport.releaseLateAnswer()
            throw CheckFailure.message("A new generation or restore entered while the operation was stopping")
        }
        await transport.releaseLateAnswer()
        try await generationFinished.wait()
        try await cancelFinished.wait()
        await generation.value
        await cancellation.value
        let finalRows = try await inspection.list()
        guard !model.isBusy, model.canGenerate, model.errorText == nil,
              model.status == "停止しました", model.works.isEmpty, finalRows.isEmpty,
              await transport.calls == 1 else {
            throw CheckFailure.message("Late provider completion changed the stopped controller or saved a work")
        }
        print("Controller cancellation passed: busy retained until completion; generation/restore denied; late response/progress rejected; no saved work.")
    }
}

enum CheckFailure: Error {
    case message(String)
}

/// The deadline releases the waiter rather than waiting for an uncooperative provider task.
actor BoundedSignal {
    private let failure: String
    init(_ failure: String = "Controller cancellation check timed out") { self.failure = failure }
    private var fired = false
    private var waiter: CheckedContinuation<Void, Error>?
    private var deadline: Task<Void, Never>?
    func fire() {
        fired = true
        deadline?.cancel(); deadline = nil
        waiter?.resume(); waiter = nil
    }
    func wait() async throws {
        if fired { return }
        try await withCheckedThrowingContinuation { continuation in
            waiter = continuation
            deadline = Task {
                do { try await Task.sleep(for: .seconds(5)) }
                catch { return }
                self.timeout()
            }
        }
    }
    private func timeout() {
        waiter?.resume(throwing: CheckFailure.message(failure))
        waiter = nil; deadline = nil
    }
}

/// Intentionally ignores task cancellation until the check releases its final answer.
private actor DelayedControllerProvider: ProviderTransport {
    nonisolated let started = BoundedSignal()
    nonisolated let cancelled = BoundedSignal()
    private(set) var calls = 0
    private var action: Data?
    private var continuation: CheckedContinuation<Data, Never>?
    private var progress: (@Sendable (Int) -> Void)?
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        calls += 1; self.action = action; self.progress = onBytes
        return await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                self.continuation = continuation
                Task { await started.fire() }
            }
        } onCancel: {
            Task { await self.cancelled.fire() }
        }
    }
    func releaseLateAnswer() {
        guard let continuation, let action,
              let effect = try? ExactJSON(data: action) else { return }
        self.continuation = nil
        progress?(4096)
        let result = ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": effect["identity"],
                                        "response": .string(#"{"normalized_ddl":"place one red circle at center."}"#), "elapsed_ms": .string("1")])
        continuation.resume(returning: result.data)
    }
}
