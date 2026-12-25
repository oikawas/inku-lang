import Foundation
import InkuCore
import InkuHost
import InkuPersistence
import Observation

public enum LibraryLayout: String, CaseIterable, Sendable {
    case grid, list
}

private struct LineageGraphRequest {
    let nodeID: String
    let depth: Int
    let pathOnly: Bool
    let expandedNodeIDs: [String]
}

private enum LineageRetryRequest {
    case graph(LineageGraphRequest)
    case overview(nodeID: String)
    case branch(nodeID: String, snapshot: LineageSnapshot)
}

/// Web `focusRequest`: the work the library opened at. Its card takes the keyboard focus, and an open preview follows
/// it, once the page that holds it is shown. Each opening at a work is a new visit.
public struct LibraryFocusRequest: Equatable, Sendable {
    public let workID: String
    public let visit: Int
}

/// Web `libraryPagePosition` (libraryPagePosition.ts, Build 1265): where a page sits among all of them, counted from the
/// newest. The library can begin its pages at the opened work (`startOffset`) and pages on from there; counting from
/// that start said 1 at the opened work and added a page to the total for each step towards the newest. The pages in
/// front of the start are the presses of ← newer it takes to reach the newest, so they come first in the number and in
/// the total. Both pagers (timeline and lineage) print it.
public struct LibraryPagePosition: Equatable, Sendable {
    public let current: Int
    public let total: Int

    public init(startOffset: Int, page: Int, pageSize: Int, total: Int) {
        let size = max(1, pageSize)
        let before = Self.pages(max(0, startOffset), size)
        current = before + page + 1
        self.total = before + max(1, Self.pages(total - startOffset, size))
    }

    /// Web `libraryRelativePage` (Build 1266): the page to ask for when page `number` of these is typed, counted from
    /// the start as `setPage` takes it. A negative page moves the start towards the newest, to where pressing ← newer
    /// that many times would have put it. Numbers out of range land on the first or the last page.
    public static func relativePage(_ number: Int, startOffset: Int, pageSize: Int, total: Int) -> Int {
        let size = max(1, pageSize)
        let position = LibraryPagePosition(startOffset: startOffset, page: 0, pageSize: size, total: total)
        return min(max(1, number), position.total) - 1 - pages(max(0, startOffset), size)
    }

    /// Web `LibraryPageInput.commit` (Build 1266): the page a typed text names, kept within 1...total, or nil when it
    /// does not move: empty, not a number (JavaScript `Number`, here `Double`), or the page shown.
    public static func typedPage(_ text: String, current: Int, total: Int) -> Int? {
        let typed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty, let value = Double(typed), value.isFinite else { return nil }
        // Kept within the pages before it becomes an Int, so a very large number cannot overflow.
        let target = Int(min(max(1, value.rounded(.towardZero)), Double(max(1, total))))
        return target == current ? nil : target
    }

    /// `Math.ceil(count / size)` for a positive size; nothing to count is no page.
    private static func pages(_ count: Int, _ size: Int) -> Int { count <= 0 ? 0 : (count + size - 1) / size }
}

/// Where the timeline was while a lineage view is shown: the Web manager's page and start are apart from the lineage
/// list's, so leaving the lineage view finds the timeline where it was.
private struct LibraryTimelinePlace {
    var page: Int
    var startOffset: Int
    /// nil when the library has not measured the timeline in this grouping, for the grid to measure it.
    var pageSize: Int?
}

