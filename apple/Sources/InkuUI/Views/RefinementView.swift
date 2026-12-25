import InkuHost
import InkuPersistence
import SwiftUI

@MainActor
public struct RefinementView: View {
    @Bindable private var model: AppModel
    @State private var refinement: RefinementModel
    @State private var closing = false
    @State private var placeBoxes: ExactJSON?
    @State private var boxesLoading = true
    @Environment(\.dismiss) private var dismiss
    @Environment(\.inkuPhoneLayout) private var phone
    private let onCommitted: @MainActor (SavedWork) -> Void
    private let onClose: (@MainActor () -> Void)?

    public init(model: AppModel, work: SavedWork, onCommitted: @escaping @MainActor (SavedWork) -> Void = { _ in },
                onClose: (@MainActor () -> Void)? = nil) {
        self.model = model; self.onCommitted = onCommitted
        self.onClose = onClose
        _refinement = State(initialValue: RefinementModel(work: work))
    }

    private func finish() { if let onClose { onClose() } else { dismiss() } }
    private var controlsDisabled: Bool { refinement.running || model.isBusy || closing || refinement.closed }

    public var body: some View {
        @Bindable var refinement = refinement
        return Group {
            if boxesLoading {
                ProgressView(model.display.webCopy("placeLoading", "指示書の物を読んでいます…"))
            } else if let placeBoxes, !(placeBoxes["units"].array ?? []).isEmpty {
                RefinementPlaceView(model: model, work: refinement.work, boxes: placeBoxes,
                                    onClose: { finish() }, onCommitted: onCommitted)
            } else {
        RefinementDialog(model: model, title: "配置を変える", work: refinement.work,
            closeDisabled: controlsDisabled || refinement.hasUnsaved, onClose: { Task { await close() } },
            bottomControls: AnyView(drawing)) {
            VStack(alignment: .leading, spacing: 12) {
                Label(model.display.localized("配置を変える"), systemImage: "info.circle")
                    .inkuFont(12, weight: .semibold)
                    .inkuTooltip(model.display.tooltip("保存した指示書の数で書いた範囲を、原理に沿うか偶然に委ねるかで選び直します。明示したかたむきと「隅」も候補のseedで選び直します。動かせないときは理由を示し、元の指示書を配置の seed だけ変えて描き直します", serverKey: "tooltipCanvasVaryComposition"))
                Picker(model.display.localized("配置を変える"), selection: $refinement.recomposeMode) {
                    Text(model.display.localized("原理に沿う")).tag(Recomposition.Mode.principled)
                    Text(model.display.localized("偶然に委ねる")).tag(Recomposition.Mode.chance)
                }.inkuChoicePickerStyle().labelsHidden().disabled(controlsDisabled)
            }
        } options: {
            RefinementOptionsGrid(model: model, options: refinement.candidates.map {
                RefinementOption(id: $0.id, work: $0.work, label: model.display.localizedFormat("候補 %ld", $0.number),
                    details: $0.recomposition?.lines(display: model.display) ?? [], selected: $0.selected, saved: $0.savedWork != nil)
            }, previewID: refinement.previewID, maxColumns: 2, busy: controlsDisabled,
                placeholder: model.display.webCopy("refineCandidatePlaceholder", "左で選んで、案を作ると、ここに並びます。"),
                errors: [refinement.errorText].compactMap { $0 } + refinement.slots.compactMap(\.error), status: refinement.status,
                targetWork: refinement.work,
                onPreview: { refinement.preview($0) }, onSelect: { refinement.selectCandidate($0, selected: $1) },
                onDiscard: { Task { await close() } }, onSave: { Task { await save() } })
        }
            }
        }
        .task {
            placeBoxes = try? await model.compositionWorkBoxes(work: refinement.work)
            guard !Task.isCancelled else { return }
            boxesLoading = false
            if (placeBoxes?["units"].array ?? []).isEmpty { await refinement.initialize(app: model) }
        }
        .interactiveDismissDisabled(refinement.running || refinement.hasUnsaved || model.isBusy || closing)
        // The close and save buttons have already closed the model; only a swipe leaves it to be closed here, so
        // nothing changes while the dialog leaves.
        .onDisappear { if !refinement.closed { Task { _ = await refinement.close(app: model) } } }
    }

    var drawing: some View {
        VStack(alignment: .leading, spacing: 12) {
            if phone {
                HStack(spacing: 8) { generateButton(count: 1); generateButton(count: 4) }
            } else {
                // One row of the same width; one under the other where large words do not fit.
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 8) { generateButton(count: 1); generateButton(count: 4) }
                    VStack(spacing: 8) { generateButton(count: 1); generateButton(count: 4) }
                }
            }
            Label(model.display.localized("高速（補完の穴があるときだけLLM）"), systemImage: "clock")
                .inkuFont(11).foregroundStyle(.secondary)
            if refinement.running {
                RunStatusView(display: model.display, label: refinement.saving ? "選択した候補を保存中" : "候補の準備中",
                    stopping: refinement.stopping || closing, onStop: { Task { await refinement.stop(app: model) } }) { ProviderProgressView(model: model, embedded: true) }
                if !refinement.saving {
                    VariationLanesView(display: model.display, states: refinement.slots.map {
                        switch $0.state { case .waiting: .waiting; case .running: .running; case .ready, .failed: .done }
                    }, labels: refinement.slots.map { _ in model.display.localized("配置を変える") })
                }
            }
        }
    }

    private func generateButton(count: Int) -> some View {
        Button {
            Task {
                let before = refinement.committedWorks.count
                await refinement.generate(app: model, count: count)
                if refinement.committedWorks.count > before, let latest = refinement.committedWorks.last { onCommitted(latest) }
            }
        } label: {
            let label = InkuPaintLabel(title: model.display.webCopy(count == 1 ? "refineSingleButton" : "variationGridDefault", count == 1 ? "1案を作る" : "4案を作る"))
            if phone { label } else { label.inkuFont(12).lineLimit(1).minimumScaleFactor(0.85).frame(maxWidth: .infinity) }
        }.refinementDrawButton(outline: count == 1 && !phone).disabled(!refinement.canGenerate(count: count) || controlsDisabled || model.isPreview)
            .inkuTooltip(count == 1 ? model.display.tooltip("選択した1種類の要素だけを変更した1案を作ります。選んだ候補は履歴に保存できます", serverKey: "tooltipRefineSingle")
                : model.display.tooltip("選択した1種類の要素だけを変えて4案を作ります。", serverKey: "tooltipVariationGridDefault"))
    }

    private func save() async {
        let before = refinement.committedWorks.count
        let succeeded = await refinement.saveSelected(app: model)
        if refinement.committedWorks.count > before, let latest = refinement.committedWorks.last { onCommitted(latest) }
        if succeeded && !refinement.running && !refinement.hasUnsaved && !model.isBusy && !closing { finish() }
    }
    private func close() async {
        guard !closing else { return }
        closing = true
        if await refinement.close(app: model) { finish() } else { closing = false }
    }
}
