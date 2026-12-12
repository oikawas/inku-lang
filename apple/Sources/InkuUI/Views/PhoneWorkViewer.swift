import InkuHost
import InkuPersistence
import SwiftUI

private struct PhoneViewerTopHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}
private struct PhoneViewerBottomHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

/// Browsing stays separate from the work selected by the creation workspace.
@MainActor
struct PhoneWorkViewer: View {
    @Bindable var model: AppModel
    let work: SavedWork
    let isTrash: Bool
    let writingLocked: Bool
    let sharing: Bool
    let runStatus: String
    let onClose: () -> Void
    let onMove: (Int) -> Void
    let onFirst: () -> Void
    let onLast: () -> Void
    let onRun: () -> Void
    let onShare: (SavedWork) -> Void
    let onRefine: (SavedWork) -> Void
    let onAction: (SavedWork, String) -> Void
    let onLineage: (SavedWork) -> Void
    let onCreate: (SavedWork) -> Void
    let onDelete: (SavedWork, Bool) -> Void
    var initialControls = true
    var onCompletedDrawing: (() -> Void)? = nil
    var handoffPicture: CanvasPicture? = nil
    @State private var viewport = CanvasViewport()
    @State private var paperAspect: CGFloat = 1
    @State private var overlayVisible = true
    @State private var threeDimensional = false
    @State private var controller = Ddl3DController()
    @State private var starOverride: Bool?
    @State private var topHeight: CGFloat = 44
    @State private var bottomHeight: CGFloat = 58
    /// The creation tabs' "系譜 最大-今", read for the work on view.
    @State private var lineageDepth: (nodeID: String, depth: LineageDepth)?
    @State private var instructionsShown = false
    @Environment(\.inkuTextScale) private var textScale
    @Environment(WorkspaceUIState.self) private var workspace: WorkspaceUIState?
    private var display: DisplaySettings { model.display }
    private var starred: Bool { starOverride ?? model.library.works.first(where: { $0.id == work.id })?.starred ?? work.starred }
    private var permissions: PhoneViewingPermissions {
        PhoneViewingPermissions(browsingLocked: model.isBrowsingLocked, writingLocked: writingLocked || model.isBusy,
                                mutating: model.library.mutating, trashed: work.trashed, sharing: sharing)
    }

