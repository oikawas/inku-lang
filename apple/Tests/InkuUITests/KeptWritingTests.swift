import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// After each way to draw: what was drawn from is no writing left over, and the other boxes keep what the author wrote.
@MainActor final class KeptWritingTests: XCTestCase {
    private static let ddl = "place one blue circle at horizontal 0.5, vertical 0.5."
    static let hole = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
    private var root: URL!

    override func setUp() async throws { root = FileManager.default.temporaryDirectory.appendingPathComponent("kept-writing-\(UUID())") }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func makeApp(_ transport: WritingFixture = WritingFixture(), phone: Bool = false) async throws -> AppModel {
        try await WritingFixture.app(root: root, transport: transport, phone: phone)
    }

    private func picture() -> PreparedImageInput {
        let context = CGContext(data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 0,
                                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        let data = NSMutableData()
        let destination = CGImageDestinationCreateWithData(data, "public.jpeg" as CFString, 1, nil)!
        CGImageDestinationAddImage(destination, context.makeImage()!, nil)
        CGImageDestinationFinalize(destination)
        return try! ImageInput.prepare(data as Data)
    }

    private func drawDescription(_ app: AppModel, _ text: String = "a red circle") async throws -> SavedWork {
        app.inputMode = "description"; app.descriptionText = text
        await app.generate()
        XCTAssertNil(app.errorText)
        return try XCTUnwrap(app.selectedWork)
    }

    func testADescriptionThatIsSavedIsNoWritingLeftOver() async throws {
        let app = try await makeApp()
        XCTAssertEqual(app.unfinishedWriting(), [])
        app.placeExampleDescription("山の向こうに月が昇る")
        XCTAssertEqual(app.unfinishedWriting(), [], "the example is the app's")
        app.descriptionText = "a red circle"
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        app.setImageInput(picture(), fileName: "a.jpg", automaticProvenance: "auto")
        XCTAssertEqual(app.unfinishedWriting(), [.description, .picture])
        app.setImageProvenanceFromUser("author note")
        let work = try await drawDescription(app)
        XCTAssertEqual(app.descriptionText, work.effectiveSourceText)
        XCTAssertEqual(app.unfinishedWriting(), [.sourceNote, .picture], "the picture tab was not drawn")
        XCTAssertEqual(app.imageProvenance, "author note")
        // A work without a picture leaves that tab; its texts replace the others.
        app.descriptionText = "unsaved"; app.setDdlBoxText("unsaved ddl", for: work)
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions, .sourceNote, .picture])
        await app.selectWork(work)
        XCTAssertEqual(app.unfinishedWriting(), [.sourceNote, .picture])
        XCTAssertEqual(app.ddlBoxText(for: work), work.ddl)
    }

    func testAPictureIsDrawnAndTheDescriptionStays() async throws {
        let app = try await makeApp()
        app.descriptionText = "still writing"
        app.activeDrawTab = "image"; app.selectImageVisionModel("fixture:model"); app.catalogMode = "fixed"; app.inputMode = "image"
        app.setImageInput(picture(), fileName: "a.jpg", automaticProvenance: "auto")
        app.setImageProvenanceFromUser("author note")
        await app.generate()
        XCTAssertNil(app.errorText); XCTAssertNotNil(app.savedImageDDL, app.status)
        XCTAssertNil(app.imageInput)
        XCTAssertEqual(app.imageProvenance, "author note")
        XCTAssertEqual(app.descriptionText, "still writing")
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        let imageWork = try XCTUnwrap(app.selectedWork)
        app.setImageInput(picture(), fileName: "b.jpg", automaticProvenance: "b")
        await app.selectWork(imageWork)
        XCTAssertNil(app.imageInput, "a picture's work takes the tab")
        XCTAssertEqual(app.unfinishedWriting(), [])
    }

    func testInstructionsAreDrawnFromTheBoxAndFromElsewhere() async throws {
        let app = try await makeApp()
        let parent = try await drawDescription(app)
        app.descriptionText = "still writing"
        app.setDdlBoxText(Self.ddl, for: parent)
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
        // Another text (the one before a review) is not the box's.
        let other = await app.drawEditedDDL(work: parent, source: "place one green circle at horizontal 0.5, vertical 0.5.", paperID: nil, forceEdit: true)
        XCTAssertTrue(other, app.errorText ?? "")
        let sibling = try XCTUnwrap(app.selectedWork)
        XCTAssertNotEqual(sibling.id, parent.id)
        XCTAssertEqual(app.ddlBoxText(for: sibling), Self.ddl, "the edit goes on on the work now shown")
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
        let own = await app.drawEditedDDL(work: sibling, source: Self.ddl, paperID: nil)
        XCTAssertTrue(own, app.errorText ?? "")
        let child = try XCTUnwrap(app.selectedWork)
        XCTAssertEqual(app.ddlBoxText(for: child), child.ddl)
        XCTAssertEqual(app.descriptionText, "still writing")
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        // The editor of a work that is not shown leaves the displayed work's box.
        app.setDdlBoxText("place one white circle at horizontal 0.5, vertical 0.5.", for: child)
        let elsewhere = await app.drawEditedDDL(work: parent, source: Self.ddl, paperID: nil, presentation: .editor)
        XCTAssertTrue(elsewhere, app.errorText ?? "")
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
        // New instructions take both: the author was asked.
        let new = await app.drawNewDDL(Self.ddl)
        XCTAssertTrue(new, app.errorText ?? "")
        XCTAssertEqual(app.unfinishedWriting(), [])
        XCTAssertEqual(app.descriptionText, app.selectedWork?.effectiveSourceText)
    }

    func testARunFromAWindowLeavesEveryBox() async throws {
        let app = try await makeApp()
        let parent = try await drawDescription(app)
        app.descriptionText = "still writing"; app.setDdlBoxText(Self.ddl, for: parent)
        let request = try await app.makeSavedWorkEditRequest(work: parent, mode: .description, description: "a blue circle")
        _ = await app.runAutomation(request: request)
        XCTAssertNotEqual(app.selectedWorkID, parent.id)
        XCTAssertEqual(app.descriptionText, "still writing")
        XCTAssertEqual(app.selectedWork.map(app.ddlBoxText), Self.ddl)
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
        // The demo asks about the instructions before it starts.
        app.setDdlBoxText(Self.ddl, for: try XCTUnwrap(app.selectedWork))
        _ = await app.runAutomation(request: request, writing: .demo)
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        await app.showSavedRefinement(parent)
        XCTAssertEqual(app.selectedWorkID, parent.id)
        XCTAssertEqual(app.unfinishedWriting(), [.description])
    }

    func testAnAnswerGoesOnWithTheBoxesOfItsRun() async throws {
        // Nothing of the instructions can be drawn: they stay to be edited.
        let undrawn = try await makeApp()
        let start = try await drawDescription(undrawn, "start")
        undrawn.setDdlBoxText("qwzx.", for: start)
        _ = await undrawn.drawEditedDDL(work: start, source: "qwzx.", paperID: nil)
        XCTAssertEqual(undrawn.selectedWorkID, start.id)
        XCTAssertEqual(undrawn.unfinishedWriting(), [.instructions])
        try? FileManager.default.removeItem(at: root)
        // A part is left out: the rest is saved first, and the answer makes its child.
        let app = try await makeApp(WritingFixture(completion: .proposes))
        let parent = try await drawDescription(app, "start")
        app.setDdlBoxText(Self.hole, for: parent)
        _ = await app.drawEditedDDL(work: parent, source: Self.hole, paperID: nil)
        let partial = try XCTUnwrap(app.selectedWork)
        XCTAssertNotEqual(partial.id, parent.id); XCTAssertNotNil(app.patchReview)
        XCTAssertEqual(app.unfinishedWriting(), [])
        app.setDdlBoxText(Self.ddl, for: partial)
        await app.approvePatch()
        XCTAssertNotEqual(app.selectedWorkID, partial.id)
        XCTAssertEqual(app.unfinishedWriting(), [.instructions])
    }

    func testAFailedOrStoppedDrawingLeavesTheWords() async throws {
        let transport = WritingFixture(completion: .waits)
        let app = try await makeApp(transport)
        app.inputMode = "description"; app.descriptionText = "a red circle"
        let drawing = Task { await app.generate() }
        for _ in 0..<500 { if await transport.waiting { break }; try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertEqual(app.unfinishedWriting(), [], "it becomes a work")
        XCTAssertEqual(app.unfinishedWriting(countingSent: true), [.description], "unless the app ends")
        await app.cancel()
        await drawing.value
        XCTAssertEqual(app.descriptionText, "a red circle")
        XCTAssertEqual(app.unfinishedWriting(), [.description])
    }

    func testAWorkSavedWhileAnotherIsShownSettlesItsWords() async throws {
        let transport = WritingFixture()
        let app = try await makeApp(transport)
        let first = try await drawDescription(app)
        app.newWork()
        app.selectDrawRoute("stages"); app.sketchMode = "off"; app.catalogMode = "fixed"
        app.descriptionText = "a blue square"
        await transport.set(.waits)
        let drawing = Task { await app.generate() }
        for _ in 0..<500 { if await transport.waiting { break }; try await Task.sleep(for: .milliseconds(10)) }
        await app.selectWork(first)
        app.descriptionText = "a third"
        await transport.release()
        await drawing.value
        XCTAssertEqual(app.selectedWorkID, first.id)
        XCTAssertEqual(app.descriptionText, "a third")
        XCTAssertEqual(app.unfinishedWriting(), [.description])
    }

    func testNewEmptiesItsOwnTab() async throws {
        let app = try await makeApp()
        let work = try await drawDescription(app)
        func fill() async {
            await app.selectWork(work)
            app.descriptionText = "still writing"; app.setDdlBoxText(Self.ddl, for: work)
            app.setImageInput(picture(), fileName: "a.jpg", automaticProvenance: "auto"); app.setImageProvenanceFromUser("note")
        }
        await fill()
        app.newWork(resetTab: "describe")
        XCTAssertEqual(app.descriptionText, "")
        XCTAssertEqual(app.unfinishedWriting(), [.sourceNote, .picture])
        await fill()
        app.newWork(resetTab: "image")
        XCTAssertNil(app.imageInput); XCTAssertEqual(app.imageProvenance, "")
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        await fill()
        app.newWork(resetTab: "batch_text")
        XCTAssertEqual(app.unfinishedWriting(), [.description, .sourceNote, .picture])
        XCTAssertNil(app.selectedWork)
        // A new starting point empties nothing.
        await fill()
        app.detachLineage()
        XCTAssertNil(app.selectedWork)
        XCTAssertEqual(app.ddlText, Self.ddl)
        XCTAssertEqual(app.instructionsBox?.workID, nil)
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions, .sourceNote, .picture])
    }

    func testTheBatchBoxIsUnsavedUntilItIsAmongThePastOnes() async throws {
        let app = try await makeApp()
        let automation = AutomationModel()
        await automation.connect(app: app)
        XCTAssertEqual(app.unfinishedWriting(), [])
        automation.batchText = "a circle\na square"
        XCTAssertEqual(app.unfinishedWriting(), [.batch])
        let emptied = await automation.newBatch(app: app)
        XCTAssertTrue(emptied)
        XCTAssertEqual(app.unfinishedWriting(), [])
        withExtendedLifetime(automation) {}
    }

    /// Failure: the iPhone's boxes behave as the Mac's.
    func testTheIPhoneTakesEveryBoxAsBefore() async throws {
        let app = try await makeApp(phone: true)
        app.phoneDrawText = "a red circle"
        let drawn = await app.drawPhoneDescription()
        let work = try XCTUnwrap(drawn)
        func fill() {
            app.descriptionText = "still writing"; app.setDdlBoxText(Self.ddl, for: work)
            app.setImageInput(picture(), fileName: "a.jpg", automaticProvenance: "auto"); app.setImageProvenanceFromUser("note")
        }
        fill()
        await app.selectWork(work)
        XCTAssertEqual(app.descriptionText, work.effectiveSourceText)
        XCTAssertEqual(app.ddlText, work.ddl)
        XCTAssertFalse(app.imageProvenanceTyped)
        XCTAssertEqual(app.ddlBoxText(for: work), Self.ddl, "the same work's draft stayed")
        // A run from a window replaces every text.
        fill()
        let request = try await app.makeSavedWorkEditRequest(work: work, mode: .description, description: "a blue circle")
        _ = await app.runAutomation(request: request)
        let child = try XCTUnwrap(app.selectedWork)
        XCTAssertNotEqual(child.id, work.id)
        XCTAssertEqual(app.descriptionText, child.effectiveSourceText)
        XCTAssertEqual(app.ddlBoxText(for: child), child.ddl)
        // New empties every box, whichever tab it names.
        fill()
        app.newWork(resetTab: "describe")
        XCTAssertEqual(app.descriptionText, ""); XCTAssertEqual(app.imageProvenance, ""); XCTAssertNil(app.imageInput)
    }
}

