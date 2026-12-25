import Foundation
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class StartupDeletedWorkCleanupTests: XCTestCase {
    /// The start both apps share renumbers an adopted picture's record and removes what an earlier deletion left.
    func testStartupCleansUpWhatEarlierDeletionsLeft() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-startup-cleanup-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let seeded = try InkuDatabase(url: url)
        let snapshot = Data(#"{"schema":"inku.swift-candidate.v1"}"#.utf8)
        func record(_ id: String) -> Data { Data(#"{"tag":"saved_work_committed","work_id":"\#(id)","performance":{"document":{"source":"place one red circle at center."}}}"#.utf8) }
        for id in ["left", "gone"] { _ = try await seeded.compareAndSwapExecution(id: id, expectedRevision: nil, snapshot: snapshot) }
        _ = try await seeded.commitEffect(id: "left", expectedRevision: 0, effectID: "save-render:9", snapshot: snapshot, acknowledgement: record("left_1"),
            work: SavedWork(id: "left_1", at: 1, input: "test", score: "{}", svg: "<svg/>", ddl: "place one red circle at center.", lineageNodeID: "node"), node: LineageNode(id: "node", historyID: "left_1", at: 1))
        // The run of a work that is not there any more.
        _ = try await seeded.commitEffect(id: "gone", expectedRevision: 0, effectID: "save-render:1", snapshot: snapshot, acknowledgement: record("gone_1"))
        let app = AppModel(databaseURL: url)
        await app.initialize()
        let renumbered = try await seeded.acknowledgement(executionID: "left", effectID: "save-render:1")
        XCTAssertEqual(renumbered, record("left_1"))
        let limit = Date().addingTimeInterval(20)
        while try await seeded.loadExecution(id: "gone") != nil, Date() < limit { try await Task.sleep(for: .milliseconds(20)) }
        let gone = try await seeded.loadExecution(id: "gone"), left = try await seeded.loadExecution(id: "left")
        XCTAssertNil(gone)
        XCTAssertNotNil(left)
    }
}
