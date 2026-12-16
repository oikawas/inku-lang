import InkuHost
import InkuPersistence
import SwiftUI

/// A lineage card's refinement menu. Its heading names the saved state, read here so that the action states arriving
/// for a library page redraw the menu and not every card of the lineage beneath the library.
@MainActor
private struct LineageNodeRefinementMenu: View {
    @Bindable var model: AppModel
    let work: SavedWork
    let onAction: (SavedWork, String) -> Void
    let writingLocked: Bool

    private var title: String {
        let title = model.display.webCopy("workActionMenuTitle", "作品編集")
        switch model.workActionState(for: work) {
        case .userDDL: return title + " " + model.display.webCopy("workActionDdlOrigin", "（DDL直接生成作品）")
        case .lockedDescription: return title + " " + model.display.webCopy("descriptionLockedMark", "ロック")
        default: return title
        }
    }

    var body: some View {
        Section {
            SavedWorkRefinementActions(model: model, work: work, onAction: onAction, writingLocked: writingLocked)
        } header: {
            Text(title)
        }
    }
}

/// The lock of a work fixed by an edited DDL, read here for the same reason as the menu above.
@MainActor
private struct LineageNodeLockMark: View {
    let model: AppModel
    let work: SavedWork

    var body: some View {
        if model.workActionState(for: work) == .lockedDescription {
            Label(model.display.webCopy("descriptionLockedMark", "ロック"), systemImage: "lock.fill").inkuFont(10)
                .inkuTooltip(model.display.tooltip("編集した指示書で確定した作品です。記述を読み直す操作は使えません。", serverKey: "descriptionLockedReason"))
        }
    }
}

/// The saved display label of a lineage card, read here so that labels arriving for a library page redraw this
/// line and not every card of the lineage beneath the library.
@MainActor
private struct LineageNodeDisplayLabel: View {
    let model: AppModel
    let workID: String

    var body: some View {
        if let label = model.savedDisplayLabels[workID] {
            Text(label).inkuFont(12, weight: .semibold).foregroundStyle(.secondary)
        }
    }
}

private struct LineageDetailsSession: Identifiable {
    let item: LineageItem
    let note: LibraryNoteEditorModel
    var id: String { item.id }
}

