import InkuHost
import InkuPersistence
import SwiftUI

/// One saved work on the iPhone: the picture, the words it came from, and the ways on from it. ▶ and the exhibit fill
/// this page rather than a cover, so the work on view, its rotation and its sound stay the page's own.
@MainActor
struct PhoneWorkPage: View {
    let model: AppModel
    let work: SavedWork
    let runStatus: String
    /// The completed drawing's pixels when the page opens from it.
    var handoffPicture: CanvasPicture? = nil
    let onBack: () -> Void
    let onMove: (Int) -> Void
    /// The title of the section to open at; nil opens the instructions at their head.
    let onInstructions: (String?) -> Void
    let onSeries: () -> Void
    let onShare: (SavedWork) -> Void
    let onBand: (PhoneRunBand) -> Void
    /// A new work of the series, made here by moving things of the picture.
    let onSaved: @MainActor (SavedWork) async -> Void
    /// Where the moved picture comes from; nil asks the model.
    var grabSource: PhoneGrabSource? = nil

    private enum Cover { case replay, exhibit }
    @State private var cover: Cover?
    @State private var pictureOnly = false
    @State private var paperAspect: CGFloat = 1
    @State private var star: (workID: String, starred: Bool)?
    @State private var diagnostics: (workID: String, raw: String)?
    @State private var grab = PhoneGrabSession()
    private var display: DisplaySettings { model.display }
    /// The library lists one work of a series; the others carry their own star.
    private var starred: Bool {
        if let star, star.workID == work.id { return star.starred }
        return model.library.works.first { $0.id == work.id }?.starred ?? work.starred
    }
    private var permissions: PhoneViewingPermissions {
        PhoneViewingPermissions(browsingLocked: model.isBrowsingLocked, writingLocked: model.isBusy,
                                mutating: model.library.mutating, trashed: work.trashed, sharing: false)
    }

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            // A container of its own for VoiceOver: a picture alone on the page would take the page's frame and keep it.
            page.accessibilityElement(children: .contain)
                .opacity(cover == nil ? 1 : 0).allowsHitTesting(cover == nil).accessibilityHiddenWhile(cover != nil)
            switch cover {
            case .replay: PhoneDrawingReplayView(model: model, work: work, onFinish: { cover = nil })
            case .exhibit: PhoneExhibitView(model: model, work: work, onClose: { cover = nil })
            case nil: EmptyView()
            }
        }
        .phoneBackEdge(goBack)
        .foregroundStyle(.white)
        .phoneReadingPage(display)
        .environment(\.colorScheme, .dark)
        .inkuPhoneTabBarHidden()
        .inkuAllowsLandscape()
        .accessibilityAction(.escape, goBack)
        .onChange(of: work.id) { _, _ in cover = nil }
        .onAppear { grab.connect(grabSource ?? PhoneGrabSource(model: model), renderer: model.displayRenderer) }
        .onDisappear { grab.close() }
        .task(id: work.id) { await model.loadWorkActionState(work) }
        .task(id: work.id) {
            let id = work.id
            let raw = (try? await model.savedDiagnostics(workID: id)) ?? ""
            if !Task.isCancelled { diagnostics = (id, raw) }
        }
    }

    /// ▶ and the exhibit close first, as a picture being moved goes back; the page stays under them.
    private func goBack() {
        if cover != nil { cover = nil }
        else if grab.isOpen, grab.phase == .idle || grab.phase == .placed { grab.close() }
        else { onBack() }
    }

    private var page: some View {
        GeometryReader { geometry in
            let alone = pictureOnly || geometry.size.width > geometry.size.height
            VStack(spacing: 0) {
                if !alone { topBar }
                PhoneWorkPicture(model: model, work: work, handoffPicture: handoffPicture, grab: grab, canGrab: !alone && permissions.canWrite, onAspect: { paperAspect = $0 },
                                 onTap: {
                                     guard geometry.size.width <= geometry.size.height else { return }
                                     withAnimation(.easeInOut(duration: 0.15)) { pictureOnly.toggle() }
                                 }, onBack: onBack, onMove: onMove)
                    .frame(height: alone ? nil : PhoneWorkLayout.pictureHeight(
                        in: geometry.size, aspect: work.renderCanvasAspectRatio.map { CGFloat($0) } ?? paperAspect))
                // Also when the phone turns while a picture is being moved: the band is its only way out.
                if grab.showsBand { PhoneGrabBand(session: grab, display: display, canWrite: permissions.canWrite, onSaved: onSaved) }
                if !alone {
                    words
                    PhoneRunBandView(model: model, status: runStatus, onOpen: onBand)
                    actions.disabled(grab.isOpen)
                }
            }
        }
    }

    private var topBar: some View {
        HStack(spacing: 0) {
            barButton(display.localized("戻る"), action: goBack) { Image(systemName: "chevron.left") }
            Spacer(minLength: 0)
            Group {
                barButton(display.label("描かれる様子を見る", "See how it was drawn"), action: { cover = .replay }) { Image(systemName: "play") }
                barButton(display.label("展示", "Exhibit"), action: { cover = .exhibit }) { InkuIcon(name: .btnExhibit).scaled(1.3) }
                    // As for "listen": a running drawing keeps the music from being made.
                    .disabled(!permissions.canWrite || work.svg.isEmpty)
                    .accessibilityHint(permissions.canWrite ? "" : display.localized("描いている間は聴けません。"))
                barButton(display.label("スター", "Star"), action: toggleStar) {
                    Image(systemName: starred ? "star.fill" : "star").foregroundStyle(starred ? Color.yellow : .white)
                }
                .disabled(!permissions.canStar)
                .accessibilityAddTraits(starred ? .isSelected : [])
            }.disabled(grab.isOpen)
        }.buttonStyle(.plain).padding(.horizontal, 10)
    }

    private func barButton<Icon: View>(_ name: String, action: @escaping () -> Void, @ViewBuilder icon: () -> Icon) -> some View {
        Button(action: action) {
            icon().font(.system(size: 22)).frame(width: 48, height: 48).contentShape(Rectangle())
        }.accessibilityLabel(name)
    }

    private var words: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let diagnostics, diagnostics.workID == work.id {
                    let codes = RenderNoticeLayout.codes(raw: diagnostics.raw, phone: true, location: .canvas)
                    if !codes.isEmpty { RenderNotices(codes: codes, display: display).inkuFont(InkuTypography.phoneReadingCaption) }
                }
                let text = PhoneWorkWords.text(work)
                if !text.isEmpty {
                    // Leaving the page would drop the moves without a word; the band is the way out, and the words still scroll.
                    PhoneWorkWords(text: text, ddl: work.ddl ?? "", onSection: { if !grab.isOpen { onInstructions($0) } })
                } else if let stand = PhoneWorkWords.stand(work, fromPhoto: model.imageWorkProvenance[work.id] != nil, display: display) {
                    Text(stand).inkuFont(InkuTypography.phoneReadingBody).foregroundStyle(.secondary)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 26).padding(.vertical, 22)
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: .infinity)
        .id(work.id)
    }

    private var actions: some View {
        HStack(spacing: 0) {
            action(display.localized("指示書"), symbol: "doc.text") { onInstructions(nil) }
                .disabled((work.ddl ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            action(display.webCopy("historyPreviewRefine", "推敲する"), symbol: "square.grid.2x2", title: display.label("推敲", "Refine"),
                   perform: onSeries)
                .disabled(!permissions.canWrite)
            action(display.label("共有", "Share"), symbol: "square.and.arrow.up") { onShare(work) }
                .disabled(!permissions.canShare)
        }.buttonStyle(.plain).padding(.horizontal, 14).padding(.bottom, 6)
    }

    private func action(_ name: String, symbol: String, title: String? = nil, perform: @escaping () -> Void) -> some View {
        Button(action: perform) {
            VStack(spacing: 6) {
                Image(systemName: symbol).font(.system(size: 22)).frame(height: 26)
                Text(title ?? name).inkuFont(InkuTypography.phoneReadingCaption).lineLimit(1).minimumScaleFactor(0.6)
            }.frame(maxWidth: .infinity, minHeight: 64).contentShape(Rectangle())
        }.accessibilityLabel(name)
    }

    private func toggleStar() {
        var target = work
        target.starred = starred
        Task {
            await model.library.toggleStar(target)
            if let saved = try? await model.auxiliaryDatabase().work(id: target.id) { star = (saved.id, saved.starred) }
        }
    }
}

enum PhoneWorkLayout {
    /// The picture takes the page's width; a tall one stops where the words still have room under it.
    static func pictureHeight(in size: CGSize, aspect: CGFloat) -> CGFloat {
        let ratio = aspect.isFinite && aspect > 0 ? aspect : 1
        return max(1, min(size.width / ratio, size.height * 0.6))
    }
}

/// What a finger's way over the picture asks for.
enum PhoneWorkSwipe: Equatable {
    case back, move(Int)

    /// A zoomed picture pans instead.
    init?(_ translation: CGSize, scale: CGFloat) {
        guard scale <= 1.01 else { return nil }
        let dx = translation.width, dy = translation.height
        if dy > 90 && dy > abs(dx) * 1.4 { self = .back }
        else if abs(dx) > 70 && abs(dx) > abs(dy) * 1.4 { self = .move(dx < 0 ? 1 : -1) }
        else { return nil }
    }
}

/// The picture and its gestures. It owns the zoom, so a pinch redraws the picture alone.
@MainActor
private struct PhoneWorkPicture: View {
    let model: AppModel
    let work: SavedWork
    let handoffPicture: CanvasPicture?
    let grab: PhoneGrabSession
    let canGrab: Bool
    let onAspect: (CGFloat) -> Void
    let onTap: () -> Void
    let onBack: () -> Void
    let onMove: (Int) -> Void
    @State private var viewport = CanvasViewport()
    @State private var ownPicture = CanvasPicture()
    private var picture: CanvasPicture { handoffPicture ?? ownPicture }

    var body: some View {
        ArtworkCanvas(svg: work.svg, renderer: model.displayRenderer, style: .viewer, showsZoomControls: false,
                      aspectRatio: work.renderCanvasAspectRatio, onViewerAspect: onAspect, viewport: $viewport,
                      handoffPicture: picture, gesturesLocked: grab.holding, hidesDetail: grab.isOpen)
            .modifier(PhoneGrabSurface(session: grab, work: work, picture: picture, viewport: viewport, allowed: canGrab, display: model.display))
            .clipped()
            .contentShape(Rectangle())
            .simultaneousGesture(TapGesture().onEnded { if grab.leavesGestures { onTap() } })
            .simultaneousGesture(DragGesture(minimumDistance: 35).onEnded { value in
                guard grab.leavesGestures else { return }
                switch PhoneWorkSwipe(value.translation, scale: viewport.scale) {
                case .back: onBack()
                case .move(let delta): onMove(delta)
                case nil: break
                }
            })
            .accessibilityElement(children: .combine)
            // The layers of a held thing are hidden, and would leave the picture without a name.
            .accessibilityLabel(Text(model.display.label("作品", "Work")), isEnabled: picture.image != nil)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { if grab.leavesGestures { onTap() } }
            .onChange(of: work.id) { _, _ in viewport = CanvasViewport() }
    }
}

/// The description, with a line under the words a section of the instructions came from; pressing them opens it.
struct PhoneWorkWords: View {
    let text: String
    let ddl: String
    let onSection: (String) -> Void
    @Environment(\.inkuTextScale) private var textScale

    var body: some View {
        let phrases = InstructionSections(description: text, ddl: ddl).phrases
        Text(Self.attributed(text, phrases: phrases))
            .inkuFont(20, design: .serif).lineSpacing(10 * textScale)
            .fixedSize(horizontal: false, vertical: true)
            .environment(\.openURL, OpenURLAction { url in
                if let section = Self.section(for: url, in: phrases) { onSection(section) }
                return .handled
            })
    }

    static func text(_ work: SavedWork) -> String {
        work.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace)
    }

    /// What a work without words shows in their place: where it came from, or its first instruction.
    @MainActor static func stand(_ work: SavedWork, fromPhoto: Bool, display: DisplaySettings) -> String? {
        fromPhoto ? display.label("写真から", "From a photo") : work.ddl.flatMap(DdlTitles.firstSentenceLine)
    }

    private static let scheme = "inku-section"

    static func attributed(_ text: String, phrases: [InstructionSections.Phrase]) -> AttributedString {
        var result = AttributedString()
        var position = text.startIndex
        for (index, phrase) in phrases.enumerated() {
            result += AttributedString(String(text[position..<phrase.range.lowerBound]))
            var run = AttributedString(String(text[phrase.range]))
            run.link = URL(string: "\(scheme)://\(index)")
            run.swiftUI.foregroundColor = .white
            run.swiftUI.underlineStyle = Text.LineStyle(pattern: .solid, color: .white.opacity(0.5))
            result += run
            position = phrase.range.upperBound
        }
        return result + AttributedString(String(text[position...]))
    }

    static func section(for url: URL, in phrases: [InstructionSections.Phrase]) -> String? {
        guard url.scheme == scheme, let index = url.host().flatMap(Int.init), phrases.indices.contains(index) else { return nil }
        return phrases[index].section
    }
}
