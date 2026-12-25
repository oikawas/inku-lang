import SwiftUI

@MainActor
public struct SaijikiView: View {
    @Bindable var model: AppModel
    private let onInsertWord: ((String) -> Void)?
    private let wordLanguage: String?
    @Environment(\.inkuPhoneLayout) private var phone
    @Environment(\.inkuTextScale) private var textScale
    private let inline: Bool
    private let onClose: (() -> Void)?
    @State private(set) var pick: SaijikiPick
    @FocusState private var focusedSelection: Selection?
    /// `header` and `words`: the vocabulary inside the iPhone's editor. `page`: the whole screen, to read.
    /// `word`: the sheet that explains one word.
    enum PhoneInlinePart { case header, words, page, word }
    private let phonePart: PhoneInlinePart?
    @State private var phoneWord: PhoneSaijikiWord?
    @ScaledMetric(relativeTo: .body) private var phonePreviewHeight: CGFloat = 108
    static let phonePreviewHeightLimit: CGFloat = 2.5

    public init(model: AppModel, onInsertWord: ((String) -> Void)? = nil, wordLanguage: String? = nil, inline: Bool = false,
                onClose: (() -> Void)? = nil) {
        self.model = model
        self.onInsertWord = onInsertWord
        self.wordLanguage = wordLanguage
        self.inline = inline
        self.onClose = onClose
        self.phonePart = nil
        _pick = State(initialValue: SaijikiPick())
    }

    init(model: AppModel, onInsertWord: ((String) -> Void)?, wordLanguage: String?, inline: Bool,
         pick: SaijikiPick, phonePart: PhoneInlinePart? = nil) {
        self.model = model
        self.onInsertWord = onInsertWord
        self.wordLanguage = wordLanguage
        self.inline = inline
        self.onClose = nil
        self.phonePart = phonePart
        _pick = State(initialValue: pick)
    }

    /// The whole iPhone screen: every word large, by category; a tap explains it.
    init(model: AppModel, onPhoneClose: @escaping () -> Void) {
        self.init(model: model, phonePart: .page, wordLanguage: nil, onClose: onPhoneClose)
    }

    /// The sheet that explains one word, over this page or the instructions.
    init(model: AppModel, phoneWord: PhoneSaijikiWord) {
        self.init(model: model, phonePart: .word, wordLanguage: phoneWord.language, onClose: nil)
        _phoneWord = State(initialValue: phoneWord)
    }

    private init(model: AppModel, phonePart: PhoneInlinePart, wordLanguage: String?, onClose: (() -> Void)?) {
        self.model = model
        self.onInsertWord = nil
        self.wordLanguage = wordLanguage
        self.inline = false
        self.onClose = onClose
        self.phonePart = phonePart
        _pick = State(initialValue: SaijikiPick())
    }

    public var body: some View {
        Group {
            if let phonePart {
                switch phonePart {
                case .header: phoneInlineHeader
                case .words: phoneInlineWords
                case .page: phonePage
                case .word: phoneWordSheet
                }
            } else if inline { inlineBody } else { fullBody }
        }
        .onChange(of: focusedSelection) { _, value in
            if let value { pick.selection = value }
        }
    }

