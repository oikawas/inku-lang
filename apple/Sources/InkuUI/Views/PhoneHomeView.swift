import InkuHost
import InkuPersistence
import SwiftUI

extension PhoneTrashedWorks {
    /// Every work of a series that is not in the trash yet, so that "undo" brings back these and no others.
    @MainActor static func trashSeries(_ key: String, in model: AppModel) async -> PhoneTrashedWorks? {
        guard let ids = try? await model.auxiliaryDatabase().seriesWorkIDs(key: key) else { return nil }
        return await trash(ids, in: model)
    }
}

/// The iPhone's first screen: every series once, two a row with its words, and "作る". Works, instructions, refinements
/// and the saijiki are pages over it. The work on view is the window's `LibraryPreviewModel`.
@MainActor
struct PhoneHomeView: View {
    @Bindable var model: AppModel
    let preview: LibraryPreviewModel
    /// The window has read its settings and its library.
    let ready: Bool
    /// The settings are over it. The stack's pages do not take `accessibilityHidden` from outside it.
    let covered: Bool
    let writingLocked: Bool
    let runStatus: String
    let savedWork: SavedWork?
    let scrollToTopRevision: Int
    let onCamera: () -> Void
    /// The window's exhibition of a work; nil where the app has none.
    let onExhibit: ((SavedWork) -> Void)?
    let onSettings: (SettingsSection?) -> Void

