import InkuHost
import InkuPersistence
import SwiftUI

@MainActor
struct LibrarySelectionPresentation {
    let display: DisplaySettings
    let selectedIDs: Set<String>
    var selectTitle: String { display.webCopy("historySelectAll", fallback: "すべて選択") }
    var clearDisabled: Bool { selectedIDs.isEmpty }
    func countText(_ count: Int) -> String {
        let number = count.formatted(.number.locale(Locale(identifier: "en_US")))
        return display.label("選択 \(number)件", "\(number) selected")
    }
}

/// What the library's two rows of controls leave out as the window narrows, one step after another (Web
/// `@container library-bars`): the note beside the count, the headings before the switches, the words of the buttons
/// that have an icon, the words of the groupings not chosen, and last the chosen one's word and the count's noun. A
/// word never breaks, and what is hidden stays as the control's spoken name. Narrower than any window the two rows are
/// made for, whole controls move to another line.
enum LibraryBarDetail: Int, CaseIterable, Comparable {
    case full, withoutNote, withoutHeadings, withoutWords, chosenGrouping, icons, wrapping

    static func < (lhs: Self, rhs: Self) -> Bool { lhs.rawValue < rhs.rawValue }

    /// The narrowest width each step fits, in the 12pt type of the rows at the text size, as the Web's `em`, with room
    /// for counts of four digits. English takes more, and so does the order beside the descriptions. The icons and
    /// paddings keep their size, so a smaller text size counts as the standard one.
    func minimumEm(english: Bool, ordered: Bool) -> Double {
        let widths: [Double] = switch (english, ordered) {
        case (false, false): [125, 120, 112, 87, 79, 77, 0]
        case (false, true): [142, 136, 124, 100, 86, 78, 0]
        case (true, false): [136, 130, 122, 98, 86, 83, 0]
        case (true, true): [159, 154, 142, 118, 100, 83, 0]
        }
        return widths[rawValue]
    }

    static func fitting(width: Double, textScale: Double, english: Bool, ordered: Bool) -> Self {
        let em = width / (12 * max(1, textScale))
        return allCases.first { em >= $0.minimumEm(english: english, ordered: ordered) } ?? .wrapping
    }

    var showsNote: Bool { self < .withoutNote }
    var showsHeadings: Bool { self < .withoutHeadings }
    var showsWords: Bool { self < .withoutWords }
    var showsEveryGrouping: Bool { self < .chosenGrouping }
    var showsChosenGrouping: Bool { self < .icons }
    var wraps: Bool { self == .wrapping }
    var searchWidth: CGFloat { showsHeadings ? 286 : showsWords ? 220 : showsEveryGrouping ? 180 : 150 }
    var modelFilterWidth: CGFloat { showsWords ? 240 : 120 }
}

/// One row of the library's controls: the leading ones as wide as they are, the trailing ones at the right edge. Only
/// the note of a search left on gives way (Web `.history-head-actions`). When the two do not fit, the trailing ones
/// take a line of their own.
struct LibraryBarRow: Layout {
    /// The trailing ones wrap: they take their own line before they break up beside the leading ones.
    var wraps = false
    var spacing: CGFloat = 12
    var lineSpacing: CGFloat = 7
    /// How narrow the leading ones may break their words to keep the trailing ones beside them; both then start at the
    /// top (Web `.input-label-text { flex: 1 1 110px }`). Nil keeps the leading ones whole.
    var leadingLeast: CGFloat?

    private struct Arrangement { var frames: [CGRect]; var height: CGFloat }

    private func arrange(width: CGFloat?, subviews: Subviews) -> Arrangement {
        let ideal = subviews.map { $0.sizeThatFits(.unspecified) }
        guard subviews.count == 2 else { return Arrangement(frames: [], height: 0) }
        let width = width ?? ideal[0].width + spacing + ideal[1].width
        if let leadingLeast, case let beside = width - spacing - ideal[1].width, beside >= leadingLeast {
            let leading = ideal[0].width <= beside ? ideal[0] : subviews[0].sizeThatFits(ProposedViewSize(width: beside, height: nil))
            return Arrangement(frames: [CGRect(origin: .zero, size: leading),
                                        CGRect(origin: CGPoint(x: width - ideal[1].width, y: 0), size: ideal[1])],
                               height: max(leading.height, ideal[1].height))
        }
        let room = width - ideal[0].width - spacing
        let least = wraps ? ideal[1].width : subviews[1].sizeThatFits(ProposedViewSize(width: 0, height: nil)).width
        if least <= room {
            let trailing = ideal[1].width <= room ? ideal[1] : subviews[1].sizeThatFits(ProposedViewSize(width: room, height: nil))
            let height = max(ideal[0].height, trailing.height)
            return Arrangement(frames: [
                CGRect(x: 0, y: (height - ideal[0].height) / 2, width: ideal[0].width, height: ideal[0].height),
                CGRect(x: width - trailing.width, y: (height - trailing.height) / 2, width: trailing.width, height: trailing.height),
            ], height: height)
        }
        let sizes = zip(subviews, ideal).map { $1.width <= width ? $1 : $0.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
        return Arrangement(frames: [
            CGRect(origin: .zero, size: sizes[0]),
            CGRect(origin: CGPoint(x: max(0, width - sizes[1].width), y: sizes[0].height + lineSpacing), size: sizes[1]),
        ], height: sizes[0].height + lineSpacing + sizes[1].height)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let arrangement = arrange(width: proposal.width, subviews: subviews)
        return CGSize(width: max(proposal.width ?? 0, arrangement.frames.map(\.maxX).max() ?? 0), height: arrangement.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (subview, frame) in zip(subviews, arrange(width: bounds.width, subviews: subviews).frames) {
            subview.place(at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY), proposal: ProposedViewSize(frame.size))
        }
    }
}

/// The library's two rows (Web `.history-bars`): how the works are grouped, ordered, shown and paged; then the search,
/// the filters and what is done with the checked works. The rows keep their height and places as conditions and checks
/// come and go.
@MainActor
struct LibraryBars: View {
    @Bindable var model: AppModel
    let detail: LibraryBarDetail
    let naming: ModelNaming
    let visibleIDs: [String]
    let writingDisabled: Bool
    @Binding var deletion: LibraryDeletion?
    var onClose: (() -> Void)?
    var onSelectionExport: ([String], String) -> Void = { _, _ in }
    var onImportWorkPack: () -> Void = {}
    @Environment(LibraryChangeNotice.self) private var notice: LibraryChangeNotice?
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }

    var body: some View {
        VStack(spacing: 0) {
            head.padding(.vertical, 9).padding(.horizontal, 12)
            Divider()
            tools.padding(.vertical, 7).padding(.horizontal, 12)
        }
        .disabled(library.mutating || model.isBrowsingLocked)
    }

    /// One line, or as many as the width needs (an upright iPad).
    private var line: AnyLayout {
        detail.wraps ? AnyLayout(WrappingHStack(spacing: 8, fitsItems: true)) : AnyLayout(HStackLayout(spacing: 8))
    }

    // MARK: Heading (Web .modal-head)

    var head: some View {
        LibraryBarRow(wraps: detail.wraps) {
            headLeft
            headActions
        }
    }

    private var headLeft: some View {
        @Bindable var library = library
        return line {
            Text(display.webCopy("historyLibraryTitle", fallback: "ライブラリ"))
                .inkuFont(15, weight: .light).tracking(0.75).fixedSize()
            let importTitle = display.label("作品パックを取り込む", "Import work pack")
            Button(action: onImportWorkPack) { LibraryBarLabel(icon: .libImportPack, title: importTitle, showsWord: detail.showsWords) }
                .buttonStyle(LibraryGhostButtonStyle())
                .accessibilityLabel(importTitle)
                .inkuTooltip(display.tooltipValue(importTitle), placement: .bottom)
            controlGroup(display.webCopy("historyGrouping", fallback: "まとめ方")) {
                LibrarySegments(options: [
                    (LibraryModel.Grouping.timeline, .libChronological, display.webCopy("historyChronologicalMode", fallback: "時系列"),
                     display.tooltip("系譜をまたいで、新しい順に並べます", serverKey: "tooltipHistoryChronological")),
                    (LibraryModel.Grouping.lineage, .btnLineageVertical, display.webCopy("historyLineageMode", fallback: "系譜ごと"),
                     display.tooltip(library.layout == .grid ? "2作品以上の系譜を、起点から世代順に並べます。単独作品は時系列で表示できます。" : "同じ系譜の作品をまとめて表示します。",
                                     serverKey: "tooltipHistoryLineageGrouped")),
                    (LibraryModel.Grouping.description, .tabDescribe, display.webCopy("historyDescriptionMode", fallback: "記述ごと"),
                     display.tooltip("同じ記述の作品を、画の型ごとの列にまとめます（番号と出典の違いは見ません）", serverKey: "tooltipHistoryDescriptionGrouped")),
                ], selection: Binding(get: { library.grouping }, set: { library.grouping = $0 }),
                   words: detail.showsEveryGrouping ? .all : detail.showsChosenGrouping ? .chosen : .none)
            }
            if library.grouping == .description {
                controlGroup(display.webCopy("historyDescriptionOrder", fallback: "並べ方")) {
                    let options: [(value: DescriptionOrder, icon: InkuIconName?, title: String, tooltip: String)] = [
                        (.composition, nil, display.webCopy("historyOrderComposition", fallback: "構図"),
                         display.tooltip("記述の中の作品を、画の型ごとの列に並べます", serverKey: "tooltipHistoryOrderComposition")),
                        (.model, nil, display.webCopy("historyOrderModel", fallback: "モデル"),
                         display.tooltip("記述の中の作品を、描画のモデルごとの列に並べます（作品の多いモデルが左）", serverKey: "tooltipHistoryOrderModel")),
                        (.chronological, nil, display.webCopy("historyOrderChronological", fallback: "時系列"),
                         display.tooltip("記述の中の作品を、新しい順に列を分けず並べます", serverKey: "tooltipHistoryOrderChronological")),
                    ]
                    let order = Binding(get: { library.descriptionOrder }, set: { library.descriptionOrder = $0 })
                    if detail.showsEveryGrouping {
                        LibrarySegments(options: options, selection: order)
                    } else {
                        // These have no icons to leave, so the one chosen stands for the three.
                        Picker(display.webCopy("historyDescriptionOrder", fallback: "並べ方"), selection: order) {
                            ForEach(options, id: \.value) { Text($0.title).tag($0.value) }
                        }
                        .labelsHidden().pickerStyle(.menu).fixedSize().controlSize(.small)
                        .inkuTooltip(options.first { $0.value == library.descriptionOrder }?.tooltip ?? "", placement: .bottom)
                    }
                }
            }
            controlGroup(display.webCopy("historyDisplayFormat", fallback: "表示形式")) {
                LibrarySegments(options: [
                    (LibraryLayout.grid, .libThumbs, display.webCopy("historyThumbsTab", fallback: "サムネイル"),
                     display.tooltip("作品をサムネイルで並べます", serverKey: "tooltipHistoryThumbsTab")),
                    (LibraryLayout.list, .libList, display.webCopy("historyListTab", fallback: "リスト"),
                     display.tooltip("保存情報を一覧表で見比べます", serverKey: "tooltipHistoryListTab")),
                ], selection: Binding(get: { library.layout == .list ? .list : .grid }, set: { library.layout = $0 }),
                   words: detail.showsWords ? .all : .none)
            }
            Picker(display.localized("順序"), selection: $library.order) {
                Text(display.localized("新しい順")).tag(LibraryOrder.newest)
                Text(display.localized("古い順")).tag(LibraryOrder.oldest)
            }
            .labelsHidden().pickerStyle(.menu).fixedSize().controlSize(.small)
            .inkuTooltip(display.tooltip("保存日時の順序を切り替えます。"), placement: .bottom)
            count
            LibraryRefreshButton(library: library, display: display)
        }
    }

