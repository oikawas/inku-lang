import InkuHost
import InkuPersistence
import SwiftUI

/// DdlEditorDialog.svelte: a fixed target preview beside the editor, with all drawing controls below it.
@MainActor
struct DdlEditorDialogLayout<Footer: View>: View {
    @Bindable var model: AppModel
    let title: String
    let subtitle: String
    let work: SavedWork?
    var pluginWorkID: String? = nil
    let placement: PlacementDraft
    var imported: DDLPackageImport?
    @Binding var text: String
    @Binding var insertion: InkuEditorInsertion?
    let disabled: Bool
    let onClose: () -> Void
    let onRangeBlocked: (Bool) -> Void
    /// The text was drawn by a control beside the editor, before the window closes.
    var onDrawn: () -> Void = {}
    @ViewBuilder let footer: () -> Footer
    @Environment(\.inkuPhoneLayout) private var phone
    @State private var preview: CompositionRanges.Preview?
    @Environment(\.dismiss) private var dismiss
    @State private var keyboardEditing = false
    private var keyboardLayout: DdlEditorKeyboardLayout { DdlEditorKeyboardLayout(phone: phone, keyboardEditing: keyboardEditing) }

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 16) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(title).inkuFont(16, weight: .medium)
                    Text(subtitle).inkuFont(12).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                Button(action: onClose) { InkuIcon(name: .btnClose).frame(minWidth: 26, minHeight: 26).inkuPhoneTarget() }
                    .buttonStyle(InkuGhostButtonStyle())
                    .accessibilityLabel(model.display.localized("閉じる")).disabled(disabled)
            }.padding(.horizontal, 18).padding(.vertical, 14)
            Divider()
            GeometryReader { geometry in
                if geometry.size.width > 760 {
                    HStack(alignment: .top, spacing: 16) {
                        editor
                        artworkPreview(compact: false).frame(width: min(210, geometry.size.width * 0.24))
                    }
                } else {
                    VStack(alignment: .leading, spacing: 8) {
                        editor
                        if phone {
                            if !keyboardLayout.hidesPreview { phonePreview(width: geometry.size.width) }
                        } else {
                            artworkPreview(compact: true).frame(height: 80)
                        }
                    }
                }
            }.padding(.horizontal, 18).padding(.vertical, 14)
            if !keyboardLayout.hidesFooter {
                Divider()
                footer().padding(.horizontal, 18).padding(.top, 10).padding(.bottom, 14)
            }
        }
        .background(InkuColor.panel)
        .canvasFitConfirmation(model: model, presentation: .editor)
        .inkuDialogFrame(minWidth: 620, idealWidth: 1360, minHeight: 480, idealHeight: 940)
    }

    private var editor: some View {
        DdlEditorPane(model: model, placement: placement, work: work, imported: imported, finished: { onDrawn(); dismiss() }, pluginWorkID: pluginWorkID, text: $text, disabled: disabled, insertion: $insertion,
            onRangeBlocked: onRangeBlocked, onRangePreview: { preview = $0 }, keyboardEditing: $keyboardEditing)
    }

    /// The iPhone's row under the editor: a small preview beside the hint.
    func phonePreview(width: CGFloat) -> some View {
        HStack(alignment: .top, spacing: 10) {
            previewImage(width: min(100, width * 0.25), height: 72)
            previewHint
        }
        .inkuFont(12).foregroundStyle(.secondary)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, minHeight: 80, alignment: .topLeading)
    }

    private func artworkPreview(compact: Bool) -> some View {
        GeometryReader { geometry in
            Group {
                if compact {
                    HStack(alignment: .top, spacing: 10) { previewImage(width: min(100, geometry.size.width * 0.25), height: 72); previewHint }
                } else {
                    VStack(alignment: .leading, spacing: 8) { previewImage(width: geometry.size.width, height: 150); previewHint }
                }
            }.inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .topLeading)
        }
    }

    private var previewHint: some View {
        Text(model.display.webCopy("ddlEditorRangeHint", "下線の名前を押すか、カーソルを入れると数を編集できます。範囲から離れると名前が数に合わせて変わります。"))
    }

    @ViewBuilder private func previewImage(width: CGFloat, height: CGFloat) -> some View {
        if let work {
            let ratio = work.renderCanvasAspectRatio ?? 1
            let imageWidth = min(width, height * ratio)
            let imageHeight = imageWidth / ratio
            // The preview already has the paper aspect ratio. Avoid the library tile's inset
            // so the visible paper and the drag coordinate space have the same edges.
            ArtworkThumbnail(work: work, thumbnails: model.thumbnails, fills: true)
                .frame(width: imageWidth, height: imageHeight).clipped()
                .overlay {
                    if placement.visible {
                        PlacementOverlay(draft: placement, paper: CGRect(x: 0, y: 0, width: imageWidth, height: imageHeight), text: $text, thumbnail: true).clipped()
                    } else if let preview, preview.bounds.count == 4 {
                        let bounds = preview.bounds
                        Rectangle().stroke(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: preview.invalid ? [2, 3] : [6, 4]))
                            .frame(width: imageWidth * (bounds[2] - bounds[0]), height: imageHeight * (bounds[3] - bounds[1]))
                            .position(x: imageWidth * (bounds[0] + bounds[2]) / 2, y: imageHeight * (bounds[1] + bounds[3]) / 2)
                            .allowsHitTesting(false)
                    }
                }
                .accessibilityLabel(model.display.webCopy("ddlEditorArtwork", "編集する作品"))
        } else if placement.visible {
            let canvas = model.canvases.first { $0.id == model.canvasID }
            let ratio = CGFloat(canvas?.widthRatio ?? 1) / max(1, CGFloat(canvas?.heightRatio ?? 1))
            let size = min(width, height * ratio)
            Color.white.frame(width: size, height: size / ratio)
                .overlay {
                    PlacementOverlay(draft: placement, paper: CGRect(x: 0, y: 0, width: size, height: size / ratio), text: $text, thumbnail: true).clipped()
                }
        } else {
            Text(model.display.webCopy("ddlEditorNoArtwork", "描画後に作品が表示されます"))
        }
    }
}

