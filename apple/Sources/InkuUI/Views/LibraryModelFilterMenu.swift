import InkuPersistence
import SwiftUI

/// Web `LibraryModelFilterSelect.svelte` (I-773, v2.15.527 / Build 1603): the library's and the history strip's model
/// filter. The Web's `<select>` is a menu whose label is the chosen entry, filled as the mark buttons beside it are
/// when a filter is on; the entries are a picker inside it. The first entry is every model, then one entry per display
/// name with its count, "no record" last, and a chosen filter the counts lack at the end without a count. The counts
/// are read again when the library's version has moved: on each listing, when the menu appears and when the pointer
/// comes over it (the Web asks on `pointerdown` and `focus`). The caller adds the tooltip, so the tooltip table finds
/// it in that view's source.
struct LibraryModelFilterMenu: View {
    let library: LibraryModel
    let display: DisplaySettings
    let displayName: (String) -> String
    var minHeight: CGFloat? = 28

    var body: some View {
        Menu { LibraryModelFilterPicker(library: library, display: display, displayName: displayName).pickerStyle(.inline) } label: {
            Text(title)
                .lineLimit(1).truncationMode(.tail)
                // Web `max-width: 15rem`.
                .frame(maxWidth: 240)
                .modifier(LibraryGhostSurface(active: library.modelFilter != nil, minHeight: minHeight))
        }
        .inkuBorderlessMenu(includingIOS: true).fixedSize()
        .accessibilityLabel(display.webCopy("historyModelFilterLabel", fallback: "モデル"))
        .accessibilityValue(title)
        .accessibilityAddTraits(library.modelFilter != nil ? .isSelected : [])
        .onHover { inside in if inside { Task { await library.loadModelCounts() } } }
        .task { await library.loadModelCounts() }
    }

    private var title: String {
        LibraryModelFilterPicker.title(library: library, display: display, displayName: displayName)
    }
}

/// The model filter's entries as a picker; the iPhone's library menu holds it as one of its pickers.
struct LibraryModelFilterPicker: View {
    let library: LibraryModel
    let display: DisplaySettings
    let displayName: (String) -> String

    var body: some View {
        let shown = Self.shown(library: library, display: display, displayName: displayName)
        Picker(display.webCopy("historyModelFilterLabel", fallback: "モデル"), selection: Binding(
            get: { library.modelFilter?.filter },
            set: { value in library.modelFilter = value.flatMap { value in shown.first { $0.filter == value } } }
        )) {
            Text(display.webCopy("historyModelFilterAll", fallback: "すべてのモデル")).tag(LibraryModelFilter?.none)
            ForEach(shown) { choice in
                Text(Self.text(choice, display: display)).tag(Optional(choice.filter))
            }
        }
        .onAppear { Task { await library.loadModelCounts() } }
    }

    /// Web: `historyModelFilterChoice(label, groupDigits(count))`, the label alone for an entry with no count.
    static func text(_ choice: LibraryModelFilterChoice, display: DisplaySettings) -> String {
        guard choice.count > 0 else { return choice.label }
        let count = choice.count.formatted(.number.grouping(.automatic).locale(Locale(identifier: "en_US")))
        return display.webCopyFormat("historyModelFilterChoice", "%@（%@）", choice.label, count)
    }

    /// The entries after "every model", from the library's latest counts.
    static func shown(library: LibraryModel, display: DisplaySettings, displayName: (String) -> String) -> [LibraryModelFilterChoice] {
        LibraryModelFilterChoice.shown(
            library.modelCounts.map {
                LibraryModelFilterChoice.choices($0, displayName: displayName,
                                                 unrecordedLabel: display.webCopy("historyDescriptionModelNoRecord", fallback: "モデルの記録なし"))
            } ?? [], selected: library.modelFilter)
    }

    /// What the closed menu shows: the chosen entry's text with its count now, as the Web `<select>` shows its chosen
    /// option.
    static func title(library: LibraryModel, display: DisplaySettings, displayName: (String) -> String) -> String {
        guard let selected = library.modelFilter else { return display.webCopy("historyModelFilterAll", fallback: "すべてのモデル") }
        let current = shown(library: library, display: display, displayName: displayName).first { $0.filter == selected.filter }
        return text(current ?? selected, display: display)
    }
}
