import Foundation
import InkuCore
import InkuHost
import InkuPersistence
import InkuUI

/// I-768: the grid's page size in the screen-check window (1831×1178, Build 1584). The first page's rows measured
/// 183, 182 and 174 at 12 columns; the work searched for alone measured 183 there and 190 in the 9 columns beside the
/// preview. Before, the 190 was read in 12 columns when the preview closed, cut the size to 60, and nothing raised it.
func runLibraryPageFitChecks() throws {
    let full = CGSize(width: 1831, height: 1178), beside = CGSize(width: 1470, height: 1178)
    let wide = LibraryGridPageFit.columnWidth(viewportWidth: full.width)
    let narrow = LibraryGridPageFit.columnWidth(viewportWidth: beside.width)
    guard LibraryGridPaging.columns(width: full.width - 20) == 12, LibraryGridPaging.columns(width: beside.width - 20) == 9,
          abs(wide - 143.58) < 0.01, abs(narrow - 154) < 0.01,
          LibraryGridPaging.pageSize(width: full.width - 20, height: full.height - 14, cardHeights: [190]) == 60,
          LibraryGridPaging.pageSize(width: full.width - 20, height: full.height - 14, cardHeights: [183]) == 72 else {
        throw CheckFailure.message("I-768 page fit: the screen-check dimensions no longer give 12/9 columns and 60/72")
    }
    let pageIDs = (0..<72).map { "work-\($0)" }
    let heights = Array(repeating: 183.0, count: 12) + Array(repeating: 182.0, count: 12) + Array(repeating: 174.0, count: 48)
    var fit = LibraryGridPageFit()
    fit.measure(viewport: full)
    for (id, height) in zip(pageIDs, heights) { _ = fit.record(CGSize(width: wide, height: height), for: id) }
    guard fit.pageSize(workIDs: pageIDs) == 72 else { throw CheckFailure.message("I-768 page fit: the opening page is not 72") }
    // The ID search leaves one work; its card at full width still fits six rows.
    let one = ["work-0"]
    guard fit.pageSize(workIDs: one) == 72 else { throw CheckFailure.message("I-768 page fit: the one work at full width is not 72") }
    // The preview opens: a new viewport starts from 100, and the card measured at 9 columns gives five rows of nine.
    fit.measure(viewport: beside)
    _ = fit.pageSize(workIDs: one)
    _ = fit.record(CGSize(width: narrow, height: 190), for: "work-0")
    guard fit.pageSize(workIDs: one) == 45 else { throw CheckFailure.message("I-768 page fit: the narrow grid is not 45") }
    // The preview closes before the card measures again: the 190 of 9 columns does not count in 12.
    fit.measure(viewport: full)
    guard fit.ceiling == LibraryGridPaging.maximumPageSize, fit.pageSize(workIDs: one) == 72 else {
        throw CheckFailure.message("I-768 page fit: a height measured in other columns cut the page after the preview closed")
    }
    _ = fit.record(CGSize(width: wide, height: 183), for: "work-0")
    guard fit.pageSize(workIDs: one) == 72 else { throw CheckFailure.message("I-768 page fit: the closed preview did not keep 72") }
    // Clearing the search: the whole list in the same grid stays at 72.
    guard fit.pageSize(workIDs: pageIDs) == 72 else { throw CheckFailure.message("I-768 page fit: the cleared search is not 72") }
    // The card measuring first, in the grid still beside the preview, counts once the viewport follows.
    var early = LibraryGridPageFit()
    early.measure(viewport: beside)
    _ = early.record(CGSize(width: wide, height: 183), for: "work-0")
    _ = early.pageSize(workIDs: one)
    early.measure(viewport: full)
    guard early.pageSize(workIDs: one) == 72 else { throw CheckFailure.message("I-768 page fit: a card measured before the viewport was lost") }
    // Within one listing and width the size only shrinks: a card 250 high cuts six rows to five, and its return leaves it there.
    _ = fit.record(CGSize(width: wide, height: 250), for: "work-0")
    guard fit.pageSize(workIDs: pageIDs) == 60 else { throw CheckFailure.message("I-768 page fit: a taller first row did not shrink to 60") }
    _ = fit.record(CGSize(width: wide, height: 183), for: "work-0")
    guard fit.pageSize(workIDs: pageIDs) == 60 else { throw CheckFailure.message("I-768 page fit: the size grew again within one viewport") }
    // List → thumbnails: the grid appears again and starts from 100 (Web effect).
    fit.restart()
    guard fit.ceiling == LibraryGridPaging.maximumPageSize, fit.pageSize(workIDs: pageIDs) == 72 else {
        throw CheckFailure.message("I-768 page fit: the grid appearing again did not start from 100")
    }
    var empty = LibraryGridPageFit()
    guard empty.pageSize(workIDs: pageIDs) == nil, !empty.record(CGSize(width: 0, height: 10), for: "x"),
          empty.record(CGSize(width: wide, height: 10), for: "x"), !empty.record(CGSize(width: wide, height: 10), for: "x") else {
        throw CheckFailure.message("I-768 page fit: an empty viewport or a repeated size was taken")
    }
}

