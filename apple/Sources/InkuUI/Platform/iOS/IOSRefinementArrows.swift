#if os(iOS)
import SwiftUI

/// The left and right arrows of a hardware keyboard while an option is compared. The comparison takes the focus when it
/// opens and at each step, so the history strip behind the dialog has none; a field being written in keeps its own keys.
struct IOSRefinementArrows: ViewModifier {
    let shown: String
    let step: (Int) -> Void
    @FocusState private var focused: Bool

    func body(content: Content) -> some View {
        content.focusable().focusEffectDisabled().focused($focused)
            .onKeyPress(keys: [.leftArrow, .rightArrow]) { press in
                guard press.modifiers.isDisjoint(with: [.option, .control, .command]) else { return .ignored }
                step(press.key == .leftArrow ? -1 : 1)
                return .handled
            }
            .onChange(of: shown, initial: true) { focused = true }
    }
}
#endif
