import SwiftUI

/// One question before something is lost (Web `Confirmation`): what is asked, the button that goes on, the one that
/// stays, and at times a third.
struct InkuConfirmation: Equatable {
    enum Answer: Equatable { case run, stay, secondary }

    var heading: String
    var message: String
    /// The button that goes on, such as "捨てて移る".
    var runLabel: String
    /// Going on loses something: its button is red.
    var destructive = false
    /// The way back, where "キャンセル" does not say what stays.
    var stayLabel: String?
    /// A third way, such as "下書きを保存して閉じる".
    var secondaryLabel: String?
}

/// Asks one question at a time in the window or sheet that carries `.inkuConfirmation(_:display:)`. A sheet needs a
/// confirmer of its own: a question asked in the window behind it is not seen.
@MainActor
@Observable
final class InkuConfirmer {
    /// The last question asked; its words stay while the window closes.
    private(set) var question: InkuConfirmation?
    private(set) var isAsking = false
    @ObservationIgnored private var reply: CheckedContinuation<InkuConfirmation.Answer, Never>?
    @ObservationIgnored private var asked = 0

    /// Waits for the author's answer. A second question while one is open is not shown and stays.
    func ask(_ question: InkuConfirmation) async -> InkuConfirmation.Answer {
        guard !isAsking else { return .stay }
        asked += 1
        self.question = question
        isAsking = true
        return await withCheckedContinuation { reply = $0 }
    }

    /// One question takes one answer, however many ways of closing report it.
    func answer(_ answer: InkuConfirmation.Answer) {
        guard isAsking else { return }
        isAsking = false
        let waiting = reply
        reply = nil
        waiting?.resume(returning: answer)
    }

    /// The window closed. A pressed button may report itself after this, and it is the answer.
    func closed() {
        let closing = asked
        Task { if asked == closing { answer(.stay) } }
    }
}

private struct InkuConfirmationModifier: ViewModifier {
    let confirmer: InkuConfirmer
    let display: DisplaySettings

    func body(content: Content) -> some View {
        content
            .alert(confirmer.question?.heading ?? "",
                   isPresented: Binding(get: { confirmer.isAsking }, set: { if !$0 { confirmer.closed() } }),
                   presenting: confirmer.question) { question in
                // Return and Escape both stay (Web ConfirmDialog.svelte puts the focus on this button).
                Button(question.stayLabel ?? display.webCopy("confirmCancel", "キャンセル"), role: .cancel) { confirmer.answer(.stay) }
                    .keyboardShortcut(.defaultAction)
                Button(question.runLabel, role: question.destructive ? .destructive : nil) { confirmer.answer(.run) }
                if let secondary = question.secondaryLabel {
                    Button(secondary) { confirmer.answer(.secondary) }
                }
            } message: { question in
                Text(question.message)
            }
            #if os(macOS)
            .modifier(MacConfirmationEscape(isActive: confirmer.isAsking) { confirmer.answer(.stay) })
            #endif
            .onDisappear { confirmer.answer(.stay) }
    }
}

extension View {
    /// Shows the questions of `confirmer` over this window or sheet.
    func inkuConfirmation(_ confirmer: InkuConfirmer, display: DisplaySettings) -> some View {
        modifier(InkuConfirmationModifier(confirmer: confirmer, display: display))
    }
}
