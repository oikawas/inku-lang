import SwiftUI

/// The two languages of the examples, the screen's first (Web `.example-languages`, `.export-section-tabs`).
private struct ExampleLanguageTabs: View {
    let display: DisplaySettings
    @Binding var chosen: ExampleLanguage
    /// What follows the language's name.
    var note: (ExampleLanguage) -> String = { _ in "" }
    var focus: FocusState<ExampleTextsSettingsView.Focus?>.Binding?

    var body: some View {
        WrappingHStack(spacing: 4, fitsItems: true) {
            ForEach(ExampleLanguage.ordered(screen: display.preferences.language), id: \.self) { language in
                if let focus { tab(language).focused(focus, equals: .tab(language)) } else { tab(language) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(display.webCopy("examplesLanguageLabel", "例文の言語"))
    }

    private func tab(_ language: ExampleLanguage) -> some View {
        let active = chosen == language
        return Button { chosen = language } label: {
            Text(language.name(display) + note(language))
                .inkuFont(14, weight: active ? .semibold : .regular)
                .foregroundStyle(active ? Color.primary : Color.secondary)
                .padding(.horizontal, 14).padding(.vertical, 6).frame(minHeight: 36).inkuPhoneTarget()
                .overlay(alignment: .bottom) { Rectangle().fill(active ? Color.accentColor : Color.clear).frame(height: 2) }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}

/// The list the Examples button opens (Web ExamplePicker.svelte). Choosing a text puts it in the description; nothing
/// is drawn. The caller closes it.
@MainActor struct ExamplePickerView: View {
    let display: DisplaySettings
    let examples: ExampleTexts
    let onChoose: (String) -> Void
    let onEdit: () -> Void
    let onClose: () -> Void
    @State private var chosen: ExampleLanguage
    @State private var listHeight = CGFloat.infinity
    @FocusState private var closeFocused: Bool
    @Environment(\.inkuPhoneLayout) private var phone

    init(display: DisplaySettings, examples: ExampleTexts, onChoose: @escaping (String) -> Void,
         onEdit: @escaping () -> Void, onClose: @escaping () -> Void) {
        self.display = display; self.examples = examples
        self.onChoose = onChoose; self.onEdit = onEdit; self.onClose = onClose
        _chosen = State(initialValue: ExampleLanguage.ordered(screen: display.preferences.language)[0])
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 16) {
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 8) { InkuIcon(heading: .btnExamples); Text(display.webCopy("examplesTitle", "例文")) }
                        .inkuFont(18, weight: .semibold)
                        .accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
                    Text(hint).inkuFont(13).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                InkuCloseButton(label: display.localized("閉じる"), action: onClose).inkuPhoneTarget()
                    .focusable().focused($closeFocused)
                    .keyboardShortcut(.cancelAction)
            }
            .padding(.horizontal, 20).padding(.top, 18).padding(.bottom, 14)
            ExampleLanguageTabs(display: display, chosen: $chosen).padding(.horizontal, 20)
            ScrollView {
                VStack(spacing: 8) {
                    ForEach(Array(texts.enumerated()), id: \.offset) { _, text in
                        Button { onChoose(text) } label: { Text(text) }.buttonStyle(ExampleTextButtonStyle())
                    }
                    if texts.isEmpty {
                        Text(display.webCopy("examplesEmpty", "この言語の例文はありません。「例文を編集」で追加できます。"))
                            .inkuFont(13).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .padding(.horizontal, 20).padding(.vertical, 12)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { listHeight = $0 }
            }
            // Another language starts at its top.
            .id(chosen)
            .frame(maxHeight: phone ? .infinity : listHeight)
            HStack {
                Spacer()
                Button(action: onEdit) { InkuIconLabel(icon: .btnChange, title: display.webCopy("examplesEdit", "例文を編集")) }
                    .buttonStyle(InkuGhostButtonStyle(phoneTarget: true))
            }
            .padding(.horizontal, 20).padding(.vertical, 12)
            .overlay(alignment: .top) { Rectangle().fill(InkuColor.border).frame(height: 1) }
        }
        .onAppear { examples.load(); closeFocused = true }
    }

    private var texts: [String] { examples.saved[chosen] ?? [] }
    private var hint: String {
        phone ? display.label("選ぶと「作る」の記述に入ります。描き始めません。",
                              "Choosing one puts the text in the description under Create. Drawing does not start.")
            : display.webCopy("examplesPickerHint", "選ぶと「新規作成」と同じく新しい作品になり、記述に入ります。描き始めません。")
    }
}

/// Web `.example-text`: the whole text in a bordered plate, as wide as the list.
private struct ExampleTextButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { Face(configuration: configuration) }

    private struct Face: View {
        let configuration: Configuration
        @State private var hovering = false

        var body: some View {
            let lit = hovering || configuration.isPressed
            configuration.label
                .inkuFont(14).lineSpacing(5).multilineTextAlignment(.leading).foregroundStyle(Color.primary)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, 10).padding(.horizontal, 12)
                .background(RoundedRectangle(cornerRadius: 4).fill(lit ? InkuColor.bg2 : InkuColor.panel))
                .overlay(RoundedRectangle(cornerRadius: 4).stroke(lit ? InkuColor.border2 : InkuColor.border))
                .contentShape(Rectangle())
                .onHover { hovering = $0 }
        }
    }
}

/// The settings' page (Web ExampleTextsSettings.svelte): the texts are rewritten, added, removed and put in order here,
/// and kept only when Save is pressed.
@MainActor struct ExampleTextsSettingsView: View {
    enum Focus: Hashable { case tab(ExampleLanguage), up(Int), down(Int), add, save }

    let display: DisplaySettings
    let examples: ExampleTexts
    @State private var chosen: ExampleLanguage
    @State private var textFocus: (row: Int, request: UUID)?
    /// Written in with the on-screen keyboard up: on an iPhone the save row would leave the text two lines.
    @State private var writingOnScreen = false
    @FocusState private var focus: Focus?
    @Environment(\.inkuPhoneLayout) private var phone

    init(display: DisplaySettings, examples: ExampleTexts) {
        self.display = display; self.examples = examples
        _chosen = State(initialValue: ExampleLanguage.ordered(screen: display.preferences.language)[0])
    }

    private var rows: [ExampleRow] { examples.rows?[chosen] ?? [] }

    var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        ExampleLanguageTabs(display: display, chosen: $chosen,
                                            note: { examples.changed($0) ? display.inParentheses(display.webCopy("settingsExportTemplateUnsaved", "未保存の変更")) : "" },
                                            focus: $focus)
                        list
                        WrappingHStack(spacing: 8, fitsItems: true) {
                            Button(display.webCopy("examplesAdd", "例文を追加")) { add(proxy) }
                                .focused($focus, equals: .add)
                                .disabled(rows.count >= ExampleTexts.limits.count || examples.saving)
                            Button(display.webCopyFormat("examplesPutBack", "%@を初期の例文に戻す", chosen.name(display))) {
                                examples.putBack(chosen)
                                focusAfterPress()
                            }
                            .disabled(examples.isFirst(chosen) || examples.saving)
                        }
                        .buttonStyle(InkuGhostButtonStyle(phoneTarget: true))
                    }
                    .padding(.horizontal, phone ? 16 : 24).padding(.vertical, 18)
                }
            }
            if !(phone && writingOnScreen) { saveBar }
        }
        .environment(\.inkuEditorKeyboardEditing, { if writingOnScreen != $0 { writingOnScreen = $0 } })
        .inkuOnScreenKeyboardHidden { writingOnScreen = false }
        .onAppear { examples.load(); examples.startEditing() }
    }

    @ViewBuilder private var list: some View {
        Text(display.webCopyFormat("examplesListLabel", "%@の例文（%@ / %@件）", chosen.name(display), rows.count, ExampleTexts.limits.count))
            .inkuFont(14, weight: .semibold).accessibilityAddTraits(.isHeader)
        Text(display.label("日本語と英語は別々の一覧です。「保存」を押すと、この端末の例文になります。空の欄は保存しません。",
                           "Japanese and English are separate lists. Press Save to keep them on this device. Empty boxes are not saved."))
            .inkuFont(13).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        VStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                rowView(row, number: index + 1).id(row.id)
            }
        }
        if rows.isEmpty { Text(display.webCopy("examplesNone", "例文はありません。")).inkuFont(13).foregroundStyle(.secondary) }
    }

    private func rowView(_ row: ExampleRow, number: Int) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Text(String(number)).inkuFont(12).monospacedDigit().foregroundStyle(.secondary)
                .frame(minWidth: 22, alignment: .trailing).padding(.top, 9).accessibilityHidden(true)
            // The iPhone has no room for the buttons beside the text.
            let layout = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4)) : AnyLayout(HStackLayout(alignment: .top, spacing: 10))
            layout {
                VStack(alignment: .leading, spacing: 4) {
                    editor(row, number: number)
                    if examples.tooLong(row) {
                        Text(display.webCopyFormat("examplesTooLong", "長すぎます。%@字までにしてください。", ExampleTexts.limits.text))
                            .inkuFont(12).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
                    }
                }
                actions(row, number: number)
            }
        }
        .padding(.vertical, 10)
        .overlay(alignment: .top) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    private func editor(_ row: ExampleRow, number: Int) -> some View {
        let language = chosen
        return InkuTextEditor(text: Binding(get: { row.text }, set: { examples.setText($0, of: row.id, in: language) }),
                              isEditable: !examples.saving, accessibilityLabel: display.webCopyFormat("examplesTextLabel", "例文 %@", number),
                              style: .description, marks: { _ in [] }, marksKey: InkuEditorMarksKey.none, growsToFit: true,
                              focusRequest: textFocus?.row == row.id ? textFocus?.request : nil)
            .background(InkuColor.panel, in: RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(examples.tooLong(row) ? Color.red : InkuColor.border2))
    }

    private func actions(_ row: ExampleRow, number: Int) -> some View {
        let up = display.webCopyFormat("examplesMoveUp", "例文 %@ を上へ", number)
        let down = display.webCopyFormat("examplesMoveDown", "例文 %@ を下へ", number)
        return HStack(spacing: 4) {
            Button { move(row.id, by: -1) } label: { InkuIcon(name: .navArrowLeft).rotationEffect(.degrees(90)) }
                .focused($focus, equals: .up(row.id)).disabled(number == 1 || examples.saving)
                .accessibilityLabel(up).inkuTooltip(display.tooltipValue(up))
            Button { move(row.id, by: 1) } label: { InkuIcon(name: .navArrowRight).rotationEffect(.degrees(90)) }
                .focused($focus, equals: .down(row.id)).disabled(number == rows.count || examples.saving)
                .accessibilityLabel(down).inkuTooltip(display.tooltipValue(down))
            Button(display.webCopy("settingsExportTemplateDelete", "削除")) { remove(row.id) }
                .disabled(examples.saving)
                .accessibilityLabel(display.webCopyFormat("examplesRemove", "例文 %@ を削除", number))
        }
        .buttonStyle(InkuGhostButtonStyle(phoneTarget: true))
    }

    /// Below the scrolled texts, so that Save stays in sight and says when there is something to save.
    private var saveBar: some View {
        WrappingHStack(spacing: 8, fitsItems: true) {
            Button {
                InkuEditorComposition.commitAll()
                Task { await examples.save(); announce(); focusAfterPress() }
            } label: { InkuIconLabel(icon: .btnSave, title: display.webCopy("settingsExportTemplateSave", "保存")) }
                .buttonStyle(InkuGhostButtonStyle(prominent: true, phoneTarget: true))
                .focused($focus, equals: .save)
                .disabled(!examples.canSave)
            Button(display.webCopy("settingsExportTemplateReset", "変更を戻す")) { examples.discard(); focusAfterPress() }
                .buttonStyle(InkuGhostButtonStyle(phoneTarget: true))
                .disabled(!examples.dirty || examples.saving)
            if let message {
                Text(message).inkuFont(13).foregroundStyle(examples.saveError == nil ? Color.secondary : Color.red)
                    .fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
            }
        }
        .padding(.horizontal, phone ? 16 : 24).padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(InkuColor.bg)
        .overlay(alignment: .top) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    private var message: String? {
        if let reason = examples.saveError {
            return display.webCopy("examplesSaveFailed", "例文を保存できませんでした。") + " " + reason
        }
        if examples.dirty { return display.webCopy("examplesUnsaved", "未保存の変更があります。「保存」で反映します。") }
        return examples.justSaved ? display.webCopy("examplesSaved", "例文を保存しました。") : nil
    }

    private func announce() { if let message { AccessibilityNotification.Announcement(message).post() } }

    // MARK: - Where the focus goes

    private func add(_ proxy: ScrollViewProxy) {
        guard let id = examples.add(chosen) else { return }
        textFocus = (id, UUID())
        // The new box is laid out first.
        Task { withAnimation { proxy.scrollTo(id, anchor: .bottom) } }
    }

    private func remove(_ id: Int) {
        guard let at = rows.firstIndex(where: { $0.id == id }) else { return }
        examples.remove(id, in: chosen)
        if rows.isEmpty { focus = .add; return }
        #if os(macOS)
        // On iOS the box would bring up the on-screen keyboard.
        textFocus = (rows[min(at, rows.count - 1)].id, UUID())
        #endif
    }

    /// The button pressed keeps the focus where its row goes; at an end the other one takes it.
    private func move(_ id: Int, by step: Int) {
        examples.move(id, by: step, in: chosen)
        let first = rows.first?.id == id, last = rows.last?.id == id
        focus = step < 0 ? (first ? .down(id) : .up(id)) : (last ? .up(id) : .down(id))
    }

    /// A button that switches itself off would drop the focus: Save takes it, or the open language.
    private func focusAfterPress() { focus = examples.canSave ? .save : .tab(chosen) }
}
