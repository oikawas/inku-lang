#if os(macOS)
import AppKit
import SwiftUI

/// The mouse over the canvas while things are moved. The wheel goes on to the canvas below.
struct GrabPointerSurface: NSViewRepresentable {
    let pointer: GrabPointer
    let cursor: GrabPointer.Cursor
    /// Nothing was taken yet, so the session has just begun: the keyboard leaves the field it was in, as it does when a page's button is pressed.
    let takesKeys: Bool
    let onPinch: (CGFloat) -> Void

    func makeNSView(context: Context) -> GrabPointerView {
        let view = GrabPointerView()
        view.takesKeys = takesKeys
        return view
    }

    func updateNSView(_ view: GrabPointerView, context: Context) {
        view.pointer = pointer
        view.onPinch = onPinch
        view.cursor = switch cursor {
        case .arrow: .arrow
        case .open: .openHand
        case .closed: .closedHand
        }
    }

    static func dismantleNSView(_ view: GrabPointerView, coordinator: ()) { view.leave() }
}

@MainActor final class GrabPointerView: NSView {
    var pointer: GrabPointer?
    var onPinch: ((CGFloat) -> Void)?
    var takesKeys = false
    var cursor = NSCursor.arrow {
        didSet {
            guard cursor !== oldValue else { return }
            window?.invalidateCursorRects(for: self)
            // While a button is down the window asks for no cursor.
            if inside { cursor.set() }
        }
    }
    /// The pointer was last seen on the canvas itself, not on a control over it.
    private var inside = false
    private var keys: Any?
    private var resigned: (any NSObjectProtocol)?

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override var focusRingType: NSFocusRingType { get { .none } set {} }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        forgetWindow()
        guard let window else { return }
        if takesKeys { window.makeFirstResponder(self) }
        takesKeys = false
        keys = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp]) { [weak self] event in
            guard let self, self.takes(event) else { return event }
            return nil
        }
        resigned = NotificationCenter.default.addObserver(forName: NSWindow.didResignKeyNotification, object: window, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.pointer?.space = false }
        }
    }

    func leave() {
        pointer?.stop()
        pointer = nil
        if inside, cursor !== NSCursor.arrow { NSCursor.arrow.set() }
        inside = false
        forgetWindow()
    }

    private func forgetWindow() {
        if let keys { NSEvent.removeMonitor(keys) }
        if let resigned { NotificationCenter.default.removeObserver(resigned) }
        keys = nil; resigned = nil
    }

    // MARK: Space

    /// Space is the canvas's only while nothing else has the keyboard: a field, a list and a focused button keep theirs.
    func takes(_ event: NSEvent) -> Bool {
        guard event.keyCode == 49, let pointer else { return false }
        if event.type == .keyUp {
            defer { pointer.space = false }
            return pointer.space
        }
        guard let window, event.window === window, event.modifierFlags.isDisjoint(with: [.command, .control, .option]),
              window.firstResponder == nil || window.firstResponder === window || window.firstResponder === self else { return false }
        pointer.space = true
        return true
    }

    // MARK: The mouse

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self))
    }

    override func resetCursorRects() { addCursorRect(visibleRect, cursor: cursor) }

    private func point(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }

    override func mouseMoved(with event: NSEvent) {
        // The controls over the canvas are not the canvas.
        inside = window?.contentView.map { $0.hitTest($0.superview?.convert(event.locationInWindow, from: nil) ?? event.locationInWindow) === self } ?? false
        pointer?.hover(at: inside ? point(event) : nil)
    }
    override func mouseEntered(with event: NSEvent) { mouseMoved(with: event) }
    override func mouseExited(with event: NSEvent) {
        inside = false
        pointer?.hover(at: nil)
    }

    override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        inside = true
        pointer?.down(at: point(event))
    }
    override func mouseDragged(with event: NSEvent) { pointer?.move(to: point(event)) }
    override func mouseUp(with event: NSEvent) { pointer?.up() }

    // MARK: Zoom

    // The paper stays as it is under a pull.
    override func scrollWheel(with event: NSEvent) { if pointer?.isPressed != true { super.scrollWheel(with: event) } }
    override func magnify(with event: NSEvent) { if pointer?.isPressed != true { onPinch?(1 + event.magnification) } }
}
#endif