    var body: some View {
        GeometryReader { geometry in
            ZStack {
                Color.black.ignoresSafeArea()
                if threeDimensional, let registration = Ddl3DInstallation.registered {
                    let topInset = max(topHeight, 48)
                    Ddl3DCanvas(controller: controller, registration: registration, work: work,
                                initialView: .phoneViewer(area: geometry.size,
                                                         aspect: work.renderCanvasAspectRatio.map { CGFloat($0) } ?? paperAspect,
                                                         topInset: topInset),
                                onReturn: { threeDimensional = false }, onEscape: { false })
                        .padding(.top, topInset)
                } else {
                    ArtworkCanvas(svg: work.svg, renderer: model.displayRenderer, caption: work.effectiveSourceText,
                                  style: .viewer, showsZoomControls: false, aspectRatio: work.renderCanvasAspectRatio,
                                  onViewerAspect: { paperAspect = $0 },
                                  viewport: $viewport, handoffPicture: handoffPicture)
                        .contentShape(Rectangle())
                        .simultaneousGesture(SpatialTapGesture(count: 2).exclusively(before: SpatialTapGesture()).onEnded { tap in
                            switch tap {
                            case .first(let value):
                                guard acceptsTap(value.location, height: geometry.size.height) else { return }
                                if Ddl3DInstallation.available { threeDimensional = true; overlayVisible = true }
                            case .second(let value):
                                guard acceptsTap(value.location, height: geometry.size.height) else { return }
                                withAnimation(.easeInOut(duration: 0.15)) { overlayVisible.toggle() }
                            }
                        })
                        .simultaneousGesture(DragGesture(minimumDistance: 35).onEnded { value in
                            guard viewport.scale <= 1.01 else { return }
                            let dx = value.translation.width, dy = value.translation.height
                            if dy > 90 && dy > abs(dx) * 1.4 { onClose() }
                            else if abs(dx) > 70 && abs(dx) > abs(dy) * 1.4 { onMove(dx < 0 ? 1 : -1) }
                        })
                        .contextMenu { menu }
                }
                if overlayVisible || threeDimensional {
                    VStack(spacing: 0) {
                        VStack(spacing: 0) {
                            topBar
                            if model.phoneProgressIsActive { PhoneRunStatusRow(model: model, status: runStatus, onOpen: onRun) }
                            if let onCompletedDrawing { PhoneDrawingCompletionRow(display: display, onView: onCompletedDrawing) }
                        }.background { GeometryReader { Color.clear.preference(key: PhoneViewerTopHeight.self, value: $0.size.height) } }
                        Spacer()
                        bottomBar.background { GeometryReader { Color.clear.preference(key: PhoneViewerBottomHeight.self, value: $0.size.height) } }
                    }
                }
            }
        }
        .navigationBarBackButtonHidden(true)
        .toolbar(.hidden)
        .inkuPhoneTabBarHidden()
        .onPreferenceChange(PhoneViewerTopHeight.self) { if $0 > 0 { topHeight = $0 } }
        .onPreferenceChange(PhoneViewerBottomHeight.self) { if $0 > 0 { bottomHeight = $0 } }
        .onChange(of: work.id) { _, _ in viewport = CanvasViewport(); threeDimensional = false; starOverride = nil }
        .onAppear { overlayVisible = initialControls }
        .sheet(isPresented: $instructionsShown) {
            PhoneWorkInstructions(model: model, work: work).environment(model.display).inkuPhoneFrontText(true, textScale: textScale)
        }
        .task(id: work.id) { await model.loadWorkActionState(work) }
        .task(id: LineageDepthKey(nodeID: work.lineageNodeID, revision: model.library.mutationRevision(for: work.id))) {
            lineageDepth = nil
            guard let nodeID = work.lineageNodeID,
                  let depth = try? await model.auxiliaryDatabase().lineageDepth(nodeID: nodeID),
                  !Task.isCancelled, work.lineageNodeID == nodeID else { return }
            lineageDepth = (nodeID, depth)
        }
    }

    private struct LineageDepthKey: Equatable {
        let nodeID: String?
        let revision: Int
    }

    private var lineageText: LineageTabText {
        let depth = lineageDepth?.nodeID == work.lineageNodeID ? lineageDepth?.depth : nil
        return LineageTabText(japanese: display.preferences.language != "en", hasWork: true,
                              pending: work.lineageNodeID != nil && depth == nil, maximum: depth?.maximum, current: depth?.current)
    }

    private func acceptsTap(_ location: CGPoint, height: CGFloat) -> Bool {
        guard overlayVisible else { return true }
        return location.y >= topHeight && location.y < height - bottomHeight
    }

    private var topBar: some View {
        HStack {
            Button(action: onClose) { Image(systemName: "chevron.left").frame(width: 44, height: 44) }
                .accessibilityLabel(display.localized("閉じる"))
            Spacer()
            if threeDimensional {
                Button(display.webCopy("ddl3dReturn", "2Dに戻る")) { threeDimensional = false }.frame(minHeight: 44)
            }
            Menu { menu } label: { InkuIcon(name: .btnMore).frame(width: 44, height: 44) }
                .accessibilityLabel(display.localized("作品の操作"))
        }.foregroundStyle(.white).padding(.horizontal, 8).background(.black.opacity(0.55))
    }

    @ViewBuilder private var bottomBar: some View {
        if isTrash {
            ViewThatFits(in: .horizontal) {
                trashButtons(vertical: false).fixedSize(horizontal: true, vertical: false)
                trashButtons(vertical: true)
            }.disabled(writingLocked || model.isBusy || model.library.mutating)
                .frame(maxWidth: .infinity, minHeight: 54).padding(.horizontal, 20).background(.black.opacity(0.65))
        } else {
            ViewThatFits(in: .horizontal) {
                workButtons(vertical: false)
                workButtons(vertical: true)
            }.foregroundStyle(.white).frame(maxWidth: .infinity, minHeight: 58).padding(.horizontal, 16).background(.black.opacity(0.65))
        }
    }

