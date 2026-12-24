import Foundation
#if os(iOS)
import UIKit
import UserNotifications
#endif

@MainActor
enum PhoneDrawingNotice {
    #if os(iOS)
    private static var requested = false
    #endif

    /// Shows a finished work whose notification was pressed. One pressed before the screen is there waits for it.
    static var onOpen: ((String) -> Void)? { didSet { deliver() } }
    private static var pressed: String?

    static func workID(notification identifier: String) -> String? {
        identifier.hasPrefix("drawing-") ? String(identifier.dropFirst("drawing-".count)) : nil
    }

    static func open(notification identifier: String) {
        guard let id = workID(notification: identifier) else { return }
        pressed = id
        deliver()
    }

    private static func deliver() {
        guard let onOpen, let id = pressed else { return }
        pressed = nil
        onOpen(id)
    }

    static var isOutsideApp: Bool {
        #if os(iOS)
        UIApplication.shared.applicationState == .background
        #else
        false
        #endif
    }

    /// Asked once a finished picture is on its page: the system's window would cover the drawing.
    static func requestPermission() {
        #if os(iOS)
        guard !requested else { return }
        requested = true
        Task {
            let center = UNUserNotificationCenter.current()
            guard await center.notificationSettings().authorizationStatus == .notDetermined else { return }
            _ = try? await center.requestAuthorization(options: [.alert])
        }
        #endif
    }

    static func announce(_ id: String, display: DisplaySettings) {
        #if os(iOS)
        if isOutsideApp {
            let content = UNMutableNotificationContent()
            content.title = display.localized("描き上がりました")
            Task {
                try? await UNUserNotificationCenter.current().add(
                    UNNotificationRequest(identifier: "drawing-" + id, content: content, trigger: nil))
            }
        } else {
            finishPicture()
        }
        #endif
    }

    static func finishPicture() {
        #if os(iOS)
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        #endif
    }
}