@MainActor
@Observable
public final class LibraryModel {
    private struct DescriptionCacheKey: Equatable {
        let generation: Int
        let dataVersion: Int
        let filter: LibraryQuery
        let minimum: Int
        let include: String?
    }
    private struct DescriptionCache {
        let key: DescriptionCacheKey
        let all: [LibraryItem]
        let rows: [ExactJSON]
        let byID: [String: LibraryItem]
    }
    @ObservationIgnored private var descriptionCache: DescriptionCache?
    private var workMutationRevisions: [String: Int] = [:]
    private var allWorksMutationRevision = 0
    public func mutationRevision(for id: String?) -> Int {
        allWorksMutationRevision &+ (id.flatMap { workMutationRevisions[$0] } ?? 0)
    }
    public var query = "" { didSet { if query != oldValue { changedFilter() } } }
    /// Canvas history uses its own search contract and never changes the library's query.
    public var canvasSearch = false
    public var starredOnly = false { didSet { if starredOnly != oldValue { changedFilter() } } }
    public var revisionOnly = false { didSet { if revisionOnly != oldValue { changedFilter() } } }
    /// The model filter (I-773, Web `modelFilter`): the chosen menu entry, nil for every model. Not kept between
    /// launches. Only its values change the listing; the label lets the menu name it while the counts lack it.
    public var modelFilter: LibraryModelFilterChoice? {
        didSet { if modelFilter?.filter != oldValue?.filter { changedFilter() } }
    }
    /// The counts behind the model filter's choices (Web `GET /api/history/models`), read again when the library's
    /// version has moved since the last count.
    public private(set) var modelCounts: LibraryModelCounts?
    public var isTrash = false { didSet { if isTrash != oldValue { changedFilter() } } }
    public var order: LibraryOrder = .newest { didSet { if order != oldValue { changedFilter() } } }
    public var layout: LibraryLayout = .grid {
        didSet { if layout != oldValue { changedPresentation(wasGrouped: grouped) } }
    }
    public enum Grouping: String, Sendable { case timeline, lineage, description }
    public var grouping: Grouping = .timeline {
        didSet { if grouping != oldValue { changedPresentation(wasGrouped: oldValue != .timeline) } }
    }
    /// How "by description" lays a description's works out (Web `descriptionOrder`); a view-only choice.
    public var descriptionOrder: DescriptionOrder = .composition
    public var grouped: Bool {
        get { grouping != .timeline }
        set { grouping = newValue ? .lineage : .timeline }
    }
    /// Web `HistoryManagerState.pageSize`, initially 24. Set directly by the history strip, by tests and for the lineage
    /// view's eight groups; a new size here starts on the page boundary that holds the first work, which the strip's own
    /// positions assume. The library grid's measurements go through `resizePageKeepingFirstWork` instead.
    public var pageSize = 24 {
        didSet {
            let bounded = min(1000, max(1, pageSize))
            if pageSize != bounded { pageSize = bounded; return }
            if pageSize != oldValue, !keepingPage {
                page = (startOffset + page * oldValue) / pageSize
                startOffset = 0
                // While the opening reads the work's place, its own read follows with this size.
                if positioning == nil { scheduleRefresh(refreshLineage: false) }
            }
        }
    }
    /// Web `startOffset`: where page 0 begins. Opening at a work begins the pages there, and a new capacity measured by
    /// the grid keeps the first work (Web `setPageSize`); the newer works before it are reached with ← newer. Filters
    /// start again at 0.
    public private(set) var startOffset = 0
    /// The iPhone's library: each lineage once (`InkuDatabase.librarySeries`), scrolled instead of paged. `loadMore()`
    /// adds the next ones as the scroll nears the end, and a read again keeps every one already listed. Only
    /// `starredOnly` narrows it; the saved grouping and layout are neither read nor changed.
    public var continuous = false {
        didSet { if continuous != oldValue { page = 0; startOffset = 0; scheduleRefresh(refreshLineage: false) } }
    }
    /// The series and its number of works by the id of the work `continuous` lists for it; empty in the paged listings.
    public private(set) var seriesKeys: [String: String] = [:]
    public private(set) var seriesCounts: [String: Int] = [:]
    /// The listed series as the iPhone viewer's order.
    var viewingEntries: [PhoneViewingOrder.Entry] {
        workIDs.map { PhoneViewingOrder.Entry(series: seriesKeys[$0] ?? $0, workID: $0) }
    }
    /// The viewer's entry for any saved work, listed or not.
    func viewingEntry(workID: String) async throws -> PhoneViewingOrder.Entry {
        PhoneViewingOrder.Entry(series: try await database?.seriesKey(workID: workID) ?? workID, workID: workID)
    }
    /// How many series the continuous listing reads: grows by `continuousChunk` with each `loadMore()`.
    public private(set) var continuousLimit = LibraryModel.continuousChunk
    public static let continuousChunk = 120
    @ObservationIgnored private var loadingMore = false
    public private(set) var focusRequest: LibraryFocusRequest?
    /// The visit whose focus the view applied in the present grouping and layout (Web `focusedVisit`); a new
    /// grouping or layout applies it again.
    @ObservationIgnored public var focusedVisit = -1
    public var selectedIDs: Set<String> = []
    public private(set) var works: [SavedWork] = [] {
        didSet {
            let ids = works.map(\.id)
            if ids != workIDs { workIDs = ids; workIDsRevision &+= 1 }
        }
    }
    /// The ids of `works`, made once when the works change, not by every body that reads them (step 1a, A5); the
    /// revision changes with them, for a view to watch without comparing the whole list.
    public private(set) var workIDs: [String] = []
    public private(set) var workIDsRevision = 0
    public private(set) var annotations: [String: LibraryAnnotation] = [:]
    /// Marks and notes of the works in the lineage snapshots, apart from the listed page's: a page turn replaces
    /// `annotations`, and the lineage still shows its own works.
    public private(set) var lineageAnnotations: [String: LibraryAnnotation] = [:]
    public private(set) var svgSizes: [String: Int64] = [:]
    public private(set) var selectedAnnotationID: String?
    public private(set) var selectedAnnotation: LibraryAnnotation?
    public private(set) var selectedAnnotationLoading = false
    public private(set) var groups: [LibraryGroup] = []
    public private(set) var groupMembers: [String: [InkuPersistence.LibraryItem]] = [:]
    public private(set) var descriptionCompositions: [String: CompositionRecordSnapshot] = [:]
    public private(set) var groupMemberTotals: [String: Int] = [:]
    public private(set) var expandedGroups: Set<String> = []
    public private(set) var page = 0
    public private(set) var total = 0
    public private(set) var trashTotal = 0
    public private(set) var loading = false
    /// A change has scheduled a read (the 180 ms pause that coalesces typing) that has not begun.
    public private(set) var readScheduled = false
    /// Web `fetchInFlight > 0`: the answer to the present filters is awaited, from the moment a change schedules its
    /// read. The history strip, emptied by a search that found nothing, keeps its place while the next answer comes.
    public var awaitingRead: Bool { loading || readScheduled }
    public private(set) var mutating = false
    public private(set) var errorText: String?
    @ObservationIgnored private var mutationFailure: String?
    public private(set) var status = ""
    /// Web `lineage_generation` of listed works, by lineage node.
    public private(set) var generations: [String: Int] = [:]
    /// The generation projection from the same successful read as the current flat page.
    public private(set) var pageGenerations: [String: Int]?
    /// Web `copiedHistoryHash` / `statusHashCopied`: the copied hash says so for 1.2 s.
    public private(set) var copiedHash: String?
    public private(set) var graph: LineageGraph?
    public private(set) var lineageLoading = false
    public private(set) var lineageError: String?
    public var lineageDepth = 2
    public var lineagePathOnly = false
    public var lineageVertical = true
    public var lineageBrowsing = LineageBrowsingState()
    public var lineageDisplayGraph: LineageSnapshot? {
        lineageBrowsing.overviewOpen ? lineageOverviewGraph : lineageNormalGraph
    }
    /// Map selections remain available after returning to a collapsed normal view of the same tree.
    public var lineageSelectionGraph: LineageSnapshot? {
        guard let normal = lineageNormalGraph else { return lineageOverviewGraph }
        guard let overview = lineageOverviewGraph, overview.rootNodeID == normal.rootNodeID else { return normal }
        return overview.merging(normal)
    }
    @ObservationIgnored public var onMutation: (@MainActor () async -> Void)?
    @ObservationIgnored public var onPermanentlyDeleted: (@MainActor ([String]) async -> Void)?
    @ObservationIgnored private var database: InkuDatabase?
    @ObservationIgnored private let includeListSVG: Bool
    /// Told when works are deleted for good, to drop their thumbnails.
    @ObservationIgnored public var thumbnails: ArtworkThumbnails?
    /// The library reads the next page's thumbnails into memory once its own page is listed; the history strip,
    /// a LibraryModel of its own, does not.
    @ObservationIgnored public var prefetchesThumbnails = false
    /// Read for each listed page before it is shown (the app reads menu states and labels from the saved journals),
    /// so the cards appear with them in one update instead of being drawn again when they arrive.
    @ObservationIgnored public var pageCompanions: (@MainActor ([String]) async -> Void)?
    @ObservationIgnored private var prefetchTask: Task<Void, Never>?
    @ObservationIgnored private var refreshTask: Task<Void, Never>?
    @ObservationIgnored private var keepingPage = false
    /// Web `positioning`: the opening's read of the work's place is out. A page turn or a filter change supersedes it;
    /// a new page size or grouping waits for it.
    @ObservationIgnored private var positioning: UUID?
    @ObservationIgnored private var focusVisits = 0
    /// Web `lineageAnchorVisit`: the visit whose lineage began the grouped listing in this grouping and layout.
    @ObservationIgnored private var groupAnchorVisit = -1
    /// Web `lineageIncludeId`: the opened work whose lineage the thumbnail lineage view keeps until the filter changes.
    @ObservationIgnored private var lineageIncludeID: String?
    /// The lineage of `focusRequest`, once a grouped read found it (Web `focusRequest.rootId`).
    @ObservationIgnored private var focusLineageRootID: String?
    @ObservationIgnored private var timelinePlace: LibraryTimelinePlace?
    /// The library version `modelCounts` was read at.
    @ObservationIgnored private var modelCountsVersion: (generation: Int, dataVersion: Int)?
    @ObservationIgnored private var pendingLineageRefresh = false
    @ObservationIgnored private var refreshToken = UUID()
    @ObservationIgnored private var selectedAnnotationToken = UUID()
    @ObservationIgnored private var lineageToken = UUID()
    @ObservationIgnored private var lineageFocusID: String?
    @ObservationIgnored private var lineageReader: (any LineageReading)?
    @ObservationIgnored private var failedLineageRequest: LineageRetryRequest?
    private var lineageNormalGraph: LineageSnapshot?
    private var lineageOverviewGraph: LineageSnapshot?

