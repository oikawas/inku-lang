import InkuHost
import InkuPersistence
import SwiftUI

/// The iPhone's refinement screen: every work of a series in two columns, the first work first, each named by what it
/// changed. A press opens a work; a long press branches from it. The options being drawn wait at the end.
@MainActor
struct PhoneSeriesView: View {
    let model: AppModel
    /// `InkuDatabase.seriesKey(workID:)`.
    let seriesKey: String
    let currentWorkID: String?
    let runStatus: String
    /// Given without its SVG, as the library lists works.
    let onOpen: (SavedWork) -> Void
    /// Where a band leads. Only the refinement of another series arrives here as `.refining`.
    let onBand: (PhoneRunBand) -> Void
    let onClose: () -> Void
    @State private var works: [LibrarySeriesWork] = []
    @State private var loaded = false
    @State private var errorText: String?
    @State private var trashed: PhoneTrashedWorks?
    @State private var choice: PhoneRefineChoice?
    private var run: PhoneSeriesRun { model.phoneSeriesRun }
    private var display: DisplaySettings { model.display }

    /// Everything a reading of the series can change with: a star or the trash, a saved option, a drawing's end.
    private struct Reading: Equatable {
        let series: String, mutating: Bool, busy: Bool, saved: Int, restored: UInt64
    }
    private var reading: Reading {
        Reading(series: seriesKey, mutating: model.library.mutating, busy: model.isBusy, saved: run.savedCount,
                restored: model.restorationRevision)
    }
    private var lanes: [PhoneSeriesRun.Lane] {
        guard run.seriesKey == seriesKey else { return [] }
        let listed = Set(works.map(\.id))
        return run.lanes.filter { lane in lane.workID.map { !listed.contains($0) } ?? true }
    }

