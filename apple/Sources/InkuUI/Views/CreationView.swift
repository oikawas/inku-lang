import InkuPersistence
import InkuHost
import SwiftUI
import ImageIO
import UniformTypeIdentifiers

enum CreationPanelSizing {
    static func viewportSize(proposal: ProposedViewSize, natural: CGSize) -> CGSize {
        func resolved(_ proposed: CGFloat?, _ fallback: CGFloat) -> CGFloat {
            if let proposed, proposed.isFinite { return max(0, proposed) }
            return fallback.isFinite ? max(0, fallback) : 0
        }
        return CGSize(width: resolved(proposal.width, natural.width), height: resolved(proposal.height, natural.height))
    }

    static func heights(content: CGFloat, available: CGFloat, action: CGFloat, footer: CGFloat) -> (upper: CGFloat, lower: CGFloat) {
        let space = max(0, available - max(0, action) - max(0, footer))
        let lowerReserve = min(140, max(0, space - 120))
        let upperLimit = max(0, space - lowerReserve)
        let upperMinimum = min(120, space)
        let desired = content.isFinite ? max(upperMinimum, content) : .infinity
        let upper = desired <= upperLimit ? desired : min(upperLimit, max(upperMinimum, space / 2))
        return (upper, max(0, space - upper))
    }
}

/// A scroll viewport must accept the panel's allocated size, even if its content reports a larger ideal size.
struct CreationPanelViewport: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let natural = subviews.first?.sizeThatFits(proposal) ?? .zero
        return CreationPanelSizing.viewportSize(proposal: proposal, natural: natural)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let child = subviews.first else { return }
        let exact = ProposedViewSize(width: bounds.width, height: bounds.height)
        _ = child.sizeThatFits(exact)
        child.place(at: bounds.origin, anchor: .topLeading, proposal: exact)
    }
}

/// Measures the fixed rows and places the two scrolls without a preference/state feedback loop.
struct CreationPanelLayout: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 4 else { return }
        let width = bounds.width
        let intrinsic = ProposedViewSize(width: width, height: nil)
        let content = subviews[0].sizeThatFits(intrinsic).height
        let action = subviews[1].sizeThatFits(intrinsic).height
        let footer = subviews[3].sizeThatFits(intrinsic).height
        let sizes = CreationPanelSizing.heights(content: content, available: bounds.height, action: action, footer: footer)
        var y = bounds.minY
        for (index, height) in [sizes.upper, action, sizes.lower, footer].enumerated() {
            let exactProposal = ProposedViewSize(width: width, height: height)
            _ = subviews[index].sizeThatFits(exactProposal)
            subviews[index].place(at: CGPoint(x: bounds.minX, y: y), anchor: .topLeading,
                                  proposal: exactProposal)
            y += height
        }
    }
}

struct BatchWorkspaceSelection {
    private enum Display { case history, latest, row(SavedWork, String) }
    private var display = Display.history
    var revision = UUID()
    init() {}

    var followsLatest: Bool { if case .latest = display { true } else { false } }
    var pinnedWork: SavedWork? { if case .row(let work, _) = display { work } else { nil } }
    var rowID: String? { if case .row(_, let id) = display { id } else { nil } }

    mutating func showHistory() { display = .history; revision = UUID() }
    mutating func followLatest() { display = .latest; revision = UUID() }
    mutating func pin(_ work: SavedWork, rowID: String) { display = .row(work, rowID); revision = UUID() }
    mutating func invalidateReads() { revision = UUID() }
}

/// Web `.rtab`: the tab's icon before its word, 6pt apart, in the tab's colour (CanvasPanel.svelte:761・764).
private struct CanvasHeaderTab: View {
    let icon: InkuIconName
    let title: String
    let selected: Bool
    let compact: Bool
    let action: () -> Void
    @State private var hovered = false
    @Environment(\.isEnabled) private var isEnabled
    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) { InkuIcon(name: icon); Text(title) }.inkuFont(13, weight: selected ? .medium : .regular)
                .foregroundStyle(selected ? Color.primary : Color.secondary)
                .padding(.horizontal, compact ? 12 : 16).frame(minHeight: 38, maxHeight: .infinity).inkuPhoneTarget()
                .background(hovered && !selected && isEnabled ? InkuColor.bg2 : Color.clear)
                .overlay(alignment: .bottom) { Rectangle().fill(selected ? Color.accentColor : Color.clear).frame(height: 2) }
                .contentShape(Rectangle())
                .opacity(isEnabled ? 1 : 0.35)
        }.buttonStyle(.plain).onHover { hovered = $0 }
            .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The menu is above the canvas; its outside surface cannot receive a press on the menu itself.
@MainActor
private struct CreationRefinementMenuOverlay: View {
    @Bindable var model: AppModel
    @Bindable var ui: WorkspaceUIState
    let work: SavedWork?
    let saved: Bool
    let writingLocked: Bool
    @Binding var buttonHeight: CGFloat
    let onAction: (SavedWork, String) -> Void

    var body: some View {
        GeometryReader { geometry in
            ZStack(alignment: .topTrailing) {
                if ui.refinementMenuWorkID != nil {
                    Color.clear.contentShape(Rectangle())
                        .onTapGesture { ui.refinementMenuWorkID = nil }
                        .accessibilityHidden(true)
                }
                CreationRefinementMenu(model: model, ui: ui, work: work, saved: saved, writingLocked: writingLocked,
                    buttonHeight: $buttonHeight, availableHeight: max(0, geometry.size.height - 24), onAction: onAction)
                    .padding([.top, .trailing], 12)
            }
            .frame(width: geometry.size.width, height: geometry.size.height, alignment: .topTrailing)
            .inkuEndsEditingOnOutsidePress(isActive: ui.refinementMenuWorkID != nil) { ui.refinementMenuWorkID = nil }
        }
    }
}

/// Web WorkActionMenu's header variant, kept separate from the canvas's view type.
@MainActor
private struct CreationRefinementMenu: View {
    @Bindable var model: AppModel
    @Bindable var ui: WorkspaceUIState
    let work: SavedWork?
    let saved: Bool
    let writingLocked: Bool
    @Binding var buttonHeight: CGFloat
    let availableHeight: CGFloat
    let onAction: (SavedWork, String) -> Void
    @State private var contentHeight: CGFloat = 400
    private var display: DisplaySettings { model.display }

    private func title(_ work: SavedWork) -> String {
        let title = display.webCopy("workActionMenuTitle", "作品編集")
        switch model.workActionState(for: work) {
        case .userDDL: return title + " " + display.webCopy("workActionDdlOrigin", "（DDL直接生成作品）")
        case .lockedDescription: return title + " " + display.webCopy("descriptionLockedMark", "ロック")
        default: return title
        }
    }

    var body: some View {
        if let work, saved {
            VStack(alignment: .trailing, spacing: 6) {
                Button {
                    ui.refinementMenuWorkID = ui.refinementMenuWorkID == work.id ? nil : work.id
                } label: {
                    // WorkActionMenu.svelte:132: btn-refine before the word (Web `has-icon`, 5pt apart).
                    HStack(spacing: 5) { InkuIcon(name: .btnRefine); Text(display.webCopy("workActionRefine", "推敲する")) }.inkuFont(12)
                }
                .buttonStyle(InkuGhostButtonStyle())
                .shadow(color: .black.opacity(0.12), radius: 5, y: 2)
                .fixedSize()
                .background(GeometryReader { geometry in
                    Color.clear
                        .onAppear { buttonHeight = geometry.size.height }
                        .onChange(of: geometry.size.height) { _, height in buttonHeight = height }
                })
                .disabled(model.isBrowsingLocked)
                .inkuTooltip(model.isBrowsingLocked ? display.tooltip("生成中は推敲を開始できません。", serverKey: "workActionGenerationLocked")
                             : display.tooltip("作品の操作"))
                if ui.refinementMenuWorkID == work.id {
                    ScrollView {
                        SavedWorkRefinementPopover(model: model, work: work, title: title(work), onAction: { target, action in
                            ui.refinementMenuWorkID = nil
                            onAction(target, action)
                        }, writingLocked: writingLocked)
                        .fixedSize(horizontal: false, vertical: true)
                        .background(GeometryReader { geometry in
                            Color.clear
                                .onAppear { contentHeight = geometry.size.height }
                                .onChange(of: geometry.size.height) { _, height in contentHeight = height }
                        })
                    }
                    .frame(width: 260, height: min(contentHeight, max(0, availableHeight - buttonHeight - 6)))
                    .contentShape(Rectangle())
                    .overlay(RoundedRectangle(cornerRadius: 5).stroke(InkuColor.border2).allowsHitTesting(false))
                    .clipShape(RoundedRectangle(cornerRadius: 5))
                    .shadow(color: .black.opacity(0.16), radius: 8, y: 3)
                }
            }
            .inkuOnEscape(isActive: ui.refinementMenuWorkID == work.id) { ui.refinementMenuWorkID = nil }
        } else if work != nil, !model.isBusy {
            Text(display.webCopy("workActionSaveFirst", "推敲するには、先に作品を保存してください。"))
                .inkuFont(11).foregroundStyle(.tertiary).lineLimit(1)
                .padding(.horizontal, 9).padding(.vertical, 5)
                .background(InkuColor.panel.opacity(0.94), in: Capsule())
                .overlay(Capsule().stroke(InkuColor.border2))
                .shadow(color: .black.opacity(0.12), radius: 5, y: 2)
        }
    }
}

/// The picture and its corner controls form a separate, bounded SwiftUI type.
private struct CreationArtworkLayer: View {
    let canvas: AnyView
    let leftControls: AnyView
    let rightControls: AnyView
    let preview: AnyView
    let showPreview: Bool
    let phoneLayout: Bool
    @Binding var controlsSize: CGSize
    @Binding var cornerWidth: CGFloat
    let buttonHeight: CGFloat
    let display: DisplaySettings
    let work: SavedWork?

    @State private var leftWidth: CGFloat = 0
    @State private var rightWidth: CGFloat = 0

    private var measuredLeftControls: some View {
        leftControls.onGeometryChange(for: CGFloat.self) { $0.size.width } action: {
            leftWidth = $0
            cornerWidth = max(leftWidth, rightWidth)
        }
    }

    private var measuredRightControls: some View {
        rightControls.onGeometryChange(for: CGFloat.self) { $0.size.width } action: {
            rightWidth = $0
            cornerWidth = max(leftWidth, rightWidth)
        }
    }

    var body: some View {
        ZStack {
            canvas
            if !phoneLayout {
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .bottom, spacing: 0) {
                        measuredLeftControls
                        Spacer(minLength: 12)
                        measuredRightControls
                    }
                    VStack(alignment: .trailing, spacing: 8) {
                        measuredRightControls
                        measuredLeftControls.frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .onGeometryChange(for: CGSize.self) { $0.size } action: { controlsSize = $0 }
                .padding(.horizontal, 18).padding(.bottom, 14)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            }
            if showPreview { preview.frame(maxHeight: .infinity, alignment: .top).padding(.top, 12) }
            CanvasFallbackBadges(display: display, work: work)
                .padding(.top, phoneLayout ? 12 : 18 + buttonHeight)
                .padding(.trailing, 12)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
        }
    }
}

