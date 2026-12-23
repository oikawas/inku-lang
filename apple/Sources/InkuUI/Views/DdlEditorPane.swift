import SwiftUI
import InkuHost
import InkuPersistence

/// Web `DdlEditor.svelte`: the language the DDL is read in, the quick-guide switch and 「N 行・N 文字」 above a
/// numbered, highlighted editor, then the names this installation does not hold and the guide.
/// The inline vocabulary inserts a chosen word at the caret, without opening another sheet.
@MainActor
struct DdlEditorPane: View {
    @Bindable var model: AppModel
    let placement: PlacementDraft
    let work: SavedWork?
    let imported: DDLPackageImport?
    let finished: () -> Void
    let pluginWorkID: String?
    @Binding var text: String
    var disabled = false
    @Binding var insertion: InkuEditorInsertion?
    @State private var showVocabulary = true
    @State private var vocabularyPick = SaijikiPick()
    @State private var showGuide = false
    @State private var pluginCalls: [PluginCall] = []
    @State private var pluginCallsRevision = 0
    @State private var pluginSource = ""
    @State private var hover = DdlHoverState()
    @State private var instructionLanguage = "ja"
    @Environment(\.inkuPhoneLayout) private var phone
    @Environment(\.inkuTooltipsCovered) private var tooltipsCovered
    @State private var rangeStatus = RangeEditorStatus()
    /// The support area's own height, measured inside its scroll view while the keyboard is up (iPhone).
    @State private var supportContentHeight: CGFloat = 0
    /// Web DdlEditorDialog: an invalid range or an IME composition holds the draw back.
    var onRangeBlocked: ((Bool) -> Void)?
    var onRangePreview: ((CompositionRanges.Preview?) -> Void)?
    /// iPhone: whether the editor holds the focus with the keyboard up (`DdlEditorKeyboardLayout`).
    @Binding var keyboardEditing: Bool
    private var keyboardLayout: DdlEditorKeyboardLayout { DdlEditorKeyboardLayout(phone: phone, keyboardEditing: keyboardEditing) }
    private var invalidSource: Bool { rangeStatus.invalid || CompositionRanges.scan(text).contains { $0.bounds == nil } }
    private var highlighter: DdlHighlighter { model.ddlHighlighter.withCalls(pluginSource == text ? pluginCalls : []) }

    init(model: AppModel, placement: PlacementDraft, work: SavedWork?, imported: DDLPackageImport?,
         finished: @escaping () -> Void, pluginWorkID: String? = nil, text: Binding<String>, disabled: Bool = false, insertion: Binding<InkuEditorInsertion?>,
         onRangeBlocked: ((Bool) -> Void)? = nil, onRangePreview: ((CompositionRanges.Preview?) -> Void)? = nil,
         keyboardEditing: Binding<Bool> = .constant(false)) {
        self.placement = placement
        self.work = work
        self.imported = imported
        self.finished = finished
        self.onRangeBlocked = onRangeBlocked
        _keyboardEditing = keyboardEditing
        self.onRangePreview = onRangePreview
        self.model = model
        self.pluginWorkID = pluginWorkID
        _text = text
        self.disabled = disabled
        _insertion = insertion
    }

