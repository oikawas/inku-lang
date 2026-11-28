import Foundation
import InkuPersistence
import SQLite3
import XCTest
@testable import InkuHost

final class DescriptionLockDatabaseTests: XCTestCase, @unchecked Sendable {
    func testSharedAncestryAndRefusal() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-lock-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let db = try InkuDatabase(url: url)
        let rows: [(String, String?, String?)] = [("root", nil, nil), ("edit", "root", "ddl_edit"),
            ("color", "edit", "catalog_change"), ("reread", "color", "reinterpretation"), ("dangling", "root", "catalog_change")]
        for (id, parent, kind) in rows {
            let work = SavedWork(id: id, at: 1, input: "original", score: "{}", svg: "<svg/>", ddl: "place a circle.", lineageNodeID: "n-" + id)
            let node = LineageNode(id: "n-" + id, historyID: id, at: 1)
            let edge = parent.map { LineageEdge(id: "e-" + id, parentNodeID: "n-" + $0, childNodeID: "n-" + id, derivationKind: kind!, at: 1) }
            try await db.save(work, node: node, edge: edge)
        }
        var sqlite: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &sqlite), SQLITE_OK)
        defer { sqlite3_close(sqlite) }
        let context = #"{"schema":"inku.saved-work-context.v1","config":{},"render":{},"authority":{"authority":"description_authoritative","origin":"stage1_generated","revision":"1"}}"#
        for (id, _, _) in rows {
            let sql = "INSERT INTO imported_performance_contexts(work_id, context) VALUES ('\(id)', CAST('\(context)' AS BLOB))"
            XCTAssertEqual(sqlite3_exec(sqlite, sql, nil, nil, nil), SQLITE_OK)
        }
        let host = PipelineHost(database: db)
        let locked = try await host.descriptionLocks(workIDs: rows.map(\.0))
        XCTAssertEqual(locked, ["root": false, "edit": true, "color": true, "reread": false, "dangling": false])
        var request = try fixture(.description("different words", autoCatalog: false))
        request.parentWorkID = "color"; request.derivationKind = "description_edit"
        request.noProviderEffects = true
        do { _ = try await host.generate(request); XCTFail("Locked descendant accepted a new description") }
        catch let error as HostError { XCTAssertEqual(error.code, "description_source_locked") }
        var same = request
        same.authoring = .description("original", autoCatalog: false)
        same.description = "original"
        let accepted = try await host.generate(same)
        XCTAssertNotEqual(accepted.phase, "failed")
        for kind in ["model_comparison", "composition_form_change"] {
            var reread = same
            reread.derivationKind = kind
            do { _ = try await host.generate(reread); XCTFail("Locked descendant accepted \(kind)") }
            catch let error as HostError { XCTAssertEqual(error.code, "description_source_locked") }
        }
        XCTAssertEqual(sqlite3_exec(sqlite, "DELETE FROM lineage_nodes WHERE id = 'n-root'", nil, nil, nil), SQLITE_OK)
        let incomplete = try await host.descriptionLocks(workIDs: ["dangling"])
        XCTAssertEqual(incomplete["dangling"], true)
        let missing = try await host.descriptionLocks(workIDs: ["missing-work"])
        XCTAssertEqual(missing["missing-work"], true)
    }
}