    public init(lineageReader: (any LineageReading)? = nil, includeListSVG: Bool = true) {
        self.lineageReader = lineageReader
        self.includeListSVG = includeListSVG
    }

    public func connect(database: InkuDatabase) async {
        cancelScheduledRefresh()
        descriptionCache = nil
        self.database = database
        modelCountsVersion = nil
        if lineageReader == nil { lineageReader = DatabaseLineageReader(database: database) }
        await refresh()
    }

    /// Restore replaces this actor's SQLite contents, so every derived work snapshot is invalid.
    /// Keep the current filters and presentation preferences while reading the restored database.
    public func resetAfterRestore() async {
        cancelScheduledRefresh()
        descriptionCache = nil
        refreshTask = nil
        refreshToken = UUID()
        clearSelectedAnnotation()
        lineageToken = UUID()
        selectedIDs.removeAll()
        startOffset = 0
        positioning = nil
        focusRequest = nil
        focusLineageRootID = nil
        focusedVisit = -1
        groupAnchorVisit = -1
        lineageIncludeID = nil
        timelinePlace = nil
        modelCountsVersion = nil
        works.removeAll()
        seriesKeys.removeAll()
        seriesCounts.removeAll()
        pageGenerations = nil
        annotations.removeAll()
        svgSizes.removeAll()
        groups.removeAll()
        groupMembers.removeAll()
        descriptionCompositions.removeAll()
        groupMemberTotals.removeAll()
        expandedGroups.removeAll()
        total = 0
        trashTotal = 0
        loading = false
        errorText = nil
        status = ""
        graph = nil
        lineageFocusID = nil
        lineageNormalGraph = nil
        lineageOverviewGraph = nil
        lineageAnnotations.removeAll()
        lineageBrowsing = LineageBrowsingState()
        lineageLoading = false
        lineageError = nil
        failedLineageRequest = nil
        await refresh()
    }

    public var pageCount: Int { max(1, (total - startOffset + pageSize - 1) / pageSize) }
    /// What the pager prints: the shown page and the number of pages, counted from the newest. `page` and `pageCount`
    /// still count from the start.
    public var pagePosition: LibraryPagePosition {
        LibraryPagePosition(startOffset: startOffset, page: page, pageSize: pageSize, total: total)
    }
    public var shownFrom: Int { total == 0 ? 0 : startOffset + page * pageSize + 1 }
    public var shownTo: Int { min(total, startOffset + (page + 1) * pageSize) }
    /// ← newer and Latest: an earlier page, or newer works before the kept first work.
    public var hasNewer: Bool { page > 0 || startOffset > 0 }
    public var isGrouped: Bool { !continuous && grouping != .timeline }
    public var filter: LibraryQuery {
        LibraryQuery(text: query, trashed: isTrash, starred: starredOnly,
                     forRevision: revisionOnly, order: order, canvasSearch: canvasSearch, modelFilter: modelFilter?.filter)
    }

