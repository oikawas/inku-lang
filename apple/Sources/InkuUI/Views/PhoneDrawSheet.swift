import InkuHost
import SwiftUI

/// The window that takes the words of the next work, or leads to the camera. What was typed stays when it closes.
@MainActor struct PhoneDrawSheet: View {
    @Bindable var model: AppModel
    let onCamera: () -> Void
    let onDraw: () -> Void
    @Environment(\.dismiss) private var dismiss
    @FocusState private var focused: Bool
    private var display: DisplaySettings { model.display }

    var body: some View {
        VStack(spacing: 8) {
            HStack {
                Button { dismiss() } label: {
                    Text(display.label("やめる", "Cancel")).inkuFont(14).foregroundStyle(.secondary)
                        .frame(minWidth: 46, minHeight: 46).contentShape(Rectangle())
                }
                Spacer()
                Button(action: onCamera) {
                    InkuIcon(name: .btnCamera).inkuFont(20).frame(width: 46, height: 46).contentShape(Rectangle())
                }.accessibilityLabel(display.label("写真から", "From a photo"))
            }.buttonStyle(.plain)
            TextEditor(text: $model.phoneDrawText)
                .inkuFont(20.6, design: .serif).lineSpacing(8)
                .scrollContentBackground(.hidden)
                .focused($focused)
                .accessibilityLabel(display.localized("記述"))
                .overlay(alignment: .topLeading) {
                    if model.phoneDrawText.isEmpty {
                        Text(display.label("見たもの、思い出したことを短い言葉で", "Something you saw or remembered, in a few words"))
                            .inkuFont(20.6, design: .serif).lineSpacing(8).foregroundStyle(.tertiary)
                            .padding(.horizontal, 5).padding(.vertical, 8)
                            .allowsHitTesting(false).accessibilityHidden(true)
                    }
                }
            HStack {
                DescriptionMeterView(model: model, text: model.phoneDrawText)
                Spacer()
                Button(action: onDraw) {
                    Text(display.localized("描く")).modifier(PhoneMainButtonLabel(height: 52, padding: 38))
                }
                .buttonStyle(.plain)
                .disabled(!DescriptionLabels.hasDrawableText(model.phoneDrawText))
            }
        }
        .padding(.horizontal, 22).padding(.top, 16).padding(.bottom, 12)
        .background(InkuColor.panel)
        .inkuPhoneWordSheet()
        .onAppear { focused = true }
    }
}

/// The one filled button of an iPhone screen: "作る" on the library, "描く" in its window.
struct PhoneMainButtonLabel: ViewModifier {
    let height: CGFloat
    let padding: CGFloat
    @Environment(\.isEnabled) private var enabled

    func body(content: Content) -> some View {
        content.inkuFont(15, weight: .semibold).foregroundStyle(InkuColor.bg)
            .padding(.horizontal, padding).frame(minHeight: height)
            .background(Color.primary, in: Capsule()).contentShape(Capsule())
            .opacity(enabled ? 1 : 0.35)
    }
}
