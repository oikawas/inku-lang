import Foundation
import InkuHost
import InkuPersistence
import Observation

/// The iPhone's refinement of one work of a series. The app owns it, so it goes on when its screen closes: each option
/// is saved as soon as it is drawn and stays when a later one fails or the run is stopped.
@MainActor @Observable
final class PhoneSeriesRun: StoppableRun {
    enum Refinement: Sendable { case color, touch }

    /// The card of an option that is not a saved work yet.
    struct Lane: Identifiable, Equatable {
        enum State: Equatable { case waiting, drawing, saved, failed(String) }
        let id = UUID()
        /// What it changes, as a derivation kind.
        let kind: String
        var state = State.waiting
        /// The work it is being saved as; the saved work's own card takes its place.
        var workID: String?
    }

    /// One option: what it changes and how it is drawn, given the run's token.
    struct Job {
        let kind: String
        let draw: @MainActor (UUID) async throws -> PreparedCandidate
    }

    enum Notice: Equatable {
        /// Nothing of this kind can be changed; everything there is has been drawn; or why the run ended early.
        case nothing(Refinement), allDrawn, stopped, stoppedInBackground, failed(String)
    }

    private(set) var seriesKey: String?
    private(set) var parentID: String?
    private(set) var lanes: [Lane] = []
    private(set) var notice: Notice?
    private(set) var running = false
    /// How many of `total` options have ended, for a progress line. `total` is the number asked for until it is known.
    private(set) var done = 0
    private(set) var total = 0
    /// Goes up with every work saved, across runs.
    private(set) var savedCount = 0
    @ObservationIgnored private var stopping = false
    @ObservationIgnored private var completionWaiters: [CheckedContinuation<Void, Never>] = []

    static let count = 3

    var isStoppableRunActive: Bool { running }

    /// Draws the next options of `workID` and returns when they have ended.
    func start(_ refinement: Refinement, workID: String, series: String, app: AppModel) async {
        await run(workID: workID, series: series, kind: refinement == .color ? "catalog_change" : "tool_change",
                  status: refinement == .color ? "配色の候補を用意中" : "てざわりの候補を用意中", app: app) {
            let work = try await app.library.fullWork(id: workID)
            try await app.validateSavedAdjustmentParent(work)
            let edges = try await app.auxiliaryDatabase().seriesEdges(key: series)
            switch refinement {
            case .color: return try await Self.colorJobs(work, series: series, edges: edges, app: app)
            case .touch: return try await Self.touchJobs(work, edges: edges, app: app)
            }
        }
    }

    /// The options to draw, and what to say when there are fewer than asked for.
    typealias Plan = (jobs: [Job], shortage: Notice?)

    /// `kind` labels the cards until `plan` has named the options.
    func run(workID: String, series: String, kind: String, status: String, app: AppModel,
             plan: @escaping @MainActor () async throws -> Plan) async {
        guard !running, !app.phoneProgressIsActive else { return }
        app.clearPhoneDrawFailure()
        seriesKey = series; parentID = workID; notice = nil
        lanes = (0..<Self.count).map { _ in Lane(kind: kind) }
        done = 0; total = Self.count
        running = true; stopping = false
        app.runStops.track(self)
        var outcome: Notice?
        let ended = await app.performComparison(status: status, restoreDisplayStatus: true) { token in
            let jobs: [Job]
            do { (jobs, outcome) = try await plan() }
            catch {
                try Task.checkCancellation()
                outcome = .failed(app.failureMessage(error))
                return
            }
            try Task.checkCancellation()
            self.lanes = jobs.map { Lane(kind: $0.kind) }
            self.total = jobs.count
            // One at a time: the host draws one picture at a time, and the first must not wait for the others.
            try await RefinementFanout.run(count: jobs.count, limit: 1, onStart: { self.lanes[$0].state = .drawing }) { index in
                do { try await self.drawAndSave(jobs[index], at: index, token: token, app: app) }
                catch {
                    try Task.checkCancellation()
                    self.lanes[index].state = .failed(app.failureMessage(error))
                }
                self.done += 1
            }
        }
        // Every failure of an option is on its card, so an unfinished operation is a stopped one.
        if ended { notice = outcome }
        else if app.phoneBackgroundStopped { notice = .stoppedInBackground; app.clearPhoneDrawFailure() }
        else { notice = .stopped }
        lanes.removeAll { if case .failed = $0.state { false } else { true } }
        running = false; stopping = false
        let waiters = completionWaiters; completionWaiters = []
        waiters.forEach { $0.resume() }
    }

