import Foundation
import GRDB
import Testing
@testable import InkuPersistence

/// The iPhone library's entries: a lineage once, by its newest work.
struct LibrarySeriesTests {
    private let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-series-\(UUID().uuidString)")
    private var file: URL { folder.appendingPathComponent("works.sqlite") }

    /// `root` is the first work's id for a child; its node hangs from the root's.
    private func save(_ id: String, at: Int64, root: String? = nil, starred: Bool = false, trashed: Bool = false,
                      hidden: Bool = false, in db: InkuDatabase) async throws {
        let work = SavedWork(id: id, at: at, input: "Work \(id)", score: "{}", svg: "<svg>\(id)</svg>", starred: starred,
                             trashed: trashed, historyVisibility: hidden ? "hidden" : "normal", lineageNodeID: "node-" + id)
        let node = LineageNode(id: "node-" + id, historyID: id, at: at, rootNodeID: "node-" + (root ?? id))
        let edge = root.map {
            LineageEdge(id: "edge-" + id, parentNodeID: "node-" + $0, childNodeID: "node-" + id,
                        derivationKind: "tool_change", metadataJSON: "{\"mode\":\"\(id)\"}", at: at)
        }
        try await db.save(work, node: node, edge: edge)
    }

    /// a: a1 (1), a2 (5, starred), a3 (9); b: b1 (7); c: c1 (3), c2 (4, in the trash); d: d1 (8, in the trash).
    private func fixture() async throws -> InkuDatabase {
        let db = try InkuDatabase(url: file)
        try await save("a1", at: 1, in: db)
        try await save("c1", at: 3, in: db)
        try await save("c2", at: 4, root: "c1", trashed: true, in: db)
        try await save("a2", at: 5, root: "a1", starred: true, in: db)
        try await save("b1", at: 7, in: db)
        try await save("d1", at: 8, trashed: true, in: db)
        try await save("a3", at: 9, root: "a1", in: db)
        return db
    }

    @Test func eachSeriesShowsItsNewestWorkWithTheCountOutsideTheTrash() async throws {
        let db = try await fixture()
        defer { try? FileManager.default.removeItem(at: folder) }
        let page = try await db.librarySeries(limit: 10)
        #expect(page.total == 3)
        #expect(page.series.map(\.key) == ["node-a1", "node-b1", "node-c1"])
        #expect(page.series.map(\.item.id) == ["a3", "b1", "c1"])
        #expect(page.series.map(\.workCount) == [3, 1, 1])
        #expect(page.series[0].item.work.svg.isEmpty)
        #expect(page.series[0].item.svgBytes == 13)
    }

    @Test func starredShowsTheNewestStarredWorkAndKeepsTheWholeCountAndPlace() async throws {
        let db = try await fixture()
        defer { try? FileManager.default.removeItem(at: folder) }
        try await db.setStarred(ids: ["b1", "d1"], starred: true)
        let page = try await db.librarySeries(starred: true, limit: 10)
        // a2 (5) is older than b1 (7), but its series was drawn in last.
        #expect(page.series.map(\.item.id) == ["a2", "b1"])
        #expect(page.series.map(\.workCount) == [3, 1])
        #expect(page.total == 2)
    }

    @Test func theEdgesOfASeriesKeepTheTrashAndForgetTheDeleted() async throws {
        let db = try await fixture()
        defer { try? FileManager.default.removeItem(at: folder) }
        try await db.setTrashed(ids: ["a2", "a3"], trashed: true)
        try await db.permanentlyDelete(ids: ["a2"])
        #expect(try await db.seriesWorkIDs(key: "node-a1") == ["a1"])
        let edges = try await db.seriesEdges(key: "node-a1")
        #expect(edges.map(\.childNodeID) == ["node-a2", "node-a3"])
        #expect(edges.map(\.metadataJSON) == ["{}", "{\"mode\":\"a3\"}"])
        #expect(try await db.seriesEdges(key: "node-b1").isEmpty)
    }