    @State private var path = PhoneRoutePath()
    @State private var order: PhoneViewingOrder?
    @State private var orderReader = PhoneViewingPageReader(starred: false)
    @State private var orderOffset = 0
    @State private var orderTotal = 0
    @State private var handoff: (workID: String, picture: CanvasPicture)?
    @State private var trashed: PhoneTrashedWorks?
    @State private var sharing = false
    @State private var preparing = false
    @State private var guideShown = false
    @State private var wordsAfterGuide = false
    @State private var cameraAfterWords = false
    @State private var examplesAfterWords = false

    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }
    private var drawing: Bool { model.phoneProgressIsActive || writingLocked }
    private var waitShown: Bool { model.phoneDrawingWait?.visible == true }

    private struct PreviewReadKey: Equatable {
        let workID: String?
        let shows: Int
        let revision: Int
    }

    var body: some View {
        NavigationStack(path: Binding(get: { path.routes }, set: setPath)) {
            home.inkuHidesNavigationBar().accessibilityHiddenWhile(covered)
                .navigationDestination(for: PhoneRoute.self) { route in
                    destination(route)
                        .navigationBarBackButtonHidden(true).inkuHidesNavigationBar().accessibilityHiddenWhile(covered)
                }
        }
        .inkuPhoneFrontText(true, textScale: display.preferences.textScale)
        .onAppear {
            library.continuous = true
            let app = model
            PhoneDrawingNotice.onOpen = { [weak app] id in app?.phoneWorkToView = id }
        }
        .task(id: PreviewReadKey(workID: preview.work?.id, shows: preview.shows,
                                 revision: library.mutationRevision(for: preview.work?.id))) { await loadPreview() }
        .onChange(of: waitShown, initial: true) { _, shown in if shown { path.showWork() } }
        // The window closes the work too: the library opened from another screen, a restore, a deletion.
        .onChange(of: preview.work != nil || waitShown) { _, shown in if !shown { path.close(.work) } }
        .onChange(of: preview.work?.id) { _, id in
            if handoff?.workID != id { handoff = nil }
            if let id { model.updatePhoneCompletion(.opened(id)) }
        }
        .onChange(of: path.routes.last == .work && preview.work?.trashed == true) { _, left in if left { leaveTrashedWork() } }
        .onChange(of: savedWork?.id) { _, _ in
            guard preview.work != nil, let savedWork else { return }
            Task {
                guard let entry = try? await library.viewingEntry(workID: savedWork.id) else { return }
                order?.insertFirst(entry, select: false)
            }
        }
        .onChange(of: ready ? model.phoneWorkToView : nil, initial: true) { _, id in if let id { view(id) } }
        .onChange(of: ready ? model.phoneSeriesToView : nil, initial: true) { _, series in
            guard let series else { return }
            model.phoneSeriesToView = nil
            path.open(.series(key: series.series, workID: series.workID))
        }
        .onChange(of: model.restorationRevision) { _, _ in
            closeWait(); path = PhoneRoutePath(); order = nil; trashed = nil
        }
        .sheet(isPresented: $guideShown, onDismiss: {
            if wordsAfterGuide { wordsAfterGuide = false; model.phoneDrawSheetShown = true }
        }) {
            PhoneDrawGuideView(model: model, purpose: .describe, onReady: { wordsAfterGuide = true }, onOpenSettings: { onSettings($0) })
                .inkuPhoneFrontText(true, textScale: display.preferences.textScale)
        }
        .sheet(isPresented: $model.phoneDrawSheetShown, onDismiss: {
            // The camera's cover would be dropped while this window is still closing.
            if cameraAfterWords { cameraAfterWords = false; onCamera() }
            if examplesAfterWords { examplesAfterWords = false; onSettings(.examples) }
        }) {
            PhoneDrawSheet(model: model, onCamera: { cameraAfterWords = true; model.phoneDrawSheetShown = false },
                           onEditExamples: { examplesAfterWords = true; model.phoneDrawSheetShown = false }, onDraw: {
                model.phoneDrawSheetShown = false
                Task { await model.drawPhoneDescription() }
            })
            .inkuPhoneFrontText(true, textScale: display.preferences.textScale)
        }
    }

    // MARK: The library

    private var home: some View {
        VStack(spacing: 0) {
            topBar
            if let error = library.errorText {
                HStack {
                    Text(error).foregroundStyle(.red).frame(maxWidth: .infinity, alignment: .leading)
                    Button(display.localized("再試行")) { Task { await library.refresh() } }.frame(minHeight: 44)
                }.inkuFont(13).padding(.horizontal, 16)
            }
            if library.works.isEmpty { empty } else { grid }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(InkuColor.bg)
        .safeAreaInset(edge: .bottom, spacing: 0) { foot }
    }

    private var topBar: some View {
        HStack(spacing: 0) {
            Button { library.starredOnly.toggle() } label: {
                barIcon(library.starredOnly ? "star.fill" : "star")
                    .foregroundStyle(library.starredOnly ? Color.yellow : Color.primary)
            }
            .accessibilityLabel(display.label("スターだけ表示", "Show only starred works"))
            .accessibilityAddTraits(library.starredOnly ? .isSelected : [])
            Spacer()
            Button { path.open(.saijiki) } label: { barIcon("book") }
                .accessibilityLabel(display.localized("歳時記"))
            Button { onSettings(nil) } label: { barIcon("slider.horizontal.3") }
                .accessibilityLabel(display.webCopy("settingsTitle", "設定"))
        }.buttonStyle(.plain).padding(.horizontal, 10)
    }

    private func barIcon(_ name: String) -> some View {
        Image(systemName: name).font(.system(size: 22)).frame(width: 46, height: 46).contentShape(Rectangle())
    }

    @ViewBuilder private var empty: some View {
        if !ready || library.awaitingRead {
            ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if library.errorText != nil {
            Spacer()
        } else {
            Text(library.starredOnly ? display.label("スターの付いた作品はありません。", "No work has a star.")
                 : display.label("「作る」から、最初の作品を描けます。", "Tap Create to paint your first work."))
                .inkuFont(14).foregroundStyle(.secondary).multilineTextAlignment(.center)
                .padding(24).frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private var grid: some View {
        ScrollViewReader { proxy in
            ScrollView {
                Color.clear.frame(height: 0).id("phone-home-top")
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12, alignment: .top), count: 2), spacing: 20) {
                    Section {
                        ForEach(library.works, id: \.id) { tile($0).id($0.id) }
                    } footer: {
                        // Made only as the end comes near, and again after each read while it stays in view.
                        if library.works.count < library.total {
                            ProgressView().frame(maxWidth: .infinity).padding(.vertical, 16)
                                .task(id: library.works.count) { await library.loadMore() }
                        }
                    }
                }.padding(.horizontal, 14).padding(.top, 12).padding(.bottom, 16)
            }
            .scrollIndicators(.hidden)
            .onChange(of: scrollToTopRevision) { _, _ in proxy.scrollTo("phone-home-top", anchor: .top) }
        }
    }

    /// The tile takes values read here, so SwiftUI rebuilds it only when what it shows changed.
    private func tile(_ work: SavedWork) -> some View {
        let count = library.seriesCounts[work.id] ?? 1
        let title = PhoneTileTitle(work, fromPhoto: model.imageWorkProvenance[work.id] != nil, display: display)
        return PhoneHomeTile(
            work: work, thumbnails: model.thumbnails, title: title,
            count: count > 1 ? display.label("\(count) 枚", "\(count)") : nil,
            spoken: PhoneTileTitle.spoken(count: count, starred: work.starred, title.text, display: display),
            menu: .init(star: display.localized(work.starred ? "スターを外す" : "スターを付ける"), refine: display.label("推敲", "Refine"),
                        share: display.localized("共有"), trash: display.localized("ごみ箱へ"),
                        canStar: !library.mutating, canRefine: !drawing && !model.isBrowsingLocked, canShare: !sharing,
                        canTrash: !drawing && !model.isBrowsingLocked && !library.mutating),
            locked: model.isBrowsingLocked,
            onOpen: { open(work) }, onStar: { Task { await library.toggleStar(work) } },
            onRefine: { openSeries(of: work) }, onShare: { share(work) }, onTrash: { trashSeries(of: work) })
            .equatable()
    }

    private var foot: some View {
        VStack(spacing: 0) {
            PhoneUndoTrashNotice(model: model, trashed: $trashed)
            Button(action: make) {
                Text(display.label("作る", "Create")).modifier(PhoneMainButtonLabel(height: 58, padding: 34))
            }
            .buttonStyle(.plain).disabled(drawing || preparing)
            .shadow(color: .black.opacity(0.3), radius: 12, y: 6)
            .padding(.bottom, 10)
            PhoneRunBandView(model: model, status: runStatus, onOpen: model.openPhoneBand)
        }
        .frame(maxWidth: .infinity).padding(.top, 32)
        .background {
            LinearGradient(stops: [.init(color: InkuColor.bg.opacity(0), location: 0), .init(color: InkuColor.bg, location: 0.75)],
                           startPoint: .top, endPoint: .bottom)
                .ignoresSafeArea().allowsHitTesting(false)
        }
    }

    /// Asked when pressed, so that a sign-in or a key changed meanwhile counts.
    private func make() {
        preparing = true
        Task {
            defer { preparing = false }
            let available = await model.phoneDrawingAvailability()
            var facts = PhoneDrawState.Facts()
            facts.hasConnection = available.hasConnection; facts.keyMissing = available.keyMissing
            facts.chatGPTSelected = available.chatGPT; facts.signedIn = available.signedIn
            facts.modelAvailable = available.available
            facts.activeRun = drawing; facts.needsReview = model.phoneNeedsReview
            switch PhoneDrawState.resolve(facts).makeTarget {
            case .guide: guideShown = true
            case .review: model.phoneReviewShown = true
            case .words: model.phoneDrawSheetShown = true
            case .unavailable: break
            }
        }
    }

    private func trashSeries(of work: SavedWork) {
        Task {
            if let moved = await PhoneTrashedWorks.trashSeries(library.seriesKeys[work.id] ?? work.id, in: model) { trashed = moved }
        }
    }

    private func share(_ work: SavedWork) {
        guard !sharing, !work.trashed else { return }
        sharing = true
        Task {
            defer { sharing = false }
            do {
                let artifact = try await model.preparePhoneShareCard(workID: work.id)
                _ = try await InkuPhoneShare.presentPNG(artifact.data, named: artifact.name)
            } catch { model.errorText = model.failureMessage(error) }
        }
    }

    // MARK: The pages

    private func setPath(_ routes: [PhoneRoute]) {
        path = PhoneRoutePath(routes)
        if !routes.contains(.work) { closeWait(); if preview.work != nil { preview.close() } }
    }

    private func close(_ route: PhoneRoute) {
        var next = path
        next.close(route)
        setPath(next.routes)
    }

    private func closeWait() {
        if let wait = model.phoneDrawingWait, wait.visible { wait.visible = false }
    }

    @ViewBuilder private func destination(_ route: PhoneRoute) -> some View {
        switch route {
        // The work's own page has its own edge: while ▶ is over it, a swipe closes only that.
        case .work: workPage.background { Color.black.ignoresSafeArea() }.inkuAllowsLandscape()
        case .instructions(let section):
            if let work = preview.work {
                PhoneInstructionsView(model: model, work: work, section: section, onSaijiki: { path.open(.saijiki) },
                                      onClose: { close(route) })
                    .phoneBackEdge { close(route) }
            }
        case .series(let key, let workID): seriesPage(key, workID, onBack: { close(route) }).phoneBackEdge { close(route) }
        case .saijiki: SaijikiView(model: model, onPhoneClose: { close(route) }).phoneBackEdge { close(route) }
        }
    }

    @ViewBuilder private var workPage: some View {
        if let wait = model.phoneDrawingWait, wait.visible {
            PhoneDrawingWaitView(model: model, wait: wait, onClose: { close(.work) }, onPrevious: {
                if preview.work != nil { closeWait() }
                else if let entry = library.viewingEntries.first {
                    Task {
                        guard let work = try? await library.fullWork(id: entry.workID), wait.visible else { return }
                        startOrder(at: entry)
                        preview.show(work)
                        closeWait()
                    }
                }
            }, onRetry: {
                if wait.photo == nil { close(.work) }
                model.retryPhoneDrawing()
            }, onReview: {
                close(.work)
                model.phoneReviewShown = true
            }, onFinish: { work, _, picture in
                guard wait.visible else { return }
                handoff = (work.id, picture)
                Task {
                    await show(work)
                    wait.visible = false
                    PhoneDrawingNotice.finishPicture()
                    PhoneDrawingNotice.requestPermission()
                }
            })
            .id(ObjectIdentifier(wait))
            .phoneBackEdge { close(.work) }
        } else if let work = preview.work, !work.svg.isEmpty {
            PhoneWorkPage(model: model, work: work, runStatus: runStatus,
                          handoffPicture: handoff.flatMap { $0.workID == work.id ? $0.picture : nil },
                          onBack: { close(.work) }, onMove: move,
                          onInstructions: { path.open(.instructions(section: $0)) },
                          onSeries: { openSeries(of: work) }, onShare: share, onBand: model.openPhoneBand, onSaved: show,
                          onExhibit: onExhibit)
        } else {
            // A work of the list has no picture until its record is read.
            VStack(spacing: 0) {
                HStack {
                    Button { close(.work) } label: { barIcon("chevron.left") }.accessibilityLabel(display.localized("戻る"))
                    Spacer()
                }.buttonStyle(.plain).padding(.horizontal, 6)
                Spacer()
                if let error = preview.errorText {
                    Text(error).inkuFont(14).padding(24)
                    Button(display.localized("再試行")) { Task { await loadPreview() } }.frame(minHeight: 44)
                }
                Spacer()
            }.frame(maxWidth: .infinity, maxHeight: .infinity).foregroundStyle(.white)
                .phoneBackEdge { close(.work) }
        }
    }

    private func seriesPage(_ key: String, _ workID: String, onBack: @escaping () -> Void) -> some View {
        PhoneSeriesView(model: model, seriesKey: key, currentWorkID: workID, runStatus: runStatus, onOpen: openFromSeries,
                        onBand: model.openPhoneBand, onClose: onBack)
    }

    private func openSeries(of work: SavedWork) {
        if let key = library.seriesKeys[work.id] { path.open(.series(key: key, workID: work.id)); return }
        Task {
            guard let entry = try? await library.viewingEntry(workID: work.id) else { return }
            path.open(.series(key: entry.series, workID: work.id))
        }
    }

    private func openFromSeries(_ work: SavedWork) {
        // A tile's work comes without its picture; read here, the page opens with it.
        Task { await show((try? await library.fullWork(id: work.id)) ?? work) }
    }

    // MARK: The work on view

    private func loadPreview() async {
        await preview.loadAnnotation(using: { id in
            try await model.auxiliaryDatabase().libraryAnnotation(id: id)
        }, readWork: { id in try await model.auxiliaryDatabase().work(id: id) })
    }

    private func open(_ work: SavedWork) {
        guard !model.isBrowsingLocked else { return }
        startOrder(at: .init(series: library.seriesKeys[work.id] ?? work.id, workID: work.id))
        preview.show(work)
        path.showWork()
    }

    /// A finished drawing or a work of a series; the order it was opened from stays.
    private func show(_ work: SavedWork) async {
        let entry = (try? await library.viewingEntry(workID: work.id)) ?? .init(series: work.id, workID: work.id)
        if order == nil || preview.work == nil { startOrder(at: entry) }
        order?.insertFirst(entry, select: true)
        preview.show(work)
        path.showWork()
    }

    /// The band, the notification and the review name a work by its id.
    private func view(_ id: String) {
        model.updatePhoneCompletion(.opened(id))
        model.phoneDrawSheetShown = false
        Task {
            if let work = try? await library.fullWork(id: id), !work.trashed {
                await show(work)
                closeWait()
                PhoneDrawingNotice.requestPermission()
            }
            if model.phoneWorkToView == id { model.phoneWorkToView = nil }
        }
    }

    /// The listed series, read further as the last is passed. A series saved a moment ago may not be listed yet.
    private func startOrder(at entry: PhoneViewingOrder.Entry) {
        let listed = library.viewingEntries
        orderReader = PhoneViewingPageReader(starred: library.starredOnly)
        orderOffset = listed.count; orderTotal = library.total
        order = PhoneViewingOrder(entries: listed.contains { $0.series == entry.series } ? listed : [entry] + listed, current: entry)
    }

    private func move(_ delta: Int) {
        Task {
            guard var next = order, let current = next.currentID else { return }
            let shown = preview.work?.id
            if delta < 0, next.ids.first == current, let wait = model.phoneDrawingWait, wait.running {
                wait.visible = true
                return
            }
            if delta > 0, next.ids.last == current, orderOffset < orderTotal {
                let reader = orderReader
                do {
                    let page = try await reader.page(database: model.auxiliaryDatabase(), offset: orderOffset, limit: LibraryModel.continuousChunk)
                    guard preview.work?.id == shown, orderReader == reader else { return }
                    orderOffset += page.entries.count; orderTotal = page.total
                    next.append(page.entries)
                } catch { model.errorText = error.localizedDescription; return }
            }
            next.move(delta)
            order = next
            await showOrdered()
        }
    }

    private func showOrdered() async {
        guard let id = order?.currentID else { close(.work); return }
        guard id != preview.work?.id else { return }
        do {
            let work = try await library.fullWork(id: id)
            guard order?.currentID == id, preview.work != nil else { return }
            preview.show(work)
        } catch { model.errorText = error.localizedDescription }
    }

    /// The work on view went to the trash from its series: the newest one left there takes its place, or the next series.
    private func leaveTrashedWork() {
        guard let work = preview.work else { return }
        Task {
            // The order may name a newer work of the series than the one on view.
            guard let series = try? await library.viewingEntry(workID: work.id).series else { return }
            let left = try? await model.auxiliaryDatabase().seriesWorkIDs(key: series).last
            guard preview.work?.id == work.id else { return }
            if let left { order?.insertFirst(.init(series: series, workID: left), select: true) }
            else if let listed = order?.entries.first(where: { $0.series == series }) { order?.remove(listed.workID) }
            await showOrdered()
        }
    }
}