    private func drawAndSave(_ job: Job, at index: Int, token: UUID, app: AppModel) async throws {
        let candidate = try await job.draw(token)
        do {
            try Task.checkCancellation()
            lanes[index].workID = candidate.work.id
            _ = try await app.saveComparisonCandidate(executionID: candidate.executionID, token: token)
            lanes[index].state = .saved
            savedCount += 1
        } catch {
            lanes[index].workID = nil
            app.discardUnsavedExecutions([candidate.executionID])
            throw error
        }
    }

    func stop(app: AppModel) async {
        guard running, !stopping else { return }
        stopping = true
        await app.cancel()
        if running { await withCheckedContinuation { completionWaiters.append($0) } }
    }

    func dismissNotice() { notice = nil }
    func dismissLane(_ id: Lane.ID) { if !running { lanes.removeAll { $0.id == id } } }

    // MARK: Color

    private static func colorJobs(_ work: SavedWork, series: String, edges: [LineageEdge], app: AppModel) async throws -> Plan {
        let works = try await app.auxiliaryDatabase().seriesWorks(key: series).map(\.item.work)
        let metadata = try edges.map { ($0, try ExactJSON(data: Data($0.metadataJSON.utf8))) }
        let usedCatalogs = Set(works.compactMap { $0.renderColorCatalogID ?? $0.catalogID }
            + metadata.filter { $0.0.derivationKind == "catalog_change" }.compactMap { $0.1["catalog_id_to"].string })
        let usedArrangements = Set(metadata.filter {
            $0.0.derivationKind == "color_arrangement_change" && $0.0.parentNodeID == work.lineageNodeID
        }.compactMap { $0.1["color_arrangement_index"].number ?? $0.1["color_arrangement_index"].string })

        let pick = try PhoneColorPick(work: work)
        var options: [(group: Int, look: PhoneColorPick.Look, job: Job)] = []
        for catalog in app.catalogs where !usedCatalogs.contains(catalog.id) {
            let look = try pick.look(map: try app.catalogColorMap(id: catalog.id), catalogID: catalog.id)
            options.append((0, look, Job(kind: "catalog_change") { token in
                try await app.previewCatalogCandidate(work: work, catalogID: catalog.id, token: token)
            }))
        }
        for plan in try await arrangements(work, used: usedArrangements, app: app) {
            let look = try pick.look(map: try plan.colorMap(), catalogID: work.renderColorCatalogID ?? work.catalogID ?? "default")
            options.append((1, look, Job(kind: "color_arrangement_change") { token in
                try await app.prepareSavedScoreVariant(plan, token: token)
            }))
        }
        let taken = works.compactMap { other -> PhoneColorPick.Look? in
            guard let map = other.renderColorMap, let catalog = other.renderColorCatalogID ?? other.catalogID else { return nil }
            return try? pick.look(map: Data(map.utf8), catalogID: catalog)
        }
        let chosen = PhoneColorPick.choose(options.map(\.look), groups: options.map(\.group), taken: taken, count: count)
        let tried = !usedArrangements.isEmpty || usedCatalogs.count > 1
        return (chosen.map { options[$0].job }, chosen.count < count ? (chosen.isEmpty && !tried ? .nothing(.color) : .allDrawn) : nil)
    }

    /// The next page's worth of arrangements this work's children have not used; none for a work that has no colors
    /// to arrange (an old one).
    private static func arrangements(_ work: SavedWork, used: Set<String>, app: AppModel) async throws -> [SavedScoreVariantPlan] {
        var found: [SavedScoreVariantPlan] = []
        var cursor: SavedVariantOrdinal? = 0
        do {
            while let next = cursor, found.count < 8 {
                try Task.checkCancellation()
                let page = try await app.colorArrangementPage(work: work, cursor: next)
                found += page.plans.filter { plan in plan.index.map { !used.contains($0.rawValue) } ?? false }
                cursor = page.nextCursor
            }
        } catch is SavedVariantRefusal { return [] }
        return Array(found.prefix(8))
    }

    // MARK: Touch

    private static func touchJobs(_ work: SavedWork, edges: [LineageEdge], app: AppModel) async throws -> Plan {
        // A child counts when it gave the whole work one tool.
        let used = Set(try edges.filter { $0.derivationKind == "tool_change" && $0.parentNodeID == work.lineageNodeID }.compactMap {
            let tools = Set((try ExactJSON(data: Data($0.metadataJSON.utf8))["tools"].object ?? [:]).values.compactMap(\.string))
            return tools.count == 1 ? tools.first : nil
        })
        let plans = try await app.makeUniformToolPlans(work: work, excluding: used, count: count)
        return (plans.map { plan in Job(kind: "tool_change") { try await app.prepareToolVariant(plan, token: $0) } },
                plans.count < count ? (plans.isEmpty && used.isEmpty ? .nothing(.touch) : .allDrawn) : nil)
    }
}
