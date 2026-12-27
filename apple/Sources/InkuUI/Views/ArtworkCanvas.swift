import CoreGraphics
import CoreText
import InkuCore
import InkuHost
import InkuPersistence
import SwiftUI

/// Web CanvasArtworkWorkspace `artworkContent` and `zoomControls`: another view of the same work in the picture's
/// place. The caption and the zoom capsule stay over it, and the capsule steps the replacement's own zoom.
struct ArtworkReplacement {
    /// The replacement's zoom, 1 where it matches the fitted picture; the capsule shows it times the fit.
    var zoom: CGFloat
    var available: Bool
    var setZoom: (CGFloat) -> Void
    var fit: () -> Void
    /// The view, given where the picture stands: the area, the fitted box at 100%, and the picture's scale and offset.
    var content: (_ area: CGSize, _ box: CGSize, _ scale: CGFloat, _ offset: CGSize) -> AnyView
}

@MainActor
struct ArtworkCanvas: View {
    /// `.embedded` keeps the framed preview used by dialogs and the library. `.workspace` is the Web canvas area:
    /// no frame or outer margin, the Web fit (CanvasPanel.svelte:587-598) and the zoom capsule over the work.
    enum Style { case embedded, workspace, viewer }

    let svg: String
    let renderer: DisplayRenderer
    var caption = ""
    var style = Style.embedded
    var workspaceCornerWidth: CGFloat = 0
    var workspaceControlsHeight: CGFloat = 0
    var showsZoomControls = true
    /// A canvas too narrow for the zoom capsule between the corner rows carries it at the top instead.
    var zoomControlsAtTop = false
    /// The saved canvas proportion (width / height). The Web sizes the base box from it, not from the picture.
    var aspectRatio: Double? = nil
    /// The fitted viewer may discover a legacy work's ratio from its rendered image.
    var onViewerAspect: ((CGFloat) -> Void)? = nil
    /// The workspace keeps its zoom and pan here while the canvas view is rebuilt (tab switch, refine panel).
    var viewport: Binding<CanvasViewport>? = nil
    /// The completed drawing's existing pixels when the iPhone opens the viewer.
    var handoffPicture: CanvasPicture? = nil
    /// A finger holds a thing of the picture (`PhoneGrabSession`): the pinch and the pan leave the picture alone.
    var gesturesLocked = false
    /// The enlarged whole alone, without the sharper window over it.
    var hidesDetail = false
    /// Web DdlRangePreview: the numeric range the instructions' caret or pointer is on, over the work.
    var rangePreview: CompositionRanges.Preview? = nil
    var placement: PlacementDraft?
    var placementText: Binding<String>?
    var compositionUnits: [ExactJSON] = []
    var activeCompositionThing: Binding<String?>? = nil
    var compositionQuotes: [String: String] = [:]
    /// The work tab's 3D view in place of the picture (workspace style only). The picture stays drawn behind it.
    var replacement: ArtworkReplacement? = nil
    /// Things of the picture are moved on it once the session is begun; without it the canvas is as it was.
    var grab: GrabCanvas? = nil
    /// Leaves the caption out, and its room to the picture, without touching the zoom as the caption's own setting does.
    var hidesCaption = false
    @Environment(DisplaySettings.self) private var display
    @Environment(\.displayScale) private var displayScale
    @Environment(\.inkuTooltipsCovered) private var covered
    @Environment(\.inkuPhoneLayout) private var phone
    @Environment(\.inkuTextScale) private var textScale
    @Environment(\.inkuMinimumFontSize) private var minimumFontSize
    @State private var localPicture = CanvasPicture()
    private var picture: CanvasPicture { handoffPicture ?? localPicture }
    @State private var localViewport = CanvasViewport()
    @State private var gestureScale: CGFloat = 1
    @State private var dragOrigin = CGSize.zero
    @State private var imageAspect: CGFloat = 1
    @State private var fitZoom: CGFloat = 1
    @State private var svgKey = 0
    @State private var verticalCaption = false
    @State private var captionSize = CGSize.zero

    private var captionWanted: Bool { display.preferences.captionVisible && !caption.isEmpty }
    private var captionShown: Bool { captionWanted && !hidesCaption }
    private var grabbing: GrabSession? { grab.flatMap { $0.session.isOpen ? $0.session : nil } }
    private var captionOnRight: Bool { display.preferences.captionPosition == "right" }
    private var captionIsVertical: Bool { display.preferences.captionVertical && verticalCaption }

    private var scale: CGFloat {
        get { viewport?.wrappedValue.scale ?? localViewport.scale }
        nonmutating set { if let viewport { viewport.wrappedValue.scale = newValue } else { localViewport.scale = newValue } }
    }
    private var offset: CGSize {
        get { viewport?.wrappedValue.offset ?? localViewport.offset }
        nonmutating set { if let viewport { viewport.wrappedValue.offset = newValue } else { localViewport.offset = newValue } }
    }

    var body: some View {
        Group { switch style {
        case .embedded: embeddedBody
        case .workspace: workspaceBody
        case .viewer: viewerBody
        } }
        .onChange(of: caption, initial: true) { _, value in verticalCaption = CanvasInteraction.supportsVerticalCaption(value) }
        .onChange(of: captionWanted) { if replacement == nil { reset() } }
        .onChange(of: display.preferences.captionVertical) { if captionWanted, replacement == nil { reset() } }
        .onChange(of: display.preferences.captionPosition) {
            if captionWanted, replacement == nil, captionIsVertical || style == .embedded { reset() }
        }
    }

    /// Full-screen iPhone viewing: fit to the whole available area, with the existing pinch and pan behavior.
    private var viewerBody: some View {
        GeometryReader { geometry in
            let ratio = CGFloat(aspectRatio ?? Double(imageAspect))
            let box = CanvasInteraction.viewerPaper(in: pictureArea(geometry.size).size, aspect: ratio).size
            interactiveCanvas(size: geometry.size, box: box)
                .task(id: covered ? nil : requestKey(box: box)) { if !covered { await render(box: box) } }
                .onChange(of: ratio, initial: true) { _, ratio in onViewerAspect?(ratio) }
        }
        .onAppear { svgKey = svg.hashValue; adoptViewport() }
        .onChange(of: svg) { _, value in svgKey = value.hashValue; showAnother() }
    }