    private var phonePage: some View {
        VStack(spacing: 0) {
            PhoneReadingBar(title: model.display.localized("歳時記"), display: model.display, onClose: { onClose?() }) { EmptyView() }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 26) {
                    ForEach(bundles.flatMap { $0.categories(in: model.saijiki) }.filter { !$0.words.isEmpty }) { category in
                        phoneCategory(categoryName(category), token: DdlTokenClass(categoryKey: category.id),
                                      words: category.words.map { (name($0), .builtin($0.id)) })
                    }
                    if !model.pluginWords.isEmpty {
                        phoneCategory("Plugin", token: .plugin,
                                      words: model.pluginWords.map { ($0.displayName(language: offeredLanguage), .plugin($0.id)) })
                    }
                }.padding(.horizontal, 22).padding(.top, 14).padding(.bottom, 80)
            }
        }
        .phoneReadingPage(model.display)
        .sheet(item: $phoneWord) { SaijikiView(model: model, phoneWord: $0) }
    }

    private func phoneCategory(_ title: String, token: DdlTokenClass, words: [(name: String, selection: Selection)]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).inkuFont(InkuTypography.phoneReadingCaption, weight: .medium).foregroundStyle(.secondary).accessibilityAddTraits(.isHeader)
            SaijikiFlowLayout(spacing: 20, lineSpacing: 2) {
                ForEach(words, id: \.selection) { word in
                    Button { phoneWord = PhoneSaijikiWord(selection: word.selection, language: offeredLanguage) } label: {
                        Text(word.name).inkuFont(20).multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(minWidth: 44, minHeight: 44, alignment: .leading).contentShape(Rectangle())
                    }.buttonStyle(.plain).foregroundStyle(InkuEditorMark.Style.token(token).textColor)
                }
            }
        }
    }

    private var phoneWordSheet: some View {
        ScrollView {
            if let selection = phoneWord?.selection, let preview = preview(for: selection) {
                let category = category(of: selection)
                VStack(alignment: .leading, spacing: 12) {
                    Text(category.map(categoryName) ?? "Plugin").inkuFont(InkuTypography.phoneReadingCaption).foregroundStyle(.secondary)
                    Text(preview.title).inkuFont(27)
                        .foregroundStyle(InkuEditorMark.Style.token(category.map { DdlTokenClass(categoryKey: $0.id) } ?? .plugin).textColor)
                        .fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                    SaijikiPreviewView(svg: preview.svg, imageURL: preview.imageURL, imageData: preview.imageData, renderer: model.renderer)
                        .frame(maxWidth: .infinity).frame(height: 140)
                    phonePreviewText(for: selection, readOnly: true)
                }.padding(.horizontal, 22).padding(.top, 28).padding(.bottom, 40)
            }
        }
        .phoneReadingPage(model.display)
        .inkuPhoneWordSheet()
    }

    private func category(of selection: Selection) -> SaijikiCategory? {
        guard case .builtin(let id) = selection else { return nil }
        return model.saijiki.first { $0.words.contains { $0.id == id } }
    }

    private func categoryName(_ category: SaijikiCategory) -> String {
        uiLanguage == "ja" ? category.name : category.englishName ?? category.name
    }

    private var phoneInlineHeader: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(copy?.text("saijikiTitle") ?? model.display.localized("歳時記")).inkuFont(12, weight: .semibold)
                Text(hint).inkuFont(11).foregroundStyle(.secondary)
            }
            Divider()
            SaijikiSelectionReader(pick: pick) { selection in phonePreview(for: selection) }
        }
        .padding(10).frame(maxWidth: .infinity, alignment: .leading)
        .background(InkuColor.bg2)
        .background(InkuColor.panel)
    }

    private var phoneInlineWords: some View {
        inlineWordGrid(columns: [GridItem(.adaptive(minimum: 140), alignment: .top)])
            .padding(.horizontal, 10).padding(.bottom, 8)
            .background(InkuColor.bg2)
    }

    private func phonePreview(for selection: Selection?) -> some View {
        let height = phonePreviewHeight * max(1, textScale / InkuTypography.phoneTextScale)
        return HStack(alignment: .top, spacing: 10) {
            if let preview = preview(for: selection) {
                let imageSide = min(120, max(1, height - 24))
                SaijikiPreviewView(svg: preview.svg, imageURL: preview.imageURL, imageData: preview.imageData, renderer: model.renderer)
                    .frame(width: imageSide, height: imageSide).id(preview.id)
                let content = phonePreviewText(for: selection)
                SaijikiPhonePreviewTextContainer { content }
            } else {
                Text(previewPlaceholder).inkuFont(13).foregroundStyle(.secondary)
            }
        }
        .padding(12).frame(maxWidth: .infinity, minHeight: height, maxHeight: selection == nil ? height : height * Self.phonePreviewHeightLimit, alignment: .topLeading)
        .background(.quaternary.opacity(0.15), in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).stroke(.quaternary))
    }

    /// `readOnly`: under the word sheet's own heading, larger, and without the note on inserting the word.
    func phonePreviewText(for selection: Selection?, readOnly: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: readOnly ? 12 : 6) {
            if let preview = preview(for: selection) {
                if !readOnly { Text(preview.title).inkuFont(14, weight: .semibold) }
                if !preview.effect.isEmpty {
                    Text(preview.effect).inkuFont(readOnly ? InkuTypography.phoneReadingBody : 13).lineSpacing(readOnly ? 6 : 0)
                        .foregroundStyle(readOnly ? AnyShapeStyle(.primary) : AnyShapeStyle(.secondary))
                }
                if !preview.example.isEmpty {
                    Text((copy?.text("saijikiPreviewExampleLabel") ?? (uiLanguage == "ja" ? "例文：" : "Example: ")) + preview.example)
                        .inkuFont(readOnly ? InkuTypography.phoneReadingBody : 12, design: .monospaced).foregroundStyle(.secondary)
                }
                if !preview.insertable, !readOnly { Text(referenceOnlyHint(selection)).inkuFont(12).foregroundStyle(.secondary) }
            }
        }.fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
    }

    private var fullBody: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 10) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(copy?.text("saijikiTitle") ?? model.display.localized("歳時記"))
                        .inkuFont(17, weight: .light)
                    Text(hint)
                        .inkuFont(10).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                if let onClose {
                    Button(action: onClose) { InkuIcon(name: .btnClose).frame(minWidth: 24, minHeight: 24).inkuPhoneTarget() }
                        .buttonStyle(.plain).foregroundStyle(.secondary)
                        .accessibilityLabel(model.display.localized("閉じる"))
                }
            }.padding(.horizontal, 18).padding(.top, 16).padding(.bottom, 12)
            Divider()
            drawerPreview.padding(.horizontal, 12).padding(.top, 8).padding(.bottom, 8)
            wordList.frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    /// The drawer keeps the paper example above its vocabulary; the editor retains its own layout.
    private var drawerPreview: some View {
        SaijikiSelectionReader(pick: pick) { selection in drawerPreview(for: selection) }
    }

    /// SaijikiDrawer.svelte `.saijiki-preview`: one height from the start, so the words below stay under the pointer
    /// whichever is pointed at. What does not fit scrolls inside.
    static func drawerPreviewHeight(textScale: Double) -> CGFloat { 62 + 164 * textScale }

    private func drawerPreview(for selection: Selection?) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if let preview = preview(for: selection) {
                SaijikiPreviewView(svg: preview.svg, imageURL: preview.imageURL, imageData: preview.imageData, renderer: model.renderer)
                    .frame(height: 92).inkuFixedWidth(216).frame(maxWidth: .infinity).id(preview.id)
                ScrollView {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(preview.title).inkuFont(13, weight: .semibold)
                        if !preview.effect.isEmpty { Text(preview.effect).inkuFont(11).foregroundStyle(.secondary) }
                        if !preview.example.isEmpty {
                            Text(model.display.webCopy("saijikiPreviewExampleLabel", "例文：") + preview.example)
                                .inkuFont(10).foregroundStyle(.secondary)
                        }
                        if !preview.insertable {
                            Text(referenceOnlyHint(selection))
                                .inkuFont(10).foregroundStyle(.secondary)
                        }
                    }
                    .fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
                }
                // Another word starts from its first line.
                .id(preview.id + "-copy")
            } else {
                Text(previewPlaceholder)
                    .inkuFont(11).foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .textSelection(.enabled)
        .padding(10).frame(maxWidth: .infinity, alignment: .leading)
        .frame(height: Self.drawerPreviewHeight(textScale: textScale))
        .background(.background, in: RoundedRectangle(cornerRadius: 4))
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border))
        .environment(\.colorScheme, .light)
    }

    /// SaijikiInline.svelte: grouped words and a nearby example, inside the editor rather than another window.
    private var inlineBody: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(copy?.text("saijikiTitle") ?? model.display.localized("歳時記")).inkuFont(12, weight: .semibold)
                Text(hint)
                    .inkuFont(11).foregroundStyle(.secondary)
            }.padding(.horizontal, 10).padding(.top, 8)
            Divider()
            if phone {
                inlineWordGrid(columns: [GridItem(.adaptive(minimum: 140), alignment: .top)])
                    .padding(.horizontal, 10)
                previewPane.frame(height: 108).padding(.horizontal, 10).padding(.bottom, 8)
            } else {
                GeometryReader { geometry in
                    if geometry.size.width >= 580 {
                        let previewWidth = min(220, geometry.size.width * 0.25)
                        HStack(alignment: .top, spacing: 10) {
                            inlineWords(columns: min(4, max(1, Int((geometry.size.width - previewWidth - 20) / 145))))
                            previewPane.frame(width: previewWidth)
                        }
                    } else {
                        VStack(spacing: 8) {
                            inlineWords(columns: max(1, Int(geometry.size.width / 155)))
                            previewPane.frame(height: min(140, geometry.size.height * 0.4))
                        }
                    }
                }.padding(.horizontal, 10).padding(.bottom, 8)
            }
        }
        .background(InkuColor.bg2, in: RoundedRectangle(cornerRadius: 4))
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
    }

    private func inlineWords(columns: Int) -> some View {
        ScrollView {
            inlineWordGrid(columns: Array(repeating: GridItem(.flexible(), alignment: .top), count: columns))
        }
    }

    private func inlineWordGrid(columns: [GridItem]) -> some View {
        LazyVGrid(columns: columns, alignment: .leading, spacing: 8) {
            ForEach(bundles) { bundle in
                VStack(alignment: .leading, spacing: 6) {
                    Text(bundle.label(language: uiLanguage))
                        .inkuFont(12, weight: .medium)
                    ForEach(bundle.categories(in: model.saijiki)) { category in
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 5) {
                                if let icon = SaijikiCategoryIcon.icon(category.id) { InkuIcon(name: icon) }
                                Text(uiLanguage == "ja" ? category.name : category.englishName ?? category.name)
                                    .inkuFont(12, weight: .medium)
                            }
                            SaijikiFlowLayout {
                                ForEach(category.words) { word in wordChip(name(word), selection: .builtin(word.id)) }
                            }
                        }.padding(8).frame(maxWidth: .infinity, alignment: .leading)
                            .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
                    }
                }.padding(8).frame(maxWidth: .infinity, alignment: .leading)
                    .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
            }
            if !model.pluginWords.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Plugin").inkuFont(12, weight: .medium)
                    SaijikiFlowLayout {
                        ForEach(model.pluginWords) { word in wordChip(word.displayName(language: offeredLanguage), selection: .plugin(word.id)) }
                    }
                }.padding(8).frame(maxWidth: .infinity, alignment: .leading)
                    .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
            }
        }.padding(1)
    }

    private var uiLanguage: String { model.display.preferences.language }
    private var bundles: [SaijikiBundle] { model.saijikiBundles }
    private var offeredLanguage: String { wordLanguage ?? uiLanguage }
    private var copy: ProductReferenceCopy? { model.productReference?.localized(language: uiLanguage) }
    private var hint: String {
        if onInsertWord != nil {
            #if os(iOS)
            return model.display.localized("語をタップすると作例を表示し、挿入できる語を編集中の指示書に入れます。")
            #else
            return model.display.localized("語にマウスを重ねると作例を表示します。クリックすると、挿入できる語を編集中の指示書に入れます。")
            #endif
        }
        return model.display.webCopy("saijikiHint", "語彙を選ぶと、描画への効き方と作例を表示します。")
    }

    private var previewPlaceholder: String {
        #if os(iOS)
        model.display.localized("語をタップすると、描画への効き方を表示します。")
        #else
        model.display.webCopy("saijikiPreviewPlaceholder", "語を選ぶと、描画への効き方と作例を表示します。")
        #endif
    }

    private var wordList: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(bundles) { bundle in
                    VStack(alignment: .leading, spacing: 0) {
                        Text(bundle.label(language: uiLanguage)).inkuFont(13, weight: .medium)
                            .padding(.horizontal, 18).padding(.vertical, 10)
                        ForEach(bundle.categories(in: model.saijiki)) { category in
                            let words = category.words
                            if !words.isEmpty {
                                VStack(alignment: .leading, spacing: 7) {
                                    HStack(alignment: .firstTextBaseline, spacing: 7) {
                                        // The icon sits on the name's line, centred on it (the Web's drawer); the inner
                                        // stack keeps the name's baseline for the English name beside it.
                                        HStack(spacing: 5) {
                                            if let icon = SaijikiCategoryIcon.icon(category.id) { InkuIcon(name: icon) }
                                            Text(category.name).inkuFont(13)
                                        }
                                        if let english = category.englishName, !english.isEmpty {
                                            Text(english).inkuFont(9, weight: .medium).foregroundStyle(.secondary)
                                        }
                                    }
                                    SaijikiFlowLayout {
                                        ForEach(words) { word in
                                            wordChip(name(word), selection: .builtin(word.id))
                                        }
                                    }
                                }.padding(.horizontal, 18).padding(.vertical, 10)
                                Divider()
                                }
                        }
                    }
                }
                let plugins = model.pluginWords
                if !plugins.isEmpty {
                    VStack(alignment: .leading, spacing: 7) {
                        HStack(alignment: .firstTextBaseline, spacing: 7) {
                            Text("Plugin").inkuFont(13)
                            Text("namespaced vocabulary").inkuFont(9, weight: .medium).foregroundStyle(.secondary)
                        }
                        SaijikiFlowLayout {
                            ForEach(plugins) { word in
                                wordChip(word.displayName(language: offeredLanguage), selection: .plugin(word.id))
                            }
                        }
                    }.padding(.horizontal, 18).padding(.vertical, 10)
                }
            }.frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 4)
        }
    }

    /// A chip reads the selection itself, so hovering a word redraws the chips and the preview but not this whole screen.
    private func wordChip(_ title: String, selection value: Selection) -> some View {
        SaijikiWordChip(title: title, value: value, inline: inline, pick: pick, focus: $focusedSelection,
                        tooltip: model.display.tooltipValue(hint)) { insertSelection(value) }
    }

    private var previewPane: some View {
        SaijikiSelectionReader(pick: pick) { selection in previewPane(for: selection) }
    }

    private func previewPane(for selection: Selection?) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    if let preview = preview(for: selection) {
                        SaijikiPreviewView(svg: preview.svg, imageURL: preview.imageURL, imageData: preview.imageData, renderer: model.renderer)
                            .frame(maxWidth: .infinity).frame(height: 92).id(preview.id)
                        Text(preview.title).inkuFont(14, weight: .semibold)
                            .fixedSize(horizontal: false, vertical: true)
                        if !preview.effect.isEmpty {
                            Text(preview.effect).inkuFont(13).foregroundStyle(.secondary)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        if !preview.example.isEmpty {
                            Text((copy?.text("saijikiPreviewExampleLabel") ?? (uiLanguage == "ja" ? "例文：" : "Example: ")) + preview.example)
                                .inkuFont(12, design: .monospaced).foregroundStyle(.secondary)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        if !preview.insertable {
                            Text(referenceOnlyHint(selection))
                                .inkuFont(12).foregroundStyle(.secondary)
                        }
                    } else {
                        Text(previewPlaceholder)
                            .inkuFont(13).foregroundStyle(.secondary)
                    }
                }.frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled)
            }
        }
        .padding(12).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(.quaternary.opacity(0.15), in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).stroke(.quaternary))
    }

    func insertSelection(_ value: Selection) {
        guard let onInsertWord, let preview = preview(for: value), preview.insertable, !model.isBusy else { return }
        onInsertWord(preview.title)
    }

    private func preview(for selection: Selection?) -> Preview? {
        switch selection {
        case .builtin(let id):
            guard let word = model.saijikiWordsByID[id] else { return nil }
            return Preview(id: id, title: name(word),
                effect: word.effect(language: uiLanguage),
                example: word.preview?.example(language: offeredLanguage) ?? "", svg: word.preview?.svg,
                imageURL: nil, imageData: nil, insertable: !word.referenceOnly)
        case .plugin(let id):
            guard let word = model.pluginWords.first(where: { $0.id == id }) else { return nil }
            let others = Array(word.japanese.dropFirst()) + Array(word.english.dropFirst())
            let category = uiLanguage == "ja" ? (word.kind == "object" ? "物の語" : "情景の語") : (word.kind == "object" ? "Object word" : "Scene word")
            let description = [others.isEmpty ? "" : (uiLanguage == "ja" ? "ほかの名：" : "Other names: ") + others.joined(separator: " / "),
                               category, uiLanguage == "ja" ? word.note : word.englishNote ?? ""].filter { !$0.isEmpty }.joined(separator: "\n")
            return Preview(id: id, title: word.displayName(language: offeredLanguage),
                effect: description,
                example: (offeredLanguage == "ja" ? word.exampleJapanese : word.exampleEnglish)
                    ?? "",
                svg: nil, imageURL: word.previewURL, imageData: word.previewData, insertable: word.packageID != nil)
        case nil: return nil
        }
    }

    private func name(_ word: SaijikiWord) -> String {
        offeredLanguage == "ja" ? word.japanese : word.english ?? word.japanese
    }
    private func referenceOnlyHint(_ selection: Selection?) -> String {
        if case .builtin("ji:画面比") = selection {
            return model.display.localized("画面比の宣言は、比の数を添えてDDLの先頭に書きます。")
        }
        return model.display.localized("この語は参照のみです。DDLに挿入する定義が同梱されていません。")
    }
    private func tip(_ key: String) -> String {
        model.display.tooltip(key)
    }

    enum Selection: Hashable { case builtin(String), plugin(String) }
    private struct Preview {
        let id: String
        let title: String
        let effect: String
        let example: String
        let svg: String?
        let imageURL: URL?
        let imageData: Data?
        let insertable: Bool
    }
}

