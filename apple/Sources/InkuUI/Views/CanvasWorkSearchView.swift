import SwiftUI

@MainActor
struct CanvasWorkSearchView: View {
    @Bindable var library: LibraryModel
    let display: DisplaySettings
    @State private var draft = ""
    /// The box, and the whole placeholder at the box's type size.
    @State private var boxWidth: CGFloat = 0
    @State private var placeholderWidth: CGFloat = 0
    @Environment(\.inkuTextScale) private var scale

    /// Whether the words fit between the box's edge and its "×" (12pt type, 6 either side); a box not laid out yet
    /// takes them.
    static func fits(_ placeholder: CGFloat, box: CGFloat, textScale: Double) -> Bool {
        box <= 0 || placeholder <= box - 12 - (12 + 8 * CGFloat(textScale))
    }

    var body: some View {
        let full = display.webCopy("canvasSearchPlaceholder", "記述・ハッシュ・作品ID")
        // Words that do not fit would be cut off in the middle, so a narrow box says less (Web CanvasWorkSearch).
        let placeholder = Self.fits(placeholderWidth, box: boxWidth, textScale: scale) ? full : display.webCopy("canvasSearchPlaceholderShort", "検索")
        return VStack(alignment: .leading, spacing: 2) {
            // CanvasWorkSearch.svelte `.search-input-wrap`: one bordered box holding the field and its "×".
            InkuClearableSearchField(value: $draft, placeholder: placeholder,
                                     label: display.webCopy("canvasSearchLabel", "作品を検索"), display: display,
                                     maxLength: 200, delay: .milliseconds(250), onSearch: { library.query = $0 })
                .padding(.leading, 4)
                .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { boxWidth = $0 }
                .background {
                    Text(full).inkuFont(12).fixedSize().hidden()
                        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { placeholderWidth = $0 }
                }
            // None found is said by the empty tile in the history strip (Web c265e28bb); a failure is still said here.
            if !library.loading, !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
               library.query == draft, library.errorText != nil {
                Text(display.webCopy("canvasSearchFailed", "検索できませんでした")).inkuFont(10).foregroundStyle(.secondary)
            }
        }
        .onAppear { draft = library.query }
        // The strip's head is laid out two ways (one row or two), each with its own field: the one not typed in
        // follows the search that applies.
        .onChange(of: library.query) { _, query in if draft != query { draft = query } }
        .inkuTooltip(display.tooltipValue(display.webCopy("canvasSearchHint", "UUID、記述、描画・記述hashを検索します")))
    }
}
