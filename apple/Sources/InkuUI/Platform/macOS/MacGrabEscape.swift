#if os(macOS)
import AppKit
import SwiftUI

/// Takes Escape in this window while things are moved. The mouse over the canvas may have the keyboard, or nothing.
struct MacGrabEscape: NSViewRepresentable {
    let action: () -> Void

    func makeNSView(context: Context) -> MacGrabEscapeView { MacGrabEscapeView() }
    func updateNSView(_ view: MacGrabEscapeView, context: Context) { view.action = action }
    static func dismantleNSView(_ view: MacGrabEscapeView, coordinator: ()) { view.stop() }
}

@MainActor final class MacGrabEscapeView: NSView {
    var action: (() -> Void)?
    private var monitor: Any?

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        stop()
        guard window != nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self, self.takes(event) else { return event }
            self.action?()
            return nil
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
    }

    /// Not an Escape for something nearer: a sheet or a popover, a field, a word still being composed.
    func takes(_ event: NSEvent) -> Bool {
        guard event.keyCode == 53, let window, event.window === window, window.attachedSheet == nil,
              event.modifierFlags.isDisjoint(with: [.command, .control, .option, .shift]) else { return false }
        // A popover can have the keyboard; a tooltip's panel cannot.
        if window.childWindows?.contains(where: { $0.isVisible && $0.canBecomeKey }) == true { return false }
        return (window.firstResponder as? NSTextView)?.isEditable != true
    }
}
#endif
