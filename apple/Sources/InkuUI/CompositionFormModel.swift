import Foundation
import InkuHost
import InkuPersistence
import Observation

/// Web `RefinementCompositionFormView` and `generateCompositionFormCandidates` (refinement-coordinator.svelte.ts):
/// the saved work's description is read again in words with composition on, with the chosen form decided
/// (`authoring.composition.form`). One or four candidates of that form are drawn unsaved, as the model comparison's
/// are, and the chosen ones are saved from their executions (`AppModel.saveComparisonCandidate`), not drawn again.
@MainActor @Observable
public final class CompositionFormModel {
    public enum Change: String, CaseIterable { case form, mainLaw, authorThesis, proposedTheses }
    public var change = Change.form
    public var selectedForm = "one_corner"
    public var modelReference = ""
    public var selectedMainLaw = "B1"
    public var authorThesis = ""
    public private(set) var currentMainLaw: String?
    public private(set) var currentThesis: String?
    public private(set) var currentComposition: ExactJSON?
    public private(set) var original: SavedWork?
    /// The form the work was composed with (`description_ddl.composition.answer.form`); nil when none was recorded.
    public private(set) var currentForm: String?
    /// Web `compositionFormSwitch`: the work was not drawn in words with composition, so this switches it on.
    public private(set) var switchesComposition = false
    public private(set) var sourceIsLocked = false
    public private(set) var contextAvailable = false
    public private(set) var candidates: [ComparisonCandidate] = []
    public private(set) var previewID: String?
    public private(set) var failures: [String] = []
    public private(set) var laneLabels: [String] = []
    public private(set) var laneStates: [ComparisonLaneState] = []
    public private(set) var running = false
    public private(set) var saving = false
    public private(set) var stopping = false
    public private(set) var status = ""
    public var errorText: String?
    @ObservationIgnored private var initialized = false
    @ObservationIgnored private weak var cleanupApp: AppModel?
    @ObservationIgnored private var runID: UUID?
    @ObservationIgnored private var failureOrder: [Int: String] = [:]
    @ObservationIgnored private var completionWaiters: [CheckedContinuation<Void, Never>] = []
    @ObservationIgnored private var proposalTask: Task<(theses: [String], digest: String), Error>?
    private let requestedWork: SavedWork?

    public init(work: SavedWork? = nil) { requestedWork = work }

    public var selectedCount: Int { candidates.filter { $0.selected && $0.savedWork == nil }.count }
    public var hasUnsaved: Bool { candidates.contains { $0.savedWork == nil } }
    /// Web: the 1 and 4 buttons wait while drawing and while unsaved candidates are shown.
    public var canGenerate: Bool { contextAvailable && !sourceIsLocked && !running && !hasUnsaved }

    public func initialize(app: AppModel) async {
        cleanupApp = app
        guard !initialized else { return }
        initialized = true
        modelReference = app.nextDrawingModelReference
        guard !app.isPreview, let work = requestedWork ?? app.selectedWork else {
            errorText = "構図の形を変える保存作品を選択してください。"
            return
        }
        original = work
        do {
            _ = try await app.savedConfiguration(workID: work.id)
            sourceIsLocked = try await app.descriptionLocked(workID: work.id)
            let shown = try? await app.compositionRecord(work: work)
            currentComposition = shown?.own ?? shown?.inherited
            let answer = (shown?.own ?? shown?.inherited)?["answer"]
            let form = answer?["form"].string
            currentForm = form.flatMap { CompositionForm.all.contains($0) ? $0 : nil }
            currentMainLaw = answer?["main_law"].string
            currentThesis = answer?["thesis"].string
            selectedMainLaw = currentMainLaw ?? "B1"
            // CanvasPanel.svelte:916: the switch notice shows when the work has no composition record.
            switchesComposition = currentComposition == nil
            selectedForm = currentForm ?? "one_corner"
            contextAvailable = true
        } catch {
            errorText = "この作品には推敲用の保存設定がありません: \(error.localizedDescription)"
        }
    }

    public func discardCandidates() {
        guard !running else { return }
        cleanupApp?.discardUnsavedExecutions(candidates.filter { $0.savedWork == nil }.map(\.id))
        candidates.removeAll { $0.savedWork == nil }
        previewID = nil; failures = []; errorText = nil
    }