    /// Another picture starts fitted. The one just kept from moved things comes where it is, under the moved picture.
    private func showAnother() {
        if grab?.session.phase == .saved { viewport?.wrappedValue.svgKey = svgKey } else { picture.clear(); reset() }
    }

    /// A kept viewport belongs to one picture; the gesture origins resume from it.
    private func adoptViewport() {
        guard let viewport else { return }
        let key = svgKey
        if viewport.wrappedValue.svgKey != key { viewport.wrappedValue = CanvasViewport(svgKey: key) }
        gestureScale = scale; dragOrigin = offset
    }

    private var workspaceBody: some View {
        GeometryReader { geometry in
            let fit = webFit(in: geometry.size)
            Group {
                if let replacement {
                    // The replacement takes the pointer and the wheel; the caption stays over it, as on the Web.
                    // A kept zoom of the previous picture, not yet reset for this one, counts as the fit.
                    let current = viewport.map { $0.wrappedValue.svgKey == svgKey } ?? true
                    ZStack {
                        replacement.content(geometry.size, fit.box, current ? scale : 1, current ? offset : .zero)
                        if captionShown { workspaceCaption(size: geometry.size) }
                    }
                    .frame(width: geometry.size.width, height: geometry.size.height)
                } else {
                    interactiveCanvas(size: geometry.size, box: fit.box)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .task(id: covered ? nil : requestKey(box: fit.box)) { if !covered { await render(box: fit.box) } }
            .onChange(of: fit.zoom, initial: true) { _, zoom in fitZoom = zoom }
        }
        .overlay(alignment: zoomControlsAtTop ? .top : .bottom) {
            if showsZoomControls { zoomCapsule.padding(zoomControlsAtTop ? .top : .bottom, 14) }
        }
        .onAppear { svgKey = svg.hashValue; adoptViewport() }
        .onChange(of: svg) { _, value in svgKey = value.hashValue; showAnother() }
    }

    /// The Web fit for this canvas: the saved proportion, or the picture's own until a saved one is known.
    private func webFit(in size: CGSize) -> (box: CGSize, zoom: CGFloat) {
        let saved = aspectRatio.map { CGFloat($0) }.flatMap { $0.isFinite && $0 > 0 ? $0 : nil }
        let area = pictureArea(size)
        if area.size != size {
            let ratio = saved ?? imageAspect
            let box = CanvasInteraction.fittedPicture(aspect: ratio, in: area).size
            return (box, max(box.width, box.height) / 400)
        }
        return CanvasInteraction.webFit(area: size, ratio: saved ?? imageAspect)
    }

    private func pictureArea(_ size: CGSize) -> CGRect {
        let area = CGRect(origin: .zero, size: size)
        guard replacement == nil, captionShown, captionSize != .zero else { return area }
        let inset: CGFloat = style == .embedded || (style == .viewer && phone) ? 24 : workspaceCaptionInset(size, minimum: 12, vertical: true)
        let bottom = style == .embedded ? 24 : workspaceCaptionBottom
        return CaptionLayout.pictureArea(size, plate: captionSize, vertical: captionIsVertical,
                                         edge: captionIsVertical ? inset : bottom,
                                         reserveHistorySpace: style == .workspace && !phone)
    }

    /// Web `.zoom-controls`: one capsule with −, the percentage, ＋ and a fit button, 14pt above the bottom.
    /// Over a replacement it steps and fits the replacement instead (Web `ddl3dZoomControls`), in the same steps.
    private var zoomCapsule: some View {
        let zoom = replacement?.zoom ?? scale
        return HStack(spacing: 0) {
            Button { stepZoom(1 / 1.25) } label: { Text("−").inkuFont(16).frame(width: 32, height: 28).contentShape(Rectangle()) }
                .accessibilityLabel(display.localized("縮小"))
                .disabled(zoom <= CanvasInteraction.minimumScale)
                .inkuTooltip(display.tooltip("縮小", serverKey: "tooltipCanvasZoomOut"))
            Text("\(Int((fitZoom * zoom * 100).rounded()))%").inkuFont(11, weight: .medium).monospacedDigit()
                .frame(minWidth: 38)
            Button { stepZoom(1.25) } label: { Text("+").inkuFont(16).frame(width: 32, height: 28).contentShape(Rectangle()) }
                .accessibilityLabel(display.localized("拡大"))
                .disabled(zoom >= CanvasInteraction.maximumScale)
                .inkuTooltip(display.tooltip("拡大", serverKey: "tooltipCanvasZoomIn"))
            Rectangle().fill(InkuColor.border).frame(width: 1, height: 28)
            Button { if let replacement { replacement.fit() } else if grabbing?.dragging != true { reset() } } label: {
                Text("⊙").inkuFont(11).foregroundStyle(.secondary).frame(width: 32, height: 28).contentShape(Rectangle())
            }
                .accessibilityLabel(display.localized("用紙に合わせる"))
                .inkuTooltip(display.tooltip("拡大率と位置をリセット", serverKey: "tooltipCanvasZoomReset"))
        }
        .buttonStyle(.plain)
        .background(Capsule().fill(InkuColor.floating))
        .overlay(Capsule().stroke(InkuColor.border2))
        .clipShape(Capsule())
        .shadow(color: .black.opacity(0.1), radius: 3, y: 1)
        .disabled(replacement.map { !$0.available } ?? (picture.image == nil))
    }

    private func stepZoom(_ factor: CGFloat) {
        // The paper stays as it is under a pull.
        guard grabbing?.dragging != true else { return }
        if let replacement { replacement.setZoom(CanvasInteraction.boundedScale(replacement.zoom * factor)) } else { setScale(scale * factor) }
    }

    private var embeddedBody: some View {
        VStack(spacing: 8) {
            GeometryReader { geometry in
                interactiveCanvas(size: geometry.size, box: nil)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(.quaternary))
                    .task(id: requestKey(box: CGSize(width: geometry.size.width - 36, height: geometry.size.height - 36))) {
                        await render(box: CGSize(width: geometry.size.width - 36, height: geometry.size.height - 36))
                    }
            }
            .frame(minHeight: 280, maxHeight: .infinity)

            HStack(spacing: 12) {
                Spacer(minLength: 12)
                Button { setScale(scale / 1.25) } label: { Image(systemName: "minus.magnifyingglass") }
                    .accessibilityLabel(display.localized("縮小"))
                    .disabled(scale <= CanvasInteraction.minimumScale)
                    .inkuTooltip(display.tooltip("縮小", serverKey: "tooltipCanvasZoomOut"))
                Text(Double(scale).formatted(.percent.precision(.fractionLength(0)))).inkuFont(12).monospacedDigit()
                Button { setScale(scale * 1.25) } label: { Image(systemName: "plus.magnifyingglass") }
                    .accessibilityLabel(display.localized("拡大"))
                    .disabled(scale >= CanvasInteraction.maximumScale)
                    .inkuTooltip(display.tooltip("拡大", serverKey: "tooltipCanvasZoomIn"))
                Button(display.localized("用紙に合わせる")) { reset() }
                    .inkuTooltip(display.tooltip("拡大率と位置をリセット", serverKey: "tooltipCanvasZoomReset"))
            }
            .buttonStyle(.borderless)
            .inkuFont(12)
            .disabled(picture.image == nil)
        }
        .onChange(of: svg) { _, _ in showAnother() }
    }

    @ViewBuilder private func interactiveCanvas(size: CGSize, box: CGSize?) -> some View {
        CanvasWheelSurface(onScroll: applyWheel) { canvasContent(size: size, box: box) }
    }

    @ViewBuilder private func fitted(_ image: CGImage, box: CGSize?) -> some View {
        let name = Text(display.label("作品", "Work"))
        if let box {
            // Web `.canvas-box`: the work's own box with `0 8px 32px rgba(0,0,0,.18)`.
            Image(image, scale: 1, label: name)
                .resizable().interpolation(.high).scaledToFit()
                .frame(width: box.width, height: box.height)
                .shadow(color: .black.opacity(0.18), radius: 16, y: 8)
        } else {
            Image(image, scale: 1, label: name)
                .resizable().interpolation(.high).scaledToFit()
                .padding(18)
                .shadow(color: .black.opacity(0.08), radius: 8, y: 3)
        }
    }

    private func canvasContent(size: CGSize, box: CGSize?) -> some View {
              let pictureRect = fittedRect(in: size, box: box)
              // The moved picture covers it.
              let plan = hidesDetail || grabbing?.picture != nil ? nil : pictureRect.flatMap {
                  CanvasInteraction.detailPlan(picture: $0, area: size, scale: scale, offset: offset, pixelScale: displayScale,
                                               limits: InkuCore.displayLayout)
              }
              return ZStack {
                if box == nil { RoundedRectangle(cornerRadius: 14, style: .continuous).fill(.quaternary.opacity(0.3)) }
                if let image = picture.image {
                    fitted(image, box: box ?? (pictureArea(size).size == size ? nil : pictureArea(size).size))
                        .offset(x: (pictureRect?.midX ?? size.width / 2) - size.width / 2,
                                y: (pictureRect?.midY ?? size.height / 2) - size.height / 2)
                        .scaleEffect(scale).offset(offset)
                        .gesture(MagnificationGesture()
                            .onChanged { value in
                                guard !gesturesLocked else { return }
                                setScale(gestureScale * value, updatingGestureScale: false)
                            }
                            .onEnded { _ in
                                if case .viewer = style, scale < 1 {
                                    withAnimation(.easeOut(duration: 0.2)) { reset() }
                                } else { gestureScale = scale }
                            })
                        .simultaneousGesture(DragGesture()
                            .onChanged { value in
                                guard scale > 1, !gesturesLocked else { return }
                                offset = CGSize(width: dragOrigin.width + value.translation.width,
                                                height: dragOrigin.height + value.translation.height)
                            }
                            .onEnded { _ in dragOrigin = offset })
                    detailLayer(size: size, box: box)
                    rangeFrame(size: size, box: box)
                    compositionFrame(size: size, box: box)
                    if let pictureRect, let placement, let placementText, placement.visible, grabbing == nil {
                        PlacementOverlay(draft: placement,
                            paper: CanvasInteraction.zoomedPicture(pictureRect, area: size, scale: scale, offset: offset), text: placementText)
                            .frame(width: size.width, height: size.height)
                    }
                    if let grabbing, let pictureRect {
                        let pixels = Self.wholePixels(box: box ?? CGSize(width: size.width - 36, height: size.height - 36), displayScale: displayScale)
                        GrabCanvasLayer(session: grabbing, paper: CanvasInteraction.zoomedPicture(pictureRect, area: size, scale: scale, offset: offset),
                                        canvas: .init(width: pixels.width, height: pixels.height, zoom: scale), canPan: scale > 1,
                                        onPan: { way in
                                            offset = CGSize(width: offset.width + way.width, height: offset.height + way.height)
                                            dragOrigin = offset
                                        },
                                        onPinch: { setScale(scale * $0) })
                            .frame(width: size.width, height: size.height)
                    }
                } else if picture.loading || (picture.error == nil && style == .viewer && !svg.isEmpty) {
                    ProgressView(display.localized("作品を表示中"))
                } else if let error = picture.error {
                    ContentUnavailableView(display.localized("作品を表示できません"), systemImage: "exclamationmark.triangle", description: Text(error))
                } else {
                    ContentUnavailableView(display.localized("作品"), systemImage: "paintpalette", description: Text(display.localized("生成した作品や保存作品をここに表示します。")))
                        // The workspace's history arrows (38pt circles, 14pt from each edge) stay clear of the text.
                        .padding(.horizontal, box == nil ? 0 : 56)
                }
                if picture.image != nil, captionShown {
                    if case .viewer = style, phone {
                        phoneViewerCaption(size: size, fittedPicture: pictureRect)
                    } else if box == nil { captionOverlay(size: size, fittedPicture: pictureRect) } else { workspaceCaption(size: size, fittedPicture: pictureRect) }
                }
                if (picture.loading || picture.windowLoading) && picture.image != nil { ProgressView().controlSize(.small).padding(12).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing) }
              }
              .frame(width: size.width, height: size.height)
              .onContinuousHover { phase in
                  switch phase {
                  case .active(let point): if grabbing == nil { activeCompositionThing?.wrappedValue = thing(at: point, size: size, box: box) }
                  case .ended: activeCompositionThing?.wrappedValue = nil
                  }
              }
              // Only on the phone: a short pull counts as a tap too, and would be taken from the finger that moves a thing.
              .simultaneousGesture(SpatialTapGesture().onEnded { value in
                  activeCompositionThing?.wrappedValue = thing(at: value.location, size: size, box: box)
              }, including: phone ? .all : .subviews)
              .onChange(of: GrabShown(workID: grab?.workID, shown: picture.error != nil || picture.imageSVG == svg && !picture.loading), initial: true) { _, now in
                  if now.shown { grab?.session.pictureShown(workID: now.workID) }
              }
              .task(id: DetailRequest(svg: svg, plan: plan)) {
                  await picture.loadWindow(svg: svg, plan: plan, renderer: renderer)
              }
    }