    /// Web `historyFiltered` with the search: a condition narrows the listing. The trash is a place, not a condition.
    public var conditioned: Bool {
        starredOnly || revisionOnly || modelFilter != nil || !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    /// Web `clearConditions`: every filter and the search, at once.
    public func clearConditions() {
        query = ""; starredOnly = false; revisionOnly = false; modelFilter = nil
    }

    /// Read the model filter's counts again when a work was saved, changed or removed since they were read (the Web asks
    /// each time its menu is about to open). A failed read keeps the counts the menu has; the listing is unaffected.
    public func loadModelCounts() async {
        guard let database else { return }
        do {
            let version = try await database.libraryVersion()
            if let counted = modelCountsVersion, counted == version, modelCounts != nil { return }
            let counts = try await database.libraryModelCounts()
            modelCountsVersion = version
            if modelCounts != counts { modelCounts = counts }
        } catch {}
    }

    /// Web: a new search, mark filter or trash view starts the timeline and the lineage list again at their first
    /// page, ends the opening's focus and forgets the lineage kept for it (`resetStart`, `lineageIncludeId`).
    private func changedFilter() {
        page = 0
        startOffset = 0
        positioning = nil
        if focusRequest != nil { focusRequest = nil }
        focusLineageRootID = nil
        lineageIncludeID = nil
        if timelinePlace != nil { timelinePlace?.page = 0; timelinePlace?.startOffset = 0 }
        selectedIDs.removeAll()
        scheduleRefresh(refreshLineage: false)
    }

    /// Display changes retain checked works. Web `setHistoryDisplayMode` / `selectHistoryManagerTab`: a lineage view
    /// starts again at its first group, or at the opened work's lineage while that focus stands, and the timeline
    /// keeps its own place (grid and list share it), as the Web manager's page is apart from the lineage list's.
    private func changedPresentation(wasGrouped: Bool) {
        // The series listing has one presentation.
        guard !continuous else { return }
        if isGrouped {
            if !wasGrouped { timelinePlace = LibraryTimelinePlace(page: page, startOffset: startOffset, pageSize: pageSize) }
            page = 0; startOffset = 0
            groupAnchorVisit = -1
        } else if wasGrouped {
            let place = timelinePlace
            timelinePlace = nil
            if let size = place?.pageSize, size != pageSize {
                keepingPage = true
                pageSize = size
                keepingPage = false
            }
            page = place?.page ?? 0
            startOffset = place?.startOffset ?? 0
        }
        focusedVisit = -1
        scheduleRefresh()
    }

    /// A read made now replaces the pending one, and its lineage reload with it, as before.
    private func cancelScheduledRefresh() {
        refreshTask?.cancel()
        pendingLineageRefresh = false
        if readScheduled { readScheduled = false }
    }

    /// A pending read that replaces another keeps its lineage reload, even if the newer request does not need one.
    private func scheduleRefresh(refreshLineage: Bool = true) {
        expandedGroups.removeAll()
        refreshToken = UUID()
        refreshTask?.cancel()
        pendingLineageRefresh = pendingLineageRefresh || refreshLineage
        if !readScheduled { readScheduled = true }
        refreshTask = Task { @MainActor [weak self] in
            // Coalesce typing; cancellation never changes a database operation.
            try? await Task.sleep(for: .milliseconds(180))
            guard !Task.isCancelled, let self else { return }
            let lineage = self.pendingLineageRefresh
            self.pendingLineageRefresh = false
            // `refresh` marks itself loading before it first waits, so the answer stays awaited throughout.
            self.readScheduled = false
            await self.refresh(refreshLineage: lineage)
        }
    }

    public func setPage(_ value: Int) async {
        cancelScheduledRefresh()
        positioning = nil
        // Web `setPage` ends the opening's focus; turning the lineage list's pages does not.
        if !isGrouped, focusRequest != nil { focusRequest = nil }
        // Web `setPage`: newer continues before the kept first work.
        if value < 0 { startOffset = max(0, startOffset + value * pageSize) }
        page = min(max(0, value), pageCount - 1)
        await refresh(refreshLineage: false)
    }

    /// Focus a work already loaded on this page without changing the page's position.
    func requestVisibleFocus(workID: String) {
        guard !isGrouped, works.contains(where: { $0.id == workID }) else { return }
        focusVisits += 1
        focusRequest = LibraryFocusRequest(workID: workID, visit: focusVisits)
    }

    /// Web `setLatestPage`: the newest works, wherever the pages began.
    public func setLatestPage() async {
        startOffset = 0
        await setPage(0)
    }

    /// Web `LibraryPageInput` `onJump` (Build 1266): go to the page a typed number names, counted from the newest as the
    /// pager prints it. A page before the start moves the start as ← newer would, from any page, in the timeline and in
    /// a lineage view alike; a number out of range lands on the first or the last page. Text that is not a number, or
    /// names the shown page, moves nothing and reads nothing. Returns whether it moved.
    @discardableResult
    public func goToTypedPage(_ text: String) async -> Bool {
        let position = pagePosition
        guard let target = LibraryPagePosition.typedPage(text, current: position.current, total: position.total) else {
            return false
        }
        await setPage(LibraryPagePosition.relativePage(target, startOffset: startOffset, pageSize: pageSize, total: total))
        return true
    }

    /// Web `setPageSize`: the grid measured another capacity, because the window or the preview column changed its
    /// width, or taller cards on the shown page no longer fit. The first work keeps its place and the works before it
    /// stay reachable with ← newer. When the works in hand already cover the new page (a smaller page, or a last page
    /// that fits), nothing is read and the lineage stays as it is; otherwise only the page is read. A lineage view
    /// pages by its own size.
    public func resizePageKeepingFirstWork(to value: Int) {
        let size = min(1000, max(1, value))
        guard size != pageSize, !isGrouped, !continuous else { return }
        let first = startOffset + page * pageSize
        keepingPage = true
        pageSize = size
        keepingPage = false
        page = min(page, first / size)
        startOffset = first - page * size
        page = max(0, min(page, pageCount - 1))
        // Web `positioning`: the opening's read follows with this size, from the work it opens at if it finds it.
        guard positioning == nil else { return }
        // A timeline listing holds no groups; a pending read after a view or filter change replaces the works anyway.
        let inHand = startOffset + page * size == first && !loading && groups.isEmpty
            && works.count >= min(size, total - first)
        guard inHand else { scheduleRefresh(refreshLineage: false); return }
        if works.count > size { works = Array(works.prefix(size)) }
        prefetchNextPage(token: refreshToken)
    }

    /// Web `openWith(…, anchorId)` and `openAt`: the library opens with the saved work shown in Create first on its
    /// page, under the present search, marks and order, and asks for its card to take the focus; a lineage view begins
    /// at its lineage. The trash view, a work the filter leaves out and no work leave the page where it was. The open
    /// reads the page again, as the Web does on every opening.
    public func open(at workID: String?) async {
        if continuous {
            let lineage = pendingLineageRefresh
            cancelScheduledRefresh()
            await refresh(refreshLineage: lineage)
            return
        }
        guard let workID, !isTrash, let database else { return }
        let token = UUID()
        positioning = token
        if focusRequest != nil { focusRequest = nil }
        let position: Int?
        do {
            position = try await database.libraryIndex(id: workID, query: filter)
        } catch {
            guard positioning == token else { return }
            positioning = nil
            errorText = error.localizedDescription
            return
        }
        guard positioning == token else { return }
        positioning = nil
        if let position {
            focusVisits += 1
            focusRequest = LibraryFocusRequest(workID: workID, visit: focusVisits)
            focusLineageRootID = nil
            if isGrouped {
                timelinePlace = LibraryTimelinePlace(page: 0, startOffset: position, pageSize: timelinePlace?.pageSize)
            } else {
                page = 0
                startOffset = position
            }
        }
        // This read replaces one a grouping change scheduled meanwhile, and keeps its lineage reload.
        let lineage = pendingLineageRefresh
        cancelScheduledRefresh()
        await refresh(refreshLineage: lineage)
    }

    /// The continuous listing's next series, read when the scroll nears the end. A read again or a change of the
    /// filters meanwhile wins: what this read brings is dropped.
    public func loadMore() async {
        guard continuous, !loading, !loadingMore, works.count < total, let database else { return }
        loadingMore = true
        defer { loadingMore = false }
        let token = refreshToken, offset = works.count
        do {
            let result = try await database.librarySeries(starred: starredOnly, limit: Self.continuousChunk, offset: offset)
            let items = result.series.map(\.item)
            guard refreshToken == token, works.count == offset, !Task.isCancelled else { return }
            let listed = try await database.lineageGenerations(nodeIDs: items.compactMap { $0.work.lineageNodeID })
            await pageCompanions?(items.map(\.id))
            guard refreshToken == token, works.count == offset, !Task.isCancelled else { return }
            for series in result.series { seriesKeys[series.item.id] = series.key; seriesCounts[series.item.id] = series.workCount }
            works += items.map(\.work)
            for item in items { annotations[item.id] = item.annotation; svgSizes[item.id] = item.svgBytes }
            generations.merge(listed) { $1 }
            total = result.total
            continuousLimit = max(continuousLimit, works.count)
        } catch {
            guard refreshToken == token else { return }
            errorText = error.localizedDescription
        }
    }

    /// Thumbnails of the page that ← older shows next, read while this one is looked at.
    private func prefetchNextPage(token: UUID) {
        guard prefetchesThumbnails, let thumbnails, let database, !isGrouped, !continuous else { return }
        let offset = startOffset + (page + 1) * pageSize
        guard offset < total else { return }
        let (query, size, shown) = (filter, pageSize, works)
        prefetchTask?.cancel()
        prefetchTask = Task { @MainActor [weak self] in
            guard let next = try? await database.libraryPage(query: query, limit: size, offset: offset, includeSVG: false),
                  !Task.isCancelled, self?.refreshToken == token else { return }
            await thumbnails.prefetch(next.items.map(\.work), keeping: shown)
        }
    }

    public func refresh(refreshLineage: Bool = true) async {
        guard let database else { return }
        LibraryPerformanceProbe.refreshStarted()
        defer { LibraryPerformanceProbe.refreshFinished() }
        let token = UUID()
        refreshToken = token
        let requestedFilter = filter
        let requestedGrouping = isGrouped
        let requestedSeries = continuous
        let requestedStarred = starredOnly
        let requestedMinimum = layout == .grid ? 2 : 1
        let requestedSize = requestedSeries ? continuousLimit : pageSize
        let requestedOffset = requestedSeries ? 0 : startOffset + page * pageSize
        pageGenerations = nil
        loading = true
        // An unchanged write still redraws every view that reads the error.
        if errorText != nil { errorText = nil }
        do {
            let count = try await database.trashCount()
            // The series listing has no model filter to count for.
            if !requestedSeries { await loadModelCounts() }
            if requestedGrouping, grouping == .description {
                let host = PipelineHost(database: database)
                let anchor = focusRequest.flatMap { $0.visit == groupAnchorVisit ? nil : $0 }
                let include = anchor?.workID ?? lineageIncludeID
                let version = try await database.libraryVersion()
                let key = DescriptionCacheKey(generation: version.generation, dataVersion: version.dataVersion,
                                              filter: requestedFilter, minimum: requestedMinimum, include: include)
                let cached: DescriptionCache
                if let existing = descriptionCache, existing.key == key {
                    cached = existing
                } else {
                    // A newer request or a cancel stops before the full read and again before core's grouping.
                    guard refreshToken == token, !Task.isCancelled else { return }
                    // One read transaction: a write between paged reads could repeat or skip a work.
                    let read = try await host.libraryDescriptionSnapshot(query: requestedFilter, includeSVG: includeListSVG)
                    guard refreshToken == token, !Task.isCancelled else { return }
                    let all = read.items, summaries = read.summaries
                    let snapshot = all
                    let rows = try await Task.detached {
                        let items: [ExactJSON] = snapshot.map { item in
                            let work = item.work
                            return .object([
                                "id": .string(work.id), "input": .string(work.input), "source_text": work.sourceText.map(ExactJSON.string) ?? .null,
                                "at": .number(String(work.at)), "starred": .bool(work.starred), "for_revision": .bool(item.annotation.forRevision),
                                "image_provenance": summaries[work.id]?.isImage == true ? .string(summaries[work.id]?.imageProvenance ?? "image") : .null
                            ])
                        }
                        let input: ExactJSON = .object(["action": .string("group"), "items": .array(items),
                            "min_items": .integer(requestedMinimum), "include_item_id": include.map(ExactJSON.string) ?? .null])
                        let result = try ExactJSON(data: InkuCore.descriptionGroups(input.data))
                        guard result["outcome"].string == "ok", let rows = result["groups"].array else { throw HostError("description_groups_failed") }
                        return rows
                    }.value
                    guard refreshToken == token, !Task.isCancelled else { return }
                    LibraryPerformanceProbe.descriptionGroupBuild()
                    let readKey = DescriptionCacheKey(generation: read.generation, dataVersion: read.dataVersion,
                                                      filter: requestedFilter, minimum: requestedMinimum, include: include)
                    cached = DescriptionCache(key: readKey, all: all, rows: rows,
                                              byID: Dictionary(all.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first }))
                    descriptionCache = cached
                }
                let all = cached.all, rows = cached.rows, byID = cached.byID
                var actualOffset = requestedOffset
                if let anchor, let position = rows.firstIndex(where: { $0["member_ids"].array?.contains(.string(anchor.workID)) == true }) {
                    actualOffset = position; startOffset = position; page = 0
                    groupAnchorVisit = anchor.visit; lineageIncludeID = anchor.workID
                }
                let pageRows = Array(rows.dropFirst(actualOffset).prefix(requestedSize))
                var groupedItems: [LibraryGroup] = []
                var members: [String: [LibraryItem]] = [:]
                for row in pageRows {
                    guard let key = row["key"].string, let id = row["anchor_id"].string, let representative = byID[id] else { throw HostError("description_groups_invalid") }
                    let found = (row["member_ids"].array ?? []).compactMap { $0.string.flatMap { byID[$0] } }
                    members[key] = found
                    groupedItems.append(LibraryGroup(rootNodeID: key, representative: representative,
                        itemCount: row["item_count"].number.flatMap(Int.init) ?? found.count,
                        starredCount: row["starred_count"].number.flatMap(Int.init) ?? 0,
                        revisionCount: row["for_revision_count"].number.flatMap(Int.init) ?? 0,
                        latestAt: row["latest_at"].number.flatMap(Int64.init) ?? 0))
                }
                let compositions = try await host.compositionRecords(works: members.values.flatMap { $0.map(\.work) })
                guard refreshToken == token, !Task.isCancelled else { return }
                await pageCompanions?(members.values.flatMap { $0.map(\.id) })
                guard refreshToken == token, !Task.isCancelled else { return }
                groups = groupedItems; total = rows.count; groupMembers = members
                descriptionCompositions = compositions
                groupMemberTotals = Dictionary(uniqueKeysWithValues: groupedItems.map { ($0.id, $0.itemCount) })
                works = groupedItems.map(\.representative.work)
                annotations = Dictionary(all.map { ($0.id, $0.annotation) }, uniquingKeysWith: { first, _ in first })
                svgSizes = Dictionary(all.map { ($0.id, $0.svgBytes) }, uniquingKeysWith: { first, _ in first })
            } else if requestedGrouping {
                // Web `fetchLineageGroups`: the opened work's lineage begins the first read of this grouping, and the
                // thumbnail view keeps that lineage while the filter stands (Server `anchor_id`, `include_id`).
                let anchor = focusRequest.flatMap { $0.visit == groupAnchorVisit ? nil : $0 }
                let result = try await database.libraryGroups(query: requestedFilter, limit: requestedSize,
                                                               offset: requestedOffset, minimumItemCount: requestedMinimum, includeSVG: includeListSVG,
                                                               includeWorkID: lineageIncludeID, anchorWorkID: anchor?.workID)
                guard refreshToken == token, !Task.isCancelled else { return }
                var opened = expandedGroups
                if layout != .grid, focusRequest != nil, let root = result.anchorRootNodeID ?? focusLineageRootID,
                   result.groups.contains(where: { $0.id == root }) { opened.insert(root) }
                let roots = layout == .grid ? result.groups.map(\.id) : result.groups.map(\.id).filter { opened.contains($0) }
                let includeSVG = includeListSVG
                let grouped = try await withThrowingTaskGroup(of: (String, LibraryPage, [String: Int]).self) { tasks in
                    var iterator = roots.makeIterator()
                    func submit(_ root: String) {
                        tasks.addTask {
                            let page = try await database.libraryPage(query: requestedFilter, limit: 100, offset: 0,
                                                                       rootNodeID: root, includeSVG: includeSVG)
                            let generations = try await database.lineageGenerations(nodeIDs: page.items.compactMap { $0.work.lineageNodeID })
                            return (root, page, generations)
                        }
                    }
                    for _ in 0..<min(8, roots.count) { if let root = iterator.next() { submit(root) } }
                    var results: [(String, LibraryPage, [String: Int])] = []
                    while let item = try await tasks.next() {
                        results.append(item)
                        if let root = iterator.next() { submit(root) }
                    }
                    return results
                }
                guard refreshToken == token, !Task.isCancelled else { return }
                var members: [String: [InkuPersistence.LibraryItem]] = [:]
                var totals: [String: Int] = [:]
                var listed: [String: Int] = [:]
                var annotations = Dictionary(uniqueKeysWithValues: result.groups.map { ($0.representative.id, $0.representative.annotation) })
                var sizes = Dictionary(uniqueKeysWithValues: result.groups.map { ($0.representative.id, $0.representative.svgBytes) })
                for (root, page, generations) in grouped {
                    members[root] = page.items.sorted {
                        if $0.work.lineageNodeID == root { return $1.work.lineageNodeID != root }
                        if $1.work.lineageNodeID == root { return false }
                        let lhs = $0.work.lineageNodeID.flatMap { generations[$0] } ?? 0
                        let rhs = $1.work.lineageNodeID.flatMap { generations[$0] } ?? 0
                        return (lhs, $0.work.at, $0.id) < (rhs, $1.work.at, $1.id)
                    }
                    totals[root] = page.total
                    listed.merge(generations) { $1 }
                    for item in page.items { annotations[item.id] = item.annotation; sizes[item.id] = item.svgBytes }
                }
                let ids = result.groups.flatMap { members[$0.id]?.map(\.id) ?? [$0.representative.id] }
                await pageCompanions?(ids)
                guard refreshToken == token, !Task.isCancelled else { return }
                if let anchor {
                    groupAnchorVisit = anchor.visit
                    lineageIncludeID = anchor.workID
                    if let root = result.anchorRootNodeID {
                        startOffset = result.offset; page = 0
                        focusLineageRootID = root
                    }
                }
                // Web: the list view opens the opened work's lineage while that focus stands.
                expandedGroups = opened
                groups = result.groups; total = result.total
                works = result.groups.map(\.representative.work)
                groupMembers = members; groupMemberTotals = totals
                self.annotations = annotations; svgSizes = sizes
                generations.merge(listed) { $1 }
            } else {
                let items: [InkuPersistence.LibraryItem], listedTotal: Int
                var series: [LibrarySeries] = []
                if requestedSeries {
                    let result = try await database.librarySeries(starred: requestedStarred, limit: requestedSize)
                    series = result.series; items = series.map(\.item); listedTotal = result.total
                } else {
                    let result = try await database.libraryPage(query: requestedFilter, limit: requestedSize,
                                                                 offset: requestedOffset, includeSVG: includeListSVG)
                    items = result.items; listedTotal = result.total
                }
                guard refreshToken == token, !Task.isCancelled else { return }
                let listed = try await database.lineageGenerations(nodeIDs: items.compactMap { $0.work.lineageNodeID })
                guard refreshToken == token, !Task.isCancelled else { return }
                await pageCompanions?(items.map(\.id))
                guard refreshToken == token, !Task.isCancelled else { return }
                groups = []; total = listedTotal
                groupMembers = [:]; groupMemberTotals = [:]
                seriesKeys = Dictionary(uniqueKeysWithValues: series.map { ($0.item.id, $0.key) })
                seriesCounts = Dictionary(uniqueKeysWithValues: series.map { ($0.item.id, $0.workCount) })
                works = items.map(\.work)
                annotations = Dictionary(uniqueKeysWithValues: items.map { ($0.id, $0.annotation) })
                svgSizes = Dictionary(uniqueKeysWithValues: items.map { ($0.id, $0.svgBytes) })
                generations.merge(listed) { $1 }
                pageGenerations = listed
            }
            trashTotal = count
            loading = false
            if requestedSeries {
                if refreshLineage, lineageFocusID != nil { await reloadLineage() }
                return
            }
            // Deletions can leave the kept first work past the end; the pages then begin at the newest again.
            if startOffset > 0, startOffset >= total { startOffset = 0; page = 0; await refresh(refreshLineage: refreshLineage); return }
            if page >= pageCount { page = pageCount - 1; await refresh(refreshLineage: refreshLineage); return }
            if !requestedGrouping { prefetchNextPage(token: token) }
            if refreshLineage, lineageFocusID != nil { await reloadLineage() }
        } catch {
            guard refreshToken == token, !Task.isCancelled else { return }
            loading = false; errorText = error.localizedDescription
        }
    }