struct SaijikiPhonePreviewTextContainer<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        ViewThatFits(in: .vertical) {
            content
            ScrollView { content }
        }
    }
}

/// Measures every chip within the available width so long qualified names wrap.
private struct SaijikiFlowLayout: Layout {
    var spacing: CGFloat = 6
    var lineSpacing: CGFloat = 6

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let naturalWidth = subviews.reduce(0) { $0 + $1.sizeThatFits(.unspecified).width + spacing }
        let width = proposal.width.flatMap { $0.isFinite ? $0 : nil } ?? naturalWidth
        return arrangement(subviews, width: max(1, width)).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let layout = arrangement(subviews, width: max(1, bounds.width))
        for (index, subview) in subviews.enumerated() {
            subview.place(at: CGPoint(x: bounds.minX + layout.positions[index].x, y: bounds.minY + layout.positions[index].y),
                          anchor: .topLeading, proposal: ProposedViewSize(layout.sizes[index]))
        }
    }

    private func arrangement(_ subviews: Subviews, width: CGFloat) -> (size: CGSize, sizes: [CGSize], positions: [CGPoint]) {
        var sizes: [CGSize] = [], positions: [CGPoint] = []
        var x: CGFloat = 0, y: CGFloat = 0, rowHeight: CGFloat = 0
        for subview in subviews {
            let ideal = subview.sizeThatFits(.unspecified)
            let size = subview.sizeThatFits(ProposedViewSize(width: min(width, ideal.width), height: nil))
            if x > 0, x + size.width > width { x = 0; y += rowHeight + lineSpacing; rowHeight = 0 }
            sizes.append(size); positions.append(CGPoint(x: x, y: y))
            x += size.width + spacing; rowHeight = max(rowHeight, size.height)
        }
        return (CGSize(width: width, height: y + rowHeight), sizes, positions)
    }
}