    private func thingRect(_ unit: ExactJSON, size: CGSize, box: CGSize?) -> CGRect? {
        guard let values = unit["box"].array?.compactMap({ $0.number.flatMap(Double.init) }), values.count == 4,
              let fitted = fittedRect(in: size, box: box) else { return nil }
        let picture = CanvasInteraction.zoomedPicture(fitted, area: size, scale: scale, offset: offset)
        return CGRect(x: picture.minX + values[0] * picture.width, y: picture.minY + values[1] * picture.height,
                      width: (values[2] - values[0]) * picture.width, height: (values[3] - values[1]) * picture.height)
    }

    private func thing(at point: CGPoint, size: CGSize, box: CGSize?) -> String? {
        compositionUnits.compactMap { unit -> (String, CGRect)? in
            guard let number = unit["thing"].number, let rect = thingRect(unit, size: size, box: box), rect.contains(point) else { return nil }
            return (number, rect)
        }.min { $0.1.width * $0.1.height < $1.1.width * $1.1.height }?.0
    }

    @ViewBuilder private func compositionFrame(size: CGSize, box: CGSize?) -> some View {
        if grabbing == nil, let active = activeCompositionThing?.wrappedValue {
          ForEach(Array(compositionUnits.enumerated()), id: \.offset) { _, unit in
           if unit["thing"].number == active, let rect = thingRect(unit, size: size, box: box) {
            Rectangle().strokeBorder(Color.accentColor, lineWidth: 2).background(Color.accentColor.opacity(0.08))
                .frame(width: max(1, rect.width), height: max(1, rect.height)).position(x: rect.midX, y: rect.midY)
                .frame(width: size.width, height: size.height, alignment: .topLeading)
                .allowsHitTesting(false).accessibilityHidden(true)
           }
          }
        }
    }