    private var display: DisplaySettings { model.display }
    private var english: Bool { display.preferences.language == "en" }
    private var unknownNames: [PluginCall] { pluginSource == text ? pluginCalls.filter { $0.status != "resolved" } : [] }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if phone {
                // With the keyboard up the content is the viewport's height, and the editor takes what the toolbar leaves.
                GeometryReader { viewport in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 10) {
                            toolbar
                            editorSection(minimumEditorHeight: keyboardLayout.fillsEditor ? 72 : 180, supportHeight: 150,
                                          fillsHeight: keyboardLayout.fillsEditor, viewportHeight: viewport.size.height)
                            if showVocabulary && !keyboardLayout.hidesVocabulary {
                                LazyVStack(alignment: .leading, spacing: 0, pinnedViews: [.sectionHeaders]) {
                                    Section {
                                        phoneVocabulary(.words)
                                    } header: {
                                        phoneVocabulary(.header)
                                    }
                                }
                            }
                        }
                        .frame(height: keyboardLayout.fillsEditor ? viewport.size.height : nil, alignment: .top)
                    }
                }
            } else {
                toolbar
                GeometryReader { geometry in
                    VStack(alignment: .leading, spacing: 10) {
                        editorSection(minimumEditorHeight: 80, supportHeight: min(150, geometry.size.height * 0.24))
                            .frame(height: showVocabulary ? max(160, geometry.size.height * (showGuide || !unknownNames.isEmpty ? 0.46 : 0.50)) : nil)
                        vocabulary
                    }
                }
            }
        }
        .modifier(PlacementRefresh(model: model, work: work, draft: placement, text: $text,
            blocked: disabled || invalidSource || rangeStatus.composing, imported: imported))
        .onChange(of: invalidSource || rangeStatus.composing || (work?.trashed != true && !placement.ready(text, workID: work?.id)), initial: true) { _, blocked in onRangeBlocked?(blocked) }
        .onDisappear { onRangePreview?(nil) }
        .onAppear { instructionLanguage = model.instructionLanguage(for: text) }
        .onChange(of: model.language) { _, _ in instructionLanguage = model.instructionLanguage(for: text) }
        .onChange(of: display.preferences.language) { _, _ in instructionLanguage = model.instructionLanguage(for: text) }
    }

    private func editorSection(minimumEditorHeight: CGFloat, supportHeight: CGFloat, fillsHeight: Bool = false,
                               viewportHeight: CGFloat = 0) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            editor.frame(minHeight: minimumEditorHeight, maxHeight: fillsHeight ? .infinity : nil)
            PlacementControls(model: model, work: work, draft: placement, text: $text,
                blocked: disabled || invalidSource || rangeStatus.composing, finished: finished)
            if invalidSource {
                Text(display.localized("横1/3〜2/3、縦2/3〜1 の形で、0〜1の数を、始まりを終わりより小さく書いてください。「-」「－」も使えます。枠は最後の有効な範囲です"))
                    .inkuFont(12).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            if !unknownNames.isEmpty || showGuide {
                if let height = keyboardLayout.supportHeight(content: supportContentHeight, viewport: viewportHeight) {
                    // iPhone with the keyboard up: the content's height, no reserved space; the editor takes the rest.
                    ScrollView {
                        support(guideScrolls: false)
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { supportContentHeight = $0 }
                    }
                    .frame(height: height)
                } else {
                    support(guideScrolls: true).frame(maxHeight: supportHeight)
                }
            }
        }
    }

    @ViewBuilder private var vocabulary: some View {
        if showVocabulary && !keyboardLayout.hidesVocabulary {
            SaijikiView(model: model, onInsertWord: { insertion = InkuEditorInsertion.vocabulary($0) },
                        wordLanguage: instructionLanguage, inline: true)
                .disabled(disabled)
        }
    }

    private func phoneVocabulary(_ part: SaijikiView.PhoneInlinePart) -> some View {
        SaijikiView(model: model, onInsertWord: { insertion = InkuEditorInsertion.vocabulary($0, phone: true) },
                    wordLanguage: instructionLanguage, inline: true, pick: vocabularyPick, phonePart: part)
            .disabled(disabled)
    }

    /// `.ddl-editor-toolbar`: the language label with its tooltip, the switches, and the status at the right.
    private var toolbar: some View {
        let lines = text.components(separatedBy: "\n").count
        let characters = text.utf16.count
        let layout = phone ? AnyLayout(WrappingHStack(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
        return layout {
            Text(display.localized(instructionLanguage == "ja" ? "指示書（日本語DDL）" : "指示書（英語DDL）"))
                .inkuFont(12, weight: .medium).foregroundStyle(.secondary).lineLimit(phone ? nil : 1)
                .inkuTooltip(display.tooltip("指示書はこの言語の文法で読みます。", serverKey: "tooltipDdlLang"))
            Button(display.webCopy("ddlEditorVocabulary", "歳時記の語彙")) { showVocabulary.toggle() }
                .buttonStyle(InkuGhostButtonStyle(active: showVocabulary))
                .accessibilityValue(display.localized(showVocabulary ? "オン" : "オフ"))
                .inkuTooltip(display.tooltip("選んだ語を編集中DDLのカーソル位置に挿入します。"))
            Button(display.webCopy("ddlEditorSyntaxGuideToggle", "簡易ガイド")) { showGuide.toggle() }
                .buttonStyle(InkuGhostButtonStyle(active: showGuide))
                .accessibilityValue(display.localized(showGuide ? "オン" : "オフ"))
            if !phone { Spacer(minLength: 8) }
            Text(english ? "\(lines) lines · \(characters) characters" : "\(lines) 行・\(characters) 文字")
                .inkuFont(12).monospacedDigit().foregroundStyle(.tertiary).lineLimit(phone ? nil : 1)
        }
    }

    private var editor: some View {
        ZStack(alignment: .topLeading) {
            InkuTextEditor(text: $text, isEditable: !disabled, accessibilityLabel: display.webCopy("ddlEditorInstructions", "指示書"),
                           style: .ddl, marks: { [highlighter, highlight = placement.highlight] source in
                               // Tags describe the text they were read for and vanish once it changes (Web).
                               let active = highlight.flatMap { NSMaxRange($0) <= source.utf16.count ? InkuEditorMark(range: $0, style: .compositionThing) : nil }
                               return (active.map { [$0] } ?? []) + highlighter.marks(source)
                           }, marksKey: .placement(model.saijikiRevision, pluginCallsRevision, pluginSource == text, nil, placement.highlight), insertion: $insertion,
                           reveal: Binding(get: { placement.reveal }, set: { placement.reveal = $0 }),
                           rangeTable: CompositionRanges.table, placementDraft: placement, placementWorkID: work?.id,
                           onRangeStatus: { status in
                               rangeStatus = status
                               if let span = status.placementSpan { placement.select(span: span, source: text) }
                               onRangePreview?(status.preview)
                           },
                           completions: model.ddlCompletions, onCharacterHover: { index, _ in hover.index = index
                               if let index, placement.query?.source.utf8.elementsEqual(text.utf8) == true,
                                  let row = placement.states?.rows.first(where: { NSLocationInRange(index, $0.span) }) {
                                   placement.selected = row.id
                               } })
                .environment(\.inkuEditorKeyboardEditing, { editing in
                    if keyboardEditing != editing { keyboardEditing = editing }
                })
            if text.isEmpty && !rangeStatus.composing {
                Text(display.webCopy("ddlEditPlaceholder", "背景を白で埋める。青い細い線を左下から右上へ三本引く。赤い小さな円を余白を残して配置する。"))
                    .inkuFont(14).foregroundStyle(.tertiary).lineSpacing(14 * 0.7)
                    .padding(.leading, 34 + 11).padding(.trailing, 11).padding(.top, 10)
                    .allowsHitTesting(false)
            }
        }
        .background(InkuColor.panel, in: RoundedRectangle(cornerRadius: 4))
        .overlay(alignment: .topTrailing) {
            DdlHoverPreview(hover: hover, enabled: !tooltipsCovered && display.preferences.showTooltips && pluginSource == text,
                            calls: pluginCalls, model: model, text: text)
        }
        .clipShape(RoundedRectangle(cornerRadius: 4))
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color.accentColor.opacity(0.7)))
        .task(id: [text, model.placementRecordKey, pluginWorkID ?? ""]) {
            try? await Task.sleep(for: .milliseconds(180))
            guard !Task.isCancelled else { return }
            let source = text
            instructionLanguage = model.instructionLanguage(for: source)
            let calls = await model.pluginCalls(source: source, workID: pluginWorkID)
            guard !Task.isCancelled, text == source else { return }
            pluginCalls = calls; pluginCallsRevision &+= 1; pluginSource = source
        }
    }

    /// `.ddl-editor-support`: unknown names in amber with what each would fire as, then the guide.
    /// `guideScrolls`: the guide scrolls in its own box (at most 180 points); off inside the scrolling area of the
    /// keyboard layout, which scrolls the guide with the names.
    private func support(guideScrolls: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if !unknownNames.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text(display.webCopy("ddlUnknownNameTitle", "このサーバーにない名前")).inkuFont(12, weight: .semibold)
                    ForEach(unknownNames, id: \.text) { unknown in
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Text(unknown.text).inkuFont(12, design: .monospaced).foregroundStyle(Self.unknownColor).textSelection(.enabled)
                            Text(firingHint(unknown)).inkuFont(12).foregroundStyle(.secondary)
                        }
                    }
                }
                .padding(.vertical, 6).padding(.horizontal, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Self.unknownColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 4))
                .overlay(RoundedRectangle(cornerRadius: 4).stroke(Self.unknownColor.opacity(0.42)))
            }
            if showGuide {
                Group {
                    if guideScrolls {
                        ScrollView { guideText }.frame(maxHeight: 180)
                    } else {
                        guideText
                    }
                }
                .padding(10)
                .background(InkuColor.bg2, in: RoundedRectangle(cornerRadius: 4))
            }
        }
    }

    private var guideText: some View {
        Text(display.webCopy("ddlSyntaxGuide", "指示書（DDL）簡易ガイド")).inkuFont(12).foregroundStyle(.secondary)
            .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
    }

    private static let unknownColor = Color(red: 0xbf / 255, green: 0x88 / 255, blue: 0x20 / 255)

    /// ja.ts:378-379, en.ts:378-379.
    private func firingHint(_ unknown: PluginCall) -> String {
        switch unknown.status {
        case "plugin_disabled": return english ? "This plugin is disabled." : "このプラグインは無効です。"
        case "plugin_name_mismatch":
            let suggested = unknown.suggestion ?? ""
            let name = suggested.hasPrefix("{") || suggested.hasPrefix("｛") ? suggested
                : (model.instructionLanguage(for: text) == "en" ? "{\(suggested)}" : "｛\(suggested)｝")
            return english ? "Did you mean \(name)?" : "\(name) ではありませんか。"
        case "plugin_name_ambiguous":
            return (english ? "More than one word matches: " : "複数の語に一致します：") + unknown.candidates.joined(separator: ", ")
        default: return display.webCopy("ddlUnknownNameUnregistered", "この名前は登録されていません")
        }
    }
}

