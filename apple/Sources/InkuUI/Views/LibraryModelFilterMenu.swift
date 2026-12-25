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
    /// Web `max-width: 15rem`; less in a narrow row.
    var maxWidth: CGFloat = 240

    var body: some View {
        surfacedMenu
        .accessibilityLabel(display.webCopy("historyModelFilterLabel", fallback: "モデル"))
        .accessibilityValue(title)
        .accessibilityAddTraits(active ? .isSelected : [])
        .onHover { inside in if inside { Task { await library.loadModelCounts() } } }
        .task { await library.loadModelCounts() }
    }

    private var active: Bool { library.modelFilter != nil }

    /// The face of the mark buttons beside it (`LibraryGhostSurface`), filled while a filter is on. macOS draws a
    /// borderless Menu's label as the title of an AppKit pop-up button and drops the label's modifiers (the frame,
    /// fill and colour), so there the surface wraps the whole Menu and the title takes its colour from the tint. iOS
    /// draws the label as given, so the surface stays on it and the whole face opens the menu.
    @ViewBuilder
    private var surfacedMenu: some View {
        let picker = LibraryModelFilterPicker(library: library, display: display, displayName: displayName).pickerStyle(.inline)
        #if os(macOS)
        Menu { picker } label: { Text(title).lineLimit(1).truncationMode(.tail) }
            .inkuBorderlessMenu()
            .frame(maxWidth: maxWidth)
            .fixedSize(horizontal: false, vertical: true)
            .tint(active ? Color.white : Color.primary)
            .modifier(LibraryGhostSurface(active: active, minHeight: minHeight))
            .fixedSize()
        #else
        Menu { picker } label: {
            Text(title)
                .lineLimit(1).truncationMode(.tail)
                .frame(maxWidth: maxWidth)
                .modifier(LibraryGhostSurface(active: active, minHeight: minHeight))
        }
        .inkuBorderlessMenu(includingIOS: true).fixedSize()
        #endif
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

    /// Web: `historyModelFilterChoice(label, groupDigits(count))`, the label alone for an entry with no count. The
    /// Japanese brackets are the full-width （） as on the Web; the Mac's system font draws them about as narrow as
    /// " (" and ")" (I-773 check, 12-08), while the Web's Japanese font draws them wide.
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
