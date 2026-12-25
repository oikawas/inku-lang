import SwiftUI

/// Shared by the next-work and batch condition panels. `icon` is Web `.condition-inline-label`'s dim icon (モデル,
/// 色カタログ); the work edit window, whose Web dialog has none, passes nothing.
@MainActor
struct DrawingConditionRow: View {
    let display: DisplaySettings
    let label: String
    let value: String
    let help: String
    var showsPlan = false
    var unavailable = false
    var icon: InkuIconName? = nil
    let action: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            InkuIconLabel(icon: icon, title: label, dim: true).inkuFont(12, weight: .medium).foregroundStyle(.secondary)
            Text(value).inkuFont(14).lineLimit(1).truncationMode(.middle).foregroundStyle(unavailable ? Color.red : Color.primary)
                .inkuTooltip(display.tooltipValue(value))
            Spacer(minLength: 0)
            if unavailable { Text(display.webCopy("imageVisionUnavailableShort", "画像に使えません")).inkuFont(11).foregroundStyle(.red) }
            if showsPlan {
                Link(display.webCopy("chatgptManageUsage", "利用枠を管理"), destination: display.signInUsageURL() ?? URL(string: "https://chatgpt.com/settings/usage")!)
                    .inkuFont(11).inkuTooltip(display.tooltip("ChatGPTプランの使用状況を開きます。", serverKey: "chatgptManageUsage"))
            }
            // InputPanel.svelte:316・323: `btn-change` before the word where the label has its icon; the work edit
            // window's row, which has neither on the Web, keeps the word alone.
            Button(action: action) { InkuIconLabel(icon: icon == nil ? nil : .btnChange, title: display.webCopy("editButton", "変更")) }
                .buttonStyle(InkuGhostButtonStyle()).inkuTooltip(help)
        }.frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 7)
    }
}

@MainActor
struct DrawingConditionsHeading: View {
    @Bindable var model: AppModel
    let batch: Bool
    let canvasID: String?
    var imageSelection = false
    @Binding var showPaperPicker: Bool
    @Binding var showDetails: Bool
    var hasDetails = true
    @Environment(\.inkuPhoneLayout) private var phone
    private var display: DisplaySettings { model.display }
    private var canvas: String {
        guard let canvasID else { return display.localized("未記録") }
        if imageSelection && canvasID == "image" { return display.localized("画像の縦横比を使う") }
        return model.canvases.first { $0.id == canvasID }?.label ?? canvasID
    }
    var body: some View {
        // On a narrow panel (an upright iPad) the paper takes a line of its own, so no word on it is cut.
        LibraryBarRow(wraps: true, spacing: 6, lineSpacing: 6) {
            Text(batch ? display.webCopy("batchNextConditionsLabel", "次のバッチの描画条件") : display.webCopy("nextWorkConditions", "次に描く条件"))
                .inkuFont(12).foregroundStyle(.secondary)
            paper
        }
    }

    private var paper: some View {
        HStack(spacing: 6) {
            // CanvasAspectPlugin.svelte:43 `.aspect-label`: the dim `canvas` icon before the word.
            InkuIconLabel(icon: .canvas, title: display.webCopy("canvasAspectButton", "キャンバス"), dim: true)
                .inkuFont(11).foregroundStyle(.secondary).fixedSize()
            Text(canvas).inkuFont(12).lineLimit(1).truncationMode(.middle)
            // CanvasAspectPlugin.svelte:55 (`row`): `btn-change` before the word.
            Button { showPaperPicker = true } label: { InkuIconLabel(icon: .btnChange, title: display.webCopy("editButton", "変更")) }
            .buttonStyle(InkuGhostButtonStyle()).fixedSize()
            .inkuTooltip(display.tooltip("用紙の形と意図を見て、次の作品の用紙を選びます。", serverKey: "tooltipInputCanvas"))
            .popover(isPresented: $showPaperPicker) {
                CreationPaperPicker(model: model, imageSelection: imageSelection) { showPaperPicker = false }.environment(display).inkuPopoverContent()
            }
            .accessibilityValue(canvas)
            if hasDetails {
                Button { showDetails = true } label: {
                    // Use the same text line metrics as the neighboring Change button.
                    if phone { Text("…") } else { InkuIcon(name: .btnMore) }
                }
                    .buttonStyle(InkuGhostButtonStyle(phoneTarget: true))
                    .accessibilityLabel(display.localized("生成条件の詳細"))
            }
        }
    }
}
