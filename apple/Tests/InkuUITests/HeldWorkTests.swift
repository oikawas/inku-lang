import Foundation
import InkuHost
import InkuPersistence
import SQLite3
import XCTest
@testable import InkuUI

/// What the Mac and the iPad say of works whose things were moved by hand, from records like those the iPhone and the
/// Web save. The reasons themselves are the core's (`DescriptionHoldTests`).
@MainActor final class HeldWorkTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")
    private var works: [String: SavedWork] = [:]
    private var url: URL { root.appendingPathComponent("works.sqlite") }

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("held-work-\(UUID())")
        let database = try InkuDatabase(url: url)
        let read = (origin: "stage1_generated", authority: "description_authoritative"), held = (origin: "stage1_generated", authority: "ddl_authoritative")
        let user = (origin: "user_authored_ddl", authority: "ddl_authoritative")
        func moves(_ things: [Int]) -> String {
            #"{"moves":[\#(things.map { #"{"titles":["物\#($0)"],"things":[\#($0)],"dx":0.2,"dy":0}"# }.joined(separator: ","))]}"#
        }
        let rows: [(id: String, parent: String?, kind: String, metadata: String, saved: (origin: String, authority: String), input: String, image: Bool)] = [
            ("root", nil, "", "{}", read, "松", false),
            ("moved", "root", "layout_change", moves([1]), user, "松", false),
            ("several", "root", "layout_change", moves([1, 2]), user, "松", false),
            ("recolored", "moved", "color_arrangement_change", "{}", user, "松", false),
            ("again", "recolored", "layout_change", moves([3]), user, "松", false),
            ("edited", "root", "ddl_edit", "{}", held, "松", false),
            ("both", "edited", "layout_change", moves([2]), user, "松", false),
            ("direct", nil, "", "{}", user, "", false),
            ("directMoved", "direct", "layout_change", moves([1]), user, "", false),
            ("picture", nil, "", "{}", held, "", true)
        ]
        for row in rows {
            let work = SavedWork(id: row.id, at: 1, input: row.input, score: "{}", svg: "<svg/>", ddl: "円を置く。", lineageNodeID: "n-" + row.id)
            let edge = row.parent.map { LineageEdge(id: "e-" + row.id, parentNodeID: "n-" + $0, childNodeID: "n-" + row.id,
                                                    derivationKind: row.kind, metadataJSON: row.metadata, at: 1) }
            try await database.save(work, node: LineageNode(id: "n-" + row.id, historyID: row.id, at: 1), edge: edge)
            works[row.id] = work
        }
        var sqlite: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &sqlite), SQLITE_OK)
        defer { sqlite3_close(sqlite) }
        for row in rows {
            let context = #"{"schema":"inku.saved-work-context.v1","config":{},"render":{},"authority":{"authority":"\#(row.saved.authority)","origin":"\#(row.saved.origin)","revision":"1"}\#(row.image ? #","image_ddl":{}"# : "")}"#
            XCTAssertEqual(sqlite3_exec(sqlite, "INSERT INTO imported_performance_contexts(work_id, context) VALUES ('\(row.id)', CAST('\(context)' AS BLOB))", nil, nil, nil), SQLITE_OK)
        }
    }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func app(phone: Bool = false) async -> AppModel {
        let app = AppModel(databaseURL: url)
        app.usesDrawDefaults = phone
        await app.initialize()
        app.display.preferences.language = "ja"
        return app
    }

    func testEachPlaceSaysWhyAWorkIsHeld() async throws {
        let app = await app()
        await app.loadWorkActionStates(workIDs: Array(works.keys))
        XCTAssertNil(app.errorText)
        let moved = "固定（物を動かした作品）", edited = "固定（指示書を編集済み）"
        // Up to the root: the box, a lineage card, the menu.
        XCTAssertEqual(works.compactMapValues { app.heldWords(for: $0)?.mark },
                       ["moved": moved, "several": moved, "recolored": moved, "again": moved, "edited": edited, "both": "固定",
                        "direct": "固定（指示書から描いた作品）", "directMoved": "固定（指示書から描いた作品）", "picture": "固定（画像から描いた作品）"])
        // The strip knows the edge to the parent alone.
        XCTAssertEqual(works.compactMapValues { app.stripHeldWords(for: $0)?.badge },
                       ["moved": moved, "several": moved, "recolored": "記述固定", "again": moved, "edited": edited, "both": moved,
                        "direct": "固定（指示書から描いた作品）", "directMoved": "固定（指示書から描いた作品）", "picture": "固定（画像から描いた作品）"])
        let titles = works.mapValues { app.workActionMenuTitle($0) }
        let heading = app.display.webCopy("workActionMenuTitle", "")
        XCTAssertEqual(titles["root"], heading)
        XCTAssertEqual(titles["moved"], heading + " " + moved)
        XCTAssertEqual(titles["direct"], heading + " （DDL直接生成作品）")
        XCTAssertEqual(Set(works.values.filter(app.drawnFromInstructions).map(\.id)), ["direct", "directMoved"])
        XCTAssertEqual(app.savedDisplayLabels, ["direct": "DDL", "directMoved": "DDL"])
        // The saved state itself is as it was.
        XCTAssertEqual(app.workActionState(for: try XCTUnwrap(works["moved"])), .userDDL)
        XCTAssertFalse(app.workActionState(for: try XCTUnwrap(works["moved"]))?.canReadDescription ?? true)
    }

    /// A work is opened, drawn and moved without its page being read: `savedConfiguration` alone tells its state.
    func testTheReasonComesWithTheStateOfAnOpenedWork() async throws {
        let app = await app()
        let drawn = await app.drawNewDDL("背景を白で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の赤の塗りの円を1個置く。")
        XCTAssertTrue(drawn, app.errorText ?? app.status)
        let direct = try XCTUnwrap(app.selectedWork), source = PhoneGrabSource(model: app)
        let draft = try await source.open(direct.id)
        let units = try await draft.units(at: nil, reach: nil).units
        let child = try await source.save(draft.shifted(lines: XCTUnwrap(units.first).alone.lines, to: .by(dx: 0.2, dy: 0)).draft)
        for work in [direct, child] {
            _ = try await app.savedConfiguration(workID: work.id)
            XCTAssertEqual(app.workActionState(for: work), .userDDL)
            XCTAssertEqual(app.heldWords(for: work), app.display.heldWords(.written))
            XCTAssertTrue(app.drawnFromInstructions(work))
        }
        let edge = try await app.auxiliaryDatabase().edge(childNodeID: XCTUnwrap(child.lineageNodeID))
        XCTAssertEqual(derivationText(edge, display: app.display), "配置（右へ）", "a thing without a title")
    }

    func testTheThingsMovedSinceTheCompositionShown() async throws {
        let app = await app(), work = try XCTUnwrap(works["again"])
        let sinceRoot = await app.thingsMovedByHand(in: work, since: "root"), sinceMoved = await app.thingsMovedByHand(in: work, since: "moved")
        let own = await app.thingsMovedByHand(in: work, since: nil)
        XCTAssertEqual(sinceRoot, [1, 3]); XCTAssertEqual(sinceMoved, [3]); XCTAssertEqual(own, [])
    }

    func testTheIPhoneSaysWhatItDid() async throws {
        let app = await app(phone: true)
        await app.loadWorkActionStates(workIDs: Array(works.keys))
        for work in works.values { XCTAssertNil(app.heldWords(for: work)); XCTAssertNil(app.stripHeldWords(for: work)) }
        XCTAssertTrue(app.descriptionHolds.isEmpty, "nothing is read for it")
        XCTAssertTrue(app.workActionMenuTitle(try XCTUnwrap(works["moved"])).hasSuffix("（DDL直接生成作品）"))
        XCTAssertTrue(app.drawnFromInstructions(try XCTUnwrap(works["moved"])))
        XCTAssertEqual(app.savedDisplayLabels["moved"], "DDL")
        let moved = await app.thingsMovedByHand(in: try XCTUnwrap(works["again"]), since: "root")
        XCTAssertEqual(moved, [])
    }

    func testEveryReasonHasItsWordsInBothLanguages() {
        let display = DisplaySettings()
        for language in ["ja", "en"] {
            display.preferences.language = language
            for reason in DescriptionHold.Reason.allCases {
                let words = display.heldWords(reason)
                for text in [words.mark, words.badge, words.reason, words.note, words.fork] { XCTAssertFalse(text.isEmpty, "\(language) \(reason)") }
            }
        }
    }
}