@MainActor
struct LineageView: View {
    @Bindable var model: AppModel
    let onWorkAction: (SavedWork, String) -> Void
    let onExport: (LineageExportRequest) -> Void
    var initialWork: SavedWork? = nil
    var writingLocked = false
    var onBrowseWork: (SavedWork) -> Void = { _ in }
    var onOpenInCanvas: (SavedWork) -> Void = { _ in }
    var onDetach: () -> Void = {}
    @Environment(\.inkuWindowSize) private var windowSize
    @Environment(\.inkuPhoneLayout) private var phone
    @State private var checkedIDs: Set<String> = []
    @State private var afterOverview: (() -> Void)?
    @State private var details: LineageDetailsSession?
    @State private var noteEditors: [String: LibraryNoteEditorModel] = [:]
    @State private var actionAfterDetails: (work: SavedWork, action: String)?
    @State private var trashConfirmation: LineageTrashConfirmation?
    @State private var providers: [ProviderSettings] = []
    @FocusState private var focusedNodeID: String?
    private var library: LibraryModel { model.library }
    private var naming: ModelNaming { ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language) }
    private var focusWork: SavedWork? {
        library.graph.flatMap { graph in graph.nodes.first { $0.id == graph.focusNodeID }?.work }
    }
    private var writingDisabled: Bool { model.isBusy || writingLocked }

    @ViewBuilder private func panel(overview: Bool) -> some View {
        // The iPhone's normal view (2026-12-09, step B): two cards a row; the map keeps the wide layout.
        if phone, !overview {
            phoneLineage
        } else {
            widePanel(overview: overview)
        }
    }

    private func widePanel(overview: Bool) -> some View {
        VStack(spacing: 0) {
            // Web LineagePanel.svelte:1024: the map's header gives up 36 on its right to the close button.
            toolbar.padding(.horizontal, 16).padding(.trailing, overview ? 36 : 0).padding(.vertical, 12)
            Divider()
            if let graph = library.lineageDisplayGraph, !graph.nodes.isEmpty {
                GeometryReader { viewport in
                    ScrollViewReader { proxy in
                        ScrollView([.horizontal, .vertical]) {
                            let scale = library.lineageBrowsing.overviewOpen ? library.lineageBrowsing.overviewScale : 1
                            LineageScaleLayout(scale: scale) {
                                treePlot(graph, width: max(210, (viewport.size.width - 48) / scale), scale: scale)
                                    .scaleEffect(scale, anchor: .topLeading)
                            }
                            .padding(24)
                            .backgroundPreferenceValue(LineageCardBounds.self) { anchors in
                                GeometryReader { geometry in
                                    Color.clear.preference(key: LineageCardRects.self, value: anchors.values.map { geometry[$0] })
                                }
                            }
                        }
                        .modifier(lineageScrolling(overview: overview))
                        .inkuFocusSection()
                        .onChange(of: graph.focusNodeID, initial: true) { _, _ in
                            if !library.lineageBrowsing.overviewOpen { proxy.scrollTo(graph.focusNodeID, anchor: .center) }
                        }
                    }
                }
                if graph.truncated { graphSummary(graph).padding(.horizontal, 16).padding(.vertical, 10) }
            } else if library.lineageLoading {
                ProgressView(model.display.localized("系譜を読み込み中")).frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if let error = library.lineageError {
                ContentUnavailableView {
                    Label(model.display.localized("系譜を読み込めません"), systemImage: "exclamationmark.triangle")
                } description: { Text(error).textSelection(.enabled) } actions: {
                    Button(model.display.localized("再試行")) { Task { await library.retryLineage() } }
                        .disabled(library.lineageLoading || model.isBrowsingLocked)
                }
            } else {
                ContentUnavailableView(model.display.localized("系譜を選択"), systemImage: "point.3.connected.trianglepath.dotted",
                                       description: Text(model.display.localized("ライブラリまたは制作画面で作品を選択してください。")))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .overlay(alignment: .topTrailing) {
            if library.lineageLoading, library.graph != nil {
                ProgressView(model.display.localized("系譜を読み込み中")).controlSize(.small)
                    .padding(10).background(.regularMaterial, in: Capsule()).padding(16)
                    .padding(.top, overview ? 34 : 0)  // below the map's close button
            }
        }
        .overlay(alignment: .topTrailing) {
            if overview { overviewCloseButton.padding(12) }
        }
    }

    /// Web LineagePanel.svelte:707-719 and 1025-1028 (Build 1592): the one way out of the map besides Esc, a round × 12
    /// from its top-right corner, shaped like the canvas's round buttons. Esc is the cancel action: the sheet's own Esc
    /// is the same close, and either one ends the one presentation, so `onDismiss` runs once. An open menu or alert
    /// takes the Esc first and the map stays. The sheet's `.task` still takes the first focus away (SWIFT_SPEC: the map
    /// puts the focus nowhere).
    private var overviewCloseButton: some View {
        Button { library.closeLineageOverview() } label: {
            InkuIcon(name: .btnClose).frame(minWidth: 18, minHeight: 18)
        }
        .buttonStyle(InkuFloatingCircleButtonStyle())
        .keyboardShortcut(.cancelAction)
        .accessibilityLabel(model.display.localized("全体図を閉じる"))
        .inkuTooltip(tip("全体図を閉じる"), placement: .bottom)
    }

    var body: some View {
        panel(overview: false)
        .sheet(isPresented: Binding(get: { library.lineageBrowsing.overviewOpen }, set: { if !$0 { library.closeLineageOverview() } }), onDismiss: {
            let action = afterOverview; afterOverview = nil
            if let action { action() } else { Task { await Self.leaveNoFocus() } }
        }) {
            Group {
                if phone {
                    GeometryReader { viewport in
                        panel(overview: true)
                            .frame(width: viewport.size.width, height: viewport.size.height, alignment: .topLeading)
                    }
                    .inkuPhoneSheet()
                } else {
                    panel(overview: true)
                        .frame(width: max(640, (windowSize?.width ?? 1000) - 36), height: max(500, (windowSize?.height ?? 760) - 70))
                }
            }
            .environment(\.inkuWindowSize, windowSize)
            .task { await Self.leaveNoFocus() }
        }
        .task(id: initialWork?.id) {
            if let work = initialWork {
                if library.graph?.focusNodeID != work.lineageNodeID { await library.loadLineage(work: work) }
            } else if library.graph == nil, let work = model.selectedWork {
                await library.loadLineage(work: work)
            }
        }
        .sheet(item: $details, onDismiss: {
            // Unlike Web, which returns the focus to the details button, nothing keeps the focus, as for the overview: the sheet would otherwise hand it to a card's checkbox (I-735).
            Task { @MainActor in await Self.leaveNoFocus() }
            if let pending = actionAfterDetails {
                actionAfterDetails = nil
                onWorkAction(pending.work, pending.action)
            }
        }) { session in nodeDetails(session) }
        .onChange(of: library.lineageSelectionGraph) { _, graph in
            checkedIDs.formIntersection(graph?.nodes.compactMap(\.work).filter { !$0.trashed }.map(\.id) ?? [])
        }
        .task(id: model.providerSettingsRevision) { providers = await model.hostSettings().providers }
        .task(id: library.lineageDisplayGraph?.nodes.compactMap(\.work).map(\.id) ?? []) {
            await model.loadWorkActionStates(workIDs: library.lineageDisplayGraph?.nodes.compactMap(\.work).map(\.id) ?? [])
        }
        .alert(item: $trashConfirmation) { request in
            Alert(title: Text(model.display.localizedFormat("%ld件をごみ箱に移動しますか？", request.ids.count)),
                  primaryButton: .default(Text(model.display.localized("実行"))) {
                      guard !library.mutating, !writingDisabled else { return }
                      Task { await library.trash(ids: request.ids) }
                  }, secondaryButton: .cancel(Text(model.display.localized("キャンセル"))))
        }
    }

    private var toolbar: some View {
        VStack(alignment: .leading, spacing: 12) {
            Group {
                if phone {
                    VStack(alignment: .leading, spacing: 8) {
                        toolbarTitle
                        navigation
                        Menu {
                            workActions
                        } label: {
                            InkuMenuIcon.label(model.display.localized("表示中の作品"), .btnMore)
                                .inkuPhoneTarget()
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                } else {
                    ViewThatFits(in: .horizontal) {
                        HStack(alignment: .top, spacing: 16) { toolbarTitle; toolbarActions }
                        VStack(alignment: .leading, spacing: 8) { toolbarTitle; toolbarActions }
                    }
                }
            }.buttonStyle(InkuGhostButtonStyle()).inkuFont(12)
            status
        }
    }

    /// The toolbar's line under its buttons: an error with its retry, the saving, or the library's status.
    @ViewBuilder private var status: some View {
        if let error = library.lineageError ?? library.errorText {
            HStack(alignment: .top, spacing: 8) {
                Image(systemName: "exclamationmark.triangle").foregroundStyle(.red)
                Text(error).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                Button(model.display.localized("再試行")) {
                    Task {
                        if library.lineageError != nil { await library.retryLineage() }
                        else { await library.refresh() }
                    }
                }.disabled(library.lineageLoading || library.loading || model.isBrowsingLocked)
            }.inkuFont(12)
        } else if library.mutating {
            HStack(spacing: 8) { ProgressView().controlSize(.small); Text(model.display.localized("変更を保存中")) }.inkuFont(12)
        } else if !library.status.isEmpty {
            Text(model.display.message(library.status)).inkuFont(12).foregroundStyle(.secondary)
        }
    }

    private var toolbarTitle: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(model.display.localized("作品の系譜")).inkuFont(14, weight: .semibold)
            if library.lineageBrowsing.overviewOpen {
                Text(model.display.localized(library.lineageVertical ? "全体を上から下へ見渡せます。" : "全体を左から右へ見渡せます。"))
                    .inkuFont(12).foregroundStyle(.secondary)
            }
        }.frame(minWidth: 90, alignment: .leading)
    }

    private var toolbarActions: some View {
        LineageToolbarLayout {
                    toolbarGroup(model.display.webCopy("lineageViewTools", "表示")) { navigation }
            workActions
        }.frame(maxWidth: .infinity, alignment: .trailing)
    }

    @ViewBuilder private var workActions: some View {
        if let graph = library.lineageDisplayGraph {
            toolbarGroup(model.display.webCopy("lineageFocusedWork", "表示中の作品")) {
                // LineagePanel.svelte:738 WorkActionMenu (header): btn-refine before the word.
                Menu {
                    if let work = focusWork {
                        SavedWorkRefinementActions(model: model, work: work, onAction: dispatchWorkAction, writingLocked: writingDisabled)
                    }
                } label: { InkuMenuIcon.label(model.display.localized("推敲する"), .btnRefine) }.disabled(focusWork == nil || writingDisabled)
                Button(model.display.localized("作品を大きく見る")) { if let work = focusWork { openInCanvas(work) } }
                    .disabled(focusWork == nil || model.isBrowsingLocked)
                exportButton(LineageWorkScope.focused(graph))
            }
            toolbarGroup(model.display.localizedFormat("起点から表示中まで %ld 件", LineageWorkScope.path(graph).workIDs.count)) {
                exportButton(LineageWorkScope.path(graph))
            }
            toolbarGroup(model.display.localizedFormat("選択 %ld 件", checkedScope.workIDs.count)) {
                exportButton(checkedScope)
                // LineagePanel.svelte:791 `btn-delete-all`. The iPhone's item sits in a system menu, which draws an image
                // and not a `Canvas`: the same icon as a template image (`InkuMenuIcon`).
                // The iPhone's item is a system menu item: the word with the image, as the menu's other items (12-09).
                Button { trashConfirmation = LineageTrashConfirmation(ids: checkedScope.workIDs) } label: {
                    if phone { InkuMenuIcon.label(model.display.localized("ごみ箱へ"), .btnDeleteAll) }
                    else { InkuIcon(name: .btnDeleteAll).inkuPhoneTarget() }
                }
                    .disabled(checkedIDs.isEmpty || writingDisabled || library.mutating)
                    .accessibilityLabel(model.display.localized("チェックした作品をゴミ箱へ移動"))
                    .inkuTooltip(tip("チェックした作品をゴミ箱へ移動"))
            }
        }
        let otherActions = Group {
            // LineagePanel.svelte:796・797 `has-icon`; on the iPhone these are system menu items, with the icon as an image.
            Button { if let work = focusWork { dispatchWorkAction(work, "colophon") } } label: {
                menuOrIconLabel(.btnOkugaki, model.display.webCopy("okugakiRead", "奥書を読む"))
            }
                .disabled(focusWork == nil || writingDisabled)
                .inkuTooltip(model.display.tooltip("表示中の作品までの枝を、一人称の読み手として朗読します", serverKey: "okugakiTooltip"))
            Button {
                performAfterOverview(onDetach)
            } label: { menuOrIconLabel(.btnNewRoot, model.display.localized("新しい起点にする")) }
            .disabled(writingDisabled)
        }
        if phone { otherActions } else { HStack(spacing: 8) { otherActions } }
    }

    /// The iPhone's toolbar actions sit in a system menu (an image, no `Canvas`); the Mac's and iPad's are buttons.
    @ViewBuilder private func menuOrIconLabel(_ icon: InkuIconName, _ title: String) -> some View {
        if phone { InkuMenuIcon.label(title, icon) } else { InkuIconLabel(icon: icon, title: title) }
    }

    private var checkedScope: LineageExportRequest {
        guard let graph = library.lineageSelectionGraph else { return LineageExportRequest(workIDs: [], preserveOrder: false) }
        return LineageWorkScope.checked(graph, ids: checkedIDs)
    }

    @ViewBuilder private func toolbarGroup<Content: View>(_ label: String, @ViewBuilder content: () -> Content) -> some View {
        if phone {
            Section(label, content: content)
        } else {
            HStack(spacing: 8) {
                Rectangle().fill(InkuColor.border).frame(width: 1, height: 22)
                Text(label).foregroundStyle(.secondary).fixedSize()
                content()
            }.fixedSize(horizontal: true, vertical: false)
        }
    }

    private func exportButton(_ request: LineageExportRequest) -> some View {
        Button(model.display.localized("書き出す"), inkuIcon: .btnExport) { performAfterOverview { onExport(request) } }
            .disabled(request.workIDs.isEmpty || writingDisabled || library.lineageLoading)
    }

    private var navigation: some View {
        @Bindable var library = library
        let layout = phone ? AnyLayout(WrappingHStack(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
        return layout {
            InkuSegmentedButtons(options: [(true, model.display.localized("縦")), (false, model.display.localized("横"))],
                                 selection: $library.lineageVertical, icons: [.btnLineageVertical, .btnLineageHorizontal])
                .accessibilityLabel(model.display.localized("系譜の方向"))
                .inkuTooltip(tip("親子のつながりを縦または横に並べます。"))
            if library.lineageBrowsing.overviewOpen {
                Button { changeMapScale(-0.1) } label: {
                    Image(systemName: "minus").inkuPhoneTarget()
                }.accessibilityLabel(model.display.localized("縮小"))
                    .disabled(library.lineageBrowsing.overviewScale <= 0.4).inkuTooltip(tip("全体図を縮小します。最小40%。"))
                Text(library.lineageBrowsing.overviewScale, format: .percent.precision(.fractionLength(0)))
                    .inkuFont(12).monospacedDigit().frame(minWidth: 42)
                Button { changeMapScale(0.1) } label: {
                    Image(systemName: "plus").inkuPhoneTarget()
                }.accessibilityLabel(model.display.localized("拡大"))
                    .disabled(library.lineageBrowsing.overviewScale >= 1.4).inkuTooltip(tip("全体図を拡大します。最大140%。"))
            } else {
                Button { Task { await library.loadLineageOverview() } } label: {
                    InkuIconLabel(icon: .btnLineageMap, title: model.display.localized("全体図"))
                }
                    .inkuTooltip(tip("起点から分岐を含む系譜全体を表示します。最大200節点。"))
            }
        }.buttonStyle(InkuGhostButtonStyle()).disabled(library.graph == nil || library.lineageLoading)
    }

    private func graphSummary(_ graph: LineageSnapshot) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: graph.truncated ? "ellipsis.circle" : "scope").foregroundStyle(.secondary)
            Text(model.display.localized(graph.truncated
                                         ? "表示範囲の外にも節点があります。子作品を開くか、節点を中心に表示して続きを確認できます。最大200節点。"
                                         : "節点を中心に表示して、親や子の分岐をたどれます。"))
                .inkuFont(12).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func tip(_ key: String) -> String { model.display.tooltip(key) }

    private func changeMapScale(_ delta: Double) {
        let value = library.lineageBrowsing.overviewScale + delta
        library.lineageBrowsing.setOverviewScale(value)
    }

    private func lineageScrolling(overview: Bool) -> LineageScrolling {
        // The covered normal view must reapply its own offset when the map closes.
        let key = LineageViewportKey(treeID: library.lineageBrowsing.treeID, overview: library.lineageBrowsing.overviewOpen, vertical: library.lineageVertical)
        return LineageScrolling(revision: key, position: library.lineageBrowsing.scroll) { position in
            guard overview == library.lineageBrowsing.overviewOpen else { return }
            if overview { library.lineageBrowsing.overviewScroll = position }
            else { library.lineageBrowsing.normalScroll = position }
        }
    }

    /// Web LineagePanel.svelte:519-530: opening or closing the overview moves no focus, and the button pressed is
    /// replaced, so nothing has the focus. A sheet gives its first control the focus once it appears, and a closed
    /// sheet hands it to the next control of the window (Build 81: the first card's checkbox wore the focus ring).
    /// The focus is taken away on the next turn, and again once the sheet has settled.
    private static func leaveNoFocus() async {
        await Task.yield()
        InkuWindow.removeFocus()
        try? await Task.sleep(for: .milliseconds(200))
        InkuWindow.removeFocus()
    }

    private func performAfterOverview(_ action: @escaping () -> Void) {
        if library.lineageBrowsing.overviewOpen { afterOverview = action; library.closeLineageOverview() }
        else { action() }
    }

    private func dispatchWorkAction(_ work: SavedWork, _ action: String) {
        performAfterOverview { onWorkAction(work, action) }
    }

    private func openInCanvas(_ work: SavedWork) {
        performAfterOverview { onOpenInCanvas(work) }
    }

    /// What one layout pass of the plot reads, worked out once: the visible nodes by generation, each child's edge
    /// and the model names (step 1b, 2026-11-28: each card searched every edge and made the model naming again).
    private func plotContext(_ graph: LineageSnapshot) -> LineagePlotContext {
        let visible = LineagePresentation.visibleIDs(graph, browsing: library.lineageBrowsing)
        let nodes = graph.nodes.filter { visible.contains($0.id) }
        var parentEdges: [String: LineageEdge] = [:]
        for edge in graph.edges where parentEdges[edge.childNodeID] == nil { parentEdges[edge.childNodeID] = edge }
        return LineagePlotContext(visible: visible, byGeneration: Dictionary(grouping: nodes, by: \.generation),
                                  parentEdges: parentEdges, focus: graph.nodes.first { $0.id == graph.focusNodeID },
                                  naming: naming)
    }

    private func treePlot(_ graph: LineageSnapshot, width: CGFloat, scale: CGFloat) -> some View {
        let context = plotContext(graph)
        return Group {
            if library.lineageVertical {
                VStack(alignment: .leading, spacing: 58) {
                    ForEach(context.generations, id: \.self) { generation in generationRow(graph, context, generation: generation) }
                }.frame(width: width)
            } else {
                HStack(alignment: .top, spacing: 58) {
                    ForEach(context.generations, id: \.self) { generation in generationColumn(graph, context, generation: generation) }
                }.fixedSize(horizontal: true, vertical: true)
            }
        }
        .backgroundPreferenceValue(LineageCardBounds.self) { anchors in
            GeometryReader { geometry in
                Canvas { canvas, _ in
                    for edge in LineagePresentation.edges(graph, visibleIDs: context.visible) {
                        guard let parent = anchors[edge.parentID], let child = anchors[edge.childID] else { continue }
                        let line = LineagePresentation.connection(parent: geometry[parent], child: geometry[child], vertical: library.lineageVertical)
                        var path = Path(); path.move(to: line.start)
                        path.addCurve(to: line.end, control1: line.control1, control2: line.control2)
                        let color = edge.starredPath ? Color.orange : Color.secondary.opacity(0.72)
                        canvas.stroke(path, with: .color(color), style: StrokeStyle(lineWidth: (edge.starredPath ? 2 : 1.5) / scale,
                                                                                 dash: edge.tombstone ? [5 / scale, 4 / scale] : []))
                        var head = Path(); head.move(to: line.end)
                        if library.lineageVertical {
                            head.addLine(to: CGPoint(x: line.end.x - 3.5, y: line.end.y - 7))
                            head.addLine(to: CGPoint(x: line.end.x + 3.5, y: line.end.y - 7))
                        } else {
                            head.addLine(to: CGPoint(x: line.end.x - 7, y: line.end.y - 3.5))
                            head.addLine(to: CGPoint(x: line.end.x - 7, y: line.end.y + 3.5))
                        }
                        head.closeSubpath(); canvas.fill(head, with: .color(color))
                    }
                }.allowsHitTesting(false).accessibilityHidden(true)
            }
        }
    }

    private func generationColumn(_ graph: LineageSnapshot, _ context: LineagePlotContext, generation: Int) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            generationHeading(graph, generation: generation)
            ForEach(context.byGeneration[generation] ?? []) { item in nodeCard(item, graph: graph, context: context) }
        }.frame(width: 210)
    }

    private func generationRow(_ graph: LineageSnapshot, _ context: LineagePlotContext, generation: Int) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            generationHeading(graph, generation: generation)
            let layout = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8)) : AnyLayout(LineageWrappingRow())
            layout {
                ForEach(context.byGeneration[generation] ?? []) { item in
                    nodeCard(item, graph: graph, context: context).inkuFixedWidth(210)
                }
            }
        }
    }

    private func generationHeading(_ graph: LineageSnapshot, generation: Int) -> some View {
        Text(model.display.preferences.language == "ja" ? "第\(generation)世代" : "Generation \(generation)").inkuFont(12)
            .foregroundStyle(.secondary).frame(maxWidth: .infinity)
    }

    /// The card takes values read here, so SwiftUI rebuilds it only when what it shows changed (`LineageNodeCard`).
    private func nodeCard(_ item: LineageItem, graph: LineageSnapshot, context: LineagePlotContext) -> some View {
        let edge = context.parentEdges[item.id]
        return LineageNodeCard(
            model: model, item: item, parentEdge: edge, focusItem: context.focus,
            isFocusNode: item.id == graph.focusNodeID, pathOnly: graph.pathOnly,
            state: nodeState(item),
            operation: operation(edge?.derivationKind),
            modelNames: item.work.map { stageModelNames($0, naming: context.naming) } ?? "",
            modelTitle: item.work.map { stageModelTitle($0, naming: context.naming) } ?? "",
            focus: $focusedNodeID,
            actions: nodeActions)
            .equatable()
    }

    private func nodeState(_ item: LineageItem) -> LineageNodeCardState {
        LineageNodeCardState(
            checked: item.work.map { checkedIDs.contains($0.id) } ?? false, focused: focusedNodeID == item.id,
            expanded: library.lineageBrowsing.expandedNodeIDs.contains(item.id),
            overviewOpen: library.lineageBrowsing.overviewOpen,
            forRevision: item.work.map { library.lineageAnnotation(for: $0.id).forRevision } ?? false,
            mutating: library.mutating, browsingLocked: model.isBrowsingLocked, writingDisabled: writingDisabled,
            lineageLoading: library.lineageLoading, phone: phone, language: model.display.preferences.language,
            textScale: model.display.preferences.textScale)
    }

    private var nodeActions: LineageNodeCardActions {
        LineageNodeCardActions(
            setChecked: { id, value in if value { checkedIDs.insert(id) } else { checkedIDs.remove(id) } },
            open: openWork, openInCanvas: openInCanvas,
            toggleBranch: { id in Task { await library.toggleLineageBranch(id) } },
            openDetails: openDetails, focusNode: focusNode, dispatch: dispatchWorkAction,
            trash: { trashConfirmation = LineageTrashConfirmation(ids: $0) })
    }

    /// The iPhone's lineage (2026-12-09, iPhone UI step B): `PhoneLineageView`, with this view's state and actions.
    private var phoneLineage: some View {
        let graph = library.lineageDisplayGraph
        return PhoneLineageView(
            model: model, graph: graph, context: graph.map(plotContext),
            checkedIDs: $checkedIDs, nodeState: nodeState, actions: nodeActions,
            operation: { operation($0) },
            modelNames: { work, naming in stageModelNames(work, naming: naming) },
            exportChecked: { onExport(checkedScope) }, checkedCount: checkedScope.workIDs.count,
            exportCheckedDisabled: checkedScope.workIDs.isEmpty || writingDisabled || library.lineageLoading,
            trashCheckedDisabled: checkedIDs.isEmpty || writingDisabled || library.mutating,
            trashChecked: { trashConfirmation = LineageTrashConfirmation(ids: checkedScope.workIDs) }) {
                workActions
            } status: { status }
    }

    private func openWork(_ item: LineageItem) {
        guard let work = item.work, !model.isBrowsingLocked,
              work.id != model.selectedWorkID || item.id != library.lineageDisplayGraph?.focusNodeID else { return }
        onBrowseWork(work)
        Task {
            if work.id == model.selectedWorkID { await library.loadLineage(work: work) }
            else { await model.selectWork(work) }
        }
    }

    private func focusNode(_ id: String) {
        Task { await library.loadLineage(nodeID: id) }
    }

    private func nodeDetails(_ session: LineageDetailsSession) -> some View {
        let item = session.item
        return LineageDetailsView(model: model, item: item,
                          operation: operation(library.lineageDisplayGraph?.edges.first { $0.childNodeID == item.id }?.derivationKind),
                          naming: naming, note: session.note, writingLocked: writingDisabled,
                          onAction: queueDetailsAction, onClose: { details = nil }).id(item.id)
    }

    private func openDetails(_ item: LineageItem) {
        let note = noteEditors[item.id] ?? LibraryNoteEditorModel()
        noteEditors[item.id] = note
        details = LineageDetailsSession(item: item, note: note)
    }

    private func queueDetailsAction(_ work: SavedWork, _ action: String) {
        actionAfterDetails = (work, action)
        details = nil
    }

    /// LineagePanel.svelte:297-309 `stageModelNames` / `stageModelTitle`.
    private func stageModelNames(_ work: SavedWork, naming: ModelNaming) -> String {
        let stage1 = naming.modelShortName(work.stage1Model)
        let stage2 = naming.modelShortName(work.stage2Model)
        if !stage1.isEmpty, !stage2.isEmpty, stage1 != stage2 { return stage1 + " / " + stage2 }
        return stage1.isEmpty ? stage2 : stage1
    }

    private func stageModelTitle(_ work: SavedWork, naming: ModelNaming) -> String {
        let entries = [(model.display.webCopy("historyModelInterpretation", "指示書のモデル"), naming.displayName(work.stage1Model)),
                       (model.display.webCopy("historyModelCompletion", "補完のモデル"), naming.displayName(work.stage2Model))]
        return entries.compactMap { $0.1.isEmpty ? nil : "\($0.0): \($0.1)" }.joined(separator: "\n")
    }

    private func operation(_ kind: String?) -> String { Self.operation(kind, display: model.display) }

    static func operation(_ kind: String?, display: DisplaySettings) -> String {
        if kind == "placement_change" { return display.label("置き直し", "Reposition") }
        if kind == "laws_change" { return display.preferences.language == "en" ? "Laws" : "法則" }
        if kind == "chunk_move" { return display.webCopy("aiRefineKindChunks", "まとまりの手") }
        if display.preferences.language == "en" {
            if kind == nil { return "Origin" }
            let labels = ["touch_change": "Touch", "layout_change": "Layout", "catalog_change": "Color",
                          "color_arrangement_change": "Color arrangement", "ground_change": "Ground", "tool_change": "Touches",
                          "reinterpretation": "Reading", "model_comparison": "Model", "language_comparison": "Language",
                          "ddl_edit": "DDL edit", "description_edit": "Description edit", "replay": "Replay",
                          "canvas_aspect_change": "Canvas change", "canvas_fit": "Fit", "variation": "Variation (retired)", "sketch_grain_change": "Sketch from life",
                          "composition_form_change": "Composition and laws"]
            if let kind, let label = labels[kind] { return label }
        }
        // layout_change: the child that moved one thing to another place (Web 3a90dea84, author 2026-11-13).
        let labels = ["tool_change": "てざわり", "touch_change": "タッチ", "layout_change": "配置", "catalog_change": "色",
                      "color_arrangement_change": "配色", "ground_change": "支持体",
                      "reinterpretation": "解釈", "model_comparison": "モデル", "language_comparison": "言語",
                      "ddl_edit": "DDL編集", "description_edit": "記述編集", "replay": "再描画",
                      "canvas_aspect_change": "キャンバス変更", "canvas_fit": "はめ込み", "variation": "変奏（旧）", "sketch_grain_change": "写生の有無",
                      "composition_form_change": "構図と法則", "render_engine_change": "描画エンジン", "external_seed_change": "シード", "renga_reply": "連歌"]
        return display.localized(kind.flatMap { labels[$0] ?? $0 } ?? "起点")
    }
}

