#if os(macOS)
import AppKit
import SwiftUI

/// Asks before the app ends with unsaved writing. ⌘Q comes from the menu (`InkuQuitCommands`); the Dock, a log out and a
/// restart send the quit event. Both are answered here before AppKit hears of them: once `terminate` runs, SwiftUI
/// closes an open sheet, and its text with it, or refuses without a word. The question is an alert of its own, so it
/// needs no window and stands over a sheet, and it is answered on the spot: nothing is left waiting for a reply.
@MainActor
public final class MacAppDelegate: NSObject, NSApplicationDelegate {
    public var model: AppModel?
    var ask: @MainActor (InkuConfirmation) -> InkuConfirmation.Answer = MacEndingAlert.ask

    public func applicationDidFinishLaunching(_ notification: Notification) {
        NSAppleEventManager.shared().setEventHandler(self, andSelector: #selector(quitEvent(_:reply:)),
                                                     forEventClass: AEEventClass(kCoreEventClass), andEventID: AEEventID(kAEQuitApplication))
    }

    @objc private func quitEvent(_ event: NSAppleEventDescriptor, reply: NSAppleEventDescriptor) {
        guard !requestEnd() else { return }
        // What the system reads as "the app called the log out off".
        if reply.descriptorType != typeNull {
            reply.setParam(NSAppleEventDescriptor(int32: Int32(userCanceledErr)), forKeyword: AEKeyword(keyErrorNumber))
        }
    }

    /// The author or the system wants the app to end: false when it goes on.
    @discardableResult func requestEnd() -> Bool {
        guard let model else { NSApp.terminate(nil); return true }
        let held = NSApp.windows.filter { $0.attachedSheet?.preventsApplicationTerminationWhenModal == true }
        guard held.allSatisfy({ !$0.isSheet }), held.isEmpty || !model.ending.sheets.isEmpty else {
            NSSound.beep()
            return false
        }
        guard mayEnd(model) else { return false }
        model.ending.letGoNow()
        for window in held { window.attachedSheet?.preventsApplicationTerminationWhenModal = false }
        // The main window's dialog must have seen that everything was let go, or it asks again.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
            NSApp.terminate(nil)
            model.ending.goesOn()
        }
        return true
    }

    /// An end that did not come through `requestEnd`.
    public func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        model.map(mayEnd) ?? true ? .terminateNow : .terminateCancel
    }

    private func mayEnd(_ model: AppModel) -> Bool {
        model.ending.mayEnd(asking: {
            InkuEditorComposition.commitAll()
            return model.endingQuestion()
        }, ask)
    }
}

/// "Quit" asks before AppKit starts to end the app.
@MainActor public struct InkuQuitCommands: Commands {
    private let display: DisplaySettings
    private let delegate: MacAppDelegate

    public init(display: DisplaySettings, delegate: MacAppDelegate) { self.display = display; self.delegate = delegate }

    public var body: some Commands {
        CommandGroup(replacing: .appTermination) {
            Button(display.label("Inkuを終了", "Quit Inku")) { delegate.requestEnd() }.keyboardShortcut("q", modifiers: .command)
        }
    }
}

@MainActor enum MacEndingAlert {
    static func ask(_ question: InkuConfirmation) -> InkuConfirmation.Answer {
        NSApp.activate()
        let alert = make(question)
        // The app's own light or dark, which can be other than the system's.
        alert.window.appearance = NSApp.windows.first { $0.isVisible && $0.canBecomeMain && $0 !== alert.window }?.effectiveAppearance
        // Return and Escape both stay; a button has one key, and this one's is Return.
        let monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard event.keyCode == 53, event.window === alert.window else { return event }
            alert.buttons[0].performClick(nil)
            return nil
        }
        defer { if let monitor { NSEvent.removeMonitor(monitor) } }
        return alert.runModal() == .alertSecondButtonReturn ? .run : .stay
    }

    static func make(_ question: InkuConfirmation) -> NSAlert {
        let alert = NSAlert()
        alert.messageText = question.heading
        alert.informativeText = question.message
        alert.addButton(withTitle: question.stayLabel ?? "").keyEquivalent = "\r"
        let run = alert.addButton(withTitle: question.runLabel)
        run.hasDestructiveAction = question.destructive
        run.keyEquivalent = ""
        return alert
    }
}

/// The main window's close button. A window under a sheet cannot be closed.
private struct MacMainWindowEnding: ViewModifier {
    let model: AppModel
    @Environment(\.openWindow) private var openWindow

    func body(content: Content) -> some View {
        let question = model.ending.letGo ? nil : model.endingQuestion()
        content
            .dismissalConfirmationDialog(Text(verbatim: question?.heading ?? ""), shouldPresent: question != nil) {
                // In the order of the app's other questions; Return stays, as Escape does.
                Button(question?.stayLabel ?? "", role: .cancel) {}.keyboardShortcut(.defaultAction)
                Button(question?.runLabel ?? "", role: .destructive) { model.ending.letGoNow() }
            } message: { Text(verbatim: question?.message ?? "") }
            .onAppear { [openWindow] in model.ending.mainWindowOpened { openWindow(id: "main") } }
            // Closing the main window does not end an app that has a second one; the button said it ends.
            .onDisappear { if model.ending.mainWindowClosed() { Task { NSApp.terminate(nil) } } }
    }
}

extension View {
    /// The main window asks before it closes on unsaved writing.
    public func inkuMainWindowEnding(model: AppModel) -> some View { modifier(MacMainWindowEnding(model: model)) }
}
#endif
