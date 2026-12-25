import XCTest
@testable import InkuUI

/// Web `work-title/edit.test.ts`: the title belongs to the work it was begun on.
@MainActor final class WorkTitleEditTests: XCTestCase {
    func testAnotherPictureLeavesTheTextAndItsWork() async {
        let edit = WorkTitleEdit()
        XCTAssertTrue(edit.open(workID: "a", title: nil, of: "a red circle"))
        edit.draft = "Red"
        edit.follow("b")
        XCTAssertEqual(edit.workID, "a"); XCTAssertEqual(edit.draft, "Red"); XCTAssertEqual(edit.of, "a red circle")
        XCTAssertFalse(edit.open(workID: "b", title: "B", of: ""), "another title is not replaced")
        var sent: [String] = []
        await edit.save { sent = [$0, $1]; return .saved($1) }
        XCTAssertEqual(sent, ["a", "Red"])
        XCTAssertNil(edit.workID); XCTAssertEqual(edit.saved?.id, "a"); XCTAssertEqual(edit.saved?.title, "Red")
    }

    func testAnUnchangedEditorGoesWithItsWork() {
        let edit = WorkTitleEdit()
        edit.open(workID: "a", title: "Red", of: "")
        edit.follow("a")
        XCTAssertEqual(edit.workID, "a")
        edit.draft = " Red "
        edit.follow("b")
        XCTAssertNil(edit.workID)
    }

    func testARefusalKeepsTheText() async {
        let edit = WorkTitleEdit()
        edit.open(workID: "a", title: nil, of: "")
        edit.draft = "too long"
        await edit.save { _, _ in .refused(.tooLong) }
        XCTAssertEqual(edit.workID, "a"); XCTAssertEqual(edit.draft, "too long")
        guard case .refused(.tooLong) = edit.error else { return XCTFail("no reason is shown") }
        edit.close()
        XCTAssertNil(edit.error)
    }

    func testTheTitleIsUnfinishedWritingAndNoStepButLeavingLosesIt() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("title-edit-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        app.descriptionText = "a red circle"
        await app.generate()
        let work = try XCTUnwrap(app.selectedWork)
        app.titleEdit.open(workID: work.id, title: nil, of: work.effectiveSourceText)
        XCTAssertEqual(app.unfinishedWriting(), [])
        app.titleEdit.draft = "Red"
        XCTAssertEqual(app.unfinishedWriting(), [.title])
        XCTAssertEqual(UnfinishedWriting.lostByOpening([.title], imageWork: nil, batch: false), [])
        app.newWork()
        XCTAssertEqual(app.titleEdit.workID, work.id)
        await app.titleEdit.save { await app.library.saveTitle(id: $0, title: $1) }
        XCTAssertEqual(app.titleEdit.saved?.title, "Red")
        let saved = try await app.auxiliaryDatabase().work(id: work.id)
        XCTAssertEqual(saved?.title, "Red")
        XCTAssertEqual(app.unfinishedWriting(), [])
    }
}