    private func controlGroup<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        HStack(spacing: 5) {
            if detail.showsHeadings { Text(title).inkuFont(12).foregroundStyle(.secondary).fixedSize() }
            content()
        }
        .accessibilityElement(children: .contain).accessibilityLabel(title)
    }

    private var count: some View {
        Text(countText(noun: detail.showsChosenGrouping)).inkuFont(12).monospacedDigit().foregroundStyle(.secondary).lineLimit(1).fixedSize()
            .accessibilityLabel(countText(noun: true))
            // The note hides first; the bubble still says why a single work is not here.
            .inkuTooltip(library.isGrouped && library.layout == .grid
                         ? display.tooltipValue(display.webCopy(library.grouping == .description ? "tooltipHistoryDescriptionThumbsCount"
                                                                : "tooltipHistoryLineageThumbsCount", "（2 作品以上）")) : "",
                         placement: .bottom, wide: true, focus: .none)
    }

    private func countText(noun: Bool) -> String {
        if library.isGrouped {
            guard noun else { return "\(library.total)" }
            return LibraryGroupCount.text(library.total, byDescription: library.grouping == .description,
                                          grid: library.layout == .grid && detail.showsNote, display: display)
        }
        return library.total == 0 ? "0 / 0" : "\(library.shownFrom)-\(library.shownTo) / \(library.total)"
    }

    private var headActions: some View {
        line {
            LibraryPager(library: library, display: display, detail: detail)
            if let onClose {
                Button(display.webCopy("historyLibraryReturn", fallback: "制作に戻る")) { onClose() }
                    .buttonStyle(LibraryGhostButtonStyle())
                    .inkuTooltip(display.tooltip("制作に戻る", serverKey: "historyLibraryReturn"), placement: .bottom)
            }
        }
    }

    // MARK: Tools (Web .history-tools)

    var tools: some View {
        LibraryBarRow(wraps: detail.wraps) {
            line {
                searchField
                filters
            }
            line { selectionActions }
        }
    }

    private var filters: some View {
        @Bindable var library = library
        let layout = detail.wraps ? AnyLayout(WrappingHStack(spacing: 4, fitsItems: true)) : AnyLayout(HStackLayout(spacing: 4))
        let clear = display.webCopy("historyClearConditions", fallback: "条件を解除")
        return layout {
            if detail.showsHeadings {
                Text(display.webCopy("historyFilterLabel", fallback: "絞り込み")).inkuFont(12).foregroundStyle(.tertiary).fixedSize()
            }
            filterButton(display.webCopy("historyStarredOnly", fallback: "スターのみ"), icon: library.starredOnly ? .btnStarFilled : .btnStar,
                         isOn: $library.starredOnly,
                         tooltip: display.tooltip("スターを付けた作品だけに絞ります", serverKey: "tooltipHistoryStarredOnly"))
            filterButton(display.webCopy("historyForRevisionOnly", fallback: "推敲マークのみ"), icon: .btnFlag,
                         isOn: $library.revisionOnly,
                         tooltip: display.tooltip("推敲の印を付けた作品に絞り込みます。", serverKey: "tooltipHistoryForRevisionOnly"))
            LibraryModelFilterMenu(library: library, display: display, displayName: naming.displayName, maxWidth: detail.modelFilterWidth)
                .inkuTooltip(display.tooltip("選んだモデルを使った作品だけを表示します。", serverKey: "tooltipHistoryModelFilter"), placement: .bottom, wide: true)
            // Always holds its place, so turning a condition on moves nothing.
            Button(clear) { library.clearConditions() }
                .buttonStyle(LibraryGhostButtonStyle())
                .libraryPlaceholder(!library.conditioned)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(display.webCopy("historyFilterLabel", fallback: "絞り込み"))
    }

    private func filterButton(_ title: String, icon: InkuIconName, isOn: Binding<Bool>, tooltip: String) -> some View {
        LibraryFilterButton(title: title, icon: icon, isOn: isOn, minHeight: 28, showsWord: detail.showsWords)
            .inkuTooltip(tooltip, placement: .bottom)
    }

    @ViewBuilder private var selectionActions: some View {
        let selection = LibrarySelectionPresentation(display: display, selectedIDs: library.selectedIDs)
        LibraryDisabledWhileLoading(library: library, disabled: visibleIDs.isEmpty) {
            Button { library.selectVisible() } label: {
                LibraryBarLabel(icon: .btnSelectAll, title: selection.selectTitle, showsWord: detail.showsWords)
            }
            .buttonStyle(LibraryGhostButtonStyle())
            .accessibilityLabel(selection.selectTitle)
        }
        .inkuTooltip(display.tooltip("このページの作品をすべて選択します", serverKey: "tooltipHistorySelectAll"), placement: .bottom)
        Button(display.webCopy("historyClearSelection", fallback: "すべて解除")) { library.selectedIDs.removeAll() }
            .buttonStyle(LibraryGhostButtonStyle())
            .disabled(selection.clearDisabled)
            .inkuTooltip(display.tooltip("すべてのページで作品の選択を解除します", serverKey: "tooltipHistoryClearSelection"), placement: .bottom)
        // The number has its place before anything is chosen.
        ZStack(alignment: .leading) {
            Text(selection.countText(1000)).hidden()
            Text(selection.countText(library.selectedIDs.count)).foregroundStyle(Color.accentColor)
                .libraryPlaceholder(library.selectedIDs.isEmpty)
        }
        .inkuFont(12).monospacedDigit().lineLimit(1).fixedSize()
        if library.isTrash {
            Button(display.webCopy("historyRestoreSelected", fallback: "選択復元")) {
                Task { await library.change(notice: notice) { await $0.restore() } }
            }
                .buttonStyle(LibraryGhostButtonStyle())
                .disabled(library.selectedIDs.isEmpty || writingDisabled)
                .inkuTooltip(display.tooltip("選択した作品をごみ箱から戻します", serverKey: "tooltipHistoryRestoreSelected"), placement: .bottom)
            let delete = display.webCopy("historyPermanentDelete", fallback: "完全削除")
            Button { deletion = LibraryDeletion(ids: library.selectedIDs.sorted()) } label: {
                LibraryBarLabel(icon: .btnDeletePermanent, title: delete, showsWord: detail.showsWords)
            }
                .buttonStyle(LibraryGhostButtonStyle(danger: true))
                .accessibilityLabel(delete)
                .disabled(library.selectedIDs.isEmpty || writingDisabled)
                .inkuTooltip(display.tooltip("選択した作品を完全に削除します。元に戻せません", serverKey: "tooltipHistoryPermanentDelete"), placement: .bottom)
            Menu {
                Button(display.localized("ごみ箱を空にする"), role: .destructive) { deletion = LibraryDeletion(ids: [], empty: true) }
                    .disabled(library.trashTotal == 0)
            } label: { InkuMenuIcon.image(.btnMore) }
                .inkuBorderlessMenu(hideIndicator: true, includingIOS: true).fixedSize()
                .accessibilityLabel(display.localized("ごみ箱の操作"))
                .disabled(writingDisabled)
        } else {
            Button { deletion = LibraryDeletion(ids: library.selectedIDs.sorted(), movesToTrash: true) } label: { InkuIcon(name: .btnDeleteAll) }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 38))
                .disabled(library.selectedIDs.isEmpty || writingDisabled)
                .accessibilityLabel(display.webCopy("historyMoveToTrash", fallback: "選択削除"))
                .inkuTooltip(display.tooltip("選択した作品をごみ箱へ移します。あとで戻せます", serverKey: "tooltipHistoryMoveToTrash"), placement: .bottom)
            let exportIDs = library.selectedIDs.sorted()
            SavedWorkExportMenu(model: model, count: exportIDs.count,
                                title: display.webCopy("exportLabel", "書き出す"), includesWorkPack: true) { action in
                onSelectionExport(exportIDs, action)
            }.disabled(exportIDs.isEmpty || writingDisabled)
        }
        // A place, not a condition: not filled as the filters are.
        Button(display.label("ごみ箱 (\(library.trashTotal))", "Trash (\(library.trashTotal))")) { library.isTrash.toggle() }
            .buttonStyle(LibraryGhostButtonStyle(marked: library.isTrash))
            .accessibilityAddTraits(library.isTrash ? .isSelected : [])
            .inkuTooltip(display.tooltip("ごみ箱の作品を表示・復元できます。", serverKey: "tooltipHistoryTrashView"), placement: .bottom)
    }

    /// Web 0f579f3d8: drawn like the history strip's search (the same field, so the same box, type size and clear
    /// button), its outside label becoming the placeholder and the label its spoken name. What it matches is unchanged.
    private var searchField: some View {
        @Bindable var library = library
        // The narrowest field would cut the words off, as in the strip's search.
        let placeholder = detail.showsEveryGrouping ? display.webCopy("historySearchPlaceholder", "作品名・記述・ハッシュ・作品ID")
            : display.webCopy("canvasSearchPlaceholderShort", "検索")
        let label = display.webCopy("historySearchLabel", "作品名・記述・ハッシュ・作品IDで検索")
        // HistoryManager.svelte:1090-1097: the field and its "×" inside one box.
        return InkuClearableSearchField(value: $library.query, placeholder: placeholder, label: label, display: display,
                                        onCancel: onClose,
                                        onSearch: { library.query = $0 })
        .frame(width: detail.searchWidth)
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(library.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? InkuColor.border2 : Color.accentColor))
        .inkuTooltip(display.webCopy("historySearchHint", "作品名や記述の一部でも検索できます。ハッシュ値と作品IDは全体か先頭部分、ハッシュ値は下位4桁でも検索できます。"), focus: .text)
    }
}

extension View {
    /// Takes its place without being seen, pressed or read (Web `visibility: hidden`), so nothing beside it moves.
    func libraryPlaceholder(_ hidden: Bool) -> some View {
        opacity(hidden ? 0 : 1).disabled(hidden).accessibilityHidden(hidden)
    }
}

/// The library's arrow to read again; the reading shows in its place, so the row does not move.
@MainActor
private struct LibraryRefreshButton: View {
    let library: LibraryModel
    let display: DisplaySettings

    var body: some View {
        Button { Task { await library.refresh() } } label: {
            Image(systemName: "arrow.clockwise").opacity(library.loading ? 0 : 1)
                .overlay { if library.loading { ProgressView().controlSize(.mini) } }
        }
        .buttonStyle(LibraryGhostButtonStyle())
        .disabled(library.loading)
        .accessibilityLabel(display.localized("更新"))
        .inkuTooltip(display.tooltip("ライブラリを読み直します。"), placement: .bottom)
    }
}

