import XCTest
import InkuHost
import InkuPersistence
@testable import InkuUI

/// "Change the layout" keeps the work's own color catalog, whatever is chosen for the next drawing.
@MainActor final class LayoutChangeCatalogTests: XCTestCase {
    func testMovedThingKeepsTheParentCatalog() async throws {
        let (app, database, transport, parent) = try await work("""
        画面比1:1。
        背景を黒で埋める。

        「月」
        画面の横0.3、縦0.6の位置に、直径0.2の赤の塗りの円を1個置く。
        """)
        let moved = try await place(app, parent)
        XCTAssertNotEqual(moved.ddl, parent.ddl)
        try await check(moved, parent: parent, database: database)

        // The same catalog with its colors exchanged ("Change the color arrangement"): the exchange stays too.
        let arranged = try await rearranged(app, parent)
        try await check(try await place(app, arranged), parent: arranged, database: database)
        let calls = await transport.actions
        XCTAssertEqual(calls, 0)
    }

    func testRecomposedOptionKeepsTheParentCatalog() async throws {
        let (app, _, transport, drawn) = try await work("""
        Paper.
        Fill the background with white.
        Place one red pen dense flat circle diameter 0.12 at the upper left quarter (horizontal 0 to 1/2, vertical 0 to 1/2).
        """)
        let parent = try await rearranged(app, drawn)
        let layout = RefinementModel(work: parent)
        await layout.initialize(app: app)
        await layout.generate(app: app, count: 1)
        let option = try XCTUnwrap(layout.candidates.first, layout.errorText ?? layout.status)
        XCTAssertEqual(option.work.renderColorCatalogID, parent.renderColorCatalogID)
        XCTAssertEqual(try colors(option.work), try colors(parent))
        layout.discardCandidates()
        let calls = await transport.actions
        XCTAssertEqual(calls, 0)
    }

    private static let paletteSource = """
    画面比1:1。
    カンバス。
    背景を白で埋める。
    青のガッシュの線を3個引く。
    直径0.36の赤の円を1個置く。
    """

    /// Web `passPage`: a page with one failed option is drawn again, and only a page shown whole is passed.
    func testColorPageWithAFailedOptionIsDrawnAgain() async throws {
        let (app, _, _, parent) = try await work(Self.paletteSource)
        let change = SavedScoreVariantModel(work: parent, kind: .colorArrangement)
        await change.generate(app: app) { plan, token in
            if plan.index == 3 { throw HostError("comparison_candidate_requires_edit") }
            return try await app.prepareSavedScoreVariant(plan, token: token)
        }
        XCTAssertEqual(change.candidates.count, 7)
        XCTAssertEqual(change.failures.count, 1)
        XCTAssertEqual(indices(change).first, "0")
        await change.generate(app: app)
        XCTAssertEqual(indices(change), (0..<8).map(String.init))
        await change.generate(app: app)
        XCTAssertEqual(indices(change), (8..<16).map(String.init))
        change.discardCandidates()
    }

    func testStoppedColorPageIsDrawnAgain() async throws {
        let (app, _, _, parent) = try await work(Self.paletteSource)
        let change = SavedScoreVariantModel(work: parent, kind: .colorArrangement)
        var stop: Task<Void, Never>?
        await change.generate(app: app) { plan, token in
            if plan.index == 3 { stop = Task { await change.stop(app: app) } }
            // The stop cancels this wait.
            if stop != nil { try await Task.sleep(for: .seconds(30)) }
            return try await app.prepareSavedScoreVariant(plan, token: token)
        }
        await stop?.value
        XCTAssertTrue(change.candidates.isEmpty)
        XCTAssertFalse(change.exhausted)
        await change.generate(app: app)
        XCTAssertEqual(indices(change), (0..<8).map(String.init), change.errorText ?? change.failures.joined())
        change.discardCandidates()
    }

    private func indices(_ change: SavedScoreVariantModel) -> [String] { change.candidates.compactMap { $0.plan.index?.rawValue } }

    private func place(_ app: AppModel, _ work: SavedWork) async throws -> SavedWork {
        let request = try await app.makeCompositionPlaceRequest(work: work, chunk: "月", at: "golden_ur")
        return try await save(app) { try await app.generateCandidate(request: request, token: $0) }
    }

    private func rearranged(_ app: AppModel, _ work: SavedWork) async throws -> SavedWork {
        let page = try await app.nextColorArrangementPage(work: work)
        let plan = try XCTUnwrap(page?.plans.first)
        let child = try await save(app) { try await app.prepareSavedScoreVariant(plan, token: $0) }
        XCTAssertNotEqual(try colors(child), try colors(work))
        return child
    }

    private func save(_ app: AppModel, _ prepare: @escaping @MainActor (UUID) async throws -> PreparedCandidate) async throws -> SavedWork {
        var child: SavedWork?
        let succeeded = await app.performComparison(status: "test") { token in
            child = try await app.saveComparisonCandidate(executionID: prepare(token).executionID, token: token)
        }
        XCTAssertTrue(succeeded, app.errorText ?? app.status)
        return try XCTUnwrap(child)
    }

    /// A work drawn with one catalog, with another one chosen for the next drawing.
    private func work(_ source: String) async throws -> (AppModel, InkuDatabase, OfflineTransport, SavedWork) {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-layout-catalog-\(UUID())")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let transport = OfflineTransport()
        let app = AppModel(databaseURL: url, transport: transport)
        await app.initialize()
        app.seedText = "42"; app.catalogMode = "fixed"; app.catalogID = "neon_plate"
        let drawn = await app.drawNewDDL(source)
        XCTAssertTrue(drawn, app.errorText ?? app.status)
        let parent = try XCTUnwrap(app.selectedWork)
        XCTAssertEqual(parent.renderColorCatalogID, "neon_plate")
        app.catalogID = "moss_bark"
        return (app, try InkuDatabase(url: url), transport, parent)
    }

    private func check(_ child: SavedWork, parent: SavedWork, database: InkuDatabase) async throws {
        XCTAssertEqual(child.renderColorCatalogID, parent.renderColorCatalogID)
        XCTAssertEqual(child.catalogID, parent.catalogID)
        XCTAssertEqual(try colors(child), try colors(parent))
        XCTAssertEqual(child.renderCanvasAspectID, parent.renderCanvasAspectID)
        XCTAssertEqual(child.renderSeed, parent.renderSeed)
        XCTAssertEqual(child.compositionSeed, parent.compositionSeed)
        let edge = try await database.edge(childNodeID: XCTUnwrap(child.lineageNodeID))
        XCTAssertEqual(edge?.derivationKind, "layout_change")
    }

    private func colors(_ work: SavedWork) throws -> [String: String] {
        try JSONDecoder().decode([String: String].self, from: Data(XCTUnwrap(work.renderColorMap).utf8))
    }
}
