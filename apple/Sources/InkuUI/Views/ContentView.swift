import InkuCore
import InkuPersistence
import InkuHost
import InkuExport
import SwiftUI
import UniformTypeIdentifiers

private struct WorkPackSession: Identifiable {
    let id = UUID()
    let reader: WorkPackReader
    let decision: WorkPackDecision
    let previews: [WorkPackPreview]
}

extension Notification.Name {
    static let inkuOpenSection = Notification.Name("inku.open-section")
}

/// Destinations named by `inkuOpenSection`. Library and settings open over the creation screen,
/// and lineage is the workspace's second tab (Web AppRail, HistoryManager and CanvasPanel).
enum AppSection: String {
    case create, library, lineage, automation, settings
}

private struct ExportSession {
    let id = UUID()
    let works: [SavedWork]
    let preserveOrder: Bool
    var directCard = false
    var lineAnimation = false
    var initialFormat: SavedExportFormat? = nil
    var initialSVGProfile: String? = nil
    var initialPixelHeight: Int? = nil
    var remembers: LastExport? = nil
}

private struct WorkEditSession {
    let id = UUID()
    let work: SavedWork
    let mode: WorkEditMode
}

private struct RefinementSession {
    let id = UUID()
    let work: SavedWork
}

private struct ReplaySession {
    let id = UUID()
    let work: SavedWork
}

private struct ComparisonSession {
    let id = UUID()
    let work: SavedWork
    let kind: ComparisonKind
}

private struct SavedScoreVariantSession {
    let id = UUID()
    let work: SavedWork
    let kind: SavedScoreVariantKind
}

private struct NewDdlSession {
    let id = UUID()
    let imported: InkuHost.DDLPackageImport
}

private enum WorkDialog: Identifiable {
    case export(ExportSession), edit(WorkEditSession), refinement(RefinementSession), replay(ReplaySession)
    case ddl(DdlEditingSession), newDDL(NewDdlSession), comparison(ComparisonSession), tool(RefinementSession), colophon(RefinementSession), information(RefinementSession), drawingLogs
    case scoreVariant(SavedScoreVariantSession), compositionForm(RefinementSession)
    /// An export under way, or a colophon being written, still holds the app open.
    var appMayEnd: Bool {
        switch self {
        case .export, .colophon: false
        default: true
        }
    }
    var id: String {
        switch self {
        case .export(let session): session.id.uuidString
        case .edit(let session): session.id.uuidString
        case .refinement(let session): session.id.uuidString
        case .replay(let session): session.id.uuidString
        case .ddl(let session): session.id.uuidString
        case .newDDL(let session): session.id.uuidString
        case .comparison(let session): session.id.uuidString
        case .tool(let session): session.id.uuidString
        case .scoreVariant(let session): session.id.uuidString
        case .compositionForm(let session): session.id.uuidString
        case .colophon(let session): session.id.uuidString
        case .information(let session): session.id.uuidString
        case .drawingLogs: "drawingLogs"
        }
    }
}

@MainActor
public struct ContentView: View {
    @Bindable private var model: AppModel
    @State private var ui = WorkspaceUIState()
    @State private var automation = AutomationModel()
    @State private var history = HistoryModel()
    @State private var historyRefreshTask: Task<Void, Never>?
    @State private var libraryPreview = LibraryPreviewModel()
    @State private var workspaceWork: SavedWork?
    @State private var batchWorkspace = BatchWorkspaceSelection()
    @State private var confirmNewBatch = false
    @State private var repositionOffer: RepositionOffer?
    private var maintenance: LocalMaintenance { model.maintenance }
    @State private var dialog: WorkDialog?
    @State private var presentation = false
    /// The exhibition (`ExhibitWindow`), a state of the window like the presentation.
    @State private var exhibit: ExhibitSession?
    @State private var presentationWork: SavedWork?
    @State private var presentationHistory = HistoryModel()
    @State private var presentationNotice = LibraryChangeNotice()
    @State private var presentationLoadID = UUID()
    @State private var presentationWasFullScreen = false
    @State private var windowSize = CGSize.zero
    /// The iPhone layout, read in the shell and handed into the sheets presented from here (ios-app step 7c).
    @State private var phoneLayout = false
    @State private var phoneHomeStarted = false
    @State private var appInitialized = false
    @State private var phoneWorkspaceInitialized = false
    @State private var phoneViewingEvents = PhoneViewingEvents()
    /// Bumped by the camera of the iPhone's "作る" window (`PhoneCameraFlow`).
    @State private var cameraRequest = 0
    /// The window's file dialogs, which the menu's "open DDL" also asks.
    @State private var fileDialogs = InkuFileDialogs()
    @State private var importer = DDLImportController()
    @State private var workPack: WorkPackSession?
    @State private var workPackRequest = UUID()
    @State private var workPackImporting = false
    @State private var workPackRevision = 0
    @State private var workPackResult: String?
    @Environment(\.scenePhase) private var scenePhase
    #if os(macOS)
    @Environment(\.openWindow) private var openWindow
    #endif

    public init(model: AppModel) { self.model = model }

    public var body: some View {
        mainBody
            .modifier(ExhibitWindow(session: exhibit, display: model.display, exhibitableWorkID: exhibitableWorkID,
                                    onpuWorkID: ui.onpuWorkID))
            .sheet(item: $workPack) { session in
                workPackSheet(session).environment(model.display)
                    .inkuPhoneFrontText(phoneLayout, textScale: model.display.preferences.textScale)
            }
            .onOpenURL { url in
                if url.pathExtension.lowercased() == "inkupack" { readWorkPack(url) }
            }
            .alert(model.display.label("取り込みが完了しました", "Import complete"), isPresented: Binding(
                get: { workPackResult != nil }, set: { if !$0 { workPackResult = nil } })) {
                Button(model.display.localized("閉じる")) { workPackResult = nil }
            } message: { Text(workPackResult ?? "") }
            // Things moved, kept while the author went on, and not saved after all.
            .noticeAlert(model.grabLost, heading: model.display.webCopy("grabLostHeading", "動かした物を残せませんでした"),
                         waits: otherWindowInFront, display: model.display)
            .environment(\.inkuDrawingMotion, model.display.preferences.showDrawingMotion)
            .environment(ui)
            .onChange(of: onpuVisibleWorkID) { _, id in ui.followOnpu(workID: id) }
            .onChange(of: soundExportWorkIDs) { _, ids in ui.onpuWavExport.follow(ids) }
            .onChange(of: scenePhase) { _, phase in if phase == .background { ui.cutOnpu() } }
            .onDisappear { ui.cutOnpu(); ui.onpuWavExport.drop() }
    }

    private var otherWindowInFront: Bool {
        sheetDialog.wrappedValue != nil || workPack != nil || workPackResult != nil || model.newInstructionsOpen
            || model.windowConfirmer.isAsking || model.canvasFitQuestion != nil
    }