/// Why a listing shows nothing (Web `noMatch` and its messages). The thumbnails leave out groups of one work, so none
/// there does not say that there are none at all, and the way back to every work goes with it.
struct LibraryEmptyListing: Equatable {
    enum Reason: Equatable { case thumbnailGroups(byDescription: Bool), groups(byDescription: Bool), noMatch, trash, library }
    let reason: Reason
    let offersTimeline: Bool
    let offersClearing: Bool

    init(grouping: LibraryModel.Grouping, layout: LibraryLayout, isTrash: Bool, conditioned: Bool) {
        offersClearing = conditioned
        if grouping == .timeline {
            reason = conditioned ? .noMatch : isTrash ? .trash : .library
            offersTimeline = false
        } else {
            let byDescription = grouping == .description
            reason = layout == .grid ? .thumbnailGroups(byDescription: byDescription) : .groups(byDescription: byDescription)
            offersTimeline = layout == .grid
        }
    }

    @MainActor func message(_ display: DisplaySettings) -> String {
        switch reason {
        case .thumbnailGroups(true): display.webCopy("historyDescriptionThumbsEmpty", "ここに並ぶのは、該当する作品が 2 つ以上ある記述だけです。ほかの作品は、あれば時系列に並びます。")
        case .thumbnailGroups(false): display.webCopy("historyLineageThumbsEmpty", "ここに並ぶのは、該当する作品が 2 つ以上ある系譜だけです。ほかの作品は、あれば時系列に並びます。")
        case .groups(true): display.webCopy("historyDescriptionEmpty", "該当する記述はありません。")
        case .groups(false): display.webCopy("historyLineageEmpty", "該当する系譜はありません。")
        case .noMatch: display.webCopy("historyNoMatch", "この条件に合う作品はありません。")
        case .trash: display.localized("ごみ箱へ移した作品をここから戻せます。")
        case .library: display.localized("制作画面で保存した作品がここに表示されます。")
        }
    }

    /// The two that have a heading of their own.
    @MainActor func heading(_ display: DisplaySettings) -> String? {
        switch reason {
        case .trash: display.localized("ごみ箱は空です")
        case .library: display.localized("ライブラリに作品がありません")
        default: nil
        }
    }
}

