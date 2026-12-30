import Foundation
import GRDB
import InkuCore
import XCTest
@testable import InkuPersistence

final class WorkTitleTests: XCTestCase {
    private func directory() throws -> URL {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("work-title-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: directory) }
        return directory
    }

    private func fixture(_ name: String = "workpack-minimal") -> URL {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        return root.appendingPathComponent("persistence/fixtures/\(name).inkupack")
    }

    private func store(_ database: InkuDatabase, id: String, title: String? = nil) async throws {
        try await database.save(SavedWork(id: id, at: 1, input: "a work", score: "{}", svg: "<svg/>", lineageNodeID: "node-\(id)", title: title),
                                node: LineageNode(id: "node-\(id)", historyID: id, at: 1))
    }

    func testTitleSearchReflectsEditsAndPreservesExactCanvasID() async throws {
        let db = try InkuDatabase(url: directory().appendingPathComponent("works.sqlite"))
        let id = "a1b2c3d4-1111-4222-8333-444455556666"
        try await store(db, id: id)
        try await store(db, id: "named", title: "夜 Dawn%_海")
        try await store(db, id: "other", title: "DawnXY海")
        func check(_ query: String, _ ids: [String], canvas: Bool = true) async throws {
            let page = try await db.libraryPage(query: LibraryQuery(text: query, canvasSearch: canvas))
            XCTAssertEqual(page.items.map(\.id).sorted(), ids, query)
        }
        try await check("awN", ["named", "other"])
        for query in ["夜", "%", "_", "DAWN%_"] { try await check(query, ["named"]) }
        _ = try await db.setTitle(id: "named", title: id)
        try await check(id, [id])
        for canvas in [true, false] { try await check("夜", [], canvas: canvas) }
        _ = try await db.setTitle(id: "named", title: "月明かり")
        for canvas in [true, false] { try await check("明かり", ["named"], canvas: canvas) }
        _ = try await db.setTitle(id: "named", title: "")
        for canvas in [true, false] { try await check("明かり", [], canvas: canvas) }
    }

    func testV16DatabaseGainsTheTitleColumnWithNullTitles() async throws {
        let url = try directory().appendingPathComponent("works.sqlite")
        _ = try InkuDatabase(url: url, migrationLimit: 16)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        try await raw.write { db in
            try db.execute(sql: "INSERT INTO history (id, at, input, score, svg) VALUES ('kept', 1, 'a work', '{}', '<svg/>')")
        }
        let before = try await raw.read { (try Int.fetchOne($0, sql: "PRAGMA user_version"), try $0.columns(in: "history").map(\.name)) }
        XCTAssertEqual(before.0, 16)
        XCTAssertFalse(before.1.contains("title"))
        let migrated = try InkuDatabase(url: url)
        let after = try await raw.read { db in
            (try Int.fetchOne(db, sql: "PRAGMA user_version"), try Int.fetchOne(db, sql: "SELECT count(*) FROM history"),
             try Int.fetchOne(db, sql: "SELECT count(*) FROM history WHERE title IS NULL"),
             try String.fetchAll(db, sql: "SELECT identifier FROM schema_migrations WHERE identifier = 'swift-v17-work-title'"))
        }
        XCTAssertEqual(after.0, InkuDatabase.currentSchemaVersion)
        XCTAssertEqual(after.1, 1)
        XCTAssertEqual(after.2, 1)
        XCTAssertEqual(after.3.count, 1)
        let work = try await migrated.work(id: "kept")
        XCTAssertNil(work?.title)
    }

    func testTheCoreRuleDecidesWhatIsStored() async throws {
        let database = try InkuDatabase(url: try directory().appendingPathComponent("works.sqlite"))
        try await store(database, id: "w")
        var result = try await database.setTitle(id: "w", title: "  \u{30c1}\u{30e5}\u{30fc}\u{30ea}\u{30c3}\u{30d7}  ")
        XCTAssertEqual(result.title, "\u{30c1}\u{30e5}\u{30fc}\u{30ea}\u{30c3}\u{30d7}")
        let stored = try await database.work(id: "w")
        XCTAssertEqual(stored?.title, "\u{30c1}\u{30e5}\u{30fc}\u{30ea}\u{30c3}\u{30d7}")
        let hundred = String(repeating: "\u{3042}", count: 100)
        result = try await database.setTitle(id: "w", title: hundred)
        XCTAssertEqual(result.title, hundred)
        do {
            _ = try await database.setTitle(id: "w", title: hundred + "\u{3042}")
            XCTFail("101 characters")
        } catch { XCTAssertEqual(error as? InkuPersistence.PersistenceError, .workTitle(.tooLong)) }
        do {
            _ = try await database.setTitle(id: "w", title: "one\ntwo")
            XCTFail("a line break")
        } catch { XCTAssertEqual(error as? InkuPersistence.PersistenceError, .workTitle(.controlCharacter)) }
        let unchanged = try await database.work(id: "w")
        XCTAssertEqual(unchanged?.title, hundred)
        result = try await database.setTitle(id: "w", title: "   ")
        XCTAssertNil(result.title)
        XCTAssertTrue(result.found)
        let cleared = try await database.work(id: "w")
        XCTAssertNil(cleared?.title)
        let missing = try await database.setTitle(id: "none", title: "x")
        XCTAssertFalse(missing.found)
    }

    func testTheTitleSurvivesAWorkPackRoundTripAndAnAbsentOneIsLeftOut() async throws {
        let root = try directory()
        let source = try String(contentsOf: fixture(), encoding: .utf8).split(separator: "\n", omittingEmptySubsequences: true)
        var lines: [String] = []
        for line in source {
            var object = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any])
            if object["kind"] as? String == "history" {
                switch object["id"] as? String {
                case "work-0": object["title"] = "The old tree"
                case "work-1": object["title"] = String(repeating: "x", count: 101)
                case "work-2": object["title"] = "line\nbreak"
                default: break
                }
            }
            if object["kind"] as? String == "history" || object["format"] != nil {
                let request: [String: Any] = object["format"] != nil
                    ? ["kind": "header", "exported_at": object["exported_at"] as Any, "producer": object["producer"] as Any, "counts": object["counts"] as Any]
                    : ["kind": "history", "record": { var o = object; o.removeValue(forKey: "kind"); return o }()]
                lines.append(String(decoding: try XCTUnwrap(WorkPackWire.encode(request)), as: UTF8.self))
            } else {
                lines.append(String(line))
            }
        }
        let input = root.appendingPathComponent("titled.inkupack")
        try (lines.joined(separator: "\n") + "\n").write(to: input, atomically: true, encoding: .utf8)
        let database = try InkuDatabase(url: root.appendingPathComponent("a.sqlite"))
        _ = try await database.importWorkPack(WorkPackReader(url: input))
        let titled = try await database.work(id: "work-0")
        let tooLong = try await database.work(id: "work-1")
        let broken = try await database.work(id: "work-2")
        XCTAssertEqual(titled?.title, "The old tree")
        XCTAssertNil(tooLong?.title, "Server stored_title: a title the rule refuses is dropped, the import still succeeds")
        XCTAssertNil(broken?.title)
        let output = root.appendingPathComponent("out.inkupack")
        try await database.exportWorkPack(ids: ["work-0", "work-1", "work-2"], to: output, host: "test", appVersion: "1", build: 1)
        let exported = try Data(contentsOf: output).split(separator: 10).compactMap {
            try JSONSerialization.jsonObject(with: Data($0)) as? [String: Any]
        }.filter { $0["kind"] as? String == "history" }
        XCTAssertEqual(exported.count, 3)
        XCTAssertEqual(exported.first { $0["id"] as? String == "work-0" }?["title"] as? String, "The old tree")
        XCTAssertFalse(exported.first { $0["id"] as? String == "work-1" }?.keys.contains("title") ?? true, "an absent title is left out, not null")
        let other = try InkuDatabase(url: root.appendingPathComponent("b.sqlite"))
        _ = try await other.importWorkPack(WorkPackReader(url: output))
        let copied = try await other.work(id: "work-0")
        XCTAssertEqual(copied?.title, "The old tree")
    }
}
