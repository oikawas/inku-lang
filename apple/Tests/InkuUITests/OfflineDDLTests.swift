import Foundation
import XCTest
@testable import InkuHost
@testable import InkuUI

actor OfflineTransport: ProviderTransport, ChatGPTHTTPClient {
    private(set) var actions = 0
    private(set) var http = 0

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        actions += 1
        throw HostError("unexpected_provider_action")
    }

    func send(_ request: URLRequest, maximumBytes: Int, errorBytes: Int,
              onBytes: @escaping @Sendable (Int) -> Void) async throws -> ChatGPTHTTPResponse {
        http += 1
        throw HostError("unexpected_http")
    }
}

private final class OfflineKeys: ChatGPTVaultKeyStore, @unchecked Sendable {
    private let lock = NSLock()
    private var value: Data?
    func readKey() -> Data? { lock.withLock { value } }
    func saveKey(_ key: Data) { lock.withLock { value = key } }
}

@MainActor final class OfflineDDLTests: XCTestCase {
    func testMacDefaults() async throws { try await checkOffline(phone: false) }
    func testPhoneDefaults() async throws { try await checkOffline(phone: true) }

    func testBlockedCompletionShowsTheCommittedWork() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("offline-display-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let block = OfflineTransport()
        let runtime = ChatGPTPlanRuntime(store: ChatGPTPlanStore(directory: root.appendingPathComponent("vault"),
                                                                 keys: OfflineKeys()), http: block)
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: block, personalRuntime: runtime)
        await app.initialize()
        let first = await app.drawNewDDL("画面の横0.4、縦0.5の位置に、半径0.03の青の円を1個置く。")
        XCTAssertTrue(first)
        let previousID = try XCTUnwrap(app.selectedWorkID)
        var notifications: [String] = []
        app.onSavedWork = { notifications.append($0.id) }
        let completed = await app.drawNewDDL("scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).")
        XCTAssertFalse(completed)
        let work = try XCTUnwrap(app.selectedWork)
        XCTAssertNotEqual(work.id, previousID)
        XCTAssertEqual(notifications, [work.id])
        XCTAssertEqual(app.selectedWorkID, work.id)
        XCTAssertEqual(app.works.first?.id, work.id)
        XCTAssertTrue(app.library.works.contains { $0.id == work.id })
        XCTAssertEqual(app.visibleDDL, work.ddl)
        XCTAssertFalse(work.svg.isEmpty)
        XCTAssertEqual(app.currentSVG, work.svg)
        XCTAssertNil(app.currentExecutionID)
        XCTAssertTrue(app.errorText?.contains("保存しました") == true)
        let actions = await block.actions, http = await block.http
        XCTAssertEqual(actions, 0)
        XCTAssertEqual(http, 0)
        await app.shutdownPersonalPlan()
    }

    private func checkOffline(phone: Bool) async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("offline-ddl-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let block = OfflineTransport()
        let runtime = ChatGPTPlanRuntime(store: ChatGPTPlanStore(directory: root.appendingPathComponent("vault"),
                                                                 keys: OfflineKeys()), http: block)
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: block, personalRuntime: runtime)
        await app.initialize()
        if phone { app.initializePhoneDrawDefaults() }
        XCTAssertFalse(app.hasAvailableNextDrawingModel)
        let database = try app.auxiliaryDatabase()
        let quoted = "「月」（横0.1、縦0.2）に、半径0.03の青の円を1個置く。"
        let point = "画面の横0.4、縦0.5の位置に、半径0.03の青の円を1個置く。"
        let ranges = """
        Paper.
        Fill the background with white.
        Fill one gray pen dense flat square side length 0.4 at the left half (horizontal 0 to 1/2, vertical 0 to 1).
        Place one red pen dense flat circle diameter 0.12 at the upper left quarter (horizontal 0 to 1/2, vertical 0 to 1/2).
        """
        for source in [quoted, point, ranges] {
            let drawn = await app.drawNewDDL(source)
            XCTAssertTrue(drawn, app.errorText ?? app.status)
            let work = try XCTUnwrap(app.selectedWork)
            let saved = try await database.work(id: work.id)
            XCTAssertTrue(saved?.ddl?.contains(source) == true)
            XCTAssertFalse(work.svg.isEmpty)
            let layout = RefinementModel(work: work)
            await layout.initialize(app: app)
            await layout.generate(app: app, count: 1)
            if source == quoted {
                XCTAssertTrue(layout.candidates.isEmpty)
                XCTAssertEqual(layout.errorText, Recomposition.reasons["missing_placement_record"])
            } else {
                let option = try XCTUnwrap(layout.candidates.first, layout.errorText ?? layout.status)
                XCTAssertEqual(option.recomposition?.recomposed, source == ranges)
                XCTAssertEqual(option.work.ddl == work.ddl, source == point)
                XCTAssertNotEqual(option.work.compositionSeed, work.compositionSeed)
                XCTAssertFalse(option.work.svg.isEmpty)
            }
            layout.discardCandidates()
        }
        // A real hole must stop at the send boundary without using the default account.
        let savedCount = try await database.list().count
        let needsCompletion = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        let completed = await app.drawNewDDL(needsCompletion)
        XCTAssertFalse(completed)
        XCTAssertEqual(app.errorText, "補完が必要な部分は描かずに保存しました。ChatGPT にサインインしてモデルを選び、もう一度描いてください。")
        let finalCount = try await database.list().count
        // The core asks for a safe saved rendering before attempting completion for a standalone DDL.
        XCTAssertEqual(finalCount, savedCount + 1)
        // The same pending completion must not produce a private layout preview or a send claim.
        let routed = PersonalPlanRoutingTransport(ordinary: block, runtime: runtime)
        let host = PipelineHost(database: database, transport: routed)
        var request = try Bootstrap().request(inputMode: "ddl", source: needsCompletion, description: "",
            language: "en", catalogID: "default", canvasID: "square", seed: "42", wild: false,
            settings: await app.nextGenerationSettings(), derivationKind: "layout_change")
        request.saveHistory = false
        do {
            _ = try await host.generate(request) { progress in
                switch progress {
                case .providerAttempt, .saved: XCTFail("Unavailable model created an attempt or a saved work")
                case .changed(let view): XCTAssertNil(view.candidateWork); XCTAssertNil(view.svg)
                default: break
                }
            }
            XCTFail("Expected a missing connection")
        } catch let error as HostError {
            let hasPlan = request.providers.contains { $0.kind == .chatGPTPlan }
            XCTAssertEqual(error.code, hasPlan ? "chatgpt_not_connected" : "chatgpt_provider_selection_required")
            XCTAssertFalse(error.savedBeforeCompletion)
        }
        let actions = await block.actions, http = await block.http
        XCTAssertEqual(actions, 0)
        XCTAssertEqual(http, 0)
        await app.shutdownPersonalPlan()
    }

    func testModelAndRecordCopy() {
        let app = AppModel()
        let codes = ["provider_selection_required", "provider_not_found", "model_not_offered", "api_key_missing",
                     "provider_configuration_invalid", "provider_url_invalid", "chatgpt_operation_not_supported",
                     "chatgpt_not_connected", "chatgpt_session_changed", "chatgpt_unpublished",
                     "chatgpt_provider_selection_required", "chatgpt_session_pin_required", "chatgpt_session_pin_conflict"]
        for code in codes {
            app.display.preferences.language = "ja"
            let ja = app.failureMessage(HostError(code))
            app.display.preferences.language = "en"
            let en = app.failureMessage(HostError(code))
            XCTAssertNotEqual(ja, code)
            XCTAssertNotEqual(en, code)
            XCTAssertNotEqual(ja, en)
            if code.hasPrefix("chatgpt_") { XCTAssertTrue(ChatGPTStatusCopy.codes.contains(code)) }
        }
        let canvases = [CanvasOption(id: "square", name: "Square", widthRatio: 1, heightRatio: 1)]
        XCTAssertEqual(DrawPresentation.canvasRecord("square", canvases: canvases), "Square")
        XCTAssertEqual(DrawPresentation.canvasRecord("legacy", canvases: canvases), "legacy")
        XCTAssertNil(DrawPresentation.canvasRecord(nil, canvases: canvases))
        XCTAssertEqual(DrawPresentation.sketchGrain("fine", japanese: true), "細かく")
        XCTAssertEqual(DrawPresentation.sketchGrain("coarse", japanese: false), "Coarse")
        for japanese in [true, false] {
            XCTAssertTrue(DrawPresentation.sketchNote("fine", japanese: japanese).isEmpty)
            XCTAssertTrue(DrawPresentation.sketchNote("coarse", japanese: japanese).isEmpty)
            XCTAssertFalse(DrawPresentation.sketchNote("supplemented", japanese: japanese).isEmpty)
        }
        for lang in ["ja", "en"] {
            app.display.preferences.language = lang
            var saved = HostError("chatgpt_not_connected")
            saved.workIDBeforeCompletion = "saved-work"
            XCTAssertEqual(app.failureMessage(saved), lang == "en"
                ? "The work was saved without the parts that need completion. Sign in with ChatGPT, select a model and draw again."
                : "補完が必要な部分は描かずに保存しました。ChatGPT にサインインしてモデルを選び、もう一度描いてください。")
            XCTAssertEqual(app.failureMessage(HostError("saved_authoring_context_unavailable")),
                           app.display.localized(SavedWorkActionState.missingSavedConditionsReason))
            for (code, key) in [("chatgpt_unpublished", "chatgptModelUnpublished"), ("model_not_offered", "drawingModelUnavailable"),
                                ("api_key_missing", "drawingKeyMissingAdmin")] {
                XCTAssertEqual(app.failureMessage(HostError(code)), ServerTips.text(key, language: lang))
            }
        }
    }
}