    /// List snapshots omit SVG. Only an explicit work action reads the complete saved record.
    public func fullWork(id: String) async throws -> SavedWork {
        guard let database, let work = try await database.work(id: id) else {
            throw PersistenceError.invalidRecord("work no longer exists")
        }
        return work
    }

    public func loadedAnnotation(for id: String) -> LibraryAnnotation? {
        if selectedAnnotationID == id { return selectedAnnotation }
        return annotations[id]
    }

    public func annotation(for id: String) -> LibraryAnnotation {
        loadedAnnotation(for: id) ?? LibraryAnnotation()
    }

    public func isAnnotationLoading(for id: String) -> Bool {
        selectedAnnotationID == id && selectedAnnotationLoading
    }

    public func clearSelectedAnnotation() {
        selectedAnnotationToken = UUID()
        selectedAnnotationID = nil
        selectedAnnotation = nil
        selectedAnnotationLoading = false
    }

    public func loadSelectedAnnotation(workID: String?) async {
        clearSelectedAnnotation()
        guard let workID else { return }
        selectedAnnotationID = workID
        selectedAnnotation = annotations[workID]
        guard let database else { return }
        let token = UUID()
        selectedAnnotationToken = token
        selectedAnnotationLoading = true
        defer {
            if selectedAnnotationToken == token { selectedAnnotationLoading = false }
        }
        do {
            let value = try await database.libraryAnnotation(id: workID)
            guard selectedAnnotationToken == token, selectedAnnotationID == workID, !Task.isCancelled else { return }
            selectedAnnotation = value
        } catch {
            guard selectedAnnotationToken == token, selectedAnnotationID == workID, !Task.isCancelled else { return }
            selectedAnnotation = nil
            errorText = error.localizedDescription
        }
    }