    /// The fitted picture at 100% in the canvas area.
    private func fittedRect(in size: CGSize, box: CGSize?) -> CGRect? {
        guard let image = picture.image, image.width > 0, image.height > 0 else { return nil }
        let area = pictureArea(size)
        let container = box.map { CGRect(x: area.midX - $0.width / 2, y: area.midY - $0.height / 2, width: $0.width, height: $0.height) }
            ?? (area.size == size ? area.insetBy(dx: 18, dy: 18) : area)
        return CanvasInteraction.fittedPicture(aspect: CGFloat(image.width) / CGFloat(image.height), in: container)
    }

    /// The range's frame at its place in the picture, following zoom and pan; an invalid edit keeps the last frame dashed.
    @ViewBuilder private func rangeFrame(size: CGSize, box: CGSize?) -> some View {
        if let preview = rangePreview, preview.bounds.count == 4, let fitted = fittedRect(in: size, box: box) {
            let picture = CanvasInteraction.zoomedPicture(fitted, area: size, scale: scale, offset: offset)
            let rect = CGRect(x: picture.minX + preview.bounds[0] * picture.width, y: picture.minY + preview.bounds[1] * picture.height,
                              width: (preview.bounds[2] - preview.bounds[0]) * picture.width, height: (preview.bounds[3] - preview.bounds[1]) * picture.height)
            Rectangle()
                .strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: preview.invalid ? [6, 4] : []))
                .background(Color.accentColor.opacity(0.08))
                .frame(width: max(rect.width, 1), height: max(rect.height, 1))
                .position(x: rect.midX, y: rect.midY)
                .frame(width: size.width, height: size.height, alignment: .topLeading)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
    }

    /// The last complete window, and over it the one being drawn. Each keeps its place under later zoom and pan
    /// until its replacement is drawn.
    @ViewBuilder private func detailLayer(size: CGSize, box: CGSize?) -> some View {
        if scale > 1.001, let fitted = fittedRect(in: size, box: box) {
            let zoomed = CanvasInteraction.zoomedPicture(fitted, area: size, scale: scale, offset: offset)
            ZStack(alignment: .topLeading) {
                ForEach(Array([picture.window, picture.pendingWindow].compactMap { $0 }.enumerated()), id: \.offset) { _, window in
                    Image(decorative: window.image, scale: 1)
                        .resizable().interpolation(.high)
                        .frame(width: window.unit.width * zoomed.width, height: window.unit.height * zoomed.height)
                        .offset(x: zoomed.minX + window.unit.minX * zoomed.width, y: zoomed.minY + window.unit.minY * zoomed.height)
                }
            }
            .frame(width: size.width, height: size.height, alignment: .topLeading)
            .clipped()
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }

    private func applyWheel(_ deltaY: CGFloat) -> Bool {
        guard picture.image != nil, deltaY != 0 else { return false }
        setScale(CanvasInteraction.wheelScale(from: scale, deltaY: deltaY))
        return true
    }

    private struct RequestKey: Hashable {
        let svg: String
        let width: UInt32
        let height: UInt32
        let picture: ObjectIdentifier
    }
    /// Whether the whole of this work's picture stands on the canvas, or never will.
    private struct GrabShown: Equatable { let workID: String?, shown: Bool }
    private struct DetailRequest: Equatable { let svg: String; let plan: CanvasDetailPlan? }
    private func requestKey(box: CGSize) -> RequestKey {
        let pixels = Self.wholePixels(box: box, displayScale: displayScale)
        return RequestKey(svg: svg, width: pixels.width, height: pixels.height, picture: ObjectIdentifier(picture))
    }
    /// The whole is drawn for 100%; a zoomed canvas adds the visible window on top (detailLayer).
    static func wholePixels(box: CGSize, displayScale: CGFloat) -> (width: UInt32, height: UInt32) {
        var width = max(128, min(4096, ceil(max(1, box.width) * displayScale / 128) * 128))
        var height = max(128, min(4096, ceil(max(1, box.height) * displayScale / 128) * 128))
        let factor = min(1, sqrt(8_000_000 / (width * height)))
        width *= factor; height *= factor
        return (UInt32(width), UInt32(height))
    }
    private func render(box: CGSize) async {
        let request = requestKey(box: box)
        await picture.load(svg: svg, width: request.width, height: request.height, renderer: renderer)
        if let image = picture.image, image.height > 0 { imageAspect = CGFloat(image.width) / CGFloat(image.height) }
    }
    private var activeQuote: String? {
        activeCompositionThing?.wrappedValue.flatMap { compositionQuotes[$0] }.flatMap { $0.isEmpty ? nil : $0 }
    }
    private var markedCaption: AttributedString {
        var value = AttributedString(caption)
        for span in CaptionLayout.commentRanges(caption) {
            if let range = Range(span, in: caption), let attributed = Range(range, in: value) {
                value[attributed].foregroundColor = (style == .embedded ? Color.primary : Color(white: 0.99)).opacity(0.62)
            }
        }
        if let quote = activeQuote, let range = value.range(of: quote) { value[range].backgroundColor = .accentColor.opacity(0.4) }
        return value
    }

    private func measurePlate<Plate: View>(_ plate: Plate) -> some View {
        plate.onGeometryChange(for: CGSize.self) { $0.size } action: { captionSize = $0 }
    }

    private func horizontalCaption(size: CGSize, margin: CGFloat, fontSize: CGFloat, lines: Int, bottom: CGFloat = 58) -> some View {
        let font = CTFontCreateUIFontForLanguage(.system, fontSize, nil) ?? CTFontCreateWithName("Helvetica" as CFString, fontSize, nil)
        let longest = caption.split(whereSeparator: \.isNewline).map { line -> CGFloat in
            let attributed = NSAttributedString(string: String(line), attributes: [NSAttributedString.Key(kCTFontAttributeName as String): font])
            return CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(attributed), nil, nil, nil))
        }.max() ?? 0
        let width = CaptionLayout.plateWidth(available: max(1, size.width - 2 * margin), natural: ceil(longest) + 28)
        return measurePlate(
            Text(markedCaption).font(.system(size: fontSize)).lineSpacing(14 * 0.55).lineLimit(lines)
                .multilineTextAlignment(.leading)
                .foregroundStyle(Color(white: 0.99))
                .frame(width: max(1, width - 28), alignment: .leading)
                .padding(.vertical, 9).padding(.horizontal, 14)
                .background(Color(white: 0.07, opacity: 0.78), in: RoundedRectangle(cornerRadius: 8))
        )
        .shadow(color: .black.opacity(0.22), radius: 9, y: 4)
        .frame(maxWidth: .infinity, alignment: .center)
        .padding(.horizontal, margin)
        .frame(maxHeight: .infinity, alignment: .bottom)
        .padding(.bottom, bottom)
    }
    private func verticalCaptionContentWidth(_ preferred: CGFloat, size: CGSize, edge: CGFloat, padding: CGFloat) -> CGFloat {
        guard replacement == nil else { return preferred }
        return CaptionLayout.verticalPlateContentWidth(preferred, canvasWidth: size.width, edge: edge, padding: padding)
    }

    private func verticalCaptionShift(_ fittedPicture: CGRect?, size: CGSize, edge: CGFloat) -> CGFloat {
        guard captionIsVertical, let fittedPicture, captionSize.width > 0 else { return 0 }
        return CaptionLayout.verticalPlateShift(canvasWidth: size.width, plateWidth: captionSize.width, edge: edge,
                                                picture: fittedPicture, right: captionOnRight)
    }

    private func workspaceCaptionInset(_ size: CGSize, minimum: CGFloat, vertical: Bool = false) -> CGFloat {
        WorkspaceCanvasLayout.captionInset(width: size.width, cornerWidth: workspaceCornerWidth,
                                           minimum: minimum, vertical: vertical)
    }

    private var workspaceCaptionBottom: CGFloat {
        WorkspaceCanvasLayout.captionBottom(controlsHeight: workspaceControlsHeight)
    }

    /// The phone viewer enlarges the caption while keeping the workspace's horizontal plate.
    private func phoneViewerCaption(size: CGSize, fittedPicture: CGRect?) -> some View {
        let right = display.preferences.captionPosition == "right"
        let fontSize = CGFloat(20 * display.preferences.textScale)
        let factor = fontSize / 15
        let availableWidth = max(1, size.width - 48)
        return Group {
            if display.preferences.captionVertical && verticalCaption {
                HStack(alignment: .bottom) {
                    if right { Spacer(minLength: 0) }
                    measurePlate(VerticalCaption(text: caption, color: Color(white: 0.99), highlight: activeQuote, fontSize: fontSize)
                        .frame(width: verticalCaptionContentWidth(
                            min(max(170 * factor, 13 * 14 * 1.55), size.width * 0.4, availableWidth - 24),
                            size: size, edge: 24, padding: 24),
                               height: max(80, size.height - 116))
                        .foregroundStyle(Color(white: 0.99)).padding(12)
                        .background(Color(white: 0.07, opacity: 0.78), in: RoundedRectangle(cornerRadius: 8)))
                    if !right { Spacer(minLength: 0) }
                }
                .padding(.horizontal, 24).frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, 58)
                .offset(x: verticalCaptionShift(fittedPicture, size: size, edge: 24))
            } else {
                horizontalCaption(size: size, margin: 24, fontSize: fontSize, lines: 4)
            }
        }
        .textSelection(.enabled).allowsHitTesting(true)
    }

    private func captionOverlay(size: CGSize, fittedPicture: CGRect?) -> some View {
        HStack(alignment: .bottom) {
            if display.preferences.captionPosition == "right" { Spacer(minLength: 0) }
            measurePlate(Group {
                if display.preferences.captionVertical && verticalCaption {
                    VerticalCaption(text: caption, highlight: activeQuote)
                        .frame(width: verticalCaptionContentWidth(min(170, size.width * 0.28),
                                                                 size: size, edge: 24, padding: 24),
                               height: min(320, size.height * 0.8))
                } else {
                    Text(markedCaption).font(.system(.callout, design: .serif)).lineLimit(7)
                        .textSelection(.enabled).frame(maxWidth: min(360, size.width * 0.5), alignment: .leading)
                }
            }
            .foregroundStyle(.primary).padding(12)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 6)))
            if display.preferences.captionPosition != "right" { Spacer(minLength: 0) }
        }.padding(24).frame(maxHeight: .infinity, alignment: .bottom)
            .offset(x: verticalCaptionShift(fittedPicture, size: size, edge: 24))
    }

    /// Keep the workspace plate inside the control rows, or above them on very narrow canvases.
    private func workspaceCaption(size: CGSize, fittedPicture: CGRect? = nil) -> some View {
        let inset = workspaceCaptionInset(size, minimum: 12, vertical: true)
        let bottom = workspaceCaptionBottom
        return Group {
            if captionIsVertical {
                measurePlate(VerticalCaption(text: caption, color: Color(white: 0.99), highlight: activeQuote)
                    .frame(width: verticalCaptionContentWidth(min(size.width * 0.4, 13 * 14 * 1.55),
                                                              size: size, edge: inset, padding: 28),
                           height: workspaceControlsHeight > 0 ? max(1, size.height - 58 - bottom) : max(80, size.height - 116))
                    .padding(.vertical, 9).padding(.horizontal, 14)
                    .background(Color(white: 0.07, opacity: 0.78), in: RoundedRectangle(cornerRadius: 8)))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: captionOnRight ? .trailing : .leading)
                    .padding(.horizontal, inset).padding(.top, 58).padding(.bottom, bottom)
                    .offset(x: verticalCaptionShift(fittedPicture, size: size, edge: inset))
            } else {
                horizontalCaption(size: size, margin: workspaceCaptionInset(size, minimum: 18),
                                  fontSize: InkuTypography.size(14, scale: textScale, minimum: minimumFontSize),
                                  lines: 3, bottom: bottom)
            }
        }
        .textSelection(.enabled)
        .allowsHitTesting(true)
    }

    private func bounded(_ value: CGFloat) -> CGFloat { CanvasInteraction.boundedScale(value) }
    private func setScale(_ value: CGFloat, updatingGestureScale: Bool = true) {
        let next = bounded(value)
        let previousOffset = offset
        let nextOffset = CanvasInteraction.offset(from: scale, to: next, current: previousOffset)
        offset = nextOffset
        // A simultaneous drag keeps its translation; its next event must not
        // restore the offset from before the scale change.
        dragOrigin = CGSize(width: dragOrigin.width + nextOffset.width - previousOffset.width,
                            height: dragOrigin.height + nextOffset.height - previousOffset.height)
        scale = next
        if updatingGestureScale { gestureScale = next }
    }
    private func reset() {
        scale = 1; gestureScale = 1; offset = .zero; dragOrigin = .zero
        viewport?.wrappedValue.svgKey = svgKey
    }
}