    private func trashButtons(vertical: Bool) -> some View {
        let layout = vertical ? AnyLayout(VStackLayout(spacing: 4)) : AnyLayout(HStackLayout(spacing: 16))
        return layout {
                Button { onDelete(work, false) } label: { Text(display.localized("戻す")).frame(minWidth: 44, minHeight: 44) }
                Button(role: .destructive) { onDelete(work, true) } label: { Text(display.localized("完全に削除")).frame(minWidth: 44, minHeight: 44) }
        }.frame(minHeight: 44)
    }

    private func workButtons(vertical: Bool) -> some View {
        let layout = vertical ? AnyLayout(VStackLayout(spacing: 4)) : AnyLayout(HStackLayout(spacing: 16))
        return layout {
                Button {
                    var target = work; target.starred = starred
                    Task {
                        await model.library.toggleStar(target)
                        if let saved = try? await model.auxiliaryDatabase().work(id: work.id) { starOverride = saved.starred }
                    }
                } label: {
                    Label {
                        Text(display.label("スター", "Star"))
                    } icon: {
                        if starred {
                            Image(systemName: "star.fill").foregroundStyle(Color.yellow)
                        } else {
                            Image(systemName: "star")
                        }
                    }
                    .fixedSize(horizontal: !vertical, vertical: false).frame(minHeight: 44)
                }
                    .disabled(!permissions.canStar)
                if !vertical { Spacer(minLength: 0) }
                Button { onRefine(work) } label: { Text(display.webCopy("historyPreviewRefine", "推敲する"))
                    .fixedSize(horizontal: !vertical, vertical: false).frame(minHeight: 44) }.disabled(!permissions.canWrite)
                Button { onShare(work) } label: {
                    HStack { if sharing { ProgressView() }; Text(display.label("共有", "Share")).fixedSize(horizontal: !vertical, vertical: false) }
                        .frame(minWidth: 76, minHeight: 44)
                }.buttonStyle(.borderedProminent).disabled(!permissions.canShare)
        }
    }

    /// 2026-12-09 A2: the items and their order are `PhoneViewerMenuItem.items`.
    @ViewBuilder private var menu: some View {
        ForEach(PhoneViewerMenuItem.items(instructions: work.ddl, inTrash: isTrash,
                                        showsOnpu: model.developerModeEnabled && workspace != nil), id: \.self) { item in menuItem(item) }
    }

    @ViewBuilder private func menuItem(_ item: PhoneViewerMenuItem) -> some View {
        switch item {
        case .instructions: Button(PhoneWorkInstructions.title(work, display: display)) { instructionsShown = true }
        // The author (12-09): a work in the trash opens its generation information too; a browsing lock still stops it.
        case .generationInformation: Button(display.localized("生成情報")) { onAction(work, "info") }.disabled(model.isBrowsingLocked)
        case .listen:
            if let workspace {
                OnpuListenButton(model: model, ui: workspace, work: work, saved: !isTrash,
                                 disabled: writingLocked || model.isBusy || model.isBrowsingLocked, inMenu: true)
            }
        case .lineage:
            Button(lineageText.label) { onLineage(work) }.accessibilityHint(lineageText.tooltip).disabled(!permissions.canBrowse || work.lineageNodeID == nil)
        case .openInCreation: Button(display.localized("制作で開く")) { onCreate(work) }.disabled(!permissions.canBrowse)
        case .export: SavedWorkExportMenu(model: model, count: 1, includesWorkPack: true) { onAction(work, $0) }.disabled(!permissions.canWrite)
        case .copyImage: Button(display.localized("クリップボードにコピー")) { Task { await model.copyImage(work: work) } }.disabled(!permissions.canWrite)
        case .revisionMark:
            Button(display.localized("推敲の印")) { Task { await model.library.toggleRevision(work) } }.disabled(!permissions.canWrite || model.library.mutating)
        case .copyID: Button(display.label("作品 UUID をコピー", "Copy work UUID")) { model.library.copyHash(work.id) }
        case .newest: Button(display.localized("最新へ"), action: onFirst)
        case .oldest: Button(display.localized("最古へ"), action: onLast)
        case .trash: Button(display.localized("ごみ箱へ"), role: .destructive) { onDelete(work, false) }.disabled(!permissions.canWrite)
        }
    }
}

