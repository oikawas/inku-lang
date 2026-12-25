import Foundation
import GRDB
import Testing
@testable import InkuPersistence

/// Why held works are held, read from the database. The rules are the core's, with their own shared cases (`held-by.json`).
struct DescriptionHoldTests {
    private struct Row { let id: String, parent: String?, kind: String, moved: Int?, authority: String?, input: String, image: String?
        init(_ id: String, _ parent: String? = nil, _ kind: String = "", moved: Int? = nil, authority: String? = "description_authoritative",
             input: String = "words", image: String? = nil) {
            self.id = id; self.parent = parent; self.kind = kind; self.moved = moved; self.authority = authority; self.input = input; self.image = image
        }
    }

    private static let byDDL = "ddl_authoritative"
    private static let rows = [
        Row("root"), Row("moved", "root", "layout_change", moved: 1, authority: byDDL), Row("recolored", "moved", "color_arrangement_change", authority: byDDL),
        Row("again", "recolored", "layout_change", moved: 3, authority: byDDL),
        Row("edited", "root", "ddl_edit", authority: byDDL), Row("both", "edited", "layout_change", moved: 2, authority: byDDL),
        Row("layout", "root", "layout_change"), Row("reread", "moved", "reinterpretation"),
        Row("written", authority: byDDL, input: " \n"), Row("writtenMoved", "written", "layout_change", moved: 1, authority: byDDL, input: ""),
        Row("picture", authority: byDDL, input: "", image: #""image_ddl":{}"#), Row("oldPicture", authority: byDDL, image: #""image_provenance":"a photo""#),
        Row("unknown", authority: nil)
    ]

    private func library() async throws -> (db: InkuDatabase, raw: DatabaseQueue, folder: URL) {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-hold-\(UUID())")
        let file = folder.appendingPathComponent("db.sqlite")
        let db = try InkuDatabase(url: file), raw = try DatabaseQueue(path: file.path)
        for row in Self.rows {
            let metadata = row.moved.map { #"{"moves":[{"titles":["椿"],"things":[\#($0)],"dx":0.2,"dy":0}]}"# } ?? "{}"
            let edge = row.parent.map {
                LineageEdge(id: "e-" + row.id, parentNodeID: "n-" + $0, childNodeID: "n-" + row.id, derivationKind: row.kind, metadataJSON: metadata, at: 1)
            }
            try await db.save(SavedWork(id: row.id, at: 1, input: row.input, score: "{}", svg: "<svg/>", ddl: "円を置く。", lineageNodeID: "n-" + row.id),
                              node: LineageNode(id: "n-" + row.id, historyID: row.id, at: 1), edge: edge)
            guard let authority = row.authority else { continue }
            let context = """
                {"schema":"inku.saved-work-context.v2","config":{},"render":{},
                 "authority":{"authority":"\(authority)","origin":"stage1_generated","revision":"0"}\(row.image.map { "," + $0 } ?? "")}
                """
            try await raw.write {
                try $0.execute(sql: "INSERT INTO imported_performance_contexts(work_id, context) VALUES (?, ?)", arguments: [row.id, Data(context.utf8)])
            }
        }
        return (db, raw, folder)
    }

    @Test func theReasonComesFromTheWholeLineageOrFromTheOwnEdge() async throws {
        let (db, _, folder) = try await library()
        defer { try? FileManager.default.removeItem(at: folder) }
        var whole: [String: DescriptionHold.Reason] = [:]
        for row in Self.rows { whole[row.id] = try await db.descriptionHold(workID: row.id)?.reason }
        #expect(whole == ["moved": .moved, "recolored": .moved, "again": .moved, "edited": .edited, "both": .both, "written": .written,
                          "writtenMoved": .written, "picture": .picture, "oldPicture": .picture, "unknown": .either])
        let own = try await db.descriptionHoldReasons(workIDs: Self.rows.map(\.id) + ["missing"])
        #expect(own == ["moved": .moved, "recolored": .either, "again": .moved, "edited": .edited, "both": .moved, "written": .written,
                        "writtenMoved": .written, "picture": .picture, "oldPicture": .picture, "unknown": .either])
        #expect(try await db.descriptionHold(workID: "missing") == nil)
        #expect(try await db.descriptionHoldReasons(workIDs: []) == [:])
        // A page at once says the same as one work at a time.
        #expect(try await db.descriptionHolds(workIDs: Self.rows.map(\.id) + ["missing"]) == whole)
        #expect(try await db.descriptionHolds(workIDs: []) == [:])
    }

    @Test func theThingsMovedSinceTheWorkWhoseCompositionIsShown() async throws {
        let (db, _, folder) = try await library()
        defer { try? FileManager.default.removeItem(at: folder) }
        #expect(try await db.descriptionHold(workID: "again")?.movedThings == [])
        #expect(try await db.descriptionHold(workID: "again", compositionOf: "root")?.movedThings == [1, 3])
        #expect(try await db.descriptionHold(workID: "again", compositionOf: "moved")?.movedThings == [3])
    }

    @Test func worksGoneAboveAreTakenAsTheLineageKeepsThem() async throws {
        let (db, raw, folder) = try await library()
        defer { try? FileManager.default.removeItem(at: folder) }
        // A work in the trash is still read.
        _ = try await raw.write { try $0.execute(sql: "UPDATE history SET trashed = 1 WHERE id = 'moved'") }
        #expect(try await db.descriptionHold(workID: "recolored")?.reason == .moved)
        #expect(try await db.permanentlyDelete(ids: ["root", "recolored"], requireTrashed: false) == 2)
        #expect(try await db.descriptionHold(workID: "moved")?.reason == .moved)
        #expect(try await db.descriptionHold(workID: "edited")?.reason == .edited)
        // Past the deleted work, the lineage goes on.
        #expect(try await db.descriptionHold(workID: "again", compositionOf: "root")?.movedThings == [1, 3])
        // A lineage that ends in itself ends.
        _ = try await raw.write { try $0.execute(sql: "UPDATE lineage_edges SET parent_node_id = 'n-again' WHERE child_node_id = 'n-moved'") }
        #expect(try await db.descriptionHold(workID: "again")?.reason == .moved)
        #expect(try await db.descriptionHolds(workIDs: ["again"]) == ["again": .moved])
    }
}
