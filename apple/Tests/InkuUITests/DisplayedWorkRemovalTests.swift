import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The work shown goes away, or a drawing ends without one: what the author wrote stays, and nothing else does.
@MainActor final class DisplayedWorkRemovalTests: XCTestCase {
    private static let ddl = "place one blue circle at horizontal 0.5, vertical 0.5."
    private var root: URL!

    override func setUp() async throws { root = FileManager.default.temporaryDirectory.appendingPathComponent("work-removal-\(UUID())") }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func draw(_ app: AppModel, _ text: String) async throws -> SavedWork {
        app.inputMode = "description"; app.descriptionText = text
        await app.generate()
        XCTAssertNil(app.errorText)
        return try XCTUnwrap(app.selectedWork)
    }

    private func twoWorks(_ transport: WritingFixture = WritingFixture()) async throws -> (AppModel, SavedWork, SavedWork) {
        let app = try await WritingFixture.app(root: root, transport: transport)
        let first = try await draw(app, "a red circle")
        let second = try await draw(app, "a blue circle")
        return (app, first, second)
    }

    func testTheFirstOfTheListTakesThePlace() async throws {
        let (app, first, second) = try await twoWorks()
        await app.library.trash(ids: [first.id])
        await app.displayedWorkLeft(next: app.library.works)
        XCTAssertEqual(app.selectedWorkID, second.id, "another work went")
        await app.library.restore(ids: [first.id])
        await app.library.trash(ids: [second.id])
        XCTAssertEqual(app.selectedWorkID, second.id)
        // The list may still hold the work that went.
        await app.displayedWorkLeft(next: [second, first])
        XCTAssertEqual(app.selectedWorkID, first.id)
        XCTAssertEqual(app.descriptionText, "a red circle")
        await app.library.trash(ids: [first.id])
        await app.displayedWorkLeft(next: app.library.works)
        XCTAssertNil(app.selectedWork); XCTAssertEqual(app.currentSVG, "")
        XCTAssertNil(app.looseInstructions)
        XCTAssertEqual(app.unfinishedWriting(), [])
    }

    func testWritingStaysWithoutAParent() async throws {
        for deletes in [false, true] {
            let (app, first, second) = try await twoWorks()
            app.descriptionText = "still writing"; app.setDdlBoxText(Self.ddl, for: second)
            await app.library.trash(ids: [second.id])
            if deletes { await app.library.permanentlyDelete(ids: [second.id]) }
            await app.displayedWorkLeft(next: [first])
            XCTAssertNil(app.selectedWork); XCTAssertEqual(app.currentSVG, "")
            XCTAssertEqual(app.descriptionText, "still writing")
            XCTAssertEqual(app.looseInstructions?.text, Self.ddl)
            XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
            app.setLooseInstructions(Self.ddl + " ")
            let drawn = await app.drawLooseInstructions()
            XCTAssertTrue(drawn, app.errorText ?? app.status)
            let work = try XCTUnwrap(app.selectedWork)
            let edge = try await InkuDatabase(url: root.appendingPathComponent("works.sqlite")).edge(childNodeID: XCTUnwrap(work.lineageNodeID))
            XCTAssertNil(edge?.parentNodeID)
            XCTAssertNil(app.looseInstructions)
            XCTAssertEqual(app.unfinishedWriting(), [.description])
            try? FileManager.default.removeItem(at: root)
        }
    }

    func testAFailureChangesNothing() async throws {
        let (app, first, second) = try await twoWorks()
        app.setDdlBoxText(Self.ddl, for: second)
        await app.library.trash(ids: ["no such work"])
        await app.displayedWorkLeft(next: [first])
        XCTAssertEqual(app.selectedWorkID, second.id)
        XCTAssertEqual(app.unfinishedWriting(), [.instructions])
        XCTAssertEqual(app.currentSVG, second.svg)
    }