    private func rememberAnnotation(_ value: LibraryAnnotation, id: String) {
        annotations[id] = value
        if lineageAnnotations[id] != nil { lineageAnnotations[id] = value }
        if selectedAnnotationID == id {
            selectedAnnotationToken = UUID()
            selectedAnnotationLoading = false
            selectedAnnotation = value
        }
    }

    public func toggleSelection(_ id: String) {
        if selectedIDs.contains(id) { selectedIDs.remove(id) } else { selectedIDs.insert(id) }
    }

    public func selectVisible() {
        let visible = isGrouped
            ? groups.flatMap { groupMembers[$0.id]?.map(\.id) ?? [$0.representative.id] }
            : works.map(\.id)
        selectedIDs.formUnion(visible)
    }

    /// The selection for the export screen, without SVG and Score (exporting reads each work in full).
    public func selectedWorks() async throws -> [SavedWork] {
        guard let database else { return [] }
        let result = try await database.exportCandidates(ids: selectedIDs.sorted())
        return result.sorted { ($0.at, $0.id) < ($1.at, $1.id) }
    }

    public func toggleStar(_ work: SavedWork) async {
        await mutate(ids: [work.id]) { try await $0.setStarred(ids: [work.id], starred: !work.starred); return "スターを更新しました" }
    }