/// The library as Web `HistoryManager.svelte` (Build1162) lays it out: a heading row, a tool row, then the
/// listing with the preview column beside it. The thumbnail grid holds as many complete rows as fit and pages
/// instead of scrolling. The owner shows it over the whole window and passes `onClose`.
@MainActor
struct LibraryView: View {
    @Bindable var model: AppModel
    @Bindable var preview: LibraryPreviewModel
    let onWorkAction: (SavedWork, String) -> Void
    var writingLocked = false
    /// Web `onClose` ("制作に戻る"). The button is shown only when the owner can close the library.
    var onClose: (() -> Void)? = nil
    var onSelectionExport: ([String], String) -> Void = { _, _ in }
    var onImportWorkPack: () -> Void = {}
    @State private var deletion: LibraryDeletion?
    @State private var loadingGroups: Set<String> = []
    @State private var providers: [ProviderSettings] = []
    // Measurement bookkeeping is not view state. A height notification for every new card
    // used to invalidate the whole library; only an actual page-size change needs a redraw.
    @State private var measurements = LibraryGridMeasurements()
    @State private var modelLines = LibraryModelLineMemo()
    /// Keyboard focus by the work shown on the card (as the lineage view and the history strip): a page turn leaves no card with this id.
    @FocusState private var focusedWorkID: String?
    @State private var movingGridPage = false
    @State private var previewComment = LibraryNoteEditorModel()
    @State private var notice = LibraryChangeNotice()
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }
    private var naming: ModelNaming { ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language) }
    private var writingDisabled: Bool { model.isBusy || writingLocked }
    private var visibleIDs: [String] {
        library.isGrouped
            ? library.groups.flatMap { library.groupMembers[$0.id]?.map(\.id) ?? [$0.representative.id] }
            : library.workIDs
    }
    /// Web `lineageGroupPageSize` (HistoryManager.svelte:326).
    private static let lineageGroupPageSize = 8

    var body: some View {
        surface
        .background(LibraryChrome.panel2)
        .task(id: PreviewReadKey(workID: preview.work?.id, shows: preview.shows,
                                 revision: library.mutationRevision(for: preview.work?.id))) {
            await loadPreview()
        }
        .task(id: model.providerSettingsRevision) { providers = await model.hostSettings().providers }
        .task(id: visibleIDs) { await model.loadWorkActionStates(workIDs: visibleIDs) }
        .onAppear { applyGroupedPageSize() }
        .onChange(of: library.isGrouped) { _, _ in applyGroupedPageSize() }
        // The preview belongs to the works beside it (Web step 3): the trash and the library do not share one.
        .onChange(of: library.isTrash) { _, _ in preview.close() }
        .inkuOnEscape { onClose?() }
        .libraryDeletionAlert($deletion, model: model, writingDisabled: writingDisabled, after: { _ in await model.displayedWorkLeft(next: library.works) })
        .libraryChangeNotice(notice, display: display)
    }

    /// The heading, the tools, the status and the listing; beside them the preview on the Mac and the iPad.
    private var surface: some View {
        GeometryReader { geometry in
            VStack(spacing: 0) {
                LibraryBars(model: model, detail: .fitting(width: geometry.size.width, textScale: display.preferences.textScale,
                                                          english: display.preferences.language == "en", ordered: library.grouping == .description),
                            naming: naming, visibleIDs: visibleIDs, writingDisabled: writingDisabled, deletion: $deletion,
                            onClose: onClose, onSelectionExport: onSelectionExport, onImportWorkPack: onImportWorkPack)
                Divider()
                statusRows
                HStack(spacing: 0) {
                    listing.frame(maxWidth: .infinity, maxHeight: .infinity)
                    if preview.work != nil {
                        Divider()
                        previewContent.frame(minWidth: 280, idealWidth: 360, maxWidth: 360, maxHeight: .infinity)
                    }
                }
            }
        }
    }

    // MARK: Status rows (Web .history-selection-reset)

    @ViewBuilder private var statusRows: some View {
        if let error = library.errorText, library.total > 0 {
            HStack(alignment: .top, spacing: 8) {
                Image(systemName: "exclamationmark.triangle").foregroundStyle(.red)
                Text(error).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                Button(display.localized("再読込")) { Task { await library.refresh() } }.buttonStyle(LibraryGhostButtonStyle())
            }
            .inkuFont(12).padding(.vertical, 5).padding(.horizontal, 12)
            Divider()
        } else if library.mutating {
            HStack(spacing: 8) { ProgressView().controlSize(.small); Text(display.localized("変更を保存中")) }
                .inkuFont(12).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.horizontal, 12)
            Divider()
        } else if !library.status.isEmpty {
            Text(display.message(library.status)).inkuFont(12).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.horizontal, 12)
            Divider()
        }
    }

    // MARK: Listing

    @ViewBuilder
    private var listing: some View {
        // Works first: while a page is shown, the loading flag is not read here, so loading does not redraw the grid.
        if library.works.isEmpty && library.loading {
            ProgressView(display.localized("ライブラリを読み込み中")).frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if let error = library.errorText, library.total == 0 {
            ContentUnavailableView {
                Label(display.localized("ライブラリを読み込めません"), systemImage: "exclamationmark.triangle")
            } description: {
                Text(error).textSelection(.enabled)
            } actions: {
                Button(display.localized("再読込")) { Task { await library.refresh() } }
            }
        } else if library.total == 0 {
            emptyLibrary
        } else if library.grouping == .description {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 16) {
                    ForEach(library.groups) { group in
                        DescriptionLibraryGroup(model: model, group: group, members: library.groupMembers[group.id] ?? [],
                            records: library.descriptionCompositions, naming: naming, order: library.descriptionOrder,
                            onOpen: openInWorkTab, onPreview: openWork)
                    }
                }.padding(12)
            }
        } else if library.isGrouped {
            lineageList
        } else if library.layout == .list {
            alignedList
        } else {
            thumbGrid
        }
    }

    /// Web `.history-thumb-grid-wrap` (padding 8/10/6) holding `repeat(auto-fill, minmax(142px, 1fr))`, gap 8.
    private var thumbGrid: some View {
        GeometryReader { geometry in
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: LibraryGridPaging.minCardWidth), spacing: LibraryGridPaging.gap, alignment: .top)],
                          alignment: .leading, spacing: LibraryGridPaging.gap) {
                    // Reuse the finite page's native card slots instead of destroying every
                    // button/menu on each turn. Work-specific state has its own identity below.
                    ForEach(Array(library.works.enumerated()), id: \.offset) { slot, work in
                        gridCard(work, slot: slot, columns: LibraryGridPaging.columns(width: geometry.size.width - 20))
                    }
                }
                .padding(.top, 8).padding(.horizontal, 10).padding(.bottom, 6)
            }
            // A page holds only complete rows; an always-on scroller would also take width from the columns.
            .scrollIndicators(.hidden)
            .inkuFocusSection()
            .background { focusFollower(scroll: nil) }
            // Web: the grid's effect is made again when it appears, with its ceiling at 100 (I-768).
            .onAppear { measurements.fit.restart(); reportPageSize(viewport: geometry.size) }
            .onChange(of: geometry.size) { _, size in reportPageSize(viewport: size) }
        }
    }

    private func focusFollower(scroll: ScrollViewProxy?) -> some View {
        LibraryFocusFollower(library: library, preview: preview, focus: $focusedWorkID, scroll: scroll)
    }

    /// Web `calculatePageSize` and its ResizeObserver (HistoryManager.svelte:828-921), by `LibraryGridPageFit`.
    /// Every new size keeps the first work, as Web `setPageSize` does: a new viewport (the window, or the preview
    /// column opening and closing) and taller cards on the shown page alike.
    private func reportPageSize(viewport size: CGSize) {
        measurements.fit.measure(viewport: size)
        guard !library.isGrouped, library.layout != .list,
              let size = measurements.fit.pageSize(workIDs: library.workIDs) else { return }
        library.resizePageKeepingFirstWork(to: size)
    }

    private func recordCardSize(_ size: CGSize, for id: String) {
        guard measurements.fit.record(size, for: id) else { return }
        reportPageSize(viewport: measurements.fit.viewport)
    }

    /// Lineage groups page by eight (Web); leaving them hands the size back to the measured grid.
    private func applyGroupedPageSize() {
        if library.isGrouped {
            if library.pageSize != Self.lineageGroupPageSize { library.pageSize = Self.lineageGroupPageSize }
        } else if measurements.fit.viewport != .zero {
            measurements.fit.restart()
            reportPageSize(viewport: measurements.fit.viewport)
        }
    }

    // MARK: Cards (Web .manager-thumb-wrap)

    /// The card takes values read here, so SwiftUI rebuilds a slot only when what it shows changed.
    private func gridCard(_ work: SavedWork, slot: Int, columns: Int) -> some View {
        LibraryGridCard(
            model: model, work: work, slot: slot, columns: columns,
            label: LibraryCardLabel.shown(model.savedDisplayLabels[work.id]),
            generation: work.lineageNodeID.flatMap { library.generations[$0] },
            batchLine: model.savedBatchLineNumbers[work.id],
            selected: library.selectedIDs.contains(work.id),
            previewed: preview.work?.id == work.id,
            shown: model.selectedWorkID == work.id,
            focused: focusedWorkID == work.id,
            browsingLocked: model.isBrowsingLocked,
            writingDisabled: writingDisabled,
            mutating: library.mutating,
            hashCopied: library.copiedHash == work.id,
            modelLines: modelLines.lines(for: work, providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language),
            strings: LibraryGridCardStrings(title: model.workPresentationTitle(work), display: display,
                                             selected: library.selectedIDs.contains(work.id), copied: library.copiedHash == work.id),
            focus: $focusedWorkID,
            actions: LibraryGridCardActions(open: openWork, openThumbnail: openThumbnail, openLineage: openLineage, move: moveGridFocus,
                                            recordSize: recordCardSize, menu: menuActions))
            .equatable()
    }

    private func moveGridFocus(slot: Int, direction: LibraryGridPaging.Direction, columns: Int) -> KeyPress.Result {
        guard let focusedID = focusedWorkID, library.works.indices.contains(slot), library.works[slot].id == focusedID else { return .ignored }
        guard !model.isBrowsingLocked, !library.mutating, !library.loading, !movingGridPage else { return .handled }
        let destination = LibraryGridPaging.destination(slot: slot, direction: direction, columns: columns,
            count: library.works.count, hasPrevious: library.hasNewer, hasNext: library.shownTo < library.total)
        switch destination {
        case .stay: break
        case .slot(let next):
            guard library.works.indices.contains(next) else { return .handled }
            focusedWorkID = library.works[next].id
            openWork(library.works[next])
        case .previousPage, .nextPage:
            movingGridPage = true
            let previous = destination == .previousPage
            let targetPage = library.page + (previous ? -1 : 1)
            let pageSize = library.pageSize
            let position = previous ? library.shownFrom - 2 : library.shownTo
            let filter = library.filter
            Task { @MainActor in
                defer { movingGridPage = false }
                await library.setPage(targetPage)
                guard !model.isBrowsingLocked, !library.mutating, !library.loading, library.errorText == nil,
                      !library.isGrouped, library.layout == .grid, library.filter == filter, library.pageSize == pageSize,
                      let index = LibraryGridPaging.pageTargetIndex(position: position, offset: library.shownFrom - 1,
                                                                   count: library.works.count) else { return }
                let work = library.works[index]
                openWork(work)
                library.requestVisibleFocus(workID: work.id)
            }
        }
        return .handled
    }

    private var currentBadge: some View { LibraryCurrentBadge(display: display) }

    private func selectionCheck(_ work: SavedWork) -> some View {
        let selected = library.selectedIDs.contains(work.id)
        return Button { library.toggleSelection(work.id) } label: { LibrarySelectionBox(selected: selected) }
            .buttonStyle(.plain)
            .accessibilityLabel(display.localizedFormat("%@ を選択", model.workPresentationTitle(work)))
            .accessibilityValue(display.localized(selected ? "選択済み" : "未選択"))
            .disabled(library.mutating || model.isBrowsingLocked)
            .inkuTooltip(display.tooltip(selected ? "作品の選択を解除" : "作品を選択"))
    }

    // MARK: List (Web .history-table)

    @ViewBuilder private var alignedList: some View {
        Table(library.works.map { LibraryTableRow(work: $0) }, selection: Binding<String?>(
            get: { preview.work?.id },
            set: { id in if let work = library.works.first(where: { $0.id == id }) { openWork(work) } }
        )) {
            TableColumn("") { row in selectionCheck(row.work) }.width(32)
            TableColumn(display.webCopy("historyImageHeader", fallback: "画像")) { row in
                HStack(spacing: 6) {
                    LibraryTableThumbnail(locked: model.isBrowsingLocked, preview: { openWork(row.work) },
                                          open: { openThumbnail(row.work) }) {
                        ArtworkThumbnail(work: row.work, thumbnails: model.thumbnails).frame(width: 48, height: 36)
                    }
                    .inkuTooltip(display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle"))
                    LibraryWorkMarks(model: model, work: row.work, showRevision: false).disabled(writingDisabled)
                }
            }.width(88)
            TableColumn(display.webCopy("historyDescriptionHeader", fallback: "記述")) { row in
                VStack(alignment: .leading, spacing: 3) {
                    if let label = model.savedDisplayLabels[row.work.id] {
                        Text(label).inkuFont(11, weight: .semibold).foregroundStyle(.secondary)
                    }
                    LibraryExpandableTitle(work: row.work, display: display, size: 14)
                    if let note = library.loadedAnnotation(for: row.id)?.note, !note.isEmpty {
                        Text(note).inkuFont(10).foregroundStyle(.secondary).lineLimit(1)
                    }
                }.padding(.vertical, 3)
            }.width(min: 170, ideal: 300)
            TableColumn(display.webCopy("historyCreatedAtHeader", fallback: "作成日時")) { row in
                Text(Date(timeIntervalSince1970: Double(row.work.at) / 1000).formatted(date: .numeric, time: .shortened))
                    .inkuFont(12)
            }.width(min: 105, ideal: 116)
            TableColumn(display.webCopy("historyModelHeader", fallback: "モデル")) { row in
                LibraryModelLinesView(work: row.work, display: display, naming: naming)
            }.width(min: 130, ideal: 190)
            TableColumn(display.webCopy("historyCatalogHeader", fallback: "色カタログ")) { row in
                Text(ColorCatalogDisplay.name(id: row.work.renderColorCatalogID ?? row.work.catalogID, recorded: row.work.renderColorCatalogName)
                     ?? display.localized("未記録"))
                    .inkuFont(12).lineLimit(1)
            }.width(min: 70, ideal: 100)
            TableColumn(display.webCopy("historySvgSizeHeader", fallback: "SVGサイズ")) { row in
                Text(ByteCountFormatter.string(fromByteCount: svgBytes(row.work), countStyle: .file))
                    .inkuFont(12).monospacedDigit()
            }.width(74)
            TableColumn(display.webCopy("historyIdHeader", fallback: "ID")) { row in
                HStack(spacing: 3) {
                    Button("#") { library.copyHash(row.work.id) }.buttonStyle(.borderless)
                        .inkuFont(11, design: .monospaced)
                        .inkuTooltip(hashCopyTooltip(row.work.id))
                    // HistoryManager.svelte:1501 `.table-hash-generation`: from the second generation on, 3pt after "#".
                    if let generation = row.work.lineageNodeID.flatMap({ library.generations[$0] }), generation >= 2 {
                        LibraryHashGeneration(generation: generation, size: 11,
                                              title: display.webCopy("historyGenerationTitle", fallback: "世代番号"),
                                              tooltip: display.tooltip("世代番号", serverKey: "historyGenerationTitle"))
                    }
                }
            }.width(72)
            TableColumn(display.webCopy("historyActionHeader", fallback: "操作")) { row in
                HStack(spacing: 4) {
                    LibraryWorkMarks(model: model, work: row.work, spacing: 4, showStar: false).disabled(writingDisabled)
                    if !library.isTrash {
                        Button { deletion = LibraryDeletion(ids: [row.work.id], movesToTrash: true) } label: { InkuIcon(name: .btnDeleteAll) }
                            .buttonStyle(.borderless)
                            .accessibilityLabel(display.localized("ごみ箱に移動"))
                            .disabled(library.mutating || writingDisabled)
                    }
                    Menu { workMenu(row.work) } label: { InkuMenuIcon.image(.btnMore) }
                        .inkuBorderlessMenu(hideIndicator: true, includingIOS: true).fixedSize()
                        .accessibilityLabel(display.localized("作品の操作"))
                        .inkuTooltip(tip("作品の操作"))
                }
            }.width(min: 110, ideal: 120)
        }
        .inkuTableMenu(forSelectionType: String.self) { ids in
            if let id = ids.first, let work = library.works.first(where: { $0.id == id }) { workMenu(work) }
        } primaryAction: { ids in
            // HistoryManager.svelte:1268: a double click on a row opens the work (Return as well, as macOS tables do).
            // An iOS tap would run it at once, so iOS opens from the picture's double tap instead.
            if let id = ids.first, let work = library.works.first(where: { $0.id == id }) { openThumbnail(work) }
        }
        .background { focusFollower(scroll: nil) }
    }

    private var emptyLibrary: some View {
        let empty = LibraryEmptyListing(grouping: library.grouping, layout: library.layout, isTrash: library.isTrash, conditioned: library.conditioned)
        return ContentUnavailableView {
            let icon = library.isTrash ? "trash" : "square.grid.2x2"
            if let heading = empty.heading(display) { Label(heading, systemImage: icon) } else { Image(systemName: icon) }
        } description: {
            Text(empty.message(display))
        } actions: {
            if empty.offersTimeline {
                Button(display.webCopy("historyShowChronological", fallback: "時系列で見る")) { library.grouping = .timeline }
            }
            if empty.offersClearing {
                Button(display.webCopy("historyClearConditions", fallback: "条件を解除")) { library.clearConditions() }
            }
            if empty.reason == .library {
                Button(display.localized("制作へ")) {
                    onClose?()
                    NotificationCenter.default.post(name: .inkuOpenSection, object: "create")
                }
            }
        }
    }

    // MARK: Lineage groups (Web .lineage-history-list)

    private var lineageList: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 10) {
                    ForEach(library.groups) { group in groupCard(group) }
                }
                .padding(.top, 10).padding(.horizontal, 12).padding(.bottom, 16)
            }
            .inkuFocusSection()
            .background { focusFollower(scroll: proxy) }
        }
    }

    private func groupCard(_ group: LibraryGroup) -> some View {
        let thumbs = library.layout != .list
        let open = thumbs || library.expandedGroups.contains(group.id)
        let members = library.groupMembers[group.id] ?? []
        let current = model.selectedWorkID.map { id in members.contains { $0.id == id } || group.representative.id == id } ?? false
        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                if !thumbs {
                    LibraryClickButton(preview: { openWork(group.representative.work) },
                                       open: { openThumbnail(group.representative.work) }) {
                        ArtworkThumbnail(work: group.representative.work, thumbnails: model.thumbnails).frame(width: 56, height: 56)
                    }
                    .buttonStyle(.plain)
                    .inkuTooltip(display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle"))
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(model.groupRepresentativeTitle(group.representative.work))
                        .inkuFont(12, weight: .semibold).lineLimit(1)
                    Text(groupSummary(group)).inkuFont(10).foregroundStyle(.tertiary).lineLimit(1)
                    if current {
                        Text(display.webCopy("historyCurrentLineage", fallback: "表示中作品の系譜"))
                            .inkuFont(10).foregroundStyle(Color.accentColor)
                            .padding(.vertical, 2).padding(.horizontal, 6)
                            .background(Color.accentColor.opacity(0.14), in: Capsule())
                    }
                }
                Spacer(minLength: 0)
                if loadingGroups.contains(group.id) { ProgressView().controlSize(.small) }
                if !thumbs {
                    Button(display.webCopy(open ? "historyLineageCollapse" : "historyLineageExpand", fallback: open ? "閉じる" : "作品を表示")) {
                        toggleGroup(group.id)
                    }
                    .buttonStyle(LibraryGhostButtonStyle())
                    .disabled(loadingGroups.contains(group.id))
                    .inkuTooltip(display.tooltip("この系譜の作品を開いて一覧します", serverKey: "historyLineageExpandTitle"))
                }
            }
            .padding(.vertical, 9).padding(.horizontal, 10)
            if open {
                Divider()
                HStack(spacing: 6) {
                    Spacer(minLength: 0)
                    Button(display.localized("系譜")) { openLineage(group.representative.work) }
                        .buttonStyle(LibraryGhostButtonStyle())
                        .disabled(model.isBrowsingLocked || group.representative.work.lineageNodeID == nil)
                        .inkuTooltip(display.tooltip("この作品の系譜を開きます。"))
                    Button(display.webCopy("historySelectLineage", fallback: "この系譜をすべて選択")) {
                        Task { await library.selectGroup(group.id) }
                    }
                    .buttonStyle(LibraryGhostButtonStyle())
                    .disabled(library.mutating || model.isBrowsingLocked || library.loading)
                    .inkuTooltip(display.tooltip("この系譜の作品をすべて選択します", serverKey: "historySelectLineageTitle"))
                }
                .padding(.vertical, 6).padding(.horizontal, 10)
                Divider()
                VStack(alignment: .leading, spacing: 8) {
                    if loadingGroups.contains(group.id), members.isEmpty {
                        ProgressView(display.localized("作品を読み込み中")).frame(maxWidth: .infinity).padding(12)
                    } else if thumbs {
                        // Web wraps the generations with minmax(132px, 1fr) rather than a horizontal lane.
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 132), spacing: 8, alignment: .top)], alignment: .leading, spacing: 8) {
                            ForEach(members) { item in memberCard(item.work).id(item.id) }
                        }
                    } else {
                        ForEach(members) { item in memberRow(item.work).id(item.id) }
                    }
                    HStack {
                        Text(display.localizedFormat("%ld / %ld 作品", members.count, library.groupMemberTotals[group.id] ?? group.itemCount))
                            .inkuFont(10).monospacedDigit().foregroundStyle(.secondary)
                        Spacer()
                        if members.count < (library.groupMemberTotals[group.id] ?? 0) {
                            Button(display.localized("さらに表示")) { loadMore(group.id) }
                                .buttonStyle(LibraryGhostButtonStyle()).disabled(loadingGroups.contains(group.id))
                        }
                    }
                }
                .padding(.top, 8).padding(.horizontal, 10).padding(.bottom, 12)
                .background(Color.accentColor.opacity(thumbs ? 0.05 : 0))
            }
        }
        .background(.background)
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .overlay {
            RoundedRectangle(cornerRadius: 8).stroke(current ? Color.accentColor : LibraryChrome.border, lineWidth: current ? 2 : 1)
        }
        .overlay(alignment: .leading) {
            if thumbs { UnevenRoundedRectangle(topLeadingRadius: 8, bottomLeadingRadius: 8).fill(current ? Color.accentColor : LibraryChrome.border).frame(width: 3) }
        }
        .contextMenu {
            Button(display.webCopy("historySelectLineage", fallback: "この系譜をすべて選択"), systemImage: "checkmark.square") { Task { await library.selectGroup(group.id) } }
                .disabled(library.mutating || model.isBrowsingLocked)
            Button(display.localized("系譜"), systemImage: "point.3.connected.trianglepath.dotted") { openLineage(group.representative.work) }
                .disabled(model.isBrowsingLocked || group.representative.work.lineageNodeID == nil)
        }
    }

    private func groupSummary(_ group: LibraryGroup) -> String {
        let latest = Date(timeIntervalSince1970: Double(group.latestAt) / 1000).formatted(date: .numeric, time: .shortened)
        return display.label("作品 \(group.itemCount)件 · スター \(group.starredCount)件 · 推敲マーク \(group.revisionCount)件 · \(latest)",
                             "\(group.itemCount) work\(group.itemCount == 1 ? "" : "s") · \(group.starredCount) starred · \(group.revisionCount) revision mark\(group.revisionCount == 1 ? "" : "s") · \(latest)")
    }

    /// Web `.lineage-member`: padding 5, the picture at most 110 high, a 10px one-line description, then its marks.
    private func memberCard(_ work: SavedWork) -> some View {
        let selected = library.selectedIDs.contains(work.id)
        return VStack(alignment: .leading, spacing: 4) {
            LibraryClickButton(preview: { openWork(work) }, open: { openThumbnail(work) }) {
                VStack(alignment: .leading, spacing: 4) {
                    ArtworkThumbnail(work: work, thumbnails: model.thumbnails)
                        .aspectRatio(82.0 / 58.0, contentMode: .fit)
                        .frame(maxWidth: .infinity, maxHeight: 110)
                    Text(model.workPresentationTitle(work))
                        .inkuFont(10).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            .buttonStyle(.plain).disabled(model.isBrowsingLocked)
            .inkuTooltip(display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle"))
            .overlay(alignment: .topLeading) { selectionCheck(work).padding(3) }
            .overlay(alignment: .topTrailing) {
                // HistoryManager.svelte:1054 `.lineage-generation-badge`, in the thumbnail lane only.
                if model.selectedWorkID == work.id { currentBadge.padding(3) }
                else if library.layout != .list { generationBadge(work).padding(8) }
            }
            HStack(spacing: 4) {
                LibraryWorkMarks(model: model, work: work, spacing: 4).disabled(writingDisabled)
                Spacer(minLength: 0)
                Menu { workMenu(work) } label: { InkuMenuIcon.image(.btnMore) }
                    .inkuBorderlessMenu(hideIndicator: true)
                    .fixedSize().accessibilityLabel(display.localized("作品の操作"))
            }
            .inkuFont(12).buttonStyle(.borderless)
        }
        .padding(5)
        .modifier(LibraryCardSurface(current: selected || model.selectedWorkID == work.id, cornerRadius: 4))
        .contextMenu { workMenu(work) }
    }

    /// Web list-mode `.lineage-member`: check, 48px picture, description, actions on one row.
    private func memberRow(_ work: SavedWork) -> some View {
        HStack(spacing: 8) {
            selectionCheck(work)
            LibraryClickButton(preview: { openWork(work) }, open: { openThumbnail(work) }) {
                HStack(spacing: 8) {
                    ArtworkThumbnail(work: work, thumbnails: model.thumbnails).frame(width: 48, height: 48)
                    Text(model.workPresentationTitle(work))
                        .inkuFont(10).foregroundStyle(.secondary).lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }.contentShape(Rectangle())
            }
            .buttonStyle(.plain).disabled(model.isBrowsingLocked)
            .inkuTooltip(display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle"))
            LibraryWorkMarks(model: model, work: work, spacing: 4).disabled(writingDisabled)
            Menu { workMenu(work) } label: { InkuMenuIcon.image(.btnMore) }
                .inkuBorderlessMenu(hideIndicator: true)
                .fixedSize().accessibilityLabel(display.localized("作品の操作"))
        }
        .inkuFont(12)
        .padding(5)
        .modifier(LibraryCardSurface(current: library.selectedIDs.contains(work.id) || model.selectedWorkID == work.id, cornerRadius: 4))
        .contextMenu { workMenu(work) }
    }

    // MARK: Actions

    private func openWork(_ work: SavedWork) {
        guard !model.isBrowsingLocked else { return }
        preview.show(work)
    }

    /// Web `openThumbnail` (HistoryManager.svelte:638): one click previews and a double click opens the work, in the
    /// work tab on the timeline and in the lineage tab in a lineage view. Nothing opens from the trash.
    private func openThumbnail(_ work: SavedWork) {
        guard !library.isTrash, !work.trashed, !model.isBrowsingLocked else { return }
        if library.grouping == .lineage { openLineage(work) } else { openInWorkTab(work) }
    }

    /// Web `openLibraryWork(item, 'canvas')`: the work shown in Create's work tab, the library closed.
    private func openInWorkTab(_ work: SavedWork) {
        Task {
            do {
                let saved = try await library.fullWork(id: work.id)
                guard !saved.trashed, !model.isBrowsingLocked, !Task.isCancelled else { return }
                await model.openWorkForAuthor(saved) {
                    guard !model.isBrowsingLocked else { return }
                    onClose?()
                    NotificationCenter.default.post(name: .inkuOpenSection, object: "create", userInfo: ["workID": saved.id])
                }
            } catch { model.errorText = error.localizedDescription }
        }
    }

    private func openInCreate(_ work: SavedWork) {
        guard preview.work?.id == work.id, !model.isBrowsingLocked else { return }
        Task {
            do {
                if try await preview.openInCreate(app: model) {
                    onClose?()
                    NotificationCenter.default.post(name: .inkuOpenSection, object: "create", userInfo: ["workID": work.id])
                }
            } catch { model.errorText = error.localizedDescription }
        }
    }

    private func openLineage(_ work: SavedWork) {
        guard !model.isBrowsingLocked else { return }
        Task {
            do {
                let saved = try await library.fullWork(id: work.id)
                guard !model.isBrowsingLocked, !Task.isCancelled else { return }
                await model.openWorkForAuthor(saved) {
                    await library.loadLineage(work: saved)
                    onClose?()
                    NotificationCenter.default.post(name: .inkuOpenSection, object: "lineage", userInfo: ["workID": saved.id])
                }
            } catch { model.errorText = error.localizedDescription }
        }
    }

    private func svgBytes(_ work: SavedWork) -> Int64 {
        library.svgSizes[work.id] ?? SavedWorkFacts.svgBytes(work)
    }

    private func performWorkAction(_ work: SavedWork, _ action: String) {
        Task {
            do {
                let saved = try await library.fullWork(id: work.id)
                guard !Task.isCancelled else { return }
                onWorkAction(saved, action)
            } catch { model.errorText = error.localizedDescription }
        }
    }

    private func workMenu(_ work: SavedWork) -> some View {
        LibraryWorkMenu(model: model, work: work, writingDisabled: writingDisabled, actions: menuActions)
    }

    private var menuActions: LibraryWorkMenuActions {
        LibraryWorkMenuActions(open: openWork, openInCreate: openInCreate, perform: performWorkAction, openLineage: openLineage,
                               delete: { deletion = $0 })
    }

    private func toggleGroup(_ id: String) {
        loadingGroups.insert(id)
        Task { await library.toggleGroup(id); loadingGroups.remove(id) }
    }

    private func loadMore(_ id: String) {
        loadingGroups.insert(id)
        Task { await library.loadGroup(root: id, append: true); loadingGroups.remove(id) }
    }

    // MARK: Preview (Web .history-preview, minmax(280px, 360px))

    @ViewBuilder
    private var previewContent: some View {
        if let work = preview.work {
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text(display.webCopy("historyPreviewTitle", fallback: "作品プレビュー")).inkuFont(13, weight: .semibold)
                        Spacer()
                        // Web HistoryManager.svelte:1160 (`has-icon`): btn-close before the word.
                        Button { preview.close() } label: {
                            HStack(spacing: 5) { InkuIcon(name: .btnClose); Text(display.webCopy("closeLabel", fallback: "閉じる")) }
                        }
                            .buttonStyle(LibraryGhostButtonStyle())
                            .accessibilityLabel(display.localized("プレビューを閉じる"))
                            .inkuTooltip(tip("プレビューを閉じる"))
                    }
                    LibraryPreviewPanel(model: model, preview: preview, comment: previewComment, work: work,
                                        naming: naming, onOpen: openInCreate, onLineage: openLineage,
                                        onWorkAction: performWorkAction, writingLocked: writingDisabled, storedSVGBytes: svgBytes(work))
                        .id(work.id)
                    if let error = preview.errorText {
                        Text(error).inkuFont(12).foregroundStyle(.red).textSelection(.enabled)
                        Button(display.localized("再試行")) {
                            Task { await loadPreview() }
                        }.buttonStyle(LibraryGhostButtonStyle())
                    }
                }.padding(12)
            }
            .background(LibraryChrome.panel2)
        }
    }

    private func loadPreview() async {
        await preview.loadAnnotation(using: { id in
            try await model.auxiliaryDatabase().libraryAnnotation(id: id)
        }, readWork: { id in try await model.auxiliaryDatabase().work(id: id) }, closesWhenTrashed: true)
    }

    private func tip(_ key: String) -> String { display.tooltip(key) }

    /// HistoryManager.svelte:1134,1198: "copied" for 1.2 s after the click.
    private func hashCopyTooltip(_ hash: String) -> String {
        library.copiedHash == hash ? display.tooltip("コピーしました", serverKey: "promptCopied")
            : display.tooltip("作品UUIDをコピー", serverKey: "historyIdCopyTitle")
    }

    @ViewBuilder private func generationBadge(_ work: SavedWork) -> some View {
        if let generation = work.lineageNodeID.flatMap({ library.generations[$0] }) {
            Text("\(generation)")
                .font(.system(size: 9 * display.preferences.textScale, weight: .regular))
                .monospacedDigit().foregroundStyle(Color.accentColor)
                .padding(.horizontal, 5).padding(.vertical, 1).frame(minWidth: 16)
                .background(Color.accentColor.opacity(0.14), in: RoundedRectangle(cornerRadius: 8))
                .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color.clear))
                .inkuTooltip(display.tooltip("世代番号", serverKey: "historyGenerationTitle"), focus: .none)
        }
    }

    private struct PreviewReadKey: Equatable {
        let workID: String?
        let shows: Int
        let revision: Int
    }
}

