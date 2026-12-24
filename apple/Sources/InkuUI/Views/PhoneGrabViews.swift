import InkuHost
import InkuPersistence
import SwiftUI

/// What a long press on the picture tells: where it is, in points of the view.
enum PhoneGrabTouch: Equatable { case began(CGPoint), moved(CGPoint), ended, cancelled }

/// The long press over the picture, the moved picture above it, and VoiceOver's way to the same.
@MainActor
struct PhoneGrabSurface: ViewModifier {
    let session: PhoneGrabSession
    let work: SavedWork
    let picture: CanvasPicture
    let viewport: CanvasViewport
    let allowed: Bool
    let display: DisplaySettings
    @State private var area = CGSize.zero
    @State private var start = CGPoint.zero
    @State private var listed = false
    @Environment(\.displayScale) private var displayScale

    private var paper: CGRect? {
        picture.image.flatMap {
            PhoneGrabGeometry.paper(in: area, savedAspect: work.renderCanvasAspectRatio,
                                    image: CGSize(width: $0.width, height: $0.height), viewport: viewport)
        }
    }

    func body(content: Content) -> some View {
        content
            .overlay { if session.isOpen, let paper { PhoneGrabLayers(session: session, paper: paper) } }
            .overlay(alignment: .bottom) {
                if let refusal = session.refusal {
                    Text(PhoneGrabCopy.text(refusal, display: display)).inkuFont(InkuTypography.phoneReadingCaption)
                        .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true).foregroundStyle(.white)
                        .padding(.horizontal, 16).padding(.vertical, 10).background(Color.black.opacity(0.72), in: RoundedRectangle(cornerRadius: 18))
                        .padding(14).transition(.opacity).allowsHitTesting(false)
                }
            }
            .animation(.easeInOut(duration: 0.2), value: session.refusal)
            .onGeometryChange(for: CGSize.self) { $0.size } action: { area = $0 }
            .contentShape(Rectangle())
            .phoneGrabGesture(enabled: allowed || session.holding, onTouch: touch)
            .accessibilityActions {
                if allowed { Button(display.label("物を動かす", "Move a thing")) { measure(); listed = true } }
            }
            .sheet(isPresented: $listed) {
                PhoneGrabList(session: session, workID: work.id, display: display)
                    .environment(display).inkuPhoneFrontText(true, textScale: display.preferences.textScale)
            }
            .onChange(of: work.id) { _, id in
                // The work saved from here keeps the moved picture over it until its own is drawn.
                if session.phase != .saved(id) { session.close() } else { finish() }
            }
            .onChange(of: picture.imageSVG) { _, _ in finish() }
            .onChange(of: picture.error) { _, error in if error != nil, session.phase == .saved(work.id) { session.close() } }
    }

    private func finish() {
        if session.phase == .saved(work.id), picture.imageSVG == work.svg { session.close() }
    }

    /// The pixels `ArtworkCanvas` draws the page's picture with.
    private func measure() {
        session.zoom = viewport.scale
        guard let image = picture.image, image.height > 0 else { return }
        let aspect = work.renderCanvasAspectRatio.map { CGFloat($0) } ?? CGFloat(image.width) / CGFloat(image.height)
        session.pixels = ArtworkCanvas.wholePixels(box: CanvasInteraction.viewerPaper(in: area, aspect: aspect).size, displayScale: displayScale)
    }

    private func touch(_ touch: PhoneGrabTouch) {
        switch touch {
        case .began(let point):
            start = point
            measure()
            session.press(at: paper.flatMap { PhoneGrabGeometry.point(point, on: $0) },
                          reach: paper.map(PhoneGrabGeometry.reach(on:)) ?? 0, workID: work.id)
        case .moved(let point): if let paper { session.drag(PhoneGrabGeometry.distance(from: start, to: point, on: paper)) }
        case .ended: session.release()
        case .cancelled: session.release(cancelled: true)
        }
    }
}

/// The picture in three parts over the saved one, or, until they are drawn, only the frame of what is held.
@MainActor
private struct PhoneGrabLayers: View {
    let session: PhoneGrabSession
    let paper: CGRect
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let picture = session.picture {
                ZStack {
                    if let below = picture.below { part(below) }
                    ZStack {
                        if session.phase == .idle || session.phase == .placed, picture.rest == nil, let glow = picture.glow {
                            part(glow.rim, tinted: true).foregroundStyle(.white.opacity(0.85))
                            part(glow.color, tinted: true).foregroundStyle(Color.accentColor)
                        }
                        part(picture.held)
                    }
                    .offset(offset(picture.way(to: session.move)))
                    if let above = picture.above { part(above) }
                }
                .transition(.opacity)
            }
            if session.picture == nil || session.picture?.rest != nil, let box = session.held?.piece.box {
                let frame = CGRect(x: box.minX * paper.width, y: box.minY * paper.height,
                                   width: max(2, box.width * paper.width), height: max(2, box.height * paper.height))
                RoundedRectangle(cornerRadius: 4).stroke(Color.accentColor, lineWidth: 2)
                    .shadow(color: .accentColor, radius: 5)
                    .frame(width: frame.width, height: frame.height)
                    .offset(x: frame.minX, y: frame.minY).offset(offset(session.move))
            }
        }
        .frame(width: paper.width, height: paper.height, alignment: .topLeading)
        .clipped()
        .position(x: paper.midX, y: paper.midY)
        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: session.returns)
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.2), value: session.picture != nil)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func part(_ image: CGImage, tinted: Bool = false) -> some View {
        Image(decorative: image, scale: 1).renderingMode(tinted ? .template : .original).resizable().interpolation(.high).frame(width: paper.width, height: paper.height)
    }

    private func offset(_ move: CGSize) -> CGSize { CGSize(width: move.width * paper.width, height: move.height * paper.height) }
}

