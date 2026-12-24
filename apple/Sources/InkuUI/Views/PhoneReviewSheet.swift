import InkuPersistence
import SwiftUI

/// What the author has to look at before the iPhone draws again. Every way out goes through
/// `AppModel.finishPhoneReview`; closing without an answer leaves the review in the band.
@MainActor
struct PhoneReviewSheet: View {
    enum Outcome {
        /// A saved work to show.
        case work(String)
        /// Back to the words, or the same photo again.
        case redraw
    }

    @Bindable var model: AppModel
    /// Called as the window closes; what it leads to opens after it has gone.
    let onOutcome: (Outcome) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var problem: String?
    @State private var leaving = false

    private var display: DisplaySettings { model.display }
    private var redrawsPhoto: Bool { model.phoneDrawingWait?.photo != nil && model.phoneDrawingWait?.completion == nil }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if model.isBusy && !leaving { working }
                    if let problem { Text(problem).inkuFont(14).foregroundStyle(.red) }
                    content
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(16)
            }
            .navigationTitle(display.label("確かめる", "Review"))
            .inkuInlineNavigationTitle()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button { dismiss() } label: { Image(systemName: "xmark") }
                        .accessibilityLabel(display.localized("閉じる")).disabled(model.isBusy)
                }
            }
        }
        .interactiveDismissDisabled(model.isBusy)
        .task {
            model.openPhonePendingReview()
            if model.phoneReviewStage == .settled { await leave() }
        }
    }

    private var working: some View {
        HStack(spacing: 10) {
            ProgressView()
            Text(display.message(model.status)).inkuFont(13).frame(maxWidth: .infinity, alignment: .leading)
            Button(role: .destructive) { Task { await model.stopEveryRun() } } label: {
                Text(display.localized("停止")).frame(minWidth: 44, minHeight: 44)
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch model.phoneReviewStage {
        case .proposal:
            PipelineCompletionView(model: model, onAnswer: answer)
            // A proposal that cannot be answered must not hold the next drawing.
            if problem != nil { exits }
        case .issues:
            PipelineCompletionView(model: model)
            exits
        case .undrawable:
            Text(display.label("この指示書では描けませんでした。", "These instructions could not be drawn.")).inkuFont(16, weight: .semibold)
            if let reason = model.phoneReviewReason { Text(reason).inkuFont(14) }
            exits
        case .settled:
            EmptyView()
        }
    }

    @ViewBuilder private var exits: some View {
        VStack(spacing: 8) {
            if model.phoneReviewSavedID != nil {
                button(display.label("作品を見る", "View the work"), prominent: true) { await leave() }
            } else {
                button(redrawsPhoto ? display.label("同じ写真で描き直す", "Draw the photo again")
                       : display.label("言葉を直して描き直す", "Edit the words and draw again"), prominent: true) { await leave(redraw: true) }
                button(display.label("やめる", "Give up"), prominent: false) { await leave() }
            }
        }.disabled(model.isBusy || leaving)
    }

    @ViewBuilder private func button(_ title: String, prominent: Bool, _ action: @escaping () async -> Void) -> some View {
        let label = Text(title).frame(maxWidth: .infinity, minHeight: 44)
        if prominent { Button { Task { await action() } } label: { label }.buttonStyle(.borderedProminent) }
        else { Button { Task { await action() } } label: { label }.buttonStyle(.bordered) }
    }

    private func answer(_ approve: Bool) {
        Task {
            problem = await model.answerPhoneReview(approve: approve)
            guard problem == nil else { return }
            switch model.phoneReviewStage {
            case .settled: await leave()
            // Declining keeps the saved instructions and their work: nothing is left to look at.
            case .undrawable where !approve && model.phoneReviewSavedID != nil: await leave()
            default: break
            }
        }
    }

    private func leave(redraw: Bool = false) async {
        guard !leaving else { return }
        leaving = true
        if let work = await model.finishPhoneReview() { onOutcome(.work(work.id)) }
        else if redraw { onOutcome(.redraw) }
        else if redrawsPhoto { model.dismissPhoneFailure() }
        dismiss()
    }
}