@MainActor
func runLibraryPaginationChecks() async throws {
    try runLibraryPageFitChecks()
    // Failure: omitting list SVG loses size, serves an empty/wrong drawing on cache miss,
    // or hands an incomplete record to a work action. Paging also reloaded an unrelated tree.
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-page-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
    let works = [
        SavedWork(id: "page-a", at: 2, input: "春A", score: "{}",
                  svg: "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"50\"><rect width=\"100\" height=\"50\" fill=\"red\"/><!--春--></svg>",
                  ddl: "A", renderHash: "a", lineageNodeID: "node-a"),
        SavedWork(id: "page-b", at: 1, input: "秋B", score: "{}",
                  svg: "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50\" height=\"100\"><rect width=\"50\" height=\"100\" fill=\"blue\"/></svg>",
                  ddl: "B", renderHash: "b", lineageNodeID: "node-b")
    ]
    for work in works {
        try await database.save(work, node: LineageNode(id: work.lineageNodeID!, historyID: work.id, at: work.at))
    }
    try await database.setAnnotation(id: works[0].id, note: "A note")
    let page = try await database.libraryPage(limit: 2, includeSVG: false)
    guard page.total == 2, page.items.map(\.id) == works.map(\.id) else { throw CheckFailure.message("Lightweight page order/count changed") }
    for (item, full) in zip(page.items, works) {
        var expected = full; expected.svg = ""
        guard item.work == expected, item.svgBytes == Int64(full.svg.utf8.count) else {
            throw CheckFailure.message("Lightweight list lost metadata or UTF-8 byte size")
        }
    }
    let grouped = try await database.libraryGroups(limit: 2, includeSVG: false)
    guard grouped.groups.map(\.representative) == page.items else {
        throw CheckFailure.message("Grouped representatives lost the lightweight projection")
    }
    let store = try ThumbnailStore(url: folder.appendingPathComponent("thumbs.sqlite"))
    let baked = ArtworkThumbnails()
    await baked.connect(store: store, database: database)
    _ = try await baked.image(for: works[0])
    let next = ArtworkThumbnails()
    await next.connect(store: store, database: database)
    let cached = try await next.image(for: page.items[0].work)
    let missing = try await next.image(for: page.items[1].work)
    let stats = await next.currentStatistics()
    guard cached.width == 512, cached.height == 256, missing.width == 512, missing.height == 1024,
          stats.storeHits == 1, stats.bakedOnDisplay == 1, stats.failed == 0 else {
        throw CheckFailure.message("Light list did not use PNG / fetch precisely the missing drawing: \(stats)")
    }
    let reader = PaginationLineageReader(database: database)
    let history = LibraryModel()
    await history.connect(database: database)
    guard history.works == works else {
        throw CheckFailure.message("The history strip's full-record listing contract changed")
    }
    let library = LibraryModel(lineageReader: reader, includeListSVG: false)
    library.pageSize = 1
    await library.connect(database: database)
    await library.loadLineage(work: works[0])
    let reads = await reader.reads
    await library.setPage(1)
    // Failure: the page turn replaced the lineage's marks and notes with the new page's, so the lineage showed
    // A without its note once A left the page.
    guard library.annotations[works[0].id] == nil, library.lineageAnnotation(for: works[0].id).note == "A note" else {
        throw CheckFailure.message("Paging dropped the note of a lineage work that left the page")
    }
    guard library.errorText == nil, library.works.first?.id == works[1].id, library.works.first?.svg == "",
          library.svgSizes[works[1].id] == Int64(works[1].svg.utf8.count),
          try await library.fullWork(id: works[1].id) == works[1], await reader.reads == reads else {
        throw CheckFailure.message("Paging lost its target or reloaded the background lineage")
    }
    await library.refresh()
    guard await reader.reads > reads, try await database.list() == works else {
        throw CheckFailure.message("Explicit refresh stopped updating lineage or browsing changed saved work")
    }
    // A menu projection must accept exactly the same complete authoring records.
    let cases: [(String, String, String, Int, SavedWorkActionState)] = [
        ("summary-description", "stage1_generated", "description_authoritative", 0, .description),
        ("summary-locked", "stage1_generated", "ddl_authoritative", 0, .lockedDescription),
        ("summary-ddl", "user_authored_ddl", "ddl_authoritative", 0, .userDDL),
        ("summary-broken", "stage1_generated", "description_authoritative", 1, .unavailable),
        ("summary-other", "stage1_generated", "description_authoritative", 2, .unavailable),
        ("summary-incomplete", "stage1_generated", "description_authoritative", 3, .unavailable),
    ]
    // The record is the core's own complete context (the shared saved-context fixture SavedWorkCoreFixtureTests reads),
    // and each work has its history row, so the lock comes from the recorded authority, not from a missing row.
    let fixtures = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("persistence/fixtures/saved-context")
    let fixture = try ExactJSON(data: Data(contentsOf: fixtures.appendingPathComponent("upgrade-swift-performance-v1.request.json")))
    let upgraded = try ExactJSON(data: InkuCore.savedWork(fixture.data))
    guard upgraded["outcome"].string == "ok", let bytes = upgraded["bytes"].string else {
        throw CheckFailure.message("Core no longer upgrades the shared saved-context fixture")
    }
    let context = try ExactJSON(data: Data(bytes.utf8))
    let recorded = fixture["facts"]["history"]
    for (execution, origin, authority, variant, _) in cases {
        _ = try await database.compareAndSwapExecution(id: execution, expectedRevision: nil, snapshot: Data("{}".utf8))
        var performance = context
        // The summary must not read this body (64 KiB inside the configuration).
        performance["config"]["macro_summaries"] = .array((context["config"]["macro_summaries"].array ?? [])
            + [.string(String(repeating: "x", count: 65_536))])
        performance["authority"] = .object(["origin": .string(origin), "authority": .string(authority),
            "protocol_version": .string("inku.variation-authority.v1"), "revision": .string("1")])
        if variant == 3, case .object(var fields) = performance { fields.removeValue(forKey: "render"); performance = .object(fields) }
        let ack = variant == 1 ? Data("{broken".utf8) : ExactJSON.object([
            "work_id": .string(variant == 2 ? "another_0" : execution + "_0"), "performance": performance]).data
        _ = try await database.commitEffect(id: execution, expectedRevision: 0, effectID: "save-render:0",
            snapshot: Data("{}".utf8), acknowledgement: ack)
        let work = SavedWork(id: execution + "_0", at: 0, input: "", score: "{}", svg: "<svg/>",
            ddl: recorded["ddl"].string, catalogID: recorded["catalog_id"].string,
            renderColorCatalogID: recorded["render_color_catalog_id"].string,
            renderColorMap: recorded["render_color_map"].string,
            renderCanvasAspectID: recorded["render_canvas_aspect_id"].string,
            renderSeed: recorded["render_seed"].string, renderWild: recorded["render_wild"].number == "1",
            compositionSeed: recorded["composition_seed"].string, lineageNodeID: execution + "-node")
        try await database.save(work, node: LineageNode(id: execution + "-node", historyID: work.id, at: work.at))
    }
    let host = PipelineHost(database: database)
    let ids = cases.map { $0.0 + "_0" } + ["missing_0", "legacy"]
    let summaries = try await host.savedAuthoringSummaries(workIDs: ids)
    for id in ids {
        if let full = try? await host.savedAuthoringContext(workID: id) {
            guard summaries[id]?.authority == full.authority, summaries[id]?.origin == full.origin else {
                throw CheckFailure.message("Menu authority projection differs from full context for \(id)")
            }
        } else if summaries[id] != nil { throw CheckFailure.message("Incomplete context became menu-eligible: \(id)") }
    }
    // Both readings refusing the complete records would pass the comparison above unseen.
    for (execution, _, _, _, _) in cases.prefix(3) {
        guard summaries[execution + "_0"] != nil, (try? await host.savedAuthoringContext(workID: execution + "_0")) != nil else {
            throw CheckFailure.message("A complete authoring record was refused for \(execution)")
        }
    }
    let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
    await app.initialize()
    await app.loadWorkActionStates(workIDs: ids)
    for (execution, _, _, _, expected) in cases {
        let work = SavedWork(id: execution + "_0", at: 0, input: "", score: "{}", svg: "")
        guard app.workActionState(for: work) == expected else { throw CheckFailure.message("Batched menu state changed for \(execution)") }
    }
    print("Library pagination passed: SVG-free list retains UTF-8 size/metadata; PNG hit1, missing drawing1; exact full action target; paging lineage reads0, explicit refresh reloads; lineage keeps the note of a work off the page; history unchanged.")
    try await checkMeasuredShrink(folder: folder)
    try await checkOpenAtShownWork(folder: folder)
    try await checkPageNumbersFromTheNewest(folder: folder)
    print("Menu summaries passed: description/locked/user-DDL match full contexts; broken/mismatched/incomplete/missing/legacy records remain unavailable; page state published together.")
}

