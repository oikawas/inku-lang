import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The iPhone's color and touch options: which three are drawn, and that each is saved as it is drawn.
@MainActor final class PhoneSeriesRunTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-series-\(UUID())")
    }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func open() async -> AppModel {
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: SeriesNoProvider())
        await app.initialize()
        return app
    }

    private func drawn(_ ddl: String = "背景を白で埋める。\n画面の横0.4、縦0.5の位置に、半径0.1の青の円を1個置く。\n画面の横0.7、縦0.5の位置に、半径0.2の赤の円を1個置く。") async throws
        -> (app: AppModel, work: SavedWork, series: String) {
        let app = await open()
        app.language = "ja"; app.seedText = "42"
        let saved = await app.drawNewDDL(ddl)
        XCTAssertTrue(saved, app.errorText ?? "")
        XCTAssertNil(app.errorText)
        let work = try XCTUnwrap(app.selectedWork)
        let key = try await app.auxiliaryDatabase().seriesKey(workID: work.id)
        return (app, work, try XCTUnwrap(key))
    }

    private func children(_ app: AppModel, _ series: String) async throws -> [LibrarySeriesWork] {
        Array(try await app.auxiliaryDatabase().seriesWorks(key: series).dropFirst())
    }

    /// What a child changed: a catalog, an arrangement's place or a tool.
    private func change(_ child: LibrarySeriesWork) throws -> String {
        let edge = try XCTUnwrap(child.edge)
        let metadata = try ExactJSON(data: Data(edge.metadataJSON.utf8))
        switch edge.derivationKind {
        case "catalog_change": return "catalog " + (metadata["catalog_id_to"].string ?? "?")
        case "color_arrangement_change": return "arrangement " + (metadata["color_arrangement_index"].number ?? "?")
        default: return "tool " + (metadata["tools"].object?.values.compactMap(\.string).sorted().first ?? "?")
        }
    }

    // MARK: Which colors

    private func look(_ ground: Double, _ mark: Double) -> PhoneColorPick.Look {
        .init(ground: .init(ground, 0, 0), marks: [.init(mark, 0, 0)])
    }

    func testTheChoiceAvoidsLookalikesAndTakesBothKinds() {
        let own = look(0, 0)
        // 0 looks like the work; 1 and 2 look like each other; the arrangements all differ less than the catalogs.
        let options = [look(0, 0.02), look(1, 1), look(1, 0.98), look(1, 0), look(0.1, 0.1), look(0.2, 0.2)]
        XCTAssertEqual(PhoneColorPick.choose(options, groups: [0, 0, 0, 0, 1, 1], taken: [own], count: 3), [1, 3, 5])
        XCTAssertEqual(PhoneColorPick.choose(options, groups: [0, 0, 0, 0, 0, 0], taken: [own], count: 2), [1, 3])
        // One kind has run out, and there are fewer than asked for.
        XCTAssertEqual(PhoneColorPick.choose([look(0, 1), look(1, 1)], groups: [1, 1], taken: [own], count: 3), [1, 0])
        XCTAssertEqual(PhoneColorPick.choose([look(1, 0), look(1, 0)], groups: [0, 0], taken: [own], count: 1), [0], "a tie keeps the order")
        // A look the series already has is no choice while another is open.
        XCTAssertEqual(PhoneColorPick.choose([look(1, 1), look(0.3, 0.3)], groups: [0, 0], taken: [own, look(1, 1)], count: 1), [1])
    }

    /// The looks are worked out without drawing: they must be the colors the renderer then draws with.
    func testTheComparedColorsAreTheDrawnOnes() async throws {
        let (app, work, series) = try await drawn()
        let pick = try PhoneColorPick(work: work)
        await app.phoneSeriesRun.start(.color, workID: work.id, series: series, app: app)
        for child in try await children(app, series) + [try await app.auxiliaryDatabase().seriesWorks(key: series)[0]] {
            let full = try await app.library.fullWork(id: child.id)
            let look = try pick.look(map: Data(try XCTUnwrap(full.renderColorMap).utf8), catalogID: try XCTUnwrap(full.renderColorCatalogID))
            let written = PhoneColorPick.colors(inSVG: full.svg).map(PhoneColorPick.oklab)
            XCTAssertEqual(look.marks.count, 2, "blue and red")
            for color in look.marks + [look.ground] { XCTAssertTrue(written.contains(color), child.id) }
        }
    }

    // MARK: Saving

    func testThreeColorsAreSavedInTheSeriesAndTheNextPressDrawsOthers() async throws {
        let (app, work, series) = try await drawn()
        let run = app.phoneSeriesRun
        await run.start(.color, workID: work.id, series: series, app: app)
        XCTAssertNil(run.notice); XCTAssertNil(app.errorText)
        XCTAssertTrue(run.lanes.isEmpty); XCTAssertFalse(run.running); XCTAssertEqual(run.savedCount, 3)
        let first = try await children(app, series)
        let kinds = Set(first.compactMap { $0.edge?.derivationKind })
        XCTAssertEqual(first.count, 3)
        XCTAssertEqual(kinds, ["catalog_change", "color_arrangement_change"])
        XCTAssertTrue(first.allSatisfy { $0.edge?.parentNodeID == work.lineageNodeID })
        let listed = try await app.auxiliaryDatabase().librarySeries(limit: 10)
        XCTAssertEqual(listed.total, 1); XCTAssertEqual(listed.series.first?.workCount, 4)

        // A new app remembers nothing but the database, a trashed option included.
        try await app.auxiliaryDatabase().setTrashed(ids: [first[0].id], trashed: true)
        let reopened = await open()
        await reopened.phoneSeriesRun.start(.color, workID: work.id, series: series, app: reopened)
        let all = try await children(reopened, series) + [first[0]]
        XCTAssertEqual(all.count, 6)
        XCTAssertEqual(Set(try all.map(change)).count, 6)
    }

    func testTheSameStateChoosesTheSameThree() async throws {
        let (app, work, series) = try await drawn()
        let copy = root.appendingPathComponent("copy")
        try FileManager.default.createDirectory(at: copy, withIntermediateDirectories: true)
        try await app.auxiliaryDatabase().backup(to: copy.appendingPathComponent("works.sqlite"))
        await app.phoneSeriesRun.start(.color, workID: work.id, series: series, app: app)
        await app.phoneSeriesRun.start(.touch, workID: work.id, series: series, app: app)
        let other = AppModel(databaseURL: copy.appendingPathComponent("works.sqlite"), transport: SeriesNoProvider())
        await other.initialize()
        await other.phoneSeriesRun.start(.color, workID: work.id, series: series, app: other)
        await other.phoneSeriesRun.start(.touch, workID: work.id, series: series, app: other)
        let one = try await children(app, series).map(change), two = try await children(other, series).map(change)
        XCTAssertEqual(one.count, 6); XCTAssertEqual(one, two)
    }

    func testTouchesRunOutAndSayWhichWay() async throws {
        let (app, work, series) = try await drawn()
        let offered = try await app.makeToolVariantPlans(work: work, mode: .uniform)
        XCTAssertEqual(Set(offered.flatMap(\.tools.values)).count, 4, "the shared window's four")
        let run = app.phoneSeriesRun
        var presses = 0
        repeat { await run.start(.touch, workID: work.id, series: series, app: app); presses += 1 } while run.notice == nil && presses < 10
        XCTAssertEqual(run.notice, .allDrawn)
        let tools = try await children(app, series).map(change)
        XCTAssertGreaterThan(tools.count, 6)
        XCTAssertEqual(Set(tools).count, tools.count, "no tool twice")
        await run.start(.touch, workID: work.id, series: series, app: app)
        XCTAssertEqual(run.notice, .allDrawn)
        let after = try await children(app, series)
        XCTAssertEqual(after.count, tools.count)
    }

    func testAWorkWithoutShapesHasNoTouchToChange() async throws {
        let (app, work, series) = try await drawn("背景を白で埋める。")
        await app.phoneSeriesRun.start(.touch, workID: work.id, series: series, app: app)
        XCTAssertEqual(app.phoneSeriesRun.notice, .nothing(.touch))
        XCTAssertNil(app.errorText)
    }

    // MARK: Failing and stopping

    private func catalogJobs(_ app: AppModel, _ work: SavedWork, count: Int) -> [PhoneSeriesRun.Job] {
        app.catalogs.filter { $0.id != work.renderColorCatalogID }.prefix(count).map { catalog in
            .init(kind: "catalog_change") { try await app.previewCatalogCandidate(work: work, catalogID: catalog.id, token: $0) }
        }
    }

    func testOneFailureStaysOnItsCardAndTheOthersAreSaved() async throws {
        let (app, work, series) = try await drawn()
        let run = app.phoneSeriesRun
        var jobs = catalogJobs(app, work, count: 3)
        jobs[1] = .init(kind: "catalog_change") { _ in throw HostError("replay_options_invalid") }
        await run.run(workID: work.id, series: series, kind: "catalog_change", status: "", app: app) { _ in (jobs, nil) }
        let saved = try await children(app, series)
        XCTAssertEqual(saved.count, 2)
        XCTAssertEqual(run.lanes.map(\.state), [.failed(app.phoneDrawingFailureText("replay_options_invalid"))])
        XCTAssertNil(app.errorText, "the shared alert stays out of it")
        XCTAssertNil(run.notice)
        run.dismissLane(run.lanes[0].id)
        XCTAssertTrue(run.lanes.isEmpty)
    }

    /// Starts a run whose second option waits until it is cancelled, and returns once it waits there.
    private func runWaitingOnTheSecond(_ app: AppModel, _ work: SavedWork, _ series: String) async -> Task<Void, Never> {
        var jobs = catalogJobs(app, work, count: 3)
        let (waiting, reached) = AsyncStream<Void>.makeStream()
        jobs[1] = .init(kind: "catalog_change") { _ in
            reached.finish()
            try await Task.sleep(for: .seconds(60))
            throw HostError("not_cancelled")
        }
        let task = Task { [jobs] in
            await app.phoneSeriesRun.run(workID: work.id, series: series, kind: "catalog_change", status: "", app: app) { _ in (jobs, nil) }
        }
        for await _ in waiting {}
        return task
    }

    func testStoppingKeepsWhatIsSavedAndClearsTheWaitingCards() async throws {
        let (app, work, series) = try await drawn()
        let run = app.phoneSeriesRun
        let task = await runWaitingOnTheSecond(app, work, series)
        XCTAssertEqual(run.lanes.map(\.state), [.saved, .drawing, .waiting])
        XCTAssertNotNil(run.lanes[0].workID)
        XCTAssertEqual(run.done, 1); XCTAssertEqual(run.total, 3); XCTAssertTrue(app.hasActiveRun)
        await run.stop(app: app); await task.value
        let saved = try await children(app, series)
        XCTAssertEqual(saved.count, 1)
        XCTAssertTrue(run.lanes.isEmpty); XCTAssertEqual(run.notice, .stopped)
        XCTAssertFalse(app.hasActiveRun); XCTAssertNil(app.errorText)
    }

    func testAStopInTheBackgroundIsThisSeriesNews() async throws {
        let (app, work, series) = try await drawn()
        let task = await runWaitingOnTheSecond(app, work, series)
        app.markPhoneBackgroundStop()
        await app.stopEveryRun(); await task.value
        XCTAssertEqual(app.phoneSeriesRun.notice, .stoppedInBackground)
        XCTAssertEqual(app.phoneSeriesRun.seriesKey, series)
        XCTAssertFalse(app.phoneBackgroundStopped)
    }

    func testTheRunGoesOnWhenItsScreenCloses() async throws {
        let (app, work, series) = try await drawn()
        let screen = Task { await app.phoneSeriesRun.start(.touch, workID: work.id, series: series, app: app) }
        while !app.phoneSeriesRun.running { await Task.yield() }
        screen.cancel()
        await screen.value
        let saved = try await children(app, series)
        XCTAssertEqual(saved.count, 3)
        XCTAssertNil(app.phoneSeriesRun.notice)
    }

    // MARK: The trash

    func testUndoBringsBackOnlyTheWorksJustTrashed() async throws {
        let (app, work, series) = try await drawn()
        await app.phoneSeriesRun.start(.touch, workID: work.id, series: series, app: app)
        let ids = try await children(app, series).map(\.id)
        let earlier = await PhoneTrashedWorks.trash([ids[0]], in: app)
        XCTAssertEqual(earlier?.ids, [ids[0]])
        let trashed = await PhoneTrashedWorks.trash([ids[1], ids[2]], in: app)
        let last = try XCTUnwrap(trashed)
        await last.restore(in: app)
        let left = try await children(app, series).map(\.id)
        XCTAssertEqual(left, [ids[1], ids[2]])
    }

    /// Not a check of speed: prints how long the first picture takes (`INKU_MEASURE_SERIES=1`).
    func testMeasureTheFirstPicture() async throws {
        guard ProcessInfo.processInfo.environment["INKU_MEASURE_SERIES"] == "1" else { throw XCTSkip("measurement only") }
        let colors = ["青", "赤", "緑", "黄", "黒"]
        let many = "背景を白で埋める。\n" + (0..<60).map {
            "画面の横0.\(1 + $0 % 8)、縦0.\(1 + $0 / 8)の位置に、半径0.0\(3 + $0 % 5)の\(colors[$0 % 5])の円を1個置く。"
        }.joined(separator: "\n")
        for (name, ddl) in [("small", nil), ("many", many)] {
            root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-series-\(UUID())")
            defer { try? FileManager.default.removeItem(at: root) }
            let (app, work, series) = ddl == nil ? try await drawn() : try await drawn(many)
            for refinement in [PhoneSeriesRun.Refinement.color, .color, .touch, .touch] {
                let before = app.phoneSeriesRun.savedCount, start = ContinuousClock.now
                let task = Task { await app.phoneSeriesRun.start(refinement, workID: work.id, series: series, app: app) }
                var planned: Duration?, first: Duration?
                while first == nil, planned == nil || app.phoneSeriesRun.running {
                    if planned == nil, app.phoneSeriesRun.lanes.contains(where: { $0.state == .drawing }) { planned = ContinuousClock.now - start }
                    if app.phoneSeriesRun.savedCount > before { first = ContinuousClock.now - start }
                    try await Task.sleep(for: .milliseconds(1))
                }
                await task.value
                print("SERIES", name, "svg", work.svg.utf8.count, refinement, "chosen", planned as Any, "first", first as Any, "all", ContinuousClock.now - start)
            }
        }
    }
}

private actor SeriesNoProvider: ProviderTransport {
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        throw HostError("no_provider_in_this_test")
    }
}
