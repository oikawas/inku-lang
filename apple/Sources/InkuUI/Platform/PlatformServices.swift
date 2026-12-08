import Combine
import Foundation
import InkuHost
import SwiftUI
#if os(macOS)
import AppKit
#elseif os(iOS)
import UIKit
#endif

/// A presentation that UIKit accepted stays pending until the activity completes.
@MainActor
final class ShareSheetCompletion {
    private var reply: ((Bool) -> Void)?

    init(_ reply: @escaping (Bool) -> Void) { self.reply = reply }

    func presentationReturned(attached: Bool) {
        if !attached { finish(false) }
    }

    func finish(_ completed: Bool) {
        let callback = reply
        reply = nil
        callback?(completed)
    }
}

@MainActor
enum InkuPhoneShare {
    static func presentPNG(_ data: Data, named name: String) async throws -> Bool {
        #if os(iOS)
        let url = try NativeFilePanels.shareCard(named: name)
        try data.write(to: url, options: .atomic)
        return await InkuShareSheet.present([url], pngCard: true)
        #else
        return false
        #endif
    }
}

@MainActor
enum InkuPasteboard {
    @discardableResult
    static func copy(text: String, includingIOS: Bool = true) -> Bool {
        #if os(macOS)
        NSPasteboard.general.clearContents()
        return NSPasteboard.general.setString(text, forType: .string)
        #elseif os(iOS)
        guard includingIOS else { return false }
        UIPasteboard.general.string = text
        return true
        #else
        return false
        #endif
    }

    static var supportsImages: Bool {
        #if os(macOS) || os(iOS)
        true
        #else
        false
        #endif
    }

    /// `data` is the PNG the clipboard export made.
    static func copy(image data: Data) throws {
        #if os(macOS)
        guard NSImage(data: data) != nil else { throw HostError("clipboard_image_unavailable") }
        NSPasteboard.general.clearContents()
        // Write raw PNG bytes directly so ancillary watermark (iTXt/tEXt) and EXIF chunks survive clipboard copy.
        guard NSPasteboard.general.setData(data, forType: .png) else { throw HostError("clipboard_write_failed") }
        #elseif os(iOS)
        guard UIImage(data: data) != nil else { throw HostError("clipboard_image_unavailable") }
        UIPasteboard.general.setData(data, forPasteboardType: "public.png")
        #endif
    }
}

/// The application's own events.
@MainActor
enum InkuApplication {
    /// The app is about to quit (iOS: no such event yet; it is decided with the iOS app's life cycle).
    static var willTerminate: AnyPublisher<Notification, Never> {
        #if os(macOS)
        NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification).eraseToAnyPublisher()
        #else
        Empty().eraseToAnyPublisher()
        #endif
    }
}

/// Text widths a layout sizes itself by, with the platform's own font.
enum InkuTextMetrics {
    /// One digit of the monospaced-digit system font, for a field `n` digits wide (Web `ch`).
    static func monospacedDigitWidth(size: CGFloat) -> CGFloat {
        #if os(macOS)
        ("0" as NSString).size(withAttributes: [.font: NSFont.monospacedDigitSystemFont(ofSize: size, weight: .regular)]).width
        #else
        ("0" as NSString).size(withAttributes: [.font: UIFont.monospacedDigitSystemFont(ofSize: size, weight: .regular)]).width
        #endif
    }
}

/// The default export folder the settings remember as a bookmark (security-scoped on macOS).
enum InkuFolderBookmark {
    /// iOS has no security-scoped bookmark option: a bookmark made while the chosen folder is open carries the access.
    static func make(_ url: URL) throws -> Data {
        #if os(macOS)
        try url.bookmarkData(options: .withSecurityScope, includingResourceValuesForKeys: nil, relativeTo: nil)
        #else
        try InkuSecurityScope.access(url) { try url.bookmarkData(options: [], includingResourceValuesForKeys: nil, relativeTo: nil) }
        #endif
    }

    static func resolve(_ bookmark: Data) throws -> (url: URL, stale: Bool) {
        var stale = false
        #if os(macOS)
        let url = try URL(resolvingBookmarkData: bookmark, options: .withSecurityScope, relativeTo: nil, bookmarkDataIsStale: &stale)
        #else
        let url = try URL(resolvingBookmarkData: bookmark, options: [], relativeTo: nil, bookmarkDataIsStale: &stale)
        #endif
        return (url, stale)
    }
}

/// Finder's "show in folder"; iOS has no file viewer to open.
@MainActor
enum InkuFileViewer {
    static var available: Bool {
        #if os(macOS)
        true
        #else
        false
        #endif
    }

    static func reveal(_ urls: [URL]) {
        #if os(macOS)
        NSWorkspace.shared.activateFileViewerSelecting(urls)
        #endif
    }
}

/// The data folder's name under Application Support (`InkuDatabase.applicationSupportURL`), one per application.
enum InkuPlatform {
    #if os(macOS)
    static let hostIdentifier = "app.inku.macos"
    #else
    static let hostIdentifier = "app.inku.ios"
    #endif

    /// Automatic backups kept by default: the Web's 4 on macOS; 1 on iOS, where storage is scarce (author, 2026-11-08).
    #if os(macOS)
    static let defaultBackupGenerations = 4
    #else
    static let defaultBackupGenerations = 1
    #endif

    /// The Sign in with ChatGPT page's introduction, naming where saved works stay.
    #if os(macOS)
    static let chatGPTPlanIntro = "本人のChatGPTプランで描画できます。APIキー接続とは別に、使うアカウントを接続します。描画に使うモデルはモデル設定で選びます。保存作品はこのMacの同じライブラリに残ります。"
    #else
    static let chatGPTPlanIntro = "本人のChatGPTプランで描画できます。APIキー接続とは別に、使うアカウントを接続します。描画に使うモデルはモデル設定で選びます。保存作品はこの端末の同じライブラリに残ります。"
    #endif

