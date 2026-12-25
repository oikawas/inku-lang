import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

/// The pointer over the canvas (the Web's `pointer.test.ts`), and where it comes to on the canvas as it is laid out.
@MainActor final class GrabCanvasTests: XCTestCase {
    /// The paper is 1000 × 500, moved by the pan.
    @MainActor private final class Desk {
        let board = Spots()
        let pointer = GrabPointer()
        private(set) lazy var session = board.session()
        var pan = CGSize.zero
        var zoomed: Bool { didSet { follow() } }

        init(zoomed: Bool = true) async throws {
            self.zoomed = zoomed
            session.begin(workID: "work")
            try await until { self.session.phase == .on }
            follow()
        }
        func follow() {
            pointer.follow(session, paper: CGRect(x: pan.width, y: pan.height, width: 1000, height: 500), canPan: zoomed) { [unowned self] way in
                pan.width += way.width; pan.height += way.height
                follow()
            }
        }
        /// Presses until what is there is known.
        func press(_ x: Double, _ y: Double) async throws {
            pointer.down(at: CGPoint(x: x, y: y))
            try await until { self.session.dragging || self.pointer.panning || self.session.notice != nil }
        }
    }

    func testAThingFollowsThePointerFromWhereItWasPressed() async throws {
        let desk = try await Desk()
        try await desk.press(250, 125)
        XCTAssertEqual(desk.board.points, [CGPoint(x: 0.25, y: 0.25)])
        desk.pointer.move(to: CGPoint(x: 252, y: 127))
        XCTAssertEqual(desk.session.move, .zero, "less than a pull")
        XCTAssertEqual(desk.pointer.cursor(over: desk.session, canPan: true), .closed)
        desk.pointer.move(to: CGPoint(x: 350, y: 175))
        XCTAssertEqual(desk.session.move.width, 0.1, accuracy: 1e-9); XCTAssertEqual(desk.session.move.height, 0.1, accuracy: 1e-9)
        desk.pointer.move(to: CGPoint(x: 251, y: 125))
        XCTAssertEqual(desk.session.move.width, 0.001, accuracy: 1e-9, "once pulled, it follows also near its start")
        XCTAssertTrue(desk.pointer.isPressed)
        desk.pointer.up(cancelled: true)
        XCTAssertFalse(desk.pointer.isPressed); XCTAssertFalse(desk.session.dragging); XCTAssertEqual(desk.session.moveCount, 0)
        XCTAssertEqual(desk.pan, .zero)
    }

    func testAPressThatIsNotAPullMovesNothing() async throws {
        let desk = try await Desk()
        try await desk.press(250, 125)
        desk.pointer.move(to: CGPoint(x: 253, y: 125))
        desk.pointer.up()
        try await until { desk.session.ready }
        XCTAssertEqual(desk.session.moveCount, 0)
    }

    func testWhereNothingIsThePaperGoesOnFromWhereThePointerIs() async throws {
        let desk = try await Desk()
        desk.pointer.down(at: CGPoint(x: 900, y: 400))
        desk.pointer.move(to: CGPoint(x: 950, y: 400))
        XCTAssertEqual(desk.pan, .zero, "it is not known yet")
        try await until { desk.pointer.panning }
        desk.pointer.move(to: CGPoint(x: 960, y: 410))
        XCTAssertEqual(desk.pan, CGSize(width: 10, height: 10))
        XCTAssertEqual(desk.pointer.cursor(over: desk.session, canPan: true), .closed)
        desk.pointer.up()
        XCTAssertFalse(desk.pointer.panning); XCTAssertNil(desk.session.notice); XCTAssertNil(desk.session.held)
        // The same spot of the paper, known already.
        desk.pointer.down(at: CGPoint(x: 910, y: 410))
        XCTAssertTrue(desk.pointer.panning)
        desk.pointer.move(to: CGPoint(x: 810, y: 310)); desk.pointer.up()
        XCTAssertEqual(desk.pan, CGSize(width: -90, height: -90))
        XCTAssertEqual(desk.board.points.count, 1)
    }

