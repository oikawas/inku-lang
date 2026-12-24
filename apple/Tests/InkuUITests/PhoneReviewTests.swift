import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The review window is the only way out of a drawing that waits for the author: after each of its exits the next
/// picture can be drawn. A fixture answers for the provider.
@MainActor final class PhoneReviewTests: XCTestCase {
    private static let hole = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."

    private func makeApp(_ transport: ReviewFixture) async throws -> (AppModel, URL) {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-review-\(UUID())")
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        app.usesDrawDefaults = true
        await app.initialize()
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                        models: [.init(id: "model", purposes: ["llm"]), .init(id: "other", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:model"; defaults["describe"]?.models.stage2 = "fixture:model"
        defaults["describe"]?.route = "stages"; defaults["describe"]?.sketch = "off"
        // The fixture does not answer the catalog selection.
        defaults["describe"]?.catalog.mode = "fixed"
        try app.saveDrawDefaults(defaults)
        return (app, root)
    }

    /// Draws once into a review and opens its window, as the band does. The instructions are given directly: a model's
    /// own are checked before they reach the completion.
    private func openReview(_ app: AppModel, _ ddl: String) async throws -> PhoneReviewStage {
        app.phoneDrawText = "orange circles"
        await app.runPhoneDrawing(PhoneDrawingWait(description: app.phoneDrawText, aspect: 1)) {
            var request = try app.requestForPhoneDescription(app.phoneDrawText)
            request.authoring = .directDDL(ddl)
            return request
        }
        XCTAssertTrue(app.phoneNeedsReview)
        XCTAssertNil(app.phoneDrawFailure)
        XCTAssertEqual(app.phoneBands.last, .review)
        // Closed without an answer, the band keeps it and nothing else is drawn.
        app.openPhonePendingReview()
        XCTAssertEqual(app.phoneBands.last, .review)
        app.phoneDrawText = "orange circles"
        let blocked = await app.drawPhoneDescription()
        XCTAssertNil(blocked)
        return app.phoneReviewStage
    }

    private func drawNext(_ app: AppModel, _ transport: ReviewFixture, file: StaticString = #filePath, line: UInt = #line) async {
        XCTAssertFalse(app.phoneNeedsReview, file: file, line: line)
        XCTAssertFalse(app.phoneBands.contains(.review), file: file, line: line)
        await transport.set(.fails)
        app.phoneDrawText = "a red circle"
        let work = await app.drawPhoneDescription()
        XCTAssertNotNil(work, file: file, line: line)
    }

    func testAProposalTakenOrLeftLetsTheNextPictureBeDrawn() async throws {
        for approve in [true, false] {
            let transport = ReviewFixture(completion: .proposes)
            let (app, root) = try await makeApp(transport)
            defer { try? FileManager.default.removeItem(at: root) }
            let stage = try await openReview(app, Self.hole)
            XCTAssertEqual(stage, .proposal)
            let problem = await app.answerPhoneReview(approve: approve)
            XCTAssertNil(problem)
            XCTAssertNil(app.patchReview)
            XCTAssertNotNil(app.phoneReviewSavedID)
            let work = await app.finishPhoneReview()
            XCTAssertEqual(work?.ddl?.contains("randomly"), !approve)
            XCTAssertEqual(app.selectedWorkID, work?.id)
            XCTAssertEqual(app.phoneDrawText, "", "the words of a saved work are not drawn again")
            await drawNext(app, transport)
        }
    }

    func testAnUnansweredProposalStillHasAWayOut() async throws {
        let transport = ReviewFixture(completion: .proposes)
        let (app, root) = try await makeApp(transport)
        defer { try? FileManager.default.removeItem(at: root) }
        _ = try await openReview(app, Self.hole)
        _ = await app.finishPhoneReview()
        await drawNext(app, transport)
    }

    func testUnfilledPartsCloseWithTheSavedWork() async throws {
        let transport = ReviewFixture(completion: .unresolved)
        let (app, root) = try await makeApp(transport)
        defer { try? FileManager.default.removeItem(at: root) }
        let stage = try await openReview(app, Self.hole)
        XCTAssertEqual(stage, .issues)
        let work = await app.finishPhoneReview()
        XCTAssertNotNil(work)
        await drawNext(app, transport)
    }

    func testInstructionsThatCannotBeDrawnLeaveTheWords() async throws {
        let transport = ReviewFixture(completion: .fails)
        let (app, root) = try await makeApp(transport)
        defer { try? FileManager.default.removeItem(at: root) }
        let stage = try await openReview(app, "qwzx.")
        XCTAssertEqual(stage, .undrawable)
        XCTAssertNil(app.phoneReviewSavedID)
        XCTAssertNotNil(app.phoneReviewReason)
        let work = await app.finishPhoneReview()
        XCTAssertNil(work)
        XCTAssertEqual(app.phoneDrawText, "orange circles")
        await drawNext(app, transport)
    }

    func testAStoppedDrawingLeavesTheWordsAndLetsTheNextBeDrawn() async throws {
        for away in [false, true] {
            let transport = ReviewFixture(completion: .waits)
            let (app, root) = try await makeApp(transport)
            defer { try? FileManager.default.removeItem(at: root) }
            app.phoneDrawText = "orange circles"
            let drawing = Task { await app.drawPhoneDescription() }
            for _ in 0..<500 {
                if await transport.waiting { break }
                try await Task.sleep(for: .milliseconds(10))
            }
            XCTAssertEqual(app.phoneBands, [.drawing])
            if away { app.markPhoneBackgroundStop(); await app.stopEveryRun() } else { await app.stopPhoneDrawing() }
            let work = await drawing.value
            XCTAssertNil(work)
            XCTAssertEqual(app.phoneDrawText, "orange circles")
            XCTAssertEqual(app.phoneBands, away ? [.failed(reason: app.display.localized("アプリを離れている間に、描画が止まりました。"), photo: false)] : [])
            await drawNext(app, transport)
        }
    }

    // Failure: the conditions of the work opened last, which the iPhone does not show, are used for the next one.
    func testOpeningAWorkDoesNotMoveTheConditionsOfTheNext() async throws {
        let transport = ReviewFixture(completion: .fails)
        let (app, root) = try await makeApp(transport)
        defer { try? FileManager.default.removeItem(at: root) }
        app.phoneDrawText = "a red circle"
        let drawn = await app.drawPhoneDescription()
        let work = try XCTUnwrap(drawn)
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:other"; defaults["describe"]?.models.stage2 = "fixture:other"
        defaults["describe"]?.route = "read_and_draw"; defaults["describe"]?.placement = "numbers"
        try app.saveDrawDefaults(defaults)
        app.display.preferences.autoTitle = true

        await app.selectWork(work)

        XCTAssertEqual(app.drawSelections["describe"]?.route, "stages")
        for tab in ["describe", "batch_text"] {
            app.activeDrawTab = tab
            XCTAssertEqual(app.nextDrawingModelReference, "fixture:other")
            XCTAssertTrue(app.hasAvailableNextDrawingModel)
            let edit = try await app.makeSavedWorkEditRequest(work: work, mode: .description, description: "a blue circle")
            XCTAssertEqual(edit.drawRoute, "read_and_draw")
            XCTAssertEqual(edit.models.stage1Model, "fixture:other")
        }
        XCTAssertEqual(try app.requestForPhoneDescription("a blue circle").autoTitle, false)
        app.usesDrawDefaults = false
        app.activeDrawTab = "describe"
        XCTAssertEqual(app.drawRoute, "stages")
        XCTAssertEqual(try app.requestForPhoneDescription("a blue circle").autoTitle, true)
    }

    func testStoryScenesFollowWhatTheWorkRecorded() async throws {
        let transport = ReviewFixture(completion: .fails)
        let (app, root) = try await makeApp(transport)
        defer { try? FileManager.default.removeItem(at: root) }
        app.phoneDrawText = "a red circle, a blue one"
        let drawn = await app.drawPhoneDescription()
        let work = try XCTUnwrap(drawn)
        let lookup = await app.phoneAssemblyContext(work.id)
        var context = try XCTUnwrap(lookup)
        XCTAssertEqual(PhoneDrawingStory(work: work, context: context).scenes, [.source, .instructions, .picture])
        context.descriptionDDL = Data(#"{"composition":{"answer":{"things":[{"what":"blue","quote":"a blue one"},{"what":"red","quote":"a red circle"},{"what":"red","quote":"a red circle"}]}}}"#.utf8)
        let phrased = PhoneDrawingStory(work: work, context: context)
        XCTAssertEqual(phrased.scenes, [.source, .phrases, .instructions, .picture])
        XCTAssertEqual(phrased.phrases, ["a red circle", "a blue one"])
        XCTAssertEqual(PhoneDrawingStory(work: work, context: nil).scenes, [.source, .instructions, .picture])
        let bare = SavedWork(id: "bare", at: 0, input: "", score: "{}", svg: "")
        XCTAssertEqual(PhoneDrawingStory(work: bare, context: nil).scenes, [.picture])
        XCTAssertEqual(PhoneDrawingStory(work: bare, context: nil, fromPhoto: true).scenes, [.source, .picture])
        let total = phrased.scenes.map(PhoneDrawingStory.duration).reduce(PhoneDrawingAssembly.frameInterval(count: 8) * 8, +)
        XCTAssertLessThanOrEqual(total, .seconds(11))
    }

    func testAnExcerptShowsEveryTitledPart() {
        let lines = PhoneDrawingStory.excerpt("「Snow」\none.\ntwo.\nthree.\n\n「Camellia」\nfour.\nfive.", limit: 6)
        XCTAssertEqual(lines.map(\.text), ["Snow", "one.", "two.", "Camellia", "four.", "five."])
        XCTAssertEqual(lines.filter(\.isTitle).map(\.text), ["Snow", "Camellia"])
        XCTAssertEqual(PhoneDrawingStory.excerpt("one.\ntwo.\nthree.", limit: 2).map(\.text), ["one.", "two."])
    }
}

private actor ReviewFixture: ProviderTransport {
    enum Completion { case proposes, unresolved, fails, waits }
    private(set) var waiting = false
    private var completion: Completion
    init(completion: Completion) { self.completion = completion }
    func set(_ completion: Completion) { self.completion = completion }

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        if completion == .waits { waiting = true; try await Task.sleep(for: .seconds(60)) }
        let value = try ExactJSON(data: action)
        if value["tag"].string == "complete_visible_ddl_holes" {
            if completion == .fails { throw HostError("provider_failed") }
            let message = try ExactJSON(data: Data(try value["payload"]["prompt"].requiredString("message").utf8))
            guard let hole = message["selected_holes"].array?.first, let id = hole["id"].string,
                  let source = hole["source"].string else { throw HostError("completion_fixture_missing_hole") }
            let item: ExactJSON = completion == .unresolved
                ? .object(["id": .string(id), "status": .string("unresolved"), "reason": .string("unsupported")])
                : .object(["id": .string(id), "status": .string("proposed"),
                           "replacement": .string(source.replacingOccurrences(of: " randomly", with: ""))])
            return ExactJSON.object(["tag": .string("visible_ddl_hole_patch_generated"), "identity": value["identity"],
                "response": .string(ExactJSON.object(["results": .array([item])]).text), "elapsed_ms": .string("1")]).data
        }
        return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
            "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
    }
}