/// What the canvas shows: the latest request's picture, and the progress mark only while that
/// request is drawing. Every request takes a new generation; an older one changes nothing.
@MainActor @Observable
public final class CanvasPicture {
    public private(set) var image: CGImage?
    public private(set) var loading = false
    public private(set) var error: String?
    /// The work `image` belongs to. A coarse whole replaces only another work's picture or none.
    public private(set) var imageSVG: String?
    public private(set) var painter: DisplayRenderer.Painter?
    private var generation: UInt64 = 0

    /// A window of the zoomed picture and where it lies, as a fraction of the picture.
    public struct Window: Sendable { public let image: CGImage; public let unit: CGRect }
    /// The last complete window.
    public private(set) var window: Window?
    /// The window being drawn, its undrawn tiles transparent.
    public private(set) var pendingWindow: Window?
    public private(set) var windowLoading = false
    private var windowGeneration: UInt64 = 0

    public init() {}

    func seedIfEmpty(_ frame: CGImage, svg: String) {
        guard image == nil else { return }
        image = frame
        imageSVG = svg
    }

    public func clear() { image = nil; imageSVG = nil; painter = nil; error = nil; window = nil; pendingWindow = nil }

    /// Draw the visible window of the zoomed picture, or drop the windows at 100% or below (`plan` nil).
    /// A failed window leaves the enlarged whole in view.
    public func loadWindow(svg: String, plan: CanvasDetailPlan?, renderer: DisplayRenderer) async {
        windowGeneration &+= 1
        let mine = windowGeneration
        guard let plan, !svg.isEmpty else { window = nil; pendingWindow = nil; windowLoading = false; return }
        do {
            // Coalesce wheel and drag events; the windows already drawn stay until this one is ready.
            try await Task.sleep(for: .milliseconds(120))
            windowLoading = true
            for try await frame in renderer.window(svg: svg, region: plan.region) {
                guard windowGeneration == mine, imageSVG == svg else { return }
                let drawn = Window(image: frame.image, unit: CanvasDetailPlan.unit(of: frame.region))
                if frame.complete { window = drawn; pendingWindow = nil } else { pendingWindow = drawn }
            }
            try Task.checkCancellation()
            guard windowGeneration == mine else { return }
            windowLoading = false
        } catch {
            // A cancelled request with no request after it leaves no progress mark behind.
            guard windowGeneration == mine else { return }
            windowLoading = false
        }
    }