@MainActor
private final class LibraryGridMeasurements {
    var fit = LibraryGridPageFit()
}

/// Web `modelLines` of each card resolves both references against every connection and the bundled catalog; a
/// page repeats a few model pairs, so they are worked out once per pair until the connections change. The
/// thumbnail card names the model without its provider (`.modelShortName`, Web Build 1584).
@MainActor
private final class LibraryModelLineMemo {
    private var providers: [ProviderSettings] = []
    private var stageProvider = ""
    private var language = ""
    private var naming = ModelNaming()
    private var lines: [String: [ModelNaming.Line]] = [:]

    func lines(for work: SavedWork, providers: [ProviderSettings], stageProvider: String, language: String) -> [ModelNaming.Line] {
        if providers != self.providers || stageProvider != self.stageProvider || language != self.language {
            self.providers = providers
            self.stageProvider = stageProvider
            self.language = language
            naming = ModelNaming(providers: providers, stageProvider: stageProvider, language: language)
            lines.removeAll()
        }
        let key = (work.stage1Model ?? "") + "\u{0}" + (work.stage2Model ?? "")
        if let known = lines[key] { return known }
        let computed = naming.cardLines(stage1: work.stage1Model, stage2: work.stage2Model, compactName: .modelShortName)
        lines[key] = computed
        return computed
    }
}


