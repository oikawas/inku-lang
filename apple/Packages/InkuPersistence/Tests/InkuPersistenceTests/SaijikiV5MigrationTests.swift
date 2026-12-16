import Foundation
import GRDB
import InkuCore
import XCTest
@testable import InkuPersistence

final class SaijikiV5MigrationTests: XCTestCase {
    private func save(_ id: String, source: String, db: InkuDatabase, canvas: String = "square", parent: String? = nil) async throws {
        let work = SavedWork(id: id, at: 1, input: "test data", score: "{}", svg: "<svg/>", ddl: source,
                             renderCanvasAspectID: canvas, renderSeed: "18446744073709551615", compositionSeed: "23",
                             instructionLangResolved: "ja", lineageNodeID: id)
        let edge = parent.map { LineageEdge(id: id, parentNodeID: $0, childNodeID: id, derivationKind: "layout_change", at: 1) }
        try await db.save(work, node: LineageNode(id: id, historyID: id, at: 1), edge: edge)
    }

    func testRetainedSceneWithLockedDefinition() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let url = dir.appendingPathComponent("scene.sqlite")
        let old = try InkuDatabase(url: url, migrationLimit: 19)
        let source = "下端に｛枯草｝を2個置く。"
        try await save("scene", source: source, db: old)
        typealias Object = [String: Any]
        let definition = try JSONSerialization.jsonObject(with: Data(#"""
        {"schema":"inku.macro-definition.v1","namespace":"Scene","heading":"枯草","version":"1.0.0",
         "parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{
         "shape":{"expr":"semantic_ref","category":"shape","id":"circle"},
         "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
         "color":{"expr":"semantic_ref","category":"color","id":"red"},
         "position_x":{"expr":"exact_decimal","value":"0.5"},"position_y":{"expr":"exact_decimal","value":"0.5"},
         "radius":{"expr":"exact_decimal","value":"0.1"}}}]}
        """#.utf8))
        let input = try JSONSerialization.data(withJSONObject: ["definitions": [definition]])
        let output = try XCTUnwrap(JSONSerialization.jsonObject(with: InkuCore.migrateSaijikiV4(input)) as? Object)
        let entry = try XCTUnwrap((output["definitions"] as? [Object])?.first)
        let lock = entry.filter { ["qualified_name","version","digest"].contains($0.key) }
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = root.appendingPathComponent("persistence/fixtures/saved-context/v2-compact.request.json")
        let request = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: fixture)) as? Object)
        var context = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(XCTUnwrap(request["bytes"] as? String).utf8)) as? Object)
        context["document"] = ["source": source, "saijiki": "inku.saijiki.v4", "language": "ja", "macro_locks": [lock]] as Object
        context["ddl_digest"] = SaijikiV5Migration.digest(source)
        var config = try XCTUnwrap(context["config"] as? Object)
        config["definitions"] = [definition]
        context["config"] = config
        let data = try JSONSerialization.data(withJSONObject: context)
        let raw = try DatabaseQueue(path: url.path)
        try await raw.write { db in
            try db.execute(sql: "INSERT INTO imported_performance_contexts VALUES ('scene',?)", arguments: [data])
        }
        let migrated = try InkuDatabase(url: url)
        let saved = try await migrated.performanceContext(workID: "scene")
        let result = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(saved)) as? Object)
        let document = try XCTUnwrap(result["document"] as? Object)
        XCTAssertEqual(document["source"] as? String, source)
        XCTAssertEqual(document["saijiki"] as? String, "inku.saijiki.v5")
        XCTAssertEqual((document["macro_locks"] as? [Object])?.first?["digest"] as? String, lock["digest"] as? String)
        try await raw.read { db in
            XCTAssertEqual(try String.fetchOne(db, sql: "SELECT json_extract(detail,'$.class') FROM saijiki_migration"), "R")
            XCTAssertEqual(try String.fetchOne(db, sql: "SELECT json_extract(detail,'$.reason') FROM saijiki_migration"), "score_mismatch")
        }
        _ = try InkuDatabase(url: url)
    }

    func testRollbackRetryReopenAndChild() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let url = dir.appendingPathComponent("works.sqlite")
        let old = try InkuDatabase(url: url, migrationLimit: 19)
        let original = "赤い円を1個置く。\n隅に、青い円を1個置く。\n隅に、青い円を1個置く。"
        try await save("u", source: original, db: old)
        try await save("n", source: "中心に、赤い小さな円を1個置く。", db: old)
        try await save("k", source: "横長の円を1個置く。", db: old, canvas: "invalid-canvas")
        XCTAssertThrowsError(try InkuDatabase(url: url))
        let raw = try DatabaseQueue(path: url.path)
        try await raw.write { db in
            XCTAssertEqual(try Int.fetchOne(db, sql: "PRAGMA user_version"), 19)
            XCTAssertFalse(try db.tableExists("saijiki_migration"))
            XCTAssertEqual(try String.fetchOne(db, sql: "SELECT ddl FROM history WHERE id='u'"), original)
            try db.execute(sql: "UPDATE history SET render_canvas_aspect_id='square' WHERE id='k'")
        }
        let migrated = try InkuDatabase(url: url)
        let u = try await migrated.work(id: "u")
        let ddl = try XCTUnwrap(u?.ddl)
        XCTAssertEqual(ddl, original.replacingOccurrences(of: "隅に", with: "「隅」（）に"))
        XCTAssertEqual(u?.score, "{}")
        XCTAssertEqual(u?.svg, "<svg/>")
        XCTAssertEqual(u?.renderSeed, "18446744073709551615")
        XCTAssertEqual(u?.compositionSeed, "23")
        let first = try await migrated.migrationPlacement(workID: "u")
        let words = try JSONSerialization.jsonObject(with: XCTUnwrap(first)) as? [String: Any]
        XCTAssertEqual(words?["words"] as? [String], ["隅", "隅"])
        XCTAssertEqual(words?["consumed"] as? Bool, false)
        let n = try await migrated.migrationPlacement(workID: "n")
        let marker = try JSONSerialization.jsonObject(with: XCTUnwrap(n)) as? [String: Any]
        XCTAssertEqual(marker?["words"] as? [String], [])
        XCTAssertEqual(marker?["legacy_redraw"] as? Bool, true)
        try await raw.write { db in
            XCTAssertEqual(try String.fetchOne(db, sql: "SELECT json_extract(detail,'$.class') FROM saijiki_migration WHERE work_id='k'"), "K")
        }
        let snapshot = Data("{}".utf8)
        do {
            _ = try await migrated.compareAndSwapExecution(id: "missing", expectedRevision: 8, snapshot: snapshot, consumingMigrationOf: "u")
            XCTFail("A failed revision check must roll back the claim")
        } catch {}
        let unchanged = try await migrated.migrationPlacement(workID: "u")
        XCTAssertEqual(unchanged, first)
        _ = try await migrated.compareAndSwapExecution(id: "first", expectedRevision: nil, snapshot: snapshot, consumingMigrationOf: "u")
        do {
            _ = try await migrated.compareAndSwapExecution(id: "second", expectedRevision: nil, snapshot: snapshot, consumingMigrationOf: "u")
            XCTFail("Two requests spent the same migration")
        } catch {}
        let reopened = try InkuDatabase(url: url)
        try await save("child", source: ddl, db: reopened, parent: "u")
        let child = try await reopened.migrationPlacement(workID: "child")
        let consumed = try JSONSerialization.jsonObject(with: XCTUnwrap(child)) as? [String: Any]
        XCTAssertEqual(consumed?["consumed"] as? Bool, true)
        let again = try await reopened.work(id: "u")
        XCTAssertEqual(again, u)
        let reports = try FileManager.default.contentsOfDirectory(atPath: dir.path).filter { $0.hasSuffix("-v20.json") }
        XCTAssertEqual(reports.count, 1)
    }
}