    public func load(svg: String, width: UInt32, height: UInt32, renderer: DisplayRenderer) async {
        generation &+= 1
        let mine = generation
        guard !svg.isEmpty else { clear(); loading = false; return }
        do {
            // Coalesce resize and pinch events; the old frame stays visible until its replacement is ready.
            try await Task.sleep(for: .milliseconds(120))
            loading = true; error = nil
            for try await frame in renderer.whole(svg: svg, width: width, height: height) {
                guard generation == mine else { return }
                if frame.coarse, image != nil, imageSVG == svg { continue }
                image = frame.image; imageSVG = svg; painter = frame.painter
            }
            try Task.checkCancellation()
            guard generation == mine else { return }
            loading = false
        } catch {
            // A cancelled request with no request after it leaves no progress mark behind.
            guard generation == mine else { return }
            loading = false
            if !(error is CancellationError), !Task.isCancelled {
                // Another work's picture may still stand here (`showAnother`).
                if imageSVG != svg { clear() }
                self.error = error.localizedDescription
            }
        }
    }
}


enum WorkspaceCanvasLayout {
    static func isCompact(width: CGFloat) -> Bool { width < 720 }

    static func captionInset(width: CGFloat, cornerWidth: CGFloat, minimum: CGFloat, vertical: Bool = false) -> CGFloat {
        guard cornerWidth > 0 else { return minimum }
        let inset = max(minimum, 18 + cornerWidth + 6)
        // Leave room for usable vertical text on the selected side, its padding and the gap to the work.
        let requiredWidth = vertical ? width / 4 + 2 * (64 + 28 + 24) : 100
        return width - 2 * inset >= requiredWidth ? inset : minimum
    }

