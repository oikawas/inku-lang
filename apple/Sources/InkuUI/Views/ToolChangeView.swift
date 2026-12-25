import InkuHost
import InkuPersistence
import SwiftUI

@MainActor
public struct ToolChangeView: View {
    @Bindable var model: AppModel
    @State private var change: ToolChangeModel
    @State private var closedByButton = false
    @Environment(\.dismiss) private var dismiss
    private let onCommitted: (SavedWork) -> Void
    /// Set when the dialog sits over the window instead of in a sheet (iPad), where `dismiss` does nothing.
    private let onClose: (@MainActor () -> Void)?

    public init(model: AppModel, work: SavedWork, onCommitted: @escaping (SavedWork) -> Void = { _ in },
                onClose: (@MainActor () -> Void)? = nil) {
        self.model = model
        self.onCommitted = onCommitted
        self.onClose = onClose
        _change = State(initialValue: ToolChangeModel(work: work))
    }

    public var body: some View {
        @Bindable var change = change
        RefinementDialog(model: model, title: "てざわりを変える", work: change.work,
            closeDisabled: change.running || change.hasUnsaved || model.isBusy, onClose: { closeWithButton() },
            bottomControls: AnyView(drawing)) {
            VStack(alignment: .leading, spacing: 12) {
                Text(model.display.webCopy("toolChangeHint", "てざわり（筆記具）だけを替えます。配置・色・支持体は保ちます。てざわりを書いていない文には、新しい語を書き足します。"))
                    .inkuFont(11).foregroundStyle(.secondary)
                Picker(model.display.localized("てざわりを変える"), selection: $change.mode) {
                    Text(model.display.localized("すべての文を同じ筆記具にする")).tag(ToolChangeMode.uniform)
                    Text(model.display.localized("文ごとに違う筆記具にする")).tag(ToolChangeMode.perSentence)
                }
                .inkuChoicePickerStyle(segmentedOnIOS: true)
                .disabled(change.running || model.isBusy)
            }
        } options: {
            RefinementOptionsGrid(model: model, options: change.candidates.map { candidate in
                RefinementOption(id: candidate.id, work: candidate.work,
                    label: candidate.plan.mode == .uniform
                        ? candidate.plan.toolName(candidate.plan.tools.values.first ?? "", language: model.display.preferences.language)
                        : model.display.localizedFormat("文ごと %ld", candidate.number),
                    details: candidate.plan.mode == .perSentence ? candidate.plan.changes.map { item in
                        "\(item.index + 1): \(candidate.plan.toolName(item.from, language: model.display.preferences.language)) → \(candidate.plan.toolName(item.to, language: model.display.preferences.language))"
                    } : [], selected: candidate.selected, saved: candidate.savedWork != nil)
            }, previewID: change.previewID, maxColumns: 4, busy: change.running || model.isBusy,
                placeholder: model.display.webCopy("toolChangePlaceholder", "替え方を選んで「4案を作る」を押すと、筆記具を替えた4案を並べます。もう一度押すと、チェックした候補を先に保存してから新しい4案に替えます。"),
                errors: change.failures + [change.errorText].compactMap { $0 }, targetWork: change.work,
                onPreview: { change.preview($0) }, onSelect: { change.selectCandidate($0, selected: $1) },
                onDiscard: { closeWithButton() },
                onSave: { Task {
                    if await change.saveSelected(app: model) {
                        if let latest = change.candidates.compactMap(\.savedWork).last { onCommitted(latest) }
                        closeWithButton()
                    }
                } })
        }
        .interactiveDismissDisabled(change.running || change.hasUnsaved || model.isBusy)
        .onDisappear { if !closedByButton { Task { await change.stop(app: model); change.discardCandidates() } } }
    }

    var drawing: some View {
        VStack(alignment: .leading, spacing: 12) {
            Button { Task {
                let before = change.committedWorks.count
                await change.generate(app: model)
                if change.committedWorks.count > before, let latest = change.committedWorks.last { onCommitted(latest) }
            } } label: { InkuPaintLabel(title: model.display.localized("4案を作る")) }
                .buttonStyle(.borderedProminent).disabled(change.running || model.isBusy)
            Label(model.display.localized("超高速（LLM不要）"), systemImage: "clock").inkuFont(11).foregroundStyle(.secondary)
            if change.running {
                RunStatusView(display: model.display, label: change.saving ? "選択した候補を保存中" : "てざわりの候補を用意中",
                    stopping: change.stopping, onStop: { Task { await change.stop(app: model) } }) { EmptyView() }
                VariationLanesView(display: model.display, states: change.lanes.map {
                    switch $0 { case .waiting: .waiting; case .running: .running; case .done: .done }
                }, labels: [], named: false)
            }
            if change.noChangeableSentences {
                Text(model.display.localized("この作品には、てざわりを替えられる文がありません。")).foregroundStyle(.secondary)
            }
        }
    }

    /// The buttons tidy before the dialog goes away, so nothing changes while it leaves; a swipe still tidies in
    /// `onDisappear`. On iPad the dialog sits over the window (`ContentView.overlaidDialog`) and closes by `onClose`.
    private func closeWithButton() {
        change.discardCandidates()
        closedByButton = true
        if let onClose { onClose() } else { dismiss() }
    }
}
