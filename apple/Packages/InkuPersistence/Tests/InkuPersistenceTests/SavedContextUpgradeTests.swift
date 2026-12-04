import Foundation
import GRDB
import InkuCore
import Testing
@testable import InkuPersistence

struct SavedContextUpgradeTests {
    private func fixture(_ name: String) throws -> [String: Any] {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let url = root.appendingPathComponent("persistence/fixtures/saved-context/\(name).request.json")
        return try #require(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    }

    @Test func migratesV12DrawnAndImported() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-v13-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        _ = try InkuDatabase(url: url, migrationLimit: 12)
        let drawn = try JSONSerialization.data(withJSONObject: fixture("upgrade-swift-performance-v1"))
        let imported = try JSONSerialization.data(withJSONObject: fixture("upgrade-swift-imported"))
        let queue = try DatabaseQueue(path: url.path)
        try await queue.write { db in
            for (id, data) in [("run_0", drawn), ("imported", imported)] {
                let request = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
                let facts = try #require(request["facts"] as? [String: Any])
                let history = try #require(facts["history"] as? [String: Any])
                let json = try JSONSerialization.data(withJSONObject: history)
                let columns = history.keys.sorted()
                let fields = (["id", "at", "input", "score", "svg"] + columns).map { "\"\($0)\"" }.joined(separator: ",")
                let values = (["?", "1", "'fixture'", "'{}'", "'<svg/>'"] + columns.map { "json_extract(?, '$.\($0)')" }).joined(separator: ",")
                try db.execute(sql: "INSERT INTO history (\(fields)) VALUES (\(values))",
                    arguments: StatementArguments([id] + Array(repeating: String(decoding: json, as: UTF8.self), count: columns.count)))
                let context = try #require(request["context"])
                if id == "run_0" {
                    try db.execute(sql: "INSERT INTO execution_snapshots (id,revision,snapshot) VALUES ('run',0,?)", arguments: [Data("{}".utf8)])
                    let ack = try JSONSerialization.data(withJSONObject: ["work_id": id, "performance": context])
                    try db.execute(sql: """
                        INSERT INTO effect_acknowledgements (execution_id,effect_id,revision,snapshot_sha256,acknowledgement,save_payload_sha256)
                        VALUES ('run','save-render:0',0,?,?,?)
                        """, arguments: [Data(repeating: 0, count: 32), ack, Data(repeating: 0, count: 32)])
                } else {
                    try db.execute(sql: "INSERT INTO imported_performance_contexts VALUES (?,?)",
                                   arguments: [id, try JSONSerialization.data(withJSONObject: context)])
                }
            }
        }
        let refusedURL = directory.appendingPathComponent("refused.sqlite")
        let refusedDB = try DatabaseQueue(path: refusedURL.path)
        try queue.backup(to: refusedDB)
        try await refusedDB.write { db in
            try db.execute(sql: "UPDATE imported_performance_contexts SET context = '{broken'")
        }
        try refusedDB.close()
        try queue.close()
        #expect(throws: InkuPersistence.PersistenceError.self) { try InkuDatabase(url: refusedURL) }
        let refusedCheck = try DatabaseQueue(path: refusedURL.path)
        let unchanged = try await refusedCheck.read { db in
            (try Int.fetchOne(db, sql: "PRAGMA user_version"),
             try String.fetchOne(db, sql: "SELECT json_extract(CAST(acknowledgement AS TEXT), '$.performance.schema') FROM effect_acknowledgements"))
        }
        #expect(unchanged.0 == 12)
        #expect(unchanged.1 == "inku.swift-saved-performance.v1")
        try refusedCheck.close()
        let refusedArtifacts = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
            .filter { $0.lastPathComponent.hasPrefix(".inku-migration-report-") || $0.lastPathComponent.hasPrefix(".inku-before-migration-") }
        #expect(refusedArtifacts.isEmpty)
        let migrated = try InkuDatabase(url: url)
        let reports = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
            .filter { $0.lastPathComponent.hasPrefix(".inku-migration-report-") && $0.lastPathComponent.hasSuffix("-v13.json") }
        let reportURL = try #require(reports.first)
        let permissions = try FileManager.default.attributesOfItem(atPath: reportURL.path)[.posixPermissions] as? Int
        #expect(permissions == 0o600)
        let report = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: reportURL)) as? [String: Any])
        #expect((report["refusals"] as? [[String: Any]])?.isEmpty == true)
        for id in ["run_0", "imported"] {
            let bytes = try await migrated.performanceContext(workID: id)
            let requiredBytes = try #require(bytes)
            let context = try #require(JSONSerialization.jsonObject(with: requiredBytes) as? [String: Any])
            #expect(context["schema"] as? String == "inku.saved-work-context.v1")
        }
        let reopened = try DatabaseQueue(path: url.path)
        #expect(try await reopened.read { try Int.fetchOne($0, sql: "PRAGMA user_version") } == InkuDatabase.currentSchemaVersion)
        try reopened.close()
    }

    @Test func updatesDrawnAndImportedAndRollsBackRefusal() throws {
        let queue = try DatabaseQueue()
        let drawn = try fixture("upgrade-swift-performance-v1")
        let imported = try fixture("upgrade-swift-imported")
        try queue.write { db in
            try db.execute(sql: """
                CREATE TABLE history (id TEXT PRIMARY KEY, ddl TEXT, catalog_id TEXT, catalog_mode TEXT,
                    composition_requested INTEGER, composition_seed TEXT, draw_route TEXT, render_canvas_aspect_id TEXT,
                    render_color_catalog_id TEXT, render_color_map TEXT, render_seed TEXT, render_wild INTEGER,
                    sketch_requested INTEGER, sketch_state TEXT);
                CREATE TABLE effect_acknowledgements (execution_id TEXT, effect_id TEXT, acknowledgement BLOB);
                CREATE TABLE imported_performance_contexts (work_id TEXT, context BLOB);
                """)
            for (id, request) in [("drawn", drawn), ("imported", imported)] {
                let facts = try #require(request["facts"] as? [String: Any])
                let history = try #require(facts["history"] as? [String: Any])
                let columns = history.keys.sorted()
                let json = try JSONSerialization.data(withJSONObject: history)
                let fields = (["id"] + columns).map { "\"\($0)\"" }.joined(separator: ",")
                let values = (["?"] + columns.map { "json_extract(?, '$.\($0)')" }).joined(separator: ",")
                try db.execute(sql: "INSERT INTO history (\(fields)) VALUES (\(values))",
                    arguments: StatementArguments([id] + Array(repeating: String(decoding: json, as: UTF8.self), count: columns.count)))
                let context = try #require(request["context"])
                if id == "drawn" {
                    let ack = try JSONSerialization.data(withJSONObject: ["work_id": id, "performance": context])
                    try db.execute(sql: "INSERT INTO effect_acknowledgements VALUES ('run', 'save', ?)", arguments: [ack])
                } else {
                    try db.execute(sql: "INSERT INTO imported_performance_contexts VALUES (?, ?)",
                                   arguments: [id, try JSONSerialization.data(withJSONObject: context)])
                }
            }
        }
        let rollback = try DatabaseQueue()
        try queue.backup(to: rollback)
        try queue.write { db in
            let facts = try #require(drawn["facts"] as? [String: Any])
            var request = drawn
            var actualFacts = facts
            actualFacts["variation_id"] = "run"
            request["facts"] = actualFacts
            let response = try #require(JSONSerialization.jsonObject(with: InkuCore.savedWork(JSONSerialization.data(withJSONObject: request))) as? [String: Any])
            let bytes = try #require(response["bytes"] as? String)
            let report = try SavedContextUpgrade.inspect(db, apply: true)
            #expect(report.checked == 2)
            #expect(report.refusals.isEmpty)
            let schema = try String.fetchOne(db, sql: "SELECT json_extract(CAST(context AS TEXT), '$.schema') FROM imported_performance_contexts")
            #expect(schema == "inku.saved-work-context.v1")
            let stored = try String.fetchOne(db, sql: "SELECT json_extract(CAST(acknowledgement AS TEXT), '$.performance') FROM effect_acknowledgements")
            #expect(stored == bytes)
        }

        try rollback.write { db in
            try db.execute(sql: "UPDATE imported_performance_contexts SET context = '{\"schema\":\"bad\"}'")
        }
        struct Refused: Error {}
        #expect(throws: Refused.self) {
            try rollback.write { db in
                let report = try SavedContextUpgrade.inspect(db, apply: true)
                if !report.refusals.isEmpty { throw Refused() }
            }
        }
        let original = try rollback.read { db in
            try String.fetchOne(db, sql: "SELECT json_extract(CAST(acknowledgement AS TEXT), '$.performance.schema') FROM effect_acknowledgements")
        }
        #expect(original == "inku.swift-saved-performance.v1")
    }
}