    private var mainBody: some View {
        // In two parts, in the same modifier order: one chain is more than the iOS type checker finishes in time.
        startedShell
        .onChange(of: model.selectedWorkID) { _, _ in
            batchWorkspace.showHistory()
            Task { await history.locate(app: model) }
        }
        .onChange(of: automation.running) { _, running in
            if running && automation.mode == "batch" { batchWorkspace.followLatest() }
        }
        .onChange(of: presentation) { _, _ in batchWorkspace.invalidateReads() }
        .onChange(of: dialog?.id) { _, _ in
            batchWorkspace.invalidateReads()
        }
        .onChange(of: model.works) { _, _ in
            historyRefreshTask?.cancel()
            historyRefreshTask = Task {
                await history.library.refresh()
                guard !Task.isCancelled else { return }
                await history.locate(app: model, workID: workspaceWork?.id)
            }
        }
        .onChange(of: model.restorationRevision) { _, revision in
            model.grab.end()
            ui.cutOnpu()
            libraryPreview.close()
            automation.invalidateWorkObservationsAfterRestore()
            batchWorkspace.showHistory()
            workspaceWork = nil
            presentationLoadID = UUID()
            presentationWork = nil
            Task {
                await history.library.resetAfterRestore()
                guard model.restorationRevision == revision else { return }
                await history.refreshGenerations()
                await history.locate(app: model)
            }
        }
        .onChange(of: ui.workspaceTab) { _, tab in model.display.rememberWorkspaceTab(tab) }
        .onChange(of: automation.workspaceInputMode) { _, mode in model.display.rememberInputTab(mode) }
        .onChange(of: model.library.layout) { _, layout in
            model.display.rememberLibraryLayout(layout.rawValue)
        }
        .onChange(of: model.library.grouping) { _, grouping in model.display.rememberLibraryGrouping(grouping.rawValue) }
        .onChange(of: model.library.descriptionOrder) { _, order in model.display.rememberLibraryDescriptionOrder(order) }
        .onChange(of: ui.settingsOpen) { _, open in if !open { Task { await refreshDrawingKeyState() } } }
        .onChange(of: model.providerSettingsRevision) { _, _ in Task { await refreshDrawingKeyState() } }
        .onChange(of: model.errorText) { _, error in if error != nil { Task { await refreshDrawingKeyState() } } }
        .onReceive(NotificationCenter.default.publisher(for: .inkuOpenSection)) { message in openSection(message) }
        #if os(macOS)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if sheetDialog.wrappedValue == nil { errorNotice }
        }
        #endif
        .sheet(item: sheetDialog) { item in
            dialogView(item)
                .environment(\.locale, Locale(identifier: model.display.preferences.language))
                .environment(\.inkuWindowSize, windowSize)
                .environment(\.inkuPhoneLayout, phoneLayout)
                .inkuPhoneFrontText(phoneLayout, textScale: model.display.preferences.textScale)
                #if os(macOS)
                .safeAreaInset(edge: .bottom, spacing: 0) { errorNotice }
                #endif
                // A sheet's own dialogs: the window's cannot present over it.
                .inkuFileDialogs()
                .inkuAppMayEnd(model, when: item.appMayEnd)
        }
        #if !os(macOS)
        .alert(model.display.localized("処理できませんでした"), isPresented: Binding(get: { model.errorText != nil }, set: { if !$0 { model.errorText = nil } })) {
            Button(model.display.localized("閉じる"), role: .cancel) { model.errorText = nil }
        } message: { Text(model.errorText ?? "") }
        #endif
        .focusedSceneValue(\.inkuCommandContext, commandContext)
        .canvasFitConfirmation(model: model, presentation: .workspace)
        .inkuFileDialogs(fileDialogs)
    }

    /// The first part of `body`: the shell and its overlays, the environment, and the start-up task.
    private var startedShell: some View {
        InkuPhoneLayoutReader { phone in
            ZStack {
                if phone {
                    phoneShell.disabled(!phoneWorkspaceInitialized)
                } else {
                    mainShell
                        .modifier(InkuCoveredView(covered: presentation || exhibiting || ui.libraryOpen || ui.settingsOpen || ui.examplesOpen || overlaidDialog != nil, hidden: presentation))
                        // Under the exhibition no key of the window's buttons works either.
                        .disabled(exhibiting)
                    if ui.libraryOpen && !presentation { libraryOverlay.modifier(InkuCoveredView(covered: ui.settingsOpen || overlaidDialog != nil)) }
                    if ui.examplesOpen && !presentation { examplesOverlay }
                    if ui.settingsOpen && !presentation { settingsOverlay }
                    if let overlaidDialog, !presentation { dialogOverlay(overlaidDialog) }
                }
                if presentation { presentationView }
            }
            .environment(\.inkuPhoneLayout, phone)
            .onChange(of: phone, initial: true) { _, phone in
                phoneLayout = phone
                model.usesDrawDefaults = phone
                if phone && !phoneHomeStarted { phoneHomeStarted = true; ui.libraryOpen = true }
                if phone && appInitialized { initializePhoneWorkspace() }
            }
        }
        .background {
            GeometryReader { geometry in
                Color.clear
                    .onAppear { windowSize = geometry.size }
                    .onChange(of: geometry.size) { _, size in windowSize = size }
            }
        }
        .environment(\.inkuWindowSize, windowSize)
        .ddlImportDropTarget(model: model,
                             enabled: !phoneLayout && !model.isBusy && !automation.isOccupied && !model.grab.isOpen && dialog == nil && !presentation && !exhibiting && !ui.settingsOpen && !ui.examplesOpen,
                             onImported: openImportedDDL)
        .environment(importer)
        .onDisappear { importer.cancel(); automation.flushDemoPreferences() }
        #if os(macOS)
        .onReceive(InkuApplication.willTerminate) { _ in
            automation.flushDemoPreferences()
            Task { await model.shutdownPersonalPlan() }
        }
        #endif
        .environment(model.display)
        .alert(item: $repositionOffer) { $0.alert }
        .inkuAsk(model.display.webCopy("batchClearResumeConfirm", "中断したバッチを再開できなくなります。"), isPresented: $confirmNewBatch) {
            Button(model.display.webCopy("clearInputBtn", "新規作成"), role: .destructive) { completeNewWork() }
            Button(model.display.localized("キャンセル"), role: .cancel) {}
        } message: {}
        .environment(\.locale, Locale(identifier: model.display.preferences.language))
        .preferredColorScheme(model.display.colorScheme)
        .inkuFont(13)
        .environment(\.inkuTextScale, model.display.preferences.textScale)
        .inkuBackgroundRuns(model: model) {
            Task { await maintenance.checkBackup(app: model, automationRunning: automation.isOccupied || dialog != nil) }
        }
        .task {
            await model.initialize()
            await automation.connect(app: model)
            await history.connect(app: model)
            maintenance.connect(app: model)
            restoreScreenChoices()
            appInitialized = true
            if phoneLayout { initializePhoneWorkspace() }
            await refreshDrawingKeyState()
            model.onSavedWork = { [weak model = model, weak maintenance = maintenance, weak events = phoneViewingEvents] work in
                guard let model, let maintenance else { return }
                events?.savedWork = work
                await maintenance.log(work: work, enabled: model.display.preferences.saveResultLog)
            }
            model.onDrawingLog = { [weak model = model, weak maintenance = maintenance] record in
                guard let model, let maintenance else { return }
                await maintenance.log(execution: record, enabled: model.display.preferences.saveResultLog)
            }
            while !Task.isCancelled {
                await maintenance.checkBackup(app: model, automationRunning: automation.isOccupied || dialog != nil)
                do { try await Task.sleep(for: .seconds(60)) } catch { return }
            }
        }
    }

    /// The expanded rail fits from the Mac window's minimum width (1000) up; only an iPad in portrait is narrower.
    private var railFits: Bool { windowSize.width == 0 || windowSize.width >= 1000 }

    /// Web `.root`: the rail, then the main shell (input panel, canvas panel and history strip).
    private var mainShell: some View {
        HStack(spacing: 0) {
            AppRailView(model: model, expanded: railFits ? $ui.railExpanded : .constant(false), settingsOpen: ui.settingsOpen,
                        drawingLogsDisabled: dialog != nil || importing,
                        onOpenSettings: { openSettings(nil) },
                        onOpenDrawingLogs: { if dialog == nil, !importing { dialog = .drawingLogs } },
                        onOpenAbout: openAbout, canExpand: railFits)
                .disabled(!canNavigateSections && !ui.settingsOpen)
            creationView
                // HistoryManager hides the shell beneath it (`.main-shell.library-away`) and keeps its state.
                .opacity(ui.libraryOpen ? 0 : 1)
                .accessibilityHidden(ui.libraryOpen)
                .allowsHitTesting(!ui.libraryOpen)
        }
    }

    /// The iPhone: the library, with the settings over it. It has no workspace, and `showCreation` leads to the library.
    private var phoneShell: some View {
        let onExhibit: ((SavedWork) -> Void)? = ExhibitInstallation.available ? { openExhibit($0) } : nil
        return PhoneShellView(model: model, settingsOpen: Binding(get: { ui.settingsOpen }, set: { if $0 { openSettings(nil) } else { openLibrary() } }),
                       ready: phoneWorkspaceInitialized, runStatus: automation.running ? automation.status : model.status) {
            PhoneHomeView(model: model, preview: libraryPreview, ready: phoneWorkspaceInitialized,
                          covered: ui.settingsOpen || exhibiting,
                          writingLocked: model.isBusy || automation.isOccupied,
                          runStatus: automation.running ? automation.status : model.status,
                          savedWork: phoneViewingEvents.savedWork,
                          scrollToTopRevision: workPackRevision,
                          onCamera: { cameraRequest += 1 },
                          onExhibit: onExhibit, onSettings: { openSettings($0) })
                .background(InkuColor.bg)
        } settings: {
            SettingsView(model: model, automation: automation, maintenance: maintenance, section: $ui.settingsSection,
                         onClose: closeSettings, phoneLayout: true, phonePage: $ui.settingsPhonePage,
                         onOpenDrawingLogs: { if dialog == nil { dialog = .drawingLogs } },
                         onImportWorkPack: chooseWorkPack, onExportAllWorks: exportAllWorks)
                .background(InkuColor.bg)
        }
        .modifier(phoneCameraFlow)
    }

    private var phoneCameraFlow: PhoneCameraFlow {
        PhoneCameraFlow(model: model, automation: automation, request: cameraRequest, blocked: !canNavigateSections,
                        onOpenSettings: { section in openSettings(section) },
                        onShowDrawing: { if ui.settingsOpen { openLibrary() } })
    }

    private var creationView: some View {
        CreationView(model: model, history: history, automation: automation, maintenance: maintenance, ui: ui,
                     batchWorkspace: $batchWorkspace,
                     onReplayWork: openReplay,
                     onWorkAction: openWorkAction, onLineageExport: openLineageExport,
                     onPresentWork: { Task { await preparePresentation() } },
                     onExhibit: openExhibit,
                     onWorkspaceWorkChange: { work in
                         workspaceWork = work
                         Task { await history.locate(app: model, workID: work?.id) }
                     })
            .disabled(importing)
    }

    /// Web HistoryManager.svelte:1311 covers the window (`position: fixed; inset: 0`).
    private var libraryOverlay: some View {
        LibraryView(model: model, preview: libraryPreview, onWorkAction: openWorkAction,
                    writingLocked: model.isBusy || automation.isOccupied, onClose: closeLibrary,
                    onSelectionExport: openSelectionExport, onImportWorkPack: chooseWorkPack)
            .disabled(importing)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(InkuColor.bg)
            .transition(.opacity)
    }

    /// Web SettingsModal: `min(1240px, 100vw − 48px)` × `min(840px, 100dvh − 48px)` over a dimmed backdrop.
    private var settingsOverlay: some View {
        let box = InkuDialogSize.settings.resolved(in: windowSize)
        return ZStack {
            Color.black.opacity(0.25).ignoresSafeArea()
                .contentShape(Rectangle())
                .onTapGesture { closeSettings() }
                .accessibilityHidden(true)
            SettingsView(model: model, automation: automation, maintenance: maintenance, section: $ui.settingsSection,
                         onClose: closeSettings)
                .disabled(importing)
                .frame(width: box.width, height: box.height)
                .background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).stroke(InkuColor.border2))
                .shadow(color: .black.opacity(0.18), radius: 24, y: 12)
        }
    }

    /// Web ExamplePicker.svelte: the list over a dimmed backdrop, closed also by a press outside it. The question about
    /// unsaved writing is the window's own, in front of it.
    private var examplesOverlay: some View {
        let box = InkuDialogSize.examples.resolved(in: windowSize)
        return ZStack {
            Color.black.opacity(0.25).ignoresSafeArea()
                .contentShape(Rectangle())
                .onTapGesture { closeExamples() }
                .accessibilityHidden(true)
            ExamplePickerView(display: model.display, examples: model.examples, onChoose: startFromExample,
                              onEdit: { ui.examplesOpen = false; openSettings(.examples) }, onClose: closeExamples)
                .frame(width: box.width)
                .background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).stroke(InkuColor.border2))
                .shadow(color: .black.opacity(0.18), radius: 24, y: 12)
                .frame(maxHeight: box.height)
        }
        .disabled(importing)
    }
    /// Escape also reaches this window from the question in front of it, which it answers.
    private func closeExamples() { if !model.windowConfirmer.isAsking { ui.examplesOpen = false } }
    private func startFromExample(_ text: String) {
        Task {
            if await model.startFromExample(text, leaving: { batchWorkspace.showHistory(); importer.clearMessage() }) { ui.examplesOpen = false }
        }
    }

    #if os(macOS)
    @ViewBuilder private var errorNotice: some View {
        // Starting another operation may clear and replace this error in one update.
        // Keep its presentation in SwiftUI instead of dismissing/reopening an NSAlert sheet.
        if let error = model.errorText {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Label(model.display.localized("処理できませんでした"), systemImage: "exclamationmark.triangle")
                        .inkuFont(14, weight: .semibold).foregroundStyle(.red)
                    Spacer()
                    Button(model.display.localized("閉じる")) { model.errorText = nil }.buttonStyle(InkuGhostButtonStyle())
                }
                ScrollView {
                    Text(error).inkuFont(13).textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 120)
            }
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(.bar)
            .overlay(alignment: .top) { Divider() }
        }
    }
    #endif

    private var sheetDialog: Binding<WorkDialog?> {
        Binding(get: { overlaidDialog == nil ? dialog : nil }, set: { dialog = $0 })
    }

    /// iPad: the screen-sized refinement dialogs (the `.comparison` frame) sit over the window as the settings do, not in a sheet. After
    /// such a sheet closed, the first press below it did not reach the app for about half a second (Build 427–430
    /// probes; the author's choice 2026-11-28). The iPhone and the Mac keep their sheets.
    private var overlaidDialog: WorkDialog? {
        #if os(iOS)
        guard !phoneLayout, let dialog else { return nil }
        switch dialog {
        case .refinement, .compositionForm, .comparison, .tool, .scoreVariant: return dialog
        default: return nil
        }
        #else
        return nil
        #endif
    }

    private func dialogOverlay(_ item: WorkDialog) -> some View {
        ZStack {
            Color.black.opacity(0.25).ignoresSafeArea()
                .contentShape(Rectangle())
                .accessibilityHidden(true)
            dialogView(item)
                .environment(\.locale, Locale(identifier: model.display.preferences.language))
                .environment(\.inkuWindowSize, windowSize)
                .environment(\.inkuPhoneLayout, false)
                .inkuFileDialogs()
                .background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).stroke(InkuColor.border2))
                .shadow(color: .black.opacity(0.18), radius: 24, y: 12)
        }
    }

    private var importing: Bool { importer.isReading }
    private var canNavigateSections: Bool { !importing && dialog == nil && !presentation && !exhibiting }
    private var canReadWork: Bool { !model.isBrowsingLocked && !importing && dialog == nil && !presentation && !exhibiting }
    private var canUseWork: Bool { !model.isBusy && !model.newInstructionsOpen && !automation.isOccupied && !importing && dialog == nil && !presentation && !exhibiting }
    /// The work on the canvas can be written out also while another is drawn.
    private var canWriteOutWork: Bool { canReadWork && model.canReadSavedWorks }
    private var workTarget: SavedWork? {
        if ui.settingsOpen { return nil }
        if ui.libraryOpen {
            // A list preview first carries metadata; global commands wait for its full record.
            guard let work = libraryPreview.work, !work.svg.isEmpty else { return nil }
            return work
        }
        return workspaceWork
    }
    private var hasSavedWork: Bool { (ui.libraryOpen || workTarget?.id != model.previewWork?.id) && workTarget?.trashed == false }
    private var onpuVisibleWorkID: String? {
        guard !ui.settingsOpen, !presentation, !exhibiting, dialog == nil else { return nil }
        if ui.libraryOpen {
            return libraryPreview.work.flatMap { $0.trashed ? nil : $0.id }
        }
        return ui.workspaceTab == "artwork" && hasSavedWork ? workTarget?.id : nil
    }
    /// The works an export menu on the screen can stand for: the canvas's, and in the library its preview and choice.
    private var soundExportWorkIDs: Set<String> {
        var ids = ui.libraryOpen ? model.library.selectedIDs : []
        if ui.libraryOpen, let id = libraryPreview.work?.id { ids.insert(id) }
        if let id = workspaceWork?.id { ids.insert(id) }
        return ids
    }
    private var canCopyImage: Bool { canUseWork && workTarget?.svg.isEmpty == false }
    private var canPresentWork: Bool { canReadWork && workTarget?.svg.isEmpty == false }
    private var canExport: Bool {
        guard canUseWork || (canWriteOutWork && !ui.libraryOpen), !ui.settingsOpen else { return false }
        if ui.libraryOpen {
            return !model.library.isTrash && (!model.library.selectedIDs.isEmpty || libraryPreview.work?.trashed == false)
        }
        return hasSavedWork
    }
    private var commandContext: InkuCommandContext {
        var enabled: Set<InkuCommandAction> = []
        if canNavigateSections {
            enabled.formUnion([.settings, .creation, .library, .lineage, .drawingLogs])
            if model.display.visible("automation") { enabled.insert(.automation) }
        }
        if canUseWork {
            enabled.insert(.newWork)
            enabled.insert(.openDDL)
        }
        if canExport { enabled.insert(.export) }
        if canCopyImage { enabled.insert(.copyImage) }
        if canPresentWork { enabled.insert(.presentation) }
        // The saved picture is not what the author sees while its things are moved.
        if model.grab.isOpen, !ui.libraryOpen { enabled.subtract([.openDDL, .export, .copyImage, .presentation]) }
        let listening = ui.onpuWorkID != nil && ui.onpuWorkID == onpuVisibleWorkID
        if !ui.onpuStopping && (listening || (canUseWork && canReadWork && onpuVisibleWorkID != nil)) {
            enabled.insert(.listen)
        }
        if phoneLayout { enabled.formIntersection(InkuCommandAction.phone) }
        return InkuCommandContext(enabledActions: enabled, showsOnpu: true,
                                  onpuPlaying: listening, perform: performCommand)
    }
    private func performCommand(_ action: InkuCommandAction) {
        // A menu's key also reaches the window behind a question.
        guard commandContext.isEnabled(action), !model.windowConfirmer.isAsking, model.grabLost.reason == nil else { return }
        switch action {
        case .newWork:
            if model.activeDrawTab == "batch_text" && automation.canResume { confirmNewBatch = true }
            else { Task { if await model.mayStartNew() { completeNewWork() } } }
        case .openDDL:
            showCreation(tab: nil)
            importer.read(app: model, dialogs: fileDialogs, onImported: openImportedDDL)
        case .settings: openSettings(nil)
        case .creation: showCreation(tab: "artwork")
        case .library: openLibrary()
        case .lineage: showCreation(tab: "lineage")
        case .automation: openSettings(.demo)
        case .drawingLogs: dialog = .drawingLogs
        case .export: Task { await openExport() }
        case .copyImage: if let work = workTarget { Task { await model.copyImage(work: work) } }
        case .presentation: Task { await preparePresentation() }
        case .listen:
            if let work = workTarget, onpuVisibleWorkID == work.id {
                ui.listen(to: work, model: model, canStart: canUseWork && canReadWork)
            }
        }
    }

    private func completeNewWork() {
        if model.activeDrawTab == "batch_text" {
            Task {
                guard await automation.newBatch(app: model) else { return }
                batchWorkspace.showHistory(); showCreation(tab: "artwork")
            }
        } else {
            if model.activeDrawTab == "batch_image" {
                automation.imageFolderBatch.newWork(app: model)
                importer.clearMessage(); batchWorkspace.showHistory(); showCreation(tab: "artwork")
                return
            }
            importer.clearMessage()
            model.newWork(); batchWorkspace.showHistory(); showCreation(tab: "artwork")
        }
    }

    private func showCreation(tab: String?) {
        if phoneLayout {
            if ui.settingsOpen || !ui.libraryOpen { openLibrary() }
            return
        }
        ui.libraryOpen = false
        ui.settingsOpen = false
        ui.examplesOpen = false
        if let tab { ui.workspaceTab = tab }
    }
    private func showCompletionInCreation() {
        // The iPhone's band leads to the review window.
        if phoneLayout { return }
        batchWorkspace.showHistory()
        automation.selectInputTab("description", app: model)
        ui.leftPanelCollapsed = false
        showCreation(tab: "artwork")
    }
    /// `.inkuOpenSection`: the section it names, with the work or settings tab its user info names.
    private func openSection(_ message: Notification) {
        guard let raw = message.object as? String, let target = AppSection(rawValue: raw), canNavigateSections else { return }
        let opensWork = message.userInfo?["workID"] is String
        if (target == .create || target == .lineage), opensWork { batchWorkspace.showHistory() }
        switch target {
        case .create: showCreation(tab: opensWork ? "artwork" : nil)
        case .lineage: showCreation(tab: "lineage")
        case .library: openLibrary()
        case .automation: openSettings(.demo)
        case .settings:
            openSettings((message.userInfo?["settingsSection"] as? String).flatMap(SettingsSection.init(rawValue:)))
        }
    }

    private func openLibrary() {
        InkuWindow.removeFocus()
        // An iPhone work preview is a pushed page, not a side panel. Return to the list before focusing the work.
        if phoneLayout { libraryPreview.close() }
        ui.settingsOpen = false
        ui.examplesOpen = false
        ui.libraryOpen = true
        // Web `openManager()`: the library opens at the saved work shown in Create; an unsaved candidate is not one,
        // and nothing is saved for this.
        let shown = workspaceWork.flatMap { $0.id == model.previewWork?.id ? nil : $0.id }
        Task { await model.library.open(at: shown) }
    }
    private func closeLibrary() { ui.libraryOpen = false }
    private func initializePhoneWorkspace() {
        guard !phoneWorkspaceInitialized else { return }
        model.initializePhoneDrawDefaults()
        model.inputMode = "description"
        if !["off", "on"].contains(model.sketchMode) { model.sketchMode = "off" }
        if !["auto", "fixed"].contains(model.catalogMode) { model.catalogMode = "fixed" }
        openLibrary()
        phoneWorkspaceInitialized = true
    }
    /// Web `openSettings()`: with no destination, the tab the author last chose (`settings_tab`), else the first.
    private func openSettings(_ destination: SettingsSection?) {
        InkuWindow.removeFocus()
        if phoneLayout {
            // The list, or the page asked for when the iPhone has it.
            let page = destination.flatMap { SettingsSection.phone.contains($0) ? $0 : nil }
            ui.settingsSection = page ?? .display
            ui.settingsPhonePage = page
            ui.settingsOpen = true
            return
        }
        ui.examplesOpen = false
        ui.settingsSection = destination ?? savedSettingsSection ?? .display
        ui.settingsOpen = true
    }
    private var savedSettingsSection: SettingsSection? {
        guard let section = model.display.settingsTab.flatMap(SettingsSection.init(rawValue:)) else { return nil }
        let detailedOnly: [SettingsSection] = [.plugins, .unread, .limits]
        return detailedOnly.contains(section) && model.display.preferences.settingsDetail != "detailed" ? nil : section
    }

    /// Screen choices saved in `interface.json` come back on launch; a choice the screen cannot show is skipped.
    private func restoreScreenChoices() {
        if let tab = model.display.workspaceTab, ["artwork", "lineage"].contains(tab) { ui.workspaceTab = tab }
        // Web returns to the description tab when the input switch is hidden.
        if model.display.inputTab == "batch", model.display.visible("input_modes"), !automation.isOccupied {
            automation.workspaceInputMode = "batch"
        }
        if model.descriptionText.isEmpty, model.selectedWork == nil {
            // Web `DEFAULT_INPUT` (state.svelte.ts:72): the box starts with an example description.
            model.placeExampleDescription("山の向こうに月が昇る")
        }
    }
    /// R6: guidance to the connection settings while the drawing model's service has no stored API key.
    private func refreshDrawingKeyState() async {
        ui.drawingKeyMissing = await model.drawingModelKeyMissing()
    }
    private func closeSettings() { ui.settingsOpen = false }
    private func openAbout() {
        #if os(macOS)
        openWindow(id: "about")
        #else
        openSettings(.about)
        #endif
    }

    /// The close of a dialog that sits over the window; nil for a sheet, which closes by `dismiss`.
    private var overlaidDialogClose: (@MainActor () -> Void)? {
        guard overlaidDialog != nil else { return nil }
        return { dialog = nil }
    }

    @ViewBuilder private func dialogView(_ item: WorkDialog) -> some View {
        switch item {
        case .export(let session):
            ExportView(model: model, works: session.works, preserveOrder: session.preserveOrder, directCard: session.directCard, initialFormat: session.initialFormat,
                       initialSVGProfile: session.initialSVGProfile, initialPixelHeight: session.initialPixelHeight, lineAnimation: session.lineAnimation,
                       remembers: session.remembers)
                .id(session.id)
                .environment(model.display)
        case .edit(let session):
            WorkEditView(model: model, work: session.work, mode: session.mode, onCommitted: closeLibrary)
                .id(session.id)
                .environment(model.display)
                .inkuDialogFrame(.workEdit)
        case .refinement(let session):
            RefinementView(model: model, work: session.work, onCommitted: refinementCommitted,
                           onClose: overlaidDialogClose).id(session.id).environment(model.display).inkuDialogFrame(.comparison)
        case .replay(let session):
            ReplayComparisonView(model: model, work: session.work)
                .id(session.id)
                .environment(model.display)
                .inkuDialogFrame(.replay)
        case .ddl(let session):
            DdlAuthoringEditorSheet(model: model, session: session, onPendingReview: showCompletionInCreation).id(session.id).environment(model.display)
                .inkuDialogFrame(.ddlEditor)
        case .newDDL(let session):
            NewDdlAuthoringSheet(model: model, initialImport: session.imported, onPendingReview: showCompletionInCreation).id(session.id).environment(model.display)
                .inkuDialogFrame(.ddlEditor)
        case .comparison(let session):
            ComparisonView(model: model, work: session.work, kind: session.kind, onCommitted: refinementCommitted,
                           onClose: overlaidDialogClose).id(session.id).environment(model.display)
                .inkuDialogFrame(.comparison)
        case .tool(let session):
            ToolChangeView(model: model, work: session.work, onCommitted: refinementCommitted,
                           onClose: overlaidDialogClose).id(session.id).environment(model.display)
                .inkuDialogFrame(.comparison)
        case .compositionForm(let session):
            CompositionFormView(model: model, work: session.work, onCommitted: refinementCommitted,
                                onClose: overlaidDialogClose).id(session.id).environment(model.display)
                .inkuDialogFrame(.comparison)
        case .scoreVariant(let session):
            SavedScoreVariantView(model: model, work: session.work, kind: session.kind, onCommitted: refinementCommitted,
                                  onClose: overlaidDialogClose).id(session.id).environment(model.display)
                .inkuDialogFrame(.comparison)
        case .colophon(let session):
            AuxiliaryView(model: model, work: session.work).id(session.id).environment(model.display)
                .inkuDialogFrame(.auxiliary)
        case .information(let session):
            CreationWorkInfoView(model: model, work: session.work).id(session.id).environment(model.display)
                .inkuDialogFrame(.generationInfo)
        case .drawingLogs:
            DrawingLogView(model: model).environment(model.display)
                .inkuDialogFrame(.drawingLogs)
        }
    }

    private func openImportedDDL() {
        guard let imported = importer.importedDocument, dialog == nil else { return }
        dialog = .newDDL(NewDdlSession(imported: imported))
    }

    private func openWorkEdit(_ work: SavedWork, _ mode: WorkEditMode) {
        guard canUseWork, !work.trashed else { return }
        dialog = .edit(WorkEditSession(work: work, mode: mode))
    }

    private func refinementCommitted(_ work: SavedWork) {
        Task {
            batchWorkspace.showHistory()
            await model.showSavedRefinement(work)
            showCreation(tab: "lineage")
        }
    }

    private func openRefinement(_ work: SavedWork) {
        guard canUseWork, !work.trashed else { return }
        ui.generationInfoOpen = false
        dialog = .refinement(RefinementSession(work: work))
    }

    private func openReplay(_ work: SavedWork) {
        guard canUseWork, !model.grab.isOpen, !work.trashed else { return }
        dialog = .replay(ReplaySession(work: work))
    }

    private func openWorkAction(_ work: SavedWork, _ action: String) {
        // The generation information opens for a work in the trash too (the author, 2026-12-09); nothing else does.
        guard !work.trashed || action == "info",
              canUseWork || (canReadWork && SavedWorkActionState.isBrowsingAction(action))
                || (canWriteOutWork && action.hasPrefix("export-") && action != "export-workpack") else { return }
        guard !model.grab.isOpen || !SavedWorkActionState.waitsForGrab(action) else { return }
        switch action {
        case "grab": startGrab(work)
        case "export-workpack": exportWorkPack([work.id], remembers: .workpack)
        case "export-wav": exportWAV(work)
        case "info":
            // CanvasGenerationInfo is a drawer over the canvas; elsewhere the same view opens as a sheet.
            if !ui.libraryOpen, work.id == workspaceWork?.id { ui.generationInfoOpen.toggle() }
            else { dialog = .information(RefinementSession(work: work)) }
        case "presentation": Task { await preparePresentation(work: work) }
        case "copy-hash": model.library.copyHash(work.id)
        case "export-card": dialog = .export(ExportSession(works: [work], preserveOrder: false, directCard: true))
        case "placement-bind", "placement-refit", "placement-again", "placement-all":
            guard let menu = PlacementMenu(model: model, work: work),
                  menu.groups.contains(where: { $0.items.contains(where: { $0.id == action }) }) else { return }
            let draft = model.placementBox
            let source = model.ddlBoxText(for: work)
            let selected = draft.selected
            if action == "placement-bind" || action == "placement-refit" {
                let bind = action == "placement-bind"
                draft.perform(bind ? "bind" : "refit", index: bind ? selected : nil, source: source) {
                    model.setDdlBoxText($0, for: work)
                }
            } else {
                let indices: [Int]
                if action == "placement-all" { indices = [] }
                else if let selected { indices = [selected] }
                else { return }
                repositionOffer = RepositionOffer(model: model, draft: draft, work: work, source: source, indices: indices)
            }
        case "draw-ddl":
            // Web DdlViewer: the box's draft is what is drawn, once.
            let source = model.ddlBoxText(for: work)
            guard DDLSource.hasBody(source) else { return }
            Task {
                guard !model.ddlBoxRangeBlocked, model.selectedWorkID == work.id,
                      model.placementBox.ready(source, workID: work.id),
                      model.ddlBoxText(for: work).utf8.elementsEqual(source.utf8) else { return }
                let previous = model.patchReview, previousIssues = model.completionIssues
                let previousExecution = model.completionNoticeExecutionID
                let saved = await model.drawEditedDDL(work: work, source: source, paperID: model.canvasID,
                    placementDraft: model.placementBox.owner == work.id ? model.placementBox.record : nil,
                    losing: model.lostByRun(.draw))
                if !saved && model.shouldReturnToCreation(afterSaving: false, previousReview: previous,
                                                         previousIssues: previousIssues, previousNoticeExecutionID: previousExecution) {
                    showCompletionInCreation()
                }
            }
        // The editor opens on the box's draft; its discard returns to the work's saved instructions.
        case "ddl": dialog = .ddl(DdlEditingSession(work: work, draft: model.ddlBoxText(for: work),
            placementRecord: model.placementBox.owner == work.id ? model.placementBox.record : nil, drafts: model.ddlDrafts))
        case "color": dialog = .comparison(ComparisonSession(work: work, kind: .catalog))
        case "color-arrangement": dialog = .scoreVariant(SavedScoreVariantSession(work: work, kind: .colorArrangement))
        case "ground": dialog = .scoreVariant(SavedScoreVariantSession(work: work, kind: .ground))
        case "tool": dialog = .tool(RefinementSession(work: work))
        case "model": dialog = .comparison(ComparisonSession(work: work, kind: .model))
        case "composition-form": dialog = .compositionForm(RefinementSession(work: work))
        case "colophon": dialog = .colophon(RefinementSession(work: work))
        case "export": dialog = .export(ExportSession(works: [work], preserveOrder: false))
        case "export-line-animation": dialog = .export(ExportSession(works: [work], preserveOrder: false, lineAnimation: true, remembers: .animation))
        case let requested where requested.hasPrefix("export-svg:"):
            let profile = String(requested.dropFirst("export-svg:".count))
            guard ["display", "editable", "compat", "live"].contains(profile) else { return }
            dialog = .export(ExportSession(works: [work], preserveOrder: false, initialFormat: .svg, initialSVGProfile: profile,
                                           remembers: LastExport(action: requested)))
        case let requested where requested.hasPrefix("export-png:"):
            guard let height = LastExport.pngHeight(requested) else { return }
            dialog = .export(ExportSession(works: [work], preserveOrder: false, initialFormat: .png, initialPixelHeight: height,
                                           remembers: LastExport(action: requested)))
        case let requested where requested.hasPrefix("export-format:"):
            guard let format = SavedExportFormat(rawValue: String(requested.dropFirst("export-format:".count))) else { return }
            dialog = .export(ExportSession(works: [work], preserveOrder: false, initialFormat: format,
                                           remembers: LastExport(action: requested)))
        case "refine-menu":
            Task {
                await model.openWorkForAuthor(work, leaving: { batchWorkspace.showHistory() }) {
                    guard !model.isBrowsingLocked else { return }
                    showCreation(tab: "artwork")
                    // The moving is over, also of this work; while a new work is on its way to the canvas, the menu waits.
                    if !model.grab.isOpen { ui.refinementMenuWorkID = work.id }
                }
            }
        case "layout": openRefinement(work)
        case "description": openWorkEdit(work, .description)
        case "sketch": openWorkEdit(work, .sketch)
        case "create":
            Task {
                await model.openWorkForAuthor(work, leaving: { batchWorkspace.showHistory() }) { showCreation(tab: "artwork") }
            }
        case "lineage":
            Task {
                await model.openWorkForAuthor(work, leaving: { batchWorkspace.showHistory() }) {
                    await model.library.loadLineage(work: work)
                    showCreation(tab: "lineage")
                }
            }
        default: break
        }
    }

    /// Things of the work can be moved on the canvas from here on; a work from a lineage card comes to the canvas first.
    private func startGrab(_ work: SavedWork) {
        guard model.grabBlock(for: work, locked: automation.isOccupied) == nil else { return }
        func begin() {
            ui.refinementMenuWorkID = nil
            showCreation(tab: "artwork")
            model.grab.follow(workID: work.id)
            model.grab.begin(workID: work.id)
        }
        if work.id == workspaceWork?.id { return begin() }
        Task { await model.openWorkForAuthor(work, leaving: { batchWorkspace.showHistory() }) { begin() } }
    }

    private func openLineageExport(_ request: LineageExportRequest) {
        guard canUseWork, !request.workIDs.isEmpty else { return }
        Task {
            do {
                guard request.workIDs.count <= ExportView.maximumWorks else {
                    model.errorText = model.display.label("1〜1000作品を選択してください。", "Select 1 to 1000 works."); return
                }
                // Without SVG and Score: exporting reads each work in full.
                let works = try await model.auxiliaryDatabase().exportCandidates(ids: request.workIDs, includeHidden: true)
                guard canUseWork, !works.isEmpty else { return }
                dialog = .export(ExportSession(works: works, preserveOrder: request.preserveOrder))
            } catch { model.errorText = error.localizedDescription }
        }
    }

    private func openExport() async {
        guard canExport else { return }
        let fromLibrary = ui.libraryOpen
        do {
            let works: [SavedWork]
            if fromLibrary && !model.library.selectedIDs.isEmpty {
                // Refused before reading: the selection may span pages without a bound.
                guard model.library.selectedIDs.count <= ExportView.maximumWorks else {
                    model.errorText = model.display.label("1〜1000作品を選択してください。", "Select 1 to 1000 works."); return
                }
                works = try await model.library.selectedWorks()
            } else if fromLibrary {
                works = try await libraryPreview.exportWorks(app: model)
            } else { works = workTarget.map { [$0] } ?? [] }
            guard canExport, ui.libraryOpen == fromLibrary else { return }
            if !works.isEmpty { dialog = .export(ExportSession(works: works, preserveOrder: false)) }
        } catch { model.errorText = error.localizedDescription }
    }

    private func chooseWorkPack() {
        Task {
            let type = UTType(exportedAs: "app.inku.workpack", conformingTo: .data)
            if let url = await fileDialogs.choose(InkuFileRequest(types: [type])) { readWorkPack(url) }
        }
    }

    private func readWorkPack(_ url: URL) {
        let request = UUID(); workPackRequest = request; workPack = nil
        Task {
            do {
                let reader = try await Task.detached(priority: .userInitiated) {
                    try InkuSecurityScope.access(url) {
                        try InkuSecurityScope.download(url)
                        return try WorkPackReader(url: url)
                    }
                }.value
                let decision = try await model.auxiliaryDatabase().previewWorkPack(reader)
                let previews = try reader.previews()
                guard request == workPackRequest else { return }
                workPack = WorkPackSession(reader: reader, decision: decision, previews: previews)
            } catch { if request == workPackRequest { model.errorText = model.failureMessage(error) } }
        }
    }

    @ViewBuilder private func workPackSheet(_ session: WorkPackSession) -> some View {
        NavigationStack {
            Group {
                if phoneLayout { ScrollView { workPackContents(session).frame(maxWidth: .infinity, alignment: .leading) } }
                else { workPackContents(session) }
            }
            .navigationTitle(model.display.label("作品パックを取り込む", "Import work pack"))
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    // Web WorkPackImport.svelte:82 (`has-icon`): btn-close before the word on the Mac and iPad. The
                    // iPhone keeps the word alone in its standard navigation bar slot.
                    if phoneLayout {
                        Button(model.display.localized("閉じる")) { workPack = nil }
                    } else {
                        Button { workPack = nil } label: {
                            HStack(spacing: 5) { InkuIcon(name: .btnClose); Text(model.display.localized("閉じる")) }
                        }
                    }
                }
            }
        }
    }

    private func workPackContents(_ session: WorkPackSession) -> some View {
            VStack(alignment: .leading, spacing: 16) {
                Text(model.display.label("\(session.decision.workIDs.count) 作品を取り込みます", "Import \(session.decision.workIDs.count) works"))
                    .font(.headline)
                let present = session.decision.skipped - session.decision.skippedTrashed
                Text(model.display.label("\(present) 作品は既にあります", "\(present) works already exist"))
                if session.decision.skippedTrashed > 0 {
                    if phoneLayout {
                        Text(model.display.label("ごみ箱にあるため取り込めない作品 \(session.decision.skippedTrashed) 件（設定の「データ」で戻せます）",
                                                 "In the trash, not imported: \(session.decision.skippedTrashed) (restore them in Settings, under Data)"))
                    } else {
                        Text(model.display.webCopyFormat("historyWorkPackTrashed", model.display.label("ごみ箱にあるため取り込めない作品 %@ 件（ごみ箱から戻してください）",
                                                                                                     "In the trash, not imported: %@ (restore them from the trash)"),
                                                     session.decision.skippedTrashed))
                    }
                }
                ScrollView(.horizontal) {
                    HStack {
                        ForEach(session.previews, id: \.id) { preview in
                            if phoneLayout {
                                VStack(alignment: .leading, spacing: 4) {
                                    ArtworkCanvas(svg: preview.svg, renderer: model.displayRenderer, showsZoomControls: false)
                                        .frame(width: 120, height: 120)
                                    Text(preview.sourceText).inkuFont(15).lineLimit(1).truncationMode(.tail)
                                        .frame(width: 120, alignment: .leading)
                                }
                            } else {
                                ArtworkCanvas(svg: preview.svg, renderer: model.displayRenderer, caption: preview.sourceText, showsZoomControls: false)
                                    .frame(width: 120, height: 120)
                            }
                        }
                    }
                }
                if model.isBusy || automation.isOccupied {
                    Text(model.display.label("描き終わってから取り込めます", "Import is available after drawing finishes"))
                }
                if !phoneLayout { Spacer() }
                Button {
                    workPackImporting = true
                    Task {
                        defer { workPackImporting = false }
                        guard !model.isBusy, !automation.isOccupied else { return }
                        do {
                            _ = try await model.importWorkPack(session.reader)
                            await history.library.resetAfterRestore()
                            workPackRevision += 1
                            if workPack?.id == session.id { workPack = nil }
                            workPackResult = model.status
                        } catch { model.errorText = model.failureMessage(error) }
                    }
                } label: {
                    Text(model.display.label("取り込む", "Import")).frame(minHeight: phoneLayout ? 44 : 0)
                }.buttonStyle(.borderedProminent)
                    .disabled(model.isBusy || automation.isOccupied || workPackImporting || session.decision.workIDs.isEmpty)
            }.padding()
    }

    private func exportWorkPack(_ ids: [String], remembers: LastExport? = nil) {
        guard !ids.isEmpty, !model.isBusy, !automation.isOccupied else { return }
        Task {
            do {
                let database = try model.auxiliaryDatabase()
                let work: SavedWork?
                if ids.count == 1 {
                    guard let found = try await database.work(id: ids[0]), !found.trashed else {
                        throw PersistenceError.invalidRecord("work no longer exists")
                    }
                    work = found
                } else {
                    work = nil
                }
                guard !model.isBusy, !automation.isOccupied else { return }
                let title = model.display.label("作品パックに書き出す", "Export work pack")
                let type = UTType(exportedAs: "app.inku.workpack", conformingTo: .data)
                guard let url = NativeFilePanels.exportFile(title: title, type: type, name: workPackFilename(work: work)) else { return }
                let info = Bundle.main.infoDictionary ?? [:]
                let version = info["CFBundleShortVersionString"] as? String ?? "unknown"
                let build = Int(info["CFBundleVersion"] as? String ?? "") ?? 0
                #if os(macOS)
                let host = "apple-macos"
                #else
                let host = "apple-ios"
                #endif
                try await database.exportWorkPack(ids: ids, to: url, host: host, appVersion: version, build: build)
                if await NativeFilePanels.handOff([url], dialogs: fileDialogs, share: true) != nil { remembers?.remember() }
            } catch { model.errorText = model.failureMessage(error) }
        }
    }

    private func exportWAV(_ work: SavedWork) {
        guard canUseWork || canWriteOutWork, !work.trashed else { return }
        let started = ui.onpuWavExport.start(
            workID: work.id,
            prepare: { try await model.savedOnpu(workID: work.id) },
            destination: {
                NativeFilePanels.exportFile(title: model.display.webCopy("onpuExportWav", "音譜（ループする WAV）"), type: .wav,
                                            name: savedWorkFilename(work, extension: "wav"))
            },
            save: { wav, url in
                try await Task.detached(priority: .userInitiated) {
                    try InkuSecurityScope.access(url) { try wav.write(to: url, options: .atomic) }
                }.value
                return await NativeFilePanels.handOff([url], dialogs: fileDialogs, share: true) != nil
            },
            finish: { outcome in
                switch outcome {
                case .saved:
                    LastExport.wav.remember()
                    model.reportExportStatus("1ファイルを書き出しました。")
                case .declined: model.reportExportStatus("保存を取り消しました。")
                case .dropped: model.reportExportStatus("書き出しを中止しました。")
                case .failed(let error):
                    model.reportExportStatus("")
                    // The composer's and the synth's codes say nothing to the author; a disk's own words do.
                    model.errorText = error is HostError || error is OnpuSynth.Refusal
                        ? model.display.localized("この作品からは音譜を作れません。") : model.failureMessage(error)
                }
            })
        if started { model.reportExportStatus(model.display.webCopy("onpuPreparing", "音譜を用意しています…")) }
    }

    /// Every work outside the trash (the iPhone's settings).
    private func exportAllWorks() {
        Task {
            do { exportWorkPack(try await model.auxiliaryDatabase().exportableWorkIDs()) }
            catch { model.errorText = model.failureMessage(error) }
        }
    }

    private func openSelectionExport(_ ids: [String], action: String) {
        guard !ids.isEmpty, !model.isBrowsingLocked else { return }
        let remembers = ids.count == 1 ? LastExport(action: action) : nil
        if action == "export-workpack" { exportWorkPack(ids, remembers: remembers); return }
        if action == "export-wav" {
            guard ids.count == 1 else { return }
            Task {
                do { exportWAV(try await model.library.fullWork(id: ids[0])) }
                catch { model.errorText = error.localizedDescription }
            }
            return
        }
        let format: SavedExportFormat?
        var profile: String?
        var height: Int?
        if ids.count == 1, action.hasPrefix("export-svg:") {
            let requested = String(action.dropFirst("export-svg:".count))
            guard ["display", "editable", "compat", "live"].contains(requested) else { return }
            format = .svg; profile = requested
        } else if ids.count == 1, action.hasPrefix("export-png:") {
            guard let requested = LastExport.pngHeight(action) else { return }
            format = .png; height = requested
        } else if ids.count == 1, action == "export-line-animation" {
            format = nil
        } else {
            guard action.hasPrefix("export-format:"),
                  let requested = SavedExportFormat(rawValue: String(action.dropFirst("export-format:".count))),
                  (ids.count == 1 ? [.apng, .gif, .shareCard, .ddl] : [.apng, .gif, .reviewSheet, .aiSheet]).contains(requested) else { return }
            format = requested
        }
        Task {
            do {
                var works: [SavedWork] = []
                for id in ids {
                    let work = try await model.library.fullWork(id: id)
                    guard !work.trashed else { throw HostError("saved_work_unavailable") }
                    works.append(work)
                }
                guard !Task.isCancelled, !model.isBrowsingLocked else { return }
                dialog = .export(ExportSession(works: works, preserveOrder: false, lineAnimation: action == "export-line-animation", initialFormat: format,
                                               initialSVGProfile: profile, initialPixelHeight: height, remembers: remembers))
            } catch { model.errorText = error.localizedDescription }
        }
    }

    private var presentationView: some View {
        VStack(spacing: 8) {
            ArtworkCanvas(svg: presentationWork?.svg ?? "", renderer: model.displayRenderer, caption: presentationWork?.effectiveSourceText ?? "",
                          style: .workspace, aspectRatio: presentationWork?.renderCanvasAspectRatio)
            // CanvasPresentationOverlay.svelte:102-157: navigation, the star and the caption switch, each with its bubble.
            // The Web's `.presentation-icon-btn` (a 34pt circle with the icon alone, the words in the VoiceOver name)
            // for ‹ ›, the star, the caption switch and the close; 最新 and 最古 stay words.
            HStack {
                let display = model.display
                Button(display.localized("最新")) { navigatePresentation(boundary: "latest") }
                    .disabled(!presentationHistory.canMoveNewer || model.isBrowsingLocked)
                    .inkuTooltip(display.tooltip("最新の履歴", serverKey: "tooltipCanvasNavLatest"))
                Button { navigatePresentation(delta: -1) } label: { InkuIcon(name: .navChevronLeft) }
                    .buttonStyle(InkuFloatingCircleButtonStyle())
                    .accessibilityLabel(display.localized("新しい作品"))
                    .disabled(!presentationHistory.canMoveNewer || model.isBrowsingLocked)
                    .inkuTooltip(display.tooltip("新しい作品", serverKey: "tooltipCanvasNavNewer"))
                Button { navigatePresentation(delta: 1) } label: { InkuIcon(name: .navChevronRight) }
                    .buttonStyle(InkuFloatingCircleButtonStyle())
                    .accessibilityLabel(display.localized("古い作品"))
                    .disabled(!presentationHistory.canMoveOlder || model.isBrowsingLocked)
                    .inkuTooltip(display.tooltip("古い作品", serverKey: "tooltipCanvasNavOlder"))
                Button(display.localized("最古")) { navigatePresentation(boundary: "oldest") }
                    .disabled(!presentationHistory.canMoveOlder || model.isBrowsingLocked)
                    .inkuTooltip(display.tooltip("最古の履歴", serverKey: "tooltipCanvasNavOldest"))
                if let work = presentationWork { Text(work.renderHash.map { String($0.suffix(4)) } ?? "").inkuFont(12, design: .monospaced) }
                Spacer()
                let starred = presentationWork.map { work in model.library.works.first { $0.id == work.id }?.starred ?? work.starred } ?? false
                Button { presentationToggleStar() } label: {
                    InkuIcon(name: starred ? .btnStarFilled : .btnStar).foregroundStyle(starred ? Color(red: 0.84, green: 0.61, blue: 0.13) : .secondary)
                }
                    .buttonStyle(InkuFloatingCircleButtonStyle(active: starred))
                    .disabled(presentationWork == nil || model.library.mutating || !canUseWork)
                    .accessibilityLabel(display.webCopy(starred ? "starOn" : "starOff", starred ? "スターを外す" : "スターを付ける"))
                    .inkuTooltip(display.tooltip(starred ? "スターを外す" : "スターを付ける", serverKey: starred ? "starOn" : "starOff"))
                CanvasCaptionButton(display: display, caption: presentationWork?.effectiveSourceText ?? "",
                    disabled: presentationWork?.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace).isEmpty != false)
                // Web CanvasPresentationOverlay.svelte:155: btn-close alone; the word moves to the VoiceOver name.
                Button { exitPresentation() } label: { InkuIcon(name: .btnClose) }.keyboardShortcut(.escape, modifiers: [])
                    .buttonStyle(InkuFloatingCircleButtonStyle())
                    .accessibilityLabel(display.localized("表示を終了"))
                    .inkuTooltip(display.tooltip("プレゼンテーションモードを閉じる", serverKey: "canvasPresentationClose"))
            }
            .buttonStyle(InkuGhostButtonStyle())
            .padding(.horizontal, 16).padding(.bottom, 10)
        }.frame(maxWidth: .infinity, maxHeight: .infinity).background(.background)
            .libraryChangeNotice(presentationNotice, display: model.display)
    }
    private func preparePresentation(work target: SavedWork? = nil) async {
        guard canReadWork, !ui.settingsOpen, let work = target ?? workTarget, !work.svg.isEmpty else { return }
        model.stopFollowingRun()
        let token = UUID(); presentationLoadID = token
        let fromLibrary = ui.libraryOpen
        let viewer = HistoryModel()
        await viewer.connect(app: model)
        await viewer.locate(app: model, workID: work.id)
        guard canReadWork, !ui.settingsOpen, ui.libraryOpen == fromLibrary, presentationLoadID == token else { return }
        presentationWork = work; presentationHistory = viewer
        enterPresentation()
    }
    private var exhibiting: Bool { exhibit?.covers == true }
    /// The work the exhibition can show now (Web CanvasPanel's condition for its button): saved, not in the trash, not
    /// being drawn, on the work tab (the iPhone: on the work's page) with nothing else over the window. When it changes,
    /// an exhibition of another goes.
    private var exhibitableWorkID: String? {
        let drawing = model.isBusy || automation.isOccupied || automation.imageFolderBatch.running || model.isBrowsingLocked
        let over = ui.settingsOpen || presentation || dialog != nil || workPack != nil
        // The iPhone's work page shows the library's work on view; its works are all saved.
        if phoneLayout { return ExhibitOffer.workID(of: libraryPreview.work, unsaved: false, drawing: drawing, elsewhere: over) }
        return ExhibitOffer.workID(of: workspaceWork, unsaved: workspaceWork?.id == model.previewWork?.id, drawing: drawing,
            elsewhere: over || ui.libraryOpen || ui.workspaceTab == "lineage")
    }
    private func openExhibit(_ work: SavedWork) {
        guard let registration = ExhibitInstallation.registered, exhibitableWorkID == work.id, canUseWork, !model.grab.isOpen,
              !model.windowConfirmer.isAsking else { return }
        exhibit?.drop()
        let restoreFocus = ExhibitPlatform.keepFocus()
        ui.cutOnpu()
        ui.generationInfoOpen = false
        ui.saijikiOpen = false
        let session = ExhibitSession.of(work, model: model, registration: registration)
        session.onLeave = restoreFocus
        session.onGone = { [weak session] in if exhibit === session { exhibit = nil } }
        exhibit = session
        session.start()
    }
    private func presentationToggleStar() {
        guard var work = presentationWork, !model.library.mutating else { return }
        work.starred = model.library.works.first { $0.id == work.id }?.starred ?? work.starred
        let target = work
        Task {
            await presentationNotice.change(model.library) { await $0.toggleStar(target) }
            if let saved = try? await model.auxiliaryDatabase().work(id: target.id), presentationWork?.id == target.id {
                presentationWork?.starred = saved.starred
            }
        }
    }
    private func navigatePresentation(delta: Int = 0, boundary: String? = nil) {
        let workID = presentationWork?.id
        Task {
            if let work = await presentationHistory.navigate(app: model, fromWorkID: workID, delta: delta,
                                                             boundary: boundary, selectWork: false),
               presentation, presentationWork?.id == workID { presentationWork = work }
        }
    }
    private func enterPresentation() {
        guard presentationWork?.svg.isEmpty == false else { return }
        presentationWasFullScreen = InkuWindow.key?.isFullScreen == true
        if !presentationWasFullScreen { InkuWindow.key?.toggleFullScreen() }
        presentation = true
    }
    private func exitPresentation() {
        if !presentationWasFullScreen, InkuWindow.key?.isFullScreen == true { InkuWindow.key?.toggleFullScreen() }
        presentation = false
    }
}