    static func captionBottom(controlsHeight: CGFloat) -> CGFloat {
        max(58, 14 + controlsHeight + 10)
    }
}

enum CaptionLayout {
    private static let batchNumber = try! NSRegularExpression(pattern: #"^#[0-9]+"#)
    private static let refinement = try! NSRegularExpression(pattern: #"^[ \t　]*(?:推敲方針|Refinement direction)[ \t　]*[:：]"#)
    private static let comment = try! NSRegularExpression(pattern: #"\[[^\[\]\n]*\]|［[^［］\n]*］"#)

    static func batchNumberRange(_ text: String) -> NSRange? {
        batchNumber.firstMatch(in: text, range: NSRange(location: 0, length: text.utf16.count))?.range
    }

    static func commentRanges(_ text: String) -> [NSRange] {
        let lines = text.components(separatedBy: "\n")
        var offset = 0
        var ranges: [NSRange] = []
        for (index, line) in lines.enumerated() {
            let length = line.utf16.count
            let lineEnd = index < lines.count - 1 && line.hasSuffix("\r") ? length - 1 : length
            let content = NSRange(location: 0, length: lineEnd)
            if refinement.firstMatch(in: line, range: content) != nil {
                ranges.append(NSRange(location: offset, length: lineEnd))
            } else {
                ranges += comment.matches(in: line, range: content).map {
                    NSRange(location: offset + $0.range.location, length: $0.range.length)
                }
            }
            offset += length + 1
        }
        return ranges
    }

    static func plateWidth(available: CGFloat, natural: CGFloat) -> CGFloat {
        natural <= available * 0.75 ? natural : available
    }

    private static let pictureGap: CGFloat = 24

    static func verticalPlateContentWidth(_ preferred: CGFloat, canvasWidth: CGFloat, edge: CGFloat, padding: CGFloat) -> CGFloat {
        // Keep a quarter of the canvas available to the picture when the preferred plate is too wide.
        let maxContent = canvasWidth * 0.375 - edge - pictureGap - padding
        return max(1, min(preferred, maxContent))
    }

    static func verticalPlateShift(canvasWidth: CGFloat, plateWidth: CGFloat, edge: CGFloat,
                                   picture: CGRect, right: Bool) -> CGFloat {
        let space = right ? canvasWidth - picture.maxX : picture.minX
        let shift = max(0, space - edge - plateWidth - pictureGap)
        return right ? -shift : shift
    }

    static func pictureArea(_ size: CGSize, plate: CGSize, vertical: Bool, edge: CGFloat,
                            reserveHistorySpace: Bool = false) -> CGRect {
        if vertical {
            let width = max(1, size.width - 2 * (edge + plate.width + pictureGap))
            return CGRect(x: (size.width - width) / 2, y: 0, width: width, height: size.height)
        }
        let height = max(0, size.height - plate.height - edge)
        let margin = min(pictureGap, max(0, (height - 1) / 2))
        let width = reserveHistorySpace ? min(size.width, CanvasInteraction.webFitWidth(size.width)) : size.width
        return CGRect(x: (size.width - width) / 2, y: margin, width: width, height: max(1, height - 2 * margin))
    }
}

private struct VerticalCaption: View {
    let text: String
    var color: Color? = nil
    var highlight: String? = nil
    var fontSize: CGFloat = 15
    var body: some View {
        Canvas { context, size in
            context.withCGContext { cg in
                let font = CTFontCreateWithName("HiraginoMincho-W3" as CFString, fontSize, nil)
                let ink = (color ?? .primary).resolve(in: context.environment).cgColor
                let attributes: [NSAttributedString.Key: Any] = [
                    NSAttributedString.Key(kCTFontAttributeName as String): font,
                    NSAttributedString.Key(kCTVerticalFormsAttributeName as String): true,
                    NSAttributedString.Key(kCTForegroundColorAttributeName as String): ink,
                ]
                let string = NSMutableAttributedString(string: text, attributes: attributes)
                let lit = Color.yellow.resolve(in: context.environment).cgColor
                let highlighted = highlight.flatMap { quote -> NSRange? in
                    guard !quote.isEmpty else { return nil }
                    let range = (text as NSString).range(of: quote)
                    return range.location == NSNotFound ? nil : range
                }
                func paint(_ range: NSRange, _ color: CGColor) {
                    string.addAttribute(NSAttributedString.Key(kCTForegroundColorAttributeName as String), value: color, range: range)
                }
                for range in CaptionLayout.commentRanges(text) {
                    if let faint = ink.copy(alpha: ink.alpha * 0.62) { paint(range, faint) }
                }
                if let highlighted { paint(highlighted, lit) }
                let number = CaptionLayout.batchNumberRange(text)
                if let number { paint(number, CGColor(gray: 0, alpha: 0)) }
                let setter = CTFramesetterCreateWithAttributedString(string)
                let frame = CTFramesetterCreateFrame(setter, CFRange(location: 0, length: 0),
                    CGPath(rect: CGRect(origin: .zero, size: size), transform: nil),
                    [kCTFrameProgressionAttributeName: CTFrameProgression.rightToLeft.rawValue] as CFDictionary)
                cg.saveGState()
                cg.translateBy(x: 0, y: size.height); cg.scaleBy(x: 1, y: -1)
                CTFrameDraw(frame, cg)
                // Use the original character slots of the vertical layout, then draw the ASCII glyphs upright.
                if let number {
                    drawUprightNumber(number, in: frame, font: font, ink: ink, lit: lit, highlighted: highlighted, context: cg)
                }
                cg.restoreGState()
            }
        }.accessibilityLabel(text)
    }

    private func drawUprightNumber(_ number: NSRange, in frame: CTFrame, font: CTFont, ink: CGColor, lit: CGColor,
                                   highlighted: NSRange?, context: CGContext) {
        let lines = CTFrameGetLines(frame) as! [CTLine]
        var origins = [CGPoint](repeating: .zero, count: lines.count)
        CTFrameGetLineOrigins(frame, CFRange(), &origins)
        context.textMatrix = .identity
        for (line, origin) in zip(lines, origins) {
            let range = CTLineGetStringRange(line)
            let slots = NSIntersectionRange(number, NSRange(location: range.location, length: range.length))
            for index in slots.location..<NSMaxRange(slots) {
                let color = highlighted.map { NSLocationInRange(index, $0) } == true ? lit : ink
                let glyph = CTLineCreateWithAttributedString(NSAttributedString(
                    string: (text as NSString).substring(with: NSRange(location: index, length: 1)),
                    attributes: [NSAttributedString.Key(kCTFontAttributeName as String): font,
                                 NSAttributedString.Key(kCTForegroundColorAttributeName as String): color]))
                let bounds = CTLineGetBoundsWithOptions(glyph, .useGlyphPathBounds)
                let start = CTLineGetOffsetForStringIndex(line, index, nil)
                let end = CTLineGetOffsetForStringIndex(line, index + 1, nil)
                context.textPosition = CGPoint(x: origin.x - bounds.midX, y: origin.y - (start + end) / 2 - bounds.midY)
                CTLineDraw(glyph, context)
            }
        }
    }
}

/// Thumbnails that finish loading are shown together at most every 50 ms, so the decodes of a page become a few
/// updates of the window rather than one each. One already in memory is shown at once.
@MainActor
final class ThumbnailPublication {
    static let shared = ThumbnailPublication()
    private var waiting: [CheckedContinuation<Void, Never>] = []
    private var flush: Task<Void, Never>?

    func next() async {
        await withCheckedContinuation { continuation in
            waiting.append(continuation)
            guard flush == nil else { return }
            flush = Task { @MainActor [weak self] in
                try? await Task.sleep(for: .milliseconds(50))
                self?.release()
            }
        }
    }

    private func release() {
        flush = nil
        let ready = waiting
        waiting = []
        ready.forEach { $0.resume() }
    }
}

@MainActor
struct ArtworkThumbnail: View {
    let work: SavedWork
    let thumbnails: ArtworkThumbnails
    /// The iPhone library's square tiles (2026-11-13, as in Photos): the picture fills the tile, without the frame.
    var fills = false
    @Environment(DisplaySettings.self) private var display: DisplaySettings?
    @State private var image: CGImage?
    @State private var failed = false
    @State private var displayedIdentity: Identity?
    private struct Identity: Equatable {
        let id: String
        let renderHash: String?
    }
    private var identity: Identity { Identity(id: work.id, renderHash: work.renderHash) }
    private var currentImage: CGImage? {
        if displayedIdentity == identity, let image { return image }
        return thumbnails.cachedImage(for: work)
    }

    /// HistoryThumbnail.svelte:51-62: one dot for both layers, its title naming the layer that fell.
    private var fallbackMarkLabel: String? {
        guard let display else { return nil }
        let labels = [work.interpretFallback.flatMap { $0.isEmpty ? nil : display.webCopy("interpretFallbackBadge", "解釈フォールバック") },
                      FallbackCopy.composeReason(work.composeFallback).map { _ in display.webCopy("composeFallbackBadge", "作曲フォールバック") }]
            .compactMap { $0 }
        return labels.isEmpty ? nil : labels.joined(separator: " / ")
    }

    var body: some View {
        ZStack {
            if fills { Rectangle().fill(.quaternary.opacity(0.3)) } else { RoundedRectangle(cornerRadius: 6).fill(.quaternary.opacity(0.3)) }
            if let image = currentImage {
                if fills { Image(decorative: image, scale: 1).resizable().scaledToFill() }
                else { Image(decorative: image, scale: 1).resizable().scaledToFit().padding(4) }
            } else if failed, displayedIdentity == identity {
                Image(systemName: "exclamationmark.triangle").foregroundStyle(.secondary)
            }
        }
        .overlay(alignment: .topTrailing) {
            if let label = fallbackMarkLabel, let display {
                Circle().fill(Color(red: 0.878, green: 0.659, blue: 0.314))
                    .overlay(Circle().stroke(Color(red: 0.42, green: 0.267, blue: 0.063)))
                    .frame(width: 7, height: 7)
                    .padding(3)
                    .accessibilityLabel(label)
                    .inkuTooltip(display.tooltipValue(label), focus: .none)
            }
        }
        .task(id: identity) {
            let requestedIdentity = identity
            displayedIdentity = requestedIdentity
            failed = false
            image = thumbnails.cachedImage(for: work)
            if image != nil { return }
            do {
                let rendered = try await thumbnails.image(for: work)
                await ThumbnailPublication.shared.next()
                guard !Task.isCancelled else { return }
                displayedIdentity = requestedIdentity
                image = rendered
            } catch {
                guard !Task.isCancelled else { return }
                displayedIdentity = requestedIdentity
                failed = true
            }
        }
    }
}
