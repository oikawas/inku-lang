import InkuPersistence
import SwiftUI

/// The heading over instructions and its buttons: one row while every word fits, else the buttons under the heading,
/// and one under the other where even they do not fit beside each other.
struct InstructionsHeadingRow<Title: View, Buttons: View>: View {
    var alignment = VerticalAlignment.firstTextBaseline
    @ViewBuilder let title: Title
    @ViewBuilder let buttons: Buttons

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: alignment) { title.fixedSize(); Spacer(minLength: 4); buttons.fixedSize() }
            VStack(alignment: .leading, spacing: 6) { title; WrappingHStack(spacing: 8) { buttons } }
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// The instructions that belong to no work: what the author had unfinished when the work shown went away, or a drawing
/// that ended without one. Drawing them makes a new work without a parent.
@MainActor
struct LooseInstructionsBox: View {
    @Bindable var model: AppModel
    let disabled: Bool
    let onNewDDL: (() -> Void)?
    let onOpenEditor: () -> Void
    @State private var rangeStatus = RangeEditorStatus()

    private var text: String { model.looseInstructions?.text ?? "" }
    private var editable: Bool { !disabled && !model.isBusy }
    private var invalidSource: Bool { rangeStatus.invalid || CompositionRanges.scan(text).contains { $0.bounds == nil } }

    var body: some View {
        let display = model.display
        VStack(alignment: .leading, spacing: 8) {
            InstructionsHeadingRow {
                InkuIconLabel(icon: .labelDdl, title: display.localized("指示書")).inkuFont(12, weight: .semibold)
            } buttons: {
                if let onNewDDL {
                    Button(action: onNewDDL) { InkuIconLabel(icon: .btnDdlNew, title: display.webCopy("ddlNewButton", "指示書を新規作成")) }
                        .buttonStyle(InkuGhostButtonStyle()).disabled(disabled)
                        .inkuTooltip(display.tooltip("記述を介さず、指示書を直接書いて独立した作品として描画します", serverKey: "tooltipDdlNew"))
                }
                Button(action: onOpenEditor) { InkuIconLabel(icon: .btnDdlEditor, title: display.localized("指示書エディタ")) }
                    .buttonStyle(InkuGhostButtonStyle()).disabled(!editable)
            }
            InkuTextEditor(text: Binding(get: { text }, set: { model.setLooseInstructions($0) }), isEditable: editable,
                           accessibilityLabel: display.webCopy("ddlEditorInstructions", "指示書"), style: .ddlCompact,
                           marks: { [highlighter = model.ddlHighlighter] in highlighter.marks($0) },
                           marksKey: .ddlRevision(model.saijikiRevision, 0, false), rangeTable: CompositionRanges.table,
                           onRangeStatus: { rangeStatus = $0; model.rangePreview = $0.preview }, completions: model.ddlCompletions)
                .frame(minHeight: 100, maxHeight: 220)
                .overlay(alignment: .leading) { Rectangle().fill(.quaternary).frame(width: 2) }
            if invalidSource {
                Text(display.localized("横1/3〜2/3、縦2/3〜1 の形で、0〜1の数を、始まりを終わりより小さく書いてください。「-」「－」も使えます。枠は最後の有効な範囲です"))
                    .inkuFont(12).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            HStack {
                Spacer(minLength: 0)
                Button { Task { await model.drawLooseInstructions() } } label: {
                    InkuIconLabel(icon: .btnReplayDdl, title: display.localized("指示書から描画"))
                }
                .buttonStyle(InkuGhostButtonStyle())
                .disabled(!editable || !DDLSource.hasBody(text) || invalidSource || rangeStatus.composing)
            }
        }
        .onDisappear { model.rangePreview = nil }
    }
}
