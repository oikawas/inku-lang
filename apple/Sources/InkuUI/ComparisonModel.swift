import Foundation
import InkuHost
import InkuPersistence
import Observation

public enum ComparisonKind: String, CaseIterable, Sendable {
    case catalog, model
}

/// A candidate lane of the running preparation (Web `VariationSlotState`).
public enum ComparisonLaneState: Equatable, Sendable { case waiting, running, done }

public struct ComparisonCandidate: Identifiable, Sendable {
    public let prepared: PreparedCandidate
    public let label: String
    /// The position it was requested in; candidates land in any order but are listed in this one.
    public var order = 0
    public var selected = false
    public var savedWork: SavedWork?
    public var id: String { prepared.id }
    public var work: SavedWork { savedWork ?? prepared.work }
}

/// Each comparison pins its original work; candidate preparation never adopts or saves it.
@MainActor @Observable
public final class ComparisonModel {
    public var kind = ComparisonKind.catalog
    public var selectedCatalogIDs: Set<String> = []
    public var modelReferencesText = ""
    public var inheritWild = true
    public var wildOverride = false
    public private(set) var selectedModelReferences: Set<String> = []
    public private(set) var modelProviders: [ProviderSettings] = []
    public private(set) var failedModelReferences: Set<String> = []
    public private(set) var original: SavedWork?
    public private(set) var sourceIsLocked = false
    public private(set) var contextAvailable = false
    public private(set) var candidates: [ComparisonCandidate] = []
    public private(set) var previewID: String?
    public private(set) var failures: [String] = []
    /// The candidates of the running preparation in request order, one lane each (Web `gridSlotLabels`).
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
    private let requestedWork: SavedWork?

    public init(work: SavedWork? = nil, kind: ComparisonKind = .catalog) {
        requestedWork = work
        self.kind = kind
    }

    public var modelReferences: [String] {
        selectedModelReferences.sorted()
    }
    public var selectedCount: Int { candidates.filter { $0.selected && $0.savedWork == nil }.count }
    public var requestedCount: Int { kind == .catalog ? selectedCatalogIDs.count : modelReferences.count }
    public var canGenerate: Bool {
        contextAvailable && !running && requestedCount > 0
            && (kind != .model || modelReferences.count <= 4)
            && !(kind == .model && sourceIsLocked)
    }
    public var hasUnsaved: Bool { candidates.contains { $0.savedWork == nil } }
    public var targetModelReference: String { original?.stage1Model ?? original?.stage2Model ?? "" }

    public func initialize(app: AppModel) async {
        cleanupApp = app
        guard !initialized else { return }
        initialized = true
        guard !app.isPreview, let work = requestedWork ?? app.selectedWork else {
            errorText = "比較の元になる保存作品を選択してください。"
            return
        }
        inheritWild = false; wildOverride = work.renderWild ?? false
        original = work
        do {
            _ = try await app.savedConfiguration(workID: work.id)
            sourceIsLocked = try await app.descriptionLocked(workID: work.id)
            contextAvailable = true
            let settings = await app.nextGenerationSettings()
            modelProviders = ProviderCoreSettings.orderedBySignIn(settings.providers).filter { !SettingsModel.batchModels(for: $0, facts: app.routingFacts).isEmpty }
            selectedCatalogIDs = Set(app.catalogs.filter { $0.id != (work.renderColorCatalogID ?? work.catalogID) }.map(\.id))
            status = "元の作品の条件を固定しました。比較する配色またはモデルを選択してください。"
        } catch {
            errorText = "この作品には比較用の保存設定がありません: \(error.localizedDescription)"
        }
    }

    /// Web `isModelInspectionChoiceBlocked` and the offered choices: a model the work was drawn with, or one no longer
    /// offered, is not a comparison choice.
    public func isModelChoice(_ reference: String) -> Bool {
        reference != targetModelReference && reference != original?.stage2Model
            && modelProviders.contains { provider in
                SettingsModel.batchModels(for: provider, facts: cleanupApp?.routingFacts ?? .init()).contains { provider.id + ":" + $0.id == reference && $0.isSelectable }
            }
    }

    public func selectModel(_ reference: String, selected: Bool) {
        guard !running, !sourceIsLocked else { return }
        if !selected { selectedModelReferences.remove(reference); return }
        guard selectedModelReferences.count < 4, isModelChoice(reference) else { return }
        selectedModelReferences.insert(reference)
    }

    public func discardCandidates() {
        guard !running else { return }
        cleanupApp?.discardUnsavedExecutions(candidates.filter { $0.savedWork == nil }.map(\.id))
        candidates.removeAll { $0.savedWork == nil }
        previewID = nil
        failures = []; failedModelReferences = []
        errorText = nil
    }

    public func selectCandidate(_ id: String, selected: Bool) {
        guard !running, let index = candidates.firstIndex(where: { $0.id == id }), candidates[index].savedWork == nil else { return }
        candidates[index].selected = selected
    }

    public func preview(_ id: String?) { if !running { previewID = id } }