/// One series of the iPhone's library: its newest work, how many it has, and its words. It is given values and compares
/// them, so a change elsewhere in the library rebuilds no tile and no menu while the library scrolls.
@MainActor
private struct PhoneHomeTile: View, Equatable {
    struct Menu: Equatable {
        let star: String, refine: String, share: String, trash: String
        let canStar: Bool, canRefine: Bool, canShare: Bool, canTrash: Bool
    }
    let work: SavedWork
    let thumbnails: ArtworkThumbnails
    let title: PhoneTileTitle
    /// nil for a series of one work.
    let count: String?
    /// The count is a bare number in English and the star is a picture, so VoiceOver has words of its own.
    let spoken: String
    let menu: Menu
    let locked: Bool
    let onOpen: () -> Void
    let onStar: () -> Void
    let onRefine: () -> Void
    let onShare: () -> Void
    let onTrash: () -> Void

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.work == rhs.work && lhs.thumbnails === rhs.thumbnails && lhs.title == rhs.title && lhs.count == rhs.count
            && lhs.spoken == rhs.spoken && lhs.menu == rhs.menu && lhs.locked == rhs.locked
    }

    var body: some View {
        Button(action: onOpen) {
            VStack(alignment: .leading, spacing: 8) {
                picture
                Text(title.text).inkuFont(13.4, design: .serif).lineSpacing(4).lineLimit(2)
                    .foregroundStyle(title.isWords ? .primary : .secondary)
                    .multilineTextAlignment(.leading).frame(maxWidth: .infinity, alignment: .leading)
            }.contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(locked)
        .contextMenu {
            Button(menu.star, action: onStar).disabled(!menu.canStar)
            Button(menu.refine, action: onRefine).disabled(!menu.canRefine)
            Button(menu.share, action: onShare).disabled(!menu.canShare)
            Button(menu.trash, role: .destructive, action: onTrash).disabled(!menu.canTrash)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(spoken)
    }

    private var picture: some View {
        Color.clear.aspectRatio(1, contentMode: .fit)
            .overlay { ArtworkThumbnail(work: work, thumbnails: thumbnails, fills: true) }
            .clipShape(RoundedRectangle(cornerRadius: 6))
            .overlay(alignment: .bottomLeading) {
                if work.starred {
                    // One flattened picture with its shadow, not one drawn offscreen on each frame of a scroll.
                    Image(systemName: "star.fill").font(.system(size: 16)).foregroundStyle(Color.yellow)
                        .shadow(radius: 1.5).padding(7).drawingGroup()
                }
            }
            .overlay(alignment: .bottomTrailing) {
                if let count {
                    Text(count).inkuFont(10.5).monospacedDigit().foregroundStyle(.white)
                        .padding(.horizontal, 9).padding(.vertical, 2)
                        .background(.black.opacity(0.66), in: Capsule()).padding(7)
                }
            }
            .background { if count != nil { sheet(0.28).offset(x: 4, y: -4) } }
            .background { if count != nil { sheet(0.16).offset(x: 8, y: -8) } }
    }

    /// A work behind the newest one, opaque so that the two do not show through each other.
    private func sheet(_ ink: Double) -> some View {
        RoundedRectangle(cornerRadius: 6).fill(InkuColor.bg)
            .overlay { RoundedRectangle(cornerRadius: 6).fill(Color.primary.opacity(ink)) }.padding(1)
    }
}