/// The viewer's instructions (2026-12-09 A2): the work's saved DDL in full, monospaced and coloured as in the DDL
/// editor, selectable, with a bar above it whose button copies all of it. Read-only: editing stays in Create. The
/// library's long-press menu opens the same sheet.
@MainActor
struct PhoneWorkInstructions: View {
    let model: AppModel
    let work: SavedWork
    @State private var copied = false
    @State private var copyToken = UUID()
    @Environment(\.dismiss) private var dismiss
    private var display: DisplaySettings { model.display }
    private var text: String { work.ddl ?? "" }

    /// Web `ddlLabelIn(lang)` in the language of this work's instructions (`SavedInstructionsHeading`).
    static func title(_ work: SavedWork, display: DisplaySettings) -> String {
        display.localized(SavedInstructionsHeading.key(ddl: work.ddl ?? "", resolved: work.instructionLangResolved,
                                                       displayLanguage: display.preferences.language))
    }

    var body: some View {
        let title = Self.title(work, display: display)
        NavigationStack {
            VStack(spacing: 0) {
                // The score tab's bar (OutputTabsContent.svelte `.score-toolbar`): the copy button turns green for 1.2 s.
                HStack {
                    Spacer()
                    Button {
                        guard InkuPasteboard.copy(text: text) else { return }
                        let token = UUID()
                        copyToken = token; copied = true
                        Task { @MainActor in
                            try? await Task.sleep(for: .milliseconds(1200))
                            if copyToken == token { copied = false }
                        }
                    } label: {
                        InkuCopyLabel(title: display.webCopy(copied ? "promptCopied" : "promptCopy", copied ? "コピーしました" : "コピー"),
                                      copied: copied)
                    }.buttonStyle(.borderless).inkuFont(13)
                }.padding(.vertical, 6).padding(.horizontal, 12).background(InkuColor.bg2)
                Rectangle().fill(InkuColor.border).frame(height: 1)
                InkuTextEditor(text: .constant(text), isEditable: false, accessibilityLabel: title,
                               style: InkuEditorStyle(fontSize: 13, monospaced: true, lineHeightMultiple: 1.5, wraps: true, lineNumbers: false,
                                                      inset: CGSize(width: 12, height: 12), drawsBackground: false),
                               marks: { [highlighter = model.ddlHighlighter] in highlighter.marks($0) },
                               marksKey: .ddl(model.ddlHighlighter, [], text))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .navigationTitle(title)
            .inkuInlineNavigationTitle()
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(display.localized("閉じる")) { dismiss() } } }
        }
    }
}

/// Web `.prompt-copy-btn.copied` (OutputTabsContent.svelte): after a copy the button's ink and a faint fill turn
/// green (#2f6f45 on 8 % in light, #86d8a4 on 28 % in dark) and its name says "Copied", for 1.2 s.
struct InkuCopyLabel: View {
    let title: String
    let copied: Bool
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let dark = colorScheme == .dark
        Label(title, systemImage: "doc.on.doc")
            .foregroundStyle(copied ? AnyShapeStyle(dark ? Color(red: 0x86 / 255, green: 0xd8 / 255, blue: 0xa4 / 255)
                                                         : Color(red: 0x2f / 255, green: 0x6f / 255, blue: 0x45 / 255))
                                    : AnyShapeStyle(.tint))
            .padding(.horizontal, 6).padding(.vertical, 3)
            .background(copied ? Color(red: 47 / 255, green: 111 / 255, blue: 69 / 255).opacity(dark ? 0.28 : 0.08) : .clear,
                        in: RoundedRectangle(cornerRadius: 4))
    }
}
