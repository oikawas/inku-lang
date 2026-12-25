import SwiftUI

/// Web `.close-btn` (+page.svelte): the × that closes a dialog or a sheet, a 30 square without a border, in the
/// secondary colour, filled and darkened under the pointer. `label` is what a screen reader says ("設定を閉じる").
/// The iPhone's sheets keep the bare × they had.
@MainActor
struct InkuCloseButton: View {
    let label: String
    let action: () -> Void
    @Environment(\.inkuPhoneLayout) private var phone

    init(label: String, action: @escaping () -> Void) {
        assert(!label.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, "a close button needs a name")
        self.label = label
        self.action = action
    }

    var body: some View {
        let button = Button(action: action) { InkuIcon(name: .btnClose) }.accessibilityLabel(label)
        if phone { button.buttonStyle(.plain) } else { button.buttonStyle(InkuCloseButtonStyle()) }
    }
}

struct InkuCloseButtonStyle: ButtonStyle {
    static let side: CGFloat = 30

    func makeBody(configuration: Configuration) -> some View { Face(configuration: configuration) }

    private struct Face: View {
        let configuration: Configuration
        @Environment(\.isEnabled) private var isEnabled
        @State private var hovering = false

        var body: some View {
            let lit = isEnabled && (hovering || configuration.isPressed)
            configuration.label
                .foregroundStyle(lit ? Color.primary : Color.secondary)
                .frame(width: InkuCloseButtonStyle.side, height: InkuCloseButtonStyle.side)
                .background(RoundedRectangle(cornerRadius: 4).fill(lit ? InkuColor.bg2 : Color.clear))
                .contentShape(Rectangle())
                .opacity(isEnabled ? 1 : 0.55)
                .onHover { hovering = $0 }
        }
    }
}