struct LibraryDeletion: Identifiable {
    let id = UUID()
    let ids: [String]
    var empty = false
    var movesToTrash = false
}

extension LibraryDeletion {
    /// Web `askTrash` and `askPermanentDelete`. `trashed` is how many works emptying the trash deletes.
    @MainActor func question(display: DisplaySettings, trashed: Int) -> InkuConfirmation {
        let count = empty ? trashed : ids.count
        let number = count.formatted(.number.locale(Locale(identifier: "en_US")))
        if movesToTrash {
            let run = display.webCopy("confirmTrashRun", "ごみ箱へ移動")
            return InkuConfirmation(heading: run, message: display.label("\(number)件をごみ箱に移動しますか？ あとで戻せます。",
                "Move \(number) \(count == 1 ? "work" : "works") to trash? You can restore \(count == 1 ? "it" : "them") later."), runLabel: run)
        }
        let run = display.webCopy("confirmPermanentDeleteRun", "完全に削除")
        return InkuConfirmation(heading: run, message: display.label("\(number)件を完全に削除しますか？ 元に戻せません。系譜には削除済みの節点が残ります。",
            "Permanently delete \(number) \(count == 1 ? "item" : "items")? This cannot be undone. The deleted \(count == 1 ? "node remains" : "nodes remain") in the lineage."),
            runLabel: run, destructive: true)
    }
}

extension View {
    /// The confirmation before a work goes to the trash or is deleted, shared by the library and the history strip.
    func libraryDeletionAlert(_ deletion: Binding<LibraryDeletion?>, model: AppModel, writingDisabled: Bool,
                              after: @escaping ([String]) async -> Void = { _ in }) -> some View {
        modifier(LibraryDeletionConfirmation(deletion: deletion, model: model, writingDisabled: writingDisabled, after: after))
    }

    /// Asks `question` while `item` holds a request; `run` makes it once the author goes on.
    func libraryConfirmation<Request: Identifiable>(_ item: Binding<Request?>, display: DisplaySettings,
                                                    question: @escaping (Request) -> InkuConfirmation,
                                                    run: @escaping (Request) -> Void) -> some View {
        modifier(LibraryRequestConfirmation(item: item, display: display, question: question, run: run))
    }
}

private struct LibraryRequestConfirmation<Request: Identifiable>: ViewModifier {
    @Binding var item: Request?
    let display: DisplaySettings
    let question: (Request) -> InkuConfirmation
    let run: (Request) -> Void
    @State private var confirmer = InkuConfirmer()

    func body(content: Content) -> some View {
        content
            .inkuConfirmation(confirmer, display: display)
            .onChange(of: item?.id) { _, _ in
                guard let request = item else { return }
                item = nil
                Task { if await confirmer.ask(question(request)) == .run { run(request) } }
            }
    }
}

private struct LibraryDeletionConfirmation: ViewModifier {
    @Binding var deletion: LibraryDeletion?
    let model: AppModel
    let writingDisabled: Bool
    let after: ([String]) async -> Void
    @Environment(LibraryChangeNotice.self) private var notice: LibraryChangeNotice?

    func body(content: Content) -> some View {
        let library = model.library
        content.libraryConfirmation($deletion, display: model.display,
                                    question: { $0.question(display: model.display, trashed: library.trashTotal) }) { request in
            guard !library.mutating, !writingDisabled else { return }
            Task {
                await library.change(notice: notice) {
                    if request.movesToTrash { await $0.trash(ids: request.ids) }
                    else if request.empty { await $0.emptyTrash() }
                    else { await $0.permanentlyDelete(ids: request.ids) }
                }
                await after(request.ids)
            }
        }
    }
}

private struct LibraryTableRow: Identifiable {
    let work: SavedWork
    var id: String { work.id }
}

/// The pager reads the loading flag itself, so the start and end of a page read redraw these buttons and not the
/// whole library.
@MainActor
private struct LibraryPager: View {
    let library: LibraryModel
    let display: DisplaySettings
    var detail = LibraryBarDetail.full

    var body: some View {
        let newer = display.webCopy("historyNewer", fallback: "新しい"), older = display.webCopy("historyOlder", fallback: "古い")
        let arrowWidth: CGFloat = detail.showsWords ? 74 : 32
        let layout = detail.wraps ? AnyLayout(WrappingHStack(spacing: 6, fitsItems: true)) : AnyLayout(HStackLayout(spacing: 6))
        layout {
            if !library.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                Button {
                    library.query = ""
                } label: {
                    Text(display.webCopyFormat("historySearchActive", "検索中「%@」", library.query.trimmingCharacters(in: .whitespacesAndNewlines)) + " ×")
                        .lineLimit(1).truncationMode(.tail).frame(maxWidth: 256)
                        .padding(.horizontal, 10).padding(.vertical, 5)
                        .foregroundStyle(Color.accentColor)
                        .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color.accentColor))
                }.buttonStyle(.plain)
                    .inkuTooltip(display.tooltip("検索をクリア", serverKey: "historySearchClear"))
            }
            Button(display.webCopy("historyLatest", fallback: "最新")) { Task { await library.setLatestPage() } }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 54))
                .disabled(!library.hasNewer || library.loading)
                .inkuTooltip(display.tooltip("先頭ページ", serverKey: "tooltipHistoryLatestPage"), placement: .bottom)
            // Web Build 1594 `.has-icon.history-nav-btn`: the arrow before the word, 5pt apart, in the word's colour.
            Button { Task { await library.setPage(library.page - 1) } } label: {
                LibraryBarLabel(icon: .navArrowLeft, title: newer, showsWord: detail.showsWords)
            }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: arrowWidth))
                .accessibilityLabel(newer)
                .disabled(!library.hasNewer || library.loading)
                .inkuTooltip(display.tooltip("前のページ", serverKey: "tooltipHistoryNewerPage"), placement: .bottom)
            if library.loading {
                Text(display.webCopy("historyLoading", fallback: "読み込み中"))
                    .inkuFont(12).monospacedDigit().foregroundStyle(.secondary).fixedSize()
            } else {
                // Web 72cc0ca77, 0f579f3d8: counted from the newest, the pages before the opened work included, and
                // typed to go there.
                LibraryPageField(position: library.pagePosition, display: display) { typed in
                    Task { await library.goToTypedPage(typed) }
                }
            }
            Button { Task { await library.setPage(library.page + 1) } } label: {
                HStack(spacing: 5) { if detail.showsWords { Text(older) }; InkuIcon(name: .navArrowRight) }
            }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: arrowWidth))
                .accessibilityLabel(older)
                .disabled(library.page + 1 >= library.pageCount || library.loading)
                .inkuTooltip(display.tooltip("次のページ", serverKey: "tooltipHistoryOlderPage"), placement: .bottom)
            Button(display.webCopy("historyOldest", fallback: "最古")) { Task { await library.setPage(library.pageCount - 1) } }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 54))
                .disabled(library.page + 1 >= library.pageCount || library.loading)
                .inkuTooltip(display.tooltip("最終ページ", serverKey: "tooltipHistoryOldestPage"), placement: .bottom)
        }
        .disabled(library.mutating)
    }
}

