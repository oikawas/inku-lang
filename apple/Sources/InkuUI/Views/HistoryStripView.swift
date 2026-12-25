import InkuHost
import InkuPersistence
import SwiftUI

/// The history strip as Web `HistoryStrip.svelte` (Build1162) draws it: padding 8/16/10, 82×58 thumbnails 7 apart,
/// `floor((window width − 40) / 89)` of them, and up to three 10px fact lines under each.
@MainActor struct HistoryStripView: View {
    @Bindable var model: AppModel
    @Bindable var history: HistoryModel
    var displayedWorkID: String? = nil
    var onSelectWork: (SavedWork) -> Void = { _ in }
    /// Web `onOpenManager`, the 履歴 button. Without it the button opens the library section as before.
    var onOpenLibrary: (() -> Void)? = nil
    /// The window width the thumbnail count is taken from. Without it the strip reads its own right edge in the window.
    var windowWidth: CGFloat? = nil
    /// The library's work menu on a long press (iPad). The strip has no menu without it, as on the Web and the Mac.
    var workMenu: HistoryStripWorkMenu? = nil
    @State private var deletion: LibraryDeletion?
    @State private var notice = LibraryChangeNotice()
    @State private var measuredWindowWidth: CGFloat = 0
    @State private var providers: [ProviderSettings] = []
    @FocusState private var focusedWorkID: String?
    /// Web `heldWorks`: the strip has held works since it appeared, so an emptied strip awaiting works keeps its place.
    @State private var heldWorks = false
    /// Web `keptHeights`: the highest the thumbnail row has been, for each choice of fields under the pictures.
    @State private var keptHeights: [String: CGFloat] = [:]
    private var library: LibraryModel { history.library }
    private var display: DisplaySettings { model.display }
    private var selectionID: String? { displayedWorkID ?? model.selectedWorkID }
    private var locked: Bool { model.isBrowsingLocked }
    /// Web `panelFoldSettings.historyCollapsed` (`inku-history-strip-collapsed`): kept in interface.json, open by default.
    private var collapsed: Bool { display.preferences.historyStripCollapsed ?? false }
    private var placeholder: HistoryStripPlaceholder? { history.placeholder(heldWorks: heldWorks) }
    /// Web `fieldsKey`, with the text size, which sets the height of the field lines here.
    private var fieldsKey: String {
        display.preferences.historyStripFields.joined(separator: ",") + "@\(display.preferences.textScale)"
    }
    /// Web `visibleThumbCount` (+page.svelte:1246).
    private var capacity: Int? {
        let width = windowWidth ?? measuredWindowWidth
        guard width > 0 else { return nil }
        return max(1, Int(((width - 40) / 89).rounded(.down)))
    }

    var body: some View {
        // The container stays mounted so its tasks are never cancelled by an empty listing.
        VStack(alignment: .leading, spacing: 0) {
            // Web renders nothing until there is a work to list, and stays while a filter is on or works are awaited.
            if library.total > 0 || history.filtered || placeholder != nil {
                VStack(alignment: .leading, spacing: 0) {
                    head.padding(.bottom, collapsed ? 0 : 7)
                    if let error = library.errorText { Text(error).inkuFont(12).foregroundStyle(.red).padding(.bottom, 7) }
                    if let error = history.generationError {
                        Text(display.localizedFormat("世代を読み込めませんでした: %@", error)).inkuFont(12).foregroundStyle(.red).padding(.bottom, 7)
                    }
                    if !collapsed { thumbs }
                }
                .padding(.top, collapsed ? 6 : 8).padding(.horizontal, 16).padding(.bottom, collapsed ? 6 : 10)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background {
            GeometryReader { proxy in
                Color.clear
                    .onAppear { measuredWindowWidth = proxy.frame(in: .global).maxX }
                    .onChange(of: proxy.frame(in: .global).maxX) { _, value in measuredWindowWidth = value }
            }
        }
        .task(id: capacity) {
            guard let capacity else { return }
            await history.updateCapacity(capacity, app: model, workID: selectionID)
        }
        .task(id: GenerationRequest(nodeIDs: library.works.compactMap(\.lineageNodeID), loading: library.loading)) {
            guard !library.loading else { return }
            await history.refreshGenerations()
        }
        .task(id: selectionID) { await history.locate(app: model, workID: selectionID) }
        .task(id: library.filter) { await history.locate(app: model, workID: selectionID) }
        .task(id: model.providerSettingsRevision) { providers = await model.hostSettings().providers }
        .onChange(of: library.total, initial: true) { _, total in if total > 0, !heldWorks { heldWorks = true } }
        .libraryDeletionAlert($deletion, model: model, writingDisabled: workMenu?.writingDisabled ?? true, after: { _ in await model.displayedWorkLeft(next: library.works) })
        .libraryChangeNotice(notice, display: display)
    }

    // MARK: Head (Web .history-head)

    private var head: some View {
        // Web tightens the head under 1340px and wraps it under 920px; the native strip does each when the row does not fit.
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 8) { headLeft(tight: false); Spacer(minLength: 8); headActions(tight: false) }
            HStack(spacing: 8) { headLeft(tight: true); Spacer(minLength: 8); headActions(tight: true) }
            VStack(alignment: .leading, spacing: 7) { headLeft(tight: true); HStack { Spacer(minLength: 0); headActions(tight: false) } }
        }
    }

