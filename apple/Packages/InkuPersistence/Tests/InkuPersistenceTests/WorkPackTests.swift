import Foundation
import GRDB
import InkuCore
import XCTest
@testable import InkuPersistence

final class WorkPackTests: XCTestCase {
    private func fixture(_ name: String = "workpack-minimal") -> URL {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        return root.appendingPathComponent("persistence/fixtures/\(name).inkupack")
    }
    private func renderDefaults() throws -> Data {
        let directory = fixture().deletingLastPathComponent().appendingPathComponent("saved-context")
        let request = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("import-mac-b409.request.json"))) as? [String: Any]
        return try JSONSerialization.data(withJSONObject: XCTUnwrap(request?["render_defaults"]))
    }

    func testRefinementFixtureAndDuplicate() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-refinement-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let db = try InkuDatabase(url: directory.appendingPathComponent("works.sqlite"))
        let reader = try WorkPackReader(url: fixture("workpack-refinement"))
        let imported = try await db.importWorkPack(reader, renderDefaults: renderDefaults())
        XCTAssertEqual(imported.workIDs, ["work-0", "work-1", "work-2"])
        XCTAssertEqual(imported.nodeRoots.count, 3)
        XCTAssertEqual(imported.annotationIDs, ["work-1"])
        XCTAssertEqual(imported.colophonIDs.count, 1)
        XCTAssertEqual(imported.refinementContextsSkipped, 1)
        let first = try await db.performanceContext(workID: "work-0")
        let current = try await db.performanceContext(workID: "work-1")
        let unknown = try await db.performanceContext(workID: "work-2")
        XCTAssertNil(first)
        XCTAssertNotNil(current)
        XCTAssertNil(unknown)
        let lines = try Data(contentsOf: fixture("workpack-refinement")).split(separator: 10)
        let rows = try lines.compactMap { try JSONSerialization.jsonObject(with: Data($0)) as? [String: Any] }
        let source = try XCTUnwrap(rows.first { $0["kind"] as? String == "history" && $0["id"] as? String == "work-1" })
        let refinement = try XCTUnwrap(rows.first { $0["kind"] as? String == "refinement" && $0["history_id"] as? String == "work-1" })
        let defaults = try JSONSerialization.jsonObject(with: renderDefaults())
        let request = try JSONSerialization.data(withJSONObject: ["action": "import_work", "history": source,
            "refinement": refinement, "render_defaults": defaults, "variation_id": "fixture"])
        let answer = try XCTUnwrap(JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any])
        let expected = try XCTUnwrap(answer["history"] as? [String: Any])
        let loaded = try await db.work(id: "work-1")
        let saved = try XCTUnwrap(loaded)
        XCTAssertEqual(saved.drawRoute, expected["draw_route"] as? String)
        XCTAssertEqual(saved.catalogMode, expected["catalog_mode"] as? String)
        XCTAssertEqual(saved.sketchRequested, expected["sketch_requested"] as? String ?? (expected["sketch_requested"] as? NSNumber)?.stringValue)
        XCTAssertEqual(saved.compositionRequested, expected["composition_requested"] as? String ?? (expected["composition_requested"] as? NSNumber)?.stringValue)
        let pack = directory.appendingPathComponent("roundtrip.inkupack")
        try await db.exportWorkPack(ids: ["work-1"], to: pack, host: "test", appVersion: "1", build: 1)
        let roundtrip = try WorkPackReader(url: pack)
        XCTAssertEqual(roundtrip.counts["refinement"], 1)
        let other = try InkuDatabase(url: directory.appendingPathComponent("roundtrip.sqlite"))
        _ = try await other.importWorkPack(roundtrip, renderDefaults: renderDefaults())
        let copied = try await other.work(id: "work-1")
        XCTAssertEqual(copied?.sketchRequested, saved.sketchRequested)
        XCTAssertEqual(copied?.compositionRequested, saved.compositionRequested)

        let duplicate = try await db.importWorkPack(reader, renderDefaults: renderDefaults())
        XCTAssertEqual(duplicate.skipped, 3)
        XCTAssertEqual(duplicate.refinementContextsSkipped, 0)
        let unchanged = try await db.performanceContext(workID: "work-1")
        XCTAssertEqual(unchanged, current)

        let existingDB = try InkuDatabase(url: directory.appendingPathComponent("existing.sqlite"))
        _ = try await existingDB.importWorkPack(WorkPackReader(url: fixture()))
        let skipped = try await existingDB.importWorkPack(reader, renderDefaults: renderDefaults())
        let absent = try await existingDB.performanceContext(workID: "work-1")
        XCTAssertEqual(skipped.skipped, 3)
        XCTAssertNil(absent)

        _ = try await db.permanentlyDelete(ids: ["work-1"], requireTrashed: false)
        let removed = try await db.performanceContext(workID: "work-1")
        XCTAssertNil(removed)
    }

    func testRetiredEditionsUseCoreMigration() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-retired-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let original = try String(contentsOf: fixture("workpack-refinement"), encoding: .utf8)
        for edition in ["inku.saijiki.v1", "inku.saijiki.v2", "inku.saijiki.v3"] {
            let file = directory.appendingPathComponent("\(edition).inkupack")
            let old = original.replacingOccurrences(of: #""saijiki":"inku.saijiki.v4""#, with: "\"saijiki\":\"\(edition)\"")
            XCTAssertNotEqual(old, original)
            try old.write(to: file, atomically: true, encoding: .utf8)
            let db = try InkuDatabase(url: directory.appendingPathComponent("\(edition).sqlite"))
            let result = try await db.importWorkPack(WorkPackReader(url: file), renderDefaults: renderDefaults())
            XCTAssertEqual(result.refinementContextsSkipped, 1, edition)
            let bytes = try await db.performanceContext(workID: "work-1")
            let context = try XCTUnwrap(bytes, edition)
            let object = try XCTUnwrap(JSONSerialization.jsonObject(with: context) as? [String: Any])
            let document = try XCTUnwrap(object["document"] as? [String: Any])
            let savedWork = try await db.work(id: "work-1")
            XCTAssertEqual(document["saijiki"] as? String, "inku.saijiki.v5")
            XCTAssertEqual(document["source"] as? String, savedWork?.ddl)
        }
    }

    func testMigrationPlacementSurvivesDuplicateAndRoundTrip() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let original = try String(contentsOf: fixture("workpack-refinement"), encoding: .utf8)
        for (place, words) in [("corner", ["corner"]), ("bottom", [])] {
            let source = original.replacingOccurrences(of: "place one small blue circle at center.",
                                                       with: "Place one blue circle at the \(place).")
            let file = dir.appendingPathComponent("\(place).inkupack")
            try source.write(to: file, atomically: true, encoding: .utf8)
            let url = dir.appendingPathComponent("\(place).sqlite")
            let db = try InkuDatabase(url: url)
            let reader = try WorkPackReader(url: file)
            _ = try await db.importWorkPack(reader, renderDefaults: renderDefaults())
            let first = try await db.migrationPlacement(workID: "work-1")
            let mark = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(first)) as? [String: Any])
            XCTAssertEqual(mark["words"] as? [String], words)
            XCTAssertEqual(mark["legacy_redraw"] as? Bool, true)
            XCTAssertEqual(mark["consumed"] as? Bool, false)
            for consumed in [false, true] {
                if consumed {
                    let raw = try DatabaseQueue(path: url.path)
                    try await raw.write { db in
                        try db.execute(sql: "UPDATE saijiki_migration SET placement=json_set(placement,'$.consumed',json('true'))")
                    }
                }
                let duplicate = try await db.importWorkPack(reader, renderDefaults: renderDefaults())
                XCTAssertTrue(duplicate.workIDs.isEmpty)
                let exported = dir.appendingPathComponent("\(place)-\(consumed).inkupack")
                try await db.exportWorkPack(ids: ["work-1"], to: exported, host: "test", appVersion: "1", build: 1)
                let copy = try InkuDatabase(url: dir.appendingPathComponent(UUID().uuidString))
                _ = try await copy.importWorkPack(WorkPackReader(url: exported), renderDefaults: renderDefaults())
                let marker = try await copy.migrationPlacement(workID: "work-1")
                let result = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(marker)) as? [String: Any])
                XCTAssertEqual(result["consumed"] as? Bool, consumed)
                XCTAssertEqual(result["words"] as? [String], words)
                XCTAssertEqual(result["legacy_redraw"] as? Bool, true)
                let saved = try await copy.work(id: "work-1")
                let bytes = try await copy.performanceContext(workID: "work-1")
                let record = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(bytes)) as? [String: Any])
                let document = try XCTUnwrap(record["document"] as? [String: Any])
                XCTAssertEqual(document["saijiki"] as? String, "inku.saijiki.v5")
                XCTAssertEqual(document["source"] as? String, saved?.ddl)
            }
        }
    }

    func testV11UpgradePreservesImportedWorks() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-v11-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let url = directory.appendingPathComponent("works.sqlite")
        let fresh = try InkuDatabase(url: url)
        _ = try await fresh.importWorkPack(WorkPackReader(url: fixture()))
        let raw = try DatabaseQueue(path: url.path)
        try await raw.write { db in
            try db.execute(sql: """
                DROP TABLE saijiki_migration;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v20-saijiki-v5';
                DELETE FROM schema_migrations WHERE identifier = 'swift-v19-render-platform-build';
                ALTER TABLE history DROP COLUMN render_build_number;
                ALTER TABLE history DROP COLUMN render_platform;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v18-kotei-requested';
                ALTER TABLE history DROP COLUMN kotei_requested;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v17-work-title';
                ALTER TABLE history DROP COLUMN title;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v16-execution-checked-revision';
                DROP TABLE execution_checks;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v15-draw-route-backfill';
                DROP TABLE saved_context_body_refs;
                DROP TABLE saved_context_bodies;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v14-saved-context-bodies';
                DROP TABLE imported_performance_contexts;
                DELETE FROM schema_migrations WHERE identifier = 'swift-v12-imported-performance-contexts';
                DELETE FROM schema_migrations WHERE identifier = 'swift-v13-saved-work-context';
                PRAGMA user_version = 11;
                """)
        }
        try raw.close()
        let migrated = try InkuDatabase(url: url)
        let restored = try await migrated.work(id: "work-1")
        let context = try await migrated.performanceContext(workID: "work-1")
        XCTAssertNotNil(restored)
        XCTAssertNil(context)
    }
    func testFixtureImportDuplicateAndRoundTrip() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-tests-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let db = try InkuDatabase(url: directory.appendingPathComponent("test.sqlite"))
        let reader = try WorkPackReader(url: fixture())
        XCTAssertEqual(reader.counts["history"], 3)
        let plan = try await db.importWorkPack(reader)
        XCTAssertEqual(plan.workIDs, ["work-0", "work-1", "work-2"])
        XCTAssertEqual(plan.nodeRoots["node-2"], "node-0")
        let duplicate = try await db.importWorkPack(reader)
        XCTAssertEqual(duplicate.skipped, 3)
        let saved = try await db.work(id: "work-0")
        XCTAssertEqual(saved?.renderSeed, "18446744073709551615")
        XCTAssertEqual(saved?.score, "{\"instructions\":[]}")
        let output = directory.appendingPathComponent("out.inkupack")
        try await db.exportWorkPack(ids: ["work-0", "work-1", "work-2"], to: output, host: "test", appVersion: "1", build: 1)
        let lines = try Data(contentsOf: output).split(separator: 10)
        XCTAssertTrue(lines.contains(Data(#"{"for_revision":1,"history_id":"work-1","kind":"annotation","note":"fixture note"}"#.utf8)))
        for (index, line) in lines.enumerated() {
            var object = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(line)) as? [String: Any])
            let request: [String: Any]
            if index == 0 {
                request = ["kind": "header", "exported_at": try XCTUnwrap(object["exported_at"]),
                           "producer": try XCTUnwrap(object["producer"]), "counts": try XCTUnwrap(object["counts"])]
            } else {
                request = ["kind": try XCTUnwrap(object.removeValue(forKey: "kind")), "record": object]
            }
            XCTAssertEqual(try WorkPackWire.encode(request), Data(line), "Core's canonical bytes for line \(index + 1)")
        }
        let reread = try WorkPackReader(url: output)
        XCTAssertEqual(reread.counts, reader.counts)
        let other = try InkuDatabase(url: directory.appendingPathComponent("other.sqlite"))
        let roundtrip = try await other.importWorkPack(reread)
        XCTAssertEqual(roundtrip.workIDs.count, 3)
        let copied = try await other.work(id: "work-0")
        XCTAssertEqual(copied?.renderSeed, saved?.renderSeed)
        XCTAssertEqual(copied?.score, saved?.score)
        let subset = directory.appendingPathComponent("subset.inkupack")
        try await db.exportWorkPack(ids: ["work-1", "work-2"], to: subset, host: "test", appVersion: "1", build: 1)
        let subsetReader = try WorkPackReader(url: subset)
        let partial = try InkuDatabase(url: directory.appendingPathComponent("partial.sqlite"))
        let subsetResult = try await partial.importWorkPack(subsetReader)
        XCTAssertEqual(subsetResult.nodeRoots, ["node-1": "node-1", "node-2": "node-1"])
        XCTAssertEqual(subsetResult.edgeIDs, ["edge-2"])
    }
    func testFailedOverwriteKeepsThePreviousPack() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-overwrite-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let db = try InkuDatabase(url: directory.appendingPathComponent("test.sqlite"))
        _ = try await db.importWorkPack(WorkPackReader(url: fixture()))
        let output = directory.appendingPathComponent("out.inkupack")
        let previous = Data("previous pack\n".utf8)
        try previous.write(to: output)
        do {
            try await db.exportWorkPack(ids: ["work-0", "work-1", "work-2"], to: output, host: "test", appVersion: "1", build: 1, byteLimit: 64)
            XCTFail("the export should have exceeded the byte limit")
        } catch WorkPackError.tooLarge {}
        XCTAssertEqual(try? Data(contentsOf: output), previous)
    }
    func testTrashedWorkIsSkippedAndCounted() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-trashed-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let db = try InkuDatabase(url: directory.appendingPathComponent("test.sqlite"))
        let reader = try WorkPackReader(url: fixture())
        _ = try await db.importWorkPack(reader)
        _ = try await db.setTrashed(ids: ["work-1"], trashed: true)
        let preview = try await db.previewWorkPack(reader)
        XCTAssertEqual(preview.skipped, 3)
        XCTAssertEqual(preview.skippedTrashed, 1)
        let again = try await db.importWorkPack(reader)
        XCTAssertEqual(again.workIDs, [])
        XCTAssertEqual(again.skipped, 3)
        XCTAssertEqual(again.skippedTrashed, 1)
    }

    func testPermanentlyDeletedWorkComesBackOnItsStoredLineage() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-tombstone-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        // Give the edges metadata, so that a permanent deletion's emptied metadata shows.
        var pack = Data()
        for line in try Data(contentsOf: fixture()).split(separator: 10) {
            var object = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(line)) as? [String: Any])
            if object["kind"] as? String == "lineage_edge" { object["metadata_json"] = #"{"fixture":1}"# }
            pack.append(try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys, .fragmentsAllowed]))
            pack.append(10)
        }
        let file = directory.appendingPathComponent("edges.inkupack")
        try pack.write(to: file)
        let url = directory.appendingPathComponent("test.sqlite")
        let db = try InkuDatabase(url: url)
        let reader = try WorkPackReader(url: file)
        _ = try await db.importWorkPack(reader)
        func lineage() throws -> (nodes: [[String: String?]], edges: [[String: String]], colophons: [String]) {
            let raw = try DatabaseQueue(path: url.path)
            defer { try? raw.close() }
            return try raw.read { db in
                let nodes = try Row.fetchAll(db, sql: "SELECT id,history_id,state,root_node_id,deleted_at FROM lineage_nodes ORDER BY id").map { row in
                    ["id": row["id"], "history_id": row["history_id"], "state": row["state"], "root": row["root_node_id"],
                     "deleted_at": (row["deleted_at"] as Int64?).map(String.init)] as [String: String?]
                }
                let edges = try Row.fetchAll(db, sql: "SELECT id,parent_node_id,child_node_id,metadata_json FROM lineage_edges ORDER BY id").map { row in
                    ["id": row["id"], "parent": row["parent_node_id"], "child": row["child_node_id"], "metadata": row["metadata_json"]] as [String: String]
                }
                return (nodes, edges, try String.fetchAll(db, sql: "SELECT target_node_id FROM auxiliary_colophons"))
            }
        }
        let original = try lineage()
        // Drawn from work-1, which was written from an image, work-2 is held through it alone.
        try await DatabaseQueue(path: url.path).write { db in
            for (id, image) in [("work-1", #","image_ddl":{}"#), ("work-2", "")] {
                try db.execute(sql: "INSERT INTO imported_performance_contexts (work_id, context) VALUES (?, ?)", arguments: [id,
                    Data(#"{"schema":"inku.saved-work-context.v2","authority":{"authority":"description_authoritative"}\#(image)}"#.utf8)])
            }
        }
        // The middle work: its node is the child of one stored edge and the parent of another, toward a live work.
        _ = try await db.permanentlyDelete(ids: ["work-1"], requireTrashed: false)
        XCTAssertEqual(try lineage().nodes[1]["state"], "tombstone")
        XCTAssertEqual(try lineage().edges.map { $0["metadata"] }, ["{}", #"{"description_locked":true}"#])
        let held = try await db.descriptionLocks(workIDs: ["work-2"])
        XCTAssertEqual(held, ["work-2": true])
        let middle = try await db.importWorkPack(reader)
        XCTAssertEqual(middle.workIDs, ["work-1"])
        XCTAssertEqual(middle.skipped, 2)
        XCTAssertEqual(middle.nodeRoots, ["node-1": "node-0"])
        XCTAssertEqual(middle.edgeIDs, [])
        XCTAssertEqual(middle.restoredEdgeIDs, ["edge-1", "edge-2"])
        let middleWork = try await db.work(id: "work-1")
        XCTAssertNotNil(middleWork)
        XCTAssertEqual(try lineage().nodes, original.nodes)
        XCTAssertEqual(try lineage().edges, original.edges)

        _ = try await db.permanentlyDelete(ids: ["work-0", "work-1", "work-2"], requireTrashed: false)
        let deleted = try lineage()
        XCTAssertEqual(deleted.nodes.map { $0["state"] }, ["tombstone", "tombstone", "tombstone"])
        XCTAssertEqual(deleted.edges.map { $0["metadata"] }, ["{}", "{}"])
        XCTAssertEqual(deleted.colophons, ["node-2"])
        let preview = try await db.previewWorkPack(reader)
        XCTAssertEqual(preview.workIDs, ["work-0", "work-1", "work-2"])
        let revived = try await db.importWorkPack(reader)
        XCTAssertEqual(revived.workIDs, ["work-0", "work-1", "work-2"])
        XCTAssertEqual(revived.skipped, 0)
        XCTAssertEqual(revived.skippedTrashed, 0)
        XCTAssertEqual(revived.edgeIDs, [])
        XCTAssertEqual(revived.restoredEdgeIDs, ["edge-1", "edge-2"])
        for id in revived.workIDs {
            let work = try await db.work(id: id)
            XCTAssertNotNil(work, id)
        }
        let restored = try lineage()
        XCTAssertEqual(restored.nodes, original.nodes)
        XCTAssertEqual(restored.edges, original.edges)
        XCTAssertEqual(restored.colophons, ["node-2"])
        let again = try await db.importWorkPack(reader)
        XCTAssertEqual(again.skipped, 3)
        XCTAssertEqual(again.skippedTrashed, 0)
    }

    func testPlannerMissingParentAndCollision() throws {
        let records: [WorkPackRecordIdentity] = [
            .init(kind: "history", key: "child", identity: ["id": "child", "node_id": "c"]),
            .init(kind: "history", key: "grandchild", identity: ["id": "grandchild", "node_id": "g"]),
            .init(kind: "lineage_node", key: "c", identity: ["id": "c", "history_id": "child"]),
            .init(kind: "lineage_node", key: "g", identity: ["id": "g", "history_id": "grandchild"]),
            .init(kind: "lineage_edge", key: "missing", identity: ["id": "missing", "parent": "p", "child": "c"]),
            .init(kind: "lineage_edge", key: "edge", identity: ["id": "edge", "parent": "c", "child": "g"])
        ]
        let counts = ["history": 2, "lineage_node": 2, "lineage_edge": 2, "annotation": 0, "colophon": 0]
        let plan = try WorkPackWire.plan(counts: counts, records: records, existing: .init())
        XCTAssertEqual(plan.nodeRoots, ["c": "c", "g": "c"])
        XCTAssertEqual(plan.edgeIDs, ["edge"])
        let duplicate = try WorkPackWire.plan(counts: counts, records: records,
                                              existing: .init(works: ["child"], nodeRoots: ["c": "c"]))
        XCTAssertEqual(duplicate.skipped, 1)
        XCTAssertEqual(duplicate.nodeRoots["g"], "c")
    }

    func testReadsLegacySwiftEscapesAndOmitsEmptyAnnotationOnExport() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-legacy-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let lines = try Data(contentsOf: fixture()).split(separator: 10)
        var legacy = Data()
        for line in lines {
            var object = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(line)) as? [String: Any])
            if object["kind"] as? String == "annotation" {
                object["note"] = ""
                object["for_revision"] = 0
            }
            if object["id"] as? String == "work-0" {
                object["draw_route"] = "stages"
            }
            legacy.append(try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys, .fragmentsAllowed]))
            legacy.append(10)
        }
        XCTAssertTrue(String(decoding: legacy, as: UTF8.self).contains(#"\/"#))
        XCTAssertTrue(String(decoding: legacy, as: UTF8.self).contains(#""note":"""#))
        let old = directory.appendingPathComponent("legacy.inkupack")
        try legacy.write(to: old)
        let reader = try WorkPackReader(url: old)
        XCTAssertEqual(reader.counts["annotation"], 1)
        let db = try InkuDatabase(url: directory.appendingPathComponent("test.sqlite"))
        let imported = try await db.importWorkPack(reader)
        XCTAssertEqual(imported.workIDs, ["work-0", "work-1", "work-2"])
        let importedWork = try await db.work(id: "work-0")
        XCTAssertEqual(importedWork?.drawRoute, "stages")

        let output = directory.appendingPathComponent("out.inkupack")
        try await db.exportWorkPack(ids: imported.workIDs, to: output, host: "test", appVersion: "1", build: 1)
        let exported = try String(contentsOf: output, encoding: .utf8)
        XCTAssertFalse(exported.contains(#"\/"#))
        XCTAssertFalse(exported.contains(#""kind":"annotation""#))
        XCTAssertTrue(exported.contains(#""draw_route":"stages""#))
        XCTAssertEqual(try WorkPackReader(url: output).counts["annotation", default: 0], 0)
    }

    func testImportFillsAnEmptyColorMapFromTheCatalog() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-color-map-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        var pack = Data()
        for line in try Data(contentsOf: fixture()).split(separator: 10) {
            var object = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(line)) as? [String: Any])
            switch object["id"] as? String {
            case "work-0": object["render_color_catalog_id"] = "kept"; object["render_color_map"] = NSNull()
            case "work-1": object["render_color_catalog_id"] = "kept"; object["render_color_map"] = ##"{"black":"#101010"}"##
            default: break
            }
            pack.append(try JSONSerialization.data(withJSONObject: object, options: [.sortedKeys, .fragmentsAllowed]))
            pack.append(10)
        }
        let file = directory.appendingPathComponent("old.inkupack")
        try pack.write(to: file)
        let maps = try JSONSerialization.data(withJSONObject: ["kept": ["black": "#222222", "palette:Ink": "#222222"]])
        let db = try InkuDatabase(url: directory.appendingPathComponent("test.sqlite"))
        _ = try await db.importWorkPack(WorkPackReader(url: file), colorMaps: maps)
        let work = try await db.work(id: "work-0")
        let filled = try XCTUnwrap(work?.renderColorMap)
        XCTAssertEqual(try JSONSerialization.jsonObject(with: Data(filled.utf8)) as? [String: String],
                       ["black": "#222222", "palette:Ink": "#222222"])
        let kept = try await db.work(id: "work-1")?.renderColorMap
        XCTAssertEqual(kept, ##"{"black":"#101010"}"##)
        let noCatalog = try await db.work(id: "work-2")?.renderColorMap
        XCTAssertNil(noCatalog)
    }

    func testConstraintFailureRollsBackEveryWork() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-rollback-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let db = try InkuDatabase(url: directory.appendingPathComponent("test.sqlite"))
        let reader = try WorkPackReader(url: fixture())
        _ = try await db.importWorkPack(reader)
        let text = try String(contentsOf: fixture(), encoding: .utf8)
            .replacingOccurrences(of: "work-", with: "other-work-")
            .replacingOccurrences(of: "node-", with: "other-node-")
            .replacingOccurrences(of: "edge-", with: "other-edge-")
        let file = directory.appendingPathComponent("collision.inkupack")
        try text.write(to: file, atomically: true, encoding: .utf8)
        let collision = try WorkPackReader(url: file)
        do { _ = try await db.importWorkPack(collision); XCTFail("duplicate colophon must fail") }
        catch { }
        let newWork = try await db.work(id: "other-work-0")
        XCTAssertNil(newWork)
        let edgeCollision = text.replacingOccurrences(of: "other-edge-", with: "edge-")
            .replacingOccurrences(of: "colophon-1", with: "other-colophon-1")
        try edgeCollision.write(to: file, atomically: true, encoding: .utf8)
        let edgeReader = try WorkPackReader(url: file)
        do { _ = try await db.importWorkPack(edgeReader); XCTFail("duplicate edge must fail") }
        catch { }
        let rolledBack = try await db.work(id: "other-work-0")
        XCTAssertNil(rolledBack)
    }

    func testInvalidWorkPackShowsLocalizedMessageWithoutDiagnosticReason() {
        let error = WorkPackError.invalid("truncated line")
        XCTAssertEqual(error.localizedDescription, "作品パックが壊れています。")
        XCTAssertEqual(error.message(language: "ja"), "作品パックが壊れています。")
        XCTAssertEqual(error.message(language: "en"), "The work pack is damaged.")
    }

    func testRejectsTruncationAndNewerVersion() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("workpack-invalid-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let text = try String(contentsOf: fixture(), encoding: .utf8)
        let file = directory.appendingPathComponent("bad.inkupack")
        try String(text.dropLast()).write(to: file, atomically: true, encoding: .utf8)
        XCTAssertThrowsError(try WorkPackReader(url: file))
        try text.replacingOccurrences(of: "\"format_version\":1", with: "\"format_version\":2").write(to: file, atomically: true, encoding: .utf8)
        XCTAssertThrowsError(try WorkPackReader(url: file)) { XCTAssertTrue($0 is WorkPackError) }
    }
}