/// Failure: a shrink measured on the shown page moved its first work, read the page again, skipped the works that no
/// longer fit, or left the newer works before the kept first work out of reach.
@MainActor
private func checkMeasuredShrink(folder: URL) async throws {
    let database = try InkuDatabase(url: folder.appendingPathComponent("shrink.sqlite"))
    let ids = (0..<10).map { String(format: "shrink-%02d", $0) }
    for (index, id) in ids.enumerated() {
        let work = SavedWork(id: id, at: Int64(100 - index), input: id, score: "{}", svg: "", lineageNodeID: id + "-node")
        try await database.save(work, node: LineageNode(id: id + "-node", historyID: id, at: work.at))
    }
    let library = LibraryModel(includeListSVG: false)
    library.pageSize = 4
    await library.connect(database: database)
    await library.setPage(1)
    guard library.works.map(\.id) == Array(ids[4...7]) else { throw CheckFailure.message("Shrink fixture did not open on works 4-7") }
    LibraryPerformanceProbe.reset()
    LibraryPerformanceProbe.counting = true
    defer { LibraryPerformanceProbe.counting = false }
    library.resizePageKeepingFirstWork(to: 3)
    let kept = (library.works.map(\.id), library.shownFrom, library.shownTo, LibraryPerformanceProbe.refreshesStarted)
    await library.setPage(library.page + 1)
    let next = library.works.map(\.id)
    await library.setPage(0)
    let first = (library.works.map(\.id), library.hasNewer)
    await library.setPage(library.page - 1)
    let newer = (library.works.map(\.id), library.startOffset, library.hasNewer)
    await library.setPage(2)
    await library.setLatestPage()
    let latest = (library.works.map(\.id), library.startOffset)
    guard kept.0 == Array(ids[4...6]), kept.1 == 5, kept.2 == 7, kept.3 == 0,
          next == Array(ids[7...9]), first.0 == Array(ids[1...3]), first.1,
          newer.0 == Array(ids[0...2]), newer.1 == 0, !newer.2, latest.0 == Array(ids[0...2]), latest.1 == 0 else {
        throw CheckFailure.message("Measured shrink lost its place: kept \(kept), next \(next), first \(first), newer \(newer), latest \(latest)")
    }
    print("Measured shrink passed: 4 to 3 kept works 4-6 with reads0, the next page began at 7, page 0 held 1-3 with newer on, newer reached 0-2, latest returned to 0-2.")
}

