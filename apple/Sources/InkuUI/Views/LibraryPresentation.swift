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

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                let role = line.role.map { display.webCopy($0 == .interpretation ? "historyModelInterpretation" : "historyModelDrawing",
                                                            fallback: $0 == .interpretation ? "解釈" : "描画") }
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
                Button { Task { await library.toggleStar(work) } } label: {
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
    private var symbol: String {
        guard let marked else { return "questionmark.circle" }
        switch mark {
        case .revision: return marked ? "pencil.circle.fill" : "pencil.circle"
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
                case .revision: await library.toggleRevision(work)
                }
            }
        } label: {
            if loading {
                ProgressView().controlSize(.small).frame(width: 16, height: 16)
            } else {
                Image(systemName: symbol)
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

/// Web palette roles used by the library overlay and the history strip.
enum LibraryChrome {
    static let border = Color.secondary.opacity(0.28)
    static var panel2: Color {
        InkuColor.libraryBackground
    }
}

/// Web `.ghost-btn` at `--btn-sm-*`: 12px, padding 4×10, radius 4, 1px border; `active` is `.ghost-active`.
/// Web `.history-filter-btn` (HistoryStrip.svelte:245・251, HistoryManager.svelte:1069・1077): the filter's icon before
/// its word, 5 apart, in place of the "✓" that marked an active filter. The star filter's icon fills while it is on;
/// the revision filter's stays the same (as on the Web), and the ghost's active face says it is on.
struct LibraryFilterButton: View {
    let title: String
    let icon: InkuIconName
    @Binding var isOn: Bool
    var minWidth: CGFloat? = nil
    var minHeight: CGFloat? = nil

    var body: some View {
        Button { isOn.toggle() } label: { HStack(spacing: 5) { InkuIcon(name: icon); Text(title) } }
            .buttonStyle(LibraryGhostButtonStyle(active: isOn, minWidth: minWidth, minHeight: minHeight))
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

struct LibraryGhostButtonStyle: ButtonStyle {
    var active = false
    var minWidth: CGFloat? = nil
    var minHeight: CGFloat? = nil
    /// Web `.danger-btn`.
    var danger = false
    /// 10, Web `.ghost-btn`; an icon alone sets its own (the history strip's open and close, Web `padding: 0`).
    var horizontalPadding: CGFloat = 10
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.modifier(LibraryGhostSurface(active: active, minWidth: minWidth, minHeight: minHeight,
                                                          danger: danger, pressed: configuration.isPressed,
                                                          horizontalPadding: horizontalPadding))
    }
}

/// The same label surface also lets a Menu match adjacent library buttons.
struct LibraryGhostSurface: ViewModifier {
    var active = false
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
            .foregroundStyle(active || danger ? Color.white : Color.primary)
            .background(danger ? Color.red : active ? Color.accentColor : Color.primary.opacity(pressed ? 0.12 : 0.04),
                        in: RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(danger ? Color.red : active ? Color.accentColor : LibraryChrome.border))
            .opacity(isEnabled ? 1 : 0.45)
            .contentShape(RoundedRectangle(cornerRadius: 4))
    }
}

/// Web `.library-segments` (Build 1583): the library's three switches drawn as the input panel's 描き方 switch, a
/// framed track whose chosen button is filled; each button fits its word and keeps its own bubble. Build 1584 puts
/// an Inku icon before the word on the Display and Group by buttons (`icon`); the Order buttons have none (nil).
struct LibrarySegments<Value: Hashable>: View {
    let options: [(value: Value, icon: InkuIconName?, title: String, tooltip: String)]
    @Binding var selection: Value

    var body: some View {
        InkuSegmentTrack {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                InkuSegmentButton(title: option.title, selected: selection == option.value, fillsWidth: false, icon: option.icon) {
                    selection = option.value
                }
                .inkuTooltip(option.tooltip, placement: .bottom)
            }
        }
        .fixedSize()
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
