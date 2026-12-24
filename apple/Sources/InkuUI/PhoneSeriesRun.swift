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
        /// The tool, the model or the form it is drawn with.
        var detail: String?
        var state = State.waiting
        /// The work it is being saved as; the saved work's own card takes its place.
        var workID: String?
    }

    /// One option: what it changes and how it is drawn, given the run's token.
    struct Job {
        let kind: String
        var detail: String? = nil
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
    /// The description edit under way: it runs its own operation and is stopped through its owner.
    @ObservationIgnored private var wordEdit: WorkEditModel?
    @ObservationIgnored private var completionWaiters: [CheckedContinuation<Void, Never>] = []

    static let count = 3

    var isStoppableRunActive: Bool { running }

    /// Draws the next options of `workID` and returns when they have ended.
    func start(_ refinement: Refinement, workID: String, series: String, app: AppModel) async {
        await run(workID: workID, series: series, kind: refinement == .color ? "catalog_change" : "tool_change",
                  status: refinement == .color ? "配色の候補を用意中" : "てざわりの候補を用意中", app: app) { _ in
            let work = try await app.library.fullWork(id: workID)
            try await app.validateSavedAdjustmentParent(work)
            let edges = try await app.auxiliaryDatabase().seriesEdges(key: series)
            switch refinement {
            case .color: return try await Self.colorJobs(work, series: series, edges: edges, app: app)
            case .touch: return try await Self.touchJobs(work, edges: edges, app: app)
            }
        }
    }

    /// Reads the description again with each picked model.
    func start(models comparison: ComparisonModel, series: String, app: AppModel) async {
        guard comparison.canGenerate, let work = comparison.original else { return }
        let references = comparison.modelReferences
        await run(workID: work.id, series: series, kind: "model_comparison", status: "比較候補を生成中", app: app,
                  count: references.count, limit: app.display.preferences.refinementFanoutLimit) { _ in
            try await app.validateSavedAdjustmentParent(work)
            let requests = try await comparison.modelRequests(references, work: work, wild: work.renderWild ?? false, app: app)
            return (zip(references, requests).map { reference, request in
                Job(kind: "model_comparison", detail: app.modelDisplayName(reference)) { try await app.generateCandidate(request: request, token: $0) }
            }, nil)
        }
    }

    /// Composes the description again `count` times with the chosen form, law or thesis.
    func start(composition form: CompositionFormModel, count: Int, series: String, app: AppModel) async {
        guard form.canGenerate, form.allows(count), app.refinementModelAvailable(form.modelReference), let work = form.original else { return }
        let kind = CompositionForm.derivationKind, language = app.display.preferences.language
        await run(workID: work.id, series: series, kind: kind, status: "候補を生成中", app: app,
                  count: count, limit: app.display.preferences.refinementFanoutLimit) { token in
            try await app.validateSavedAdjustmentParent(work)
            let (requests, labels) = try await form.candidateRequests(count: count, work: work, app: app, token: token)
            return (zip(requests, labels).map { request, label in
                let detail = switch form.change {
                case .form: CompositionNames.formName(form.selectedForm, language: language)
                case .mainLaw: CompositionNames.lawName(form.selectedMainLaw, language: language)
                case .authorThesis: form.authorThesis
                case .proposedTheses: label
                }
                return Job(kind: kind, detail: detail) { try await app.generateCandidate(request: request, token: $0) }
            }, nil)
        }
    }

    /// Draws the edited description. The edit saves its own work, and what it could not fill waits for the author in
    /// the review; so it does not start while another review waits.
    func start(words edit: WorkEditModel, series: String, app: AppModel) async {
        guard edit.canDraw, app.refinementModelAvailable(edit.modelReference), !app.phoneNeedsReview,
              begin(workID: edit.work.id, series: series, kind: "description_edit", count: 1, app: app) else { return }
        lanes[0].state = .drawing
        wordEdit = edit
        await edit.draw(app: app)
        wordEdit = nil
        if let work = edit.result {
            lanes[0].workID = work.id; lanes[0].state = .saved
            savedCount += 1
        } else if let reason = edit.errorText {
            lanes[0].state = .failed(app.phoneDrawingFailureText(app.display.message(reason)))
        }
        done = 1
        end(finished: edit.result != nil || edit.errorText != nil, outcome: nil, app: app)
    }

    /// The options to draw, and what to say when there are fewer than asked for.
    typealias Plan = (jobs: [Job], shortage: Notice?)

    private func begin(workID: String, series: String, kind: String, count: Int, app: AppModel) -> Bool {
        guard !running, !app.phoneProgressIsActive else { return false }
        app.clearPhoneDrawFailure()
        seriesKey = series; parentID = workID; notice = nil
        lanes = (0..<count).map { _ in Lane(kind: kind) }
        done = 0; total = count
        running = true; stopping = false
        app.runStops.track(self)
        return true
    }

    /// Every failure of an option is on its card, so an unfinished run is a stopped one.
    private func end(finished: Bool, outcome: Notice?, app: AppModel) {
        if finished { notice = outcome }
        else { notice = app.phoneBackgroundStopped ? .stoppedInBackground : .stopped }
        // The cards and the notice say it; the app's alert would say it twice.
        app.clearPhoneDrawFailure()
        lanes.removeAll { if case .failed = $0.state { false } else { true } }
        running = false; stopping = false
        let waiters = completionWaiters; completionWaiters = []
        waiters.forEach { $0.resume() }
    }

    /// `kind` labels the `count` cards until `plan` has named the options; `limit` of them are drawn at a time.
    func run(workID: String, series: String, kind: String, status: String, app: AppModel, count: Int = PhoneSeriesRun.count, limit: Int = 1,
             plan: @escaping @MainActor (UUID) async throws -> Plan) async {
        guard begin(workID: workID, series: series, kind: kind, count: count, app: app) else { return }
        var outcome: Notice?
        let ended = await app.performComparison(status: status, restoreDisplayStatus: true) { token in
            let jobs: [Job]
            do {
                _ = try RefinementFanout.validatedLimit(limit)
                (jobs, outcome) = try await plan(token)
            }
            catch {
                try Task.checkCancellation()
                outcome = .failed(app.phoneDrawingFailureText(app.failureMessage(error)))
                return
            }
            try Task.checkCancellation()
            self.lanes = jobs.map { Lane(kind: $0.kind, detail: $0.detail) }
            self.total = jobs.count
            // Colors and touches go one at a time: the host draws one picture at a time, and the first must not wait
            // for the others. A model's answer takes far longer than the picture, so those are asked for together.
            try await RefinementFanout.run(count: jobs.count, limit: limit, onStart: { self.lanes[$0].state = .drawing }) { index in
                do { try await self.drawAndSave(jobs[index], at: index, token: token, app: app) }
                catch {
                    try Task.checkCancellation()
                    self.lanes[index].state = .failed(app.phoneDrawingFailureText(app.failureMessage(error)))
                }
                self.done += 1
            }
        }
        end(finished: ended, outcome: outcome, app: app)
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
        if let wordEdit { await wordEdit.stop(app: app) } else { await app.cancel() }
        if running { await withCheckedContinuation { completionWaiters.append($0) } }
    }

    func dismissNotice() { notice = nil }
    /// For the band: what the last run could not do, until it is closed here or on the tiles.
    func problem(display: DisplaySettings) -> String? {
        guard !running else { return nil }
        switch notice {
        case .failed, .stoppedInBackground: return notice.map { PhoneSeriesView.text($0, display: display) }
        default: return lanes.lazy.compactMap { if case .failed(let reason) = $0.state { reason } else { nil } }.first
        }
    }
    func dismissProblem() { if !running { notice = nil; lanes = [] } }
    func progressText(display: DisplaySettings) -> String {
        display.label("推敲を描いている", "Drawing refinements") + (total > 1 ? " \(done)/\(total)" : "")
    }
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

        var options: [(colors: Colors, job: Job)] = []
        for catalog in app.catalogs where !usedCatalogs.contains(catalog.id) {
            let colors = Colors(kind: "catalog_change", map: try app.catalogColorMap(id: catalog.id), catalogID: catalog.id)
            options.append((colors, Job(kind: colors.kind) { token in
                try await app.previewCatalogCandidate(work: work, catalogID: catalog.id, token: token)
            }))
        }
        for plan in try await arrangements(work, used: usedArrangements, app: app) {
            let colors = Colors(kind: "color_arrangement_change", map: try plan.colorMap(), catalogID: work.renderColorCatalogID ?? work.catalogID ?? "default")
            options.append((colors, Job(kind: colors.kind) { token in
                try await app.prepareSavedScoreVariant(plan, token: token)
            }))
        }
        let chosen = try farthest(options.map(\.colors), from: work, series: works, count: count)
        let tried = !usedArrangements.isEmpty || usedCatalogs.count > 1
        return (chosen.map { options[$0].job }, chosen.count < count ? (chosen.isEmpty && !tried ? .nothing(.color) : .allDrawn) : nil)
    }

    /// The colors one option would give the work.
    struct Colors: Sendable { let kind: String; let map: Data; let catalogID: String }

    /// The places in `options` of up to `count` that look least like the series and like each other, the farthest
    /// first. The core works the looks out without drawing (`saved_variants` `color_choice`); the earlier option wins a tie.
    static func farthest(_ options: [Colors], from work: SavedWork, series: [SavedWork], count: Int) throws -> [Int] {
        guard let map = work.renderColorMap, let catalog = work.renderColorCatalogID ?? work.catalogID else {
            throw HostError("saved_refinement_options_unavailable")
        }
        let answer = try SavedVariants.response(.object([
            "action": .string("color_choice"), "score": try ExactJSON(data: Data(work.score.utf8)), "svg": .string(work.svg),
            "color_map": try ExactJSON(data: Data(map.utf8)), "catalog_id": .string(catalog), "render_seed": .optional(work.renderSeed),
            "options": .array(try options.enumerated().map { index, option in
                .object(["id": .string(String(index)), "group": .string(option.kind),
                         "color_map": try ExactJSON(data: option.map), "catalog_id": .string(option.catalogID)])
            }),
            "taken": .array(series.compactMap { other in
                guard let map = other.renderColorMap.flatMap({ try? ExactJSON(data: Data($0.utf8)) }),
                      let catalog = other.renderColorCatalogID ?? other.catalogID else { return nil }
                return .object(["color_map": map, "catalog_id": .string(catalog)])
            }),
            "count": .integer(UInt64(count)),
        ]))
        return (answer["ids"].array ?? []).compactMap { $0.string.flatMap(Int.init) }.filter(options.indices.contains)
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
        let language = app.display.preferences.language
        return (plans.map { plan in Job(kind: "tool_change", detail: plan.tools.values.first.map { plan.toolName($0, language: language) }) { try await app.prepareToolVariant(plan, token: $0) } },
                plans.count < count ? (plans.isEmpty && used.isEmpty ? .nothing(.touch) : .allDrawn) : nil)
    }
}

/// Why one option of the iPhone's series was not drawn, in the author's language.
struct PhoneCandidateFailure: LocalizedError {
    let errorDescription: String?
}