/// Failures (Web 02b22ca0d, f03146c24, fd2568535): opening the library at the shown work left the page where it was, or
/// began on the page boundary that holds the work, so it was not first and ← newer did not reach the works before it;
/// a wider grid (the preview closing) moved the first work; a work the marks leave out moved the page; the thumbnail
/// lineage view left out the shown work's single-work lineage or did not begin at it; leaving the lineage view lost
/// the opened place.
@MainActor
private func checkOpenAtShownWork(folder: URL) async throws {
    let database = try InkuDatabase(url: folder.appendingPathComponent("open-at.sqlite"))
    // Twelve works, newest first. open-01 derives from open-00, the only lineage of two; open-06 is not starred.
    let ids = (0..<12).map { String(format: "open-%02d", $0) }
    for (index, id) in ids.enumerated() {
        let work = SavedWork(id: id, at: Int64(100 - index), input: id, score: "{}", svg: "", starred: index != 6,
                             lineageNodeID: id + "-node")
        let child = index == 1
        try await database.save(work, node: LineageNode(id: id + "-node", historyID: id, at: work.at,
                                                        rootNodeID: child ? "open-00-node" : nil),
                                edge: child ? LineageEdge(id: "open-edge", parentNodeID: "open-00-node", childNodeID: id + "-node",
                                                          derivationKind: "ddl_edit", at: work.at) : nil)
    }
    let library = LibraryModel(includeListSVG: false)
    library.pageSize = 4
    await library.connect(database: database)
    await library.setPage(1)
    await library.open(at: ids[6])
    let opened = (library.works.map(\.id), library.startOffset, library.page, library.hasNewer, library.focusRequest?.workID)
    library.resizePageKeepingFirstWork(to: 5)
    let widened = library.shownFrom
    await library.setPage(library.page)
    let widenedWorks = library.works.map(\.id)
    await library.setPage(library.page - 1)
    let newer = library.works.map(\.id)
    await library.setLatestPage()
    let latest = library.works.map(\.id)
    library.starredOnly = true
    await library.setPage(1)
    let starredPage = library.works.map(\.id)
    await library.open(at: ids[6])
    let excluded = (library.works.map(\.id), library.page, library.focusRequest)
    guard opened.0 == Array(ids[6...9]), opened.1 == 6, opened.2 == 0, opened.3, opened.4 == ids[6],
          widened == 7, widenedWorks == Array(ids[6...10]), newer == Array(ids[1...5]), latest == Array(ids[0...4]),
          excluded.0 == starredPage, excluded.1 == 1, excluded.2 == nil else {
        throw CheckFailure.message("Opening at the shown work: opened \(opened), widened from \(widened) \(widenedWorks), "
                                   + "newer \(newer), latest \(latest), left out \(excluded) against \(starredPage)")
    }

    library.starredOnly = false
    library.grouped = true
    await library.open(at: ids[6])
    let lineages = (library.groups.map(\.id), library.total, library.startOffset, library.page)
    library.grouped = false
    let timeline = (library.shownFrom, library.focusRequest?.workID)
    await library.setPage(library.page)
    guard lineages.0.first == "open-06-node", lineages.1 == 2, lineages.2 == 1, lineages.3 == 0,
          timeline.0 == 7, timeline.1 == ids[6], library.works.first?.id == ids[6] else {
        throw CheckFailure.message("Lineage view at the shown work: \(lineages); timeline after it \(timeline) \(library.works.map(\.id))")
    }
    print("Opening at the shown work passed: works 6-9 from page 2 with newer on and focus asked; a wider page kept work 6 first (6-10); "
          + "newer reached 1-5, latest 0-4; an unstarred work under the star filter left page 2 and no focus; the thumbnail lineage "
          + "view began at the shown work's single-work lineage (2 lineages, start 1) and the timeline kept work 6 first after it.")
}