    private func headLeft(tight: Bool) -> some View {
        HStack(spacing: 6) {
            // HistoryStrip.svelte:235: btn-history before the words, 5 apart; "▸" stays a character as on the Web.
            Button { openLibrary() } label: {
                HStack(spacing: 5) {
                    InkuIcon(name: .btnHistory)
                    Text(display.webCopy("historyTitle", fallback: "履歴"))
                        + Text(" (\(library.total))").fontWeight(.regular).foregroundStyle(.tertiary)
                        + Text(" ▸")
                    // Folded, the strip shows none of its filters, so the button says they are on.
                    if collapsed, history.filtered {
                        Text(display.webCopy("historyFiltering", fallback: "絞り込み中")).inkuFont(11).foregroundStyle(.white)
                            .padding(.horizontal, 7).background(Color.accentColor, in: Capsule())
                    }
                }
            }
            .buttonStyle(HistoryTitleButtonStyle())
            .disabled(locked)
            .inkuTooltip(tip("ライブラリを開き、検索や複数選択を使えます。"))
            if collapsed, history.filtered { clearButton }
            if !collapsed {
                filters(tight: tight).padding(.leading, tight ? 4 : 12)
                // Web c265e28bb: the work search sits right of the filters (it was right of the canvas's lineage tab).
                CanvasWorkSearchView(library: library, display: display)
                    .frame(minWidth: 100, idealWidth: tight ? 120 : 180, maxWidth: 286).padding(.horizontal, tight ? 2 : 8)
                // Always holds its place, so turning a condition on moves nothing.
                clearButton.libraryPlaceholder(!history.filtered)
            }
            if locked {
                HStack(spacing: 6) {
                    Text("◇").inkuFont(10).foregroundStyle(.tertiary)
                    Text(display.webCopy("historyLockedDuringDemo", fallback: "デモ実行中は履歴操作をロックしています"))
                }
                .inkuFont(12).foregroundStyle(.secondary)
                .padding(.vertical, 4).padding(.horizontal, 10)
                .background(Color.brown.opacity(0.09), in: Capsule())
                .overlay(Capsule().stroke(Color.brown.opacity(0.28)))
                .padding(.leading, 10)
            }
        }
    }

    private var clearButton: some View {
        Button(display.webCopy("historyClearConditions", fallback: "条件を解除")) { library.clearConditions() }
            .buttonStyle(LibraryGhostButtonStyle())
            .disabled(locked)
    }