@MainActor
struct PluginCallPreview: View {
    let call: PluginCall
    let model: AppModel
    let language: String
    private var japanese: Bool { model.display.preferences.language != "en" }
    private var word: PluginWord? { model.pluginWords.first { $0.id == call.qualifiedName } }
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if call.status == "resolved" {
                Text((language == "en" ? call.writtenEnglish : call.writtenJapanese) ?? word?.displayName(language: language) ?? "").inkuFont(12, weight: .semibold)
                if let word {
                    let others = Array(word.japanese.dropFirst()) + Array(word.english.dropFirst())
                    if !others.isEmpty { Text(others.joined(separator: " / ")).inkuFont(11) }
                    Text(word.kind == "object" ? model.display.label("物の語", "Object word") : model.display.label("情景の語", "Scene word")).inkuFont(11)
                }
                let note = japanese ? (word?.note ?? call.noteJapanese ?? "") : (word?.englishNote ?? call.noteEnglish ?? "")
                if !note.isEmpty { Text(note).inkuFont(11) }
                let example = language == "en" ? (word?.exampleEnglish ?? call.exampleEnglish) : (word?.exampleJapanese ?? call.exampleJapanese)
                if let example, !example.isEmpty { Text(example).inkuFont(11) }
                if call.pictureAllowed, let word, word.previewData != nil || word.previewURL != nil {
                    SaijikiPreviewView(svg: nil, imageURL: word.previewURL, imageData: word.previewData, renderer: model.renderer).frame(width: 180, height: 80)
                }
            } else {
                Text(call.text).inkuFont(12, weight: .semibold)
                Text(reason).inkuFont(11)
            }
        }
        .padding(10).frame(maxWidth: 260, alignment: .leading)
        .background(InkuColor.panel, in: RoundedRectangle(cornerRadius: 6))
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(InkuColor.border))
        .shadow(radius: 4)
    }
    private var reason: String {
        switch call.status {
        case "plugin_disabled": return japanese ? "このプラグインは無効です。" : "This plugin is disabled."
        case "plugin_name_mismatch":
            let value = call.suggestion ?? ""
            let name = value.hasPrefix("{") || value.hasPrefix("｛") ? value : (language == "en" ? "{\(value)}" : "｛\(value)｝")
            return japanese ? "\(name) ではありませんか。" : "Did you mean \(name)?"
        case "plugin_name_ambiguous": return (japanese ? "複数の語に一致します：" : "More than one word matches: ") + call.candidates.joined(separator: ", ")
        default: return japanese ? "この名前は登録されていません。" : "This name is not registered."
        }
    }
}
