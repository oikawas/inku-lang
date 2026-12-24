import XCTest
import InkuHost
import InkuPersistence
@testable import InkuUI

@MainActor final class CanvasFitUnrecordedModelTests: XCTestCase {
    func testUnrecordedModelsKeepCanvasFitLineage() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-fit-unrecorded-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let transport = OfflineTransport()
        let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        app.language = "en"; app.seedText = "42"
        let square = try XCTUnwrap(app.canvases.first { $0.widthRatio == $0.heightRatio })
        let paper = try XCTUnwrap(app.canvases.first { $0.widthRatio != $0.heightRatio })
        app.canvasID = square.id
        let drawn = await app.drawNewDDL("Paper.\nPlace one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertTrue(drawn, app.errorText ?? app.status)
        let parent = try XCTUnwrap(app.selectedWork)
        XCTAssertNil(parent.stage1Model); XCTAssertNil(parent.stage2Model)
        app.canvasFitChoiceHandler = { _ in .contain }
        let fitted = await app.drawEditedDDL(work: parent, source: try XCTUnwrap(parent.ddl), paperID: paper.id)
        XCTAssertTrue(fitted, app.errorText ?? app.status)
        let child = try XCTUnwrap(app.selectedWork)
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let edge = try await database.edge(childNodeID: XCTUnwrap(child.lineageNodeID))
        XCTAssertEqual(edge?.derivationKind, "canvas_fit")
        XCTAssertEqual(edge?.parentNodeID, parent.lineageNodeID)
        XCTAssertEqual(child.ddl, parent.ddl)
        XCTAssertNil(child.stage1Model); XCTAssertNil(child.stage2Model)
        let calls = await transport.actions
        XCTAssertEqual(calls, 0)
    }
}
