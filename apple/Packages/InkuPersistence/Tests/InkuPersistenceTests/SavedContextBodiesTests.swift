import Foundation
import CryptoKit
import GRDB
import InkuCore
import SQLite3
import Testing
@testable import InkuPersistence

struct SavedContextBodiesTests {
    @Test func v13MigrationBackupAndFailedMigrationCleanup() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-v13-backup-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        _ = try InkuDatabase(url: url, migrationLimit: 13)
        var handle: OpaquePointer?
        #expect(sqlite3_open(url.path, &handle) == SQLITE_OK)
        defer { sqlite3_close(handle) }
        #expect(sqlite3_exec(handle, "BEGIN IMMEDIATE", nil, nil, nil) == SQLITE_OK)
        #expect(throws: (any Error).self) { try InkuDatabase(url: url) }
        #expect(sqlite3_exec(handle, "ROLLBACK", nil, nil, nil) == SQLITE_OK)
        let inspect = try DatabaseQueue(path: url.path)
        #expect(try inspect.read { try Int.fetchOne($0, sql: "PRAGMA user_version") } == 13)
        try inspect.close()
        let afterFailure = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
        #expect(!afterFailure.contains { $0.lastPathComponent.hasPrefix(".inku-before-migration-") || $0.lastPathComponent.hasPrefix(".inku-migration-report-") })
        _ = try InkuDatabase(url: url)
        let afterSuccess = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
        #expect(afterSuccess.filter { $0.lastPathComponent.hasPrefix(".inku-before-migration-v13-") }.count == 1)
    }

    @Test func migratesSharedBodiesAndRemovesOnlyUnreferencedBodies() async throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = root.appendingPathComponent("persistence/fixtures/saved-context/v2-compact.request.json")
        let request = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: fixture)) as? [String: Any])
        let bytes = try #require(request["bytes"] as? String)
        let sourceContext = try #require(JSONSerialization.jsonObject(with: Data(bytes.utf8)) as? [String: Any])
        let document = try #require(sourceContext["document"] as? [String: Any])
        let ddl = try #require(document["source"] as? String)
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-v14-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        _ = try InkuDatabase(url: url, migrationLimit: 13)
        let raw = try DatabaseQueue(path: url.path)
        try await raw.write { db in
            for id in ["first", "run_0"] {
                try db.execute(sql: "INSERT INTO history (id,at,input,score,svg,ddl,render_canvas_aspect_ratio) VALUES (?,1,'fixture','{}','<svg/>',?,1.0)", arguments: [id, ddl])
            }
            try db.execute(sql: "INSERT INTO imported_performance_contexts(work_id,context) VALUES ('first',?)", arguments: [Data(bytes.utf8)])
            try db.execute(sql: "INSERT INTO execution_snapshots(id,revision,snapshot) VALUES ('run',0,?)", arguments: [Data("{}".utf8)])
            let context = try JSONSerialization.jsonObject(with: Data(bytes.utf8))
            let acknowledgement = try JSONSerialization.data(withJSONObject: ["work_id": "run_0", "performance": context])
            try db.execute(sql: "INSERT INTO effect_acknowledgements(execution_id,effect_id,revision,snapshot_sha256,acknowledgement,save_payload_sha256) VALUES ('run','save-render:0',0,?,?,?)",
                arguments: [Data(repeating: 0, count: 32), acknowledgement, Data(repeating: 0, count: 32)])
            try db.execute(sql: "INSERT INTO history (id,at,input,score,svg) VALUES ('refused',1,'fixture','{}','<svg/>')")
            try db.execute(sql: "INSERT INTO imported_performance_contexts(work_id,context) VALUES ('refused',?)",
                           arguments: [Data(#"{"schema":"inku.saved-work-context.v1"}"#.utf8)])
        }
        let ackBefore = try #require(try await raw.read { try String.fetchOne($0, sql: "SELECT json_extract(CAST(acknowledgement AS TEXT), '$.performance') FROM effect_acknowledgements WHERE execution_id = 'run'") })
        let expectedACK = try SavedContextBodies.compact(Data(ackBefore.utf8))
        try raw.close()
        // Compare the compact bytes before the subsequent vocabulary upgrade rewrites the document.
        let db = try InkuDatabase(url: url, migrationLimit: 19)
        let reports = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
        let reportURL = try #require(reports.first { $0.lastPathComponent.hasPrefix(".inku-migration-report-") && $0.lastPathComponent.hasSuffix("-v14.json") })
        let report = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: reportURL)) as? [String: Any])
        #expect(report["refused"] as? Int == 1)
        let first = try #require(await db.performanceContext(workID: "first"))
        let second = try #require(await db.performanceContext(workID: "run_0"))
        let decoded = try #require(JSONSerialization.jsonObject(with: first) as? [String: Any])
        let decodedSecond = try #require(JSONSerialization.jsonObject(with: second) as? [String: Any])
        #expect(NSDictionary(dictionary: decoded).isEqual(to: decodedSecond))
        #expect(decoded["schema"] as? String == "inku.saved-work-context.v1")
        func pluginContext(_ input: String) throws -> [String: Any] {
            let request: [String: Any] = ["action": "work_plugin_context", "work_kind": "saved", "language": "ja",
                                          "context_bytes": input, "disabled_packages": [String]()]
            return try #require(JSONSerialization.jsonObject(with: InkuCore.savedWork(JSONSerialization.data(withJSONObject: request))) as? [String: Any])
        }
        let originalPlugins = try pluginContext(bytes)
        let restoredPlugins = try pluginContext(String(decoding: first, as: UTF8.self))
        #expect(originalPlugins["outcome"] as? String == "ok")
        #expect(NSDictionary(dictionary: originalPlugins).isEqual(to: restoredPlugins))
        func callsAndExport(_ plugins: [String: Any]) throws -> (Data, Data) {
            let calls: [String: Any] = ["source": ddl, "language": "ja", "definitions": plugins["definitions"]!,
                "summaries": plugins["summaries"]!, "locks": plugins["locks"]!, "compiler": plugins["compiler"]!,
                "enabled": plugins["enabled"]!, "disabled": plugins["disabled"]!, "plugin_names": plugins["plugin_names"]!]
            let export: [String: Any] = ["action": "ddl_export", "ddl": ddl, "language": "ja",
                "definitions": plugins["definitions"]!, "summaries": plugins["summaries"]!, "locks": plugins["locks"]!]
            return (InkuCore.pluginCalls(try JSONSerialization.data(withJSONObject: calls)),
                    InkuCore.savedWork(try JSONSerialization.data(withJSONObject: export)))
        }
        let originalOutput = try callsAndExport(originalPlugins), restoredOutput = try callsAndExport(restoredPlugins)
        let callsAnswer = try #require(JSONSerialization.jsonObject(with: restoredOutput.0) as? [String: Any])
        let exportAnswer = try #require(JSONSerialization.jsonObject(with: restoredOutput.1) as? [String: Any])
        #expect(callsAnswer["entries"] is [Any])
        #expect(exportAnswer["outcome"] as? String == "ok")
        #expect(originalOutput.0 == restoredOutput.0)
        #expect(originalOutput.1 == restoredOutput.1)
        let pack = directory.appendingPathComponent("shared.inkupack")
        try await db.exportWorkPack(ids: ["first"], to: pack, host: "test", appVersion: "1", build: 1)
        let lines = try Data(contentsOf: pack).split(separator: 10)
        let exported = try lines.compactMap { try JSONSerialization.jsonObject(with: Data($0)) as? [String: Any] }
        var refinement = try #require(exported.first { $0["kind"] as? String == "refinement" })
        refinement.removeValue(forKey: "kind")
        let priorRequest: [String: Any] = ["action": "export_refinement", "bytes": bytes,
                                           "history": ["id": "first", "catalog_mode": NSNull(), "draw_route": "read_and_draw"]]
        // v15 filled the route of this work: its context holds a description's reading.
        let prior = try #require(JSONSerialization.jsonObject(with: InkuCore.savedWork(JSONSerialization.data(withJSONObject: priorRequest))) as? [String: Any])
        var expected = try #require(prior["record"] as? [String: Any])
        var config = try #require(expected["config"] as? [String: Any])
        config["catalogs"] = [Any](); expected["config"] = config
        #expect(NSDictionary(dictionary: expected).isEqual(to: refinement))
        let importFixture = root.appendingPathComponent("persistence/fixtures/saved-context/import-mac-b409.request.json")
        let importRequest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: importFixture)) as? [String: Any])
        let defaults = try JSONSerialization.data(withJSONObject: #require(importRequest["render_defaults"]))
        let imported = try InkuDatabase(url: directory.appendingPathComponent("imported.sqlite"))
        let importPlan = try await imported.importWorkPack(WorkPackReader(url: pack), renderDefaults: defaults)
        #expect(importPlan.refinementContextsSkipped == 0)
        let importedBytes = try #require(await imported.performanceContext(workID: "first"))
        let importedContext = try #require(JSONSerialization.jsonObject(with: importedBytes) as? [String: Any])
        #expect(importedContext["schema"] as? String == "inku.saved-work-context.v1")
        let inspect = try DatabaseQueue(path: url.path)
        let initial = try await inspect.read { db in
            (try Int.fetchOne(db, sql: "SELECT count(*) FROM saved_context_bodies") ?? 0,
             try Int.fetchOne(db, sql: "SELECT count(*) FROM saved_context_body_refs") ?? 0,
             try String.fetchOne(db, sql: "SELECT json_extract(CAST(context AS TEXT),'$.schema') FROM imported_performance_contexts WHERE work_id = 'first'"))
        }
        #expect(initial.0 > 0)
        #expect(initial.1 == initial.0 * 2)
        #expect(initial.2 == "inku.saved-work-context.v2")
        let storedBytes = try #require(try await inspect.read { try Data.fetchOne($0, sql: "SELECT context FROM imported_performance_contexts WHERE work_id = 'first'") })
        let compact = try SavedContextBodies.compact(Data(bytes.utf8))
        #expect(storedBytes == Data(compact.bytes.utf8))
        #expect(SHA256.hash(data: storedBytes).map { String(format: "%02x", $0) }.joined() == compact.digest)
        let storedACK = try #require(try await inspect.read { try String.fetchOne($0, sql: "SELECT json_extract(CAST(acknowledgement AS TEXT), '$.performance') FROM effect_acknowledgements WHERE execution_id = 'run'") })
        #expect(storedACK == expectedACK.bytes)
        _ = try await db.permanentlyDelete(ids: ["first"], requireTrashed: false)
        #expect(try await inspect.read { try Int.fetchOne($0, sql: "SELECT count(*) FROM saved_context_bodies") } == initial.0)
        #expect(try await db.performanceContext(workID: "run_0") == second)
        _ = try await db.permanentlyDelete(ids: ["run_0"], requireTrashed: false)
        #expect(try await inspect.read { try Int.fetchOne($0, sql: "SELECT count(*) FROM saved_context_bodies") } == 0)
        try inspect.close()
    }
}