    func testAWholePictureStaysWhereItIsAndSaysThatNothingIsHere() async throws {
        let desk = try await Desk(zoomed: false)
        try await desk.press(900, 400)
        XCTAssertEqual(desk.session.notice, .nothingHere)
        desk.pointer.move(to: CGPoint(x: 500, y: 100)); desk.pointer.up()
        XCTAssertEqual(desk.pan, .zero)
        // Beside the paper there is nothing to say.
        desk.pointer.down(at: CGPoint(x: 1200, y: 100))
        XCTAssertFalse(desk.pointer.isPressed); XCTAssertFalse(desk.pointer.panning)
        XCTAssertEqual(desk.board.points.count, 1)
    }

    func testSpaceMovesThePaperAlsoFromOverAThing() async throws {
        let desk = try await Desk()
        desk.pointer.space = true
        XCTAssertEqual(desk.pointer.cursor(over: desk.session, canPan: true), .open)
        XCTAssertEqual(desk.pointer.cursor(over: desk.session, canPan: false), .arrow)
        desk.pointer.down(at: CGPoint(x: 250, y: 125))
        desk.pointer.move(to: CGPoint(x: 260, y: 120))
        desk.pointer.space = false
        desk.pointer.move(to: CGPoint(x: 270, y: 120))
        XCTAssertEqual(desk.pan, CGSize(width: 20, height: -5), "until it is let go")
        desk.pointer.up()
        // Beside the paper too, without Space.
        desk.pointer.down(at: CGPoint(x: 1100, y: 10)); desk.pointer.move(to: CGPoint(x: 1080, y: 15)); desk.pointer.up()
        XCTAssertEqual(desk.pan, .zero)
        XCTAssertEqual(desk.board.points, [])
    }

    func testPointingLightsAThingAndLeavingPutsItOut() async throws {
        let desk = try await Desk()
        desk.pointer.hover(at: CGPoint(x: 250, y: 125))
        try await until { desk.session.pointed != nil }
        XCTAssertEqual(desk.pointer.cursor(over: desk.session, canPan: false), .open)
        desk.pointer.hover(at: CGPoint(x: 1200, y: 125))
        XCTAssertNil(desk.session.pointed)
        XCTAssertEqual(desk.pointer.cursor(over: desk.session, canPan: true), .arrow)
    }

    func testTheCanvasGoneThePullIsTakenBack() async throws {
        let desk = try await Desk()
        try await desk.press(250, 125)
        desk.pointer.move(to: CGPoint(x: 350, y: 125))
        desk.pointer.stop()
        try await until { desk.session.ready }
        XCTAssertEqual(desk.session.moveCount, 0)
    }

    func testTheFrameStandsAroundTheThing() {
        let paper = CGRect(x: 100, y: 50, width: 400, height: 200)
        func rect(_ box: CGRect, _ move: CGSize) -> CGRect { GrabFrame(frame: .init(box: box, move: move, rests: false), paper: paper, light: .blue).rect }
        XCTAssertEqual(rect(CGRect(x: 0.25, y: 0.5, width: 0.5, height: 0.25), CGSize(width: 0.25, height: -0.5)), CGRect(x: 300, y: 50, width: 200, height: 50))
        XCTAssertEqual(rect(CGRect(x: 0.25, y: 0.5, width: 0, height: 0), .zero), CGRect(x: 200, y: 150, width: 6, height: 6))
    }

    #if os(macOS)
    // MARK: On the canvas

    /// A white paper of 2:1 with a red square at (0.25, 0.5) of it.
    private static let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='800' height='400' viewBox='0 0 800 400'><rect width='800' height='400' fill='#ffffff'/><rect x='180' y='180' width='40' height='40' fill='#ff0000'/></svg>"

    private struct Page: View {
        @Bindable var ui: WorkspaceUIState
        let svg: String, renderer: DisplayRenderer, picture: CanvasPicture, grab: GrabCanvas?, caption: String, hidesCaption: Bool
        var body: some View {
            ArtworkCanvas(svg: svg, renderer: renderer, caption: caption, style: .workspace, showsZoomControls: false, aspectRatio: 2,
                          viewport: $ui.canvasViewport, handoffPicture: picture, grab: grab, hidesCaption: hidesCaption)
        }
    }

