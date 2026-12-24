import XCTest
@testable import InkuHost
import InkuPersistence
@testable import InkuUI

@MainActor final class PhoneDrawStateTests: XCTestCase {
    func testTheWaitNamesACatalogOnlyOnceTheModelHasChosenIt() {
        let wait = PhoneDrawingWait(description: "sea", aspect: 1)
        wait.material = .object(["catalog": .string("ukiyoe")])
        XCTAssertNil(wait.chosenCatalogID, "a fixed catalog is no choice")
        for action in ["select_description_catalog", "select_image_catalog"] {
            wait.report = .object(["finished": .array([.object(["action": .string(action)])])])
            XCTAssertEqual(wait.chosenCatalogID, "ukiyoe")
        }
    }

    func testWaitCountsChangedScores() {
        let wait = PhoneDrawingWait(description: "", aspect: 1)
        func view(_ score: String) -> PipelineView {
            PipelineView(executionID: "fixture", variationID: "fixture", sequence: "1", revision: "1",
                         phase: "drawing", authority: "", origin: "", visibleDDL: nil,
                         scoreJSON: Data(score.utf8), renderedJSON: nil, svg: nil, savedWorkID: nil,
                         patchProposalJSON: nil, eventsJSON: Data("[]".utf8), busy: true,
                         interruptedProvider: false, description: "", configurationJSON: Data("{}".utf8),
                         documentJSON: nil, deliveryJSON: nil, promptJSON: nil, holeIDs: [],
                         candidateWork: nil, providerMetrics: [])
        }
        let first = view(#"{"instructions":[{},{}]}"#)
        wait.receive(.changed(first), at: .now)
        XCTAssertEqual(wait.commandCount, 2)
        wait.receive(.changed(first), at: .now)
        XCTAssertEqual(wait.commandCount, 2)
        wait.receive(.changed(view(#"{"instructions":[{},{},{}]}"#)), at: .now)
        XCTAssertEqual(wait.commandCount, 3)
    }
    func testCompletionBannerFollowsTheSavedWorkAndClearsAtLifecycleBoundaries() {
        let banner = PhoneDrawingBanner.next(nil, for: .saved(id: "first", watching: false))
        XCTAssertEqual(banner, "first")
        XCTAssertEqual(PhoneDrawingBanner.next(banner, for: .opened("another")), banner)
        XCTAssertNil(PhoneDrawingBanner.next(banner, for: .opened("first")))
        XCTAssertNil(PhoneDrawingBanner.next(banner, for: .started))
        XCTAssertNil(PhoneDrawingBanner.next(banner, for: .stopped))
        XCTAssertNil(PhoneDrawingBanner.next(banner, for: .failed))
        XCTAssertNil(PhoneDrawingBanner.next(banner, for: .saved(id: "second", watching: true)))
    }
    func testEveryStateAndPriority() {
        var cases: [(PhoneDrawState.Facts, PhoneDrawState)] = []
        func add(_ expected: PhoneDrawState, _ mutate: (inout PhoneDrawState.Facts) -> Void) {
            var f = PhoneDrawState.Facts(); mutate(&f); cases.append((f, expected))
        }
        add(.noConnection) { $0.hasConnection = false }
        add(.keyMissing) { $0.keyMissing = true }
        add(.signIn) { $0.chatGPTSelected = true; $0.signedIn = false }
        add(.modelUnavailable) { $0.modelAvailable = false }
        add(.empty) { _ in }
        add(.editing) { $0.editing = true }
        add(.drawing) { $0.activeRun = true; $0.drawing = true }
        add(.otherRun) { $0.activeRun = true }
        add(.needsReview) { $0.needsReview = true }
        add(.completedHere) { $0.completedHere = true }
        add(.completedElsewhere) { $0.completedElsewhere = true }
        add(.stopped) { $0.stopped = true }
        add(.stoppedInBackground) { $0.stoppedInBackground = true; $0.failed = true }
        add(.failed) { $0.failed = true }
        for (facts, expected) in cases { XCTAssertEqual(PhoneDrawState.resolve(facts), expected) }
    }

    func testPhoneInitialDefaultsAndSignInChoice() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-defaults-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let release = app.drawDefaults
        app.initializePhoneDrawDefaults()
        XCTAssertEqual(app.drawDefaults["describe"]?.route, release["describe"]?.route)
        XCTAssertEqual(app.drawDefaults["describe"]?.route, "read_and_draw")
        XCTAssertEqual(app.drawDefaults["describe"]?.models.stage1, "chatgpt:gpt-6.1-terra")
        XCTAssertEqual(app.drawDefaults["describe"]?.models.stage2, "chatgpt:gpt-6.1-terra")
        XCTAssertEqual(app.drawDefaults["describe"]?.canvasAspect, release["describe"]?.canvasAspect)
        XCTAssertEqual(app.drawDefaults["image"], release["image"])
        XCTAssertTrue(AppModel.shouldAdoptPhoneChatGPTDefault(available: false, keyMissing: false, candidateInCatalog: true))
        XCTAssertTrue(AppModel.shouldAdoptPhoneChatGPTDefault(available: true, keyMissing: true, candidateInCatalog: true))
        XCTAssertFalse(AppModel.shouldAdoptPhoneChatGPTDefault(available: true, keyMissing: false, candidateInCatalog: true))
        XCTAssertFalse(AppModel.shouldAdoptPhoneChatGPTDefault(available: false, keyMissing: false, candidateInCatalog: false))
    }

    // Failure: the catalog loses the preferred model and the iPhone has no default to start from.
    func testPhoneChatGPTDefaultFallsBackToTheCatalog() {
        let sol = ChatGPTPlanModel(id: "gpt-6.1-sol", label: "Sol"), terra = ChatGPTPlanModel(id: PhoneChatGPTDefault.preferredModelID, label: "Terra")
        let vision = ChatGPTPlanModel(id: "vision-only", label: "V")
        let purposes: (String) -> [String] = { $0 == "vision-only" ? ["vision"] : ["llm", "vision"] }
        XCTAssertEqual(PhoneChatGPTDefault.pick([sol, terra], purposes: purposes, wanted: "llm")?.id, PhoneChatGPTDefault.preferredModelID)
        XCTAssertEqual(PhoneChatGPTDefault.pick([vision, sol], purposes: purposes, wanted: "llm")?.id, "gpt-6.1-sol")
        XCTAssertNil(PhoneChatGPTDefault.pick([vision], purposes: purposes, wanted: "llm"))
        XCTAssertNil(PhoneChatGPTDefault.pick([], purposes: purposes, wanted: "llm"))
    }

    func testPhoneDrawingUsesDefaultsAndPreservesWorkspace() async throws {
        let (app, root) = try await configuredDrawingApp(transport: PhoneDrawFixture())
        defer { try? FileManager.default.removeItem(at: root) }
        try? await app.selectSharedDrawingModel("fixture:model"); app.selectDrawRoute("stages"); app.sketchMode = "off"
        // Core 8be980267 made the default catalog "auto"; the fixture does not answer the catalog selection send.
        app.catalogMode = "fixed"
        app.descriptionText = "a red circle"; await app.generate()
        let original = try XCTUnwrap(app.selectedWorkID)
        app.descriptionText = "draft"; app.ddlText = "other draft"; app.activeDrawTab = "image"
        let selections = app.drawSelections
        let request = try app.requestForPhoneDescription("a blue circle")
        XCTAssertNil(request.parentWorkID); XCTAssertEqual(request.derivationKind, "new")
        XCTAssertEqual(request.models.stage1Model, "fixture:model")
        XCTAssertEqual(try ExactJSON(data: request.renderOptions)["wild"].bool, true)
        app.phoneDrawText = "a blue circle"
        let result = await app.drawPhoneDescription()
        XCTAssertNotNil(result); XCTAssertNotEqual(result?.id, original)
        XCTAssertEqual(app.phoneDrawingWait?.completion?.id, result?.id)
        XCTAssertEqual(app.phoneDrawText, "")
        XCTAssertEqual(app.phoneDrawingWait?.description, "a blue circle")
        XCTAssertNotNil(app.phoneDrawingWait?.report["finished"].array?.first)
        XCTAssertEqual(app.selectedWorkID, original); XCTAssertEqual(app.descriptionText, "draft")
        XCTAssertEqual(app.ddlText, "other draft"); XCTAssertEqual(app.activeDrawTab, "image")
        XCTAssertEqual(app.drawSelections, selections)
        let work = try XCTUnwrap(result)
        let lookup = await app.phoneAssemblyContext(work.id)
        let context = try XCTUnwrap(lookup)
        let earlyBytes = try XCTUnwrap(app.phoneDrawingWait?.assemblyRequest)
        var early = try ExactJSON(data: PhoneDrawingAssembly.previewRequest(earlyBytes))
        let saved = try ExactJSON(data: PhoneDrawingAssembly.animationRequest(work: work, context: context))
        XCTAssertEqual(early["saved_svg"].string, "")
        early["saved_svg"] = saved["saved_svg"]
        let earlyObject = try XCTUnwrap(JSONSerialization.jsonObject(with: early.data) as? NSDictionary)
        let savedObject = try XCTUnwrap(JSONSerialization.jsonObject(with: saved.data) as? NSDictionary)
        XCTAssertEqual(earlyObject, savedObject)
        let frames = try PhoneDrawingAssembly.frames(work: work, context: context, pixels: 120)
        XCTAssertGreaterThan(frames.count, 2)
        XCTAssertEqual(frames.first?.image.width, 120)
        XCTAssertTrue(frames.contains { !$0.lines.isEmpty })
    }

    func testPhoneRequestTrimsDescriptionWithCoreWhitespace() async throws {
        let (app, root) = try await configuredDrawingApp(transport: PhoneDrawFixture())
        defer { try? FileManager.default.removeItem(at: root) }
        let request = try app.requestForPhoneDescription("\u{FEFF}　\u{200B}snow\u{200B}　\u{FEFF}")
        guard case .description(let text, _, _) = request.authoring else { return XCTFail("Expected description request") }
        XCTAssertEqual(text, "\u{200B}snow\u{200B}")
        XCTAssertEqual(request.description, text)
    }

    func testPhoneSketchPendingDoesNotShowFailure() async throws {
        let transport = PhonePendingSketchFixture()
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-sketch-pending-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                        models: [.init(id: "model", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:model"; defaults["describe"]?.models.stage2 = "fixture:model"
        defaults["describe"]?.route = "stages"; defaults["describe"]?.sketch = "on"
        // Core 8be980267 made the default catalog "auto"; the fixture does not answer the catalog selection send.
        defaults["describe"]?.catalog.mode = "fixed"
        try app.saveDrawDefaults(defaults)
        app.phoneDrawText = "a crane in a marsh"
        let drawing = Task { await app.drawPhoneDescription() }
        defer { Task { await transport.finishSketch() } }
        for _ in 0..<100 where app.phoneDrawingWait?.material["sketch_state"].string != "pending" {
            try await Task.sleep(for: .milliseconds(10))
        }
        let wait = try XCTUnwrap(app.phoneDrawingWait)
        XCTAssertEqual(wait.material["sketch_state"].string, "pending")
        XCTAssertEqual(wait.material["sketch"], .null)
        XCTAssertNil(wait.failure)
        XCTAssertTrue(wait.running)
        await transport.finishSketch()
        let result = await drawing.value
        let saved = try XCTUnwrap(result)
        XCTAssertEqual(saved.sketchState, "supplemented")
        XCTAssertEqual(saved.sketchText, "a wide marsh")
    }

    func testPhoneSafeSaveDoesNotFinishWhileCompletionIsPending() async throws {
        let transport = PhonePendingCompletionFixture()
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-safe-save-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                        models: [.init(id: "model", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:model"; defaults["describe"]?.models.stage2 = "fixture:model"
        defaults["describe"]?.route = "stages"; defaults["describe"]?.sketch = "off"
        try app.saveDrawDefaults(defaults)
        var request = try app.requestForPhoneDescription("orange circles at the bottom right")
        request.authoring = .directDDL("scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).")
        let requestSnapshot = request
        let database = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: database, transport: transport)
        let wait = PhoneDrawingWait(description: "orange circles", aspect: 1)
        let drawing = Task {
            try await host.generate(requestSnapshot, onStarted: nil, phoneProcess: true) { progress in
                Task { @MainActor in wait.receive(progress, at: .now) }
            }
        }
        defer { Task { await transport.finishCompletion() } }
        for _ in 0..<200 {
            if await transport.waiting { break }
            try await Task.sleep(for: .milliseconds(10))
        }
        let waiting = await transport.waiting
        XCTAssertTrue(waiting)
        // The state the next assertions read: the execution is already saved while the completion is held.
        var held = try await database.list()
        for _ in 0..<200 where held.isEmpty {
            try await Task.sleep(for: .milliseconds(10)); held = try await database.list()
        }
        XCTAssertFalse(held.isEmpty)
        XCTAssertTrue(wait.running)
        XCTAssertNil(wait.completion)
        XCTAssertNil(wait.failure)
        let works = try await database.list()
        XCTAssertFalse(works.isEmpty)
        await transport.finishCompletion()
        let result = try await drawing.value
        XCTAssertNil(wait.completion)
        XCTAssertEqual(result.phase, "awaiting_patch_approval")
        XCTAssertNotNil(result.patchProposalJSON)
    }

    func testFailedPhoneDrawingKeepsTheDescription() async throws {
        let (app, root) = try await configuredDrawingApp(transport: PhoneDrawFixture(fails: true))
        defer { try? FileManager.default.removeItem(at: root) }
        app.phoneDrawText = "a blue circle"

        let result = await app.drawPhoneDescription()

        XCTAssertNil(result)
        XCTAssertNil(app.phoneDrawingWait?.completion)
        XCTAssertNotNil(app.phoneDrawFailure)
        XCTAssertEqual(app.phoneDrawText, "a blue circle")
    }

    func testSavedPhoneDrawingKeepsTextEditedDuringTheRun() async throws {
        let transport = PhoneDrawFixture()
        let (app, root) = try await configuredDrawingApp(transport: transport)
        defer { try? FileManager.default.removeItem(at: root) }
        app.phoneDrawText = "a blue circle"
        await transport.onDraw { [weak app] in
            app?.phoneDrawText = "the next drawing"
            app?.phoneDrawingWait?.visible = false
        }

        let result = await app.drawPhoneDescription()

        let saved = try XCTUnwrap(result)
        XCTAssertEqual(app.phoneDrawingWait?.completion?.id, saved.id)
        XCTAssertEqual(app.phoneDrawingWait?.description, "a blue circle")
        XCTAssertEqual(app.phoneDrawText, "the next drawing")
    }

    private func configuredDrawingApp(transport: PhoneDrawFixture) async throws -> (AppModel, URL) {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-draw-\(UUID())")
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                        models: [.init(id: "model", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:model"; defaults["describe"]?.models.stage2 = "fixture:model"
        defaults["describe"]?.route = "stages"; defaults["describe"]?.sketch = "off"; defaults["describe"]?.wild = "on"
        // Core 8be980267 made the default catalog "auto"; the fixture does not answer the catalog selection send.
        defaults["describe"]?.catalog.mode = "fixed"
        try app.saveDrawDefaults(defaults)
        return (app, root)
    }
}

private actor PhonePendingCompletionFixture: ProviderTransport {
    private var waiter: CheckedContinuation<Void, Never>?
    private var released = false
    private(set) var waiting = false
    func finishCompletion() { released = true; waiter?.resume(); waiter = nil }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        if value["tag"].string == "complete_visible_ddl_holes" {
            waiting = true
            if !released { await withCheckedContinuation { waiter = $0 } }
            let message = try ExactJSON(data: Data(try value["payload"]["prompt"].requiredString("message").utf8))
            guard let hole = message["selected_holes"].array?.first, let id = hole["id"].string, let source = hole["source"].string else { throw HostError("completion_fixture_missing_hole") }
            let replacement = source.replacingOccurrences(of: " randomly", with: "")

            let response: ExactJSON = .object(["results": .array([.object(["id": .string(id), "status": .string("proposed"), "replacement": .string(replacement)])])])
            return ExactJSON.object(["tag": .string("visible_ddl_hole_patch_generated"), "identity": value["identity"],
                "response": .string(response.text), "elapsed_ms": .string("1")]).data
        }
        return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
            "response": .string(#"{"normalized_ddl":"scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."}"#), "elapsed_ms": .string("1")]).data
    }
}

private actor PhonePendingSketchFixture: ProviderTransport {
    private var sketchWaiter: CheckedContinuation<Void, Never>?
    private var released = false
    func finishSketch() { released = true; sketchWaiter?.resume(); sketchWaiter = nil }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        if value["tag"].string == "generate_sketch" {
            if !released { await withCheckedContinuation { sketchWaiter = $0 } }
            return ExactJSON.object(["tag": .string("sketch_generated"), "identity": value["identity"],
                "response": .string(#"{"sketch":"a wide marsh"}"#), "elapsed_ms": .string("1")]).data
        }
        return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
            "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
    }
}

private actor PhoneDrawFixture: ProviderTransport {
    private let fails: Bool
    private var beforeResponse: (@MainActor @Sendable () -> Void)?

    init(fails: Bool = false) { self.fails = fails }

    func onDraw(_ edit: @escaping @MainActor @Sendable () -> Void) { beforeResponse = edit }

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        if fails { throw HostError("description_ddl_failed") }
        await beforeResponse?()
        let value = try ExactJSON(data: action)
        return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
            "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5.\nplace one blue circle at horizontal 0.2, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
    }
}
