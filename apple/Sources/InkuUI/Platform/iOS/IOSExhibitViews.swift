#if os(iOS)
import AVFoundation
import SwiftUI
import UIKit
import WebKit

@MainActor
enum ExhibitPlatform {
    static func configure(_ configuration: WKWebViewConfiguration) { configuration.allowsInlineMediaPlayback = true }

    static func webView(_ configuration: WKWebViewConfiguration, onEscape: @escaping @MainActor () -> Void) -> WKWebView {
        ExhibitPageView(configuration: configuration, onEscape: onEscape)
    }

    static func prepare(_ webView: WKWebView) {
        webView.isOpaque = false
        webView.backgroundColor = .clear
        webView.scrollView.backgroundColor = .clear
        webView.scrollView.bounces = false
        webView.scrollView.contentInsetAdjustmentBehavior = .never
    }

    static func focus(_ webView: WKWebView) {}

    /// Closes the on-screen keyboard; nothing else holds a place to come back to.
    static func keepFocus() -> () -> Void {
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        return {}
    }
}

/// VoiceOver's two-finger Z from inside the page climbs to the web view.
private final class ExhibitPageView: WKWebView {
    private let onEscape: @MainActor () -> Void

    init(configuration: WKWebViewConfiguration, onEscape: @escaping @MainActor () -> Void) {
        self.onEscape = onEscape
        super.init(frame: .zero, configuration: configuration)
    }

    required init?(coder: NSCoder) { fatalError("not from a nib") }

    override func accessibilityPerformEscape() -> Bool {
        onEscape()
        return true
    }
}

struct ExhibitSurface: UIViewRepresentable {
    let host: ExhibitWebHost

    func makeUIView(context: Context) -> WKWebView { host.webView }
    func updateUIView(_ view: WKWebView, context: Context) {}
}

/// The room is the picture's: no status bar or home indicator over it. Headphones taken out are heard of here.
struct ExhibitChrome: ViewModifier {
    let active: Bool
    let onUnplug: @MainActor () -> Void

    func body(content: Content) -> some View {
        content.statusBarHidden(active).persistentSystemOverlays(active ? .hidden : .automatic)
            .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.routeChangeNotification,
                                                            object: AVAudioSession.sharedInstance())
                .receive(on: DispatchQueue.main)) { note in
                let reason = (note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt)
                    .flatMap(AVAudioSession.RouteChangeReason.init(rawValue:))
                if reason == .oldDeviceUnavailable { onUnplug() }
            }
    }
}
#endif