/// Under the picture while its things are moved: what moves together, and to keep the picture or not.
@MainActor
struct PhoneGrabBand: View {
    let session: PhoneGrabSession
    let display: DisplaySettings
    let canWrite: Bool
    let onSaved: @MainActor (SavedWork) async -> Void

    private var saving: Bool { session.phase != .placed }

    var body: some View {
        VStack(spacing: 8) {
            if session.showsScope {
                HStack(spacing: 4) {
                    scope(display.label("重なる物も", "With overlaps"), together: true)
                    scope(display.label("これだけ", "Only this"), together: false)
                }
                .padding(3).background(Color.white.opacity(0.12), in: Capsule())
            }
            if let message = session.message {
                Text(PhoneGrabCopy.text(message, display: display)).inkuFont(InkuTypography.phoneReadingCaption)
                    .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 10) {
                Button { session.close() } label: { label(display.label("やめる", "Cancel")).background(Color.white.opacity(0.16), in: Capsule()) }
                    .disabled(saving)
                Button { session.keep(onSaved: onSaved) } label: {
                    label(display.label("この形を残す", "Keep this")).opacity(saving ? 0 : 1)
                        .overlay { if saving { ProgressView().tint(.black) } }
                        .foregroundStyle(.black).background(Color.white, in: Capsule())
                }
                .disabled(!canWrite || !session.canKeep).opacity(saving || (canWrite && session.canKeep) ? 1 : 0.4)
                .accessibilityLabel(display.label("この形を残す", "Keep this"))
            }
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 22).padding(.vertical, 10)
        .onChange(of: session.message) { _, message in
            if let message { AccessibilityNotification.Announcement(PhoneGrabCopy.text(message, display: display)).post() }
        }
    }

    private func label(_ title: String) -> some View {
        Text(title).inkuFont(InkuTypography.phoneReadingBody).lineLimit(1).minimumScaleFactor(0.6)
            .padding(.horizontal, 12).frame(maxWidth: .infinity, minHeight: 44).contentShape(Capsule())
    }

    private func scope(_ title: String, together: Bool) -> some View {
        let selected = session.held?.together == together
        return Button { session.setTogether(together) } label: {
            label(title).background(Color.white.opacity(selected ? 0.24 : 0), in: Capsule())
        }
        .disabled(!session.canChange)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

@MainActor
enum PhoneGrabCopy {
    static let places = ["golden_ul", "golden_ur", "golden_ll", "golden_lr", "third_top", "third_left", "third_right", "third_bottom", "center"]

    static func text(_ message: PhoneGrabSession.Message, display: DisplaySettings) -> String {
        switch message {
        case .cannotPlace: display.label("そこには置けません。", "It can’t go there.")
        case .alreadyThere: display.label("もうそこにあります。", "It is already there.")
        case .failed(let reason): reason
        }
    }

    static func text(_ refusal: PhoneGrabSession.Refusal, display: DisplaySettings) -> String {
        switch refusal {
        case .nothingHere: display.label("ここに動かせる物はありません。", "Nothing here can be moved.")
        case .fitted: display.label("別の紙にはめ込んだ作品では、物を動かせません。", "Things can’t be moved in a work fitted onto another paper.")
        case .unrecorded: display.label("この作品では、物を動かせません。", "Things can’t be moved in this work.")
        }
    }
}

/// VoiceOver's way: a thing by its name, then one of the nine places. The band takes over once it is there.
@MainActor
private struct PhoneGrabList: View {
    let session: PhoneGrabSession
    let workID: String
    let display: DisplaySettings
    @State private var units: [GrabUnit]?
    @State private var chosen: GrabUnit?
    @State private var moving = false
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                if let chosen {
                    if let message = session.message { Text(PhoneGrabCopy.text(message, display: display)) }
                    ForEach(PhoneGrabCopy.places, id: \.self) { place in
                        row(CompositionNames.placeName(place, language: display.preferences.language)) {
                            moving = true
                            Task {
                                if await session.place(chosen, at: place) { dismiss() }
                                moving = false
                            }
                        }
                    }.disabled(moving)
                } else if let units {
                    if units.isEmpty { Text(display.label("この絵には動かせる物がありません。", "Nothing in this picture can be moved.")) }
                    ForEach(units) { unit in row(unit.title ?? unit.text) { chosen = unit } }
                } else { ProgressView() }
            }
            .navigationTitle(chosen.map { $0.title ?? $0.text } ?? display.label("物を動かす", "Move a thing"))
            .inkuInlineNavigationTitle()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button { dismiss() } label: { Image(systemName: "xmark") }.accessibilityLabel(display.localized("閉じる"))
                }
            }
        }
        .task { units = await session.things(workID: workID) }
    }

    private func row(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).inkuFont(14).frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).contentShape(Rectangle())
        }.buttonStyle(.plain)
    }
}

extension View {
    /// Elsewhere than on iOS there is no finger to hold a thing with.
    @ViewBuilder
    func phoneGrabGesture(enabled: Bool, onTouch: @escaping (PhoneGrabTouch) -> Void) -> some View {
        #if os(iOS)
        gesture(PhoneGrabRecognizer(enabled: enabled, onTouch: onTouch))
        #else
        self
        #endif
    }
}