    func testTheIPhoneKeepsWhatItShowed() async throws {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture(), phone: true)
        app.phoneDrawText = "a red circle"
        let drawn = await app.drawPhoneDescription()
        let work = try XCTUnwrap(drawn)
        await app.selectWork(work)
        app.setDdlBoxText(Self.ddl, for: work)
        await app.library.trash(ids: [work.id])
        await app.displayedWorkLeft(next: [])
        XCTAssertEqual(app.selectedWorkID, work.id)
        XCTAssertEqual(app.ddlBoxText(for: work), Self.ddl)
        app.detachLineage()
        XCTAssertNil(app.looseInstructions)
    }

    func testInstructionsThatCannotBeDrawnGoToTheBox() async throws {
        let (app, first, second) = try await twoWorks()
        // From an editor on the work shown: an edit of it.
        _ = await app.drawEditedDDL(work: second, source: "qwzx.", presentation: .editor)
        XCTAssertEqual(app.selectedWorkID, second.id)
        XCTAssertEqual(app.ddlBoxText(for: second), "qwzx.")
        XCTAssertTrue(app.creationHolds("qwzx."))
        XCTAssertEqual(app.unfinishedWriting(), [.instructions])
        // From another work's editor: the box keeps the author's text, and the window stays open with a reason.
        app.setDdlBoxText(Self.ddl, for: second)
        app.errorText = nil
        _ = await app.drawEditedDDL(work: first, source: "asdf.", presentation: .editor)
        XCTAssertEqual(app.ddlBoxText(for: second), Self.ddl)
        XCTAssertFalse(app.creationHolds("asdf."))
        XCTAssertNotNil(app.errorText)
        // New instructions belong to no work.
        app.descriptionText = "still writing"
        _ = await app.drawNewDDL("qwzx.")
        XCTAssertNil(app.selectedWork)
        XCTAssertEqual(app.looseInstructions?.text, "qwzx.")
        XCTAssertEqual(app.descriptionText, "still writing")
        app.setLooseInstructions(Self.ddl)
        let drawn = await app.drawLooseInstructions()
        XCTAssertTrue(drawn)
        XCTAssertEqual(app.unfinishedWriting(), [.description])
    }

    func testAStoppedDrawingLeavesNothingUnderTheWork() async throws {
        let transport = WritingFixture()
        let (app, _, second) = try await twoWorks(transport)
        let diagnostics = app.diagnosticsJSON, phase = app.authoringPhase
        for undrawnBefore in [false, true] {
            if undrawnBefore {
                await transport.set(nil)
                _ = await app.drawEditedDDL(work: second, source: "qwzx.", presentation: .editor)
                XCTAssertEqual(app.authoringPhase, "needs_user_edit")
            }
            await transport.set(.waits)
            let drawing = Task { await app.drawEditedDDL(work: second, source: KeptWritingTests.hole, presentation: .editor) }
            for _ in 0..<500 { if await transport.waiting { break }; try await Task.sleep(for: .milliseconds(10)) }
            let waiting = await transport.waiting
            XCTAssertTrue(waiting)
            for _ in 0..<100 where app.visibleDDL == second.ddl { try await Task.sleep(for: .milliseconds(10)) }
            await app.cancel()
            _ = await drawing.value
            let shown = try XCTUnwrap(app.selectedWork)
            XCTAssertEqual(app.currentSVG, shown.svg)
            XCTAssertEqual(app.visibleDDL, shown.ddl)
            XCTAssertNil(app.patchReview)
            XCTAssertEqual(app.completionIssues, [])
            XCTAssertEqual(app.diagnosticsJSON, undrawnBefore ? "" : diagnostics)
            XCTAssertEqual(app.authoringPhase, undrawnBefore ? "" : phase)
            XCTAssertEqual(shown.id, second.id)
            XCTAssertEqual(app.unfinishedWriting(), undrawnBefore ? [.instructions] : [])
        }
    }

    func testAStoppedDescriptionLeavesThePictureAsItWas() async throws {
        let transport = WritingFixture()
        let (app, _, second) = try await twoWorks(transport)
        let diagnostics = app.diagnosticsJSON, phase = app.authoringPhase, execution = app.currentExecutionID
        app.descriptionText = "a green circle"
        await transport.set(.waits)
        let drawing = Task { await app.generate() }
        for _ in 0..<500 { if await transport.waiting { break }; try await Task.sleep(for: .milliseconds(10)) }
        await app.cancel()
        await drawing.value
        XCTAssertEqual(app.selectedWorkID, second.id)
        XCTAssertEqual(app.currentSVG, second.svg)
        XCTAssertEqual(app.diagnosticsJSON, diagnostics); XCTAssertEqual(app.authoringPhase, phase)
        XCTAssertEqual(app.currentExecutionID, execution)
        XCTAssertEqual(app.descriptionText, "a green circle")
    }

    /// Failure: a drawing that ends without a work leaves the canvas on a work in the trash.
    func testAWorkThatWentWhileDrawingIsSettledOnceAtItsEnd() async throws {
        for (ending, writes) in [("stops", false), ("fails", false), ("stops", true), ("fails", true)] {
            let transport = WritingFixture()
            let (app, first, second) = try await twoWorks(transport)
            await transport.set(.waits)
            if writes { app.descriptionText = "a green circle" }
            let source = ending == "fails" ? "qwzx. " + KeptWritingTests.hole : KeptWritingTests.hole
            let drawing = Task { await app.drawEditedDDL(work: second, source: source, presentation: .editor) }
            for _ in 0..<500 { if await transport.waiting { break }; try await Task.sleep(for: .milliseconds(10)) }
            let waiting = await transport.waiting
            XCTAssertTrue(waiting)
            await app.library.trash(ids: [second.id])
            await app.displayedWorkLeft(next: [second, first])
            XCTAssertEqual(app.selectedWorkID, second.id, "nothing moves while it is drawn")
            if ending == "stops" { await app.cancel() } else { await transport.fail() }
            _ = await drawing.value
            if writes {
                XCTAssertNil(app.selectedWork, ending); XCTAssertEqual(app.currentSVG, "")
                XCTAssertEqual(app.descriptionText, "a green circle")
            } else { XCTAssertEqual(app.selectedWorkID, first.id, ending) }
            if ending == "stops" { XCTAssertEqual(app.status, "停止しました") } else { XCTAssertNotNil(app.errorText, "why it ended is still said") }
            // Once: what the author does next is not undone by a later call.
            app.newWork(); app.descriptionText = ""
            await app.displayedWorkLeft(next: [first])
            XCTAssertNil(app.selectedWork)
            try? FileManager.default.removeItem(at: root)
        }
    }

    func testAFinishedDrawingTakesThePlace() async throws {
        let transport = WritingFixture()
        let (app, first, second) = try await twoWorks(transport)
        app.descriptionText = "a green circle"
        await transport.set(.waits)
        let drawing = Task { await app.generate() }
        for _ in 0..<500 { if await transport.waiting { break }; try await Task.sleep(for: .milliseconds(10)) }
        let sources = try await app.prepareExportSources(works: [first])
        XCTAssertEqual(sources.count, 1, "a saved work is written out while another is drawn")
        let sound = try await app.savedOnpu(workID: first.id)
        XCTAssertFalse(sound.isEmpty, "and so is its sound")
        await app.library.trash(ids: [second.id])
        await app.displayedWorkLeft(next: [first])
        await transport.release()
        await drawing.value
        XCTAssertEqual(app.selectedWork?.effectiveSourceText, "a green circle")
    }
}
