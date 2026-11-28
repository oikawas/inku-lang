import Foundation
import InkuHost
import InkuPersistence
import SQLite3
import XCTest
@testable import InkuUI

final class DescriptionLockMenuTests: XCTestCase {
    func testCoreLockControlsDescriptionActions() {
        let unlocked = SavedWorkActionState(origin: AuthoringOrigin.stage1Generated.rawValue, locked: false)
        let locked = SavedWorkActionState(origin: AuthoringOrigin.stage1Generated.rawValue, locked: true)
        XCTAssertEqual(unlocked, .description)
        XCTAssertTrue(unlocked.canReadDescription)
        XCTAssertEqual(locked, .lockedDescription)
        XCTAssertFalse(locked.canReadDescription)
        XCTAssertEqual(SavedWorkActionState(origin: AuthoringOrigin.userAuthoredDDL.rawValue, locked: true), .userDDL)
    }

    @MainActor func testLibraryPageMenusFollowAncestry() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-lock-menu-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: url)
        let chain: [(String, String?, String?)] = [("root", nil, nil), ("edit", "root", "ddl_edit"),
            ("color", "edit", "catalog_change"), ("reread", "color", "reinterpretation")]
        var works: [SavedWork] = []
        for (id, parent, kind) in chain {
            let work = SavedWork(id: id, at: 1, input: "original", score: "{}", svg: "<svg/>", ddl: "place a circle.", lineageNodeID: "n-" + id)
            let node = LineageNode(id: "n-" + id, historyID: id, at: 1)
            let edge = parent.map { LineageEdge(id: "e-" + id, parentNodeID: "n-" + $0, childNodeID: "n-" + id, derivationKind: kind!, at: 1) }
            try await database.save(work, node: node, edge: edge)
            works.append(work)
        }
        var sqlite: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &sqlite), SQLITE_OK)
        defer { sqlite3_close(sqlite) }
        let context = #"{"schema":"inku.saved-work-context.v1","config":{},"render":{},"authority":{"authority":"description_authoritative","origin":"stage1_generated","revision":"1"}}"#
        for work in works {
            let sql = "INSERT INTO imported_performance_contexts(work_id, context) VALUES ('\(work.id)', CAST('\(context)' AS BLOB))"
            XCTAssertEqual(sqlite3_exec(sqlite, sql, nil, nil, nil), SQLITE_OK)
        }
        let app = AppModel(databaseURL: url)
        await app.initialize()
        await app.loadWorkActionStates(workIDs: works.map(\.id))
        XCTAssertEqual(works.map { app.workActionState(for: $0) }, [.description, .lockedDescription, .lockedDescription, .description])
    }

    @MainActor func testImageAndUnavailableSelectionAreNotSourceLocked() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-lock-selection-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: url)
        let image = SavedWork(id: "image", at: 1, input: "image", score: "{}", svg: "<svg/>", lineageNodeID: "n-image")
        let unavailable = SavedWork(id: "unavailable", at: 2, input: "old", score: "{}", svg: "<svg/>", lineageNodeID: "n-unavailable")
        for work in [image, unavailable] {
            try await database.save(work, node: LineageNode(id: work.lineageNodeID!, historyID: work.id, at: work.at))
        }
        var sqlite: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &sqlite), SQLITE_OK)
        defer { sqlite3_close(sqlite) }
        let context = #"{"schema":"inku.saved-work-context.v1","config":{},"render":{},"authority":{"authority":"ddl_authoritative","origin":"stage1_generated","revision":"1"},"image_ddl":{}}"#
        XCTAssertEqual(sqlite3_exec(sqlite, "INSERT INTO imported_performance_contexts(work_id, context) VALUES ('image', CAST('\(context)' AS BLOB))", nil, nil, nil), SQLITE_OK)
        let app = AppModel(databaseURL: url)
        await app.initialize()
        await app.loadWorkActionStates(workIDs: [image.id, unavailable.id])
        await app.selectWork(image)
        XCTAssertEqual(app.workActionState(for: image), .image)
        XCTAssertFalse(app.sourceLocked)
        await app.selectWork(unavailable)
        XCTAssertEqual(app.workActionState(for: unavailable), .unavailable)
        XCTAssertFalse(app.sourceLocked)
    }
}