    private func headActions(tight: Bool) -> some View {
        HStack(spacing: 8) {
            if !collapsed { pageNavigation(tight: tight) }
            // Web Build 1593 `.history-collapse-btn`: the icon alone in a 28 x 24 face with no side padding.
            Button { display.preferences.historyStripCollapsed = !collapsed } label: { InkuIcon(name: collapsed ? .historyExpand : .historyCollapse) }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 28, minHeight: 24, horizontalPadding: 0))
                .accessibilityLabel(display.webCopy(collapsed ? "historyExpand" : "historyCollapse", fallback: collapsed ? "履歴エリアを表示" : "履歴エリアを仕舞う"))
                .inkuTooltip(display.tooltipValue(display.webCopy(collapsed ? "historyExpand" : "historyCollapse", fallback: collapsed ? "履歴エリアを表示" : "履歴エリアを仕舞う")))
        }
    }

    private var modelNaming: ModelNaming {
        ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language)
    }

    private func filters(tight: Bool) -> some View {
        HStack(spacing: 4) {
            if !tight {
                Text(display.webCopy("historyFilterLabel", fallback: "絞り込み")).inkuFont(12).foregroundStyle(.tertiary).fixedSize()
            }
            filterButton(display.webCopy("historyStarredOnly", fallback: "スターのみ"), icon: library.starredOnly ? .btnStarFilled : .btnStar,
                         isOn: Binding(get: { library.starredOnly }, set: { library.starredOnly = $0 }),
                         tooltip: display.tooltip("スターを付けた作品だけに絞ります", serverKey: "tooltipHistoryStarredOnly"), tight: tight)
            filterButton(display.webCopy("historyForRevisionOnly", fallback: "推敲マークのみ"), icon: .btnFlag,
                         isOn: Binding(get: { library.revisionOnly }, set: { library.revisionOnly = $0 }),
                         tooltip: display.tooltip("推敲の印を付けた作品に絞り込みます。", serverKey: "tooltipHistoryForRevisionOnly"), tight: tight)
            LibraryModelFilterMenu(library: library, display: display, displayName: modelNaming.displayName, maxWidth: tight ? 136 : 240)
                .inkuTooltip(display.tooltip("選んだモデルを使った作品だけを表示します。", serverKey: "tooltipHistoryModelFilter"), placement: .bottom, wide: true)
        }
        .disabled(locked)
    }

    private func filterButton(_ title: String, icon: InkuIconName, isOn: Binding<Bool>, tooltip: String, tight: Bool) -> some View {
        LibraryFilterButton(title: title, icon: icon, isOn: isOn, minWidth: tight ? nil : 76, minHeight: 28, horizontalPadding: tight ? 7 : 10)
            .inkuTooltip(tooltip)
    }

    private func pageNavigation(tight: Bool) -> some View {
        HStack(spacing: 6) {
            Button(display.webCopy("historyLatest", fallback: "最新")) { Task { await library.setPage(0) } }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 54))
                .disabled(locked || library.page == 0)
                .accessibilityLabel(display.localized("最新の履歴"))
                .inkuTooltip(display.tooltip("先頭ページ", serverKey: "tooltipHistoryLatestPage"))
            // Web Build 1590 `.has-icon.history-nav-btn`: the arrow before (newer) or after (older) the word, 5pt apart.
            Button { Task { await library.setPage(library.page - 1) } } label: {
                HStack(spacing: 5) { InkuIcon(name: .navArrowLeft); Text(display.label("新しい\(library.pageSize)件", "newer \(library.pageSize)")) }
            }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: tight ? nil : 92))
                .disabled(locked || library.page == 0)
                .inkuTooltip(display.tooltip("前のページ", serverKey: "tooltipHistoryNewerPage"))
            // Web Build 1272 (60dfcf2db): the page is the Library's field. It moves as the arrows here do, and takes
            // no number while browsing is locked, a read is under way or nothing is listed.
            LibraryPageField(position: library.pagePosition, display: display, fontSize: 11) { typed in
                Task { await library.goToTypedPage(typed) }
            }
            .disabled(locked || library.loading || library.total == 0)
            Button { Task { await library.setPage(library.page + 1) } } label: {
                HStack(spacing: 5) { Text(display.label("古い\(library.pageSize)件", "older \(library.pageSize)")); InkuIcon(name: .navArrowRight) }
            }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: tight ? nil : 92))
                .disabled(locked || library.page + 1 >= library.pageCount)
                .inkuTooltip(display.tooltip("次のページ", serverKey: "tooltipHistoryOlderPage"))
            Button(display.webCopy("historyOldest", fallback: "最古")) { Task { await library.setPage(library.pageCount - 1) } }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 54))
                .disabled(locked || library.page + 1 >= library.pageCount)
                .accessibilityLabel(display.localized("最古の履歴"))
                .inkuTooltip(display.tooltip("最終ページ", serverKey: "tooltipHistoryOldestPage"))
        }
    }

    // MARK: Thumbnails (Web .thumb-strip, .thumb)

    private var thumbs: some View {
        let key = fieldsKey
        let kept = keptHeights[key] ?? 0
        // The count follows the window width (Web); a narrower strip clips the last tiles instead of widening the window.
        return ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                // Not lazy: a lazy row takes its height from the first tile, and cuts a later one whose model has two lines.
                HStack(alignment: .top, spacing: 7) {
                    ForEach(library.works, id: \.id) { work in tile(work).id(work.id) }
                    if let placeholder { emptyTile(placeholder, height: max(58, kept)) }
                }
                // Web f62812ed3: the row never gets lower than it has been for the chosen fields, so a search, or a
                // page with shorter tiles, does not move the canvas above it.
                .frame(minHeight: kept > 0 ? kept : nil, alignment: .topLeading)
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height in
                    if height > (keptHeights[key] ?? 0) { keptHeights[key] = height }
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .onChange(of: focusedWorkID) { _, id in if let id { proxy.scrollTo(id) } }
            .task(id: library.works.map(\.id)) {
                await model.loadWorkActionStates(workIDs: library.works.map(\.id))
            }
        }
    }

    /// Web `.thumb.thumb-empty`: one dashed tile a thumbnail wide and the row high, its words in the middle.
    private func emptyTile(_ placeholder: HistoryStripPlaceholder, height: CGFloat) -> some View {
        let text = switch placeholder {
        case .noCandidates: display.webCopy("historyNoCandidates", fallback: "候補無し")
        case .searching: display.webCopy("historySearching", fallback: "検索中…")
        case .loading: display.webCopy("historyLoading", fallback: "読み込み中")
        }
        return Text(text)
            .inkuFont(11).foregroundStyle(.tertiary).multilineTextAlignment(.center)
            .frame(width: 82, height: height)
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(InkuColor.border2, style: StrokeStyle(lineWidth: 1, dash: [3, 2])))
    }

    private func tile(_ work: SavedWork) -> some View {
        let current = selectionID == work.id
        let lines = metadata(work)
        return Button {
            select(work)
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                ArtworkThumbnail(work: work, thumbnails: model.thumbnails)
                    .frame(width: 82, height: 58)
                    .overlay(alignment: .topLeading) {
                        // HistoryStrip.svelte:367: a work whose description is held carries a lock, a mark rather than a control.
                        if let mark = model.stripHeldWords(for: work)?.badge {
                            Image(systemName: "lock.fill").font(.system(size: 8 * display.preferences.textScale))
                                .foregroundStyle(.secondary)
                                .padding(2)
                                .background(.background.opacity(0.85), in: RoundedRectangle(cornerRadius: 3))
                                .padding(3)
                                .accessibilityLabel(mark)
                                .inkuTooltip(display.tooltipValue(mark))
                        }
                    }
                    .overlay(alignment: .bottomTrailing) {
                        if current {
                            Text(display.webCopy("historyCurrentBadge", fallback: "表示中"))
                                .inkuFont(9).foregroundStyle(.white)
                                .padding(.vertical, 1).padding(.horizontal, 4)
                                .background(Color.accentColor, in: RoundedRectangle(cornerRadius: 2))
                                .padding(3)
                        }
                    }
                if !lines.isEmpty {
                    Rectangle().fill(LibraryChrome.border).frame(height: 1)
                    VStack(alignment: .leading, spacing: 1) {
                        ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
                            // The first line is the tile's heading, whatever fact sits there.
                            Text(line.short)
                                .inkuFont(line.model ? 9 : 10, weight: line.model ? .medium : index == 0 ? .semibold : .regular)
                                .tracking(line.model ? -0.2 : 0)
                                .foregroundStyle(.secondary)
                                .lineLimit(line.model ? nil : 1)
                                .frame(minHeight: 13 * display.preferences.textScale, alignment: .leading)
                                .fixedSize(horizontal: false, vertical: true)
                                // HistoryStrip.svelte:282: each field names itself in full.
                                .inkuTooltip(display.tooltipValue(line.full))
                        }
                    }
                    .padding(.vertical, 3).padding(.horizontal, 5)
                }
            }
            .frame(width: 82, alignment: .leading)
            .background(.background)
            .clipShape(RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(current ? Color.accentColor : Color.clear, lineWidth: 2))
            .opacity(locked ? 0.58 : 1)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable()
        .focused($focusedWorkID, equals: work.id)
        .onKeyPress(.leftArrow) { moveFocus(from: work.id, delta: -1) }
        .onKeyPress(.rightArrow) { moveFocus(from: work.id, delta: 1) }
        .overlay(alignment: .topTrailing) { starButton(work).padding(3) }
        .inkuTouchContextMenu {
            if let workMenu {
                LibraryWorkMenu(model: model, work: work, writingDisabled: workMenu.writingDisabled, actions: menuActions(workMenu))
            }
        }
        // Web: the strip has no other place that says which work this is, so hiding the tooltips keeps this one.
        .inkuTooltip(detailsTip(work))
        .accessibilityLabel(display.localizedFormat("作品を開く: %@", title(work)))
    }

    private func select(_ work: SavedWork, then: ((SavedWork) -> Void)? = nil) {
        guard !locked else { return }
        Task {
            do {
                let full = try await library.fullWork(id: work.id)
                guard !locked, !Task.isCancelled else { return }
                await model.openWorkForAuthor(full, leaving: { onSelectWork(full) }, then: { then?(full) })
            } catch { model.errorText = error.localizedDescription }
        }
    }

    /// The strip sits in the creation screen: previewing and opening in creation both show the work there.
    private func menuActions(_ menu: HistoryStripWorkMenu) -> LibraryWorkMenuActions {
        LibraryWorkMenuActions(
            open: { select($0) },
            openInCreate: { _ in },
            perform: { work, action in
                Task {
                    do {
                        let saved = try await library.fullWork(id: work.id)
                        guard !Task.isCancelled else { return }
                        menu.perform(saved, action)
                    } catch { model.errorText = error.localizedDescription }
                }
            },
            openLineage: { select($0, then: { _ in menu.openLineage() }) },
            delete: { deletion = $0 })
    }

    private func moveFocus(from id: String, delta: Int) -> KeyPress.Result {
        guard !locked else { return .handled }
        guard focusedWorkID == id else { return .ignored }
        let page = library.page
        Task {
            let next: SavedWork?
            if let index = library.works.firstIndex(where: { $0.id == id }),
               library.works.indices.contains(index + delta) {
                next = try? await library.fullWork(id: library.works[index + delta].id)
            } else {
                next = await history.navigate(app: model, fromWorkID: id, delta: delta, selectWork: false)
            }
            guard let next, !locked else { return }
            if await !model.openWorkForAuthor(next, leaving: { onSelectWork(next) }, then: {
                if !locked { focusedWorkID = next.id }
            }) {
                // The strip goes back to the page it was on, and the arrow keys to the picture they were pressed on.
                await history.locate(app: model, workID: selectionID)
                if library.page != page { await library.setPage(page) }
                if !locked { focusedWorkID = id }
            }
        }
        return .handled
    }

    /// Web `.thumb-star`: an 18px plate on the picture that stars or unstars the work.
    private func starButton(_ work: SavedWork) -> some View {
        Button {
            Task { await notice.change(model.library) { await $0.toggleStar(work) }; await library.refresh() }
        } label: {
            // HistoryStrip.svelte:340: btn-star, or btn-star-filled when starred, on the 18pt plate.
            InkuIcon(name: work.starred ? .btnStarFilled : .btnStar)
                .foregroundStyle(work.starred ? Color.yellow : Color.secondary)
                .frame(width: 18, height: 18)
                .background(.background.opacity(0.85), in: Circle())
                .overlay(Circle().stroke(LibraryChrome.border))
                .inkuPhoneTarget()
        }
        .buttonStyle(.plain)
        .disabled(locked || model.isBusy || model.library.mutating)
        .accessibilityLabel(display.webCopy(work.starred ? "starOn" : "starOff", fallback: work.starred ? "スターを外す" : "スターを付ける"))
        .inkuTooltip(display.tooltip(work.starred ? "スターを外す" : "スターを付ける", serverKey: work.starred ? "starOn" : "starOff"))
    }

    private func metadata(_ work: SavedWork) -> [(short: String, full: String, model: Bool)] {
        let fields = display.preferences.historyStripFields
        let naming = ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language)
        var output: [(short: String, full: String, model: Bool)] = []
        if fields.contains("generation") { let label = generationLabel(work); output.append((label, label, false)) }
        if fields.contains("model") {
            let stage1 = SavedWorkFacts.recordedModel(work.stage1Model)
            output.append((naming.stripModel(stage1), stage1.map(naming.displayName) ?? "-", true))
        }
        if fields.contains("engine") { let version = engineVersion(work); output.append((version, version, false)) }
        if fields.contains("size") { let size = Self.fileSize(library.svgSizes[work.id] ?? SavedWorkFacts.svgBytes(work)); output.append((size, size, false)) }
        return Array(output.prefix(3))
    }

    /// Web `formatHistoryStripEngineVersion`.
    private func engineVersion(_ work: SavedWork) -> String {
        let version = (work.renderEngineVersion ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !version.isEmpty else { return display.webCopy("historyVersionNotRecorded", fallback: "記録なし") }
        let bare = version.replacingOccurrences(of: #"^Ver\.\s*"#, with: "", options: [.regularExpression, .caseInsensitive])
        return "Ver.\(bare)"
    }

    /// Web `fileSizeLabel`.
    static func fileSize(_ bytes: Int64) -> String {
        if bytes < 1024 { return "\(bytes) B" }
        if bytes < 1024 * 1024 { return "\(Int((Double(bytes) / 1024).rounded())) KB" }
        return String(format: "%.1f MB", Double(bytes) / (1024 * 1024))
    }

    private func generationLabel(_ work: SavedWork) -> String {
        if let nodeID = work.lineageNodeID {
            if let generation = history.generations[nodeID] { return display.localizedFormat("第%ld世代", generation) }
            if history.generationLoading || history.generationError != nil { return "—" }
        }
        return display.localized("独立作品")
    }

    private func title(_ work: SavedWork) -> String {
        if let provenance = model.imageWorkProvenance[work.id] {
            return display.label("画像", "Image") + (provenance.isEmpty ? "" : " · " + provenance)
        }
        let source = work.effectiveSourceText
        if !source.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace).isEmpty { return source }
        // Without its title lines (DDL 27), which draw nothing.
        if let ddl = work.ddl.map(DdlTitles.withoutTitleLines), !ddl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return ddl }
        return work.id
    }

    private func openLibrary() {
        if let onOpenLibrary { onOpenLibrary() } else { NotificationCenter.default.post(name: .inkuOpenSection, object: "library") }
    }

    private func tip(_ key: String) -> String { display.tooltip(key) }

    /// Web `.thumb-tooltip` rows, with the native SVG size.
    private func detailsTip(_ work: SavedWork) -> String {
        let naming = ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language)
        let unrecorded = display.localized("未記録")
        let saved = Date(timeIntervalSince1970: Double(work.at) / 1000).formatted(date: .numeric, time: .shortened)
        return [title(work),
                display.webCopy("historyModelInterpretation", fallback: "指示書のモデル") + ": " + (SavedWorkFacts.recordedModel(work.stage1Model).map(naming.displayName) ?? unrecorded),
                display.webCopy("historyModelCompletion", fallback: "補完のモデル") + ": " + (SavedWorkFacts.recordedModel(work.stage2Model).map(naming.displayName) ?? unrecorded),
                display.webCopy("historyTooltipSavedAt", fallback: "保存時間") + ": " + saved,
                display.webCopy("historyStripFieldGeneration", fallback: "世代") + ": " + generationLabel(work),
                model.stripHeldWords(for: work).map { display.webCopy("inputSectionLabel", fallback: "記述") + ": " + $0.mark },
                display.webCopy("historyTooltipColorCatalog", fallback: "色カタログ") + ": " + (ColorCatalogDisplay.name(id: work.renderColorCatalogID ?? work.catalogID, recorded: work.renderColorCatalogName) ?? unrecorded),
                display.webCopy("historyPreviewRenderVersion", fallback: "描画版") + ": " + (work.renderEngineVersion ?? display.webCopy("historyVersionNotRecorded", fallback: "記録なし")),
                display.localized("SVG容量") + ": " + ByteCountFormatter.string(fromByteCount: library.svgSizes[work.id] ?? SavedWorkFacts.svgBytes(work), countStyle: .file)]
            .compactMap { $0 }.joined(separator: "\n")
    }

    private struct GenerationRequest: Equatable {
        let nodeIDs: [String]
        let loading: Bool
    }
}

/// What the creation screen lends the strip's work menu.
struct HistoryStripWorkMenu {
    let writingDisabled: Bool
    let perform: (SavedWork, String) -> Void
    let openLineage: () -> Void
}

/// Web `.history-title-btn`: a pill, 12px weight 500, padding 5×12.
private struct HistoryTitleButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .inkuFont(12, weight: .medium)
            .foregroundStyle(.secondary)
            .lineLimit(1)
            .padding(.vertical, 5).padding(.horizontal, 12)
            .background(configuration.isPressed ? AnyShapeStyle(Color.accentColor.opacity(0.15)) : AnyShapeStyle(.background), in: Capsule())
            .overlay(Capsule().stroke(LibraryChrome.border))
            .shadow(color: .black.opacity(0.06), radius: 1.5, y: 1)
            .opacity(isEnabled ? 1 : 0.45)
            .contentShape(Capsule())
    }
}
