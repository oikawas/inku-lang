import InkuHost
import InkuPersistence
import SwiftUI

@MainActor
public struct ComparisonView: View {
    @Bindable var model: AppModel
    @State private var comparison: ComparisonModel
    @State private var namingProviders: [ProviderSettings] = []
    @State private var revealOptions = 0
    @State private var closedByButton = false
    @State private var composition: ExactJSON?
    @Environment(\.dismiss) private var dismiss
    @Environment(\.inkuPhoneLayout) private var phone
    private let onCommitted: (SavedWork) -> Void
    /// Set when the dialog sits over the window instead of in a sheet (iPad), where `dismiss` does nothing.
    private let onClose: (@MainActor () -> Void)?

    public init(model: AppModel, work: SavedWork? = nil, kind: ComparisonKind = .catalog, onCommitted: @escaping (SavedWork) -> Void = { _ in },
                onClose: (@MainActor () -> Void)? = nil) {
        self.model = model
        self.onCommitted = onCommitted
        self.onClose = onClose
        _comparison = State(initialValue: ComparisonModel(work: work, kind: kind))
    }

    public var body: some View {
        Group {
            if let work = comparison.original {
                RefinementDialog(model: model, title: comparison.kind == .catalog ? "色カタログを変える" : "モデルを変える", work: work,
                    closeDisabled: comparison.running || comparison.hasUnsaved || model.isBusy, onClose: { closeWithButton() },
                    targetTitle: comparison.kind == .model ? model.display.webCopy("modelCompareTargetTitle", "対象作品") : "推敲対象",
                    targetModelName: comparison.kind == .model ? ModelNaming(providers: namingProviders, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language).displayName(work.stage1Model ?? work.stage2Model) : nil,
                    pinnedControls: comparison.kind == .model && !phone ? AnyView(VStack(spacing: 8) {
                        modelHead
                        if comparison.running { runStatus }
                    }) : nil,
                    topControls: comparison.kind == .model ? AnyView(VStack(alignment: .leading, spacing: 8) {
                        if phone { modelHead }
                        modelChoices
                    }) : nil,
                    bottomControls: AnyView(drawing), revealOptions: revealOptions) {
                    VStack(alignment: .leading, spacing: 12) {
                        if comparison.kind == .catalog { catalogControls }
                    }
                } options: {
                    RefinementOptionsGrid(model: model, options: comparison.candidates.map {
                        RefinementOption(id: $0.id, work: $0.work, label: $0.label, selected: $0.selected, saved: $0.savedWork != nil,
                            observation: $0.prepared)
                    }, previewID: comparison.previewID, maxColumns: comparison.kind == .catalog ? 4 : 2,
                        busy: comparison.running || model.isBusy,
                        placeholder: comparison.kind == .catalog ? "色カタログを替えた候補を並べます。" : "モデルを選んで描くと、候補をここに並べます。",
                        errors: comparison.failures + [comparison.errorText].compactMap { $0 }, status: comparison.status,
                        targetWork: work, targetComposition: composition, namesComposition: comparison.kind == .model,
                        onPreview: { comparison.preview($0) }, onSelect: { comparison.selectCandidate($0, selected: $1) },
                        onDiscard: { closeWithButton() },
                        onSave: { Task {
                            if await comparison.saveSelected(app: model) {
                                if let latest = comparison.candidates.compactMap(\.savedWork).last { onCommitted(latest) }
                                closeWithButton()
                            }
                        } })
                }
            } else {
                VStack {
                    if let error = comparison.errorText { Text(model.display.message(error)).foregroundStyle(.red) }
                    else { ProgressView() }
                    Button(model.display.localized("閉じる")) { closeWithButton() }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task {
            await comparison.initialize(app: model)
            if comparison.kind == .model, let work = comparison.original {
                let record = try? await model.compositionRecord(work: work)
                composition = record?.own ?? record?.inherited
            }
            if comparison.kind == .model, comparison.contextAvailable, let saved = model.display.preferences.comparisonModels {
                let kept = Array(saved.filter(comparison.isModelChoice).prefix(4))
                if kept != saved { model.display.preferences.comparisonModels = kept }
                for reference in kept { comparison.selectModel(reference, selected: true) }
            }
            if comparison.kind == .catalog, comparison.canGenerate { await comparison.generate(app: model) }
        }
        .task(id: model.providerSettingsRevision) { namingProviders = (await model.hostSettings()).providers }
        .interactiveDismissDisabled(comparison.running || comparison.hasUnsaved || model.isBusy)
        .onDisappear { if !closedByButton { Task { await comparison.stop(app: model); comparison.discardCandidates() } } }
    }

    var drawing: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !comparison.running && comparison.kind == .catalog && comparison.candidates.isEmpty {
                Button { Task { await comparison.generate(app: model) } } label: {
                    InkuPaintLabel(title: model.display.webCopy("colorCatalogChangeDraw", "ほかの色カタログで描く"))
                }.buttonStyle(.borderedProminent).disabled(!comparison.canGenerate || model.isBusy)
            }
            Label(model.display.localized(comparison.kind == .catalog ? "超高速（LLM不要）" : "低速（LLM・API使用）"), systemImage: "clock")
                .inkuFont(11).foregroundStyle(.secondary)
            if comparison.running {
                if phone || comparison.kind == .catalog { runStatus }
                if !comparison.saving {
                    VariationLanesView(display: model.display, states: comparison.laneStates.map {
                        switch $0 { case .waiting: .waiting; case .running: .running; case .done: .done }
                    }, labels: comparison.laneLabels, named: comparison.kind == .model)
                }
            }
        }
    }

    private var runStatus: some View {
        RunStatusView(display: model.display, label: comparison.status, stopping: comparison.stopping,
            onStop: { Task { await comparison.stop(app: model) } }, journalModel: model,
            journalActive: !comparison.saving && comparison.kind == .model) {
            if !comparison.saving && comparison.kind == .model { ProviderProgressView(model: model, embedded: true) }
        }
    }

    /// The buttons tidy before the dialog goes away, so nothing changes while it leaves; a swipe still tidies in
    /// `onDisappear`. On iPad the dialog sits over the window (`ContentView.overlaidDialog`) and closes by `onClose`.
    private func closeWithButton() {
        comparison.discardCandidates()
        closedByButton = true
        if let onClose { onClose() } else { dismiss() }
    }

    private var catalogControls: some View {
        let id = comparison.original?.renderColorCatalogID ?? comparison.original?.catalogID ?? ""
        return VStack(alignment: .leading, spacing: 6) {
            Text(model.display.localized("いまの色カタログ") + ": " + (ColorCatalogDisplay.name(id: id) ?? id)).inkuFont(12, weight: .semibold)
            Text(model.display.tooltip("保存済みの指示書を別の色カタログで描きます。配置とタッチは保ちます。", serverKey: "tooltipCanvasVaryColor"))
                .inkuFont(12).foregroundStyle(.secondary)
        }
    }

    private var modelHead: some View {
        HStack {
            Button(model.display.localized("筆致制限を外す")) {
                comparison.wildOverride = !effectiveWild; comparison.inheritWild = false
            }.disabled(comparison.running || model.isBusy)
                .buttonStyle(.bordered).tint(effectiveWild ? Color.accentColor : Color.secondary)
                .accessibilityValue(model.display.localized(effectiveWild ? "入" : "切"))
            Spacer()
            Button {
                revealOptions += 1
                Task {
                    let previousID = comparison.candidates.first?.id
                    await comparison.generate(app: model)
                    if let firstID = comparison.candidates.first?.id, firstID != previousID {
                        revealOptions += 1
                    }
                }
            } label: {
                InkuPaintLabel(title: model.display.webCopy("modelCompareButton", "選んだモデルで描く"))
            }.buttonStyle(.borderedProminent).disabled(!comparison.canGenerate || model.isBusy)
                .inkuTooltip(model.display.tooltip("選んだモデルで記述から描き直し、候補を並べます。記述、色カタログ、キャンバスは保ちます。", serverKey: "tooltipModelCompare"))
        }
    }

    private var modelChoices: some View {
        VStack(alignment: .leading, spacing: 8) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 210), spacing: 8)], alignment: .leading, spacing: 8) {
                ForEach(comparison.modelProviders) { provider in
                    ForEach(SettingsModel.batchModels(for: provider, facts: model.routingFacts)) { entry in comparisonModelCard(entry, provider: provider) }
                }
            }
            Text(model.display.localizedFormat("選択中: %ld / 4", comparison.modelReferences.count)).inkuFont(12).monospacedDigit()
            if comparison.modelProviders.isEmpty {
                Text(model.display.localized("選べるモデルがありません。設定 → モデル設定 で使用するモデルを選択してください。"))
                    .inkuFont(12).foregroundStyle(.secondary)
            }
            if comparison.sourceIsLocked {
                Text(model.display.localized("DDLを編集した作品は記述を読み直せません。配色の比較を選択してください。"))
                    .inkuFont(13).foregroundStyle(.secondary)
            }
        }
    }

    private var effectiveWild: Bool { comparison.inheritWild ? comparison.original?.renderWild ?? false : comparison.wildOverride }
    private func comparisonModelCard(_ entry: ProviderModelSettings, provider: ProviderSettings) -> some View {
        let reference = provider.id + ":" + entry.id
        let selected = comparison.selectedModelReferences.contains(reference)
        let target = reference == comparison.targetModelReference || reference == comparison.original?.stage2Model
        let full = !selected && comparison.modelReferences.count >= 4
        return VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: 4) {
                Toggle(entry.id, isOn: Binding(
                    get: { selected }, set: {
                        comparison.selectModel(reference, selected: $0)
                        model.display.preferences.comparisonModels = Array(comparison.modelReferences.prefix(4))
                    })).inkuFont(12, weight: .semibold)
                    .disabled(comparison.running || model.isBusy || comparison.sourceIsLocked || target || full || !entry.isSelectable)
                    .strikethrough(entry.modelFold == "eol")
                Spacer(minLength: 0)
            }
            Text(model.display.providerName(provider)).inkuFont(10).foregroundStyle(.secondary)
            if target { Text(model.display.localized("元の作品のモデル")).inkuFont(10).foregroundStyle(.secondary) }
            if comparison.failedModelReferences.contains(reference) { Text(model.display.localized("このモデルの候補を用意できませんでした。")).inkuFont(10).foregroundStyle(.red) }
        }.padding(8).frame(maxWidth: .infinity, minHeight: 50, alignment: .topLeading)
            .background(selected ? Color.accentColor.opacity(0.12) : InkuColor.bg2)
            .overlay(Rectangle().stroke(selected || target ? Color.accentColor : InkuColor.border, lineWidth: 1))
            // No floating model card here either (author 2026-11-12); VoiceOver still reads the facts as a hint.
            .accessibilityHint(modelMetadata(entry, provider: provider))
    }

    private func modelMetadata(_ entry: ProviderModelSettings, provider: ProviderSettings) -> String {
        let language = model.display.preferences.language
        let guidance = ModelGuidanceCatalog.bundled?.guidance(for: provider.id + ":" + entry.id, providers: comparison.modelProviders)
        let purpose = ["llm", "vision"].map { purpose in
            let label = purpose == "llm" ? "LLM" : "Vision"
            return label + (ModelMetadataPresentation.supports(entry, purpose: purpose) ? ""
                : language == "en" ? " (not selectable)" : "（選べません）")
        }.joined(separator: " / ")
        let comments = language == "en" ? [entry.commentEN, entry.commentJA] : [entry.commentJA, entry.commentEN]
        let recommendations = entry.recommendationStage1 != nil || entry.recommendationStage2 != nil
            ? [(model.display.label("指示書を書く工程の速くて安い度", "Fast & cheap for writing the instructions"), ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "llm", stage: "stage1"))),
               (model.display.label("補完の速くて安い度", "Fast & cheap for completion"), ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "llm", stage: "stage2")))]
            : [("速くて安い度", ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "llm")))]
        let drawing = [(model.display.label("描画力", "Drawing quality"), ModelGuidance.recommendationForTier(entry.catalogDrawingTier()))]
        let rows = [("用途", purpose)] + recommendations + drawing
            + [("概算コスト", ModelMetadataPresentation.cost(entry, language: language)),
               ("速度", ModelMetadataPresentation.speed(entry, hidden: guidance?.speedHidden == true, language: language)),
               ("評価コメント", comments.compactMap { $0 }.first { !$0.isEmpty } ?? "—")]
        return (entry.resolvedLabels.map { $0.name(language: language) }
            + rows.map { model.display.localized($0.0) + ": " + $0.1 }).joined(separator: "\n")
    }
}