/// Web `groupsNoun` and `.bar-note` (HistoryManager.svelte): how many lineages or descriptions there are. The
/// dictionary holds the plural. The thumbnails show the groups of two works or more, and the count says so.
@MainActor
enum LibraryGroupCount {
    static func text(_ total: Int, byDescription: Bool, grid: Bool, display: DisplaySettings) -> String {
        var noun = byDescription ? display.webCopy("historyDescriptionGroups", fallback: "記述")
            : display.webCopy("historyLineageGroups", fallback: "系譜")
        if display.preferences.language == "en", total == 1, noun.hasSuffix("s") { noun.removeLast() }
        return "\(total) " + noun + (grid ? display.webCopy("historyGroupsOfTwoNote", fallback: "（2 作品以上）") : "")
    }
}

/// Web `LibraryPageInput` (Build 1266, `0f579f3d8`, `c69ede09f`): the pager's page, counted from the newest, as a field
/// followed by "/ total". Return goes to the typed page, and leaving the field goes as Return does; Escape puts the page
/// back without closing the library. A typed text that does not move puts the shown page back into the field.
/// The history strip uses the same field (Web Build 1272, `60dfcf2db`) at its own type size.
@MainActor
struct LibraryPageField: View {
    let position: LibraryPagePosition
    let display: DisplaySettings
    var fontSize: CGFloat = 12
    let onJump: (String) -> Void
    @Environment(\.inkuTextScale) private var scale

    var body: some View {
        let label = display.webCopyFormat("historyPageJumpLabel", "ページ番号（1〜%@）を入力してEnterで移動", position.total)
        HStack(spacing: 4) {
            input(label: label)
                .inkuTooltip(display.tooltipValue(label), placement: .bottom)
            Text("/ \(position.total)").inkuFont(fontSize).monospacedDigit().foregroundStyle(.secondary).fixedSize()
        }
    }

    private func input(label: String) -> some View {
        let size = fontSize * scale
        // Web `width: (digits + 1.5)ch`, at least 3ch, and the bezel.
        let digit = InkuTextMetrics.monospacedDigitWidth(size: size)
        return LibraryPageNumberInput(current: position.current, label: label, fontSize: size, onJump: onJump)
            .frame(width: (max(3, Double(String(position.total).count) + 1.5) * digit + 10).rounded(.up))
    }
}

/// Decides what a typed character does to the page number field. When the select-all that follows a press has been
/// undone by AppKit placing the caret again (Build 81), the character lands next to the number (typing 2 after 1 gives
/// 21); the reader meant to replace it, as Web `select()` does, so only the added character is kept. Web has no such
/// step, as its `select()` holds. Only the first key since the field took the focus is undone this way: a character
/// equal to the selected number replaces it without changing the text, so on page 1 the second 1 of 11 would look the
/// same as a first 1 typed after a lost selection (I-769). `keys` counts the keys pressed since the focus came, this
/// one included; a change no key was seen for (the iPad's on-screen keyboard) is kept as it is.
enum LibraryPageTyping {
    static func resolved(shown: String, old: String, new: String, keys: Int) -> String {
        guard keys == 1, !shown.isEmpty, old == shown, new.count == old.count + 1,
              let range = new.range(of: shown) else { return new }
        var kept = new
        kept.removeSubrange(range)
        return kept
    }
}

/// The field under `LibraryPageField`: it selects its number when it takes the focus (Web `begin`) and takes
/// Return and Escape before the library does, which closes on Escape (PLAN §7: the field's `onKeyPress` comes first).
@MainActor
private struct LibraryPageNumberInput: View {
    let current: Int
    let label: String
    let fontSize: CGFloat
    let onJump: (String) -> Void
    @State private var text = ""
    /// The number this field last wrote itself; typing makes the text differ (Web `editing`).
    @State private var shown = ""
    @State private var selection: TextSelection?
    /// The keys pressed since the field took the focus or wrote its number (`LibraryPageTyping`).
    @State private var keys = 0
    @FocusState private var focused: Bool

    private var editing: Bool { text != shown }

    var body: some View {
        TextField("", text: $text, selection: $selection)
            .textFieldStyle(.roundedBorder)
            .multilineTextAlignment(.trailing)
            .font(.system(size: fontSize).monospacedDigit())
            .lineLimit(1)
            .focused($focused)
            // Web `onblur={commit}`: a press outside the field, even on a place that takes no focus, leaves it.
            .inkuEndsEditingOnOutsidePress(isActive: focused) { focused = false }
            .accessibilityLabel(label)
            .onAppear { show(current) }
            // Web `shown`: the page shown, except while the reader is in the field.
            .onChange(of: current) { _, page in if !focused { show(page) } }
            .onChange(of: text) { old, new in
                let kept = LibraryPageTyping.resolved(shown: shown, old: old, new: new, keys: keys)
                if kept != new { text = kept }
            }
            .onChange(of: focused) { _, now in
                if now {
                    keys = 0
                    selectAll()
                } else if editing {
                    // Web `onblur={commit}`: leaving the field goes to the typed page.
                    let typed = text
                    show(current)
                    onJump(typed)
                }
            }
            .onSubmit {
                let typed = editing ? text : nil
                finish()
                if let typed { onJump(typed) }
            }
            .onKeyPress(.escape) {
                // Escape only puts the number back: the library stays open.
                finish()
                return .handled
            }
            // Counts the key before the field edits by it (`.handled` would stop the edit), and passes it on.
            .onKeyPress { _ in
                keys += 1
                return .ignored
            }
    }

    private func show(_ page: Int) {
        keys = 0
        shown = String(page)
        text = shown
    }

    /// Web `begin`, by a click as by Tab. The click that focused the field places the caret after the focus arrives
    /// (Build 81: typing 0.5 s after the click added to the number), so the number is selected again once the click
    /// has ended, as the AppKit field did on the next turn of the run loop. Nothing is selected over typed text, nor
    /// after a key: a 1 typed over the selected 1 leaves the text as it was, and selecting it again would let the next
    /// 1 replace it too.
    private func selectAll() {
        let select = {
            if focused && !editing && keys == 0 { selection = TextSelection(range: text.startIndex..<text.endIndex) }
        }
        select()
        Task { @MainActor in
            await Task.yield()
            select()
            try? await Task.sleep(for: .milliseconds(200))
            select()
        }
    }

    /// Web `restore` (c69ede09f): write the page shown back, whatever was typed, and leave the field.
    private func finish() {
        show(current)
        focused = false
    }
}

/// Web `focusWork` (HistoryManager.svelte:328-344): once the page that holds the opened work is read and shown, its
/// grid card takes the keyboard focus (a lineage view scrolls its card into view), and a preview already open follows
/// it; a closed preview stays closed. A visit applies once in each grouping and layout. It reads the loading flag in a
/// view of its own, as the pager does.
@MainActor
private struct LibraryFocusFollower: View {
    let library: LibraryModel
    let preview: LibraryPreviewModel
    let focus: FocusState<String?>.Binding
    let scroll: ScrollViewProxy?

    private struct Target: Equatable {
        let visit: Int
        let work: SavedWork
        let focusID: String?
    }

    private var target: Target? {
        guard let request = library.focusRequest, !library.loading else { return nil }
        if library.isGrouped {
            for group in library.groups {
                if let item = library.groupMembers[group.id]?.first(where: { $0.id == request.workID }) {
                    return Target(visit: request.visit, work: item.work, focusID: nil)
                }
            }
            return nil
        }
        guard let slot = library.works.firstIndex(where: { $0.id == request.workID }) else { return nil }
        return Target(visit: request.visit, work: library.works[slot], focusID: request.workID)
    }

    var body: some View {
        Color.clear.onChange(of: target, initial: true) { _, target in apply(target) }
    }

    private func apply(_ target: Target?) {
        guard let target, target.visit != library.focusedVisit else { return }
        library.focusedVisit = target.visit
        if let shown = preview.work, shown.id != target.work.id { preview.show(target.work) }
        let scroll = scroll
        // After this update has put the cards in place.
        Task { @MainActor in
            if let id = target.focusID { focus.wrappedValue = id }
            scroll?.scrollTo(target.work.id, anchor: nil)
        }
    }
}

/// Applies the loading flag in a view of its own, for the same reason as the pager.
@MainActor
private struct LibraryDisabledWhileLoading<Content: View>: View {
    let library: LibraryModel
    let disabled: Bool
    @ViewBuilder let content: Content

    var body: some View {
        content.disabled(disabled || library.loading)
    }
}

struct LibraryWorkMenuActions {
    let open: (SavedWork) -> Void
    let openInCreate: (SavedWork) -> Void
    let perform: (SavedWork, String) -> Void
    let openLineage: (SavedWork) -> Void
    let delete: (LibraryDeletion) -> Void
}

/// A work's menu, as the context menu and the ⋯ button. A view of its own, so the state it reads (checks, marks,
/// action states) rebuilds the menu alone and not the card around it.
@MainActor
struct LibraryWorkMenu: View {
    @Bindable var model: AppModel
    let work: SavedWork
    let writingDisabled: Bool
    let actions: LibraryWorkMenuActions
    @Environment(LibraryChangeNotice.self) private var notice: LibraryChangeNotice?
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }

    var body: some View {
        let _ = LibraryPerformanceProbe.menuBody()
        Button(display.localized("作品プレビュー"), systemImage: "eye") { actions.open(work) }.disabled(model.isBrowsingLocked)
        Button(display.localized("生成情報"), systemImage: "info.circle") { actions.perform(work, "info") }.disabled(model.isBrowsingLocked || work.trashed)
        Button(display.localized("制作で開く"), systemImage: "pencil") {
            actions.open(work); actions.openInCreate(work)
        }.disabled(model.isBrowsingLocked || work.trashed)
        SavedWorkRefinementActions(model: model, work: work, onAction: actions.perform, writingLocked: writingDisabled)
        Button(display.localized("書き出す"), inkuIcon: .btnExport) { actions.perform(work, "export") }.disabled(writingDisabled || work.trashed)
        Button(display.label("作品パックに書き出す", "Export work pack")) { actions.perform(work, "export-workpack") }.disabled(writingDisabled || work.trashed)
        if work.lineageNodeID != nil { Button(display.localized("系譜"), systemImage: "point.3.connected.trianglepath.dotted") { actions.openLineage(work) }.disabled(model.isBrowsingLocked) }
        Divider()
        Button(display.localized(library.selectedIDs.contains(work.id) ? "チェックを外す" : "複数選択に追加"), systemImage: "checkmark.square") { library.toggleSelection(work.id) }
            .disabled(library.mutating || model.isBrowsingLocked)
        Button(display.localized(work.starred ? "スターを外す" : "スターを付ける"), inkuIcon: work.starred ? .btnStarFilled : .btnStar) { Task { await library.change(notice: notice) { await $0.toggleStar(work) } } }
            .disabled(library.mutating || writingDisabled)
        Button(display.localized("推敲の印"), inkuIcon: library.annotation(for: work.id).forRevision ? .btnFlagFilled : .btnFlag) { Task { await library.change(notice: notice) { await $0.toggleRevision(work) } } }
            .disabled(library.mutating || writingDisabled)
        Button(display.label("作品 UUID をコピー", "Copy work UUID"), systemImage: "number") { library.copyHash(work.id) }
        Divider()
        if work.trashed {
            // HistoryManager.svelte:1069-1070,1215-1226: the per-work buttons' titles, on the menu items that replace them.
            Button(display.localized("戻す"), systemImage: "arrow.uturn.backward") { Task { await library.change(notice: notice) { await $0.restore(ids: [work.id]) } } }.disabled(library.mutating || writingDisabled)
                .help(display.tooltip("ごみ箱から元に戻します", serverKey: "historyRestoreTitle"))
            Button(display.localized("完全に削除"), inkuIcon: .btnDeletePermanent, role: .destructive) { actions.delete(LibraryDeletion(ids: [work.id])) }.disabled(library.mutating || writingDisabled)
                .help(display.tooltip("完全に削除します。元に戻せません", serverKey: "historyPermanentDeleteTitle"))
        } else {
            Button(display.localized("ごみ箱へ"), inkuIcon: .btnDeleteAll) {
                actions.delete(LibraryDeletion(ids: [work.id], movesToTrash: true))
            }.disabled(library.mutating || writingDisabled)
                .help(display.tooltip("この作品をごみ箱へ移します", serverKey: "historyTrashItemTitle"))
        }
    }
}