/// Failure (Web 72cc0ca77): the pager numbered the pages from the opened work, so a library opened at work 113 of 600
/// said "1 / 9", and each ← newer kept 1 and added a page to the total. PLAN library-1267-20261018 P1: 600 works, 56 a
/// page, opened at offset 112.
@MainActor
private func checkPageNumbersFromTheNewest(folder: URL) async throws {
    let database = try InkuDatabase(url: folder.appendingPathComponent("page-numbers.sqlite"))
    let ids = (0..<600).map { String(format: "number-%03d", $0) }
    for (index, id) in ids.enumerated() {
        let work = SavedWork(id: id, at: Int64(10_000 - index), input: id, score: "{}", svg: "", lineageNodeID: id + "-node")
        try await database.save(work, node: LineageNode(id: id + "-node", historyID: id, at: work.at))
    }
    let library = LibraryModel(includeListSVG: false)
    library.pageSize = 56
    await library.connect(database: database)
    func shown() -> String { "\(library.pagePosition.current) / \(library.pagePosition.total)" }
    await library.open(at: ids[112])
    // What the pager printed before (page counted from the start).
    let fromStart = "\(library.page + 1) / \(library.pageCount)"
    let opened = (shown(), library.startOffset, library.works.first?.id)
    await library.setPage(library.page + 1)
    let older = shown()
    var newer: [String] = []
    for _ in 0..<3 {
        await library.setPage(library.page - 1)
        newer.append(shown())
    }
    let newest = (library.startOffset, library.page, library.works.first?.id)
    await library.setPage(library.page + 1)
    let olderFromNewest = shown()
    guard fromStart == "1 / 9", opened.0 == "3 / 11", opened.1 == 112, opened.2 == ids[112], older == "4 / 11",
          newer == ["3 / 11", "2 / 11", "1 / 11"], newest.0 == 0, newest.1 == 0, newest.2 == ids[0],
          olderFromNewest == "2 / 11" else {
        throw CheckFailure.message("Page numbers from the newest: opened \(opened) (from the start \(fromStart)), older \(older), "
                                   + "newer \(newer), newest \(newest), older again \(olderFromNewest)")
    }
    print("Page numbers passed (600 works, 56 a page, opened at offset 112): \(opened.0) where the start-counted pager said "
          + "\(fromStart); older \(older); newer \(newer.joined(separator: ", ")) reaching offset 0; older again \(olderFromNewest).")

    // Failure (Web 0f579f3d8, c69ede09f): a typed page asked for the page counted from the start, so a page before
    // the opened work was out of reach; text that is not a number moved or read the page; the lineage view took a
    // page before its start only from the start's own page. PLAN P2.
    await library.open(at: ids[112])
    let reopened = shown()
    let first = (await library.goToTypedPage("1"), shown(), library.startOffset, library.page, library.works.first?.id)
    await library.open(at: ids[112])
    let last = (await library.goToTypedPage("99"), shown(), library.works.first?.id)
    LibraryPerformanceProbe.reset()
    LibraryPerformanceProbe.counting = true
    var unmoved: [Bool] = []
    for typed in ["abc", "", "  ", "11"] { unmoved.append(await library.goToTypedPage(typed)) }
    LibraryPerformanceProbe.counting = false
    let still = (shown(), LibraryPerformanceProbe.refreshesStarted)
    guard reopened == "3 / 11", first.0, first.1 == "1 / 11", first.2 == 0, first.3 == 0, first.4 == ids[0],
          last.0, last.1 == "11 / 11", last.2 == ids[560], unmoved == [false, false, false, false],
          still.0 == "11 / 11", still.1 == 0 else {
        throw CheckFailure.message("Typed page numbers: from \(reopened), 1 gave \(first), 99 gave \(last), "
                                   + "abc/empty/blank/shown moved \(unmoved) leaving \(still.0) with \(still.1) reads")
    }
    // The lineage list counts single-work lineages, eight a page as the library view sets it.
    library.layout = .list
    library.grouped = true
    library.pageSize = 8
    await library.open(at: ids[112])
    let lineageOpened = (shown(), library.startOffset, library.groups.first?.id)
    await library.setPage(library.page + 1)
    let lineageOlder = shown()
    let lineageTyped = (await library.goToTypedPage("14"), shown(), library.startOffset, library.page, library.groups.first?.id)
    guard lineageOpened.0 == "15 / 75", lineageOpened.1 == 112, lineageOpened.2 == ids[112] + "-node", lineageOlder == "16 / 75",
          lineageTyped.0, lineageTyped.1 == "14 / 75", lineageTyped.2 == 104, lineageTyped.3 == 0,
          lineageTyped.4 == ids[104] + "-node" else {
        throw CheckFailure.message("Typed page in the lineage view: opened \(lineageOpened), older \(lineageOlder), 14 gave \(lineageTyped)")
    }
    print("Typed page numbers passed: from \(reopened), 1 went to \(first.1) at offset 0 and 99 to \(last.1); abc, empty, blank "
          + "and the shown page moved nothing with \(still.1) reads; the lineage list opened at \(lineageOpened.0), went older to "
          + "\(lineageOlder), and 14 typed there moved the start to 104 (\(lineageTyped.1)).")
}

