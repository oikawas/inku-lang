import Foundation
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class StartupInterruptedSearchOrderTests: XCTestCase {
    /// The search for interrupted runs writes its marks, so it must finish before the long background check starts:
    /// a write that meets that check's long read fails. Every row here is a finished record, so each is marked.
    func testStartupMarksEveryUncheckedRowBeforeTheBackgroundCheckReads() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-startup-order-\(UUID())")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let seeded = try InkuDatabase(url: url)
        let padding = String(repeating: "a", count: 20_000_000)
        for index in 0..<20 {
            _ = try await seeded.compareAndSwapExecution(
                id: "finished-\(index)", expectedRevision: nil, snapshot: Data(#"{"pad":"\#(padding)"}"#.utf8))
        }
        let before = try await seeded.uncheckedExecutions()
        XCTAssertEqual(before.count, 20)
        let app = AppModel(databaseURL: url)
        await app.initialize()
        let after = try await seeded.uncheckedExecutions()
        XCTAssertTrue(after.isEmpty, "\(after.count) rows were left unmarked")
    }
}