/// HistoryManager.svelte `.current-badge`: the work shown in Create.
@MainActor
struct LibraryCurrentBadge: View {
    let display: DisplaySettings

    var body: some View {
        Text(display.webCopy("historyCurrentBadge", fallback: "表示中"))
            .inkuFont(9).foregroundStyle(.white)
            .padding(.vertical, 1).padding(.horizontal, 4)
            .background(Color.accentColor, in: RoundedRectangle(cornerRadius: 2))
    }
}

private struct LibraryGridCardActions {
    let open: (SavedWork) -> Void
    let openThumbnail: (SavedWork) -> Void
    let openLineage: (SavedWork) -> Void
    let move: (Int, LibraryGridPaging.Direction, Int) -> KeyPress.Result
    let recordSize: (CGSize, String) -> Void
    let menu: LibraryWorkMenuActions
}

@MainActor
private struct LibraryGridCardStrings: Equatable {
    let title, open, preview, copy, lineage, lineageTip, operations, operationsTip, select, selectionValue, selectionTip: String
    let generation, generationLabel, batchLine: String
    let textScale: Double
    let language: String

    init(title: String, display: DisplaySettings, selected: Bool, copied: Bool) {
        self.title = title
        open = display.localizedFormat("%@ を開く", title)
        preview = display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle")
        copy = copied ? display.tooltip("コピーしました", serverKey: "promptCopied") : display.tooltip("作品UUIDをコピー", serverKey: "historyIdCopyTitle")
        lineage = display.localized("系譜")
        lineageTip = display.tooltip("この作品の系譜を開きます。")
        operations = display.localized("作品の操作")
        operationsTip = display.tooltip("作品の操作")
        select = display.localizedFormat("%@ を選択", title)
        selectionValue = display.localized(selected ? "選択済み" : "未選択")
        selectionTip = display.tooltip(selected ? "作品の選択を解除" : "作品を選択")
        generation = display.tooltip("世代番号", serverKey: "historyGenerationTitle")
        generationLabel = display.webCopy("historyGenerationTitle", fallback: "世代番号")
        batchLine = display.tooltip("バッチの通し番号", serverKey: "historyBatchLineNumberTitle")
        textScale = display.preferences.textScale
        language = display.preferences.language
    }
}

/// One card of the thumbnail grid (Web `.manager-thumb-wrap`). It is given values rather than reading the models, and
/// compares them, so a page turn rebuilds each slot once and a change that leaves a card as it was (the page loading,
/// labels of other works) rebuilds none. Its menus and marks read the models in views of their own.
@MainActor
private struct LibraryGridCard: View, Equatable {
    let model: AppModel
    let work: SavedWork
    let slot: Int
    let columns: Int
    let label: String?
    let generation: Int?
    let batchLine: Int?
    let selected: Bool
    let previewed: Bool
    let shown: Bool
    let focused: Bool
    let browsingLocked: Bool
    let writingDisabled: Bool
    let mutating: Bool
    let hashCopied: Bool
    let modelLines: [ModelNaming.Line]
    let strings: LibraryGridCardStrings
    let focus: FocusState<String?>.Binding
    let actions: LibraryGridCardActions
    private var display: DisplaySettings { model.display }
    private var library: LibraryModel { model.library }

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.slot == rhs.slot && lhs.columns == rhs.columns && lhs.work == rhs.work && lhs.label == rhs.label
            && lhs.generation == rhs.generation && lhs.batchLine == rhs.batchLine && lhs.selected == rhs.selected && lhs.previewed == rhs.previewed
            && lhs.shown == rhs.shown && lhs.focused == rhs.focused && lhs.browsingLocked == rhs.browsingLocked
            && lhs.writingDisabled == rhs.writingDisabled && lhs.mutating == rhs.mutating && lhs.hashCopied == rhs.hashCopied
            && lhs.modelLines == rhs.modelLines && lhs.strings == rhs.strings
    }

    var body: some View {
        LibraryPerformanceProbe.cardBody()
        return VStack(alignment: .leading, spacing: 5) {
            // HistoryManager.svelte:1202: the click previews, a double click opens the work.
            LibraryClickButton(preview: {
                focus.wrappedValue = work.id
                actions.open(work)
            }, open: { actions.openThumbnail(work) }) {
                ArtworkThumbnail(work: work, thumbnails: model.thumbnails)
                    .aspectRatio(82.0 / 58.0, contentMode: .fit)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.plain).disabled(browsingLocked)
            .accessibilityLabel(strings.open)
            .inkuTooltip(strings.preview)
            .overlay(alignment: .topLeading) { selectionCheck.padding(1) }
            // HistoryManager.svelte:1387-1389 `.manager-batch-line`: under the check, 30pt from the top.
            .overlay(alignment: .topLeading) { batchLineBadge.padding(.top, 30).padding(.leading, 6) }
            .overlay(alignment: .bottomTrailing) { if shown { LibraryCurrentBadge(display: display).padding(3) } }
            VStack(alignment: .leading, spacing: 4) {
                // HistoryManager.svelte:1414: "[demo]", "DDL"; a batch line's "#12" is left out (`LibraryCardLabel`).
                if let label {
                    Text(label).inkuFont(12, weight: .semibold).foregroundStyle(.tertiary)
                }
                // HistoryManager.svelte:1405 `.thumb-title`: the author's title, only when the work has one.
                if let title = work.title {
                    Text(title).inkuFont(12, weight: .semibold).foregroundStyle(.primary).lineLimit(1).truncationMode(.tail)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .inkuTooltip(display.tooltipValue(title))
                }
                LibraryExpandableTitle(work: work, display: display, size: 14)
                    .id(work.id)
                    .foregroundStyle(.secondary)
                LibraryModelLinesView(lines: modelLines, display: display)
                cardActions
            }
            .frame(minHeight: 64, alignment: .top)
        }
        .padding(5)
        .modifier(LibraryCardSurface(current: selected || previewed, focused: focused, cornerRadius: 4))
        .background {
            GeometryReader { proxy in
                Color.clear
                    // The width goes with the height: a height measured in other columns does not count (I-768).
                    .onAppear { actions.recordSize(proxy.size, work.id) }
                    .onChange(of: work.id) { _, _ in actions.recordSize(proxy.size, work.id) }
                    .onChange(of: proxy.size) { _, size in actions.recordSize(size, work.id) }
            }
        }
        .contextMenu { LibraryWorkMenu(model: model, work: work, writingDisabled: writingDisabled, actions: actions.menu) }
        .focusable().focused(focus, equals: work.id)
        .onKeyPress(.leftArrow) { actions.move(slot, .left, columns) }
        .onKeyPress(.rightArrow) { actions.move(slot, .right, columns) }
        .onKeyPress(.upArrow) { actions.move(slot, .up, columns) }
        .onKeyPress(.downArrow) { actions.move(slot, .down, columns) }
        .onKeyPress(.return) {
            guard focus.wrappedValue == work.id, !model.isBrowsingLocked else { return .ignored }
            actions.open(work); return .handled
        }
        .onKeyPress(.space) {
            guard focus.wrappedValue == work.id, !library.mutating, !model.isBrowsingLocked else { return .ignored }
            library.toggleSelection(work.id); return .handled
        }
    }

    /// Web `.thumb-action-row`: star, revision mark, hash; the native share mark, lineage and menu follow.
    private var cardActions: some View {
        HStack(spacing: 4) {
            LibraryWorkMarks(model: model, work: work, spacing: 4).disabled(writingDisabled)
            Button("#") { library.copyHash(work.id) }
                .inkuFont(10, design: .monospaced)
                .inkuTooltip(strings.copy)
            // HistoryManager.svelte:1431 `.hash-generation`: from the second generation on, right after "#".
            if let generation, generation >= 2 {
                LibraryHashGeneration(generation: generation, size: 13, title: strings.generationLabel, tooltip: strings.generation)
            }
            if work.lineageNodeID != nil {
                Button { actions.openLineage(work) } label: { Image(systemName: "point.3.connected.trianglepath.dotted") }
                    .accessibilityLabel(strings.lineage).disabled(browsingLocked)
                    .inkuTooltip(strings.lineageTip)
            }
            Spacer(minLength: 0)
            Menu { LibraryWorkMenu(model: model, work: work, writingDisabled: writingDisabled, actions: actions.menu) } label: { InkuMenuIcon.image(.btnMore) }
                .inkuBorderlessMenu(hideIndicator: true)
                .fixedSize().accessibilityLabel(strings.operations)
                .inkuTooltip(strings.operationsTip)
        }
        .inkuFont(12).buttonStyle(.borderless)
    }

    private var selectionCheck: some View {
        Button { library.toggleSelection(work.id) } label: { LibrarySelectionBox(selected: selected) }
            .buttonStyle(.plain)
            .accessibilityLabel(strings.select)
            .accessibilityValue(strings.selectionValue)
            .disabled(mutating || browsingLocked)
            .inkuTooltip(strings.selectionTip)
    }

    /// Web `.manager-batch-line`: the work's number in its batch, only when the batch run is recorded too.
    @ViewBuilder private var batchLineBadge: some View {
        if let batchLine {
            Text("\(batchLine)")
                .font(.system(size: 10 * strings.textScale, weight: .semibold))
                .monospacedDigit()
                .foregroundStyle(Color.secondary)
                .padding(.horizontal, 3).padding(.vertical, 0)
                .frame(minWidth: 16, minHeight: 16)
                .background(AnyShapeStyle(.background.opacity(0.9)), in: RoundedRectangle(cornerRadius: 3))
                .overlay(RoundedRectangle(cornerRadius: 3).stroke(LibraryChrome.border))
                .inkuTooltip(strings.batchLine, focus: .none)
        }
    }
}

/// Web `.hash-generation`: "G" and the generation right of "#", plain text rather than a button, in the secondary
/// colour (the Web's --fg2), 13pt on a card and 11pt in the list.
private struct LibraryHashGeneration: View {
    let generation: Int
    let size: Double
    let title: String
    let tooltip: String

    var body: some View {
        Text(verbatim: "G\(generation)")
            .inkuFont(size, weight: .semibold)
            .monospacedDigit()
            .foregroundStyle(.secondary)
            .lineLimit(1).fixedSize()
            .accessibilityLabel(title)
            .accessibilityValue("\(generation)")
            .inkuTooltip(tooltip, focus: .none)
    }
}
