import InkuPersistence
import XCTest
@testable import InkuUI

/// The picture the batch left on the canvas is the work opened once its tab is left; the boxes stay as they were.
@MainActor final class BatchFollowTests: XCTestCase {
    private static let ddl = "place one blue circle at horizontal 0.5, vertical 0.5."
    private var root: URL!

    override func setUp() async throws { root = FileManager.default.temporaryDirectory.appendingPathComponent("batch-follow-\(UUID())") }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func settle(_ done: () -> Bool) async throws {
        for _ in 0..<500 { if done() { return }; try await Task.sleep(for: .milliseconds(10)) }
        XCTFail("it did not settle")
    }

    private func draw(_ app: AppModel, _ text: String) async throws -> SavedWork {
        app.inputMode = "description"; app.descriptionText = text
        await app.generate()
        XCTAssertNil(app.errorText)
        return try XCTUnwrap(app.selectedWork)
    }

    private func batch(_ app: AppModel) async throws -> (AutomationModel, SavedWork) {
        let automation = AutomationModel()
        await automation.connect(app: app)
        automation.selectInputTab("batch", app: app)
        try await app.selectSharedDrawingModel("fixture:model")
        app.selectDrawRoute("stages"); app.sketchMode = "off"; app.catalogMode = "fixed"
        automation.batchText = "a red circle\na blue square"
        await automation.startBatch(app: app)
        XCTAssertEqual(automation.rows.map(\.state), [.succeeded, .succeeded], automation.errorText ?? "")
        return (automation, try XCTUnwrap(automation.observedWork))
    }

    func testTheNextDrawingIsAChildOfTheBatchsLastWork() async throws {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        let first = try await draw(app, "start")
        app.descriptionText = "still writing"
        let options = app.drawSelections["describe"]
        let (automation, last) = try await batch(app)
        XCTAssertEqual(app.selectedWorkID, first.id, "a batch does not open its works by itself")
        automation.selectInputTab("description", app: app)
        XCTAssertTrue(app.adoptBatchWork(last))
        XCTAssertEqual(app.selectedWorkID, last.id, "at once, without a moment of the older work")
        XCTAssertEqual(app.descriptionText, "still writing")
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        XCTAssertTrue(app.nextDrawIsChild)
        try await settle { !app.diagnosticsJSON.isEmpty }
        XCTAssertEqual(app.descriptionText, "still writing")
        XCTAssertEqual(app.drawSelections["describe"], options)
        await app.generate()
        XCTAssertNil(app.errorText)
        let child = try XCTUnwrap(app.selectedWork)
        XCTAssertNotEqual(child.id, last.id)
        let edge = try await InkuDatabase(url: root.appendingPathComponent("works.sqlite")).edge(childNodeID: XCTUnwrap(child.lineageNodeID))
        XCTAssertEqual(edge?.parentNodeID, last.lineageNodeID)
    }

    /// Failure: a description the author did not touch is replaced by the batch's.
    func testAnUntouchedDescriptionAndTheImageTabStay() async throws {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        _ = try await draw(app, "start")
        let (automation, last) = try await batch(app)
        automation.selectInputTab("image", app: app)
        XCTAssertTrue(app.adoptBatchWork(last))
        try await settle { !app.diagnosticsJSON.isEmpty }
        XCTAssertEqual(app.descriptionText, "start")
        XCTAssertEqual(app.unfinishedWriting(), [])
        XCTAssertEqual(app.inputMode, "image", "the tab the author went to stays")
    }

    func testUnsavedInstructionsKeepTheirWork() async throws {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        let first = try await draw(app, "start")
        let (_, last) = try await batch(app)
        app.setDdlBoxText(Self.ddl, for: first)
        XCTAssertFalse(app.adoptBatchWork(last))
        XCTAssertEqual(app.selectedWorkID, first.id)
        XCTAssertEqual(app.ddlBoxText(for: first), Self.ddl)
    }

    func testAWorkInTheTrashIsNotLeftOnTheCanvas() async throws {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        let first = try await draw(app, "start")
        let (_, last) = try await batch(app)
        await app.library.trash(ids: [last.id])
        XCTAssertTrue(app.adoptBatchWork(last), "the batch's copy does not know yet")
        try await settle { app.selectedWorkID != last.id }
        XCTAssertNotEqual(app.selectedWorkID, last.id)
        XCTAssertNotNil(first.id)
    }

    func testTheIPhoneOpensNothing() async throws {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture(), phone: true)
        let work = SavedWork(id: "any", at: 1, input: "a", score: "{}", svg: "<svg/>")
        XCTAssertFalse(app.adoptBatchWork(work))
        XCTAssertFalse(app.nextDrawIsChild)
    }
}
