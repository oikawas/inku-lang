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
    /// Given without its SVG, as the library lists works.
    let onOpen: (SavedWork) -> Void
    let onClose: () -> Void
    @State private var works: [LibrarySeriesWork] = []
    @State private var loaded = false
    @State private var errorText: String?
    @State private var trashed: PhoneTrashedWorks?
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
            }
        }
        .task(id: reading) { await load() }
        .onChange(of: trashed) { _, trashed in
            if trashed == nil, loaded, works.isEmpty, !model.library.mutating { onClose() }
        }
    }

    private func load() async {
        do {
            let read = try await model.auxiliaryDatabase().seriesWorks(key: seriesKey)
            guard !Task.isCancelled else { return }
            works = read; loaded = true; errorText = nil
        } catch {
            guard !Task.isCancelled else { return }
            errorText = model.failureMessage(error)
        }
    }

    private var topBar: some View {
        HStack {
            Button(action: onClose) { Image(systemName: "chevron.left").frame(width: 44, height: 44) }
                .accessibilityLabel(display.localized("戻る"))
            Spacer()
            Text(display.label("推敲", "Refine")).inkuFont(15, weight: .semibold)
            Spacer()
            Color.clear.frame(width: 44, height: 44)
        }
        .padding(.horizontal, 8)
    }

    // MARK: Cards

    private func tile(_ item: LibrarySeriesWork) -> some View {
        let work = item.item.work
        let current = work.id == currentWorkID
        return Button { onOpen(work) } label: {
            VStack(alignment: .leading, spacing: 6) {
                picture { ArtworkThumbnail(work: work, thumbnails: model.thumbnails, fills: true) }
                    .overlay(alignment: .bottomLeading) {
                        if work.starred {
                            InkuIcon(name: .btnStarFilled).foregroundStyle(Color.yellow).shadow(radius: 1.5).padding(6)
                                .accessibilityLabel(display.localized("スター"))
                        }
                    }
                    .overlay {
                        if current { RoundedRectangle(cornerRadius: 9).stroke(Color.primary, lineWidth: 2).padding(-4) }
                    }
                label(item.edge?.derivationKind, detail: detail(item))
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .contextMenu { menu(work) }
        .accessibilityAddTraits(current ? .isSelected : [])
    }

    private func picture<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        Color.clear.aspectRatio(1, contentMode: .fit).overlay(content: content).clipShape(RoundedRectangle(cornerRadius: 6))
    }

    private func label(_ kind: String?, detail: String?) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 5) {
                InkuIcon(name: kind.map(LineageChange.icon) ?? LineageChange.originIcon).foregroundStyle(.secondary)
                Text(LineageView.operation(kind, display: display)).inkuFont(13).lineLimit(1)
            }
            if let detail { Text(detail).inkuFont(11).foregroundStyle(.secondary).lineLimit(2) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func detail(_ item: LibrarySeriesWork) -> String? {
        guard let edge = item.edge else { return nil }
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
                    label(lane.kind, detail: nil)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain).disabled(run.running)
            .accessibilityHint(display.localized("閉じる"))
        } else {
            VStack(alignment: .leading, spacing: 6) {
                picture { PhoneWaitingPicture(drawing: lane.state != .waiting) }
                label(lane.kind, detail: nil)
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