    public func selectCandidate(_ id: String, selected: Bool) {
        guard !running, let index = candidates.firstIndex(where: { $0.id == id }), candidates[index].savedWork == nil else { return }
        candidates[index].selected = selected
    }

    public func preview(_ id: String?) { if !running { previewID = id } }

    /// `count` is 1 or 4 candidates of the selected form.
    public func generate(app: AppModel, count: Int) async {
        guard canGenerate, [1, 4].contains(count), !app.isBusy, app.refinementModelAvailable(modelReference), let work = original else { return }
        let fanoutLimit: Int
        do { fanoutLimit = try RefinementFanout.validatedLimit(app.display.preferences.refinementFanoutLimit) }
        catch { errorText = error.localizedDescription; return }
        guard allows(count) else { return }
        let labels = (1...count).map(String.init)
        let run = UUID()
        runID = run
        running = true; saving = false; stopping = false; app.runStops.track(self)
        app.discardUnsavedExecutions(candidates.filter { $0.savedWork == nil }.map(\.id))
        errorText = nil; failures = []; failureOrder = [:]; candidates = []; previewID = nil
        laneLabels = labels
        laneStates = labels.map { _ in .waiting }
        let succeeded = await app.performComparison(status: "候補を生成中", restoreDisplayStatus: true) { token in
            let (pinned, runLabels) = try await self.candidateRequests(count: count, work: work, app: app, token: token)
            try await RefinementFanout.run(count: labels.count, limit: fanoutLimit, onStart: { index in
                self.laneStates[index] = .running
                self.status = "候補 \(index + 1)/\(labels.count)"
            }) { index in
                try Task.checkCancellation()
                guard self.runID == run, !self.stopping else { throw CancellationError() }
                do {
                    let candidate = try await app.generateCandidate(request: pinned[index], token: token)
                    try Task.checkCancellation()
                    guard self.runID == run, !self.stopping else { throw CancellationError() }
                    self.candidates.append(ComparisonCandidate(prepared: candidate, label: runLabels[index], order: index))
                    self.candidates.sort { $0.order < $1.order }
                } catch {
                    try Task.checkCancellation()
                    guard self.runID == run, !self.stopping else { throw CancellationError() }
                    self.failureOrder[index] = "\(runLabels[index]): \(error.localizedDescription)"
                    self.failures = self.failureOrder.sorted { $0.key < $1.key }.map(\.value)
                }
                self.laneStates[index] = .done
            }
        }
        if runID == run {
            status = succeeded ? "\(candidates.count)件の候補を用意しました。保存する候補を選択してください。" : "候補を作れませんでした。"
            if !succeeded { errorText = app.errorText }
        } else { status = "停止しました。保存されていない候補を破棄しました。" }
        finish()
    }

    /// Whether the chosen change can be drawn `count` times: a written thesis once, proposed ones four times.
    func allows(_ count: Int) -> Bool {
        (change != .authorThesis || (count == 1 && !authorThesis.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && authorThesis.count <= 400))
            && (change != .proposedTheses || count == 4)
    }

