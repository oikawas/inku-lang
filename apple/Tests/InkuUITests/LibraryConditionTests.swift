import InkuPersistence
import XCTest
@testable import InkuUI

/// The conditions on the listing and the ways out of them, the strip's arrows, and what is asked and said when works
/// are changed.
@MainActor
final class LibraryConditionTests: XCTestCase {
    private func makeApp(works count: Int = 0) async throws -> AppModel {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-conditions-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        for index in 0..<count {
            let work = SavedWork(id: "work-\(index)", at: Int64(index + 1), input: "test \(index)", score: "{}", svg: "<svg/>",
                                 lineageNodeID: "node-\(index)")
            try await app.auxiliaryDatabase().save(work, node: LineageNode(id: "node-\(index)", historyID: work.id, at: work.at))
        }
        return app
    }

    func testPreviewClosesWhenItsWorkGoesToTheTrash() async {
        let listed = SavedWork(id: "fixture", at: 1, input: "test", score: "{}", svg: "")
        var moved = listed; moved.trashed = true
        for closes in [false, true] {
            let preview = LibraryPreviewModel()
            preview.show(listed)
            await preview.loadAnnotation(using: { _ in LibraryAnnotation() }, readWork: { _ in moved }, closesWhenTrashed: closes)
            XCTAssertEqual(preview.work == nil, closes)
            preview.show(moved)
            await preview.loadAnnotation(using: { _ in LibraryAnnotation() }, readWork: { _ in moved }, closesWhenTrashed: closes)
            XCTAssertNotNil(preview.work, "A work shown from the trash stays")
        }
    }
}
