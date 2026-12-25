#if os(macOS)
import AppKit
import SwiftUI

/// The left and right arrows of a refinement window while an option is compared, wherever its focus is, as Web's
/// window listener. The key stops here, at the ends too. A field being written in and another window keep theirs.
struct MacRefinementArrows: NSViewRepresentable {
    let step: (Int) -> Void

    func makeNSView(context: Context) -> Watcher { Watcher() }
    func updateNSView(_ view: Watcher, context: Context) { view.step = step }
    static func dismantleNSView(_ view: Watcher, coordinator: ()) { view.stop() }

    final class Watcher: NSView {
        var step: ((Int) -> Void)?
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                guard let self, let by = self.direction(of: event) else { return event }
                self.step?(by)
                return nil
            }
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }

        private func direction(of event: NSEvent) -> Int? {
            guard event.keyCode == 123 || event.keyCode == 124, let window, event.window === window,
                  event.modifierFlags.isDisjoint(with: [.option, .control, .command]) else { return nil }
            // A segmented choice, a menu button and a field keep their own arrows; an ordinary button has none.
            if window.firstResponder is NSText { return nil }
            if let control = window.firstResponder as? NSControl, !(control is NSButton) || control is NSPopUpButton { return nil }
            return event.keyCode == 123 ? -1 : 1
        }
    }
}
#endif