    @Test func pagesMeetWithoutGapsAndKeepTheTotalPastTheEnd() async throws {
        let db = try InkuDatabase(url: file)
        defer { try? FileManager.default.removeItem(at: folder) }
        // Works of one moment are ordered by their series, so a page never repeats or skips one.
        for id in ["e", "c", "a", "d", "b"] { try await save(id, at: 1, in: db) }
        var keys: [String] = []
        for offset in [0, 2, 4] {
            let page = try await db.librarySeries(limit: 2, offset: offset)
            #expect(page.total == 5)
            keys += page.series.map(\.key)
        }
        #expect(keys == ["node-a", "node-b", "node-c", "node-d", "node-e"])
        let past = try await db.librarySeries(limit: 2, offset: 6)
        #expect(past.series.isEmpty)
        #expect(past.total == 5)
        #expect(try await db.librarySeries(starred: true, limit: 2, offset: 6).total == 0)
        #expect(try await db.librarySeries(limit: 1200).series.count == 5)
    }

    @Test func aWorkWithoutANodeOrARecordedRootIsASeriesOfItsOwn() async throws {
        let db = try await fixture()
        defer { try? FileManager.default.removeItem(at: folder) }
        let other = try DatabaseQueue(path: file.path)
        try await other.write { db in
            try db.execute(sql: "UPDATE history SET lineage_node_id = NULL WHERE id = 'b1'")
            try db.execute(sql: "UPDATE lineage_nodes SET root_node_id = NULL WHERE id = 'node-c1'")
        }
        try other.close()
        let page = try await db.librarySeries(limit: 10)
        #expect(page.series.map(\.key) == ["node-a1", "b1", "node-c1"])
        #expect(try await db.seriesKey(workID: "b1") == "b1")
        #expect(try await db.seriesWorkIDs(key: "b1") == ["b1"])
        #expect(try await db.seriesWorks(key: "b1").map(\.edge) == [nil])
        #expect(try await db.seriesWorkIDs(key: "node-c1") == ["c1"])
    }

    @Test func aSeriesListsItsWorksOldestFirstWithTheEdgeFromTheParent() async throws {
        let db = try await fixture()
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try #require(try await db.seriesKey(workID: "a3"))
        #expect(key == "node-a1")
        let works = try await db.seriesWorks(key: key)
        #expect(works.map(\.id) == ["a1", "a2", "a3"])
        #expect(works.map(\.edge?.derivationKind) == [nil, "tool_change", "tool_change"])
        #expect(works[1].edge?.metadataJSON == "{\"mode\":\"a2\"}")
        #expect(works[1].edge?.parentNodeID == "node-a1")
        #expect(try await db.seriesWorkIDs(key: key) == ["a1", "a2", "a3"])
        // The trash is left out of a series, but its works still name theirs.
        #expect(try await db.seriesWorkIDs(key: "node-c1") == ["c1"])
        #expect(try await db.seriesKey(workID: "c2") == "node-c1")
        #expect(try await db.seriesKey(workID: "missing") == nil)
        // An imported first work can be newer than its children; it still leads.
        try await save("p", at: 50, in: db)
        try await save("q", at: 40, root: "p", in: db)
        #expect(try await db.seriesWorkIDs(key: "node-p") == ["p", "q"])
    }

    @Test func restoringAllBringsBackWhatTheTrashCounts() async throws {
        let db = try await fixture()
        defer { try? FileManager.default.removeItem(at: folder) }
        try await save("h1", at: 20, trashed: true, hidden: true, in: db)
        #expect(try await db.trashCount() == 2)
        #expect(try await db.restoreAllTrashed() == 2)
        #expect(try await db.trashCount() == 0)
        #expect(try await db.work(id: "h1")?.trashed == true)
        let page = try await db.librarySeries(limit: 10)
        #expect(page.series.map(\.item.id) == ["a3", "d1", "b1", "c2"])
        #expect(page.series.map(\.workCount) == [3, 1, 1, 2])
    }
}