/// One layout pass of the lineage plot, worked out once (`LineageView.plotContext`).
struct LineagePlotContext {
    let visible: Set<String>
    let byGeneration: [Int: [LineageItem]]
    let parentEdges: [String: LineageEdge]
    let focus: LineageItem?
    let naming: ModelNaming
    var generations: [Int] { byGeneration.keys.sorted() }
}

/// What a lineage card reads besides its node: the lineage view's state and the library's, as values.
struct LineageNodeCardState: Equatable {
    let checked: Bool
    let focused: Bool
    let expanded: Bool
    let overviewOpen: Bool
    let forRevision: Bool
    let mutating: Bool
    let browsingLocked: Bool
    let writingDisabled: Bool
    let lineageLoading: Bool
    let phone: Bool
    let language: String
    let textScale: Double
}

/// What a lineage card does that the lineage view owns (its checks, sheets, alert and navigation).
struct LineageNodeCardActions {
    let setChecked: (String, Bool) -> Void
    let open: (LineageItem) -> Void
    let openInCanvas: (SavedWork) -> Void
    let toggleBranch: (String) -> Void
    let openDetails: (LineageItem) -> Void
    let focusNode: (String) -> Void
    let dispatch: (SavedWork, String) -> Void
    let trash: ([String]) -> Void
}

