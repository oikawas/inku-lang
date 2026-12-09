import InkuHost
import InkuPersistence
import SwiftUI

/// Where the iPhone library's scroll stands. Only a change of this is reported, not every scrolled point: a report
/// per frame, or a marker that a lazy stack let go reading as the top, rebuilt the whole library while it scrolled
/// (device trace 2026-11-28).
private enum PhoneScrollEdge: Equatable {
    case scrolled, top, pulled
}

/// Whether a finger is dragging the iPhone library's scroll. It is not view state, so a phase change alone redraws
/// nothing.
@MainActor
private final class PhoneScrollTouch {
    var dragging = false
}

private extension View {
    /// Applied to the listing's `ScrollView`. A finger pulling 20pt past the top shows the search (step 2 R4: a quick
    /// short pull opens it). The bounce of a flick back to the top is not a pull: a library of a few screens reaches
    /// its top at nearly every upward flick, and the search row coming and going there shifted the whole listing.
    @ViewBuilder func phoneLibraryScrollTracking(enabled: Bool, atTop: Binding<Bool>, touch: PhoneScrollTouch,
                                                 onPull: @escaping () -> Void) -> some View {
        if enabled {
            onScrollPhaseChange { _, phase in touch.dragging = phase == .interacting }
                .onScrollGeometryChange(for: PhoneScrollEdge.self) { geometry in
                    let pulled = -(geometry.contentOffset.y + geometry.contentInsets.top)
                    return pulled >= 20 ? .pulled : pulled >= -1 ? .top : .scrolled
                } action: { _, edge in
                    let top = edge != .scrolled
                    if atTop.wrappedValue != top { atTop.wrappedValue = top }
                    if edge == .pulled && touch.dragging { onPull() }
                }
        } else { self }
    }
}

@MainActor
struct LibrarySelectionPresentation {
    let display: DisplaySettings
    let selectedIDs: Set<String>
    var selectTitle: String { display.webCopy("historySelectAll", fallback: "すべて選択") }
    var clearDisabled: Bool { selectedIDs.isEmpty }
}