/// iPhone, while the keyboard is up over the DDL editor (2026-12-11): only what is being written stays. The title, the
/// toolbar and 「N 行・N 文字」 stay; the preview row, the fixed footer and the saijiki go, and the editor takes the
/// height they leave. The ✓ key closes the keyboard and brings them back. An iPad and the Mac keep their layout.
struct DdlEditorKeyboardLayout: Equatable {
    var hidesPreview = false
    var hidesFooter = false
    var hidesVocabulary = false
    var fillsEditor = false

    init(phone: Bool, keyboardEditing: Bool) {
        let writing = phone && keyboardEditing
        hidesPreview = writing
        hidesFooter = writing
        hidesVocabulary = writing
        fillsEditor = writing
    }

    /// With the keyboard up, the area under the editor (unknown names, the quick guide) takes its content's height, at
    /// most a third of the visible height, and scrolls beyond it; nil keeps the usual area (at most 150 points).
    func supportHeight(content: CGFloat, viewport: CGFloat) -> CGFloat? {
        fillsEditor ? min(content, viewport / 3) : nil
    }
}

private struct InkuEditorKeyboardEditingKey: EnvironmentKey {
    static let defaultValue: (@MainActor (Bool) -> Void)? = nil
}

extension EnvironmentValues {
    /// Told whether the editor below holds the focus with the software keyboard up (iOS `BatchIOSTextView`).
    /// Set only around the DDL editor, so other editors report nothing; the Mac editor does not read it.
    var inkuEditorKeyboardEditing: (@MainActor (Bool) -> Void)? {
        get { self[InkuEditorKeyboardEditingKey.self] }
        set { self[InkuEditorKeyboardEditingKey.self] = newValue }
    }
}

@MainActor
struct DdlDialogFooter<Conditions: View, Actions: View>: View {
    @ViewBuilder let conditions: () -> Conditions
    @ViewBuilder let actions: () -> Actions

    @Environment(\.inkuPhoneLayout) private var phone

    var body: some View {
        if phone {
            VStack(alignment: .leading, spacing: 10) {
                conditions().frame(maxWidth: .infinity, alignment: .leading)
                actions().frame(maxWidth: .infinity, alignment: .trailing)
            }
        } else {
            wideFooter
        }
    }

    private var wideFooter: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .bottom, spacing: 18) {
                conditions().frame(minWidth: 240, maxWidth: .infinity, alignment: .leading)
                Spacer(minLength: 0)
                actions().fixedSize(horizontal: true, vertical: false)
            }
            VStack(alignment: .leading, spacing: 10) {
                conditions().frame(maxWidth: .infinity, alignment: .leading)
                actions().frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
    }
}