    public func generate(app: AppModel) async {
        guard canGenerate, !app.isBusy, let work = original else { return }
        let fanoutLimit: Int
        do { fanoutLimit = try RefinementFanout.validatedLimit(app.display.preferences.refinementFanoutLimit) }
        catch { errorText = error.localizedDescription; return }
        let comparisonKind = kind
        let wild: Bool? = inheritWild ? nil : wildOverride
        let labels = comparisonKind == .catalog
            ? app.catalogs.filter { selectedCatalogIDs.contains($0.id) }.map { ($0.id, $0.name) }
            : modelReferences.map { reference in
                let entry = modelProviders.lazy.flatMap { provider in
                    SettingsModel.batchModels(for: provider, facts: app.routingFacts).filter { provider.id + ":" + $0.id == reference }
                }.first
                return (reference, entry?.id ?? reference)
            }
        guard !labels.isEmpty, labels.count == requestedCount else {
            errorText = "比較する候補を指定してください。"
            return
        }
        if comparisonKind == .model {
            let settings = await app.hostSettings()
            guard labels.count <= 4, labels.allSatisfy({ reference, _ in
                reference != targetModelReference && SettingsModel.isBatchModelAvailable(reference, settings: settings, facts: app.routingFacts)
            }) else {
                errorText = "使用中のLLMモデルを4件まで選択してください。"
                return
            }
        }
        let run = UUID()
        runID = run
        running = true; saving = false; stopping = false; app.runStops.track(self)
        app.discardUnsavedExecutions(candidates.filter { $0.savedWork == nil }.map(\.id))
        errorText = nil; failures = []; failureOrder = [:]; failedModelReferences = []; candidates = []; previewID = nil
        laneLabels = labels.map(\.1)
        laneStates = labels.map { _ in .waiting }
        let succeeded = await app.performComparison(status: "比較候補を生成中", restoreDisplayStatus: true) { token in
            var requests: [GenerationRequest] = []
            if comparisonKind == .model {
                requests = try await self.modelRequests(labels.map(\.0), work: work, wild: wild, app: app)
            }
            // Web generateModelCandidates / color catalog plans: the candidates are drawn at once, within the fan-out limit.
            let pinned = requests
            try await RefinementFanout.run(count: labels.count, limit: fanoutLimit, onStart: { index in
                self.laneStates[index] = .running
                self.status = "候補 \(index + 1)/\(labels.count): \(labels[index].1)"
            }) { index in
                let entry = labels[index]
                try Task.checkCancellation()
                guard self.runID == run, !self.stopping else { throw CancellationError() }
                do {
                    let candidate: PreparedCandidate
                    if comparisonKind == .catalog {
                        candidate = try await app.previewCatalogCandidate(work: work, catalogID: entry.0, token: token)
                    } else {
                        candidate = try await app.generateCandidate(request: pinned[index], token: token)
                    }
                    try Task.checkCancellation()
                    guard self.runID == run, !self.stopping else { throw CancellationError() }
                    self.candidates.append(ComparisonCandidate(prepared: candidate, label: entry.1, order: index))
                    self.candidates.sort { $0.order < $1.order }
                } catch {
                    try Task.checkCancellation()
                    guard self.runID == run, !self.stopping else { throw CancellationError() }
                    self.failureOrder[index] = "\(entry.1): \(error.localizedDescription)"
                    self.failures = self.failureOrder.sorted { $0.key < $1.key }.map(\.value)
                    if comparisonKind == .model { self.failedModelReferences.insert(entry.0) }
                }
                self.laneStates[index] = .done
            }
        }
        if runID == run {
            status = succeeded ? "\(candidates.count)件の候補を用意しました。保存する候補を選択してください。" : "比較を開始できませんでした。"
            if !succeeded { errorText = app.errorText }
        } else { status = "比較を停止しました。保存されていない候補を破棄しました。" }
        finish()
    }

    /// One request for each model, in the order given. The iPhone's series draws them in its own run.
    func modelRequests(_ references: [String], work: SavedWork, wild: Bool?, app: AppModel) async throws -> [GenerationRequest] {
        var requests: [GenerationRequest] = []
        for reference in references {
            requests.append(try await app.makeRefinementRequest(work: work, kind: "model_comparison", modelReference: reference, wildOverride: wild))
        }
        return try await app.pinPersonalPlanRequests(requests)
    }

    @discardableResult public func saveSelected(app: AppModel) async -> Bool {
        guard !running, !app.isBusy, selectedCount > 0 else { return false }
        let selection = candidates.filter { $0.selected && $0.savedWork == nil }
        let run = UUID()
        runID = run; running = true; saving = true; stopping = false; errorText = nil; app.runStops.track(self)
        var savedCount = 0
        let succeeded = await app.performComparison(status: "選択した候補を保存中") { token in
            for candidate in selection {
                try Task.checkCancellation()
                guard self.runID == run, !self.stopping else { throw CancellationError() }
                self.status = "保存中: \(candidate.label)"
                let saved = try await app.saveComparisonCandidate(executionID: candidate.id, token: token)
                // A completed transaction stays visible even when cancellation arrives after its commit.
                if let index = self.candidates.firstIndex(where: { $0.id == candidate.id }) {
                    self.candidates[index].savedWork = saved
                    self.candidates[index].selected = false
                }
                savedCount += 1
            }
        }
        if stopping { status = "保存を停止しました。保存済み \(savedCount)件は履歴と系譜に残ります。" }
        else if succeeded { status = "選択した\(savedCount)件を保存しました。" }
        else { status = "保存済み \(savedCount)件"; errorText = app.errorText }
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
