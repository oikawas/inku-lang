#if os(macOS)
import AppKit
import SwiftUI

/// Escape in an alert whose way back is the default button: macOS gives a button one key, and that one is Return.
/// The monitor stands only while the question does, and takes Escape only from a sheet.
struct MacConfirmationEscape: ViewModifier {
    let isActive: Bool
    let stay: () -> Void
    @State private var monitor: Any?

    func body(content: Content) -> some View {
        content
            .onChange(of: isActive, initial: true) { _, active in watch(active) }
            .onDisappear { watch(false) }
    }

    private func watch(_ active: Bool) {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = active ? NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard event.keyCode == 53, event.window?.isSheet == true else { return event }
            stay()
            return nil
        } : nil
    }
}
#endif