private actor PaginationLineageReader: LineageReading {
    let database: InkuDatabase
    private(set) var reads = 0
    init(database: InkuDatabase) { self.database = database }
    func read(focusNodeID: String, depth: Int, pathOnly: Bool) async throws -> LineageGraph? {
        reads += 1
        return try await database.lineage(focusNodeID: focusNodeID, descendantDepth: depth, pathOnly: pathOnly)
    }
    func readBranch(nodeID: String) async throws -> LineageGraph? { try await read(focusNodeID: nodeID, depth: 1, pathOnly: false) }
    func readOverview(focusNodeID: String) async throws -> LineageGraph? { try await read(focusNodeID: focusNodeID, depth: 200, pathOnly: false) }
}

/// A database copy the measurements may open and write: never the fixed app's database or one inside Application
/// Support, and only in a folder whose name marks it disposable (or, with `allowTemporaryRoot`, under the temporary
/// folder). `named` also fixes the file's name.
func disposableDatabaseCopy(_ url: URL, named name: String? = nil, allowTemporaryRoot: Bool = false) throws -> URL {
    let resolved = url.standardizedFileURL.resolvingSymlinksInPath()
    let path = resolved.path
    let temporaryRoots = [FileManager.default.temporaryDirectory, URL(fileURLWithPath: "/private/tmp", isDirectory: true)]
        .map { $0.standardizedFileURL.resolvingSymlinksInPath().path + "/" }
    let applicationSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?
        .standardizedFileURL.resolvingSymlinksInPath().path
    let inApplicationSupport = applicationSupport.map { path == $0 || path.hasPrefix($0 + "/") } ?? true
    let fixedAppURL = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Applications/Inku.app")
    let fixedAppDatabase = Bundle(url: fixedAppURL)?.object(forInfoDictionaryKey: "InkuDatabasePath") as? String
    let isFixedAppDatabase = fixedAppDatabase.map {
        URL(fileURLWithPath: $0).standardizedFileURL.resolvingSymlinksInPath().path == path
    } ?? false
    let markedCopy = resolved.deletingLastPathComponent().pathComponents.contains { component in
        let name = component.lowercased()
        return ["disposable", "rehearsal", "scratch", "test-copy"].contains { name.contains($0) }
    }
    guard url.isFileURL, !inApplicationSupport, !isFixedAppDatabase, name.map({ resolved.lastPathComponent == $0 }) ?? true,
          (allowTemporaryRoot && temporaryRoots.contains(where: { path.hasPrefix($0) })) || markedCopy,
          FileManager.default.fileExists(atPath: path) else {
        throw CheckFailure.message("Use an existing disposable \(name ?? "database") copy in a folder named scratch, disposable, rehearsal or test-copy")
    }
    return resolved
}