    @MainActor private final class Stand {
        let ui = WorkspaceUIState(), display = DisplaySettings(), picture = CanvasPicture(), renderer = DisplayRenderer(windows: .cpu)
        let window: NSWindow
        init() {
            window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 700), styleMask: [.borderless], backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
        }
        func show(svg: String = GrabCanvasTests.svg, grab: GrabCanvas?, caption: String = "", hidesCaption: Bool = false) {
            let page = Page(ui: ui, svg: svg, renderer: renderer, picture: picture, grab: grab, caption: caption, hidesCaption: hidesCaption)
            let root = AnyView(page.environment(display).environment(\.displayScale, 1))
            if let host = window.contentView as? NSHostingView<AnyView> { host.rootView = root } else { window.contentView = NSHostingView(rootView: root) }
            window.contentView?.layoutSubtreeIfNeeded()
        }
        var surface: GrabPointerView? { find(in: window.contentView) }
        private func find(in view: NSView?) -> GrabPointerView? {
            guard let view else { return nil }
            return view as? GrabPointerView ?? view.subviews.lazy.compactMap { self.find(in: $0) }.first
        }
        func pixels() throws -> NSBitmapImageRep {
            let view = try XCTUnwrap(window.contentView)
            view.layoutSubtreeIfNeeded()
            let image = try XCTUnwrap(NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 900, pixelsHigh: 700, bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
            view.cacheDisplay(in: view.bounds, to: image)
            return image
        }
        func red() throws -> CGPoint { try middle(0) }
        /// The middle of what is red (0) or green (1) on the screen, from the top left.
        func middle(_ channel: Int) throws -> CGPoint {
            let image = try pixels(), data = try XCTUnwrap(image.bitmapData)
            var sum = CGPoint.zero, count = 0.0
            for y in 0..<700 { for x in 0..<900 {
                let at = y * image.bytesPerRow + x * 4
                if data[at + channel] > 200, data[at + 1 - channel] < 60, data[at + 2] < 60 { sum.x += Double(x) + 0.5; sum.y += Double(y) + 0.5; count += 1 }
            } }
            XCTAssertGreaterThan(count, 0, "the square is in view")
            return CGPoint(x: sum.x / max(1, count), y: sum.y / max(1, count))
        }
        func event(_ type: NSEvent.EventType, _ point: CGPoint) -> NSEvent {
            NSEvent.mouseEvent(with: type, location: NSPoint(x: point.x, y: 700 - point.y), modifierFlags: [], timestamp: 0, windowNumber: window.windowNumber,
                               context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
        }
        func space(_ type: NSEvent.EventType, _ modifiers: NSEvent.ModifierFlags = []) -> NSEvent {
            NSEvent.keyEvent(with: type, location: .zero, modifierFlags: modifiers, timestamp: 0, windowNumber: window.windowNumber, context: nil,
                             characters: " ", charactersIgnoringModifiers: " ", isARepeat: false, keyCode: 49)!
        }
    }

    /// Whatever the zoom, the pan and the caption, the point pressed on the screen is the thing's own on the paper.
    func testThePointPressedIsWhereTheThingIsDrawn() async throws {
        for (scale, offset) in [(1.0, CGSize.zero), (3, CGSize(width: 500, height: 0)), (3, CGSize(width: 400, height: 80)), (0.5, .zero)] {
            for caption in ["", "月と舟\n海の上\n夜"] {
                let stand = Stand(), board = Spots(), session = board.session()
                stand.show(grab: GrabCanvas(session: session, workID: "work"), caption: caption)
                try await until { stand.picture.imageSVG == Self.svg && !stand.picture.loading }
                XCTAssertNil(stand.surface, "not begun")
                stand.ui.canvasViewport.scale = scale; stand.ui.canvasViewport.offset = offset
                session.begin(workID: "work")
                try await until { session.phase == .on && stand.surface != nil }
                try await Task.sleep(for: .milliseconds(50))
                let red = try stand.red(), surface = try XCTUnwrap(stand.surface), name = "\(scale) \(offset) \(caption.count)"
                XCTAssertTrue(stand.window.contentView?.hitTest(NSPoint(x: red.x, y: 700 - red.y)) === surface, name)
                surface.mouseDown(with: stand.event(.leftMouseDown, red))
                try await until { session.dragging }
                let asked = try XCTUnwrap(board.points.last)
                XCTAssertEqual(asked.x, 0.25, accuracy: 0.002, name); XCTAssertEqual(asked.y, 0.5, accuracy: 0.004, name)
                // A tenth of the paper's width, as it is on the screen.
                let width = CanvasInteraction.webFit(area: CGSize(width: 900, height: 700), ratio: 2).box.width * scale
                surface.mouseDragged(with: stand.event(.leftMouseDragged, CGPoint(x: red.x + width / 10, y: red.y)))
                if caption.isEmpty { XCTAssertEqual(session.move.width, 0.1, accuracy: 0.001, name) }
                // The held picture stands as far from the saved one.
                try await Task.sleep(for: .milliseconds(300))
                if caption.isEmpty {
                    let held = try stand.middle(1)
                    XCTAssertEqual(held.x, red.x + width / 10, accuracy: 1, name); XCTAssertEqual(held.y, red.y, accuracy: 1, name)
                }
                let zoom = stand.ui.canvasViewport
                surface.magnify(with: stand.event(.leftMouseDragged, red))
                XCTAssertEqual(stand.ui.canvasViewport, zoom, "the paper stays under a pull")
                surface.mouseUp(with: stand.event(.leftMouseUp, red))
                session.end()
                try await until { stand.surface == nil }
                stand.window.contentView = NSView()
            }
        }
    }

    func testWithoutASessionTheCanvasIsAsItWas() async throws {
        var seen: [Data] = []
        for grab in [nil, GrabCanvas(session: Spots().session(), workID: "work")] {
            let stand = Stand()
            stand.show(grab: grab, caption: "月と舟")
            try await until { stand.picture.imageSVG == Self.svg && !stand.picture.loading }
            stand.ui.canvasViewport.scale = 2
            try await until { stand.picture.window != nil }
            try await Task.sleep(for: .milliseconds(100))
            XCTAssertNil(stand.surface)
            seen.append(try XCTUnwrap(stand.pixels().representation(using: .png, properties: [:])))
            // Another picture starts fitted, on an empty canvas.
            stand.show(svg: Self.svg.replacingOccurrences(of: "ff0000", with: "00ff00"), grab: grab, caption: "月と舟")
            try await until { stand.ui.canvasViewport.scale == 1 }
            XCTAssertNil(stand.picture.image)
            stand.window.contentView = NSView()
        }
        XCTAssertEqual(seen[0], seen[1])
    }

    func testSpaceIsLeftToWhatHasTheKeyboard() async throws {
        let stand = Stand(), session = Spots().session()
        stand.show(grab: GrabCanvas(session: session, workID: "work"))
        try await until { stand.picture.image != nil }
        session.begin(workID: "work")
        try await until { stand.surface != nil }
        let surface = try XCTUnwrap(stand.surface), field = NSTextView(frame: NSRect(x: 0, y: 0, width: 50, height: 20))
        XCTAssertTrue(stand.window.firstResponder === surface, "begun, the keyboard is the canvas's")
        XCTAssertTrue(surface.takes(stand.space(.keyDown))); XCTAssertEqual(surface.pointer?.space, true)
        XCTAssertTrue(surface.takes(stand.space(.keyUp))); XCTAssertEqual(surface.pointer?.space, false)
        XCTAssertFalse(surface.takes(stand.space(.keyDown, .control)), "it changes the input source")
        let page = try XCTUnwrap(stand.window.contentView), both = NSView(frame: page.frame)
        stand.window.contentView = both
        both.addSubview(page); both.addSubview(field)
        stand.window.makeFirstResponder(field)
        XCTAssertFalse(surface.takes(stand.space(.keyDown))); XCTAssertEqual(surface.pointer?.space, false)
        XCTAssertFalse(surface.takes(stand.space(.keyUp)))
        // A press on the canvas takes the keyboard from the field.
        surface.mouseDown(with: stand.event(.leftMouseDown, CGPoint(x: 5, y: 5))); surface.mouseUp(with: stand.event(.leftMouseUp, CGPoint(x: 5, y: 5)))
        XCTAssertTrue(surface.takes(stand.space(.keyDown)))
        session.end()
        try await until { stand.surface == nil }
        stand.window.contentView = NSView()
    }

    /// Kept, the new work's picture comes under the moved one, as large and where it was; then the session is over.
    func testTheKeptPictureComesWithoutAGapAndWithoutAnotherZoom() async throws {
        let stand = Stand(), board = Spots(), session = board.session()
        stand.show(grab: GrabCanvas(session: session, workID: "work"))
        try await until { stand.picture.image != nil && !stand.picture.loading }
        session.begin(workID: "work")
        stand.ui.canvasViewport.scale = 2; stand.ui.canvasViewport.offset = CGSize(width: 30, height: 10)
        try await until { session.ready }
        session.down(at: CGPoint(x: 0.25, y: 0.5), reach: 0.02); session.drag(CGSize(width: 0.1, height: 0)); session.lift()
        try await until { session.canKeep }
        session.keep()
        try await until { session.phase == .saved }
        stand.show(svg: Spots.child, grab: GrabCanvas(session: session, workID: "child"))
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertNotNil(stand.picture.image); XCTAssertTrue(session.isOpen)
        try await until { !session.isOpen }
        XCTAssertEqual(stand.picture.imageSVG, Spots.child)
        XCTAssertEqual(stand.ui.canvasViewport.scale, 2); XCTAssertEqual(stand.ui.canvasViewport.offset, CGSize(width: 30, height: 10))
        stand.window.contentView = NSView()
    }

    func testTheCaptionLeavesItsRoomWithoutTouchingTheZoom() async throws {
        let stand = Stand()
        stand.show(grab: nil, caption: "月と舟")
        try await until { stand.picture.image != nil && !stand.picture.loading }
        stand.ui.canvasViewport.scale = 1.5
        stand.show(grab: nil, caption: "月と舟", hidesCaption: true)
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertEqual(stand.ui.canvasViewport.scale, 1.5)
        XCTAssertEqual(try stand.red().y, 350, accuracy: 1, "in the middle of the whole canvas")
        stand.window.contentView = NSView()
    }
    #endif
}

@MainActor private func until(_ done: () -> Bool, file: StaticString = #filePath, line: UInt = #line) async throws {
    for _ in 0..<3_000 where !done() { try await Task.sleep(for: .milliseconds(2)) }
    XCTAssertTrue(done(), "it never came", file: file, line: line)
}

/// One thing on the left half of the paper, nothing on the right.
@MainActor private final class Spots {
    static let child = "<svg xmlns='http://www.w3.org/2000/svg' width='800' height='400' viewBox='0 0 800 400'><rect width='800' height='400' fill='#eeeeee'/></svg>"
    var points: [CGPoint] = []