    /// The settings page of this system's own extras (appearance, local records), named after the system.
    #if os(macOS)
    static let nativeSettingsTitle = (ja: "macOS補助", en: "Additional macOS settings")
    #else
    static let nativeSettingsTitle = (ja: "iOS補助", en: "Additional iOS settings")
    #endif

    /// The preview's hint for opening the work with a finger; nil keeps the Web's double-click hint.
    #if os(macOS)
    static let touchOpenHint: String? = nil
    #else
    static let touchOpenHint: String? = "ダブルタップで作品を開く"
    #endif
}

/// The system alert sound where a save or a viewer file fails.
@MainActor
enum InkuFeedback {
    static func beep() {
        #if os(macOS)
        NSSound.beep()
        #endif
    }
}

/// Web color tokens mapped onto each system palette with the existing native colors.
enum InkuColor {
    #if os(macOS)
    static let bg = Color(nsColor: .windowBackgroundColor)
    static let panel = Color(nsColor: .controlBackgroundColor)
    static let libraryBackground = Color(nsColor: .windowBackgroundColor)
    #else
    static let bg = Color(uiColor: .systemGroupedBackground)
    static let panel = Color(uiColor: .secondarySystemGroupedBackground)
    static let libraryBackground = Color(uiColor: .secondarySystemBackground)
    #endif
    static let bg2 = Color.primary.opacity(0.045)
    static let border = Color.primary.opacity(0.12)
    static let border2 = Color.primary.opacity(0.2)
    static let floating = panel.opacity(0.92)

    /// Web `InkuIcon` `.dim` and `StatusLineIcon`: `color-mix(in srgb, var(--fg2) 50%, var(--fg3))`, halfway between
    /// the secondary and the tertiary label colours (Swift's fg2 and fg3), worked out again for each appearance. The
    /// Web mixes them, its note says, because fg3 alone is 2.65:1 in the light theme and a figure needs 3:1. Swift's
    /// halfway falls short of that in the light appearances (macOS black at 0.378: 2.66:1 on white; iOS (60, 60, 67)
    /// at 0.45: 2.33:1 on the grouped background), so there the colour is darkened to the least that keeps 3:1:
    /// macOS black at 0.44 (3.24:1 on white), iOS at 0.58 (3.14:1 on (242, 242, 247), 3.27:1 on white). The dark
    /// appearances keep the halfway (macOS white at 0.398: 3.75:1 on (30, 30, 30); iOS 0.45: 3.89:1 on black).
    /// Measured 2026-12-07.
    #if os(macOS)
    static let iconDim = Color(nsColor: NSColor(name: nil) { appearance in
        var mixed = NSColor.secondaryLabelColor
        appearance.performAsCurrentDrawingAppearance {
            mixed = halfway(NSColor.secondaryLabelColor, NSColor.tertiaryLabelColor)
        }
        guard appearance.bestMatch(from: [.aqua, .darkAqua]) != .darkAqua else { return mixed }
        return mixed.withAlphaComponent(max(mixed.alphaComponent, 0.44))
    })

    private static func halfway(_ a: NSColor, _ b: NSColor) -> NSColor {
        guard let a = a.usingColorSpace(.sRGB), let b = b.usingColorSpace(.sRGB) else { return a }
        return NSColor(srgbRed: (a.redComponent + b.redComponent) / 2, green: (a.greenComponent + b.greenComponent) / 2,
                       blue: (a.blueComponent + b.blueComponent) / 2, alpha: (a.alphaComponent + b.alphaComponent) / 2)
    }
    #else
    static let iconDim = Color(uiColor: UIColor { traits in
        let a = UIColor.secondaryLabel.resolvedColor(with: traits), b = UIColor.tertiaryLabel.resolvedColor(with: traits)
        var (ar, ag, ab, aa): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        var (br, bg, bb, ba): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        guard a.getRed(&ar, green: &ag, blue: &ab, alpha: &aa), b.getRed(&br, green: &bg, blue: &bb, alpha: &ba) else { return a }
        let alpha = traits.userInterfaceStyle == .dark ? (aa + ba) / 2 : max((aa + ba) / 2, 0.58)
        return UIColor(red: (ar + br) / 2, green: (ag + bg) / 2, blue: (ab + bb) / 2, alpha: alpha)
    })
    #endif
}

/// A weak reference keeps full-screen ownership tied to the same window as before.
@MainActor
final class InkuWindow {
    #if os(macOS)
    private weak var window: NSWindow?
    private init(_ window: NSWindow) { self.window = window }
    #endif

    static var key: InkuWindow? {
        #if os(macOS)
        NSApp.keyWindow.map(InkuWindow.init)
        #else
        nil
        #endif
    }

    var isFullScreen: Bool {
        #if os(macOS)
        window?.styleMask.contains(.fullScreen) == true
        #else
        false
        #endif
    }

    func toggleFullScreen() {
        #if os(macOS)
        window?.toggleFullScreen(nil)
        #endif
    }

    func matches(_ notification: Notification) -> Bool {
        #if os(macOS)
        (notification.object as? NSWindow) === window
        #else
        false
        #endif
    }

    static var didExitFullScreen: AnyPublisher<Notification, Never> {
        #if os(macOS)
        NotificationCenter.default.publisher(for: NSWindow.didExitFullScreenNotification).eraseToAnyPublisher()
        #else
        Empty().eraseToAnyPublisher()
        #endif
    }

    static func removeFocus() {
        #if os(macOS)
        NSApp.keyWindow?.makeFirstResponder(nil)
        #endif
    }
}