/// The hovered or chosen word, kept outside the screen's own state: only the chips and the preview read it.
@MainActor @Observable final class SaijikiPick {
    var selection: SaijikiView.Selection?
}

/// Reads the selection in its own body, so a change redraws only the preview it wraps.
private struct SaijikiSelectionReader<Content: View>: View {
    let pick: SaijikiPick
    let content: (SaijikiView.Selection?) -> Content
    var body: some View { content(pick.selection) }
}

private struct SaijikiWordChip: View {
    let title: String
    let value: SaijikiView.Selection
    let inline: Bool
    let pick: SaijikiPick
    let focus: FocusState<SaijikiView.Selection?>.Binding
    let tooltip: String
    let insert: () -> Void

    var body: some View {
        let selected = pick.selection == value
        Button {
            pick.selection = value
            insert()
        } label: {
            Text(title).inkuFont(inline ? 12 : 13).multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, inline ? 5 : 8).padding(.vertical, inline ? 3 : 5)
                .background(.quaternary.opacity(selected ? 0.5 : 0.2), in: RoundedRectangle(cornerRadius: 5))
                .overlay(RoundedRectangle(cornerRadius: 5)
                    .stroke(selected ? Color.accentColor : Color.secondary.opacity(0.3)))
        }
        .buttonStyle(.plain)
        .focused(focus, equals: value)
        .onHover { hovering in if hovering, pick.selection != value { pick.selection = value } }
        .inkuTooltip(tooltip)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