    func session() -> GrabSession {
        GrabSession(source: GrabSource(open: { [self] _ in Draft(spots: self) },
                                       save: { _ in SavedWork(id: "child", at: 2, input: "", score: "{}", svg: Self.child) }, describe: { "\($0)" }),
                    painter: .init(draw: { _, at, _, _, show in show(GrabPicture(below: nil, held: Self.image, above: nil, glow: nil, drawnAt: at)) }, prepare: { _, _ in }),
                    outcome: .init(saved: { _ in }, savedAway: { _ in }, lost: { _ in }))
    }
    /// The thing in green, as large as the paper.
    private static let image: CGImage = {
        let context = CGContext(data: nil, width: 800, height: 400, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.setFillColor(CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1))
        context.fill(CGRect(x: 180, y: 180, width: 40, height: 40))
        return context.makeImage()!
    }()

    private struct Draft: GrabDrafting {
        static let piece = GrabPiece(lines: [1], instructions: [0], box: CGRect(x: 0.225, y: 0.45, width: 0.05, height: 0.1), dx: -0.2...0.7, dy: -0.4...0.4)
        static let unit = GrabUnit(id: 1, title: "月", text: "", alone: piece, together: piece)
        let spots: Spots
        var moveCount = 0
        @MainActor func units(at point: CGPoint?, reach: Double?) async throws -> (units: [GrabUnit], picked: Int?) {
            if let point { spots.points.append(point) }
            return ([Self.unit], point.flatMap { $0.x < 0.5 ? 1 : nil })
        }
        func layers(instructions: [Int]) async throws -> GrabLayers { GrabLayers(below: nil, held: "held", above: nil) }
        func shifted(lines: [Int], to destination: GrabDestination) async throws -> (draft: any GrabDrafting, dx: Double, dy: Double) {
            guard case .by(let dx, let dy) = destination else { throw HostError("unknown_place") }
            return (Draft(spots: spots, moveCount: 1), dx, dy)
        }
    }
}