    /// The requests of `count` candidates and what each is called; proposed theses are asked for first. The iPhone's
    /// series draws them in its own run.
    func candidateRequests(count: Int, work: SavedWork, app: AppModel, token: UUID) async throws -> (requests: [GenerationRequest], labels: [String]) {
        let form = selectedForm, selectedModel = modelReference, choice = change, law = selectedMainLaw
        let authored = authorThesis.trimmingCharacters(in: .whitespacesAndNewlines)
        var requests: [GenerationRequest] = []
        var runLabels = (1...count).map(String.init)
        var proposals: [String] = []
        var digest: String?
        if choice == .proposedTheses {
            let context = try await app.savedConfiguration(workID: work.id)
            guard let bytes = context.descriptionDDL else { throw HostError("not_a_read_and_draw_work") }
            let reading = try ExactJSON(data: bytes)
            let language = ["ja", "en"].contains(work.instructionLangResolved ?? "") ? work.instructionLangResolved! : "ja"
            var ask: ExactJSON = .object(["description": .string(work.effectiveSourceText), "language": .string(language)])
            if reading["reading"].object != nil { ask["reading"] = reading["reading"] }
            if let thesis = currentThesis, !thesis.isEmpty { ask["current_thesis"] = .string(thesis) }
            let prototype = try await app.makeRefinementRequest(work: work, kind: CompositionForm.derivationKind,
                modelReference: selectedModel, compositionForm: form)
            status = "命題の案を作成中"
            let pending = Task { @MainActor in try await app.proposeCompositionTheses(ask: ask, request: prototype, token: token) }
            proposalTask = pending
            defer { proposalTask = nil }
            let proposed = try await withTaskCancellationHandler { try await pending.value } onCancel: { pending.cancel() }
            guard proposed.theses.count == 4 else { throw HostError("invalid_answer") }
            proposals = proposed.theses; digest = proposed.digest
            runLabels = proposals.enumerated().map { index, thesis in
                let text = thesis.trimmingCharacters(in: .whitespacesAndNewlines)
                return "\(index + 1). " + String(text.prefix(14)) + (text.count > 14 ? "…" : "")
            }
            laneLabels = runLabels
        }
        for index in runLabels.indices {
            let chosenForm = choice == .form ? form : choice == .mainLaw ? currentForm : nil
            let chosenLaw = choice == .mainLaw ? law : nil
            let thesis = choice == .authorThesis ? authored : choice == .proposedTheses ? proposals[index] : nil
            requests.append(try await app.makeRefinementRequest(work: work, kind: CompositionForm.derivationKind,
                modelReference: selectedModel, compositionForm: chosenForm, compositionMainLaw: chosenLaw,
                compositionThesis: thesis, thesisSource: thesis == nil ? nil : choice == .authorThesis ? "author" : "proposed",
                thesisPromptDigest: digest))
        }
        return (try await app.pinPersonalPlanRequests(requests), runLabels)
    }

    @discardableResult public func saveSelected(app: AppModel) async -> Bool {
        guard !running, !app.isBusy, selectedCount > 0 else { return false }
        let selection = candidates.filter { $0.selected && $0.savedWork == nil }
        let run = UUID()
        runID = run; running = true; saving = true; stopping = false; errorText = nil; app.runStops.track(self)
        var savedCount = 0
        var expired = false
        let succeeded = await app.performComparison(status: "選択した候補を保存中") { token in
            for candidate in selection {
                try Task.checkCancellation()
                guard self.runID == run, !self.stopping else { throw CancellationError() }
                self.status = "保存中: \(candidate.label)"
                let saved: SavedWork
                do { saved = try await app.saveComparisonCandidate(executionID: candidate.id, token: token) }
                catch let error as HostError where error.code == "candidate_not_found" { expired = true; throw error }
                if let index = self.candidates.firstIndex(where: { $0.id == candidate.id }) {
                    self.candidates[index].savedWork = saved
                    self.candidates[index].selected = false
                }
                savedCount += 1
            }
        }
        if stopping { status = "保存を停止しました。保存済み \(savedCount)件は履歴と系譜に残ります。" }
        else if succeeded { status = "選択した\(savedCount)件を保存しました。" }
        else {
            status = "保存済み \(savedCount)件"
            // Web compositionFormExpired: the candidate's execution is gone.
            errorText = expired ? app.display.webCopy("compositionFormExpired", "候補が見つかりません。もう一度候補を作ってください。") : app.errorText
        }
        let committedAll = succeeded && !stopping && savedCount == selection.count
        if committedAll {
            app.discardUnsavedExecutions(candidates.filter { $0.savedWork == nil }.map(\.id))
            candidates.removeAll { $0.savedWork == nil }
        }
        finish()
        return committedAll
    }

    public func stop(app: AppModel) async {
        guard running, !stopping else { return }
        stopping = true
        status = "停止中"
        proposalTask?.cancel()
        if !saving { runID = nil; candidates = []; failures = [] }
        await app.cancel()
        if running { await withCheckedContinuation { completionWaiters.append($0) } }
    }

    private func finish() {
        running = false; saving = false; stopping = false; laneLabels = []; laneStates = []
        let waiters = completionWaiters; completionWaiters = []
        waiters.forEach { $0.resume() }
    }
}

extension CompositionFormModel: StoppableRun { var isStoppableRunActive: Bool { running } }
