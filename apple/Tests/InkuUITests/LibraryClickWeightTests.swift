import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class LibraryClickWeightTests: XCTestCase {
    func testDescriptionGroupsRefreshOnDatabaseWriteAndReuseOnPage() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-description-cache-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        func save(_ index: Int) async throws {
            let id = "work-\(index)", node = "node-\(index)"
            let work = SavedWork(id: id, at: Int64(index), input: "description \(index)", score: "{}", svg: "<svg/>",
                                 lineageNodeID: node)
            try await db.save(work, node: LineageNode(id: node, historyID: id, at: Int64(index)))
        }
        for index in 1...3 { try await save(index) }
        let library = LibraryModel()
        library.layout = .list
        library.pageSize = 1
        library.grouping = .description
        LibraryPerformanceProbe.reset()
        LibraryPerformanceProbe.counting = true
        defer { LibraryPerformanceProbe.counting = false }
        await library.connect(database: db)
        XCTAssertEqual(library.total, 3)
        XCTAssertEqual(LibraryPerformanceProbe.descriptionGroupBuilds, 1)
        await library.setPage(1)
        XCTAssertEqual(LibraryPerformanceProbe.descriptionGroupBuilds, 1)
        try await save(4)
        await library.refresh()
        XCTAssertEqual(library.total, 4)
        XCTAssertEqual(LibraryPerformanceProbe.descriptionGroupBuilds, 2)
    }
    func testDescriptionGroupsHoldEveryWorkOnceBeyondAThousand() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-description-1001-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        for index in 1...1001 {
            let id = "work-\(index)", node = "node-\(index)"
            let work = SavedWork(id: id, at: Int64(index), input: "description \(index % 7)", score: "{}", svg: "<svg/>",
                                 lineageNodeID: node)
            try await db.save(work, node: LineageNode(id: node, historyID: id, at: Int64(index)))
        }
        let library = LibraryModel()
        library.layout = .list
        library.pageSize = 10
        library.grouping = .description
        await library.connect(database: db)
        XCTAssertEqual(library.total, 7)
        let members = library.groupMembers.values.flatMap { $0.map(\.id) }
        XCTAssertEqual(members.count, 1001)
        XCTAssertEqual(Set(members), Set((1...1001).map { "work-\($0)" }))
    }
    func testPreviewRetryLoadsFullWorkAfterAnnotationFailure() async {
        enum ReadFailure: Error { case temporary }
        let preview = LibraryPreviewModel()
        let listed = SavedWork(id: "fixture", at: 1, input: "test", score: "{}", svg: "")
        var complete = listed; complete.svg = "<svg/>"
        preview.show(listed)
        var attempts = 0
        func read(_ id: String) async throws -> LibraryAnnotation {
            attempts += 1
            if attempts == 1 { throw ReadFailure.temporary }
            return LibraryAnnotation()
        }
        func readWork(_ id: String) async throws -> SavedWork? { complete }
        await preview.loadAnnotation(using: read, readWork: readWork)
        XCTAssertEqual(preview.work?.svg, "")
        XCTAssertEqual(preview.annotationState, .unavailable)
        await preview.loadAnnotation(using: read, readWork: readWork)
        XCTAssertEqual(preview.work?.svg, "<svg/>")
        XCTAssertEqual(preview.annotationState, .available(LibraryAnnotation()))
    }
    func testMarksAreRecomputedOnlyForTextOrRecipeChange() {
        var cache = InkuEditorMarksCache()
        var calls = 0
        func make(_ source: String) -> [InkuEditorMark] {
            calls += 1
            return [InkuEditorMark(range: NSRange(location: 0, length: source.utf16.count), style: .muted)]
        }
        XCTAssertTrue(cache.update(source: "one", revision: 1, key: .description, make: make))
        XCTAssertFalse(cache.update(source: "one", revision: 1, key: .description, make: make))
        XCTAssertEqual(calls, 1)
        XCTAssertTrue(cache.update(source: "two", revision: 2, key: .description, make: make))
        XCTAssertTrue(cache.update(source: "two", revision: 2, key: .none, make: make))
        let highlighter = DdlHighlighter(saijiki: [])
        XCTAssertTrue(cache.update(source: "two", revision: 2, key: .ddl(highlighter, [], "two"), make: make))
        XCTAssertFalse(cache.update(source: "two", revision: 2, key: .ddl(highlighter, [], "two"), make: make))
        let completion = CompletionRangeState(utf16Start: 0, utf16End: 1, state: .completed)
        XCTAssertTrue(cache.update(source: "two", revision: 2, key: .ddl(highlighter, [completion], "two"), make: make))
        XCTAssertTrue(cache.update(source: "é", revision: 3, key: .description, make: make))
        XCTAssertTrue(cache.update(source: "e\u{301}", revision: 4, key: .description, make: make))
        XCTAssertEqual(calls, 7)
    }

    func testAvailabilityFollowsSelectedModelAndProviderSettings() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-availability-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let app = AppModel(databaseURL: directory.appendingPathComponent("works.sqlite"))
        await app.initialize()
        var provider = ProviderSettings(id: "test", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
            models: [.init(id: "drawing"), .init(id: "vision", purposes: ["llm", "vision"])])
        try await app.updateHostSettings(HostSettings(providers: [provider]))
        try? await app.selectSharedDrawingModel("test:drawing")
        XCTAssertTrue(app.hasAvailableNextDrawingModel)
        XCTAssertTrue(app.hasAvailableBatchDrawingModel)
        XCTAssertFalse(app.descriptionCanReview)
        try? await app.selectSharedDrawingModel("test:vision")
        XCTAssertTrue(app.hasAvailableNextDrawingModel)
        XCTAssertTrue(app.descriptionCanReview)
        provider.enabledModels = ["vision": false]
        try await app.updateHostSettings(HostSettings(providers: [provider]))
        XCTAssertFalse(app.hasAvailableNextDrawingModel)
        XCTAssertFalse(app.hasAvailableBatchDrawingModel)
        XCTAssertFalse(app.descriptionCanReview)
    }

    func testRecordedOptionsAreIsolatedByWorkAndImage() throws {
        let app = AppModel()
        let first = SavedWork(id: "first", at: 1, input: "one", score: "{}", svg: "<svg/>",
                              stage1Model: "test:one", stage2Model: "test:one", renderWild: true)
        let second = SavedWork(id: "second", at: 2, input: "two", score: "{}", svg: "<svg/>",
                               stage1Model: "test:two", stage2Model: "test:two", renderWild: false)
        XCTAssertNil(app.cachedRecordedOptions(workID: first.id, isImage: false))
        let firstOptions = try app.prepareRecordedOptions(first, isImage: false)
        let secondOptions = try app.prepareRecordedOptions(second, isImage: false)
        XCTAssertEqual(firstOptions["wild"] as? String, "on")
        XCTAssertEqual(secondOptions["wild"] as? String, "off")
        XCTAssertEqual(app.cachedRecordedOptions(workID: first.id, isImage: false)?["wild"] as? String, "on")
        XCTAssertNil(app.cachedRecordedOptions(workID: first.id, isImage: true))
        let image = try app.prepareRecordedOptions(first, isImage: true)
        XCTAssertNotNil(image["models"])
        XCTAssertNotNil(app.cachedRecordedOptions(workID: first.id, isImage: true))
    }

    /// I-730 (review H1): the strip's task may cache a work's options before its saved context arrives; the
    /// options made with the resolved catalog mode replace them, and the strip's next read keeps them.
    func testResolvedCatalogModeReplacesTheStripsCachedOptions() throws {
        let app = AppModel()
        var work = SavedWork(id: "fell-back", at: 1, input: "one", score: "{}", svg: "<svg/>")
        work.catalogMode = "auto"; work.catalogID = "default"
        let early = try app.prepareRecordedOptions(work, isImage: false)
        XCTAssertFalse(DrawOptionsCore.catalogFellBack(early))
        try app.prepareRecordedOptions(work, isImage: false, resolvedCatalogMode: "auto_fallback_default")
        XCTAssertTrue(DrawOptionsCore.catalogFellBack(app.cachedRecordedOptions(workID: work.id, isImage: false)))
        XCTAssertTrue(DrawOptionsCore.catalogFellBack(try app.prepareRecordedOptions(work, isImage: false)))
    }

    func testRecordedOptionsAreClearedAfterRestoreAndWorkPackImport() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-cache-reset-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let database = try app.auxiliaryDatabase()
        let backup = folder.appendingPathComponent("backup.sqlite")
        try await database.backup(to: backup)
        let work = SavedWork(id: "same-id", at: 1, input: "fixture", score: "{}", svg: "<svg/>", renderWild: true)
        _ = try app.prepareRecordedOptions(work, isImage: false)
        XCTAssertNotNil(app.cachedRecordedOptions(workID: work.id, isImage: false))
        await app.restore(from: backup)
        XCTAssertNil(app.errorText)
        XCTAssertNil(app.cachedRecordedOptions(workID: work.id, isImage: false))

        _ = try app.prepareRecordedOptions(work, isImage: false)
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let pack = try WorkPackReader(url: root.appendingPathComponent("persistence/fixtures/workpack-minimal.inkupack"))
        _ = try await app.importWorkPack(pack)
        XCTAssertNil(app.cachedRecordedOptions(workID: work.id, isImage: false))
    }
}