    /// What saving a title answered (Web `saveTitle`): the stored title, or why it was not kept.
    public enum TitleSave: Equatable, Sendable {
        case saved(String?)
        case refused(WorkTitleFailure)
        case failed
    }

    /// Writes one work's title through the core's `work_title` rule; empty clears it. The library, the shown work
    /// and the lineage groups are reloaded, as for any other mark.
    public func saveTitle(id: String, title: String) async -> TitleSave {
        guard let database else { return .failed }
        do {
            let result = try await database.setTitle(id: id, title: title)
            guard result.found else { return .failed }
            await refresh(); await onMutation?()
            workMutationRevisions[id, default: 0] &+= 1
            return .saved(result.title)
        } catch PersistenceError.workTitle(let failure) {
            return .refused(failure)
        } catch { return .failed }
    }

    public func toggleRevision(_ work: SavedWork) async {
        await toggleAnnotation(work, mark: .revision, status: "推敲の印を更新しました")
    }

    private func toggleAnnotation(_ work: SavedWork, mark: LibraryAnnotationMark, status: String) async {
        await mutate(ids: [work.id]) { database in
            let value = try await database.toggleAnnotation(id: work.id, mark: mark)
            self.rememberAnnotation(value, id: work.id)
            return status
        }
    }

    public func saveNote(id: String, note: String) async {
        await mutate(ids: [id]) { database in
            try await database.setAnnotation(id: id, note: note)
            let value = try await database.libraryAnnotation(id: id)
            self.rememberAnnotation(value, id: id)
            return "コメントを保存しました"
        }
    }

    public func trash(ids: [String]? = nil) async {
        let ids = ids ?? selectedIDs.sorted()
        if await mutate(ids: ids, { let count = try await $0.setTrashed(ids: ids, trashed: true); return "\(count) 件をごみ箱へ移しました" }) {
            selectedIDs.subtract(ids)
        }
    }

    public func restore(ids: [String]? = nil) async {
        let ids = ids ?? selectedIDs.sorted()
        if await mutate(ids: ids, { let count = try await $0.setTrashed(ids: ids, trashed: false); return "\(count) 件を戻しました" }) {
            selectedIDs.subtract(ids)
        }
    }

    public func restoreAllTrashed() async {
        await mutate { let count = try await $0.restoreAllTrashed(); return "\(count) 件を戻しました" }
    }

    public func permanentlyDelete(ids: [String]? = nil) async {
        let ids = ids ?? selectedIDs.sorted()
        var deleted: [String] = []
        if await mutate(ids: ids, { deleted = try await $0.permanentlyDeleteReturningIDs(ids: ids); return "\(deleted.count) 件を完全に削除しました" }) {
            await onPermanentlyDeleted?(deleted)
            selectedIDs.subtract(ids)
            await thumbnails?.pruneOrphans()
        }
    }

    public func emptyTrash() async {
        var deleted: [String] = []
        if await mutate({ deleted = try await $0.emptyTrashReturningIDs(); return "\(deleted.count) 件を完全に削除しました" }) {
            await onPermanentlyDeleted?(deleted)
            selectedIDs.removeAll()
            await thumbnails?.pruneOrphans()
        }
    }

    /// Why `operation` could not change the saved works, nil when it did. The caller says it, so it leaves `errorText`.
    func failure(of operation: (LibraryModel) async -> Void) async -> String? {
        mutationFailure = nil
        await operation(self)
        guard let reason = mutationFailure else { return nil }
        mutationFailure = nil
        if errorText == reason { errorText = nil }
        return reason
    }

    @discardableResult
    private func mutate(ids: [String]? = nil, _ operation: (InkuDatabase) async throws -> String) async -> Bool {
        guard let database, !mutating else { return false }
        mutating = true; errorText = nil
        defer { mutating = false }
        do {
            status = try await operation(database)
            await refresh(); await onMutation?()
            if let ids { for id in ids { workMutationRevisions[id, default: 0] &+= 1 } }
            else { allWorksMutationRevision &+= 1 }
            return true
        }
        catch { errorText = error.localizedDescription; mutationFailure = errorText; return false }
    }

    public func toggleGroup(_ root: String) async {
        if expandedGroups.contains(root) { expandedGroups.remove(root) }
        else { expandedGroups.insert(root); await loadGroup(root: root, append: false) }
    }

    public func loadGroup(root: String, append: Bool) async {
        guard let database else { return }
        let token = refreshToken
        let offset = append ? (groupMembers[root]?.count ?? 0) : 0
        do {
            let result = try await database.libraryPage(query: filter, limit: 100, offset: offset, rootNodeID: root, includeSVG: includeListSVG)
            guard token == refreshToken, !Task.isCancelled else { return }
            let existing = append ? (groupMembers[root] ?? []) : []
            let members = existing + result.items
            let generations = try await database.lineageGenerations(nodeIDs: members.compactMap { $0.work.lineageNodeID })
            guard token == refreshToken, !Task.isCancelled else { return }
            groupMembers[root] = members.sorted {
                if $0.work.lineageNodeID == root { return $1.work.lineageNodeID != root }
                if $1.work.lineageNodeID == root { return false }
                let lhs = $0.work.lineageNodeID.flatMap { generations[$0] } ?? 0
                let rhs = $1.work.lineageNodeID.flatMap { generations[$0] } ?? 0
                return (lhs, $0.work.at, $0.id) < (rhs, $1.work.at, $1.id)
            }
            groupMemberTotals[root] = result.total
            self.generations.merge(generations) { $1 }
            for item in result.items {
                annotations[item.id] = item.annotation
                svgSizes[item.id] = item.svgBytes
            }
        } catch { if token == refreshToken, !Task.isCancelled { errorText = error.localizedDescription } }
    }

    public func selectGroup(_ root: String) async {
        guard let database else { return }
        let token = refreshToken
        let requestedFilter = filter
        do {
            var offset = 0
            var ids: Set<String> = []
            repeat {
                let result = try await database.libraryPage(query: requestedFilter, limit: 1000, offset: offset, rootNodeID: root, includeSVG: false)
                guard token == refreshToken, !Task.isCancelled else { return }
                ids.formUnion(result.items.map(\.id))
                offset += result.items.count
                if result.items.isEmpty || offset >= result.total { break }
            } while true
            selectedIDs.formUnion(ids)
        } catch { if token == refreshToken, !Task.isCancelled { errorText = error.localizedDescription } }
    }

    public func loadLineage(work: SavedWork) async {
        guard let id = work.lineageNodeID else {
            lineageToken = UUID(); graph = nil; lineageFocusID = nil
            lineageNormalGraph = nil; lineageOverviewGraph = nil; lineageBrowsing = LineageBrowsingState()
            lineageLoading = false; lineageError = nil; failedLineageRequest = nil
            refreshLineageAnnotations()
            return
        }
        await loadLineage(nodeID: id)
    }

    public func loadLineage(nodeID: String) async {
        let request = LineageGraphRequest(nodeID: nodeID, depth: lineageDepth, pathOnly: lineagePathOnly,
            expandedNodeIDs: lineageBrowsing.expandedNodeIDs.sorted())
        await loadLineage(request: request)
    }