    var body: some View {
        VStack(spacing: 0) {
            topBar
            Text(display.label("絵を長押しすると、そこから枝分かれできる", "Touch and hold a picture to branch from it"))
                .inkuFont(12).foregroundStyle(.secondary).multilineTextAlignment(.center)
                .padding(.horizontal, 24).padding(.bottom, 10)
            ScrollViewReader { proxy in
                ScrollView {
                    if let errorText { Text(errorText).inkuFont(13).foregroundStyle(.red).padding(16) }
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 14, alignment: .top), count: 2), spacing: 20) {
                        ForEach(works) { tile($0) }
                        ForEach(lanes) { lane($0).id($0.id) }
                    }
                    .padding(.horizontal, 16).padding(.top, 6).padding(.bottom, 32)
                }
                // Seen from the top of a long series, the cards of a new run would be out of sight.
                .onChange(of: run.running, initial: true) { _, running in
                    guard running, let last = lanes.last else { return }
                    withAnimation { proxy.scrollTo(last.id, anchor: .bottom) }
                }
            }
        }
        .background(InkuColor.bg)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            VStack(spacing: 0) {
                if run.seriesKey == seriesKey, let notice = run.notice { noticeRow(notice) }
                PhoneUndoTrashNotice(model: model, trashed: $trashed)
                PhoneRunBandView(model: model, status: runStatus, bands: bands) { band in
                    if band != .refining || run.seriesKey != seriesKey { onBand(band) }
                }
            }
        }
        .sheet(item: $choice) { choice in
            PhoneRefineSheet(model: model, choice: choice, series: seriesKey)
                .environment(model.display).inkuPhoneFrontText(true, textScale: display.preferences.textScale)
        }
        .task(id: reading) { await load() }
        .onChange(of: trashed) { _, trashed in
            if trashed == nil, loaded, works.isEmpty, !model.library.mutating { onClose() }
        }
    }

    /// The tiles already say what went wrong with their own run.
    private var bands: [PhoneRunBand] {
        model.phoneBands.filter { if case .refinementFailed = $0 { run.seriesKey != seriesKey } else { true } }
    }

    private func load() async {
        do {
            let read = try await model.auxiliaryDatabase().seriesWorks(key: seriesKey)
            guard !Task.isCancelled else { return }
            works = read; loaded = true; errorText = nil
            await model.loadWorkActionStates(workIDs: read.map(\.id))
        } catch {
            guard !Task.isCancelled else { return }
            errorText = model.failureMessage(error)
        }
    }

    private var topBar: some View {
        HStack {
            Button(action: onClose) { Image(systemName: "chevron.left").inkuPhoneTarget() }
                .accessibilityLabel(display.localized("戻る"))
            Spacer()
            Text(display.label("推敲", "Refine")).inkuFont(15, weight: .semibold).accessibilityAddTraits(.isHeader)
            Spacer()
            Color.clear.frame(width: 44, height: 44)
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 8)
    }

    // MARK: Cards

    private func tile(_ item: LibrarySeriesWork) -> some View {
        let work = item.item.work
        let current = work.id == currentWorkID
        let kind = item.edge?.derivationKind, change = detail(item)
        return Button { onOpen(work) } label: {
            VStack(alignment: .leading, spacing: 6) {
                picture { ArtworkThumbnail(work: work, thumbnails: model.thumbnails, fills: true) }
                    .overlay(alignment: .bottomLeading) {
                        if work.starred {
                            InkuIcon(name: .btnStarFilled).foregroundStyle(Color.yellow).shadow(radius: 1.5).padding(6)
                        }
                    }
                    .overlay {
                        if current { RoundedRectangle(cornerRadius: 9).stroke(Color.primary, lineWidth: 2).padding(-4) }
                    }
                label(kind, detail: change)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .contextMenu { menu(work) }
        .accessibilityLabel(PhoneTileTitle.spoken(starred: work.starred, Self.name(kind, display: display), change, display: display))
        .accessibilityAddTraits(current ? .isSelected : [])
    }

    private func picture<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        Color.clear.aspectRatio(1, contentMode: .fit).overlay(content: content).clipShape(RoundedRectangle(cornerRadius: 6))
    }

    private func label(_ kind: String?, detail: String?) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 5) {
                InkuIcon(name: kind.map(LineageChange.icon) ?? LineageChange.originIcon).foregroundStyle(.secondary)
                Text(Self.name(kind, display: display)).inkuFont(13).lineLimit(1)
            }
            if let detail { Text(detail).inkuFont(11).foregroundStyle(.secondary).lineLimit(2) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// What a card's work changed. A catalog and an arrangement are both 色 here; the English names are the Web's two.
    static func name(_ kind: String?, display: DisplaySettings) -> String {
        LineageView.operation(kind == "color_arrangement_change" && display.preferences.language != "en" ? "catalog_change" : kind, display: display)
    }

    /// The tools a `tool_change` gave, in the order of the sentences; a retired one has no name here.
    static func toolNames(_ edge: LineageEdge, saijiki: [SaijikiCategory], language: String) -> String? {
        guard let tools = (try? ExactJSON(data: Data(edge.metadataJSON.utf8)))?["tools"].object else { return nil }
        let words = saijiki.first { $0.id == "tezawari" }?.words ?? []
        var names: [String] = []
        for (_, tool) in tools.sorted(by: { (Int($0.key) ?? 0) < (Int($1.key) ?? 0) }) {
            guard let word = words.first(where: { $0.scoreValue == tool.string }) else { continue }
            let name = language == "ja" ? word.japanese : word.english ?? word.japanese
            if !names.contains(name) { names.append(name) }
        }
        return names.isEmpty ? nil : names.joined(separator: language == "ja" ? "・" : ", ")
    }

    private func detail(_ item: LibrarySeriesWork) -> String? {
        guard let edge = item.edge else { return nil }
        if edge.derivationKind == "tool_change" { return Self.toolNames(edge, saijiki: model.saijiki, language: display.preferences.language) }
        switch LineageChange.detail(edge.derivationKind) {
        case .none: return nil
        case .description: return LibraryWorkPresentation.title(item.item.work, untitled: display.localized("無題"))
        case .models: return model.modelDisplayName(item.item.work.stage1Model)
        case .composition: return compositionDerivationDetail(edge, display: display)
        }
    }

    @ViewBuilder private func lane(_ lane: PhoneSeriesRun.Lane) -> some View {
        if case .failed(let reason) = lane.state {
            Button { run.dismissLane(lane.id) } label: {
                VStack(alignment: .leading, spacing: 6) {
                    picture {
                        InkuColor.panel
                        Text(reason).inkuFont(12).foregroundStyle(.secondary).minimumScaleFactor(0.7).padding(10)
                    }
                    .overlay(alignment: .topTrailing) { Image(systemName: "xmark").inkuFont(12).foregroundStyle(.secondary).padding(8) }
                    label(lane.kind, detail: lane.detail)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain).disabled(run.running)
            .accessibilityHint(display.localized("閉じる"))
        } else {
            VStack(alignment: .leading, spacing: 6) {
                picture { PhoneWaitingPicture(drawing: lane.state != .waiting) }
                label(lane.kind, detail: lane.detail)
            }
            .accessibilityElement(children: .combine)
            .accessibilityValue(lane.state == .waiting ? display.label("待っている", "Waiting") : display.label("描いている", "Drawing"))
        }
    }

    // MARK: The long press

    @ViewBuilder private func menu(_ work: SavedWork) -> some View {
        let locked = model.phoneProgressIsActive || model.isBrowsingLocked || model.library.mutating
        Group {
            Button { refine(.color, work) } label: {
                Label { Text(display.label("色を変える", "Change the colors")) } icon: { InkuMenuIcon.image(.colorCatalog) }
                Text(display.label("すぐに 3 枚", "Three at once"))
            }
            Button { refine(.touch, work) } label: {
                Label { Text(display.webCopy("workActionTool", "てざわりを変える")) } icon: { InkuMenuIcon.image(.menuTool) }
                Text(display.label("すぐに 3 枚", "Three at once"))
            }
            if model.workActionState(for: work)?.canReadDescription == true {
                choose(.composition, work, display.label("構図を変える", "Change the composition"), .btnChangeComp)
                choose(.words, work, display.label("言葉を変える", "Change the words"), .tabDescribe)
                    .disabled(model.phoneNeedsReview)
                choose(.models, work, display.label("モデルを変える", "Change the model"), .drawingModel)
            }
        }.disabled(locked)
        Divider()
        Button(display.localized(work.starred ? "スターを外す" : "スターを付ける"), inkuIcon: work.starred ? .btnStarFilled : .btnStar) {
            Task { await model.library.toggleStar(work) }
        }.disabled(model.library.mutating)
        Button(display.localized("ごみ箱へ"), inkuIcon: .btnDeleteAll, role: .destructive) {
            Task { if let moved = await PhoneTrashedWorks.trash([work.id], in: model) { trashed = moved } }
        }.disabled(locked)
    }

    private func refine(_ refinement: PhoneSeriesRun.Refinement, _ work: SavedWork) {
        Task { await run.start(refinement, workID: work.id, series: seriesKey, app: model) }
    }

    private func choose(_ kind: PhoneRefineChoice.Kind, _ work: SavedWork, _ title: String, _ icon: InkuIconName) -> some View {
        Button {
            Task {
                do { choice = PhoneRefineChoice(kind: kind, work: try await model.library.fullWork(id: work.id)) }
                catch { errorText = model.failureMessage(error) }
            }
        } label: {
            Label { Text(title) } icon: { InkuMenuIcon.image(icon) }
            Text(display.label("モデルが描き直す", "The model draws it again"))
        }
    }

    // MARK: What the run says

    private func noticeRow(_ notice: PhoneSeriesRun.Notice) -> some View {
        HStack(spacing: 12) {
            Text(PhoneSeriesView.text(notice, display: display)).frame(maxWidth: .infinity, alignment: .leading)
            Button { run.dismissNotice() } label: { Image(systemName: "xmark").frame(width: 44, height: 44) }
                .buttonStyle(.plain).accessibilityLabel(display.localized("閉じる"))
        }
        .inkuFont(13).padding(.leading, 16).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
        .padding(.horizontal, 12).padding(.bottom, 8)
        .task(id: notice) {
            // Why a run ended early stays until it is closed or another run starts.
            switch notice {
            case .nothing, .allDrawn: break
            default: return
            }
            try? await Task.sleep(for: .seconds(5))
            if !Task.isCancelled, run.notice == notice { run.dismissNotice() }
        }
    }

    static func text(_ notice: PhoneSeriesRun.Notice, display: DisplaySettings) -> String {
        switch notice {
        case .nothing(.color): display.label("替えられる色がありません", "There are no colors to change")
        case .nothing(.touch): display.label("替えられる筆致がありません", "There are no touches to change")
        case .allDrawn: display.label("出し終えました", "Every option has been drawn")
        case .stopped: display.localized("停止しました")
        case .stoppedInBackground: display.localized("アプリを離れている間に、描画が止まりました。")
        case .failed(let reason): reason
        }
    }
}

/// A picture that is not there yet; the one being drawn breathes, unless motion is reduced.
private struct PhoneWaitingPicture: View {
    let drawing: Bool
    @State private var bright = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Rectangle().fill(Color.primary.opacity(drawing && (bright || reduceMotion) ? 0.18 : 0.08))
            .animation(drawing && !reduceMotion ? .easeInOut(duration: 1).repeatForever(autoreverses: true) : nil, value: bright)
            .onChange(of: drawing, initial: true) { _, drawing in bright = drawing }
    }
}