actor WritingFixture: ProviderTransport {
    enum Completion { case proposes, unresolved, waits }
    private(set) var waiting = false
    private var completion: Completion?
    private var continuation: CheckedContinuation<Void, Never>?
    init(completion: Completion? = nil) { self.completion = completion }
    func set(_ completion: Completion?) { self.completion = completion }
    private var fails = false
    /// The waiting answer ends as an error of the provider.
    func fail() { fails = true; release() }
    func release() { completion = nil; waiting = false; continuation?.resume(); continuation = nil }

    @MainActor static func app(root: URL, transport: WritingFixture, phone: Bool = false) async throws -> AppModel {
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        app.usesDrawDefaults = phone
        await app.initialize()
        let provider = ProviderSettings(id: "fixture", kind: phone ? .openAICompatible : .anthropic, baseURL: URL(string: "http://127.0.0.1:1")!,
                                        requiresAPIKey: false, models: [.init(id: "model", purposes: ["llm", "vision"])])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        if phone {
            var defaults = app.drawDefaults
            defaults["describe"]?.models.stage1 = "fixture:model"; defaults["describe"]?.models.stage2 = "fixture:model"
            defaults["describe"]?.route = "stages"; defaults["describe"]?.sketch = "off"; defaults["describe"]?.catalog.mode = "fixed"
            try app.saveDrawDefaults(defaults)
        } else {
            try? await app.selectSharedDrawingModel("fixture:model")
            app.selectDrawRoute("stages"); app.sketchMode = "off"; app.catalogMode = "fixed"
        }
        return app
    }

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        if completion == .waits {
            waiting = true
            await withTaskCancellationHandler { await withCheckedContinuation { continuation = $0 } } onCancel: { Task { await self.release() } }
            try Task.checkCancellation()
            if fails { fails = false; throw HostError("fixture_failed") }
        }
        let tag = value["tag"].string ?? ""
        if tag == "complete_visible_ddl_holes" {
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
        if tag.hasSuffix("_image_ddl") {
            return ExactJSON.object(["tag": .string(tag == "write_image_ddl" ? "image_ddl_written" : "image_ddl_reviewed"), "identity": value["identity"],
                "response": .string(#"{"ddl":"赤い円を1個置く。"}"#), "elapsed_ms": .string("1")]).data
        }
        return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
            "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
    }
}
