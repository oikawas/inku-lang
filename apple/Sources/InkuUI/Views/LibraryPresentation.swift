import InkuHost
import InkuPersistence
import SwiftUI

/// Library labels are projections of saved facts, never replacements for source text.
enum LibraryWorkPresentation {
    static func usesDDLTitle(_ work: SavedWork) -> Bool {
        work.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace).isEmpty
            && !(work.ddl ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    static func title(_ work: SavedWork, untitled: String) -> String {
        if !work.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace).isEmpty {
            return work.effectiveSourceText
        }
        // A title line (DDL 27), or an empty 「」 that ends a chunk, names no work.
        return work.ddl.flatMap(DdlTitles.firstSentenceLine) ?? untitled
    }
}

struct LibraryWorkTitle: View {
    let work: SavedWork
    let untitled: String
    var lineLimit = 2
    /// The Web px size of a description; a DDL line is set one step smaller in monospace.
    var size: Double = 13

    var body: some View {
        Text(LibraryWorkPresentation.title(work, untitled: untitled))
            .inkuFont(LibraryWorkPresentation.usesDDLTitle(work) ? size - 1 : size, design: LibraryWorkPresentation.usesDDLTitle(work) ? .monospaced : .default)
            .foregroundStyle(.primary)
            .lineLimit(lineLimit)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Web HistoryManager.svelte `isBatchLineLabel` (Build 1583): a batch line's display label (`#12`) repeats the number
/// the card already shows on its image, so a thumbnail card leaves it out. Only the bare mark, `/^#\d+$/` with ASCII
/// digits as the Web reads `\d`; "[demo]", "DDL" and the list keep their labels.
enum LibraryCardLabel {
    static func isBatchLine(_ label: String) -> Bool {
        let scalars = label.unicodeScalars
        guard scalars.first == "#" else { return false }
        let digits = scalars.dropFirst()
        return !digits.isEmpty && digits.allSatisfy { ("0"..."9").contains($0) }
    }

    /// The label a thumbnail card shows, if any.
    static func shown(_ label: String?) -> String? {
        guard let label, !label.isEmpty, !isBatchLine(label) else { return nil }
        return label
    }
}

/// Web `historyDescriptionLine.ts` `descriptionFirstLine`: what a folded library description shows, the characters up
/// to the first line break (`\r?\n`), and whether anything other than blank lines follows it.
enum LibraryDescriptionLine {
    /// JavaScript `String.prototype.trim` also drops U+FEFF, which Foundation's whitespace set does not hold.
    private static let trimmed = CharacterSet.whitespacesAndNewlines.union(CharacterSet(charactersIn: "\u{FEFF}"))

    static func split(_ text: String) -> (firstLine: String, hasMoreLines: Bool) {
        // Scalars, not Characters: "\r\n" is one Character, and the Web finds the "\n" in it.
        let scalars = text.unicodeScalars
        guard var lineBreak = scalars.firstIndex(of: "\n") else { return (text, false) }
        if lineBreak > scalars.startIndex, scalars[scalars.index(before: lineBreak)] == "\r" {
            lineBreak = scalars.index(before: lineBreak)
        }
        let rest = String(scalars[lineBreak...]).trimmingCharacters(in: trimmed)
        return (String(scalars[..<lineBreak]), !rest.isEmpty)
    }
}

/// Web HistoryDescription.svelte (Build 1579): folded, the first line alone, cut by the row's width without an
/// ellipsis, and a pressable "…" right after the visible characters when the line is wider than the whole row or a
/// second line follows. "…" shows the full text, wrapped, with a small "▴" at its end that folds it again.
@MainActor
struct LibraryExpandableTitle: View {
    let work: SavedWork
    let display: DisplaySettings
    var size: Double = 13
    @State private var expanded = false
    /// The first line's natural width and the row's width (Web `line.scrollWidth`, `row.clientWidth`).
    @State private var lineWidth: CGFloat?
    @State private var rowWidth: CGFloat = 0

    private var title: String { LibraryWorkPresentation.title(work, untitled: display.localized("無題")) }
    private var ddl: Bool { LibraryWorkPresentation.usesDDLTitle(work) }
    private var expandTitle: String { display.webCopy("historyDescriptionExpandTitle", fallback: "記述の全文を表示") }
    private var collapseTitle: String { display.webCopy("historyDescriptionCollapseTitle", fallback: "記述を折りたたむ") }

    var body: some View {
        Group {
            if expanded { full } else { folded }
        }
        .inkuFont(ddl ? size - 1 : size, design: ddl ? .monospaced : .default)
        .frame(maxWidth: .infinity, alignment: .leading)
        .onChange(of: work.id) { expanded = false }
    }

    /// Web `.history-description-row`: measured against the whole row, not the room beside "…", so showing "…"
    /// cannot keep the line counted as cut.
    private var folded: some View {
        let line = LibraryDescriptionLine.split(title)
        let clipped = (lineWidth ?? 0) > rowWidth + 1
        return HStack(alignment: .firstTextBaseline, spacing: 0) {
            Text(line.firstLine)
                .fixedSize(horizontal: true, vertical: false)
                .frame(minWidth: 0, maxWidth: lineWidth ?? .infinity, alignment: .leading)
                .clipped()
            if clipped || line.hasMoreLines {
                Button { expanded = true } label: { Text(verbatim: "…") }
                    .buttonStyle(.plain)
                    .foregroundStyle(Color.accentColor)
                    .padding(.horizontal, 2).padding(.leading, 2)
                    .fixedSize()
                    .accessibilityLabel(expandTitle)
                    .accessibilityValue(display.localized("折りたたみ中"))
                    .inkuTooltip(display.tooltip("記述の全文を表示", serverKey: "historyDescriptionExpandTitle"))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { rowWidth = $0 }
        .background(alignment: .topLeading) {
            Text(line.firstLine).fixedSize().hidden()
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { lineWidth = $0 }
        }
    }

    /// Web `.history-description-text`: the whole text wrapped, and "▴" right after its last character. The mark is
    /// part of the text so it wraps as the Web's inline button does; a button laid over it takes the press.
    private var full: some View {
        (Text(verbatim: title) + Text(verbatim: "\u{2009}▴").foregroundStyle(Color.accentColor))
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityLabel(Text(title))
            .overlayPreferenceValue(Text.LayoutKey.self) { layouts in
                GeometryReader { proxy in
                    if let anchored = layouts.first, let mark = Self.lastGlyph(anchored.layout) {
                        let origin = proxy[anchored.origin]
                        Button { expanded = false } label: { Color.clear.contentShape(Rectangle()) }
                            .buttonStyle(.plain)
                            .frame(width: mark.width + 4, height: mark.height)
                            .accessibilityLabel(collapseTitle)
                            .accessibilityValue(display.localized("展開中"))
                            .inkuTooltip(display.tooltip("記述を折りたたむ", serverKey: "historyDescriptionCollapseTitle"))
                            .padding(.leading, max(0, origin.x + mark.minX - 2)).padding(.top, max(0, origin.y + mark.minY))
                    }
                }
            }
    }

    /// Where the closing "▴" sits in the laid-out text: the last glyph of its last line.
    private static func lastGlyph(_ layout: Text.Layout) -> CGRect? {
        guard let line = layout.last, let run = line.last, let glyph = run.last else { return nil }
        return glyph.typographicBounds.rect
    }
}

/// Web `modelLines` on a library card: the "指示書のモデル:" / "描画:" labels (`historyModelInterpretation`,
/// `historyModelDrawing`) only when the two stages differ (HistoryManager.svelte `modelLines`).
@MainActor
struct LibraryModelLinesView: View {
    @Environment(\.inkuPhoneLayout) private var phone
    let lines: [ModelNaming.Line]
    let display: DisplaySettings

    init(work: SavedWork, display: DisplaySettings, naming: ModelNaming) {
        self.init(lines: naming.cardLines(stage1: work.stage1Model, stage2: work.stage2Model), display: display)
    }

    /// Lines worked out by the caller, who can keep them across cards with the same models.
    init(lines: [ModelNaming.Line], display: DisplaySettings) {
        self.lines = lines
        self.display = display
    }

    /// Web `modelLines`: `drawOptionsStage1Short` and `historyModelDrawing`, on the card and in the preview.
    static func roleName(_ role: ModelNaming.Line.Role?, display: DisplaySettings) -> String {
        role == .interpretation ? display.webCopy("drawOptionsStage1Short", fallback: "指示書")
            : display.webCopy("historyModelDrawing", fallback: "補完")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                let role = line.role.map { Self.roleName($0, display: display) }
                let unrecorded = display.webCopy("historyModelUnrecorded", fallback: "未記録")
                (Text(role.map { $0 + ":" } ?? "").foregroundStyle(.secondary) + Text(line.compact ?? unrecorded))
                    .lineLimit(phone ? nil : 1).truncationMode(.tail)
                    .fixedSize(horizontal: false, vertical: phone)
                    .inkuTooltip(display.tooltipValue((role.map { $0 + ": " } ?? "") + (line.full ?? unrecorded)), focus: .none)
            }
        }
        .inkuFont(12).lineSpacing(3)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

@MainActor
struct LibraryWorkMarks: View {
    @Environment(\.inkuPhoneLayout) private var phone
    @Environment(LibraryChangeNotice.self) private var notice: LibraryChangeNotice?
    @Bindable var model: AppModel
    let work: SavedWork
    var spacing: CGFloat = 12
    var showStar = true
    var showRevision = true
    private var library: LibraryModel { model.library }

    var body: some View {
        HStack(spacing: spacing) {
            if showStar {
                // HistoryManager.svelte:1357・1426・1489: btn-star, or btn-star-filled when starred.
                Button { Task { await library.change(notice: notice) { await $0.toggleStar(work) } } } label: {
                    InkuIcon(name: work.starred ? .btnStarFilled : .btnStar)
                        .foregroundStyle(work.starred ? (phone ? Color.yellow : Color.accentColor) : Color.secondary)
                }
                .accessibilityLabel(model.display.localized(work.starred ? "スターを外す" : "スターを付ける"))
                .inkuTooltip(model.display.tooltip(work.starred ? "スターを外す" : "スターを付ける",
                                                  serverKey: work.starred ? "starOn" : "starOff"))
            }
            if showRevision { LibraryAnnotationMarkButton(model: model, work: work, mark: .revision) }
        }
        .buttonStyle(.borderless)
        .disabled(library.mutating || model.isBusy)
    }
}

@MainActor
struct LibraryAnnotationMarkButton: View {
    @Environment(LibraryChangeNotice.self) private var notice: LibraryChangeNotice?
    @Bindable var model: AppModel
    let work: SavedWork
    let mark: LibraryAnnotationMark
    private var library: LibraryModel { model.library }
    private var loading: Bool { library.isAnnotationLoading(for: work.id) }
    private var marked: Bool? {
        guard let annotation = library.loadedAnnotation(for: work.id) else { return nil }
        switch mark {
        case .revision: return annotation.forRevision
        }
    }
    private var title: String {
        switch mark {
        case .revision: return "推敲の印"
        }
    }
    private var symbol: InkuIconName {
        switch mark {
        case .revision: return marked == true ? .btnFlagFilled : .btnFlag
        }
    }
    private var accessibilityState: String {
        if loading { return "印を読み込み中" }
        guard let marked else { return "印を取得できません" }
        return marked ? "オン" : "オフ"
    }

    private var markTooltip: String {
        guard !loading, let marked else { return model.display.tooltip(accessibilityState) }
        switch mark {
        case .revision:
            return model.display.tooltip(marked ? "推敲マークを外す" : "推敲マークを付ける",
                                         serverKey: marked ? "forRevisionOn" : "forRevisionOff")
        }
    }

    var body: some View {
        Button {
            Task {
                switch mark {
                case .revision: await library.change(notice: notice) { await $0.toggleRevision(work) }
                }
            }
        } label: {
            if loading {
                ProgressView().controlSize(.small).frame(width: 16, height: 16)
            } else if marked == nil {
                Image(systemName: "questionmark.circle").foregroundStyle(Color.secondary)
            } else {
                InkuIcon(name: symbol)
                    .foregroundStyle(marked == true ? Color.accentColor : Color.secondary)
            }
        }
        .accessibilityLabel(model.display.localized(title))
        .accessibilityValue(model.display.localized(accessibilityState))
        .disabled(loading || marked == nil || library.mutating || model.isBusy)
        .inkuTooltip(markTooltip)
    }
}

struct LibraryCardSurface: ViewModifier {
    var current = false
    var focused = false
    var tombstone = false
    var cornerRadius: CGFloat = 12

    func body(content: Content) -> some View {
        content
            .background(.background, in: RoundedRectangle(cornerRadius: cornerRadius))
            .overlay {
                RoundedRectangle(cornerRadius: cornerRadius)
                    .stroke(current || focused ? Color.accentColor : Color.secondary.opacity(0.18),
                            style: StrokeStyle(lineWidth: focused ? 2 : 1, dash: tombstone ? [5, 4] : []))
            }
    }
}

/// Web `historyGridPageSize` (lib/historyManagerSizing.ts): the complete rows that fit, times the columns.
public enum LibraryGridPaging {
    public static let minCardWidth: Double = 142
    public static let gap: Double = 8
    public static let maximumPageSize = 100

    public enum Direction { case left, right, up, down }
    public enum Destination: Equatable { case slot(Int), previousPage, nextPage, stay }

    public static func columns(width: Double, gap: Double = gap, minCardWidth: Double = minCardWidth) -> Int {
        guard width.isFinite, width > 0, gap.isFinite, minCardWidth.isFinite, minCardWidth + gap > 0 else { return 1 }
        return max(1, Int(((width + gap) / (minCardWidth + gap)).rounded(.down)))
    }

    public static func pageTargetIndex(position: Int, offset: Int, count: Int) -> Int? {
        guard count > 0 else { return nil }
        return max(0, min(count - 1, position - offset))
    }

    public static func destination(slot: Int, direction: Direction, columns: Int, count: Int,
                                   hasPrevious: Bool, hasNext: Bool) -> Destination {
        guard count > 0, slot >= 0, slot < count else { return .stay }
        let width = max(1, columns)
        switch direction {
        case .left:
            return slot > 0 ? .slot(slot - 1) : hasPrevious ? .previousPage : .stay
        case .right:
            return slot + 1 < count ? .slot(slot + 1) : hasNext ? .nextPage : .stay
        case .up:
            return slot >= width ? .slot(slot - width) : hasPrevious ? .previousPage : .stay
        case .down:
            if slot / width == (count - 1) / width { return hasNext ? .nextPage : .stay }
            return .slot(min(count - 1, slot + width))
        }
    }

    public static func pageSize(width: Double, height: Double, gap: Double = gap, minCardWidth: Double = minCardWidth,
                                cardHeights: [Double]) -> Int {
        guard width > 0, height > 0 else { return 1 }
        let columns = columns(width: width, gap: gap, minCardWidth: minCardWidth)
        let measured = cardHeights.reduce(0) { $1.isFinite && $1 > 0 ? max($0, $1) : $0 }
        let cardWidth = max(minCardWidth, (width - gap * Double(columns - 1)) / Double(columns))
        let cardHeight = measured > 0 ? measured : max(1, cardWidth - 12) * 58 / 82 + 75
        var rows = 0
        var usedHeight = 0.0
        for start in stride(from: 0, to: cardHeights.count, by: columns) {
            let end = min(start + columns, cardHeights.count)
            let measuredRow = cardHeights[start..<end].reduce(0) { $1.isFinite && $1 > 0 ? max($0, $1) : $0 }
            let rowHeight = measuredRow > 0 ? measuredRow : cardHeight
            let completeRowHeight = end - start < columns ? max(rowHeight, cardHeight) : rowHeight
            let nextHeight = usedHeight + (rows > 0 ? gap : 0) + completeRowHeight
            if nextHeight > height { return columns * max(1, rows) }
            usedHeight = nextHeight
            rows += 1
        }
        let extraRows = max(0, Int(((height - usedHeight + (rows == 0 ? gap : 0)) / (cardHeight + gap)).rounded(.down)))
        return columns * max(1, rows + extraRows)
    }
}

/// The thumbnail grid's page size (Web `calculatePageSize` with its `pageSizeCeiling`, HistoryManager.svelte:828-921).
/// A new viewport starts again from 100; within one viewport the size only shrinks, so different cards cannot make
/// two sizes alternate. The grid appearing again (from the list, the lineage or description view, or a new opening)
/// also starts from 100, as the Web makes its effect again. A card's height counts only while the columns are as wide
/// as when it was measured: the thumbnail keeps 82:58, so a card measured in the narrower grid beside the preview is
/// taller than it is at full width (I-768: 9 columns read in 12 cut 72 to 60), where the Web reads the cards on the
/// page as they are now.
public struct LibraryGridPageFit: Sendable {
    /// `.history-thumb-grid-wrap` padding: 10 at each side, 8 above and 6 below.
    public static let horizontalPadding = 20.0
    public static let verticalPadding = 14.0
    /// A height measured within this of the present column width still counts (the grid lays cells on whole pixels).
    public static let widthTolerance = 2.0

    private struct Measured: Sendable, Equatable {
        var width: Double
        var height: Double
    }

    public private(set) var viewport = CGSize.zero
    public private(set) var ceiling = LibraryGridPaging.maximumPageSize
    private var cards: [String: Measured] = [:]

    public init() {}

    /// The width of one column in this viewport (Web `repeat(auto-fill, minmax(142px, 1fr))`, gap 8).
    public static func columnWidth(viewportWidth: Double) -> Double {
        let width = viewportWidth - horizontalPadding
        let columns = Double(LibraryGridPaging.columns(width: width))
        return (width - LibraryGridPaging.gap * (columns - 1)) / columns
    }

    /// The grid appears again: the ceiling starts again from 100 in the viewport it has.
    public mutating func restart() {
        ceiling = LibraryGridPaging.maximumPageSize
    }

    /// The viewport, to the half point; another one starts again from 100.
    public mutating func measure(viewport size: CGSize) {
        let rounded = CGSize(width: (size.width * 2).rounded() / 2, height: (size.height * 2).rounded() / 2)
        guard rounded != viewport else { return }
        viewport = rounded
        ceiling = LibraryGridPaging.maximumPageSize
    }

    /// A card's size as laid out; false when it brings nothing new.
    public mutating func record(_ size: CGSize, for id: String) -> Bool {
        let width = Double(size.width), height = Double(size.height)
        guard width.isFinite, height.isFinite, width > 0, height > 0 else { return false }
        let measured = Measured(width: width, height: height)
        guard cards[id] != measured else { return false }
        cards[id] = measured
        return true
    }

    /// The page size for these works in the present viewport, never above the ceiling; nil without a viewport.
    public mutating func pageSize(workIDs: [String]) -> Int? {
        guard viewport.width > 0, viewport.height > 0 else { return nil }
        let column = Self.columnWidth(viewportWidth: viewport.width)
        let heights = workIDs.map { id -> Double in
            guard let card = cards[id], abs(card.width - column) <= Self.widthTolerance else { return 0 }
            return card.height
        }
        let fitted = LibraryGridPaging.pageSize(width: viewport.width - Self.horizontalPadding,
                                                height: viewport.height - Self.verticalPadding, cardHeights: heights)
        ceiling = min(ceiling, fitted)
        return ceiling
    }
}

/// Web palette roles used by the library overlay and the history strip.
enum LibraryChrome {
    static let border = Color.secondary.opacity(0.28)
    static var panel2: Color {
        InkuColor.libraryBackground
    }
}

/// The icon before its word, 5 apart, or the icon alone in a narrow row; the button then names itself.
struct LibraryBarLabel: View {
    let icon: InkuIconName
    let title: String
    var showsWord = true

    var body: some View {
        if showsWord { InkuIconLabel(icon: icon, title: title) } else { InkuIcon(name: icon) }
    }
}

/// Web `.history-filter-btn` (HistoryStrip.svelte:245・251, HistoryManager.svelte:1069・1077): the filter's icon before
/// its word, 5 apart, in place of the "✓" that marked an active filter. The star filter's icon fills while it is on;
/// the revision filter's stays the same (as on the Web), and the ghost's active face says it is on.
struct LibraryFilterButton: View {
    let title: String
    let icon: InkuIconName
    @Binding var isOn: Bool
    var minWidth: CGFloat? = nil
    var minHeight: CGFloat? = nil
    var showsWord = true
    var horizontalPadding: CGFloat = 10

    var body: some View {
        Button { isOn.toggle() } label: { LibraryBarLabel(icon: icon, title: title, showsWord: showsWord) }
            .buttonStyle(LibraryGhostButtonStyle(active: isOn, minWidth: minWidth, minHeight: minHeight,
                                                 horizontalPadding: horizontalPadding))
            .accessibilityLabel(title)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// Web `.ghost-btn` at `--btn-sm-*`: 12px, padding 4×10, radius 4, 1px border.
struct LibraryGhostButtonStyle: ButtonStyle {
    /// `.ghost-active`: filled, for a condition that narrows the listing.
    var active = false
    /// Switched on without narrowing anything (the trash view): the accent on a light ground.
    var marked = false
    var minWidth: CGFloat? = nil
    var minHeight: CGFloat? = nil
    /// Web `.danger-btn`.
    var danger = false
    /// 10, Web `.ghost-btn`; an icon alone sets its own (the history strip's open and close, Web `padding: 0`).
    var horizontalPadding: CGFloat = 10
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.modifier(LibraryGhostSurface(active: active, marked: marked, minWidth: minWidth, minHeight: minHeight,
                                                          danger: danger, pressed: configuration.isPressed,
                                                          horizontalPadding: horizontalPadding))
    }
}

/// The same label surface also lets a Menu match adjacent library buttons.
struct LibraryGhostSurface: ViewModifier {
    var active = false
    var marked = false
    var minWidth: CGFloat? = nil
    var minHeight: CGFloat? = nil
    var danger = false
    var pressed = false
    var horizontalPadding: CGFloat = 10
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.inkuMinimumFontSize) private var minimumFontSize
    func body(content: Content) -> some View {
        content
            .inkuFont(12)
            .lineLimit(minimumFontSize > 0 ? nil : 1)
            .fixedSize(horizontal: minimumFontSize == 0, vertical: true)
            .padding(.vertical, 4).padding(.horizontal, horizontalPadding)
            .frame(minWidth: minimumFontSize > 0 ? max(minWidth ?? 0, 44) : minWidth,
                   minHeight: minimumFontSize > 0 ? max(minHeight ?? 0, 44) : minHeight)
            .foregroundStyle(active || danger ? Color.white : marked ? Color.accentColor : Color.primary)
            .background(danger ? Color.red : active ? Color.accentColor : marked ? Color.accentColor.opacity(0.14)
                            : Color.primary.opacity(pressed ? 0.12 : 0.04),
                        in: RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(danger ? Color.red : active || marked ? Color.accentColor : LibraryChrome.border))
            .opacity(isEnabled ? 1 : 0.45)
            .contentShape(RoundedRectangle(cornerRadius: 4))
    }
}

/// Web `.library-segments` (Build 1583): the library's three switches drawn as the input panel's 描き方 switch, a
/// framed track whose chosen button is filled; each button fits its word and keeps its own bubble. Build 1584 puts
/// an Inku icon before the word on the Display and Group by buttons (`icon`); the Order buttons have none (nil).
/// A narrow library hides words: those of every button with an icon, or of the ones not chosen.
struct LibrarySegments<Value: Hashable>: View {
    let options: [(value: Value, icon: InkuIconName?, title: String, tooltip: String)]
    @Binding var selection: Value
    enum Words { case all, chosen, none }
    var words = Words.all

    var body: some View {
        InkuSegmentTrack {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                let selected = selection == option.value
                Group {
                    if let icon = option.icon, words == .none || words == .chosen && !selected {
                        iconButton(icon, selected: selected) { selection = option.value }
                    } else {
                        InkuSegmentButton(title: option.title, selected: selected, fillsWidth: false, icon: option.icon) {
                            selection = option.value
                        }
                    }
                }
                .accessibilityLabel(option.title)
                .inkuTooltip(option.tooltip, placement: .bottom)
            }
        }
        .fixedSize()
    }

    /// `InkuSegmentButton` without its word.
    private func iconButton(_ icon: InkuIconName, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            InkuIcon(name: icon).foregroundStyle(Color.primary).padding(.horizontal, 8).frame(minHeight: 26)
                .background(selected ? InkuColor.bg2 : .clear, in: RoundedRectangle(cornerRadius: 5))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// A selection box drawn like Web `.selection-checkbox` (20×20, radius 3, ✓ in the accent).
struct LibrarySelectionBox: View {
    let selected: Bool

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 3).fill(.background.opacity(0.92))
            RoundedRectangle(cornerRadius: 3).stroke(selected ? Color.accentColor : Color.primary.opacity(0.32))
            if selected { Text("✓").font(.system(size: 12, weight: .bold)).foregroundStyle(Color.accentColor) }
        }
        .frame(width: 20, height: 20)
        .shadow(color: .black.opacity(0.16), radius: 1.5, y: 1)
        .inkuPhoneTarget()
    }
}

extension DisplaySettings {
    /// Web copy by its i18n key, from the bundled Server reference; the native string when the key is absent.
    func webCopy(_ key: String, fallback: String) -> String {
        ServerTips.text(key, language: preferences.language) ?? localized(fallback)
    }
}
