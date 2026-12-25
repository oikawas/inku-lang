import SwiftUI

struct InkuCoveredView: ViewModifier {
    let covered: Bool
    var hidden = false
    func body(content: Content) -> some View {
        content.opacity(hidden ? 0 : 1)
            .allowsHitTesting(!covered)
            .accessibilityHidden(covered)
            .environment(\.inkuTooltipsCovered, covered)
    }
}

extension View {
    /// Hides from VoiceOver only while `hidden`. `accessibilityHidden(false)` is not the same as leaving it out: it
    /// shows what the views inside hide themselves.
    func accessibilityHiddenWhile(_ hidden: Bool) -> some View { accessibilityHidden(true, isEnabled: hidden) }
}