/// Web `.main-shell`: the input panel, its 18pt toggle, the canvas panel, and the history strip under both.
@MainActor
struct CreationView: View {
    @Bindable var model: AppModel
    @Bindable var history: HistoryModel
    @Bindable var automation: AutomationModel
    @Bindable var maintenance: LocalMaintenance
    @Bindable var ui: WorkspaceUIState
    @Binding var batchWorkspace: BatchWorkspaceSelection
    /// The refine workspace, shown in place of the canvas while it is open.
    var inlinePanel: AnyView? = nil
    /// The iPhone's 制作 tab (ios-app step 7): the work above the input panel, the canvas tools in the navigation bar.
    var phoneLayout = false
    let onReplayWork: (SavedWork) -> Void
    let onWorkAction: (SavedWork, String) -> Void
    let onLineageExport: (LineageExportRequest) -> Void
    var onPresentWork: () -> Void = {}
    var onWorkspaceWorkChange: (SavedWork?) -> Void = { _ in }
    private var controlsDisabled: Bool { model.isBusy || automation.isOccupied || imageBatch.running }
    private var browsingDisabled: Bool { model.isBrowsingLocked }
    @State private var showColorCatalogs = false
    @State private var showModelPicker = false
    @State private var showImageModelPicker = false
    @State private var showImageNotice = false
    @State private var editorComposing = false
    @State private var imageLoadError: String?
    @State private var imagePreview: CGImage?
    @State private var savedImageRecord: ExactJSON?
    private var imageBatch: ImageFolderBatch { automation.imageFolderBatch }
    @State private var batchKind = "description"
    @State private var pendingImageBatchRestart: Bool?
    @State private var showConditionDetails = false
    @State private var showPaperPicker = false
    @State private var showNewDDL = false
    @State private var rightPanelWidth: CGFloat = 0
    @State private var compactConditionsOpen = false
    @State private var canvasControlsSize = CGSize.zero
    @State private var canvasCornerWidth: CGFloat = 0

    private var compactCanvas: Bool { !phoneLayout && WorkspaceCanvasLayout.isCompact(width: rightPanelWidth) }
    @State private var rightPanelHeight: CGFloat = 0
    @State private var refinementMenuButtonHeight: CGFloat = 0
    @State private var savedProviders: [InkuHost.ProviderSettings] = []
    @State private var visionSettings: HostSettings?
    @State private var workspaceGeneration: (nodeID: String, depth: LineageDepth)?
    /// iPhone: a refinement chosen in the 作品編集 sheet, opened once the sheet has gone (one sheet at a time).
    @State private var pendingPhoneAction: (SavedWork, String)?
    @State private var phoneConditionsOpen = false
    @State private var phoneWorkDiagnostics: (workID: String, raw: String)?
    @State private var lineageMounted = false
    nonisolated static let lineageKeepSeconds: Double = 60
    nonisolated static func shouldUnmountLineage(tab: String, awaySeconds: Double) -> Bool {
        tab != "lineage" && awaySeconds >= lineageKeepSeconds
    }
    @State private var phoneCanvasAppearance = 0
    /// The 3D view's bridge; each appearance of the view mounts a new viewer through it.
    @State private var ddl3d = Ddl3DController()
    @Environment(\.inkuWindowSize) private var windowSize
    @Environment(\.inkuTooltipsCovered) private var covered
    @Environment(InkuFileDialogs.self) private var fileDialogs: InkuFileDialogs?
    private var isBatch: Bool { automation.workspaceInputMode == "batch" }
    private var isImage: Bool { automation.workspaceInputMode == "image" }
    private var workspaceCovered: Bool { ui.settingsOpen || ui.libraryOpen }
    private var batchWork: SavedWork? { batchWorkspace.pinnedWork ?? (batchWorkspace.followsLatest ? automation.observedWork : nil) }
    private var usesBatchWork: Bool { isBatch && batchWork != nil }
    private var workspaceWork: SavedWork? { usesBatchWork ? batchWork : model.displayedWork }
    private var workspaceIsPreview: Bool { !usesBatchWork && model.isPreview }
    private var hasSavedWorkspaceWork: Bool { workspaceWork?.trashed == false && !workspaceIsPreview }
    private var canInsertIntoBox: Bool {
        !isBatch && hasSavedWorkspaceWork && !controlsDisabled && !model.isBusy && workspaceWork?.ddl != nil && display.visible("ddl_tools")
    }
    private var display: DisplaySettings { model.display }
    @Environment(DDLImportController.self) private var importer

    /// `+page.svelte:3738-3779`: 440pt, and `min(400px, 42vw)` at 1180 or narrower.
    private var compactWindow: Bool { (windowSize?.width ?? 1320) <= 1180 }
    private var leftPanelWidth: CGFloat {
        let width = windowSize?.width ?? 1320
        return compactWindow ? min(400, width * 0.42) : 440
    }

    var body: some View {
        Group {
            if phoneLayout { phoneWorkspace } else { wideWorkspace }
        }
        .overlay(alignment: .trailing) {
            if ui.saijikiOpen && !phoneLayout { saijikiDrawer.transition(.move(edge: .trailing)) }
        }
        .animation(.easeOut(duration: 0.2), value: ui.saijikiOpen)
        .sheet(isPresented: $showColorCatalogs) {
            ColorCatalogView(model: model)
                .environment(\.inkuWindowSize, windowSize).inkuDialogFrame(.colorCatalog)
        }
        .sheet(isPresented: $showModelPicker) {
            BatchModelPickerView(model: model)
                .environment(\.inkuWindowSize, windowSize).inkuDialogFrame(.modelSelection)
        }
        .sheet(isPresented: $showImageModelPicker) {
            BatchModelPickerView(model: model, initialReference: model.imageVisionModel, immediateSelection: true,
                title: "Visionモデル", purpose: "vision", onSelection: { reference in
                    model.selectImageVisionModel(reference)
                }).environment(\.inkuWindowSize, windowSize).inkuDialogFrame(.modelSelection)
        }
        .alert(display.webCopy("imageTab", "画像"), isPresented: $showImageNotice) {
            Button(display.webCopy("imageUploadNoticeContinue", "了解して描画する")) {
                InkuEditorComposition.commitAll()
                model.imageWarningAcknowledged = true
                if let restart = pendingImageBatchRestart {
                    pendingImageBatchRestart = nil
                    Task { await imageBatch.run(app: model, restart: restart, provenance: imageProvenance) }
                } else { Task { await model.generate() } }
            }
            Button(display.localized("キャンセル"), role: .cancel) { pendingImageBatchRestart = nil }
        } message: {
            Text(display.webCopy("imageUploadNoticeMessage", "画像から描画を行う場合、画像データがAIにアップロードされます。アップロードされたデータの扱いは、ユーザーが指定したモデルと、それをホストするプロバイダの規約に準じます。\nセンシティブなデータをアップロードしないでください。"))
        }
        .sheet(isPresented: $showNewDDL) {
            NewDdlAuthoringSheet(model: model, onPendingReview: {
                batchWorkspace.showHistory()
                automation.selectInputTab("description", app: model)
                ui.exitCanvasFullScreen()
                ui.leftPanelCollapsed = false
                ui.libraryOpen = false; ui.settingsOpen = false; ui.workspaceTab = "artwork"
            })
                .environment(\.inkuWindowSize, windowSize).inkuDialogFrame(.ddlEditor)
        }
        .onChange(of: automation.workspaceInputMode) { _, mode in
            if mode == "batch" { batchWorkspace.invalidateReads() }
            model.activeDrawTab = mode == "image" ? "image" : mode == "batch" ? (batchKind == "image" ? "batch_image" : "batch_text") : "describe"
        }
        .onChange(of: batchKind) { _, kind in
            if isBatch { model.activeDrawTab = kind == "image" ? "batch_image" : "batch_text" }
        }
        .onChange(of: model.savedImageDDL) { _, value in
            if value != nil && !model.isBusy { automation.workspaceInputMode = "image" }
        }
        .onChange(of: model.inputMode) { _, value in
            if value == "description", isImage, model.selectedWork != nil { automation.workspaceInputMode = "description" }
        }
        .onChange(of: ui.workspaceTab, initial: true) { _, tab in
            batchWorkspace.invalidateReads()
            if tab == "lineage" { lineageMounted = true }
            if tab == "lineage", isBatch, batchWorkspace.followsLatest,
               let work = batchWork, let rowID = automation.observedRow?.id {
                batchWorkspace.pin(work, rowID: rowID)
            }
        }
        .onDisappear { batchWorkspace.invalidateReads() }
        // The lineage stays mounted for a short while after its tab is left (a quick return keeps its place), then goes,
        // so it no longer reloads on every save and library notice while the work tab is in front.
        .task(id: ui.workspaceTab) {
            guard lineageMounted, ui.workspaceTab != "lineage" else { return }
            try? await Task.sleep(for: .seconds(Self.lineageKeepSeconds))
            guard !Task.isCancelled, Self.shouldUnmountLineage(tab: ui.workspaceTab, awaySeconds: Self.lineageKeepSeconds) else { return }
            lineageMounted = false
        }
        .onChange(of: model.imageInput?.jpeg, initial: true) { _, data in imagePreview = data.flatMap(PlatformImage.load(data:)) }
        .onChange(of: model.savedImageDDL, initial: true) { _, data in savedImageRecord = data.flatMap { try? ExactJSON(data: $0) } }
        .task(id: model.providerSettingsRevision) {
            visionSettings = nil
            let settings = await model.hostSettings()
            guard !Task.isCancelled else { return }
            savedProviders = settings.providers
            visionSettings = settings
        }
        .task(id: lineageDepthRequest) {
            let request = lineageDepthRequest
            workspaceGeneration = nil
            guard let nodeID = request.nodeID,
                  let depth = try? await model.auxiliaryDatabase().lineageDepth(nodeID: nodeID),
                  !Task.isCancelled, lineageDepthRequest == request else { return }
            workspaceGeneration = (nodeID, depth)
        }
        .task(id: workspaceWork?.id) {
            guard let work = workspaceWork else { return }
            _ = try? await model.savedConfiguration(workID: work.id)
        }
        .onChange(of: workspaceWork?.id) { _, _ in
            onWorkspaceWorkChange(workspaceWork)
            // CanvasGenerationInfo follows the chosen work only when the setting says so.
            if !display.preferences.keepGenerationInfo { ui.generationInfoOpen = false }
        }
        .onAppear {
            if phoneLayout {
                // Re-request the visible work even if SwiftUI cancelled its hidden-tab render with the same SVG.
                phoneCanvasAppearance &+= 1
            } else {
                model.inputMode = "description"
                if !["off", "on"].contains(model.sketchMode) { model.sketchMode = "off" }
                if !["auto", "fixed"].contains(model.catalogMode) { model.catalogMode = "fixed" }
            }
            onWorkspaceWorkChange(workspaceWork)
        }
    }

