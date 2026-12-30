import SwiftUI

@MainActor
struct CanvasWorkSearchView: View {
    @Bindable var library: LibraryModel
    let display: DisplaySettings
    @State private var draft = ""

    var body: some View {
        let placeholder = display.webCopy("canvasSearchPlaceholder", "作品名・記述・ハッシュ・作品ID")
        return VStack(alignment: .leading, spacing: 2) {
            // CanvasWorkSearch.svelte `.search-input-wrap`: one bordered box holding the field and its "×".
            InkuClearableSearchField(value: $draft, placeholder: placeholder,
                                     label: display.webCopy("canvasSearchLabel", "作品名・記述・ハッシュ・作品IDで検索"), display: display,
                                     maxLength: 200, delay: .milliseconds(250), onSearch: { library.query = $0 })
                .padding(.leading, 4)
                .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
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
        .inkuTooltip(display.tooltipValue(display.webCopy("canvasSearchHint", "作品名と記述は部分一致、作品IDとハッシュは前方・後方・全文一致で検索します。作品IDの全文を入れると、その作品だけを表示します。")))
    }
}