/// The library as Web `HistoryManager.svelte` (Build1162) lays it out: a heading row, a tool row, then the
/// listing with the preview column beside it. The thumbnail grid holds as many complete rows as fit and pages
/// instead of scrolling. The owner shows it over the whole window and passes `onClose`.
@MainActor
struct LibraryView: View {
    @Bindable var model: AppModel
    @Bindable var preview: LibraryPreviewModel
    @Environment(\.inkuTextScale) private var textScale
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    let onWorkAction: (SavedWork, String) -> Void
    var writingLocked = false
    /// Web `onClose` ("制作に戻る"). The button is shown only when the owner can close the library.
    var onClose: (() -> Void)? = nil
    var onSelectionExport: ([String], String) -> Void = { _, _ in }
    var onImportWorkPack: () -> Void = {}
    /// The iPhone's library tab (ios-app step 7b).
    var phoneLayout = false
    var onPhoneCreate: () -> Void = {}
    var onPhoneCamera: () -> Void = {}
    var onPhoneDrawSettings: (SettingsSection) -> Void = { _ in }
    var onPhoneDrawDetails: () -> Void = {}
    var onPhoneSettings: () -> Void = {}
    /// The header's New (2026-12-09 A1): the Mac's ⌘N, which empties the creation fields and opens them.
    var onPhoneNewWork: () -> Void = {}
    var phoneNewWorkEnabled = true
    var phoneRunStatus = ""
    var phoneScrollToTopRevision = 0
    var phoneSavedWork: SavedWork? = nil
    var phoneRefinementResult: SavedWork? = nil
    var onPhoneViewerAction: (SavedWork, String) -> Void = { _, _ in }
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
    /// The iPhone's 選択: a tap toggles a work's selection instead of opening it, as in Photos.
    @State private var phoneSelecting = false
    @State private var phoneDrawSheet = false
    @State private var phoneDrawGuideSheet = false
    /// The draw sheet opens once the guide has gone: a sheet shown while another closes is dropped.
    @State private var phoneDrawAfterGuide = false
    @State private var phoneDrawGuide: PhoneDrawGuide?
    @State private var phoneViewerControls = true
    @State private var phonePictureHandoff: (workID: String, picture: CanvasPicture)?
    @State private var phoneDrawFacts = PhoneDrawState.Facts()
    @State private var phoneSearchVisible = false
    @State private var phoneSearchHasDraft = false
    @State private var phoneScrollAtTop = true
    @State private var phoneScrollTouch = PhoneScrollTouch()
    @State private var phoneScrolledVisit: Int?
    @State private var phoneGroupLoadingVisit: Int?
    @State private var phoneOrder: PhoneViewingOrder?
    @State private var phoneOrderQuery: LibraryQuery?
    @State private var phoneOrderOffset = 0
    @State private var phoneOrderTotal = 0
    @State private var phoneShareInProgress = false
    /// The long-press menu's instructions (2026-12-09): the sheet the viewer's menu opens.
    @State private var phoneInstructionsWork: SavedWork?
    @State private var phoneRefineWork: SavedWork?
    @State private var phonePendingAction: (SavedWork, String)?
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }
    private var naming: ModelNaming { ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language) }
    private var writingDisabled: Bool { model.isBusy || writingLocked }
    private var hasFilters: Bool {
        !library.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || library.starredOnly || library.revisionOnly || library.modelFilter != nil
    }
    private var visibleIDs: [String] {
        if phoneLayout && library.grouping == .description {
            return library.groups.flatMap {
                DescriptionLibraryGroup.orderedIDs(members: library.groupMembers[$0.id] ?? [], records: library.descriptionCompositions,
                                                   order: library.descriptionOrder)
            }
        }
        if phoneLayout && library.grouping == .lineage {
            return library.groups.flatMap { group in
                let members = library.groupMembers[group.id]?.map(\.id) ?? []
                if library.layout != .list { return members }
                return [group.representative.id] + (library.expandedGroups.contains(group.id) ? members : [])
            }
        }
        return library.isGrouped
            ? library.groups.flatMap { library.groupMembers[$0.id]?.map(\.id) ?? [$0.representative.id] }
            : library.workIDs
    }
    /// Web `lineageGroupPageSize` (HistoryManager.svelte:326).
    private static let lineageGroupPageSize = 8

    var body: some View {
        Group {
            if phoneLayout {
                // iPhone (ios-app step 7b): a work opens as its own page, the preview's contents on the whole
                // width; going back closes the preview. The page turns with the phone.
                phoneNavigation.inkuPhoneFrontText(true, textScale: textScale)
            } else {
                surface
            }
        }
        .background(LibraryChrome.panel2)
        .task(id: PreviewReadKey(workID: preview.work?.id, shows: preview.shows,
                                 revision: library.mutationRevision(for: preview.work?.id))) {
            await loadPreview()
        }
        .task(id: model.providerSettingsRevision) { providers = await model.hostSettings().providers }
        .task(id: "\(model.providerSettingsRevision):\(model.drawDefaults["describe"]?.models.stage1 ?? ""):\(phoneLayout)") {
            // Revision 0 is before the start reads the connections: an empty list there is not "no connection".
            guard phoneLayout, model.providerSettingsRevision > 0 else { return }
            let state = await model.phoneDrawingAvailability()
            phoneDrawFacts.hasConnection = state.hasConnection; phoneDrawFacts.keyMissing = state.keyMissing
            phoneDrawFacts.chatGPTSelected = state.chatGPT; phoneDrawFacts.signedIn = state.signedIn
            phoneDrawFacts.modelAvailable = state.available
            phoneDrawGuide = await model.phoneDrawGuide(purpose: .describe)
        }
        .sheet(isPresented: $phoneDrawGuideSheet, onDismiss: {
            if phoneDrawAfterGuide { phoneDrawAfterGuide = false; phoneDrawSheet = true }
        }) {
            // The typed text stays in `model.phoneDrawText`; ready opens the draw sheet with it.
            PhoneDrawGuideView(model: model, purpose: .describe, onReady: { phoneDrawAfterGuide = true }, onOpenSettings: onPhoneDrawSettings)
                .inkuPhoneFrontText(true, textScale: textScale)
        }
        .sheet(isPresented: $phoneDrawSheet) {
            PhoneDrawSheet(model: model, onDetails: { phoneDrawSheet = false; onPhoneDrawDetails() }, onDraw: {
                phoneDrawSheet = false
                Task { await model.drawPhoneDescription() }
            })
            .inkuPhoneFrontText(true, textScale: textScale)
        }
        .task(id: visibleIDs) { await model.loadWorkActionStates(workIDs: visibleIDs) }
        .onAppear { applyGroupedPageSize() }
        // The iPhone's timeline scrolls through every work; the iPad and the Mac keep their pages.
        .onChange(of: phoneLayout, initial: true) { _, phone in library.continuous = phone }
        .onChange(of: library.isGrouped) { _, _ in applyGroupedPageSize() }
        .onChange(of: phoneScrollAtTop) { _, atTop in
            if phoneLayout && !atTop && library.query.isEmpty && !phoneSearchHasDraft { phoneSearchVisible = false }
        }
        .onChange(of: phoneSavedWork?.id) { _, _ in
            guard phoneLayout, preview.work != nil, let work = phoneSavedWork else { return }
            phoneOrder?.insertFirst(work.id, select: false)
        }
        .onChange(of: model.phoneWorkToView, initial: true) { _, id in
            guard phoneLayout, let id else { return }
            viewPhoneDrawing(id)
        }
        .onChange(of: preview.work?.id, initial: true) { _, id in
            guard phoneLayout else { return }
            if phonePictureHandoff?.workID != id { phonePictureHandoff = nil }
            if let id { model.updatePhoneCompletion(.opened(id)) }
        }
        .onChange(of: phoneRefinementResult?.id) { _, _ in
            guard phoneLayout, preview.work != nil, let work = phoneRefinementResult else { return }
            phoneOrder?.insertFirst(work.id, select: true)
            preview.show(work)
        }
        .sheet(isPresented: Binding(get: { phoneInstructionsWork != nil }, set: { if !$0 { phoneInstructionsWork = nil } })) {
            if let work = phoneInstructionsWork {
                PhoneWorkInstructions(model: model, work: work).inkuPhoneFrontText(phoneLayout, textScale: textScale)
            }
        }
        .sheet(isPresented: Binding(get: { phoneRefineWork != nil }, set: { if !$0 { phoneRefineWork = nil } }), onDismiss: {
            if let (work, action) = phonePendingAction {
                phonePendingAction = nil
                if preview.work != nil {
                    Task {
                        do { onPhoneViewerAction(try await library.fullWork(id: work.id), action) }
                        catch { model.errorText = error.localizedDescription }
                    }
                } else { performWorkAction(work, action) }
            }
        }) {
            if let work = phoneRefineWork {
            NavigationStack {
                List { SavedWorkRefinementActions(model: model, work: work, onAction: { target, action in
                    phonePendingAction = (target, action); phoneRefineWork = nil
                }, writingLocked: writingDisabled) }
                .navigationTitle(display.webCopy("historyPreviewRefine", "推敲する"))
                .toolbar { ToolbarItem(placement: .cancellationAction) { Button(display.localized("閉じる")) { phoneRefineWork = nil } } }
            }.inkuPhoneFrontText(phoneLayout, textScale: textScale)
            }
        }
        .inkuOnEscape { onClose?() }
        .libraryDeletionAlert($deletion, model: model, writingDisabled: writingDisabled) { await reconcilePhoneRemoval($0) }
    }

    private var phonePath: Binding<[String]> {
        Binding(get: { preview.work == nil && model.phoneDrawingWait?.visible != true ? [] : ["viewer"] },
                set: { if $0.isEmpty { closePhoneDrawingWait(); preview.close() } })
    }

    private var phoneNavigation: some View {
        NavigationStack(path: phonePath) {
            surface
                .inkuHidesNavigationBar()
                .inkuPhoneTabBarHidden()
                .navigationDestination(for: String.self) { _ in
                    phoneDestination.inkuInlineNavigationTitle().inkuAllowsLandscape().inkuPhoneTabBarHidden()
                }
        }.inkuPhoneTabBarHidden()
    }

    /// The heading, the tools, the status and the listing; beside them the preview on the Mac and the iPad.
    private var surface: some View {
        VStack(spacing: 0) {
            if phoneLayout {
                phoneHeader.padding(.vertical, 8).padding(.horizontal, 12)
                Divider()
                if library.isGrouped { pager.padding(.vertical, 5) }
                if phoneSearchVisible || !library.query.isEmpty { phoneSearchRow }
            } else {
                head.padding(.vertical, 9).padding(.horizontal, 12)
                Divider()
                tools.padding(.vertical, 7).padding(.horizontal, 12)
                Divider()
            }
            statusRows
            if phoneLayout && model.hasActiveRun && ["description", "image"].contains(model.activeSingleInputMode ?? "") {
                Text(display.label("描いています", "Drawing"))
                    .inkuFont(14, weight: .semibold).frame(maxWidth: .infinity, alignment: .leading)
                    .padding(12).background(InkuColor.panel)
            }
            HStack(spacing: 0) {
                listing.frame(maxWidth: .infinity, maxHeight: .infinity)
                if preview.work != nil && !phoneLayout {
                    Divider()
                    previewContent.frame(minWidth: 280, idealWidth: 360, maxWidth: 360, maxHeight: .infinity)
                }
            }
            // The pull that shows the search and the scroll that hides it are read from the scroll itself
            // (`phoneLibraryScrollTracking`, `onChange(of: phoneScrollAtTop)`); a drag gesture over the listing ran with
            // every scroll and fought it.
            .simultaneousGesture(TapGesture().onEnded {
                if phoneLayout && phoneSearchVisible && library.query.isEmpty && !phoneSearchHasDraft { phoneSearchVisible = false }
            })
            if phoneLayout {
                if let id = model.phoneCompletionID {
                    PhoneDrawingCompletionRow(display: display) { viewPhoneDrawing(id) }
                }
                phoneFooter
            }
        }
    }

    private var phoneRunRow: some View {
        PhoneRunStatusRow(model: model, status: phoneRunStatus, onOpen: openPhoneRun)
    }

    private func openPhoneRun() {
        if let wait = model.phoneDrawingWait, wait.running { wait.visible = true }
        else { onPhoneCreate() }
    }

    private func closePhoneDrawingWait() {
        model.phoneDrawingWait?.visible = false
    }

    @ViewBuilder private var phoneDestination: some View {
        if let wait = model.phoneDrawingWait, wait.visible {
            PhoneDrawingWaitView(model: model, wait: wait, onClose: {
                closePhoneDrawingWait()
                preview.close()
            }, onPrevious: {
                if preview.work != nil { closePhoneDrawingWait() }
                else if let id = visibleIDs.first {
                    Task {
                        guard let work = try? await library.fullWork(id: id), wait.visible else { return }
                        phoneOrder = PhoneViewingOrder(ids: visibleIDs, currentID: id)
                        phoneOrderQuery = nil
                        preview.show(work)
                        closePhoneDrawingWait()
                    }
                }
            }, onRetry: {
                closePhoneDrawingWait(); preview.close()
                model.clearPhoneDrawFailure()
                phoneDrawSheet = true
            }, onReview: {
                closePhoneDrawingWait(); preview.close()
                model.openPhonePendingReview()
                onPhoneCreate()
            }, onFinish: { work, controls, picture in
                guard wait.visible else { return }
                phonePictureHandoff = (work.id, picture)
                showPhoneDrawing(work, controls: controls)
                wait.visible = false
                PhoneDrawingNotice.finishPicture()
            })
        } else {
            phoneViewer
        }
    }

    private func viewPhoneDrawing(_ id: String) {
        model.updatePhoneCompletion(.opened(id))
        Task {
            guard let work = try? await library.fullWork(id: id) else {
                if model.phoneWorkToView == id { model.phoneWorkToView = nil }
                return
            }
            showPhoneDrawing(work, controls: true)
            if model.phoneWorkToView == id { model.phoneWorkToView = nil }
        }
    }

    private func showPhoneDrawing(_ work: SavedWork, controls: Bool) {
        phoneViewerControls = controls
        if phoneOrder == nil || preview.work == nil {
            phoneOrder = PhoneViewingOrder(ids: visibleIDs, currentID: work.id)
            phoneOrderQuery = nil
        }
        phoneOrder?.insertFirst(work.id, select: true)
        preview.show(work)
        model.updatePhoneCompletion(.opened(work.id))
    }

    private var phoneSearchRow: some View {
        HStack {
            searchField
            Button { library.query = ""; phoneSearchHasDraft = false; phoneSearchVisible = false } label: {
                Text(display.localized("キャンセル")).frame(minWidth: 44, minHeight: 44)
            }
        }.padding(8)
    }

    private func showPhoneSearch() {
        guard phoneLayout, !phoneSearchVisible else { return }
        withAnimation { phoneSearchVisible = true }
    }

    private var phoneHeader: some View {
        Group {
            if dynamicTypeSize.isAccessibilitySize { phoneHeaderContents(vertical: true) }
            else {
                // ViewThatFits measures each at its ideal width; the row it keeps then takes the whole width, so its
                // spacer puts the buttons at the right end (2026-12-09 A1; a fixed size kept them beside the picker).
                ViewThatFits(in: .horizontal) {
                    phoneHeaderContents(vertical: false)
                    phoneHeaderContents(vertical: true)
                }
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
            .disabled(library.mutating || model.isBrowsingLocked)
    }

    private func phoneHeaderContents(vertical: Bool) -> some View {
        @Bindable var library = library
        let layout = vertical ? AnyLayout(VStackLayout(alignment: .leading, spacing: 4)) : AnyLayout(HStackLayout(spacing: 10))
        return layout {
            if library.isTrash {
                Text(display.localized("ごみ箱")).font(.headline)
                if !vertical { Spacer() }
                if !phoneSelecting { Button { phoneSelecting = true } label: { Text(display.localized("選択")).frame(minWidth: 44, minHeight: 44) } }
                Button {
                    if phoneSelecting { phoneSelecting = false } else { library.isTrash = false }
                    library.selectedIDs.removeAll()
                } label: { Text(display.localized("完了")).frame(minWidth: 44, minHeight: 44) }
            } else if phoneSelecting {
                Text(display.label("\(library.selectedIDs.count) 件を選択", "\(library.selectedIDs.count) selected"))
                if !vertical { Spacer() }
                Button { phoneSelecting = false; library.selectedIDs.removeAll() } label: { Text(display.localized("完了")).frame(minWidth: 44, minHeight: 44) }
            } else {
                if vertical {
                    VStack(alignment: .leading, spacing: 0) {
                        Button { library.starredOnly = false } label: {
                            Label(display.label("すべて", "All"), systemImage: library.starredOnly ? "circle" : "checkmark.circle.fill")
                                .frame(minHeight: 44)
                        }
                        Button { library.starredOnly = true } label: {
                            Label(display.label("スター", "Starred"), systemImage: library.starredOnly ? "checkmark.circle.fill" : "circle")
                                .frame(minHeight: 44)
                        }
                    }
                } else {
                    Picker(display.webCopy("historyFilterLabel", "絞り込み"), selection: $library.starredOnly) {
                        Text(display.label("すべて", "All")).tag(false)
                        Text(display.label("スター", "Starred")).tag(true)
                    }.pickerStyle(.segmented).frame(minWidth: 150, maxWidth: 230, minHeight: 44)
                }
                LibraryLoadingIndicator(library: library)
                if !vertical { Spacer(minLength: 0) }
                // 2026-12-09 A1: filter, New, the library's actions and the settings at the right end, also when the
                // header stacks for large text.
                HStack(spacing: 0) {
                    phoneFilterMenu
                    Button(action: onPhoneNewWork) { InkuIcon(name: .btnNew).frame(width: 44, height: 44) }
                        .accessibilityLabel(display.webCopy("clearInputBtn", "新規作成"))
                        .disabled(!phoneNewWorkEnabled)
                    phoneActionsMenu
                    Button(action: onPhoneSettings) { Image(systemName: "gearshape").font(.title3).frame(width: 44, height: 44) }
                        .accessibilityLabel(display.webCopy("settingsTitle", "設定"))
                }.frame(maxWidth: vertical ? .infinity : nil, alignment: .trailing)
            }
        }
    }

    /// The header's filter button (2026-12-09 A1): what narrows or orders the listing. Filled while the revision
    /// marks or a model narrow it (`LibraryModel.filterMenuNarrows`).
    private var phoneFilterMenu: some View {
        @Bindable var library = library
        return Menu {
            Section(countText) {
                Toggle(isOn: $library.revisionOnly) { InkuMenuIcon.label(display.webCopy("historyForRevisionOnly", "推敲マークのみ"), .btnRefine) }
                // I-773: the model filter, a picker of its own in this menu (the author, 12-08).
                LibraryModelFilterPicker(library: library, display: display, displayName: naming.displayName).pickerStyle(.menu)
            }
            Picker(display.localized("順序"), selection: $library.order) {
                Text(display.localized("新しい順")).tag(LibraryOrder.newest)
                Text(display.localized("古い順")).tag(LibraryOrder.oldest)
            }
            Picker(display.webCopy("historyGrouping", "まとめ方"), selection: $library.grouping) {
                Text(display.webCopy("historyChronologicalMode", "時系列")).tag(LibraryModel.Grouping.timeline)
                Text(display.webCopy("historyLineageMode", "系譜ごと")).tag(LibraryModel.Grouping.lineage)
                Text(display.webCopy("historyDescriptionMode", "記述ごと")).tag(LibraryModel.Grouping.description)
            }
            if library.grouping == .description {
                Picker(display.webCopy("historyDescriptionOrder", "並べ方"), selection: $library.descriptionOrder) {
                    Text(display.webCopy("historyOrderComposition", "構図")).tag(DescriptionOrder.composition)
                    Text(display.webCopy("historyOrderModel", "モデル")).tag(DescriptionOrder.model)
                    Text(display.webCopy("historyOrderChronological", "時系列")).tag(DescriptionOrder.chronological)
                }
            }
            Picker(display.webCopy("historyDisplayFormat", "表示形式"), selection: $library.layout) {
                Text(display.webCopy("historyThumbsTab", "サムネイル")).tag(LibraryLayout.grid)
                Text(display.webCopy("historyListTab", "リスト")).tag(LibraryLayout.list)
            }
        } label: {
            Image(systemName: library.filterMenuNarrows ? "line.3.horizontal.decrease.circle.fill" : "line.3.horizontal.decrease.circle")
                .font(.title3).frame(width: 44, height: 44)
        }
        .accessibilityLabel(display.webCopy("historyFilterLabel", "絞り込み"))
    }

    /// The header's "…" (2026-12-09 A1): the library's own actions, the filters having moved to `phoneFilterMenu`.
    private var phoneActionsMenu: some View {
        Menu {
            Button(display.localized("選択")) { phoneSelecting = true }
            Button(display.label("ごみ箱 (\(library.trashTotal))", "Trash (\(library.trashTotal))")) { library.isTrash = true; phoneSelecting = false }
            Button(display.label("作品パックを取り込む", "Import work pack"), inkuIcon: .libImportPack, action: onImportWorkPack)
            Button(display.localized("更新")) { Task { await library.refresh() } }
        } label: { Image(systemName: "ellipsis.circle").font(.title3).frame(width: 44, height: 44) }
            .accessibilityLabel(display.localized("ライブラリの操作"))
    }

    @ViewBuilder private var phoneFooter: some View {
        if phoneSelecting {
            if model.phoneProgressIsActive { phoneRunRow }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    Button { library.selectVisible() } label: { InkuIconLabel(icon: .btnSelectAll, title: display.webCopy("historySelectAll", "すべて選択")) }
                        .disabled(visibleIDs.isEmpty)
                    Button(display.webCopy("historyClearSelection", "すべて解除")) { library.selectedIDs.removeAll() }
                        .disabled(library.selectedIDs.isEmpty)
                    selectionActions
                }.buttonStyle(LibraryGhostButtonStyle()).padding(10)
            }.disabled(library.mutating || model.isBrowsingLocked)
        } else if model.phoneProgressIsActive {
            phoneRunRow
        } else {
            HStack(spacing: 12) {
                Button(action: phoneDrawAction) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(phoneDrawMessage).foregroundStyle(.secondary)
                        if phoneDrawState != .empty && phoneDrawState != .editing && phoneDrawState != .stopped {
                            Text(phoneDrawActionTitle)
                        }
                    }.frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).contentShape(Rectangle())
                }.buttonStyle(.plain)
                Button(action: onPhoneCamera) { InkuIcon(name: .btnCamera).frame(width: 44, height: 44) }
                    .accessibilityLabel(display.localized("カメラ"))
            }.padding(14).background(RoundedRectangle(cornerRadius: 16).fill(InkuColor.panel))
                .overlay(RoundedRectangle(cornerRadius: 16).stroke(InkuColor.border2))
                .padding(.horizontal, 12).padding(.vertical, 8)
        }
    }

    private var phoneDrawState: PhoneDrawState {
        var facts = phoneDrawFacts
        facts.activeRun = model.phoneProgressIsActive
        facts.drawing = ["description", "image"].contains(model.activeSingleInputMode ?? "")
        facts.needsReview = model.phoneNeedsReview
        facts.candidate = model.previewWork != nil
        facts.stoppedInBackground = model.phoneBackgroundStopped
        facts.failed = model.phoneDrawFailure != nil || model.errorText != nil
        return PhoneDrawState.resolve(facts)
    }

    private var phoneDrawMessage: String {
        switch phoneDrawState {
        case .noConnection, .keyMissing, .signIn, .modelUnavailable:
            if let guide = phoneDrawGuide, !guide.ready { return guide.problemSentence(display) }
            return display.label("まだ描けません", "Not ready to draw yet")
        case .needsReview: return display.localized("確かめることがあります。")
        case .candidate: return display.localized("保存していない候補があります。")
        case .stoppedInBackground: return display.localized("アプリを離れている間に、描画が止まりました。")
        case .failed: return model.phoneDrawFailure ?? model.errorText ?? ""
        default: return model.phoneDrawText.isEmpty ? display.webCopy("inputSectionHint", "短い文で、表現したいものを入力。") : model.phoneDrawText
        }
    }

    private var phoneDrawActionTitle: String {
        switch phoneDrawState {
        case .noConnection, .keyMissing, .signIn, .modelUnavailable: return display.label("直す", "Fix")
        case .needsReview, .candidate: return display.label("開く", "Open")
        case .stoppedInBackground, .failed: return display.label("再試行", "Retry")
        default: return display.label("描く", "Draw")
        }
    }

    private func phoneDrawAction() {
        switch phoneDrawState {
        case .noConnection, .keyMissing, .signIn, .modelUnavailable: phoneDrawGuideSheet = true
        case .needsReview: model.openPhonePendingReview(); onPhoneCreate()
        case .candidate: onPhoneCreate()
        case .stoppedInBackground, .failed: model.clearPhoneDrawFailure(); phoneDrawSheet = true
        case .empty, .editing, .stopped: phoneDrawSheet = true
        default: break
        }
    }

    // MARK: Heading (Web .modal-head)

    @ViewBuilder private var head: some View {
        if phoneLayout {
            // iPhone (ios-app step 7b): the heading's tabs and the pager are wider than the phone, so each is a row
            // that slides sideways inside the screen instead of widening the whole tab.
            VStack(alignment: .leading, spacing: 7) {
                phoneRow { headLeft }
                phoneRow { headActions }
            }
            .disabled(library.mutating || model.isBrowsingLocked)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) { headLeft; Spacer(minLength: 8); headActions }
                VStack(alignment: .leading, spacing: 7) { headLeft; HStack { Spacer(minLength: 0); headActions } }
            }
            .disabled(library.mutating || model.isBrowsingLocked)
        }
    }

    /// One iPhone row that keeps the screen's width and slides sideways when its contents are wider.
    private func phoneRow<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        ScrollView(.horizontal, showsIndicators: false) { content() }
            .frame(maxWidth: .infinity, alignment: .leading)
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    }

    private var headLeft: some View {
        HStack(spacing: 8) {
            Text(display.webCopy("historyLibraryTitle", fallback: "ライブラリ"))
                .inkuFont(15, weight: .light).tracking(0.75).fixedSize()
            controlGroup(display.webCopy("historyDisplayFormat", fallback: "表示形式")) {
                LibrarySegments(options: [
                    (LibraryLayout.grid, .libThumbs, display.webCopy("historyThumbsTab", fallback: "サムネイル"),
                     display.tooltip("作品をサムネイルで並べます", serverKey: "tooltipHistoryThumbsTab")),
                    (LibraryLayout.list, .libList, display.webCopy("historyListTab", fallback: "リスト"),
                     display.tooltip("保存情報を一覧表で見比べます", serverKey: "tooltipHistoryListTab")),
                ], selection: Binding(get: { library.layout == .list ? .list : .grid }, set: { library.layout = $0 }))
            }
            controlGroup(display.webCopy("historyGrouping", fallback: "まとめ方")) {
                LibrarySegments(options: [
                    (LibraryModel.Grouping.timeline, .libChronological, display.webCopy("historyChronologicalMode", fallback: "時系列"),
                     display.tooltip("系譜をまたいで、新しい順に並べます", serverKey: "tooltipHistoryChronological")),
                    (LibraryModel.Grouping.lineage, .btnLineageVertical, display.webCopy("historyLineageMode", fallback: "系譜ごと"),
                     display.tooltip(library.layout == .grid ? "2作品以上の系譜を、起点から世代順に並べます。単独作品は時系列で表示できます。" : "同じ系譜の作品をまとめて表示します。",
                                     serverKey: "tooltipHistoryLineageGrouped")),
                    (LibraryModel.Grouping.description, .tabDescribe, display.webCopy("historyDescriptionMode", fallback: "記述ごと"),
                     display.tooltip("同じ記述の作品を、画の型ごとの列にまとめます（番号と出典の違いは見ません）", serverKey: "tooltipHistoryDescriptionGrouped")),
                ], selection: Binding(get: { library.grouping }, set: { library.grouping = $0 }))
            }
            if library.grouping == .description {
                controlGroup(display.webCopy("historyDescriptionOrder", fallback: "並べ方")) {
                    LibrarySegments(options: [
                        (DescriptionOrder.composition, nil, display.webCopy("historyOrderComposition", fallback: "構図"),
                         display.tooltip("記述の中の作品を、画の型ごとの列に並べます", serverKey: "tooltipHistoryOrderComposition")),
                        (DescriptionOrder.model, nil, display.webCopy("historyOrderModel", fallback: "モデル"),
                         display.tooltip("記述の中の作品を、描画のモデルごとの列に並べます（作品の多いモデルが左）", serverKey: "tooltipHistoryOrderModel")),
                        (DescriptionOrder.chronological, nil, display.webCopy("historyOrderChronological", fallback: "時系列"),
                         display.tooltip("記述の中の作品を、新しい順に列を分けず並べます", serverKey: "tooltipHistoryOrderChronological")),
                    ], selection: Binding(get: { library.descriptionOrder }, set: { library.descriptionOrder = $0 }))
                }
            }
            Text(countText).inkuFont(12).monospacedDigit().foregroundStyle(.secondary).lineLimit(1).fixedSize()
            LibraryLoadingIndicator(library: library)
        }
    }

    private func controlGroup<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        HStack(spacing: 5) {
            Text(title).inkuFont(12).foregroundStyle(.secondary).fixedSize()
            content()
        }
    }

    private var countText: String {
        if library.grouping == .description {
            return "\(library.total) " + display.webCopy("historyDescriptionGroups", fallback: "記述")
                + (library.layout == .grid ? display.webCopy("historyDescriptionGroupsDerivedOnly", fallback: "（2 件以上描いた記述と選択作品の記述）") : "")
        }
        if library.isGrouped {
            // The thumbnail tab lists the lineages with a derivation (minimum two works) and the opened work's.
            return "\(library.total) " + display.webCopy("historyLineageGroups", fallback: "系譜")
                + (library.layout == .grid ? display.webCopy("historyLineageGroupsDerivedOnly", fallback: "（派生のある系譜と選択作品の系譜）") : "")
        }
        if library.continuous { return "\(library.works.count) / \(library.total)" }
        return library.total == 0 ? "0 / 0" : "\(library.shownFrom)-\(library.shownTo) / \(library.total)"
    }

    private var headActions: some View {
        HStack(spacing: 8) {
            // The continuous timeline has no pages; a lineage view still turns its eight.
            if !library.continuous || library.isGrouped { pager }
            if let onClose {
                Button(display.webCopy("historyLibraryReturn", fallback: "制作に戻る")) { onClose() }
                    .buttonStyle(LibraryGhostButtonStyle())
                    .inkuTooltip(display.tooltip("制作に戻る", serverKey: "historyLibraryReturn"), placement: .bottom)
            }
        }
    }

    private var pager: some View { LibraryPager(library: library, display: display) }

    // MARK: Tools (Web .history-tools)

    @ViewBuilder private var tools: some View {
        if phoneLayout {
            VStack(alignment: .leading, spacing: 7) {
                phoneRow { toolGroup }
                searchField
            }
            .disabled(library.mutating || model.isBrowsingLocked)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 10) { toolGroup; Spacer(minLength: 8); searchField }
                VStack(alignment: .leading, spacing: 7) { toolGroup; searchField }
            }
            .disabled(library.mutating || model.isBrowsingLocked)
        }
    }

    private var toolGroup: some View {
        @Bindable var library = library
        return HStack(spacing: 8) {
            if phoneLayout && !library.isGrouped {
                // Photos' 選択 / 完了: 完了 ends selecting and drops the selection.
                Button(display.localized(phoneSelecting ? "完了" : "選択")) {
                    if phoneSelecting { library.selectedIDs.removeAll() }
                    phoneSelecting.toggle()
                }
                .buttonStyle(LibraryGhostButtonStyle())
            }
            LibraryDisabledWhileLoading(library: library, disabled: visibleIDs.isEmpty) {
                Button { library.selectVisible() } label: {
                    InkuIconLabel(icon: .btnSelectAll, title: LibrarySelectionPresentation(display: display, selectedIDs: library.selectedIDs).selectTitle)
                }
                .buttonStyle(LibraryGhostButtonStyle())
            }
            .inkuTooltip(display.tooltip("このページの作品をすべて選択します", serverKey: "tooltipHistorySelectAll"), placement: .bottom)
            Button(display.webCopy("historyClearSelection", fallback: "すべて解除")) { library.selectedIDs.removeAll() }
                .buttonStyle(LibraryGhostButtonStyle())
                .disabled(LibrarySelectionPresentation(display: display, selectedIDs: library.selectedIDs).clearDisabled)
                .inkuTooltip(display.tooltip("すべてのページで作品の選択を解除します", serverKey: "tooltipHistoryClearSelection"), placement: .bottom)
            HStack(spacing: 4) {
                Text(display.webCopy("historyFilterLabel", fallback: "絞り込み")).inkuFont(12).foregroundStyle(.tertiary).fixedSize()
                filterButton(display.webCopy("historyStarredOnly", fallback: "スターのみ"), icon: library.starredOnly ? .btnStarFilled : .btnStar,
                             isOn: $library.starredOnly,
                             tooltip: display.tooltip("スターを付けた作品だけに絞ります", serverKey: "tooltipHistoryStarredOnly"))
                filterButton(display.webCopy("historyForRevisionOnly", fallback: "推敲マークのみ"), icon: .btnRefine,
                             isOn: $library.revisionOnly,
                             tooltip: display.tooltip("推敲の印を付けた作品に絞り込みます。", serverKey: "tooltipHistoryForRevisionOnly"))
                LibraryModelFilterMenu(library: library, display: display, displayName: naming.displayName)
                    .inkuTooltip(display.tooltip("選んだモデルを使った作品だけを表示します。", serverKey: "tooltipHistoryModelFilter"), placement: .bottom, wide: true)
            }
            .padding(.leading, 10)
            .overlay(alignment: .leading) { Rectangle().fill(LibraryChrome.border).frame(width: 1) }
            Button(display.label("ごみ箱 (\(library.trashTotal))", "trash (\(library.trashTotal))")) { library.isTrash.toggle() }
                .buttonStyle(LibraryGhostButtonStyle(active: library.isTrash))
                .inkuTooltip(display.tooltip("ごみ箱の作品を表示・復元できます。", serverKey: "tooltipHistoryTrashView"), placement: .bottom)
            Button(action: onImportWorkPack) { InkuIconLabel(icon: .libImportPack, title: display.label("作品パックを取り込む", "Import work pack")) }
                .buttonStyle(LibraryGhostButtonStyle())
            selectionActions
            Picker(display.localized("順序"), selection: $library.order) {
                Text(display.localized("新しい順")).tag(LibraryOrder.newest)
                Text(display.localized("古い順")).tag(LibraryOrder.oldest)
            }
            .labelsHidden().pickerStyle(.menu).fixedSize().controlSize(.small)
            .inkuTooltip(tip("保存日時の順序を切り替えます。"), placement: .bottom)
            LibraryDisabledWhileLoading(library: library, disabled: false) {
                Button { Task { await library.refresh() } } label: { Image(systemName: "arrow.clockwise") }
                    .buttonStyle(LibraryGhostButtonStyle())
                    .accessibilityLabel(display.localized("更新"))
            }
            .inkuTooltip(tip("ライブラリを読み直します。"), placement: .bottom)
        }
    }

    private func filterButton(_ title: String, icon: InkuIconName, isOn: Binding<Bool>, tooltip: String) -> some View {
        LibraryFilterButton(title: title, icon: icon, isOn: isOn)
            .inkuTooltip(tooltip, placement: .bottom)
    }

    @ViewBuilder private var selectionActions: some View {
        if library.isTrash {
            Button(display.webCopy("historyRestoreSelected", fallback: "選択復元")) { Task { await library.restore() } }
                .buttonStyle(LibraryGhostButtonStyle())
                .disabled(library.selectedIDs.isEmpty || writingDisabled)
                .inkuTooltip(display.tooltip("選択した作品をごみ箱から戻します", serverKey: "tooltipHistoryRestoreSelected"), placement: .bottom)
            Button { deletion = LibraryDeletion(ids: library.selectedIDs.sorted()) } label: {
                InkuIconLabel(icon: .btnDeleteAll, title: display.webCopy("historyPermanentDelete", fallback: "完全削除"))
            }
                .buttonStyle(LibraryGhostButtonStyle(danger: true))
                .disabled(library.selectedIDs.isEmpty || writingDisabled)
                .inkuTooltip(display.tooltip("選択した作品を完全に削除します。元に戻せません", serverKey: "tooltipHistoryPermanentDelete"), placement: .bottom)
            Menu {
                Button(display.localized("ごみ箱を空にする"), role: .destructive) { deletion = LibraryDeletion(ids: [], empty: true) }
                    .disabled(library.trashTotal == 0)
            } label: { Image(systemName: "ellipsis") }
                .inkuBorderlessMenu(hideIndicator: true, includingIOS: true).fixedSize()
                .accessibilityLabel(display.localized("ごみ箱の操作"))
                .disabled(writingDisabled)
        } else {
            let exportIDs = library.selectedIDs.sorted()
            SavedWorkExportMenu(model: model, count: exportIDs.count,
                                title: display.webCopy("exportLabel", "書き出す"), includesWorkPack: true,
                                librarySelectionStyle: phoneLayout) { action in
                onSelectionExport(exportIDs, action)
            }.disabled(exportIDs.isEmpty || writingDisabled)
            Button { deletion = LibraryDeletion(ids: library.selectedIDs.sorted(), movesToTrash: true) } label: {
                // HistoryManager.svelte:1106 `.bulk-trash`: `btn-delete-all` and the count, 4 apart.
                HStack(spacing: 4) {
                    InkuIcon(name: .btnDeleteAll)
                    if !library.selectedIDs.isEmpty { Text("\(library.selectedIDs.count)").monospacedDigit() }
                }
            }
            .buttonStyle(LibraryGhostButtonStyle(minWidth: 38))
            .disabled(library.selectedIDs.isEmpty || writingDisabled)
            .accessibilityLabel(display.webCopy("historyMoveToTrash", fallback: "選択削除"))
            .inkuTooltip(display.tooltip("選択した作品をごみ箱へ移します。あとで戻せます", serverKey: "tooltipHistoryMoveToTrash"), placement: .bottom)
        }
    }

    /// Web 0f579f3d8: drawn like the history strip's search (the same field, so the same box, type size and clear
    /// button), its outside label becoming the placeholder and the label its spoken name. What it matches is unchanged.
    private var searchField: some View {
        @Bindable var library = library
        let placeholder = display.webCopy("historySearchPlaceholder", "記述・ハッシュ・作品ID")
        let label = display.webCopy("historySearchLabel", "検索（記述 / ハッシュ値 / 作品ID）")
        return Group {
            // HistoryManager.svelte:1090-1097: the field and its "×" inside one box.
            InkuClearableSearchField(value: $library.query, placeholder: placeholder, label: label, display: display,
                                     onCancel: phoneLayout ? { phoneSearchVisible = false; phoneSearchHasDraft = false; library.query = "" } : onClose,
                                     onDraftChange: { if phoneLayout { phoneSearchHasDraft = $0 } },
                                     onSearch: { library.query = $0 })
        }
        // Web `.history-search`: flex 0 1 22rem, at least 10rem.
        // iPhone (ios-app step 7b): the whole width of the screen.
        .frame(minWidth: 130, idealWidth: 286, maxWidth: phoneLayout ? .infinity : 286)
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(library.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? InkuColor.border2 : Color.accentColor))
        .inkuTooltip(display.webCopy("historySearchHint", "ハッシュ値と作品IDは全体か先頭部分、ハッシュ値は下位4桁でも検索できます。"), focus: .text)
    }

    // MARK: Status rows (Web .history-selection-status, .history-selection-reset)

    @ViewBuilder private var statusRows: some View {
        if !phoneLayout && !library.selectedIDs.isEmpty {
            Text(display.label("選択 \(library.selectedIDs.count)件", "\(library.selectedIDs.count) selected"))
                .inkuFont(12).foregroundStyle(Color.accentColor)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.horizontal, 12)
            Divider()
        }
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
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 16) {
                        phoneScrollMarker
                        ForEach(library.groups) { group in
                            DescriptionLibraryGroup(model: model, group: group, members: library.groupMembers[group.id] ?? [],
                                records: library.descriptionCompositions, naming: naming, order: library.descriptionOrder,
                                onOpen: { work in if !(phoneLayout && phoneSelecting) { openInWorkTab(work) } }, onPreview: { work in
                                    if phoneLayout && phoneSelecting { library.toggleSelection(work.id) } else { openWork(work) }
                                }, selecting: phoneLayout && phoneSelecting,
                                contextMenu: phoneLayout ? { AnyView(workMenu($0)) } : nil)
                        }
                    }.padding(12)
                }
                .phoneLibraryScrollTracking(enabled: phoneLayout, atTop: $phoneScrollAtTop, touch: phoneScrollTouch, onPull: showPhoneSearch)
                .onChange(of: phoneScrollToTopRevision) { _, _ in proxy.scrollTo("phone-library-top", anchor: .top) }
                .onChange(of: library.focusRequest?.visit, initial: true) { _, _ in scrollPhoneToGroupedWork(proxy) }
                .onChange(of: phoneGroupedWorkIDs, initial: true) { _, _ in scrollPhoneToGroupedWork(proxy) }
            }
        } else if library.isGrouped {
            lineageList
        } else if library.layout == .list {
            // A table on the iPhone's width shows its first column only (the check, screen check 2026-11-13).
            if phoneLayout { phoneList } else { alignedList }
        } else if phoneLayout {
            phoneGrid
        } else {
            thumbGrid
        }
    }

    // MARK: iPhone (2026-11-13, "写真アプリのように全件スクロール表示")

    /// Square tiles, three to a row with 2pt between, newest first; the whole timeline scrolls and the next works are
    /// read as the end comes near (`LibraryModel.continuous`). A tap opens the work's page, or in selecting toggles
    /// its selection; a long press gives the card's menu.
    private var phoneGrid: some View {
        ScrollViewReader { proxy in
            ScrollView {
                phoneScrollMarker
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 3), spacing: 2) {
                    Section {
                        ForEach(library.works, id: \.id) { work in
                            phoneTile(work).id(work.id)
                        }
                    } footer: { moreWorksFooter }
                }
            }
            .phoneLibraryScrollTracking(enabled: true, atTop: $phoneScrollAtTop, touch: phoneScrollTouch, onPull: showPhoneSearch)
            .onChange(of: phoneScrollToTopRevision) { _, _ in proxy.scrollTo("phone-library-top", anchor: .top) }
            .onChange(of: library.focusRequest?.visit, initial: true) { _, _ in scrollPhoneToFocusedWork(proxy) }
            .onChange(of: library.workIDsRevision, initial: true) { _, _ in scrollPhoneToFocusedWork(proxy) }
        }
    }

    /// The iPhone's list: one row a work, the picture beside its title, date and models; the same taps, menu and
    /// selecting as the tiles.
    private var phoneList: some View {
        ScrollViewReader { proxy in
            ScrollView {
                phoneScrollMarker
                LazyVStack(spacing: 0) {
                    Section {
                        ForEach(library.works, id: \.id) { work in
                            phoneRow(work).id(work.id)
                            Divider().padding(.leading, 80)
                        }
                    } footer: { moreWorksFooter }
                }
            }
            .phoneLibraryScrollTracking(enabled: true, atTop: $phoneScrollAtTop, touch: phoneScrollTouch, onPull: showPhoneSearch)
            .onChange(of: phoneScrollToTopRevision) { _, _ in proxy.scrollTo("phone-library-top", anchor: .top) }
            .onChange(of: library.focusRequest?.visit, initial: true) { _, _ in scrollPhoneToFocusedWork(proxy) }
            .onChange(of: library.workIDsRevision, initial: true) { _, _ in scrollPhoneToFocusedWork(proxy) }
        }
    }

    private func scrollPhoneToFocusedWork(_ proxy: ScrollViewProxy) {
        guard let request = library.focusRequest, phoneScrolledVisit != request.visit,
              library.works.contains(where: { $0.id == request.workID }) else { return }
        phoneScrolledVisit = request.visit
        Task { @MainActor in proxy.scrollTo(request.workID, anchor: .center) }
    }

    private var phoneGroupedWorkIDs: [String] {
        library.groups.flatMap { library.groupMembers[$0.id]?.map(\.id) ?? [] }
    }

    private func scrollPhoneToGroupedWork(_ proxy: ScrollViewProxy) {
        guard phoneLayout, let request = library.focusRequest, phoneScrolledVisit != request.visit else { return }
        if phoneGroupedWorkIDs.contains(request.workID) {
            phoneScrolledVisit = request.visit
            Task { @MainActor in proxy.scrollTo(request.workID, anchor: .center) }
            return
        }
        // The anchored lineage starts this page, but its first read may contain only the first 100 works.
        guard library.grouping == .lineage, !library.loading, phoneGroupLoadingVisit != request.visit,
              let group = library.groups.first,
              (library.groupMembers[group.id]?.count ?? 0) < (library.groupMemberTotals[group.id] ?? 0) else { return }
        phoneGroupLoadingVisit = request.visit
        Task { @MainActor in
            defer { if phoneGroupLoadingVisit == request.visit { phoneGroupLoadingVisit = nil } }
            while library.focusRequest?.visit == request.visit, library.grouping == .lineage,
                  !phoneGroupedWorkIDs.contains(request.workID) {
                let count = library.groupMembers[group.id]?.count ?? 0
                guard count < (library.groupMemberTotals[group.id] ?? 0) else { break }
                await library.loadGroup(root: group.id, append: true)
                guard (library.groupMembers[group.id]?.count ?? 0) > count else { break }
            }
            if library.focusRequest?.visit == request.visit, phoneGroupedWorkIDs.contains(request.workID) {
                phoneScrolledVisit = request.visit
                proxy.scrollTo(request.workID, anchor: .center)
            }
        }
    }

    @ViewBuilder private var phoneScrollMarker: some View {
        if phoneLayout {
            // The anchor that ↑ scrolls back to; the position itself is read by `phoneLibraryScrollTracking`.
            Color.clear.frame(height: 0).id("phone-library-top")
        }
    }

    /// The row takes values read here, so SwiftUI rebuilds it only when what it shows changed (`PhoneLibraryRow`).
    private func phoneRow(_ work: SavedWork) -> some View {
        let selected = library.selectedIDs.contains(work.id)
        return PhoneLibraryRow(
            work: work, thumbnails: model.thumbnails, display: display, title: model.workPresentationTitle(work),
            date: Date(timeIntervalSince1970: Double(work.at) / 1000).formatted(date: .numeric, time: .shortened),
            modelLines: modelLines.lines(for: work, providers: providers, stageProvider: model.stageDefaultProviderID,
                                         language: display.preferences.language),
            selected: selected, selecting: phoneSelecting,
            forRevision: library.annotation(for: work.id).forRevision,
            locked: model.isBrowsingLocked,
            onTap: { if phoneSelecting { library.toggleSelection(work.id) } else { openWork(work) } },
            menu: phoneMenu(work, selected: selected))
            .equatable()
    }

    /// Read the next works while this row is on screen; again after each read, as long as it stays in view. It is the
    /// footer of the lazy grid or stack, so it is made only as the end comes near (SWIFT_SPEC.ja.md: 「スクロールで終わりに近づく
    /// と次の120件を足す」). Outside them it was made with the scroll view, and an 825-work library either read no more
    /// at the end or read every work at once (step 1a, A2, on the simulator).
    @ViewBuilder private var moreWorksFooter: some View {
        if library.continuous && library.works.count < library.total {
            ProgressView()
                .frame(maxWidth: .infinity).padding(.vertical, 16)
                .task(id: library.works.count) { await library.loadMore() }
        }
    }

    /// The tile takes values read here, so SwiftUI rebuilds it only when what it shows changed (`PhoneLibraryTile`).
    private func phoneTile(_ work: SavedWork) -> some View {
        let selected = library.selectedIDs.contains(work.id)
        return PhoneLibraryTile(
            work: work, thumbnails: model.thumbnails, title: model.workPresentationTitle(work),
            selected: selected,
            forRevision: library.annotation(for: work.id).forRevision,
            locked: model.isBrowsingLocked,
            onTap: { if phoneSelecting { library.toggleSelection(work.id) } else { openWork(work) } },
            menu: phoneMenu(work, selected: selected))
            .equatable()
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
            modelLines: modelLines.lines(for: work, providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language,
                                         compactName: .modelShortName),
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
                        Button { deletion = LibraryDeletion(ids: [row.work.id], movesToTrash: true) } label: { Image(systemName: "trash") }
                            .buttonStyle(.borderless)
                            .accessibilityLabel(display.localized("ごみ箱に移動"))
                            .disabled(library.mutating || writingDisabled)
                    }
                    Menu { workMenu(row.work) } label: { Image(systemName: "ellipsis") }
                        .inkuBorderlessMenu(hideIndicator: true, includingIOS: true).fixedSize()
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
        let emptyLineage = phoneLayout && !hasFilters && !library.isTrash && library.grouping == .lineage && library.layout == .grid
        return ContentUnavailableView {
            Label(emptyLineage ? display.label("表示できる系譜がありません", "No lineages to show") : display.localized(hasFilters ? "一致する作品がありません" : library.isTrash ? "ごみ箱は空です" : "ライブラリに作品がありません"),
                  systemImage: library.isTrash ? "trash" : "square.grid.2x2")
        } description: {
            Text(emptyLineage ? display.label("派生のある系譜はまだありません。", "There are no lineages with derived works yet.") : phoneLayout && !hasFilters && !library.isTrash
                 ? display.label("下の欄から、最初の作品を描けます。", "Paint your first work from the box below.")
                 : display.localized(hasFilters ? "検索や印の条件を変えてください。" : library.isTrash
                                         ? "ごみ箱へ移した作品をここから戻せます。" : "制作画面で保存した作品がここに表示されます。"))
        } actions: {
            if hasFilters {
                Button(display.localized("検索条件を解除")) {
                    library.query = ""; library.starredOnly = false; library.revisionOnly = false; library.modelFilter = nil
                }
            } else if !library.isTrash && !phoneLayout {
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
                    phoneScrollMarker
                    ForEach(library.groups) { group in groupCard(group) }
                }
                .padding(.top, 10).padding(.horizontal, 12).padding(.bottom, 16)
            }
            .phoneLibraryScrollTracking(enabled: phoneLayout, atTop: $phoneScrollAtTop, touch: phoneScrollTouch, onPull: showPhoneSearch)
            .onChange(of: phoneScrollToTopRevision) { _, _ in proxy.scrollTo("phone-library-top", anchor: .top) }
            .onChange(of: library.focusRequest?.visit, initial: true) { _, _ in scrollPhoneToGroupedWork(proxy) }
            .onChange(of: phoneGroupedWorkIDs, initial: true) { _, _ in scrollPhoneToGroupedWork(proxy) }
            .onChange(of: library.loading) { _, _ in scrollPhoneToGroupedWork(proxy) }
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
                    LibraryClickButton(preview: { phoneOpenOrSelect(group.representative.work) },
                                       open: { openThumbnail(group.representative.work) }) {
                        ArtworkThumbnail(work: group.representative.work, thumbnails: model.thumbnails).frame(width: 56, height: 56)
                    }
                    .buttonStyle(.plain)
                    .inkuTooltip(display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle"))
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(model.groupRepresentativeTitle(group.representative.work))
                        .inkuFont(12, weight: .semibold).lineLimit(phoneLayout ? nil : 1)
                    Text(groupSummary(group)).inkuFont(10).foregroundStyle(.tertiary).lineLimit(phoneLayout ? nil : 1)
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
            LibraryClickButton(preview: { phoneOpenOrSelect(work) }, open: { openThumbnail(work) }) {
                VStack(alignment: .leading, spacing: 4) {
                    ArtworkThumbnail(work: work, thumbnails: model.thumbnails)
                        .aspectRatio(82.0 / 58.0, contentMode: .fit)
                        .frame(maxWidth: .infinity, maxHeight: 110)
                    Text(model.workPresentationTitle(work))
                        .inkuFont(10).foregroundStyle(.secondary).lineLimit(phoneLayout ? nil : 1)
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
                Menu { workMenu(work) } label: { Image(systemName: "ellipsis") }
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
            LibraryClickButton(preview: { phoneOpenOrSelect(work) }, open: { openThumbnail(work) }) {
                HStack(spacing: 8) {
                    ArtworkThumbnail(work: work, thumbnails: model.thumbnails).frame(width: 48, height: 48)
                    Text(model.workPresentationTitle(work))
                        .inkuFont(10).foregroundStyle(.secondary).lineLimit(phoneLayout ? nil : 1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }.contentShape(Rectangle())
            }
            .buttonStyle(.plain).disabled(model.isBrowsingLocked)
            .inkuTooltip(display.tooltip("作品プレビュー", serverKey: "historyPreviewTitle"))
            LibraryWorkMarks(model: model, work: work, spacing: 4).disabled(writingDisabled)
            Menu { workMenu(work) } label: { Image(systemName: "ellipsis") }
                .inkuBorderlessMenu(hideIndicator: true)
                .fixedSize().accessibilityLabel(display.localized("作品の操作"))
        }
        .inkuFont(12)
        .padding(5)
        .modifier(LibraryCardSurface(current: library.selectedIDs.contains(work.id) || model.selectedWorkID == work.id, cornerRadius: 4))
        .contextMenu { workMenu(work) }
    }

    // MARK: Actions

    private func phoneOpenOrSelect(_ work: SavedWork) {
        if phoneLayout && phoneSelecting { library.toggleSelection(work.id) } else { openWork(work) }
    }

    private func openWork(_ work: SavedWork) {
        guard !model.isBrowsingLocked else { return }
        guard phoneLayout else { preview.show(work); return }
        phoneViewerControls = true
        let ids = visibleIDs
        // The continuous timeline's works are the query's first works in its order, so the viewer opens on them at
        // once and reads the rest from there as it is sent past the last (`movePhoneViewer`), instead of reading up
        // to 1000 ids before it opens (step 1a, A9).
        if library.continuous && !library.isGrouped {
            phoneOrderQuery = library.filter
            phoneOrderOffset = ids.count
            phoneOrderTotal = library.total
        } else {
            phoneOrderQuery = nil
        }
        phoneOrder = PhoneViewingOrder(ids: ids, currentID: work.id)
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
                await model.selectWork(saved)
                guard model.selectedWorkID == saved.id, !model.isBrowsingLocked else { return }
                onClose?()
                NotificationCenter.default.post(name: .inkuOpenSection, object: "create", userInfo: ["workID": saved.id])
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
                await model.selectWork(saved); await library.loadLineage(work: saved)
                onClose?()
                NotificationCenter.default.post(name: .inkuOpenSection, object: "lineage", userInfo: ["workID": saved.id])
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

    /// On the iPhone only the menu's values are made here; its buttons are built in `PhoneWorkMenu`'s own body, not in
    /// the body of every tile and row that scrolls into view (step 1a, 2026-11-28: the Build 437 trace had a third of
    /// `PhoneLibraryTile.body` in this menu).
    @ViewBuilder private func workMenu(_ work: SavedWork) -> some View {
        if phoneLayout {
            phoneMenu(work, selected: library.selectedIDs.contains(work.id))
        } else {
            LibraryWorkMenu(model: model, work: work, writingDisabled: writingDisabled, actions: menuActions)
        }
    }

    private var phoneMenuState: PhoneLibraryTileMenuState {
        PhoneLibraryTileMenuState(writingDisabled: writingDisabled, mutating: library.mutating, sharing: phoneShareInProgress,
                                  language: display.preferences.language, textScale: display.preferences.textScale)
    }

    private func phoneMenu(_ work: SavedWork, selected: Bool) -> PhoneWorkMenu {
        PhoneWorkMenu(model: model, work: work, selected: selected, locked: model.isBrowsingLocked, state: phoneMenuState,
                      actions: phoneMenuActions)
    }

    private var phoneMenuActions: PhoneWorkMenuActions {
        PhoneWorkMenuActions(
            openInWorkTab: openInWorkTab, share: sharePhoneWork, refine: { phoneRefineWork = $0 }, openLineage: openLineage,
            instructions: { work in Task { if let full = try? await library.fullWork(id: work.id) { phoneInstructionsWork = full } } },
            perform: performWorkAction, delete: { deletion = $0 })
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

    @ViewBuilder private var phoneViewer: some View {
        if let work = preview.work {
            PhoneWorkViewer(model: model, work: work, isTrash: work.trashed || library.isTrash,
                writingLocked: writingDisabled, sharing: phoneShareInProgress, runStatus: phoneRunStatus,
                onClose: { preview.close() }, onMove: { movePhoneViewer($0) },
                onFirst: { movePhoneViewerToBoundary(first: true) }, onLast: { movePhoneViewerToBoundary(first: false) },
                onRun: openPhoneRun, onShare: sharePhoneWork, onRefine: { phoneRefineWork = $0 },
                onAction: performWorkAction,
                onLineage: openLineage, onCreate: { work in openInCreate(work) },
                onDelete: { work, permanent in
                    if work.trashed && !permanent {
                        Task { await library.restore(ids: [work.id]); await reconcilePhoneRemoval([work.id]) }
                    } else { deletion = LibraryDeletion(ids: [work.id], movesToTrash: !permanent) }
                }, initialControls: phoneViewerControls,
                onCompletedDrawing: model.phoneCompletionID.map { id in { viewPhoneDrawing(id) } },
                handoffPicture: phonePictureHandoff.flatMap { $0.workID == work.id ? $0.picture : nil })
        }
    }

    private func movePhoneViewer(_ delta: Int) {
        Task { @MainActor in
            guard var order = phoneOrder, let current = order.currentID else { return }
            if delta < 0, order.ids.first == current, let wait = model.phoneDrawingWait, wait.running {
                wait.visible = true
                return
            }
            if delta > 0, order.ids.last == current, let query = phoneOrderQuery, phoneOrderOffset < phoneOrderTotal {
                do {
                    let page = try await PhoneViewingPageReader(query: query).page(database: model.auxiliaryDatabase(), offset: phoneOrderOffset, limit: LibraryModel.continuousChunk)
                    guard preview.work?.id == current, phoneOrderQuery == query else { return }
                    phoneOrderOffset += page.items.count; phoneOrderTotal = page.total
                    order.append(page.items.map(\.id))
                } catch { model.errorText = error.localizedDescription; return }
                guard preview.work?.id == current else { return }
            }
            order.move(delta)
            phoneOrder = order
            await showPhoneViewerWork(order.currentID)
        }
    }

    private func movePhoneViewerToBoundary(first: Bool) {
        Task { @MainActor in
            guard var order = phoneOrder else { return }
            if !first, let query = phoneOrderQuery {
                while phoneOrderOffset < phoneOrderTotal {
                    do {
                        let page = try await PhoneViewingPageReader(query: query).page(database: model.auxiliaryDatabase(), offset: phoneOrderOffset, limit: LibraryModel.continuousChunk)
                        guard preview.work != nil, phoneOrderQuery == query, !page.items.isEmpty else { break }
                        phoneOrderOffset += page.items.count; phoneOrderTotal = page.total
                        order.append(page.items.map(\.id))
                    } catch { model.errorText = error.localizedDescription; return }
                }
            }
            if first { order.first() } else { order.last() }
            phoneOrder = order
            await showPhoneViewerWork(order.currentID)
        }
    }

    private func showPhoneViewerWork(_ id: String?) async {
        guard let id else { preview.close(); return }
        do {
            let work = try await library.fullWork(id: id)
            guard phoneOrder?.currentID == id, preview.work != nil else { return }
            preview.show(work)
        } catch { model.errorText = error.localizedDescription }
    }

    private func reconcilePhoneRemoval(_ ids: [String]) async {
        guard phoneLayout, let current = preview.work, ids.contains(current.id), var order = phoneOrder else { return }
        let saved = try? await model.auxiliaryDatabase().work(id: current.id)
        guard saved == nil || saved?.trashed != current.trashed else { return }
        order.remove(current.id); phoneOrder = order
        await showPhoneViewerWork(order.currentID)
    }

    private func sharePhoneWork(_ work: SavedWork) {
        guard !phoneShareInProgress, !work.trashed else { return }
        phoneShareInProgress = true
        Task { @MainActor in
            defer { phoneShareInProgress = false }
            do {
                let artifact = try await model.preparePhoneShareCard(workID: work.id)
                _ = try await InkuPhoneShare.presentPNG(artifact.data, named: artifact.name)
            } catch { model.errorText = model.failureMessage(error) }
        }
    }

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
        }, readWork: { id in try await model.auxiliaryDatabase().work(id: id) })
    }

    private func tip(_ key: String) -> String { display.tooltip(key) }

    /// HistoryManager.svelte:1134,1198: "copied" for 1.2 s after the click.
    private func hashCopyTooltip(_ hash: String) -> String {
        library.copiedHash == hash ? display.tooltip("コピーしました", serverKey: "historyHashCopied")
            : display.tooltip("作品UUIDをコピー", serverKey: "historyIdCopyTitle")
    }

    @ViewBuilder private func generationBadge(_ work: SavedWork) -> some View {
        if let generation = work.lineageNodeID.flatMap({ library.generations[$0] }) {
            Text("\(generation)")
                .font(.system(size: phoneLayout ? InkuTypography.size(9, scale: textScale * InkuTypography.phoneTextScale, minimum: 13)
                              : 9 * display.preferences.textScale, weight: .regular))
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
/// page repeats a few model pairs, so they are worked out once per pair until the connections change. The Mac and
/// iPad thumbnail card names the model without its provider (`.modelShortName`, Web Build 1584); the iPhone row
/// keeps `shortModel`, so the key tells the two apart.
@MainActor
private final class LibraryModelLineMemo {
    private var providers: [ProviderSettings] = []
    private var stageProvider = ""
    private var language = ""
    private var naming = ModelNaming()
    private var lines: [String: [ModelNaming.Line]] = [:]

    func lines(for work: SavedWork, providers: [ProviderSettings], stageProvider: String, language: String,
               compactName: ModelNaming.CompactName = .shortModel) -> [ModelNaming.Line] {
        if providers != self.providers || stageProvider != self.stageProvider || language != self.language {
            self.providers = providers
            self.stageProvider = stageProvider
            self.language = language
            naming = ModelNaming(providers: providers, stageProvider: stageProvider, language: language)
            lines.removeAll()
        }
        let key = (compactName == .modelShortName ? "card" : "row") + "\u{0}" + (work.stage1Model ?? "") + "\u{0}" + (work.stage2Model ?? "")
        if let known = lines[key] { return known }
        let computed = naming.cardLines(stage1: work.stage1Model, stage2: work.stage2Model, compactName: compactName)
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

extension View {
    /// The confirmation before a work goes to the trash or is deleted, shared by the library and the history strip.
    func libraryDeletionAlert(_ deletion: Binding<LibraryDeletion?>, model: AppModel, writingDisabled: Bool,
                              after: @escaping ([String]) async -> Void = { _ in }) -> some View {
        let display = model.display, library = model.library
        return alert(item: deletion) { request in
            if request.movesToTrash {
                return Alert(title: Text(display.localizedFormat("%ld件をごみ箱に移動しますか？", request.ids.count)),
                      primaryButton: .default(Text(display.localized("実行"))) {
                          guard !library.mutating, !writingDisabled else { return }
                          Task { await library.trash(ids: request.ids); await after(request.ids) }
                      }, secondaryButton: .cancel(Text(display.localized("キャンセル"))))
            } else {
                return Alert(title: Text(display.localized(request.empty ? "ごみ箱を空にしますか？" : "選択した作品を完全に削除しますか？")),
                      message: Text(display.localized("作品を復元することはできません。系譜には削除済みの節点が残ります。")),
                      primaryButton: .destructive(Text(display.localized("完全に削除"))) {
                          guard !library.mutating, !writingDisabled else { return }
                          Task {
                              if request.empty { await library.emptyTrash() } else { await library.permanentlyDelete(ids: request.ids) }
                              await after(request.ids)
                          }
                      }, secondaryButton: .cancel(Text(display.localized("キャンセル"))))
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

    var body: some View {
        HStack(spacing: 6) {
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
                HStack(spacing: 5) { InkuIcon(name: .navArrowLeft); Text(display.webCopy("historyNewer", fallback: "新しい")) }
            }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 74))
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
                HStack(spacing: 5) { Text(display.webCopy("historyOlder", fallback: "古い")); InkuIcon(name: .navArrowRight) }
            }
                .buttonStyle(LibraryGhostButtonStyle(minWidth: 74))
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

@MainActor
private struct LibraryLoadingIndicator: View {
    let library: LibraryModel

    var body: some View {
        if library.loading { ProgressView().controlSize(.small) }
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
        Button(display.localized("書き出す"), systemImage: "square.and.arrow.up") { actions.perform(work, "export") }.disabled(writingDisabled || work.trashed)
        Button(display.label("作品パックに書き出す", "Export work pack")) { actions.perform(work, "export-workpack") }.disabled(writingDisabled || work.trashed)
        if work.lineageNodeID != nil { Button(display.localized("系譜"), systemImage: "point.3.connected.trianglepath.dotted") { actions.openLineage(work) }.disabled(model.isBrowsingLocked) }
        Divider()
        Button(display.localized(library.selectedIDs.contains(work.id) ? "チェックを外す" : "複数選択に追加"), systemImage: "checkmark.square") { library.toggleSelection(work.id) }
            .disabled(library.mutating || model.isBrowsingLocked)
        Button(display.localized(work.starred ? "スターを外す" : "スターを付ける"), inkuIcon: work.starred ? .btnStarFilled : .btnStar) { Task { await library.toggleStar(work) } }
            .disabled(library.mutating || writingDisabled)
        Button(display.localized("推敲の印"), systemImage: library.annotation(for: work.id).forRevision ? "pencil.circle.fill" : "pencil.circle") { Task { await library.toggleRevision(work) } }
            .disabled(library.mutating || writingDisabled)
        Button(display.label("作品 UUID をコピー", "Copy work UUID"), systemImage: "doc.on.doc") { library.copyHash(work.id) }
        Divider()
        if work.trashed {
            // HistoryManager.svelte:1069-1070,1215-1226: the per-work buttons' titles, on the menu items that replace them.
            Button(display.localized("戻す"), systemImage: "arrow.uturn.backward") { Task { await library.restore(ids: [work.id]) } }.disabled(library.mutating || writingDisabled)
                .help(display.tooltip("ごみ箱から元に戻します", serverKey: "historyRestoreTitle"))
            Button(display.localized("完全に削除"), inkuIcon: .btnDeleteAll, role: .destructive) { actions.delete(LibraryDeletion(ids: [work.id])) }.disabled(library.mutating || writingDisabled)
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
        copy = copied ? display.tooltip("コピーしました", serverKey: "historyHashCopied") : display.tooltip("作品UUIDをコピー", serverKey: "historyIdCopyTitle")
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
            Menu { LibraryWorkMenu(model: model, work: work, writingDisabled: writingDisabled, actions: actions.menu) } label: { Image(systemName: "ellipsis") }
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

/// What the iPhone's long-press menu reads besides the work and its selection; the tile and the row compare it, so a
/// change here gives them a new menu.
private struct PhoneLibraryTileMenuState: Equatable {
    let writingDisabled: Bool
    let mutating: Bool
    let sharing: Bool
    let language: String
    let textScale: Double
}

/// What the iPhone's long-press menu does that the library view owns (its sheets, the deletion alert, opening).
private struct PhoneWorkMenuActions {
    let openInWorkTab: (SavedWork) -> Void
    let share: (SavedWork) -> Void
    let refine: (SavedWork) -> Void
    let openLineage: (SavedWork) -> Void
    let instructions: (SavedWork) -> Void
    let perform: (SavedWork, String) -> Void
    let delete: (LibraryDeletion) -> Void
}

/// The long-press menu of an iPhone tile or list row. Its items are the same as before step 1a; they are built here,
/// in this view's body, so a tile or a row scrolling into view makes only this value.
@MainActor
private struct PhoneWorkMenu: View {
    let model: AppModel
    let work: SavedWork
    let selected: Bool
    let locked: Bool
    let state: PhoneLibraryTileMenuState
    let actions: PhoneWorkMenuActions
    private var library: LibraryModel { model.library }
    private var display: DisplaySettings { model.display }

    var body: some View {
        let _ = LibraryPerformanceProbe.menuBody()
        // 2026-12-09 (the author: "the same"): the viewer's items in the viewer's order, then what only the list has.
        ForEach(PhoneViewerMenuItem.libraryItems(instructions: work.ddl), id: \.self) { item in viewerItem(item) }
        Divider()
        if !work.trashed {
            Button(display.label("共有", "Share"), systemImage: "square.and.arrow.up") { actions.share(work) }
                .disabled(state.sharing)
            Button(display.localized(work.starred ? "スターを外す" : "スターを付ける"), inkuIcon: work.starred ? .btnStarFilled : .btnStar) {
                Task { await library.toggleStar(work) }
            }.disabled(state.mutating)
            Button(display.webCopy("historyPreviewRefine", "推敲する"), inkuIcon: .btnRefine) { actions.refine(work) }
                .disabled(state.writingDisabled || locked)
        }
        Button(display.localized(selected ? "チェックを外す" : "複数選択に追加"), systemImage: "checkmark.square") {
            library.toggleSelection(work.id)
        }.disabled(state.mutating || locked)
        Divider()
        if work.trashed {
            Button(display.localized("戻す"), systemImage: "arrow.uturn.backward") { Task { await library.restore(ids: [work.id]) } }
                .disabled(state.mutating || state.writingDisabled)
            Button(display.localized("完全に削除"), inkuIcon: .btnDeleteAll, role: .destructive) { actions.delete(LibraryDeletion(ids: [work.id])) }
                .disabled(state.mutating || state.writingDisabled)
        } else {
            Button(display.localized("ごみ箱へ"), inkuIcon: .btnDeleteAll, role: .destructive) { actions.delete(LibraryDeletion(ids: [work.id], movesToTrash: true)) }
                .disabled(state.mutating || state.writingDisabled)
        }
    }

    /// The viewer's item with the list's availability (as `PhoneWorkViewer.menuItem`: browsing needs no lock and no
    /// trash, writing also no run; the generation information opens in the trash too).
    @ViewBuilder private func viewerItem(_ item: PhoneViewerMenuItem) -> some View {
        let canBrowse = !locked && !work.trashed
        let canWrite = canBrowse && !state.writingDisabled
        switch item {
        case .instructions:
            Button(PhoneWorkInstructions.title(work, display: display), systemImage: "doc.plaintext") { actions.instructions(work) }
        case .generationInformation:
            Button(display.localized("生成情報"), systemImage: "info.circle") { actions.perform(work, "info") }.disabled(locked)
        case .lineage:
            Button(display.localized("系譜"), systemImage: "point.3.connected.trianglepath.dotted") { actions.openLineage(work) }
                .disabled(!canBrowse || state.writingDisabled || work.lineageNodeID == nil)
        case .openInCreation:
            Button(display.localized("制作で開く"), systemImage: "pencil") { actions.openInWorkTab(work) }.disabled(!canBrowse || state.writingDisabled)
        case .export:
            SavedWorkExportMenu(model: model, count: 1, includesWorkPack: true) { action in actions.perform(work, action) }.disabled(!canWrite)
        case .copyImage:
            Button(display.localized("クリップボードにコピー"), systemImage: "doc.on.clipboard") { Task { await model.copyImage(work: work) } }
                .disabled(!canWrite)
        case .revisionMark:
            Button(display.localized("推敲の印"), systemImage: "pencil.circle") { Task { await library.toggleRevision(work) } }
                .disabled(!canWrite || state.mutating)
        case .copyID:
            Button(display.label("作品 UUID をコピー", "Copy work UUID"), systemImage: "doc.on.doc") { library.copyHash(work.id) }
        case .newest, .oldest, .trash: EmptyView()
        }
    }
}

/// One row of the iPhone's list: the picture beside its title, date and models. Like `PhoneLibraryTile` it is given
/// values and compares them (step 1a, 2026-11-28), so a change elsewhere in the library rebuilds no row and no menu.
@MainActor
private struct PhoneLibraryRow: View, Equatable {
    let work: SavedWork
    let thumbnails: ArtworkThumbnails
    let display: DisplaySettings
    let title: String
    let date: String
    let modelLines: [ModelNaming.Line]
    let selected: Bool
    let selecting: Bool
    let forRevision: Bool
    let locked: Bool
    let onTap: () -> Void
    /// Made by the library view, so the row's body reads no library state; its items are built in the menu's body.
    let menu: PhoneWorkMenu

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.work == rhs.work && lhs.thumbnails === rhs.thumbnails && lhs.display === rhs.display && lhs.title == rhs.title
            && lhs.date == rhs.date && lhs.modelLines == rhs.modelLines && lhs.selected == rhs.selected
            && lhs.selecting == rhs.selecting && lhs.forRevision == rhs.forRevision && lhs.locked == rhs.locked
            && lhs.menu.state == rhs.menu.state
    }

    var body: some View {
        Button(action: onTap) {
            HStack(alignment: .top, spacing: 12) {
                Color.clear.frame(width: 56, height: 56)
                    .overlay { ArtworkThumbnail(work: work, thumbnails: thumbnails, fills: true) }
                    .clipShape(RoundedRectangle(cornerRadius: 4))
                VStack(alignment: .leading, spacing: 3) {
                    // HistoryManager.svelte:1405: the author's title leads the description, only when there is one.
                    if let name = work.title {
                        Text(name).inkuFont(15, weight: .semibold).lineLimit(1).truncationMode(.tail).foregroundStyle(.primary)
                    }
                    Text(title).inkuFont(15).fixedSize(horizontal: false, vertical: true).foregroundStyle(.primary)
                    ViewThatFits(in: .horizontal) {
                        summary(vertical: false).fixedSize(horizontal: true, vertical: false)
                        summary(vertical: true)
                    }
                    .inkuFont(12).foregroundStyle(.secondary)
                    LibraryModelLinesView(lines: modelLines, display: display)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if selecting || selected {
                    Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                        .inkuFont(20).foregroundStyle(selected ? Color.accentColor : .secondary)
                }
            }
            .padding(.vertical, 8).padding(.horizontal, 12)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(locked)
        .contextMenu { menu }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func summary(vertical: Bool) -> some View {
        let layout = vertical ? AnyLayout(VStackLayout(alignment: .leading, spacing: 3)) : AnyLayout(HStackLayout(spacing: 6))
        return layout {
            Text(date)
            HStack(spacing: 6) {
                // The Web's btn-star-filled (HistoryManager.svelte:1489) in place of the SF star; the revision mark stays.
                if work.starred { InkuIcon(name: .btnStarFilled).foregroundStyle(Color.yellow) }
                if forRevision { Image(systemName: "pencil.circle.fill") }
            }
        }
    }
}

/// One square tile of the iPhone library (2026-11-13, as in Photos): the picture fills it, the star and revision marks
/// at its foot, the check when selected. Like `LibraryGridCard` it is given values and compares them, so a change
/// elsewhere in the library (the search row, the top of the scroll) rebuilds no tile and no menu; the device trace of
/// 2026-11-28 had every visible tile and its menu built again, a frame late each time.
@MainActor
private struct PhoneLibraryTile: View, Equatable {
    let work: SavedWork
    let thumbnails: ArtworkThumbnails
    let title: String
    let selected: Bool
    let forRevision: Bool
    let locked: Bool
    let onTap: () -> Void
    /// Made by the library view, so the tile's body reads no library state; its items are built in the menu's body.
    let menu: PhoneWorkMenu

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.work == rhs.work && lhs.thumbnails === rhs.thumbnails && lhs.title == rhs.title && lhs.selected == rhs.selected
            && lhs.forRevision == rhs.forRevision && lhs.locked == rhs.locked && lhs.menu.state == rhs.menu.state
    }

    var body: some View {
        Button(action: onTap) {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay { ArtworkThumbnail(work: work, thumbnails: thumbnails, fills: true) }
                .clipped()
                .overlay(alignment: .bottomLeading) {
                    HStack(spacing: 3) {
                        if work.starred { InkuIcon(name: .btnStarFilled).foregroundStyle(Color.yellow) }
                        if forRevision { Image(systemName: "pencil.circle.fill") }
                    }
                    .inkuFont(11).foregroundStyle(.white).shadow(radius: 1.5).padding(4)
                    // One flattened picture with its shadow, not a shadow Core Animation draws offscreen each frame
                    // (step 1a: the Build 437 trace had a hitch of 4 offscreen passes). The padding keeps the shadow in.
                    .drawingGroup()
                }
                .overlay(alignment: .topTrailing) {
                    if selected {
                        Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.multicolor)
                            .inkuFont(18).shadow(radius: 1.5).padding(4)
                            .drawingGroup()
                    }
                }
                .overlay { if selected { Rectangle().fill(.white.opacity(0.2)) } }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(locked)
        .contextMenu { menu }
        .accessibilityLabel(title)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
