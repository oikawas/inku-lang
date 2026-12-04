import Foundation
import GRDB
import Testing
@testable import InkuPersistence

struct DrawRouteBackfillTests {
    private func seed(_ url: URL) async throws -> (ack: [String: Data], imported: [String: Data]) {
        _ = try InkuDatabase(url: url, migrationLimit: 14)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        // route (NULL, "" or recorded), then the saved context kept with the work
        let works: [(id: String, route: String?, context: String?, imported: Bool)] = [
            ("top-null-route", nil, #"{"schema":"inku.saved-work-context.v1","description_ddl":{"source":"x"},"config":{}}"#, false),
            ("top-empty-route", "", #"{"schema":"inku.saved-work-context.v1","description_ddl":{"source":"x"}}"#, false),
            ("config-only", nil, #"{"schema":"inku.saved-work-context.v1","description_ddl":null,"config":{"description_ddl":{"flag":true}}}"#, false),
            ("neither", nil, #"{"schema":"inku.saved-work-context.v1","description_ddl":null,"config":{"description_ddl":null}}"#, false),
            ("absent", nil, #"{"schema":"inku.saved-work-context.v1","config":{}}"#, false),
            ("has-route", "stages", #"{"schema":"inku.saved-work-context.v1","description_ddl":{"source":"x"}}"#, false),
            ("imported-top", nil, #"{"schema":"inku.saved-work-context.v1","description_ddl":{"source":"y"}}"#, true),
            ("imported-config", "", #"{"schema":"inku.saved-work-context.v1","config":{"description_ddl":{"flag":true}}}"#, true),
            ("imported-neither", nil, #"{"schema":"inku.saved-work-context.v1","config":{}}"#, true),
            ("unreadable", nil, "not json", true),
            ("no-context", nil, nil, false),
        ]
        return try await raw.write { db in
            var ack: [String: Data] = [:], imported: [String: Data] = [:]
            try db.execute(sql: "INSERT INTO execution_snapshots(id,revision,snapshot) VALUES ('run',0,?)", arguments: [Data("{}".utf8)])
            for (index, work) in works.enumerated() {
                try db.execute(sql: "INSERT INTO history (id,at,input,score,svg,draw_route) VALUES (?,1,'fixture','{}','<svg/>',?)", arguments: [work.id, work.route])
                guard let context = work.context else { continue }
                if work.imported {
                    let bytes = Data(context.utf8)
                    try db.execute(sql: "INSERT INTO imported_performance_contexts(work_id,context) VALUES (?,?)", arguments: [work.id, bytes])
                    imported[work.id] = bytes
                } else {
                    let object = try JSONSerialization.jsonObject(with: Data(context.utf8))
                    let bytes = try JSONSerialization.data(withJSONObject: ["work_id": work.id, "performance": object], options: [.sortedKeys])
                    try db.execute(sql: "INSERT INTO effect_acknowledgements(execution_id,effect_id,revision,snapshot_sha256,acknowledgement,save_payload_sha256) VALUES ('run',?,0,?,?,?)",
                                   arguments: ["save-render:\(index)", Data(repeating: 0, count: 32), bytes, Data(repeating: 0, count: 32)])
                    ack[work.id] = bytes
                }
            }
            return (ack, imported)
        }
    }

    @Test func v14DatabaseMigratesToV15FillsOnlyTheRuleAndKeepsContextBytes() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-v15-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        let before = try await seed(url)
        _ = try InkuDatabase(url: url)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        #expect(try await raw.read { try Int.fetchOne($0, sql: "PRAGMA user_version") } == InkuDatabase.currentSchemaVersion)
        #expect(try await raw.read { try String.fetchAll($0, sql: "SELECT identifier FROM schema_migrations WHERE identifier = 'swift-v15-draw-route-backfill'") }.count == 1)
        let routes = try await raw.read { db in
            Dictionary(uniqueKeysWithValues: try Row.fetchAll(db, sql: "SELECT id, draw_route FROM history").map { ($0["id"] as String, $0["draw_route"] as String?) })
        }
        for id in ["top-null-route", "top-empty-route", "config-only", "imported-top", "imported-config"] {
            #expect(routes[id] == .some("read_and_draw"), "\(id)")
        }
        for id in ["neither", "absent", "imported-neither", "unreadable", "no-context"] {
            #expect(routes[id] == .some(nil), "\(id)")
        }
        #expect(routes["has-route"] == .some("stages"))
        let afterAck = try await raw.read { db in
            Dictionary(uniqueKeysWithValues: try Row.fetchAll(db, sql: "SELECT json_extract(CAST(acknowledgement AS TEXT),'$.work_id') AS id, acknowledgement AS bytes FROM effect_acknowledgements").map { ($0["id"] as String, $0["bytes"] as Data) })
        }
        let afterImported = try await raw.read { db in
            Dictionary(uniqueKeysWithValues: try Row.fetchAll(db, sql: "SELECT work_id, context FROM imported_performance_contexts").map { ($0["work_id"] as String, $0["context"] as Data) })
        }
        #expect(afterAck == before.ack)
        #expect(afterImported == before.imported)
        let files = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
        #expect(files.filter { $0.lastPathComponent.hasPrefix(".inku-before-migration-v14-") }.count == 1)
        let reportURL = try #require(files.first { $0.lastPathComponent.hasSuffix("-v15.json") })
        let report = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: reportURL)) as? [String: Int])
        #expect(report["filledTopLevel"] == 3)
        #expect(report["filledConfig"] == 2)
        #expect(report["unreadableContext"] == 1)
        #expect(report["withoutDescription"] == 3)
        #expect(report["withoutContext"] == 1)
    }

    @Test func secondOpenDoesNotRunAgain() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-v15-twice-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        _ = try await seed(url)
        _ = try InkuDatabase(url: url)
        let raw = try DatabaseQueue(path: url.path)
        try await raw.write { try $0.execute(sql: "UPDATE history SET draw_route = NULL WHERE id = 'top-null-route'") }
        try raw.close()
        _ = try InkuDatabase(url: url)
        let check = try DatabaseQueue(path: url.path)
        defer { try? check.close() }
        #expect(try await check.read { try String.fetchOne($0, sql: "SELECT draw_route FROM history WHERE id = 'top-null-route'") } == nil)
    }
}