/// A node card of the lineage (step 1b, 2026-11-28). Like the library's tiles it is given values and compares them,
/// so a change elsewhere (another card's check, a scroll report, a library page) rebuilds no card. Its marks, menu
/// and buttons are the same as when the lineage view built them in its own body.
@MainActor
private struct LineageNodeCard: View, Equatable {
    let model: AppModel
    let item: LineageItem
    let parentEdge: LineageEdge?
    let focusItem: LineageItem?
    let isFocusNode: Bool
    let pathOnly: Bool
    let state: LineageNodeCardState
    let operation: String
    let modelNames: String
    let modelTitle: String
    let focus: FocusState<String?>.Binding
    let actions: LineageNodeCardActions
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.item == rhs.item && lhs.parentEdge == rhs.parentEdge && lhs.focusItem == rhs.focusItem
            && lhs.isFocusNode == rhs.isFocusNode && lhs.pathOnly == rhs.pathOnly && lhs.state == rhs.state
            && lhs.operation == rhs.operation && lhs.modelNames == rhs.modelNames && lhs.modelTitle == rhs.modelTitle
    }

    var body: some View {
        LibraryPerformanceProbe.lineageNodeBody()
        return VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: 5) {
                if let work = item.work {
                    if !work.trashed {
                        let selection = Binding(get: { state.checked }, set: { actions.setChecked(work.id, $0) })
                        let label = display.localized("一括操作の対象にする")
                        Group {
                            if state.phone {
                                Button { selection.wrappedValue.toggle() } label: {
                                    LibrarySelectionBox(selected: selection.wrappedValue)
                                }
                                .buttonStyle(.plain)
                                .accessibilityAddTraits(selection.wrappedValue ? .isSelected : [])
                            } else {
                                Toggle(label, isOn: selection).labelsHidden()
                            }
                        }
                        .accessibilityLabel(label)
                        .disabled(state.mutating || state.browsingLocked)
                    }
                    // LineagePanel.svelte:862: btn-star, or btn-star-filled when starred, in the 22pt circle.
                    Button { Task { await library.toggleStar(work) } } label: {
                        InkuIcon(name: work.starred ? .btnStarFilled : .btnStar).frame(width: 22, height: 22)
                            .background(Color.secondary.opacity(0.08), in: Circle()).overlay(Circle().stroke(InkuColor.border))
                            .inkuPhoneTarget()
                    }
                        .foregroundStyle(work.starred ? Color.orange : Color.secondary)
                        .accessibilityLabel(display.localized(work.starred ? "スターを外す" : "スターを付ける"))
                        .disabled(state.writingDisabled || state.mutating)
                    Button { Task { await library.toggleRevision(work) } } label: {
                        Image(systemName: "flag.fill").inkuFont(12).frame(width: 24, height: 24)
                            .background(Color.secondary.opacity(0.08), in: Circle()).overlay(Circle().stroke(InkuColor.border))
                            .inkuPhoneTarget()
                    }
                        .foregroundStyle(state.forRevision ? Color.red : Color.secondary)
                        .accessibilityLabel(display.localized("推敲の印"))
                        .disabled(state.writingDisabled || state.mutating)
                }
                if !state.phone { identityMarks }
                Spacer(minLength: 0)
                if let work = item.work, !work.trashed {
                    Menu {
                        LineageNodeRefinementMenu(model: model, work: work, onAction: actions.dispatch, writingLocked: state.writingDisabled)
                    } label: { InkuMenuIcon.image(.btnMore).inkuPhoneTarget() }
                        .fixedSize().accessibilityLabel(display.webCopy("workActionOpenMenu", "作品編集メニューを開く"))
                        .disabled(state.writingDisabled)
                }
            }.buttonStyle(.borderless).frame(minHeight: 22)
            if state.phone {
                identityMarks.fixedSize(horizontal: false, vertical: true)
            }
            if let work = item.work {
                LibraryClickButton(preview: { actions.open(item) }, open: { actions.openInCanvas(work) }) {
                    VStack(alignment: .leading, spacing: 6) {
                        operationRow
                        ArtworkThumbnail(work: work, thumbnails: model.thumbnails).frame(height: 118)
                        LineageNodeDisplayLabel(model: model, workID: work.id)
                        if let notation = display.positionNotationLabel(work.positionNotation) {
                            Text(notation).inkuFont(12).foregroundStyle(.secondary)
                                .accessibilityLabel(display.webCopy("drawDefaultsPlacement", "位置の書き方") + " " + notation)
                        }
                        if work.trashed { Text(display.localized("ゴミ箱（復元可能）")).inkuFont(12).foregroundStyle(.secondary) }
                        LibraryWorkTitle(work: work, untitled: display.localized("無題"), lineLimit: 2, size: 14)
                            .inkuTooltip(display.tooltipValue(work.effectiveSourceText.isEmpty ? (work.descriptionHash ?? "") : work.effectiveSourceText), focus: .none)
                    }
                }.buttonStyle(.plain).disabled(state.browsingLocked)
            } else {
                operationRow
                VStack(spacing: 8) {
                    Text(display.localized(item.node.state == "tombstone" ? "削除された作品" : "保存作品がありません"))
                }.frame(maxWidth: .infinity, minHeight: 118).foregroundStyle(.secondary)
            }
            if !state.overviewOpen {
                if item.childCount > 0, !pathOnly {
                    Button { actions.toggleBranch(item.id) } label: {
                        Label(display.localizedFormat("子作品 %ld 件", item.childCount), systemImage: state.expanded ? "chevron.down" : "chevron.right")
                            .frame(maxWidth: .infinity)
                    }.accessibilityValue(display.localized(state.expanded ? "展開中" : "折りたたみ中"))
                        .disabled(state.lineageLoading).buttonStyle(InkuGhostButtonStyle()).inkuFont(12)
                }
                if item.work != nil {
                    Button { actions.openDetails(item) } label: {
                        InkuIconLabel(icon: .btnCardDetail, title: display.localized("詳細")).frame(maxWidth: .infinity, alignment: .leading)
                    }.buttonStyle(InkuGhostButtonStyle())
                        .inkuFont(12).accessibilityLabel(display.localized("作品の詳細"))
                }
            }
        }
        .padding(8)
        .modifier(LibraryCardSurface(current: isFocusNode, focused: state.focused, tombstone: item.node.state == "tombstone", cornerRadius: 10))
        .opacity(item.work?.trashed == true ? 0.62 : 1)
        .contextMenu { nodeMenu }
        .focusable().focused(focus, equals: item.id)
        .onKeyPress(.return) {
            guard focus.wrappedValue == item.id, !model.isBrowsingLocked, !library.lineageLoading else { return .ignored }
            if item.work != nil { actions.open(item) } else { actions.focusNode(item.id) }
            return .handled
        }
        .onKeyPress(.space) {
            guard focus.wrappedValue == item.id, let work = item.work, !library.mutating, !model.isBrowsingLocked else { return .ignored }
            guard !work.trashed else { return .ignored }
            actions.setChecked(work.id, !state.checked)
            return .handled
        }
        .anchorPreference(key: LineageCardBounds.self, value: .bounds) { [item.id: $0] }
        .id(item.id)
    }

    private var operationRow: some View {
        HStack(alignment: .firstTextBaseline, spacing: 5) {
            Text(operation).fixedSize()
            if let detail = compositionDerivationDetail(parentEdge, display: display) {
                Text(detail).lineLimit(1)
            }
            if !modelNames.isEmpty {
                Text(modelNames).lineLimit(1).truncationMode(.tail)
                    .inkuTooltip(display.tooltipValue(modelTitle), focus: .none)
            }
        }.inkuFont(12).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
    }

    private var identityMarks: some View {
        VStack(alignment: .leading, spacing: 3) {
            if isFocusNode { identityBadge("表示中", active: true) }
            if let work = item.work { LineageNodeLockMark(model: model, work: work) }
            if LineageWorkScope.sameText(item, focus: focusItem) { identityBadge("同じ記述") }
            if LineageWorkScope.sameEdition(item, focus: focusItem) { identityBadge("同じ版") }
        }
    }

    private func identityBadge(_ key: String, active: Bool = false) -> some View {
        Text(display.localized(key)).inkuFont(11, weight: active ? .semibold : .regular)
            .foregroundStyle(active ? Color.accentColor : Color.secondary)
            .padding(.horizontal, 5).padding(.vertical, 1)
            .background(active ? Color.accentColor.opacity(0.12) : Color.secondary.opacity(0.08), in: Capsule())
    }

    private func tip(_ key: String) -> String { display.tooltip(key) }

    private var nodeMenu: some View {
        LineageNodeMenu(model: model, item: item, parentEdge: parentEdge, pathOnly: pathOnly, state: state, actions: actions)
    }
}

