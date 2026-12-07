import Foundation
import GRDB
import InkuCore
import XCTest
@testable import InkuPersistence

/// The process-words record (P9, 2026-12-06): Swift v18 adds the nullable `history.kotei_requested`.
final class KoteiRequestedTests: XCTestCase {
    private func directory() throws -> URL {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("kotei-requested-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: directory) }
        return directory
    }

    private func fixture(_ name: String = "workpack-minimal") -> URL {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        return root.appendingPathComponent("persistence/fixtures/\(name).inkupack")
    }

    func testV17DatabaseGainsTheColumnAndKeepsEveryRowAsItWas() async throws {
        let url = try directory().appendingPathComponent("works.sqlite")
        _ = try InkuDatabase(url: url, migrationLimit: 17)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        try await raw.write { db in
            try db.execute(sql: "INSERT INTO history (id, at, input, score, svg, draw_route) VALUES ('kept', 1, 'a work', '{}', '<svg/>', 'read_and_draw')")
        }
        let before = try await raw.read { (try Int.fetchOne($0, sql: "PRAGMA user_version"), try $0.columns(in: "history").map(\.name)) }
        XCTAssertEqual(before.0, 17)
        XCTAssertFalse(before.1.contains("kotei_requested"))
        let migrated = try InkuDatabase(url: url)
        let after = try await raw.read { db in
            (try Int.fetchOne(db, sql: "PRAGMA user_version"), try Int.fetchOne(db, sql: "SELECT count(*) FROM history"),
             try Int.fetchOne(db, sql: "SELECT count(*) FROM history WHERE kotei_requested IS NULL"),
             try String.fetchAll(db, sql: "SELECT identifier FROM schema_migrations WHERE identifier = 'swift-v18-kotei-requested'"))
        }
        XCTAssertEqual(after.0, InkuDatabase.currentSchemaVersion)
        XCTAssertEqual(after.1, 1)
        XCTAssertEqual(after.2, 1, "no backfill: an existing work stays unrecorded")
        XCTAssertEqual(after.3.count, 1)
        let work = try await migrated.work(id: "kept")
        XCTAssertNil(work?.koteiRequested)
        XCTAssertEqual(work?.drawRoute, "read_and_draw")
    }

    func testTheRecordIsSavedAndCarriedByAWorkPackAndAnAbsentOneIsLeftOut() async throws {
        let root = try directory()
        let database = try InkuDatabase(url: root.appendingPathComponent("a.sqlite"))
        for (id, kotei) in [("on", "1"), ("off", "0"), ("none", nil)] as [(String, String?)] {
            var work = SavedWork(id: id, at: 1, input: "a work", score: "{}", svg: "<svg/>", lineageNodeID: "node-\(id)")
            work.koteiRequested = kotei
            try await database.save(work, node: LineageNode(id: "node-\(id)", historyID: id, at: 1))
        }
        let stored = try await database.work(id: "on")
        XCTAssertEqual(stored?.koteiRequested, "1")
        let output = root.appendingPathComponent("out.inkupack")
        try await database.exportWorkPack(ids: ["on", "off", "none"], to: output, host: "test", appVersion: "1", build: 1)
        let exported = try Data(contentsOf: output).split(separator: 10).compactMap {
            try JSONSerialization.jsonObject(with: Data($0)) as? [String: Any]
        }.filter { $0["kind"] as? String == "history" }
        func record(_ id: String) -> [String: Any]? { exported.first { $0["id"] as? String == id } }
        XCTAssertEqual(record("on")?["kotei_requested"] as? Int, 1)
        XCTAssertEqual(record("off")?["kotei_requested"] as? Int, 0)
        XCTAssertFalse(record("none")?.keys.contains("kotei_requested") ?? true, "an absent record is left out, not null")
        let other = try InkuDatabase(url: root.appendingPathComponent("b.sqlite"))
        _ = try await other.importWorkPack(WorkPackReader(url: output))
        let copiedOn = try await other.work(id: "on")
        let copiedOff = try await other.work(id: "off")
        let copiedNone = try await other.work(id: "none")
        XCTAssertEqual(copiedOn?.koteiRequested, "1")
        XCTAssertEqual(copiedOff?.koteiRequested, "0")
        XCTAssertNil(copiedNone?.koteiRequested)
    }

    func testAnExistingPackExportsTheSameHistoryLinesAfterTheColumn() async throws {
        let root = try directory()
        let database = try InkuDatabase(url: root.appendingPathComponent("a.sqlite"))
        _ = try await database.importWorkPack(WorkPackReader(url: fixture()))
        let output = root.appendingPathComponent("out.inkupack")
        try await database.exportWorkPack(ids: ["work-0", "work-1", "work-2"], to: output, host: "test", appVersion: "1", build: 1)
        let text = try String(contentsOf: output, encoding: .utf8)
        XCTAssertFalse(text.contains("kotei_requested"))
    }
}
