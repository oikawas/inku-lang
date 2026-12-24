import Foundation
import InkuPersistence
import XCTest
@testable import InkuUI

/// The iPhone's library scrolls through every series: it reads on as the end nears, and a read again keeps what was
/// listed.
@MainActor final class LibraryContinuousTests: XCTestCase {
    func testContinuousListingReadsOnToTheEndAndKeepsItOnARead() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-continuous-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let database = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        let count = LibraryModel.continuousChunk + 5
        for index in 0..<count {
            let work = SavedWork(id: "work-\(index)", at: Int64(index + 1), input: "work \(index)", score: "{}", svg: "<svg/>",
                                 lineageNodeID: "node-\(index)")
            try await database.save(work, node: LineageNode(id: "node-\(index)", historyID: work.id, at: work.at))
        }
        let library = LibraryModel()
        await library.connect(database: database)
        library.continuous = true
        await library.refresh()
        XCTAssertEqual(library.total, count)
        XCTAssertEqual(library.works.count, LibraryModel.continuousChunk)
        XCTAssertEqual(library.works.first?.id, "work-\(count - 1)", "newest first")

        await library.loadMore()
        XCTAssertEqual(library.works.count, count)
        XCTAssertEqual(library.works.last?.id, "work-0")
        XCTAssertEqual(Set(library.works.map(\.id)).count, count)
        await library.loadMore()
        XCTAssertEqual(library.works.count, count, "nothing past the end")

        // A read again (a star, a deletion elsewhere) keeps every listed work, so the scroll stays where it was.
        await library.refresh()
        XCTAssertEqual(library.works.count, count)

        // The paged timeline is untouched by the continuous size.
        library.continuous = false
        await library.refresh()
        XCTAssertEqual(library.works.count, library.pageSize)
    }

    private func save(_ id: String, at: Int64, root: String, starred: Bool = false, in database: InkuDatabase) async throws {
        try await database.save(
            SavedWork(id: id, at: at, input: id, score: "{}", svg: "<svg/>", starred: starred, lineageNodeID: "node-" + id),
            node: LineageNode(id: "node-" + id, historyID: id, at: at, rootNodeID: "node-" + root),
            edge: id == root ? nil : LineageEdge(id: "edge-" + id, parentNodeID: "node-" + root, childNodeID: "node-" + id,
                                                 derivationKind: "tool_change", at: at))
    }

    func testEverySavedGroupingListsSeriesAndStaysAsSaved() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-series-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let database = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        try await save("a1", at: 1, root: "a1", starred: true, in: database)
        try await save("b1", at: 2, root: "b1", in: database)
        try await save("a2", at: 3, root: "a1", in: database)
        for grouping in [LibraryModel.Grouping.timeline, .lineage, .description] {
            for layout in LibraryLayout.allCases {
                // The app sets the saved choices before or after the iPhone's screen sets `continuous`.
                for savedFirst in [true, false] {
                    let library = LibraryModel()
                    if !savedFirst { library.continuous = true }
                    library.grouping = grouping; library.layout = layout
                    library.continuous = true
                    await library.connect(database: database)
                    XCTAssertFalse(library.isGrouped)
                    XCTAssertEqual(library.workIDs, ["a2", "b1"], "\(grouping) \(layout)")
                    XCTAssertEqual(library.total, 2)
                    XCTAssertEqual(library.seriesCounts, ["a2": 2, "b1": 1])
                    XCTAssertEqual(library.seriesKeys, ["a2": "node-a1", "b1": "node-b1"])
                    XCTAssertTrue(library.groups.isEmpty)
                    XCTAssertEqual(library.grouping, grouping)
                    XCTAssertEqual(library.layout, layout)
                }
            }
        }
    }

    func testTheStarNarrowsTheSeriesAndOpeningOnlyReadsAgain() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-star-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let database = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        try await save("a1", at: 1, root: "a1", starred: true, in: database)
        try await save("b1", at: 2, root: "b1", in: database)
        let library = LibraryModel()
        library.continuous = true
        library.starredOnly = true
        await library.connect(database: database)
        XCTAssertEqual(library.workIDs, ["a1"])
        library.starredOnly = false
        await library.refresh()
        XCTAssertEqual(library.workIDs, ["b1", "a1"])
        try await save("a2", at: 3, root: "a1", in: database)
        await library.open(at: "a1")
        XCTAssertEqual(library.workIDs, ["a2", "b1"])
        XCTAssertNil(library.focusRequest)
    }
}