    /// The Mac's and the iPad's workspace: the input panel and the canvas side by side over the history strip.
    private var wideWorkspace: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                // The 3D full screen keeps only the canvas area (Web requests full screen for `.canvas-area`).
                if !ui.leftPanelCollapsed && !ui.canvasFullScreen {
                    leftPanel.frame(width: leftPanelWidth).disabled(inlinePanel != nil)
                }
                if !ui.canvasFullScreen { leftPanelToggle }
                rightPanel
            }
            if display.visible("history") {
                VStack(spacing: 0) {
                    Rectangle().fill(InkuColor.border).frame(height: 1)
                    HistoryStripView(model: model, history: history, displayedWorkID: workspaceWork?.id,
                                     onSelectWork: { _ in batchWorkspace.showHistory() },
                                     workMenu: HistoryStripWorkMenu(writingDisabled: model.isBusy || automation.isOccupied,
                                                                    perform: onWorkAction,
                                                                    openLineage: { ui.workspaceTab = "lineage" }))
                        .disabled(inlinePanel != nil)
                }
                // Folded rather than removed in the 3D full screen, so the strip's reads are not restarted.
                .frame(height: ui.canvasFullScreen ? 0 : nil, alignment: .top)
                .clipped()
                .opacity(ui.canvasFullScreen ? 0 : 1)
                .allowsHitTesting(!ui.canvasFullScreen)
                .accessibilityHidden(ui.canvasFullScreen)
            }
        }
    }

    // MARK: - iPhone

    /// The iPhone's 制作 tab (ios-app step 7): the canvas above the input panel, which scrolls. The canvas keeps
    /// 40 % of the height the keyboard leaves. Lineage takes the whole tab. The canvas's corner tools move to the
    /// navigation bar's menu; its caption, star and revision mark stay in the row under it.
    private var phoneWorkspace: some View {
        GeometryReader { geometry in
            VStack(spacing: 0) {
                let showsLineage = ui.workspaceTab == "lineage" && workspaceWork != nil
                // Keep one canvas identity across both modes; changing a tab while this page is hidden must not
                // leave a newly created canvas with a cancelled render and no later request.
                canvasArea
                    .frame(height: showsLineage ? geometry.size.height : max(150, geometry.size.height * 0.4))
                    .simultaneousGesture(phoneSwipe, including: showsLineage ? .subviews : .all)
                if !showsLineage {
                    phoneWorkRow
                    ScrollViewReader { proxy in
                        ScrollView {
                            leftPanelContent(width: max(0, geometry.size.width - 32))
                                .padding(.vertical, 14).padding(.horizontal, 16)
                        }
                        .scrollDismissesKeyboard(.interactively)
                        .background(InkuColor.bg)
                        // A photo from the tab bar's camera: its run row (and stop) sits under the photo, below the
                        // panel's first screen, so the panel goes down to it once it shows.
                        .onChange(of: model.singleRunStatusVisible(in: "image")) { _, visible in
                            guard visible, ui.scrollToImageRun else { return }
                            ui.scrollToImageRun = false
                            withAnimation { proxy.scrollTo(Self.imageRunStatusID, anchor: .bottom) }
                        }
                    }
                }
            }
            .onAppear { rightPanelWidth = geometry.size.width; rightPanelHeight = geometry.size.height }
            .onChange(of: geometry.size) { _, size in rightPanelWidth = size.width; rightPanelHeight = size.height }
        }
        // As the wide workspace's canvas panel does (`rightPanel`).
        .task(id: workspaceWork?.id) {
            guard let work = workspaceWork, hasSavedWorkspaceWork, !Task.isCancelled else { return }
            await history.locate(app: model, workID: work.id)
            guard !Task.isCancelled, workspaceWork?.id == work.id else { return }
            await model.loadWorkActionState(work)
        }
        .toolbar { phoneToolbar }
        .inkuInlineNavigationTitle()
        .sheet(isPresented: Binding(get: { phoneLayout && ui.refinementMenuWorkID != nil && workspaceWork?.id == ui.refinementMenuWorkID },
                                    set: { if !$0 { ui.refinementMenuWorkID = nil } }),
               onDismiss: runPendingPhoneAction) { phoneRefinementSheet }
        .sheet(isPresented: Binding(get: { phoneLayout && ui.generationInfoOpen && workspaceWork != nil },
                                    set: { if !$0 { ui.generationInfoOpen = false } })) {
            if let work = workspaceWork {
                CreationWorkInfoView(model: model, work: work, tab: $ui.generationInfoTab, onClose: { ui.generationInfoOpen = false })
                    .id(work.id)
            }
        }
        .sheet(isPresented: Binding(get: { phoneLayout && ui.saijikiOpen }, set: { if !$0 { ui.saijikiOpen = false } })) {
            SaijikiView(model: model, onInsertWord: canInsertIntoBox
                        ? { model.ddlBoxInsertion = InkuEditorInsertion.vocabulary($0, atEndUnlessUsed: true) } : nil,
                        wordLanguage: model.shownDDLLanguage,
                        onClose: { ui.saijikiOpen = false })
        }
    }

    /// A sideways swipe on the canvas moves to the newer (right) or older (left) work, as ‹ and › do; a zoomed picture
    /// pans instead.
    private var phoneSwipe: some Gesture {
        DragGesture(minimumDistance: 24).onEnded { value in
            let dx = value.translation.width, dy = value.translation.height
            guard ui.canvasViewport.scale <= 1.01, abs(dx) > 60, abs(dx) > abs(dy) * 1.5 else { return }
            navigateHistory(delta: dx < 0 ? 1 : -1)
        }
    }

    /// The caption, star and revision mark; 最新 and the position; the shown work's conditions, folded.
    private var phoneWorkRow: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                canvasControls(.left)
                Spacer(minLength: 4)
                if history.canMoveNewer {
                    Button(display.webCopy("historyLatest", "最新")) { navigateHistory(boundary: "latest") }
                        .buttonStyle(InkuGhostButtonStyle())
                        .disabled(browsingDisabled)
                }
                if history.library.total > 0 {
                    Text("\((history.selectedIndex ?? 0) + 1) / \(history.library.total)")
                        .inkuFont(11).monospacedDigit().foregroundStyle(.secondary).fixedSize()
                }
            }
            if let work = workspaceWork, hasSavedWorkspaceWork,
               let diagnostics = phoneWorkDiagnostics, diagnostics.workID == work.id {
                let codes = RenderNoticeLayout.codes(raw: diagnostics.raw, phone: true, location: .canvas)
                if !codes.isEmpty {
                    RenderNotices(codes: codes, display: display).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            if let work = workspaceWork {
                // The conditions' fold is a row of its own so that its right end can hold the title and thesis
                // button (author 2026-12-08: "the conditions row's right end"; Web keeps it at the strip's right end).
                HStack(spacing: 8) {
                    Button { phoneConditionsOpen.toggle() } label: {
                        HStack(spacing: 6) {
                            Text(display.webCopy("displayedWorkConditions", "表示中作品の条件")).inkuFont(11).foregroundStyle(.secondary)
                            Image(systemName: "chevron.right").inkuFont(11).foregroundStyle(.tertiary)
                                .rotationEffect(.degrees(phoneConditionsOpen ? 90 : 0))
                            Spacer(minLength: 0)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityValue(display.localized(phoneConditionsOpen ? "展開中" : "折りたたみ中"))
                    workHeaderToggle
                }
                if phoneConditionsOpen { metaStrip(work, named: false).frame(maxWidth: .infinity, alignment: .leading) }
                // The canvas keeps its 40 % (author 2026-12-08); folded lines give their height to the input below.
                if !workHeaderCollapsed {
                    WorkTitleLine(model: model, work: work)
                    CompositionThesisLine(model: model, work: work)
                }
            }
        }
        .padding(.horizontal, 14).padding(.vertical, 6)
        .background(InkuColor.bg)
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
        .task(id: hasSavedWorkspaceWork ? workspaceWork?.id : nil) {
            phoneWorkDiagnostics = nil
            guard let id = hasSavedWorkspaceWork ? workspaceWork?.id : nil else { return }
            let raw = (try? await model.savedDiagnostics(workID: id)) ?? ""
            guard !Task.isCancelled, hasSavedWorkspaceWork, workspaceWork?.id == id else { return }
            phoneWorkDiagnostics = (id, raw)
        }
    }

    @ToolbarContentBuilder private var phoneToolbar: some ToolbarContent {
        ToolbarItem(placement: .principal) {
            Picker(display.localized("表示"), selection: Binding(get: { ui.workspaceTab == "lineage" ? "lineage" : "artwork" },
                                                               set: { ui.workspaceTab = $0 })) {
                Text(display.webCopy("tabCanvas", "作品")).tag("artwork")
                Text(lineageTab.label).accessibilityHint(lineageTab.tooltip).tag("lineage")
            }
            .pickerStyle(.segmented)
            .fixedSize()
            .disabled(workspaceWork == nil || browsingDisabled)
            .inkuTooltip(display.tooltip(lineageTab.tooltip))
        }
        ToolbarItem(placement: .primaryAction) {
            Menu {
                phoneWorkMenu
            } label: {
                InkuMenuIcon.label(display.localized("作品の操作"), .btnMore)
            }
            .disabled(workspaceWork == nil)
        }
        ToolbarItem(placement: .primaryAction) {
            Button(display.webCopy("workActionRefine", "推敲する")) {
                if let work = workspaceWork { ui.refinementMenuWorkID = work.id }
            }
            .disabled(!hasSavedWorkspaceWork || browsingDisabled)
        }
    }

    /// CreationCanvasControls' right corner, and the oldest work, as a menu.
    @ViewBuilder private var phoneWorkMenu: some View {
        if let work = workspaceWork {
            Section {
                if display.visible("work_tools") {
                    OnpuListenButton(model: model, ui: ui, work: work, saved: hasSavedWorkspaceWork,
                                     disabled: controlsDisabled || browsingDisabled, inMenu: true)
                }
                if workspaceWork != nil && Ddl3DInstallation.available {
                    Toggle(isOn: $ui.canvasThreeDimensional) { Label(display.webCopy("ddl3dMode", "2D / 3D表示"), systemImage: "cube") }
                }
                if display.visible("work_tools") {
                    Button { phonePerform(work, "presentation") } label: {
                        InkuMenuIcon.label(display.localized("プレゼンテーションモードを開く"), .btnPresentation)
                    }
                    .disabled(work.svg.isEmpty || browsingDisabled)
                }
            }
            Section {
                if display.visible("work_tools") {
                    SavedWorkExportMenu(model: model, count: hasSavedWorkspaceWork ? 1 : 0, symbolOnly: false,
                                        onAction: { phonePerform(work, $0) })
                        .disabled(!hasSavedWorkspaceWork || controlsDisabled)
                } else {
                    Button { phonePerform(work, "export-card") } label: {
                        Label(display.localized("共有カード"), systemImage: "square.and.arrow.down")
                    }
                    .disabled(!hasSavedWorkspaceWork || controlsDisabled)
                }
                Button { Task { await model.copyImage(work: work) } } label: {
                    Label(display.localized("クリップボードにコピー"), systemImage: "doc.on.clipboard")
                }
                .disabled(work.svg.isEmpty || controlsDisabled)
                if hasSavedWorkspaceWork && display.visible("detail_status") {
                    Button { phonePerform(work, "copy-hash") } label: {
                        Label(display.webCopy("historyIdCopyTitle", "クリックで作品のUUIDをコピーします"), systemImage: "number")
                    }
                    .disabled(browsingDisabled)
                }
            }
            Section {
                if display.visible("detail_status") {
                    Button { ui.generationInfoOpen = true } label: { Label(display.localized("生成情報"), systemImage: "info.circle") }
                        .disabled(browsingDisabled)
                }
                if display.visible("work_tools") {
                    Button { onReplayWork(work) } label: { Label(display.localized("再現を比較"), systemImage: "arrow.clockwise") }
                        .disabled(!hasSavedWorkspaceWork || controlsDisabled)
                    Button { ui.saijikiOpen = true } label: { Label(display.localized("歳時記を開く"), systemImage: "book") }
                        .disabled(browsingDisabled)
                }
            }
            Button { navigateHistory(boundary: "oldest") } label: {
                Label(display.localized("最古の履歴"), systemImage: "arrow.right.to.line")
            }
            .disabled(!history.canMoveOlder || browsingDisabled)
        }
    }

    /// CreationCanvasControls `perform`: browsing actions wait only for browsing, the others for the controls.
    private func phonePerform(_ work: SavedWork, _ action: String) {
        let allowed = SavedWorkActionState.isBrowsingAction(action) ? !browsingDisabled : !controlsDisabled
        guard allowed else { return }
        onWorkAction(work, action)
    }

    /// The Mac's 推敲する popover as a sheet. A chosen action opens its dialog after the sheet has gone.
    @ViewBuilder private var phoneRefinementSheet: some View {
        if let work = workspaceWork {
            NavigationStack {
                ScrollView {
                    SavedWorkRefinementActions(model: model, work: work, onAction: { target, action in
                        pendingPhoneAction = (target, action)
                        ui.refinementMenuWorkID = nil
                    }, writingLocked: automation.isOccupied)
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .navigationTitle(workActionTitle(work))
                .inkuInlineNavigationTitle()
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(display.localized("閉じる")) { ui.refinementMenuWorkID = nil }
                    }
                }
            }
            .presentationDetents([.medium, .large])
        }
    }

    private func runPendingPhoneAction() {
        guard let (work, action) = pendingPhoneAction else { return }
        pendingPhoneAction = nil
        onWorkAction(work, action)
    }

    // MARK: - Left panel

    /// Web `.left-panel` / `.panel-scroll`: padding 14×16 (12 at 1180 or narrower), 14 between sections.
    private var leftPanel: some View {
        VStack(alignment: .leading, spacing: 0) {
            if automation.running && automation.mode == "demo" { demoBanner }
            if display.visible("input_modes") { inputTabs }
            if isBatch && batchKind != "image" {
                batchKindPicker.padding(.vertical, 8)
                batchTextPanel
            } else {
                let hasLowerScroll = !isBatch && (workspaceWork != nil || model.patchReview != nil || !model.completionIssues.isEmpty || !model.diagnosticsJSON.isEmpty)
                let layout = hasLowerScroll ? AnyLayout(CreationPanelLayout()) : AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
                layout {
                    CreationPanelViewport {
                        ScrollView {
                            VStack(alignment: .leading, spacing: 14) {
                                if isBatch { batchKindPicker; imageFolderPanel }
                                else if isImage { imageInputPanel }
                                else {
                                    input
                                    if !InkuPanelPlatform.pinsNextConditions && display.visible("drawing_settings") { nextConditions }
                                }
                            }.frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 14)
                        }
                        .frame(minHeight: 0, maxHeight: .infinity, alignment: .top)
                    }
                    .frame(maxHeight: hasLowerScroll ? nil : .infinity)
                    .clipped()
                    .contentShape(Rectangle())
                    VStack(alignment: .leading, spacing: 0) {
                        // Outside the scrolled input, so a short panel never cuts the conditions at its edge.
                        if InkuPanelPlatform.pinsNextConditions && !isBatch && !isImage && display.visible("drawing_settings") { nextConditions }
                        Group {
                            if isBatch { imageFolderActions }
                            else if isImage { imageActions }
                            else { generationAction }
                        }.padding(.vertical, 8)
                        if isBatch { statusFooter }
                    }.frame(maxWidth: .infinity, alignment: .leading)
                    CreationPanelViewport {
                        VStack(alignment: .leading, spacing: 0) {
                            if !isBatch {
                                if let work = workspaceWork {
                                    CreationDisplayedProcess(model: model, work: work, saved: hasSavedWorkspaceWork,
                                                             disabled: controlsDisabled, onWorkAction: onWorkAction, pinned: true,
                                                             onNewDDL: isImage ? nil : { showNewDDL = true },
                                                             beforeReview: isImage ? savedImageRecord?["before_review"].string : nil)
                                        .frame(maxHeight: .infinity)
                                } else if model.patchReview != nil || !model.completionIssues.isEmpty || !model.diagnosticsJSON.isEmpty {
                                    ScrollView {
                                        VStack(alignment: .leading, spacing: 14) {
                                            PipelineCompletionView(model: model)
                                            PipelineDiagnosticsView(raw: model.diagnosticsJSON, display: display, pluginWords: model.pluginWords)
                                            if !isImage && display.visible("ddl_tools") { newDDLHeading }
                                        }.frame(maxWidth: .infinity, alignment: .leading)
                                    }.frame(maxHeight: .infinity)
                                } else if !isImage && display.visible("ddl_tools") {
                                    newDDLHeading
                                }
                            }
                        }.frame(maxWidth: .infinity, maxHeight: hasLowerScroll ? .infinity : nil, alignment: .topLeading)
                    }
                    .clipped()
                    .contentShape(Rectangle())
                    VStack(alignment: .leading, spacing: 0) {
                        if !isBatch { statusFooter }
                    }.frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .padding(.horizontal, compactWindow ? 12 : 16)
        .background(InkuColor.bg)
    }

    private func leftPanelContent(width: CGFloat) -> some View {
            VStack(alignment: .leading, spacing: 14) {
                if automation.running && automation.mode == "demo" { demoBanner }
                if display.visible("input_modes") { inputTabs }
                inputContents
                if !isBatch { PipelineCompletionView(model: model) }
                if !isBatch { PipelineDiagnosticsView(raw: model.diagnosticsJSON, display: display, pluginWords: model.pluginWords, phone: phoneLayout) }
                if !isBatch, let work = workspaceWork {
                    CreationDisplayedProcess(model: model, work: work, saved: hasSavedWorkspaceWork,
                                             disabled: controlsDisabled, onWorkAction: onWorkAction,
                                             onNewDDL: isImage ? nil : { showNewDDL = true },
                                             beforeReview: isImage ? savedImageRecord?["before_review"].string : nil)
                } else if !isBatch && !isImage && display.visible("ddl_tools") {
                    newDDLHeading
                }
                if !isBatch, display.visible("detail_status"), let work = workspaceWork {
                    CreationResultLog(model: model, work: work)
                }
                statusFooter
            }
            .frame(width: width, alignment: .leading)
    }

    private var newDDLHeading: some View {
        HStack {
            InkuIconLabel(icon: .labelDdl, title: display.localized("指示書")).inkuFont(12, weight: .semibold)
            Spacer()
            Button { showNewDDL = true } label: { InkuIconLabel(icon: .btnDdlNew, title: display.webCopy("ddlNewButton", "指示書を新規作成")) }
                .buttonStyle(InkuGhostButtonStyle()).disabled(controlsDisabled)
                .inkuTooltip(display.tooltip("記述を介さず、指示書を直接書いて独立した作品として描画します", serverKey: "tooltipDdlNew"))
        }
    }

    /// InputPanel.svelte:180-198: two equal underline tabs; a running tab carries a dot and `(n/N ↻r)`.
    private var inputTabs: some View {
        HStack(spacing: 0) {
            InkuPanelTab(title: display.webCopy("modeSingle", "記述"), selected: !isBatch && !isImage,
                         running: automation.inputTabRunning("description", app: model), icon: .tabDescribe) {
                automation.selectInputTab("description", app: model)
            }
            .inkuTooltip(display.tooltip("自由な自然言語で記述を入力して1枚ずつ描画します", serverKey: "tooltipInputTabSingle"))
            InkuPanelTab(title: display.webCopy("imageTab", "画像"), selected: isImage,
                         running: automation.inputTabRunning("image", app: model), icon: .tabImage) {
                automation.selectInputTab("image", app: model)
            }
            InkuPanelTab(title: display.webCopy("modeBatch", "バッチ"), selected: isBatch,
                         running: automation.inputTabRunning("batch", app: model), progress: batchProgress, icon: .tabBatch) {
                automation.selectInputTab("batch", app: model)
            }
            .inkuTooltip(display.tooltip("改行区切りで複数の記述を入力し、順次連続して描画します", serverKey: "tooltipInputTabBatch"))
        }
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1).allowsHitTesting(false) }
    }

    private var batchProgress: String {
        guard automation.running, automation.mode == "batch", !automation.rows.isEmpty else { return "" }
        let current = DrawPresentation.batchRow(activeID: automation.activeRow?.id, rows: automation.rows,
                                                completed: automation.completedCount, failed: automation.failedCount)
        guard current > 0 else { return "" }
        let retry = automation.currentRetryRound > 0 ? " ↻\(automation.currentRetryRound)" : ""
        return "(\(current)/\(automation.rows.count)\(retry))"
    }

    /// `+page.svelte` `.demo-running-banner`: a way back to the demo settings and the run status.
    private var demoBanner: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button(display.webCopy("demoOpenSettings", "デモの設定・進行状況")) {
                ui.showSettings(.demo)
            }.buttonStyle(InkuGhostButtonStyle())
            runStatus(label: automation.status, onStop: { Task { await automation.stop(app: model) } },
                      stopping: automation.stopping)
        }
        .padding(.vertical, 10)
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    private var inputContents: some View {
        VStack(alignment: .leading, spacing: 6) {
            if isBatch {
                batchKindPicker
                if batchKind == "image" { imageFolderPanel }
                else {
                    batchTextPanel
                }
            } else {
                if isImage { imageInputPanel } else {
                    input
                    if display.visible("drawing_settings") { nextConditions }
                    generationAction.padding(.top, 8)
                }
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
    }

    private var batchKindPicker: some View {
        Picker(display.localized("入力"), selection: $batchKind) {
            Text(display.webCopy("modeSingle", "記述")).tag("description")
            Text(display.webCopy("imageTab", "画像")).tag("image")
        }.pickerStyle(.segmented).disabled(controlsDisabled)
    }

    private var batchTextPanel: some View {
        BatchPanelView(model: model, automation: automation,
                       onObserveWork: { work, rowID in batchWorkspace.pin(work, rowID: rowID) },
                       followsLatestWork: batchWorkspace.followsLatest,
                       selectedRowID: batchWorkspace.rowID, observationRevision: $batchWorkspace.revision,
                       onNewBatch: { batchWorkspace.showHistory() }, ui: ui, actionFooter: AnyView(statusFooter))
    }

    private var imageFolderPanel: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                if imageBatch.folder.isEmpty {
                    Text(display.webCopy("imageFolderHint", "中の画像を名前の順に1枚ずつ描きます")).inkuFont(12).foregroundStyle(.secondary)
                } else {
                    Text(Self.imageFolderSummary(display: display, folder: imageBatch.folder, total: imageBatch.total, completed: imageBatch.completed))
                        .inkuFont(12).lineLimit(1).truncationMode(.middle)
                }
                Spacer(minLength: 0)
                Button(display.webCopy("imageFolderChoose", "フォルダを選ぶ")) {
                    Task {
                        guard let url = await fileDialogs?.choose(.folder()) else { return }
                        do { try await imageBatch.select(url, app: model) } catch { imageLoadError = error.localizedDescription }
                    }
                }.disabled(controlsDisabled || imageBatch.selecting)
            }
            DrawingConditionsHeading(model: model, batch: true, canvasID: model.canvasID, imageSelection: true,
                                     showPaperPicker: $showPaperPicker, showDetails: $showConditionDetails, hasDetails: false)
            imageVisionRow
            conditionRow(display.webCopy("colorCatalogButton", "色カタログ"), icon: .colorCatalog, value: catalogSummary, help: "") {
                showColorCatalogs = true
            }.disabled(controlsDisabled || model.catalogs.isEmpty)
            if imageBatch.hasJournal {
                Text("\(imageBatch.completed) / \(imageBatch.total) · \(display.localized("失敗")) \(imageBatch.failed)")
                ForEach(imageBatch.failures, id: \.self) { failure in
                    Text(failure).foregroundStyle(.red).inkuFont(12).textSelection(.enabled)
                }
                if imageBatch.uncertain > 0 {
                    Text(display.localized("前回の処理結果を確認できない画像があります。履歴を確認してください。"))
                        .foregroundStyle(.orange)
                }
            }
            if phoneLayout { imageFolderActions }
        }
    }

    private var imageFolderActions: some View {
        VStack(alignment: .leading, spacing: 6) {
            if imageBatch.hasJournal {
                if imageBatch.running {
                    BatchRunSummaryView(summary: imageBatch.summary, display: display)
                    RunStatusView(display: display, label: imageBatch.status, onStop: { Task { await imageBatch.stop(app: model) } }, journalModel: model,
                                  journalActive: imageBatch.drawing) { EmptyView() }
                } else {
                    HStack {
                        Button { startImageBatch(restart: false) } label: { InkuPaintLabel(title: display.localized("続きから描く")) }
                            .buttonStyle(InkuPaintButtonStyle())
                        Button(display.localized("最初から描く")) { startImageBatch(restart: true) }
                            .buttonStyle(InkuGhostButtonStyle())
                    }.disabled(model.isBusy || automation.isOccupied || imageBatch.total == 0 || model.imageVisionModel.isEmpty)
                }
            }
            if !imageBatch.status.isEmpty { Text(imageBatch.status).inkuFont(12) }
            if let error = imageBatch.error ?? imageLoadError { Text(error).foregroundStyle(.red).inkuFont(12) }
        }
    }

    private func startImageBatch(restart: Bool) {
        InkuEditorComposition.commitAll()
        if model.imageWarningAcknowledged { Task { await imageBatch.run(app: model, restart: restart, provenance: imageProvenance) } }
        else { pendingImageBatchRestart = restart; showImageNotice = true }
    }

    private var imageInputPanel: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                if let input = model.imageInput, let preview = imagePreview {
                    Image(decorative: preview, scale: 1).resizable().scaledToFill().frame(width: 40, height: 40).clipped()
                    VStack(alignment: .leading, spacing: 1) {
                        Text(model.imageFileName.isEmpty ? display.localized("写真") : model.imageFileName)
                            .inkuFont(12).lineLimit(1).truncationMode(.middle)
                        Text("\(input.originalWidth) × \(input.originalHeight)").inkuFont(11).foregroundStyle(.secondary)
                    }
                }
                Spacer(minLength: 0)
                // The iPhone takes photos from the camera in the tab bar (author 2026-11-13); the iPad, which has no
                // tab bar, keeps this button.
                if !phoneLayout {
                    InkuCameraButton(title: display.localized("撮影"), disabled: controlsDisabled) { data in
                        loadImage(data: data, fileName: nil)
                    }
                }
                InkuPhotoPickerButton(title: display.localized("写真から選ぶ"), disabled: controlsDisabled) { data in
                    loadImage(data: data, fileName: nil)
                }
                Button { chooseImage() } label: { InkuIconLabel(icon: .btnChooseImage, title: display.webCopy("imageChooseButton", "画像を選ぶ")) }
                    .buttonStyle(InkuGhostButtonStyle()).disabled(controlsDisabled)
            }
            .frame(minHeight: 40)
            if let imageLoadError { Text(imageLoadError).foregroundStyle(.red).inkuFont(12) }
            Text(display.webCopy("imageProvenanceLabel", "来歴")).inkuFont(12)
            editor(text: Binding(get: { model.imageProvenance }, set: { model.setImageProvenanceFromUser($0) }),
                   readOnly: model.savedImageDDL != nil && model.imageInput == nil, rows: 3,
                   placeholder: display.webCopy("imageProvenanceHint", "画像の出典や覚え書き。作品と一緒に記録し、描画には使いません。"))
            if savedImageRecord != nil {
                Text(display.localized("描き直すには画像を選び直してください。")).foregroundStyle(.secondary).inkuFont(12)
            }
            DrawingConditionsHeading(model: model, batch: false, canvasID: model.canvasID, imageSelection: true,
                                     showPaperPicker: $showPaperPicker, showDetails: $showConditionDetails, hasDetails: false)
            imageVisionRow
            conditionRow(display.webCopy("colorCatalogButton", "色カタログ"), icon: .colorCatalog, value: catalogSummary, help: "") {
                showColorCatalogs = true
            }.disabled(controlsDisabled || model.catalogs.isEmpty)
            if phoneLayout { imageActions }
        }
        .dropDestination(for: URL.self) { urls, _ in
            guard !controlsDisabled, let url = urls.first, url.isFileURL else { return false }
            loadImage(url)
            return true
        }
    }

    @ViewBuilder private var imageActions: some View {
            if model.singleRunStatusVisible(in: "image") {
                let label = model.status == display.localized("見比べる画を描いています…") ? model.status :
                    model.providerProgress.flatMap { $0.outcome == .running ? display.localized($0.stageTitleKey) : nil }
                    ?? display.webCopy("imageWritingDdl", "画像から指示書を書いています…")
                runStatus(label: label, onStop: { Task { await model.cancel() } }, stopping: false)
                    .id(Self.imageRunStatusID)
            } else {
                Button {
                    InkuEditorComposition.commitAll()
                    if model.imageWarningAcknowledged { Task { await model.generate() } }
                    else { showImageNotice = true }
                } label: { InkuPaintLabel(title: display.webCopy("generateButton", "描画する")) }.buttonStyle(InkuPaintButtonStyle()).disabled(!model.canGenerate || controlsDisabled)
            }
    }

    static let imageRunStatusID = "image-run-status"

    private var imageVisionRow: some View {
        let reference = model.imageVisionModel
        let unavailable = Self.imageVisionUnavailable(reference: reference, settings: visionSettings, facts: model.routingFacts)
        return DrawingConditionRow(display: display, label: display.webCopy("modelButton", "モデル"),
                                   value: model.modelDisplayName(reference, empty: display.localized("選択してください")),
                                   help: "Vision", unavailable: unavailable, icon: .drawingModel) { showImageModelPicker = true }
            .disabled(controlsDisabled)
    }

    static func imageFolderSummary(display: DisplaySettings, folder: String, total: Int, completed: Int) -> String {
        display.webCopyFormat("imageFolderSummary", "%@：%@ 枚（描き終えた %@ 枚）",
                              URL(fileURLWithPath: folder).lastPathComponent, String(total), String(completed))
    }

    static func imageVisionUnavailable(reference: String, settings: HostSettings?, facts: ProviderRoutingFacts = .init()) -> Bool {
        guard !reference.isEmpty, let settings else { return false }
        return !SettingsModel.isRegisteredModelAvailable(reference, purpose: "vision", settings: settings, facts: facts)
    }

    private func chooseImage() {
        Task {
            guard let url = await fileDialogs?.choose(InkuFileRequest(types: [.jpeg, .png, .gif, .tiff])) else { return }
            loadImage(url)
        }
    }

    private func loadImage(_ url: URL) {
        do { loadImage(data: try InkuSecurityScope.read(url), fileName: url.lastPathComponent) }
        catch { imageLoadError = model.failureMessage(error) }
    }

    /// A chosen file (`fileName`) or a photo, which has no file name and shows as one.
    private func loadImage(data: Data, fileName: String?) {
        do {
            let (image, provenance) = try model.preparedImage(data: data, fileName: fileName)
            model.setImageInput(image, fileName: fileName ?? display.localized("写真"), automaticProvenance: provenance)
            imageLoadError = nil
        } catch { imageLoadError = model.failureMessage(error) }
    }

    private func imageProvenance(url: URL) -> String {
        ImageProvenance.text(url: url, includeFileName: display.preferences.imageIncludeFileName ?? true,
                             includeExif: display.preferences.imageIncludeExif ?? true, language: display.preferences.language)
    }

    private var descriptionLocked: Bool { model.sourceLocked && model.selectedWork != nil }

    /// InputPanel.svelte:271-305: a 14px heading with a 12px hint, the box (14px, line 1.65), then the meter row.
    private var input: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 1) {
                    HStack(spacing: 8) {
                        InkuIconLabel(icon: .tabDescribe, title: display.webCopy("inputSectionLabel", "記述")).inkuFont(14, weight: .semibold)
                        if descriptionLocked {
                            Label(display.webCopy("descriptionLockedMark", "ロック"), systemImage: "lock").inkuFont(11, weight: .medium).foregroundStyle(.secondary)
                        }
                    }
                    Text(display.webCopy("inputSectionHint", "短い文で、表現したいものを入力。")).inkuFont(12).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                Button {
                    batchWorkspace.showHistory()
                    importer.clearMessage()
                    model.newWork()
                } label: { InkuIconLabel(icon: .btnNew, title: display.webCopy("clearInputBtn", "新規")) }
                .buttonStyle(InkuGhostButtonStyle())
                .disabled(controlsDisabled)
                .inkuTooltip(display.tooltip("入力をクリアする", serverKey: "tooltipInputClear"))
            }
            editor(text: $model.descriptionText, readOnly: descriptionLocked)
            if descriptionLocked {
                Text(display.webCopy("pipelineDescriptionLocked", "この作品はDDLを編集しているため、記述は固定しています。"))
                    .inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            // InputPanel.svelte:308-311 `.input-meta-row`: the comment hint at the left, the meter at the right.
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(display.webCopy("inputCommentHint", "[括弧内文字列はコメント扱い]")).inkuFont(12).foregroundStyle(.tertiary)
                Spacer(minLength: 0)
                DescriptionMeterView(model: model, text: model.descriptionText)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// InputPanel.svelte:201-262,445-503: "次に描く条件", two rows with a 変更 button, then the compact row.
    private var nextConditions: some View {
        VStack(alignment: .leading, spacing: 6) {
            DrawingConditionsHeading(model: model, batch: false, canvasID: model.canvasID,
                                     showPaperPicker: $showPaperPicker, showDetails: $showConditionDetails)
                .popover(isPresented: $showConditionDetails) { conditionDetails.inkuPopoverContent() }
                .padding(.top, 8).padding(.bottom, 2)
            conditionRow(display.webCopy("modelButton", "モデル"), icon: .drawingModel,
                         value: model.modelDisplayName(model.nextBatchDrawingModelReference, empty: display.localized("選択してください")),
                         help: display.tooltip("次の作品の描画モデルを選びます。", serverKey: "tooltipInputModel"),
                         showsPlan: model.nextBatchDrawingModelReference.hasPrefix("chatgpt:")) { showModelPicker = true }
                .disabled(controlsDisabled)
            Rectangle().fill(InkuColor.border).frame(height: 1)
            conditionRow(display.webCopy("colorCatalogButton", "色カタログ"), icon: .colorCatalog, value: catalogSummary,
                         help: tip("次の作品の配色を選びます。")) { showColorCatalogs = true }
                .disabled(controlsDisabled || model.catalogs.isEmpty)
                .accessibilityLabel(display.localized("色カタログを開く"))
                .accessibilityValue(catalogSummary)
            Rectangle().fill(InkuColor.border).frame(height: 1)
            if model.inputMode == "description" {
                DrawConditionsView(model: model, sketch: model.sketchMode, onSketch: { model.sketchMode = $0 }, wild: model.wild)
                    .disabled(controlsDisabled)
                    .padding(.bottom, 8)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var catalogSummary: String {
        DrawPresentation.catalogSummary(mode: model.catalogMode, id: model.catalogID, catalogs: model.catalogs,
            auto: display.webCopy("colorCatalogAuto", "記述から自動選択"),
            random: display.localized("ランダム"), missing: display.localized("未記録"))
    }

    private func conditionRow(_ label: String, icon: InkuIconName, value: String, help: String, showsPlan: Bool = false, action: @escaping () -> Void) -> some View {
        DrawingConditionRow(display: display, label: label, value: value, help: help, showsPlan: showsPlan, icon: icon, action: action)
    }

    private var conditionDetails: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(display.localized("生成条件の詳細")).inkuFont(14, weight: .semibold)
            Picker(display.localized("配色の選び方"), selection: $model.catalogMode) {
                Text(display.localized("指定")).tag("fixed")
                Text(display.localized("記述から選択")).tag("auto")
            }.inkuTooltip(tip("次の作品の配色を選びます。"))
            TextField(display.localized("シード（空欄で新規）"), text: $model.seedText).textFieldStyle(.roundedBorder)
                .inkuTooltip(tip("空欄なら次の描画で新しいシードを使います。"), focus: .text)
        }.padding(16).inkuFixedWidth(360).disabled(controlsDisabled)
    }

    /// InputPanel.svelte:308-337: the paint button, or the run status while drawing.
    private var generationAction: some View {
        VStack(alignment: .leading, spacing: 10) {
            if model.inputMode == "description" && !model.hasAvailableNextDrawingModel {
                Button {
                    ui.showSettings(.drawingGuidance(hasConnection: model.hasDrawingConnection))
                } label: {
                    Label(display.localized(model.hasDrawingConnection
                        ? "描くときのデフォルトで、使える描画モデルを選んでください。"
                        : "モデル設定で接続先を追加してください。"), systemImage: "gearshape")
                        .inkuFont(13).multilineTextAlignment(.leading)
                }
                .buttonStyle(.plain)
                .foregroundStyle(.secondary)
                .disabled(browsingDisabled)
            }
            if model.inputMode == "description" && model.hasNextDrawingModel && ui.drawingKeyMissing {
                // R6: the Web has no first-run guide (its keys live on the Server); this points to the connection page.
                VStack(alignment: .leading, spacing: 6) {
                    Text(display.localizedFormat("描画モデル（%@）の接続先にAPIキーがありません。設定の「モデル設定」でAPIキーを入力すると描けます。",
                                                 model.nextDrawingModelReference))
                        .inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    Button(display.localized("接続設定を開く")) { ui.showSettings(.models) }
                        .buttonStyle(InkuGhostButtonStyle(prominent: true))
                        .disabled(browsingDisabled)
                }
                .padding(.vertical, 8).padding(.horizontal, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 4).fill(InkuColor.panel))
                .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2))
            }
            if automation.isOccupied {
                Button { Task { await automation.stop(app: model) } } label: {
                    Label(display.localized(automation.stopping ? "停止中" : "停止"), systemImage: "stop.fill")
                }
                .buttonStyle(InkuPaintButtonStyle())
                .disabled(!automation.running || automation.stopping)
            } else if model.singleRunStatusVisible(in: "description") {
                runStatus(label: model.status, onStop: { Task { await model.cancel() } }, stopping: false)
            } else if descriptionLocked {
                // InputPanel.svelte:326-334: a held work is drawn from its description only as a new work, named as such.
                Button { InkuEditorComposition.commitAll(); batchWorkspace.showHistory(); Task { await model.forkDescription() } } label: {
                    InkuPaintLabel(title: display.webCopy("pipelineForkDescription", "この記述から新しい作品を作る"))
                }
                .buttonStyle(InkuPaintButtonStyle())
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(!model.canForkDescription || automation.isOccupied || workspaceCovered)
                .inkuTooltip(display.tooltip("この記述をそのまま使って、新しい作品として描き直します。", serverKey: "tooltipForkDescription"))
            } else {
                Button { InkuEditorComposition.commitAll(); batchWorkspace.showHistory(); Task { await model.generateDescription() } } label: {
                    InkuPaintLabel(title: display.webCopy("submitBtn", "生成"))
                }
                .buttonStyle(InkuPaintButtonStyle())
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(!model.canGenerateDescription || automation.isOccupied || workspaceCovered)
                .inkuTooltip(tip("入力と次の生成条件から作品を描きます。"))
            }
        }
    }

    /// Web RunStatus.svelte: mascot, the stage and its provider facts, and the stop button, in one bordered box.
    @ViewBuilder private func runStatus(label: String, onStop: @escaping () -> Void, stopping: Bool) -> some View {
        RunStatusView(display: display, label: label, stopping: stopping, stopTooltip: tip("実行中の描画を停止します。"),
                      stopsWithEscape: !workspaceCovered, onStop: onStop, journalModel: model) { ProviderProgressView(model: model, embedded: true) }
    }

    /// The native status line and the backup and result-log reports, which the Web has no place for.
    @ViewBuilder private var statusFooter: some View {
        let status = automation.running ? automation.status : model.status
        if !status.isEmpty || !maintenance.backupStatus.isEmpty || !maintenance.logStatus.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                if !status.isEmpty && !model.isBusy { Text(display.message(status)).inkuFont(12).lineLimit(2) }
                if !maintenance.backupStatus.isEmpty { Text(display.message(maintenance.backupStatus)).inkuFont(11) }
                if !maintenance.logStatus.isEmpty { Text(display.message(maintenance.logStatus)).inkuFont(11) }
            }
            .foregroundStyle(.secondary)
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// InputPanel.svelte:292-304: the textarea over LabelHighlight, which paints the numbers and comments grey.
    private func editor(text: Binding<String>, readOnly: Bool = false, rows: CGFloat = 5, placeholder: String? = nil) -> some View {
        let scale = display.preferences.textScale
        return ZStack(alignment: .topLeading) {
            InkuTextEditor(text: text, isEditable: !readOnly, accessibilityLabel: display.localized("記述"), style: .description,
                           onComposingChanged: { editorComposing = $0 })
                .disabled(controlsDisabled)
            if text.wrappedValue.isEmpty && !editorComposing {
                Text(placeholder ?? display.webCopy("inputPlaceholder", "山の向こうに月が昇る")).inkuFont(14).foregroundStyle(.tertiary)
                    .padding(.vertical, 9).padding(.horizontal, 10).allowsHitTesting(false)
            }
        }
        // Five rows at 14px with line height 1.65, as `rows="5"`.
        .frame(height: (rows * 14 * 1.65 + 18) * scale)
        .background(readOnly ? InkuColor.bg2 : InkuColor.panel, in: RoundedRectangle(cornerRadius: 4))
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border2, style: StrokeStyle(lineWidth: 1, dash: readOnly ? [4, 3] : [])))
    }

    private var leftPanelToggle: some View {
        let title = display.localized(ui.leftPanelCollapsed ? "記述エリアを開く" : "記述エリアを畳む")
        return Button { ui.leftPanelCollapsed.toggle() } label: {
            Text(ui.leftPanelCollapsed ? "›" : "‹").inkuFont(13).foregroundStyle(.secondary)
                .frame(width: 18).frame(maxHeight: .infinity)
                .background(InkuColor.bg2)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .overlay(alignment: .trailing) { Rectangle().fill(InkuColor.border).frame(width: 1) }
        .accessibilityLabel(title)
        .inkuTooltip(display.preferences.showTooltips ? title : "")
    }

    // MARK: - Canvas panel

    private var rightPanel: some View {
        VStack(spacing: 0) {
            if inlinePanel == nil && !ui.canvasFullScreen { AnyView(tabsRow) }
            AnyView(canvasArea)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onGeometryChange(for: CGSize.self) { $0.size } action: { size in
            rightPanelWidth = size.width; rightPanelHeight = size.height
        }
        .task(id: workspaceWork?.id) {
            guard let work = workspaceWork, hasSavedWorkspaceWork, !Task.isCancelled else { return }
            await history.locate(app: model, workID: work.id)
            guard !Task.isCancelled, workspaceWork?.id == work.id else { return }
            await model.loadWorkActionState(work)
        }
    }

    private struct LineageDepthRequest: Equatable {
        let nodeID: String?
        let historyCount: Int
        let mutationRevision: Int
    }

    private var lineageDepthRequest: LineageDepthRequest {
        LineageDepthRequest(nodeID: hasSavedWorkspaceWork ? workspaceWork?.lineageNodeID : nil,
                            historyCount: history.library.total,
                            mutationRevision: model.library.mutationRevision(for: workspaceWork?.id))
    }

    private var lineageTab: LineageTabText {
        let nodeID = lineageDepthRequest.nodeID
        let depth = workspaceGeneration?.nodeID == nodeID ? workspaceGeneration?.depth : nil
        return LineageTabText(japanese: display.preferences.language != "en", hasWork: workspaceWork != nil,
                              pending: nodeID != nil && depth == nil, maximum: depth?.maximum, current: depth?.current)
    }

    /// Web `panelFoldSettings.workHeaderCollapsed` (`inku-work-header-collapsed`): kept in interface.json, open by default.
    private var workHeaderCollapsed: Bool { display.preferences.workHeaderCollapsed ?? false }

    /// Web `.work-header-toggle` (Build 1608): the history strip's icons in its 28 x 24 face, folding the title and
    /// thesis lines together.
    private var workHeaderToggle: some View {
        Button { display.preferences.workHeaderCollapsed = !workHeaderCollapsed } label: {
            InkuIcon(name: workHeaderCollapsed ? .historyExpand : .historyCollapse)
        }
        .buttonStyle(LibraryGhostButtonStyle(minWidth: 28, minHeight: 24, horizontalPadding: 0))
        .accessibilityLabel(display.webCopy(workHeaderCollapsed ? "workHeaderExpand" : "workHeaderCollapse", workHeaderCollapsed ? "作品名と命題を表示" : "作品名と命題を仕舞う"))
        .inkuTooltip(display.tooltipValue(display.webCopy(workHeaderCollapsed ? "workHeaderExpand" : "workHeaderCollapse", workHeaderCollapsed ? "作品名と命題を表示" : "作品名と命題を仕舞う")))
    }

    /// The conditions share the tabs' row above 45em, and wrap below it on narrow panels.
    private var tabsRow: some View {
        let scale = display.preferences.textScale
        let wide = !compactCanvas && rightPanelWidth > 45 * 13 * scale
        let compact = !wide
        let showsMeta = workspaceWork != nil
        return VStack(spacing: 0) {
            HStack(spacing: 0) {
                CanvasHeaderTab(icon: .tabWork, title: display.webCopy("tabCanvas", "作品"), selected: ui.workspaceTab != "lineage", compact: compact) {
                    ui.workspaceTab = "artwork"
                }
                .inkuTooltip(display.tooltip("描画された作品のキャンバスを表示します", serverKey: "tooltipCanvasTabCanvas"), placement: .bottom)
                CanvasHeaderTab(icon: .btnLineageVertical, title: lineageTab.label, selected: ui.workspaceTab == "lineage", compact: compact) {
                    ui.workspaceTab = "lineage"
                }
                .disabled(workspaceWork == nil || browsingDisabled)
                .inkuTooltip(display.tooltip(lineageTab.tooltip), placement: .bottom)
                if wide && showsMeta, let work = workspaceWork {
                    Rectangle().fill(InkuColor.border).frame(width: 1).padding(.vertical, 5).padding(.leading, 16)
                    metaStrip(work).frame(maxWidth: .infinity, alignment: .leading)
                } else { Spacer(minLength: 0) }
                // Web CanvasPanel.svelte:810-823: the Work tab's last item, right of the conditions (8 apart), and at
                // the tabs' right end when the conditions wrap below; shown with or without a work, as on the Web.
                if ui.workspaceTab != "lineage" {
                    workHeaderToggle.padding(.leading, wide && showsMeta ? 8 : 0)
                }
            }.fixedSize(horizontal: false, vertical: true)
            if !wide && showsMeta, let work = workspaceWork {
                Group {
                    if compactCanvas {
                        DisclosureGroup(isExpanded: $compactConditionsOpen) {
                            ScrollView { metaStrip(work, named: false) }
                                .frame(height: 96)
                        } label: {
                            Text(display.webCopy("displayedWorkConditions", "表示中作品の条件"))
                                .inkuFont(11).foregroundStyle(.secondary).lineLimit(1)
                        }
                        .padding(.vertical, 5)
                    } else {
                        metaStrip(work)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .top) { Rectangle().fill(InkuColor.border).frame(height: 1) }
            }
            if let work = workspaceWork {
                // Web CanvasPanel: the title line is the Work tab's; the lineage tab has none. The button folds both
                // lines on the Work tab only; the lineage tab's thesis line stays as it was (plan 2026-12-08).
                let lineage = ui.workspaceTab == "lineage"
                if !lineage && !workHeaderCollapsed { WorkTitleLine(model: model, work: work) }
                if lineage || !workHeaderCollapsed { CompositionThesisLine(model: model, work: work) }
            }
        }
        .padding(.horizontal, wide ? 16 : 10)
        .background(InkuColor.bg)
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    /// `named`: the strip names itself for VoiceOver (Web `role="group" aria-label`), except inside a disclosure
    /// whose label already says the same words.
    private func metaStrip(_ work: SavedWork, named: Bool = true) -> some View {
        let recordedState = model.workActionState(for: work)
        let isImage = recordedState == .image || (!usesBatchWork && model.selectedWorkID == work.id && model.savedImageDDL != nil)
        let options = model.cachedRecordedOptions(workID: work.id, isImage: isImage) ?? [:]
        let naming = ModelNaming(providers: savedProviders, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language)
        let unavailable = display.webCopy("drawOptionsUnavailable", "N/A")
        let size = ByteCountFormatter.string(fromByteCount: Int64(work.svg.utf8.count), countStyle: .file)
        let created = Date(timeIntervalSince1970: Double(work.at) / 1000).formatted(.dateTime.year().month(.twoDigits).day(.twoDigits).hour().minute())
        func label(_ key: String) -> String {
            switch key {
            case "models": return isImage ? display.webCopy("drawDefaultsVision", "画像を読むモデル") : display.webCopy("drawDefaultsModel", "描画モデル")
            case "catalog": return display.webCopy("colorCatalogButton", "色カタログ")
            case "route": return display.webCopy("drawDefaultsRoute", "描き方")
            case "sketch": return display.webCopy("sketchLabel", "写生")
            case "composition": return display.webCopy("drawDefaultsComposition", "構図・法則・配色")
            case "placement": return display.webCopy("drawDefaultsPlacement", "位置の書き方")
            case "wild": return display.webCopy("wildButton", "筆致制限を外す")
            default: return display.webCopy("drawDefaultsCanvas", "キャンバス")
            }
        }
        func value(_ key: String) -> String {
            guard let raw = options[key], !(raw is NSNull) else { return unavailable }
            if let text = raw as? String {
                switch text {
                case "on": return display.webCopy("drawDefaultsOn", "オン")
                case "off": return display.webCopy("drawDefaultsOff", "オフ")
                case "read_and_draw": return display.webCopy("drawDefaultsRead", "言葉で描く")
                case "stages": return display.webCopy("drawDefaultsStages", "型で描く")
                default: return key == "canvas_aspect" ? model.canvases.first(where: { $0.id == text })?.label ?? text : text
                }
            }
            guard let object = raw as? [String: Any] else { return unavailable }
            if key == "catalog" {
                let id = object["id"] as? String
                let name = ColorCatalogDisplay.name(id: id) ?? unavailable
                let mode = object["mode"] as? String
                let modeName = mode == "auto" ? (DrawOptionsCore.catalogFellBack(options)
                        ? display.webCopy("colorCatalogAutoFailed", "自動に失敗し、既定")
                        : display.webCopy("colorCatalogAuto", "記述から自動選択"))
                    : mode == "fixed" ? display.webCopy("drawDefaultsFixed", "固定") : unavailable
                return name + " (" + modeName + ")"
            }
            if key == "models" {
                func name(_ key: String) -> String { (object[key] as? String).map(naming.displayName) ?? unavailable }
                if object["vision"] as? String != nil { return name("vision") }
                let first = name("stage1"), second = name("stage2")
                return first == second ? first : first + " / " + second
            }
            return unavailable
        }
        // Web CanvasPanel.svelte:768-805: no heading and no lineage words on the strip; each item is its icon and
        // its value, and the group's name is the heading for VoiceOver alone.
        return WrappingHStack(spacing: 14) {
            ForEach(DrawOptionPresentation.keys(isImage: isImage).filter {
                if $0 == "placement" { return display.positionNotationLabel(options[$0] as? String) != nil }
                return recordedState != nil || !["route", "sketch", "composition", "models"].contains($0)
            }, id: \.self) { key in
                if key == "placement", let text = display.positionNotationLabel(options[key] as? String) {
                    metaField(.icon(Self.statusLineIcon(key), label(key)), text)
                } else if key == "models", let models = options[key] as? [String: Any],
                   let first = models["stage1"] as? String, let second = models["stage2"] as? String, first != second {
                    modelMetaField(label(key), first: naming.displayName(first), second: naming.displayName(second))
                } else if key == "sketch", let onOff = options[key] as? String {
                    let short = DrawPresentation.sketchShort(work.sketchState, japanese: display.preferences.language != "en")
                    let note = DrawPresentation.sketchNote(work.sketchState, japanese: display.preferences.language != "en")
                    metaField(.icon(Self.statusLineIcon(key), label(key)), short + " (" + value(key) + ")", tooltip: (note.isEmpty ? short : note) + " — " + (onOff == "on" ? display.webCopy("drawDefaultsOn", "オン") : display.webCopy("drawDefaultsOff", "オフ")))
                } else { metaField(.icon(Self.statusLineIcon(key), label(key)), value(key)) }
            }
            metaField(.icon(.svgSize, display.label("サイズ", "Size")), size)
            metaField(.icon(.created, display.label("作成", "Created")), created)
        }
        .padding(.leading, !compactCanvas && rightPanelWidth > 45 * 13 * display.preferences.textScale ? 16 : 0)
        .padding(.vertical, 5)
        .accessibilityElement(children: .combine)
        .accessibilityLabel { label in
            if named { Text(display.webCopy("displayedWorkConditions", "表示中作品の条件")) }
            label
        }
        .task(id: AppModel.RecordedOptionsKey(workID: work.id, isImage: isImage)) {
            _ = try? model.prepareRecordedOptions(work, isImage: isImage)
            // The selected work's options are made again when its saved context arrives; a batch's work is
            // read here, so its strip also says an automatic catalog choice fell back (I-730).
            if usesBatchWork { await model.resolveRecordedCatalog(work, isImage: isImage) }
        }
    }

    /// Web `drawOptionRows` key → `StatusLineIcon`'s shape (`StatusLineIcon.svelte` `SHAPE_OF`).
    private static func statusLineIcon(_ key: String) -> InkuIconName {
        switch key {
        case "models": .drawingModel
        case "catalog": .colorCatalog
        case "route": .drawRoute
        case "placement": .btnChangeLayout
        case "sketch": .sketch
        case "composition": .composition
        case "wild": .liftStrokeLimit
        default: .canvas
        }
    }

    private enum MetaLabel {
        /// Web `StatusLineIcon`: the icon in place of the item's word, which becomes its VoiceOver name and bubble.
        case icon(InkuIconName, String)
        /// The two-model line's 解釈 and 描画, words on the Web too (`.render-meta-model-stage`).
        case text(String)
    }

    /// The size of the strip's values (`inkuFont`); the Web sets them in 11 (`.render-meta-item strong`).
    private static let metaValueSize = 12.0

    /// Web `StatusLineIcon.svelte`, measured against the values (2026-12-07): the Web's icon is 16 beside an 11
    /// value, so here 16 × 12 / 11 beside the 12 value. The Web's shared lift of 0.09em makes up for its CSS line
    /// box (line-height 1.5, the icon centred on the box), whose centre falls below the letters'; the stack here
    /// centres the icon on the text's own frame, already on the letters (0.25 pt off at 4x), so that lift is not
    /// copied. The clock's extra 0.06em (it looked low beside the flat-bottomed digits) is, against the value's size.
    private func metaIcon(_ icon: InkuIconName, _ label: String) -> some View {
        InkuIcon(name: icon, dim: true).scaled(Self.metaValueSize / 11).named(label, tooltip: display.tooltipValue(label))
            .offset(y: icon == .created ? -0.06 * Self.metaValueSize * display.preferences.textScale : 0)
    }

    private func metaField(_ label: MetaLabel, _ value: String, tooltip: String? = nil) -> some View {
        HStack(spacing: 5) {
            switch label {
            case let .icon(icon, label):
                metaIcon(icon, label)
            case let .text(label):
                Text(label).inkuFont(11).foregroundStyle(.tertiary)
            }
            Text(value).inkuFont(Self.metaValueSize).foregroundStyle(.secondary).lineLimit(1).truncationMode(.tail)
                .inkuTooltip(display.tooltipValue(tooltip ?? value))
        }.frame(maxWidth: 280 * display.preferences.textScale, alignment: .leading)
    }

    private func modelMetaField(_ label: String, first: String, second: String) -> some View {
        // The icon stands centred on the first line, as the one-line items' icons do.
        HStack(alignment: .inkuFirstRowCenter, spacing: 5) {
            metaIcon(.drawingModel, label)
            VStack(alignment: .leading, spacing: 1) {
                metaField(.text(display.webCopy("drawOptionsStage1Short", "解釈")), first)
                    .alignmentGuide(.inkuFirstRowCenter) { $0[VerticalAlignment.center] }
                metaField(.text(display.webCopy("drawOptionsStage2Short", "描画")), second)
            }
        }.frame(maxWidth: 280 * display.preferences.textScale, alignment: .leading)
    }

    private func workActionTitle(_ work: SavedWork) -> String {
        let title = display.webCopy("workActionMenuTitle", "作品編集")
        switch model.workActionState(for: work) {
        case .userDDL: return title + " " + display.webCopy("workActionDdlOrigin", "（DDL直接生成作品）")
        case .lockedDescription: return title + " " + display.webCopy("descriptionLockedMark", "ロック")
        default: return title
        }
    }

    /// CanvasPanel `.canvas-area`: no outer margin; navigation sits on the sides, the corner controls on the work.
    private var canvasArea: some View {
        ZStack {
            InkuColor.bg2
            if let inlinePanel {
                // refinement-workspace.css:6: `min(1120px, 100% − 136px)` wide and 28pt short of the area.
                inlinePanel
                    .frame(maxWidth: min(1120, max(320, rightPanelWidth - 136)))
                    .background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).stroke(InkuColor.border2))
                    .padding(.vertical, 14)
            } else {
                let showsLineage = ui.workspaceTab == "lineage" && workspaceWork != nil
                AnyView(artwork)
                    .environment(\.inkuTooltipsCovered, covered || showsLineage || (phoneLayout && workspaceCovered))
                    .opacity(showsLineage ? 0 : 1)
                    .allowsHitTesting(!showsLineage)
                    .accessibilityHidden(showsLineage)
                if phoneLayout { mountedLineage(showsLineage: showsLineage) }
            }
        }
        .overlay {
            if !phoneLayout, inlinePanel == nil {
                mountedLineage(showsLineage: ui.workspaceTab == "lineage" && workspaceWork != nil)
            }
        }
        .overlay(alignment: .leading) {
            if display.visible("history") && inlinePanel == nil && !phoneLayout { navigationLeft.padding(.leading, 14) }
        }
        .overlay(alignment: .trailing) {
            if display.visible("history") && inlinePanel == nil && !phoneLayout { navigationRight.padding(.trailing, 14) }
        }
        .overlay(alignment: .topTrailing) {
            if ui.generationInfoOpen, inlinePanel == nil, !phoneLayout, let work = workspaceWork { generationInfoDrawer(work) }
        }
        .overlay(alignment: .bottomTrailing) {
            // CanvasPanel.svelte:1273: `.lineage-generation-info-control`, 178 from the right and 14 up, left of where the work tab's
            // four controls sit; the lineage keeps a 64 pt margin under it.
            if ui.workspaceTab == "lineage", workspaceWork != nil, inlinePanel == nil, !phoneLayout, display.visible("detail_status") {
                LineageGenerationInfoButton(display: display, work: workspaceWork, browsingDisabled: browsingDisabled,
                                            generationInfoOpen: ui.generationInfoOpen, onWorkAction: onWorkAction)
                    .padding(.trailing, 178).padding(.bottom, 14)
            }
        }
        .overlay {
            if !phoneLayout, inlinePanel == nil, ui.workspaceTab != "lineage" {
                CreationRefinementMenuOverlay(model: model, ui: ui, work: workspaceWork, saved: hasSavedWorkspaceWork,
                    writingLocked: automation.isOccupied, buttonHeight: $refinementMenuButtonHeight, onAction: onWorkAction)
            }
        }
        .clipped()
    }

    /// The mounted desktop/tablet lineage must not contribute its toolbar's ideal width to the canvas.
    @ViewBuilder private func mountedLineage(showsLineage: Bool) -> some View {
        if (lineageMounted || showsLineage), let work = workspaceWork {
            AnyView(LineageView(model: model, onWorkAction: onWorkAction, onExport: onLineageExport, initialWork: work,
                        writingLocked: controlsDisabled, onBrowseWork: { _ in batchWorkspace.showHistory() },
                        onOpenInCanvas: { work in
                            batchWorkspace.showHistory()
                            Task { await model.selectWork(work); ui.workspaceTab = "artwork" }
                        }, onDetach: {
                            batchWorkspace.showHistory(); model.detachLineage(); ui.workspaceTab = "artwork"
                        }))
                .padding(.bottom, phoneLayout ? 0 : 64)
                .background(InkuColor.bg)
                .padding(.horizontal, display.visible("history") && !phoneLayout ? 68 : 0)
                // Native scroll views can still receive pointer events while their SwiftUI
                // parent is transparent and hit testing is disabled. Keep the lineage
                // mounted, but move it outside the clipped canvas when artwork is shown.
                .offset(x: showsLineage ? 0 : max(rightPanelWidth, windowSize?.width ?? 1320) + 128)
                .opacity(showsLineage ? 1 : 0)
                .allowsHitTesting(showsLineage)
                .accessibilityHidden(!showsLineage)
                .environment(\.inkuTooltipsCovered, covered || ui.generationInfoOpen || ui.saijikiOpen)
        }
    }

    private func canvasControls(_ corner: CreationCanvasControls.Corner) -> some View {
        CreationCanvasControls(model: model, ui: ui, corner: corner, work: workspaceWork, saved: hasSavedWorkspaceWork,
                               disabled: controlsDisabled, compactCanvas: compactCanvas, browsingDisabled: browsingDisabled,
                               canInsertSaijikiWord: corner == .right && canInsertIntoBox,
                               generationInfoOpen: ui.generationInfoOpen,
                               threeDimensional: corner == .right && workspaceWork != nil && Ddl3DInstallation.available
                                   ? $ui.canvasThreeDimensional : nil,
                               placement: corner == .left && !usesBatchWork && !workspaceIsPreview ? model.placementBox : nil,
                               onReplayWork: onReplayWork, onWorkAction: onWorkAction, onShowSaijiki: { ui.saijikiOpen.toggle() })
    }

    private var artwork: some View {
        CreationArtworkLayer(canvas: AnyView(ArtworkCanvas(svg: workspaceWork?.svg ?? model.currentSVG, renderer: model.displayRenderer,
                          caption: workspaceWork?.effectiveSourceText ?? "", style: .workspace,
                          workspaceCornerWidth: phoneLayout ? 0 : canvasCornerWidth,
                          workspaceControlsHeight: phoneLayout ? 0 : canvasControlsSize.height,
                          appearanceRevision: phoneLayout ? phoneCanvasAppearance : 0,
                          showsZoomControls: display.visible("work_tools"),
                          // Below about 740pt the capsule would sit on the right corner row (seven 34pt buttons).
                          zoomControlsAtTop: rightPanelWidth < 740 * display.preferences.textScale,
                          aspectRatio: workspaceWork?.renderCanvasAspectRatio, viewport: $ui.canvasViewport,
                          rangePreview: usesBatchWork ? nil : model.rangePreview,
                          placement: usesBatchWork || workspaceIsPreview ? nil : model.placementBox,
                          placementText: workspaceWork.map { work in
                              Binding(get: { model.ddlBoxText(for: work) }, set: { model.setDdlBoxText($0, for: work) })
                          },
                          compositionUnits: model.compositionBoxWorkID == workspaceWork?.id && model.compositionBoxSource == (workspaceWork?.ddl ?? "") ? model.compositionUnits : [],
                          activeCompositionThing: $model.activeCompositionThing, compositionQuotes: model.compositionQuotes,
                          replacement: threeDimensionalReplacement)),
            leftControls: AnyView(canvasControls(.left)), rightControls: AnyView(canvasControls(.right)),
            preview: AnyView(previewBadge), showPreview: workspaceIsPreview, phoneLayout: phoneLayout,
            controlsSize: $canvasControlsSize, cornerWidth: $canvasCornerWidth,
            buttonHeight: refinementMenuButtonHeight, display: display, work: workspaceWork)
        .modifier(PlacementRefresh(model: model, work: workspaceWork, draft: model.placementBox,
            text: Binding(get: { workspaceWork.map { model.ddlBoxText(for: $0) } ?? "" },
                          set: { if let work = workspaceWork { model.setDdlBoxText($0, for: work) } }),
            blocked: false, enabled: (!display.visible("ddl_tools") || model.placementBox.owner != workspaceWork?.id)
                && !usesBatchWork && !workspaceIsPreview
                && workspaceWork?.ddl != nil && workspaceWork?.id == model.selectedWorkID))
    }

    /// CanvasPanel `threeDimensionalContent`: the viewer in the picture's place while 3D is chosen and a work is shown.
    /// Its first front view matches the picture where it stands (Web `initialView`).
    private var threeDimensionalReplacement: ArtworkReplacement? {
        guard !covered, ui.workspaceTab != "lineage", ui.canvasThreeDimensional, let work = workspaceWork, let registration = Ddl3DInstallation.registered else { return nil }
        let controller = ddl3d, ui = ui
        return ArtworkReplacement(zoom: controller.displayZoom, available: controller.ready && controller.failure == nil,
                                  setZoom: { controller.zoom(to: $0) }, fit: { controller.reset() }) { _, box, scale, offset in
            AnyView(Ddl3DCanvas(controller: controller, registration: registration, work: work,
                                initialView: Ddl3DInitialView(pixelWidth: box.width * scale, pixelHeight: box.height * scale,
                                                              panX: offset.width, panY: offset.height, zoom: scale),
                                onReturn: { ui.canvasThreeDimensional = false },
                                onEscape: {
                                    // In the full screen, Esc leaves it first, as a browser's full screen does.
                                    guard ui.canvasFullScreen else { return false }
                                    ui.exitCanvasFullScreen(); return true
                                }))
        }
    }

    /// Web `.unsaved-refinement-badge` at the top centre, with the native save and close actions.
    private var previewBadge: some View {
        HStack(spacing: 8) {
            Label(display.localized("未保存の候補"), systemImage: "eye").inkuFont(11)
            Button(display.localized("この候補を保存")) { Task { await model.savePreview() } }
                .buttonStyle(InkuGhostButtonStyle(prominent: true))
            Button(display.localized("候補を閉じる")) { Task { await model.clearPreview() } }
                .buttonStyle(InkuGhostButtonStyle())
        }
        .padding(.vertical, 5).padding(.horizontal, 9)
        .background(Capsule().fill(InkuColor.floating))
        .overlay(Capsule().stroke(InkuColor.border2))
        .shadow(color: .black.opacity(0.12), radius: 5, y: 2)
        .disabled(controlsDisabled)
    }

    /// Web `.nav-left`: 最新 above the 38pt ‹ circle, 14pt from the edge.
    private var navigationLeft: some View {
        VStack(spacing: 6) {
            Button(display.webCopy("historyLatest", "最新")) { navigateHistory(boundary: "latest") }
                .buttonStyle(InkuFloatingPillButtonStyle())
                .disabled(!history.canMoveNewer)
                .inkuTooltip(display.tooltip("最新の履歴", serverKey: "tooltipCanvasNavLatest"), placement: .right)
            // CanvasPanel.svelte:863: nav-chevron-left alone in the circle.
            Button { navigateHistory(delta: -1) } label: { InkuIcon(name: .navChevronLeft) }
                .buttonStyle(InkuFloatingCircleButtonStyle(diameter: 38))
                .disabled(!history.canMoveNewer)
                .accessibilityLabel(display.localized("新しい作品"))
                .inkuTooltip(display.tooltip("新しい作品", serverKey: "tooltipCanvasNavNewer"), placement: .right)
        }
        .disabled(browsingDisabled)
    }

    /// Web `.nav-right`: 最古, the › circle and the `n / N` counter.
    private var navigationRight: some View {
        VStack(spacing: 6) {
            Button(display.webCopy("historyOldest", "最古")) { navigateHistory(boundary: "oldest") }
                .buttonStyle(InkuFloatingPillButtonStyle())
                .disabled(!history.canMoveOlder)
                .inkuTooltip(display.tooltip("最古の履歴", serverKey: "tooltipCanvasNavOldest"), placement: .left)
            Button { navigateHistory(delta: 1) } label: { InkuIcon(name: .navChevronRight) }
                .buttonStyle(InkuFloatingCircleButtonStyle(diameter: 38))
                .disabled(!history.canMoveOlder)
                .accessibilityLabel(display.localized("古い作品"))
                .inkuTooltip(display.tooltip("古い作品", serverKey: "tooltipCanvasNavOlder"), placement: .left)
            if history.library.total > 0 {
                Text("\((history.selectedIndex ?? 0) + 1) / \(history.library.total)")
                    .inkuFont(11).monospacedDigit().foregroundStyle(.secondary).fixedSize()
            }
        }
        .disabled(browsingDisabled)
    }

    /// CanvasGenerationInfo.svelte:378-398: `min(760px, 100% − 72px)` wide from the right edge,
    /// above the corner controls (49pt from the bottom).
    private func generationInfoDrawer(_ work: SavedWork) -> some View {
        CreationWorkInfoView(model: model, work: work, tab: $ui.generationInfoTab, onClose: { ui.generationInfoOpen = false })
            .id(work.id)
            .frame(width: min(760, max(320, rightPanelWidth - 72)))
            .frame(maxHeight: .infinity)
            .background(InkuColor.bg)
            .overlay(alignment: .leading) { Rectangle().fill(InkuColor.border2).frame(width: 1) }
            .shadow(color: .black.opacity(0.18), radius: 17, x: -14)
            .padding(.bottom, 49)
            .transition(.move(edge: .trailing))
    }

    /// SaijikiDrawer.svelte:163-170: a 460pt drawer on the right edge.
    private var saijikiDrawer: some View {
        VStack(spacing: 0) {
            // SaijikiDrawer: a chosen word goes into the instruction box when it can be edited; otherwise only the sample.
            SaijikiView(model: model, onInsertWord: canInsertIntoBox
                        ? { model.ddlBoxInsertion = InkuEditorInsertion.vocabulary($0, atEndUnlessUsed: true) } : nil,
                        wordLanguage: model.shownDDLLanguage,
                        onClose: { ui.saijikiOpen = false })
        }
        .frame(width: 460)
        .frame(maxHeight: .infinity)
        .background(InkuColor.bg)
        .overlay(alignment: .leading) { Rectangle().fill(InkuColor.border2).frame(width: 1) }
        .shadow(color: .black.opacity(0.18), radius: 17, x: -10)
    }

    private func navigateHistory(delta: Int = 0, boundary: String? = nil) {
        guard !browsingDisabled else { return }
        let workID = workspaceWork?.id
        batchWorkspace.invalidateReads()
        let revision = batchWorkspace.revision
        Task {
            guard let work = await history.navigate(app: model, fromWorkID: workID, delta: delta,
                                                   boundary: boundary, selectWork: false) else { return }
            guard batchWorkspace.revision == revision, !browsingDisabled else {
                await history.locate(app: model, workID: workspaceWork?.id)
                return
            }
            batchWorkspace.showHistory()
            await model.selectWork(work)
        }
    }

    private func tip(_ key: String) -> String {
        let serverKeys = ["次の作品の描画モデルを選びます。": "tooltipInputModel", "次の作品の配色を選びます。": "tooltipInputCatalog",
                          "次の作品の指示書に使う言語を選びます。": "tooltipInputLang",
                          "用紙の形と意図を見て、次の作品の用紙を選びます。": "tooltipInputCanvas", "入力と次の生成条件から作品を描きます。": "tooltipSubmit",
                          "歳時記の語と説明を参照します。": "tooltipSaijikiToggle"]
        return display.tooltip(key, serverKey: serverKeys[key])
    }
}

/// Web `flex-wrap: wrap` for a row of small buttons.
struct WrappingHStack: Layout {
    var spacing: CGFloat = 6

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(width: proposal.width ?? .infinity, subviews: subviews)
        let height = rows.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(0, rows.count - 1))
        let width = rows.map(\.width).max() ?? 0
        return CGSize(width: proposal.width ?? width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(width: bounds.width, subviews: subviews) {
            var x = bounds.minX
            for index in row.indices {
                let size = subviews[index].sizeThatFits(.unspecified)
                subviews[index].place(at: CGPoint(x: x, y: y + (row.height - size.height) / 2), proposal: ProposedViewSize(size))
                x += size.width + spacing
            }
            y += row.height + spacing
        }
    }

    private struct Row { var indices: [Int] = []; var width: CGFloat = 0; var height: CGFloat = 0 }
    private func arrange(width: CGFloat, subviews: Subviews) -> [Row] {
        var rows: [Row] = []
        var current = Row()
        for index in subviews.indices {
            let size = subviews[index].sizeThatFits(.unspecified)
            let needed = current.indices.isEmpty ? size.width : current.width + spacing + size.width
            if needed > width, !current.indices.isEmpty {
                rows.append(current); current = Row()
            }
            current.width = current.indices.isEmpty ? size.width : current.width + spacing + size.width
            current.height = max(current.height, size.height)
            current.indices.append(index)
        }
        if !current.indices.isEmpty { rows.append(current) }
        return rows
    }
}

private extension VerticalAlignment {
    /// The centre of a stack's first row, for an icon beside two lines (the status line's two-model item).
    enum InkuFirstRowCenter: AlignmentID {
        static func defaultValue(in context: ViewDimensions) -> CGFloat { context[VerticalAlignment.center] }
    }
    static let inkuFirstRowCenter = VerticalAlignment(InkuFirstRowCenter.self)
}
