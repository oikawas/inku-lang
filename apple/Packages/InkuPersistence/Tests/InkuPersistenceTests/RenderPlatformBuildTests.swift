import Foundation
import GRDB
import InkuCore
import XCTest
@testable import InkuPersistence

/// The device and build that drew a work (2026-12-07): Swift v19 adds `history.render_platform` and
/// `history.render_build_number`, fills them once from the saved provenance and carries them in a work pack.
final class RenderPlatformBuildTests: XCTestCase {
    private func directory() throws -> URL {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("render-platform-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: directory) }
        return directory
    }

    func testV18DatabaseGainsTheColumnsAndFillsOnlyWorksThisDatabaseDrewOutsideTheReplayFamily() async throws {
        let root = try directory()
        let url = root.appendingPathComponent("works.sqlite")
        _ = try InkuDatabase(url: url, migrationLimit: 18)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        // (id, the saved provenance.build or nil for no acknowledgement, the edge kind to the parent)
        let works: [(id: String, build: String?, kind: String?)] = [
            ("drawn", "600", nil),
            ("edited", "601", "description_edit"),
            ("no-provenance", "", nil),
            ("no-context", nil, nil),
        ] + RenderPlatformBackfill.replayKinds.map { ("child-\($0)", "600", $0) }
        let before = try await raw.write { db -> [Data] in
            try db.execute(sql: "INSERT INTO execution_snapshots(id,revision,snapshot) VALUES ('run',0,?)", arguments: [Data("{}".utf8)])
            var acknowledgements: [Data] = []
            for (index, work) in works.enumerated() {
                try db.execute(sql: "INSERT INTO history (id, at, input, score, svg, lineage_node_id) VALUES (?, 1, 'a work', '{}', '<svg/>', ?)",
                               arguments: [work.id, "node-\(work.id)"])
                try db.execute(sql: "INSERT INTO lineage_nodes (id, history_id, state, at) VALUES (?, ?, 'active', 1)", arguments: ["node-\(work.id)", work.id])
                if let kind = work.kind {
                    try db.execute(sql: "INSERT INTO lineage_edges (id, parent_node_id, child_node_id, derivation_kind, at) VALUES (?, 'node-drawn', ?, ?, 1)",
                                   arguments: ["edge-\(work.id)", "node-\(work.id)", kind])
                }
                guard let build = work.build else { continue }
                let provenance: [String: Any] = build.isEmpty ? [:] : ["build": build]
                let performance: [String: Any] = ["schema": "inku.saved-work-context.v2", "host": ["presentation": ["provenance": provenance]]]
                let bytes = try JSONSerialization.data(withJSONObject: ["work_id": work.id, "performance": performance], options: [.sortedKeys])
                try db.execute(sql: "INSERT INTO effect_acknowledgements(execution_id,effect_id,revision,snapshot_sha256,acknowledgement,save_payload_sha256) VALUES ('run',?,0,?,?,?)",
                               arguments: ["save-render:\(index)", Data(repeating: 0, count: 32), bytes, Data(repeating: 0, count: 32)])
                acknowledgements.append(bytes)
            }
            return acknowledgements
        }
        let columnsBefore = try await raw.read { try $0.columns(in: "history").map(\.name) }
        XCTAssertFalse(columnsBefore.contains("render_platform"))
        let migrated = try InkuDatabase(url: url)
        let rows = try await raw.read { db in
            Dictionary(uniqueKeysWithValues: try Row.fetchAll(db, sql: "SELECT id, render_platform, render_build_number FROM history").map {
                ($0["id"] as String, [$0["render_platform"] as String?, $0["render_build_number"] as String?])
            })
        }
        let version = try await raw.read { try Int.fetchOne($0, sql: "PRAGMA user_version") }
        let identifiers = try await raw.read { try String.fetchAll($0, sql: "SELECT identifier FROM schema_migrations WHERE identifier = 'swift-v19-render-platform-build'") }
        XCTAssertEqual(version, InkuDatabase.currentSchemaVersion)
        XCTAssertEqual(identifiers.count, 1)
        XCTAssertEqual(rows["drawn"], [RenderPlatform.current, "600"])
        XCTAssertEqual(rows["edited"], [RenderPlatform.current, "601"])
        for id in ["no-provenance", "no-context"] + RenderPlatformBackfill.replayKinds.map({ "child-\($0)" }) {
            XCTAssertEqual(rows[id], [nil, nil], id)
        }
        let after = try await raw.read { try Data.fetchAll($0, sql: "SELECT acknowledgement FROM effect_acknowledgements ORDER BY effect_id") }
        XCTAssertEqual(Set(after), Set(before), "the saved contexts keep their bytes")
        let files = try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)
        let reportURL = try XCTUnwrap(files.first { $0.lastPathComponent.hasPrefix(".inku-migration-report-") && $0.lastPathComponent.hasSuffix("-v19.json") })
        let report = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: reportURL)) as? [String: Any])
        XCTAssertEqual(report["filled"] as? Int, 2)
        XCTAssertEqual(report["replayChildren"] as? Int, 6)
        XCTAssertEqual(report["withoutBuild"] as? Int, 2)
        XCTAssertEqual(report["conflicting"] as? Int, 0)
        XCTAssertEqual(report["platform"] as? String, RenderPlatform.current)
        let work = try await migrated.work(id: "drawn")
        XCTAssertEqual(work?.renderPlatform, RenderPlatform.current)
        XCTAssertEqual(work?.renderBuildNumber, "600")
    }

    func testRecordRenderHostWritesThisDeviceAndNeverAnEmptyBuild() {
        var work = SavedWork(id: "w", at: 1, input: "a", score: "{}", svg: "")
        work.renderPlatform = "android"; work.renderBuildNumber = "148584"
        work.recordRenderHost(platform: "apple-macos", build: "608")
        XCTAssertEqual(work.renderPlatform, "apple-macos")
        XCTAssertEqual(work.renderBuildNumber, "608")
        work.recordRenderHost(platform: "apple-ios", build: "")
        XCTAssertEqual(work.renderPlatform, "apple-ios")
        XCTAssertNil(work.renderBuildNumber)
        XCTAssertNil(RenderPlatform.buildNumber(["CFBundleVersion": ""]))
        XCTAssertEqual(RenderPlatform.buildNumber(["CFBundleVersion": "608"]), "608")
        #if os(macOS)
        XCTAssertEqual(RenderPlatform.current, "apple-macos")
        #else
        XCTAssertEqual(RenderPlatform.current, "apple-ios")
        #endif
    }

    func testAWorkPackCarriesTheValuesAsTheyAreAndLeavesAnAbsentOneOut() async throws {
        let root = try directory()
        let database = try InkuDatabase(url: root.appendingPathComponent("a.sqlite"))
        let works: [(String, String?, String?)] = [("mac", "apple-macos", "608"), ("android", "android", "148584"),
                                                    ("device-only", "apple-ios", nil), ("none", nil, nil), ("empty", "", "")]
        for (id, platform, build) in works {
            var work = SavedWork(id: id, at: 1, input: "a work", score: "{}", svg: "<svg/>", lineageNodeID: "node-\(id)")
            work.renderPlatform = platform; work.renderBuildNumber = build
            try await database.save(work, node: LineageNode(id: "node-\(id)", historyID: id, at: 1))
        }
        let stored = try await database.work(id: "mac")
        XCTAssertEqual(stored?.renderBuildNumber, "608")
        let output = root.appendingPathComponent("out.inkupack")
        try await database.exportWorkPack(ids: works.map(\.0), to: output, host: "apple-macos", appVersion: "1", build: 1)
        let exported = try Data(contentsOf: output).split(separator: 10).compactMap {
            try JSONSerialization.jsonObject(with: Data($0)) as? [String: Any]
        }.filter { $0["kind"] as? String == "history" }
        func record(_ id: String) -> [String: Any]? { exported.first { $0["id"] as? String == id } }
        XCTAssertEqual(record("mac")?["render_platform"] as? String, "apple-macos")
        XCTAssertEqual(record("mac")?["render_build_number"] as? String, "608", "the build is text, not a number")
        XCTAssertEqual(record("android")?["render_build_number"] as? String, "148584")
        XCTAssertEqual(record("device-only")?["render_platform"] as? String, "apple-ios")
        XCTAssertFalse(record("device-only")?.keys.contains("render_build_number") ?? true)
        for id in ["none", "empty"] {
            XCTAssertFalse(record(id)?.keys.contains("render_platform") ?? true, "\(id): left out, not null or empty")
            XCTAssertFalse(record(id)?.keys.contains("render_build_number") ?? true, "\(id): left out, not null or empty")
        }
        let other = try InkuDatabase(url: root.appendingPathComponent("b.sqlite"))
        _ = try await other.importWorkPack(WorkPackReader(url: output))
        let mac = try await other.work(id: "mac")
        let android = try await other.work(id: "android")
        let none = try await other.work(id: "none")
        XCTAssertEqual(mac?.renderPlatform, "apple-macos"); XCTAssertEqual(mac?.renderBuildNumber, "608")
        XCTAssertEqual(android?.renderPlatform, "android", "an import keeps the pack's device")
        XCTAssertEqual(android?.renderBuildNumber, "148584")
        XCTAssertNil(none?.renderPlatform); XCTAssertNil(none?.renderBuildNumber)
    }

    func testAnExistingPackExportsTheSameHistoryLinesAfterTheColumns() async throws {
        let root = try directory()
        let database = try InkuDatabase(url: root.appendingPathComponent("a.sqlite"))
        var fixture = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { fixture.deleteLastPathComponent() }
        _ = try await database.importWorkPack(WorkPackReader(url: fixture.appendingPathComponent("persistence/fixtures/workpack-minimal.inkupack")))
        let output = root.appendingPathComponent("out.inkupack")
        try await database.exportWorkPack(ids: ["work-0", "work-1", "work-2"], to: output, host: "test", appVersion: "1", build: 1)
        let text = try String(contentsOf: output, encoding: .utf8)
        XCTAssertFalse(text.contains("render_platform"))
        XCTAssertFalse(text.contains("render_build_number"))
    }
}
