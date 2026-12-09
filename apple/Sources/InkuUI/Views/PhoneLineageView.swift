import InkuPersistence
import SwiftUI

/// The iPhone's lineage (2026-12-09, iPhone UI step B). The author chose the second mock ("第二案をベースに。記述が全体が
/// 変わる可能性は少ないので、起点にのみ表示。各枝には変えた要素をアイコン+簡潔な記載で表示。"): by generation, two
/// cards a row joined by curves, branches folded, one line of controls above. The origin's card shows the description;
/// every other card shows what its edge changed (`LineageChange`). Only the iPhone's normal view: the map, the Mac, the
/// iPad and the Web keep the wide lineage.
@MainActor
struct PhoneLineageView<FocusMenu: View, Status: View>: View {
    let model: AppModel
    let graph: LineageSnapshot?
    let context: LineagePlotContext?
    @Binding var checkedIDs: Set<String>
    let nodeState: (LineageItem) -> LineageNodeCardState
    let actions: LineageNodeCardActions
    let operation: (String?) -> String
    let modelNames: (SavedWork, ModelNaming) -> String
    let exportChecked: () -> Void
    let checkedCount: Int
    let exportCheckedDisabled: Bool
    let trashCheckedDisabled: Bool
    let trashChecked: () -> Void
    @ViewBuilder let focusMenu: () -> FocusMenu
    @ViewBuilder let status: () -> Status
    @State private var selecting = false
    @State private var position = ScrollPosition(idType: String.self)
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }

    var body: some View {
        VStack(spacing: 0) {
            topBar
            status().padding(.horizontal, 12).padding(.bottom, 6)
            Divider()
            if let graph, let context, !graph.nodes.isEmpty {
                ScrollView(.vertical) {
                    cardGrid(graph, context).padding(.bottom, 24)
                    if graph.truncated {
                        Text(display.localized("表示範囲の外にも節点があります。子作品を開くか、節点を中心に表示して続きを確認できます。最大200節点。"))
                            .inkuFont(12).foregroundStyle(.secondary).padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
                .scrollPosition($position)
                .task(id: graph.focusNodeID) {
                    // As the wide lineage does: the shown work comes to the middle once the cards are laid out.
                    try? await Task.sleep(for: .milliseconds(150))
                    position.scrollTo(id: graph.focusNodeID, anchor: .center)
                }
            } else if library.lineageLoading {
                ProgressView(display.localized("系譜を読み込み中")).frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if let error = library.lineageError {
                ContentUnavailableView {
                    Label(display.localized("系譜を読み込めません"), systemImage: "exclamationmark.triangle")
                } description: { Text(error).textSelection(.enabled) } actions: {
                    Button(display.localized("再試行")) { Task { await library.retryLineage() } }
                        .disabled(library.lineageLoading || model.isBrowsingLocked)
                }
            } else {
                ContentUnavailableView(display.localized("系譜を選択"), systemImage: "point.3.connected.trianglepath.dotted",
                                       description: Text(display.localized("ライブラリまたは制作画面で作品を選択してください。")))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            if selecting { selectionBar }
        }
        .background(InkuColor.bg)
    }

    // MARK: The one-line bar

    /// One line: the map, the selection, and the shown work's menu (the wide toolbar's groups: refine, see large,
    /// export, the path's export, the selection's export and trash, colophon, new origin). The direction is always
    /// top to bottom on the iPhone.
    private var topBar: some View {
        HStack(spacing: 6) {
            Button { Task { await library.loadLineageOverview() } } label: {
                InkuIconLabel(icon: .btnLineageMap, title: display.localized("全体図")).inkuPhoneTarget()
            }
            .disabled(library.graph == nil || library.lineageLoading)
            .accessibilityHint(display.tooltip("起点から分岐を含む系譜全体を表示します。最大200節点。"))
            Button {
                // As Android's lineage: leaving the selection with Complete drops the checks.
                if selecting { checkedIDs.removeAll() }
                selecting.toggle()
            } label: {
                Label(display.localized(selecting ? "完了" : "選択"), systemImage: selecting ? "checkmark.circle.fill" : "checkmark.circle")
                    .inkuPhoneTarget()
            }
            Spacer(minLength: 4)
            if library.lineageLoading { ProgressView().controlSize(.small) }
            Menu { focusMenu() } label: {
                HStack(spacing: 4) {
                    Text(display.localized("表示中の作品")).lineLimit(1)
                    Image(systemName: "ellipsis.circle")
                }.inkuPhoneTarget()
            }
        }
        .buttonStyle(.borderless)
        .inkuFont(13)
        .padding(.horizontal, 12)
    }

    /// Shown while selecting, as Android's lineage does: the count, export and trash of the checked works.
    private var selectionBar: some View {
        HStack(spacing: 12) {
            Text(display.localizedFormat("選択 %ld 件", checkedCount)).inkuFont(13).monospacedDigit()
            Spacer()
            Button(display.localized("書き出す"), systemImage: "square.and.arrow.down", action: exportChecked)
                .disabled(exportCheckedDisabled)
            Button(role: .destructive, action: trashChecked) {
                Label { Text(display.localized("ごみ箱へ")) } icon: { InkuMenuIcon.image(.btnDeleteAll) }
            }
            .disabled(trashCheckedDisabled)
        }
        .inkuFont(13)
        .buttonStyle(.borderless)
        .padding(.horizontal, 16).frame(minHeight: 48)
        .background(.bar)
        .overlay(alignment: .top) { Divider() }
    }

    // MARK: The cards

    private func cardGrid(_ graph: LineageSnapshot, _ context: LineagePlotContext) -> some View {
        let nodes = Dictionary(uniqueKeysWithValues: graph.nodes.map { ($0.id, $0) })
        return VStack(spacing: 30) {
            ForEach(context.generations, id: \.self) { generation in
                let items = context.byGeneration[generation] ?? []
                VStack(spacing: 8) {
                    // The lines between generations pass behind the heading.
                    Text(display.preferences.language == "ja" ? "第\(generation)世代" : "Generation \(generation)")
                        .inkuFont(12).foregroundStyle(.secondary)
                        .padding(.horizontal, 8).padding(.vertical, 2).background(InkuColor.bg, in: Capsule())
                        .frame(maxWidth: .infinity)
                    ForEach(Array(stride(from: 0, to: items.count, by: 2)), id: \.self) { start in
                        let row = items[start..<min(start + 2, items.count)]
                        // A row keeps its cards one height: the line under the change is kept when a card of it has one.
                        let reserve = row.contains { hasChangeDetail($0, context) }
                        HStack(alignment: .top, spacing: 12) {
                            ForEach(row) { item in
                                card(item, graph, context, nodes: nodes, reserveDetail: reserve)
                                    .containerRelativeFrame(.horizontal) { width, _ in max(140, (width - 24 - 12) / 2) }
                            }
                        }.frame(maxWidth: .infinity)
                    }
                }
            }
        }
        .padding(12)
        .backgroundPreferenceValue(LineageCardBounds.self) { anchors in
            GeometryReader { geometry in
                Canvas { canvas, _ in
                    for edge in LineagePresentation.edges(graph, visibleIDs: context.visible) {
                        guard let parent = anchors[edge.parentID], let child = anchors[edge.childID] else { continue }
                        let line = LineagePresentation.connection(parent: geometry[parent], child: geometry[child], vertical: true)
                        var path = Path(); path.move(to: line.start)
                        path.addCurve(to: line.end, control1: line.control1, control2: line.control2)
                        let color = edge.starredPath ? Color.orange : Color.secondary.opacity(0.6)
                        canvas.stroke(path, with: .color(color), style: StrokeStyle(lineWidth: edge.starredPath ? 2 : 1.25,
                                                                                 dash: edge.tombstone ? [5, 4] : []))
                        var head = Path(); head.move(to: line.end)
                        head.addLine(to: CGPoint(x: line.end.x - 3.5, y: line.end.y - 7))
                        head.addLine(to: CGPoint(x: line.end.x + 3.5, y: line.end.y - 7))
                        head.closeSubpath(); canvas.fill(head, with: .color(color))
                    }
                }.allowsHitTesting(false).accessibilityHidden(true)
            }
        }
    }

    private func hasChangeDetail(_ item: LineageItem, _ context: LineagePlotContext) -> Bool {
        guard let kind = context.parentEdges[item.id]?.derivationKind else { return false }
        return item.work == nil || LineageChange.detail(kind) != .none
    }

    private func card(_ item: LineageItem, _ graph: LineageSnapshot, _ context: LineagePlotContext,
                      nodes: [String: LineageItem], reserveDetail: Bool) -> some View {
        let state = nodeState(item)
        let edge = context.parentEdges[item.id]
        let focus = item.id == graph.focusNodeID
        return VStack(alignment: .leading, spacing: 4) {
            pressable(item) {
                VStack(alignment: .leading, spacing: 4) {
                    thumbnail(item)
                        .frame(maxWidth: .infinity).frame(height: 112).clipShape(RoundedRectangle(cornerRadius: 7))
                        .overlay(alignment: .topLeading) { if selecting { checkbox(item).padding(2) } }
                        .overlay(alignment: .topTrailing) {
                            HStack(spacing: 3) { marks(item, state: state, focus: focus) }.inkuFont(11)
                                .padding(.horizontal, 4).padding(.vertical, 2)
                                .background { if item.work?.starred == true || state.forRevision || focus { Capsule().fill(.regularMaterial) } }
                                .padding(4)
                        }
                    if LineageChange.showsDescription(parentKind: edge?.derivationKind) {
                        originText(item)
                    } else if let edge {
                        changeText(item, edge: edge, parent: nodes[edge.parentNodeID], naming: context.naming, reserve: reserveDetail)
                    }
                }.contentShape(Rectangle())
            }
            HStack(spacing: 0) {
                if item.childCount > 0, !graph.pathOnly {
                    Button { actions.toggleBranch(item.id) } label: {
                        Label(display.localizedFormat("子 %ld", item.childCount), systemImage: state.expanded ? "chevron.down" : "chevron.right")
                            .inkuFont(12).frame(minHeight: 36).contentShape(Rectangle())
                    }
                    .buttonStyle(.borderless).disabled(state.lineageLoading)
                    .accessibilityLabel(display.localizedFormat("子作品 %ld 件", item.childCount))
                    .accessibilityValue(display.localized(state.expanded ? "展開中" : "折りたたみ中"))
                }
                Spacer(minLength: 0)
                if !selecting, item.work?.trashed == false {
                    Menu { nodeMenu(item, graph, context) } label: {
                        Image(systemName: "ellipsis").inkuFont(15).foregroundStyle(.secondary).inkuPhoneTarget()
                    }
                    .frame(height: 36)
                    .accessibilityLabel(display.webCopy("workActionOpenMenu", "作品編集メニューを開く"))
                }
            }
        }
        .padding(6)
        .modifier(LibraryCardSurface(current: focus, cornerRadius: 10))
        .opacity(item.work?.trashed == true ? 0.62 : 1)
        .contextMenu { nodeMenu(item, graph, context) }
        .anchorPreference(key: LineageCardBounds.self, value: .bounds) { [item.id: $0] }
        .id(item.id)
    }

    /// The origin: the description (or the DDL's title line), as the library names the work.
    private func originText(_ item: LineageItem) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Label(operation(nil), systemImage: "smallcircle.filled.circle").inkuFont(11).foregroundStyle(.secondary)
            Text(title(item)).inkuFont(13).lineLimit(3)
                .foregroundStyle(item.work == nil ? .secondary : .primary)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// Another card: what its edge changed, as an icon and the operation's word, and one more line for a description
    /// edit (the new description), a model comparison (the models) or a layout or composition change (what moved).
    private func changeText(_ item: LineageItem, edge: LineageEdge, parent: LineageItem?, naming: ModelNaming, reserve: Bool) -> some View {
        let detail: String? = {
            switch LineageChange.detail(edge.derivationKind) {
            case .none: return nil
            case .description: return item.work == nil ? nil : title(item)
            case .models:
                guard let work = item.work else { return nil }
                return LineageChange.modelsLine(parent: parent?.work.map { modelNames($0, naming) }, child: modelNames(work, naming))
            case .composition: return compositionDerivationDetail(edge, display: display)
            }
        }()
        return VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 5) {
                changeIcon(LineageChange.icon(edge.derivationKind))
                Text(operation(edge.derivationKind)).inkuFont(13, weight: .semibold).lineLimit(1)
            }
            if let line = item.work == nil ? title(item) : detail {
                Text(line).inkuFont(11).foregroundStyle(.secondary).lineLimit(2, reservesSpace: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else if reserve {
                Text(" ").inkuFont(11).lineLimit(2, reservesSpace: true).accessibilityHidden(true)
            }
        }
    }

    @ViewBuilder private func changeIcon(_ icon: LineageChange.Icon) -> some View {
        switch icon {
        case .inku(let name): InkuIcon(name: name).foregroundStyle(Color.accentColor).accessibilityHidden(true)
        case .symbol(let name): Image(systemName: name).inkuFont(13).foregroundStyle(Color.accentColor).accessibilityHidden(true)
        }
    }

    // MARK: Shared pieces

    /// One press: while selecting, it checks the work; otherwise it opens it (the lineage follows), and two presses
    /// show it large, as the wide cards do.
    @ViewBuilder private func pressable<Label: View>(_ item: LineageItem, @ViewBuilder label: @escaping () -> Label) -> some View {
        if selecting {
            Button {
                if let work = item.work, !work.trashed { actions.setChecked(work.id, !checkedIDs.contains(work.id)) }
            } label: { label() }.buttonStyle(.plain)
        } else if let work = item.work {
            LibraryClickButton(preview: { actions.open(item) }, open: { actions.openInCanvas(work) }, label: label)
                .buttonStyle(.plain).disabled(model.isBrowsingLocked)
        } else {
            Button { actions.focusNode(item.id) } label: { label() }.buttonStyle(.plain)
        }
    }

    private func nodeMenu(_ item: LineageItem, _ graph: LineageSnapshot, _ context: LineagePlotContext) -> some View {
        LineageNodeMenu(model: model, item: item, parentEdge: context.parentEdges[item.id], pathOnly: graph.pathOnly,
                        state: nodeState(item), actions: actions)
    }

    private func thumbnail(_ item: LineageItem) -> some View {
        Group {
            if let work = item.work {
                ArtworkThumbnail(work: work, thumbnails: model.thumbnails, fills: true)
            } else {
                Rectangle().fill(.quaternary.opacity(0.3))
                    .overlay { Image(systemName: "questionmark.square.dashed").foregroundStyle(.secondary) }
            }
        }
    }

    private func title(_ item: LineageItem) -> String {
        guard let work = item.work else {
            return display.localized(item.node.state == "tombstone" ? "削除された作品" : "保存作品がありません")
        }
        return LibraryWorkPresentation.title(work, untitled: display.localized("無題"))
    }

    /// The marks a work wears, read only (the menu changes them): shown, starred, for revision, in the trash.
    @ViewBuilder private func marks(_ item: LineageItem, state: LineageNodeCardState, focus: Bool) -> some View {
        if focus { badge("表示中", active: true) }
        if let work = item.work {
            if work.starred { Image(systemName: "star.fill").foregroundStyle(.orange).accessibilityLabel(display.localized("スター")) }
            if state.forRevision { Image(systemName: "flag.fill").foregroundStyle(.red).accessibilityLabel(display.localized("推敲の印")) }
            if work.trashed { badge("ゴミ箱（復元可能）") }
        }
    }

    private func badge(_ key: String, active: Bool = false) -> some View {
        Text(display.localized(key)).inkuFont(11, weight: active ? .semibold : .regular).lineLimit(1)
            .foregroundStyle(active ? Color.accentColor : Color.secondary)
            .padding(.horizontal, 5).padding(.vertical, 1)
            .background(active ? Color.accentColor.opacity(0.12) : Color.secondary.opacity(0.08), in: Capsule())
    }

    private func checkbox(_ item: LineageItem) -> some View {
        Group {
            if let work = item.work, !work.trashed {
                LibrarySelectionBox(selected: checkedIDs.contains(work.id))
            } else {
                Color.clear.frame(width: 20, height: 20)
            }
        }
        .accessibilityLabel(display.localized("一括操作の対象にする"))
    }
}
