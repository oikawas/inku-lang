import SwiftUI

/// What `ArtworkCanvas` needs for things to be moved on it. Nothing of it shows until the session is begun.
struct GrabCanvas {
    let session: GrabSession
    /// The work the canvas shows; the session is told when its picture stands there.
    let workID: String?
}

/// What the pointer or the finger does over the canvas: takes a thing, or moves the paper where there is none (Web
/// `GrabPointer`). Points are those of the canvas area; the session is told fractions of the paper as it stands now.
@MainActor @Observable
final class GrabPointer {
    /// No more than this is a press, not a pull.
    static let slop: CGFloat = 3
    enum Cursor { case arrow, open, closed }

    /// The paper is moved, not a thing.
    private(set) var panning = false
    /// Space is held: the paper is moved, also from over a thing.
    var space = false

    @ObservationIgnored private var press: (at: CGPoint, start: CGPoint, pulled: Bool)?
    @ObservationIgnored private var latest = CGPoint.zero
    @ObservationIgnored private var session: GrabSession?
    /// The paper on the canvas, with its zoom and its pan.
    @ObservationIgnored private var paper = CGRect.zero
    @ObservationIgnored private var canPan = false
    @ObservationIgnored private var movePaper: (CGSize) -> Void = { _ in }

    /// A thing is pressed: the zoom waits until it is let go.
    var isPressed: Bool { press != nil }

    func follow(_ session: GrabSession, paper: CGRect, canPan: Bool, movePaper: @escaping (CGSize) -> Void) {
        self.session = session; self.paper = paper; self.canPan = canPan; self.movePaper = movePaper
    }

    func down(at point: CGPoint) {
        guard press == nil, !panning, let session else { return }
        latest = point
        guard !space, session.phase != .on || session.canMove, let at = GrabGeometry.point(point, on: paper) else { return pan() }
        // Set before the session is told: it may know already that nothing is here.
        press = (at, point, false)
        if !session.down(at: at, reach: GrabGeometry.reach(on: paper), onNothing: { [weak self] in self?.nothingHere($0) ?? false }) { press = nil }
    }

    func move(to point: CGPoint) {
        let from = latest
        latest = point
        if panning { return movePaper(CGSize(width: point.x - from.x, height: point.y - from.y)) }
        guard var press else { return }
        press.pulled = press.pulled || hypot(point.x - press.start.x, point.y - press.start.y) > Self.slop
        self.press = press
        guard press.pulled else { return }
        session?.drag(CGSize(width: (point.x - paper.minX) / paper.width - press.at.x, height: (point.y - paper.minY) / paper.height - press.at.y))
    }

    func up(cancelled: Bool = false) {
        panning = false
        guard press != nil else { return }
        press = nil
        session?.lift(cancelled: cancelled)
    }

    /// The pointer moves without a press, or left the canvas (nil). Not for a finger.
    func hover(at point: CGPoint?) {
        guard press == nil, !panning, let session else { return }
        session.hover(at: point.flatMap { GrabGeometry.point($0, on: paper) }, reach: GrabGeometry.reach(on: paper))
    }

    /// The canvas is gone, or no longer the one in use.
    func stop() {
        up(cancelled: true)
        space = false
        hover(at: nil)
    }

    func cursor(over session: GrabSession, canPan: Bool) -> Cursor {
        if panning || session.dragging { return .closed }
        return space ? (canPan ? .open : .arrow) : session.pointed != nil ? .open : .arrow
    }

    private func nothingHere(_ stillDown: Bool) -> Bool {
        guard stillDown, canPan, press != nil else { return false }
        press = nil
        pan()
        return true
    }

    /// Goes on from where the pointer is now.
    private func pan() { panning = canPan }
}

/// Over the saved picture while its things are moved: the moved picture, the frame of the thing pointed at or held, and
/// the pointer.
@MainActor
struct GrabCanvasLayer: View {
    let session: GrabSession
    /// The paper on the canvas, with its zoom and its pan.
    let paper: CGRect
    /// The pixels the canvas draws the picture with, and its zoom.
    let canvas: GrabSession.Canvas
    let canPan: Bool
    let onPan: (CGSize) -> Void
    /// Times what the zoom is now.
    let onPinch: (CGFloat) -> Void
    @State private var pointer = GrabPointer()

    /// The system's blue, as the iPhone's light is. Beside the Web's #2f6fd0 it stands out more on a dark ground and
    /// around a blue thing. Not the accent color: on a Mac that is any color, and may be the thing's own.
    static let light = Color(red: 0, green: 122 / 255, blue: 1)

    var body: some View {
        // The frame is drawn here: at rest it is another than the one of a thing that is held.
        ZStack(alignment: .topLeading) {
            GrabPictureView(picture: session.picture, move: session.layers != nil ? session.move : .zero, box: nil,
                            glows: true, returns: session.returns, paper: paper, light: Self.light)
            if let frame = session.frame { GrabFrame(frame: frame, paper: paper, light: Self.light) }
            GrabPointerSurface(pointer: pointer.following(session, paper: paper, canPan: canPan, movePaper: onPan),
                               cursor: pointer.cursor(over: session, canPan: canPan), takesKeys: session.held == nil, onPinch: onPinch)
        }
        .onAppear { session.canvas = canvas }
        .task(id: canvas) {
            // One drawing for a turn of the wheel, as the canvas's own.
            do { try await Task.sleep(for: .milliseconds(120)) } catch { return }
            session.canvas = canvas
        }
    }
}

private extension GrabPointer {
    func following(_ session: GrabSession, paper: CGRect, canPan: Bool, movePaper: @escaping (CGSize) -> Void) -> GrabPointer {
        follow(session, paper: paper, canPan: canPan, movePaper: movePaper)
        return self
    }
}

/// Around a thing's box: a light one for what is pointed at or held, a thin dashed one for what the band's choices act on.
struct GrabFrame: View {
    let frame: GrabSession.Frame
    let paper: CGRect
    let light: Color

    var rect: CGRect {
        let box = frame.box.offsetBy(dx: frame.move.width, dy: frame.move.height)
        return CGRect(x: paper.minX + box.minX * paper.width, y: paper.minY + box.minY * paper.height,
                      width: max(6, box.width * paper.width), height: max(6, box.height * paper.height))
    }

    var body: some View {
        let rect = rect, shape = RoundedRectangle(cornerRadius: 8)
        Group {
            if frame.rests {
                shape.strokeBorder(light, style: StrokeStyle(lineWidth: 1, dash: [4, 3])).opacity(0.75)
            } else {
                ZStack {
                    RoundedRectangle(cornerRadius: 9).strokeBorder(.white.opacity(0.8), lineWidth: 1).padding(-1)
                    shape.strokeBorder(light, lineWidth: 2)
                }
                .shadow(color: light, radius: 5)
            }
        }
        .frame(width: rect.width, height: rect.height)
        .position(x: rect.midX, y: rect.midY)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
