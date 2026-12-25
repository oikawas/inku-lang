import XCTest
import InkuPersistence
@testable import InkuUI

@MainActor final class OpenWorkTests: XCTestCase {
    func testWhatFollowsRunsOnlyWhenTheWorkIsOpened() async throws {
        let app = AppModel(databaseURL: FileManager.default.temporaryDirectory.appendingPathComponent("inku-open-\(UUID().uuidString).sqlite"))
        let first = SavedWork(id: "first", at: 1, input: "a", score: "{}", svg: "<svg/>")
        let second = SavedWork(id: "second", at: 1, input: "a", score: "{}", svg: "<svg/>")
        var steps: [String] = []
        let opened = await app.openWorkForAuthor(first, leaving: { steps.append("leaving \(app.selectedWorkID ?? "none")") }) {
            steps.append("then \(app.selectedWorkID ?? "none")")
        }
        XCTAssertTrue(opened)
        XCTAssertEqual(steps, ["leaving none", "then first"])
        app.setDemoBrowsingLocked(true)
        let locked = await app.openWorkForAuthor(second, leaving: { steps.append("leaving") }) { steps.append("then") }
        XCTAssertFalse(locked)
        XCTAssertEqual(steps.count, 2)
        XCTAssertEqual(app.selectedWorkID, "first")
    }

    /// Failure: a new entrance shows a work without the author's side being asked.
    func testOnlyTheKnownPlacesShowAWorkDirectly() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Sources/InkuUI")
        let files = try XCTUnwrap(FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil)).compactMap { $0 as? URL }
        var direct: [String: Int] = [:]
        for file in files where file.pathExtension == "swift" {
            let count = try String(contentsOf: file, encoding: .utf8).components(separatedBy: "await selectWork(").count
                + String(contentsOf: file, encoding: .utf8).components(separatedBy: ".selectWork(").count - 2
            if count > 0 { direct[file.lastPathComponent] = count }
        }
        // The start and the iPhone's `showSavedRefinement` and `finishPhoneReview`; and the author's entrance.
        XCTAssertEqual(direct, ["AppModel.swift": 3, "OpenWork.swift": 1])
    }
}