    private func loadLineage(request: LineageGraphRequest, retrying: Bool = false) async {
        guard let lineageReader else { return }
        LibraryPerformanceProbe.lineageRead()
        let token = UUID()
        lineageToken = token; lineageFocusID = request.nodeID
        lineageLoading = true
        if !retrying { lineageError = nil; failedLineageRequest = nil }
        do {
            let result = try await lineageReader.read(focusNodeID: request.nodeID, depth: request.depth, pathOnly: request.pathOnly)
            guard lineageToken == token, !Task.isCancelled else { return }
            guard let result else {
                graph = nil
                lineageNormalGraph = nil; lineageOverviewGraph = nil; lineageBrowsing = LineageBrowsingState()
                lineageLoading = false; lineageError = nil; failedLineageRequest = nil
                refreshLineageAnnotations()
                return
            }
            var snapshot = LineageSnapshot(result)
            // Refresh expanded branches from SQLite, without retaining stale work or mark values.
            if !request.pathOnly {
                for id in request.expandedNodeIDs {
                    guard let item = snapshot.nodes.first(where: { $0.id == id }),
                          item.childCount > snapshot.edges.filter({ $0.parentNodeID == id }).count else { continue }
                    let branch = try await lineageReader.readBranch(nodeID: id)
                    guard lineageToken == token, !Task.isCancelled else { return }
                    if let branch {
                        snapshot = snapshot.merging(branch)
                    }
                }
            }
            guard lineageToken == token, !Task.isCancelled else { return }
            graph = result
            if retrying { lineageBrowsing.expandedNodeIDs = Set(request.expandedNodeIDs) }
            lineageNormalGraph = snapshot; lineageBrowsing.reconcile(snapshot)
            if request.pathOnly { lineageBrowsing.closeOverview() }
            refreshLineageAnnotations()
            lineageLoading = false; lineageError = nil; failedLineageRequest = nil
            if lineageBrowsing.overviewOpen { await loadLineageOverview() }
        } catch {
            guard lineageToken == token, !Task.isCancelled else { return }
            failedLineageRequest = .graph(request)
            lineageLoading = false; lineageError = error.localizedDescription
        }
    }

    public func loadLineageOverview() async {
        guard let id = lineageFocusID else { return }
        await loadLineageOverview(nodeID: id)
    }

    private func loadLineageOverview(nodeID: String, retrying: Bool = false) async {
        guard let lineageReader else { return }
        let token = UUID()
        lineageToken = token; lineageFocusID = nodeID
        lineageLoading = true
        if !retrying { lineageError = nil; failedLineageRequest = nil }
        do {
            let result = try await lineageReader.readOverview(focusNodeID: nodeID)
            guard lineageToken == token, lineageFocusID == nodeID, !Task.isCancelled else { return }
            if let result {
                let snapshot = LineageSnapshot(result, focusNodeID: nodeID)
                lineageOverviewGraph = snapshot; lineageBrowsing.openOverview()
                refreshLineageAnnotations()
            }
            lineageLoading = false; lineageError = nil; failedLineageRequest = nil
        } catch {
            guard lineageToken == token, lineageFocusID == nodeID, !Task.isCancelled else { return }
            failedLineageRequest = .overview(nodeID: nodeID)
            lineageLoading = false; lineageError = error.localizedDescription
        }
    }

    public func reloadLineage() async {
        if let id = lineageFocusID { await loadLineage(nodeID: id) }
    }

    public func retryLineage() async {
        guard !lineageLoading else { return }
        guard let request = failedLineageRequest else { await reloadLineage(); return }
        switch request {
        case .graph(let request):
            lineageDepth = request.depth; lineagePathOnly = request.pathOnly
            await loadLineage(request: request, retrying: true)
        case .overview(let nodeID):
            await loadLineageOverview(nodeID: nodeID, retrying: true)
        case .branch(let nodeID, let snapshot):
            await loadLineageBranch(nodeID: nodeID, snapshot: snapshot, retrying: true)
        }
    }

    public func closeLineageOverview() { lineageBrowsing.closeOverview() }

    public func toggleLineageBranch(_ nodeID: String) async {
        guard let snapshot = lineageNormalGraph,
              !lineageLoading, !lineageBrowsing.overviewOpen, !snapshot.pathOnly,
              let item = snapshot.nodes.first(where: { $0.id == nodeID }), item.childCount > 0 else { return }
        if lineageBrowsing.expandedNodeIDs.contains(nodeID) {
            lineageBrowsing.expandedNodeIDs.remove(nodeID)
            return
        }
        if item.childCount > snapshot.edges.filter({ $0.parentNodeID == nodeID }).count {
            await loadLineageBranch(nodeID: nodeID, snapshot: snapshot)
            return
        }
        lineageBrowsing.expandedNodeIDs.insert(nodeID)
    }

    private func loadLineageBranch(nodeID: String, snapshot: LineageSnapshot, retrying: Bool = false) async {
        guard let lineageReader, lineageFocusID == snapshot.focusNodeID else { return }
        let token = UUID()
        lineageToken = token; lineageLoading = true
        if !retrying { lineageError = nil; failedLineageRequest = nil }
        do {
            let branch = try await lineageReader.readBranch(nodeID: nodeID)
            guard lineageToken == token, lineageFocusID == snapshot.focusNodeID, !Task.isCancelled else { return }
            if let branch {
                let merged = snapshot.merging(branch)
                lineageNormalGraph = merged; refreshLineageAnnotations()
                lineageBrowsing.expandedNodeIDs.insert(nodeID)
            }
            lineageLoading = false; lineageError = nil; failedLineageRequest = nil
        } catch {
            guard lineageToken == token, lineageFocusID == snapshot.focusNodeID, !Task.isCancelled else { return }
            failedLineageRequest = .branch(nodeID: nodeID, snapshot: snapshot)
            lineageLoading = false; lineageError = error.localizedDescription
        }
    }

    /// From the snapshots as read; the normal view's read wins over an older overview of the same work.
    private func refreshLineageAnnotations() {
        var values: [String: LibraryAnnotation] = [:]
        for snapshot in [lineageOverviewGraph, lineageNormalGraph].compactMap({ $0 }) {
            for item in snapshot.nodes { if let work = item.work { values[work.id] = item.annotation } }
        }
        if values != lineageAnnotations { lineageAnnotations = values }
    }

    /// What the lineage shows for one of its works.
    public func lineageAnnotation(for id: String) -> LibraryAnnotation {
        lineageAnnotations[id] ?? annotation(for: id)
    }

    public func copyHash(_ hash: String?) {
        guard let hash, !hash.isEmpty else { return }
        InkuPasteboard.copy(text: SavedWorkFacts.hashDigest(hash))
        // Web says "Copied" only on the button or its tooltip, never in the status line (HistoryManager.svelte, LineagePanel.svelte).
        copiedHash = hash
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(1200))
            if self?.copiedHash == hash { self?.copiedHash = nil }
        }
    }
}