/// Use a disposable Backup API copy, never the author's live canonical database.
@MainActor
func runLibraryPaginationBenchmark(url: URL) async throws {
    let resolved = try disposableDatabaseCopy(url, named: "identity-check.sqlite", allowTemporaryRoot: true)
    let database = try InkuDatabase(url: resolved)
    let store = try ThumbnailStore(url: ThumbnailStore.url(besideDatabase: resolved))
    let host = PipelineHost(database: database)
    print("offset,include_svg,median_list_ms,svg_bytes_copied,thumbnail_ms,store_hits,memory_hits,baked")
    for offset in [0, 56, 112, 168] {
        for includeSVG in [true, false] {
            var times: [Double] = []
            var items: [InkuPersistence.LibraryItem] = []
            for _ in 0..<7 {
                let start = ContinuousClock.now
                items = try await database.libraryPage(limit: 56, offset: offset, includeSVG: includeSVG).items
                times.append(milliseconds(start.duration(to: .now)))
            }
            let thumbnails = ArtworkThumbnails()
            await thumbnails.connect(store: store, database: database)
            let start = ContinuousClock.now
            try await withThrowingTaskGroup(of: Void.self) { group in
                for item in items { group.addTask { _ = try await thumbnails.image(for: item.work) } }
                try await group.waitForAll()
            }
            let elapsed = milliseconds(start.duration(to: .now))
            let stats = await thumbnails.currentStatistics()
            print("\(offset),\(includeSVG),\(times.sorted()[3]),\(items.reduce(0) { $0 + $1.work.svg.utf8.count }),\(elapsed),\(stats.storeHits),\(stats.memoryHits),\(stats.bakedOnDisplay)")
        }
        let ids = try await database.libraryPage(limit: 56, offset: offset, includeSVG: false).items.map(\.id)
        let fullStart = ContinuousClock.now
        var fullCount = 0
        for id in ids { if (try? await host.savedAuthoringContext(workID: id)) != nil { fullCount += 1 } }
        let fullMS = milliseconds(fullStart.duration(to: .now))
        let summaryStart = ContinuousClock.now
        let summaries = try await host.savedAuthoringSummaries(workIDs: ids)
        let summaryMS = milliseconds(summaryStart.duration(to: .now))
        guard summaries.count == fullCount else { throw CheckFailure.message("Benchmark summary count changed") }
        print("# menu,offset=\(offset),full_ms=\(fullMS),batch_ms=\(summaryMS),count=\(summaries.count)")
    }
}

private func milliseconds(_ duration: Duration) -> Double {
    Double(duration.components.seconds) * 1000 + Double(duration.components.attoseconds) / 1e15
}