/// The menu of a lineage node: the card's context menu, and the iPhone rows' and cards' "…" menu.
@MainActor
struct LineageNodeMenu: View {
    let model: AppModel
    let item: LineageItem
    let parentEdge: LineageEdge?
    let pathOnly: Bool
    let state: LineageNodeCardState
    let actions: LineageNodeCardActions
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }
    private func tip(_ key: String) -> String { display.tooltip(key) }

    var body: some View {
        Button(display.localized("この節点を中心に表示"), systemImage: "scope") { actions.focusNode(item.id) }.disabled(state.lineageLoading)
            .help(tip("この節点を中心に系譜を表示します。"))
        if let root = item.node.rootNodeID, root != item.id {
            Button(display.localized("起点を中心に表示"), systemImage: "arrow.up.backward") { actions.focusNode(root) }.disabled(state.lineageLoading)
        }
        if let parent = parentEdge {
            Button(display.localized("親の節点"), systemImage: "arrow.left") { actions.focusNode(parent.parentNodeID) }.disabled(state.lineageLoading)
        }
        if item.childCount > 0, !state.overviewOpen, !pathOnly {
            Button(display.localized("子の節点を表示"), systemImage: "arrow.right") {
                if !state.expanded { actions.toggleBranch(item.id) }
            }.disabled(state.lineageLoading).help(tip("中心の作品を変えずに子作品の枝を開閉します。"))
        }
        if !state.overviewOpen {
            Button(display.localized("保存情報・コメント"), systemImage: "info.circle") { actions.openDetails(item) }
                .help(tip("作品の保存情報とコメントを開きます。"))
        }
        if let work = item.work {
            Divider()
            Button(display.localized("作品を大きく見る"), systemImage: "eye") { actions.openInCanvas(work) }.disabled(state.browsingLocked)
            Button(display.localized("生成情報"), systemImage: "info.circle") { actions.dispatch(work, "info") }.disabled(state.browsingLocked || work.trashed)
            Button(display.localized("制作で編集"), systemImage: "pencil") {
                Task { await model.selectWork(work); NotificationCenter.default.post(name: .inkuOpenSection, object: "create", userInfo: ["workID": work.id]) }
            }.disabled(state.browsingLocked || work.trashed)
            SavedWorkRefinementActions(model: model, work: work, onAction: actions.dispatch, writingLocked: state.writingDisabled)
            Button(display.localized("書き出す")) { actions.dispatch(work, "export") }.disabled(state.writingDisabled || work.trashed)
            Button(display.localized(state.checked ? "チェックを外す" : "複数選択に追加"), systemImage: "checkmark.square") {
                actions.setChecked(work.id, !state.checked)
            }.disabled(state.mutating || state.browsingLocked || work.trashed)
            Button(display.localized(work.starred ? "スターを外す" : "スターを付ける"), inkuIcon: work.starred ? .btnStarFilled : .btnStar) { Task { await library.toggleStar(work) } }
                .disabled(state.mutating || state.writingDisabled)
            Button(display.localized("推敲の印"), systemImage: state.forRevision ? "pencil.circle.fill" : "pencil.circle") { Task { await library.toggleRevision(work) } }
                .disabled(state.mutating || state.writingDisabled)
            if let hash = work.renderHash { Button(display.localized("描画ハッシュ全体をコピー"), systemImage: "doc.on.doc") { library.copyHash(hash) } }
            Divider()
            if work.trashed {
                Button(display.localized("戻す"), systemImage: "arrow.uturn.backward") { Task { await library.restore(ids: [work.id]) } }.disabled(state.mutating || state.writingDisabled)
            } else {
                Button(display.localized("ごみ箱へ"), inkuIcon: .btnDeleteAll) { actions.trash([work.id]) }
                    .disabled(state.mutating || state.writingDisabled)
            }
        }
    }
}

private struct LineageTrashConfirmation: Identifiable {
    let id = UUID()
    let ids: [String]
}

struct LineageCardBounds: PreferenceKey {
    static var defaultValue: [String: Anchor<CGRect>] { [:] }
    static func reduce(value: inout [String: Anchor<CGRect>], nextValue: () -> [String: Anchor<CGRect>]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}
