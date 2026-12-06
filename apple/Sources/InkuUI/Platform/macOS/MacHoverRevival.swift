#if os(macOS)
import AppKit

/// macOS 27.2.1 stops delivering `.onHover` and `.onContinuousHover` to SwiftUI for the rest of the launch once a
/// text field has been edited (a SwiftUI bug that reproduces without Inku; AppKit tracking areas keep working).
/// Deactivating the app and activating it again in the next run loop makes SwiftUI rebuild its pointer tracking, with no
/// visible change. The deactivation can leave the app active with `NSApp.keyWindow` still naming the window while the
/// window itself reports `isKeyWindow == false`; `makeKeyAndOrderFront` then does nothing, because AppKit thinks the
/// window is already key. The key is therefore moved to an invisible off-screen panel for one run loop and back, which
/// makes AppKit resign and grant key for real.
/// Typing stops the hover again, so this runs once after each start or end of text editing and once 0.4 seconds after
/// the last change of the text. It is skipped while a menu is tracked, a sheet is attached, the input method has marked
/// text (the change that commits the text runs it), or the app or its key window is not in front. A request that
/// arrives during a revival runs once after the revival ends.
@MainActor
public enum MacHoverRevival {
    /// True from the deactivation until the window notifications it causes have been delivered. Observers of the
    /// app becoming inactive or a window losing key must ignore those notifications while this is set.
    private(set) static var isReviving = false
    /// An invisible, borderless panel off every screen that can take the key for one run loop.
    private final class KeyPanel: NSPanel {
        override var canBecomeKey: Bool { true }
        override var canBecomeMain: Bool { false }
    }
    private static var keyPanel: KeyPanel?
    private static func makeKeyPanel() -> KeyPanel {
        if let keyPanel { return keyPanel }
        let panel = KeyPanel(contentRect: NSRect(x: -30_000, y: -30_000, width: 10, height: 10),
                             styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.alphaValue = 0
        panel.hasShadow = false
        panel.ignoresMouseEvents = true
        panel.isReleasedWhenClosed = false
        panel.isExcludedFromWindowsMenu = true
        panel.collectionBehavior = [.transient, .ignoresCycle, .fullScreenAuxiliary, .moveToActiveSpace]
        keyPanel = panel
        return panel
    }

    /// Moves the key to the off-screen panel and, in the next run loop, back to the window, so that AppKit's record of
    /// the key window and the window's own key state agree again. Tries twice; `done` runs after the last attempt.
    private static func cycleKey(_ window: NSWindow, attempt: Int, done: @escaping @MainActor () -> Void) {
        if window.isKeyWindow {
            done(); return
        }
        guard NSApp.isActive, window.isVisible, window.attachedSheet == nil, !menuTracking else {
            done(); return
        }
        let panel = makeKeyPanel()
        panel.makeKeyAndOrderFront(nil)
        DispatchQueue.main.async {
            window.makeKeyAndOrderFront(nil)
            panel.orderOut(nil)
            if !window.isKeyWindow && attempt < 2 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { cycleKey(window, attempt: attempt + 1, done: done) }
            } else {
                done()
            }
        }
    }
    private static var installed = false
    private static var pending = false
    /// The revival waiting for the text to stop changing; each change restarts the wait.
    private static var changeWork: DispatchWorkItem?
    private static let changeQuiet: TimeInterval = 0.4
    /// Set when a request arrives during a revival; one more revival runs when it ends.
    private static var rerunRequested = false
    private static var menuTracking = false
    private static var observers: [NSObjectProtocol] = []

    public static func install() {
        guard !installed else { return }
        installed = true
        let center = NotificationCenter.default
        let names: [(Notification.Name, isChange: Bool)] = [
            (NSControl.textDidBeginEditingNotification, false), (NSText.didBeginEditingNotification, false),
            (NSControl.textDidEndEditingNotification, false), (NSText.didEndEditingNotification, false),
            (NSControl.textDidChangeNotification, true), (NSText.didChangeNotification, true),
        ]
        for (name, isChange) in names {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated {
                    if isChange {
                        scheduleAfterChange()
                    } else {
                        schedule(afterChange: false)
                    }
                }
            })
        }
        observers.append(center.addObserver(forName: NSMenu.didBeginTrackingNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { menuTracking = true }
        })
        observers.append(center.addObserver(forName: NSMenu.didEndTrackingNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { menuTracking = false }
        })
    }

    /// Waits until the text has not changed for `changeQuiet`, so that typing runs one revival, not one per key.
    private static func scheduleAfterChange() {
        changeWork?.cancel()
        let work = DispatchWorkItem {
            MainActor.assumeIsolated {
                changeWork = nil
                schedule(afterChange: true)
            }
        }
        changeWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + changeQuiet, execute: work)
    }

    /// Coalesces notifications that arrive close together into one revival in the next run loop. A request during a
    /// revival is remembered and runs once when the revival ends.
    private static func schedule(afterChange: Bool) {
        if isReviving {
            rerunRequested = true
            return
        }
        if pending { return }
        pending = true
        DispatchQueue.main.async {
            pending = false
            revive(afterChange: afterChange)
        }
    }

    /// Ends a revival and runs the one requested meanwhile, if any.
    private static func finishRevival() {
        isReviving = false
        guard rerunRequested else { return }
        rerunRequested = false
        schedule(afterChange: false)
    }

    private static func canRevive() -> Bool {
        guard NSApp.isActive, !menuTracking, let window = NSApp.keyWindow, window.attachedSheet == nil else { return false }
        if let client = window.firstResponder as? NSTextInputClient, client.hasMarkedText() { return false }
        return true
    }

    private static func revive(afterChange: Bool) {
        // A begin or end of editing covers a change that is still waiting.
        if !afterChange, let work = changeWork {
            work.cancel()
            changeWork = nil
        }
        guard canRevive(), let window = NSApp.keyWindow else { return }
        isReviving = true
        NSApp.deactivate()
        DispatchQueue.main.async {
            NSApp.activate()
            // Let the activation settle for one run loop, then repair the key state if the switch left it split.
            DispatchQueue.main.async {
                cycleKey(window, attempt: 1) {
                    // Notifications posted by the switch are queued on the main queue; hold the flag until they have run.
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
                        finishRevival()
                    }
                }
            }
        }
    }
}
#endif
