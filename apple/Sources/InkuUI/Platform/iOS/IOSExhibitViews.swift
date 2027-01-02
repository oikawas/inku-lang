#if os(iOS)
import SwiftUI
import UIKit
import WebKit

@MainActor
enum ExhibitPlatform {
    static func configure(_ configuration: WKWebViewConfiguration) { configuration.allowsInlineMediaPlayback = true }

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

struct ExhibitSurface: UIViewRepresentable {
    let host: ExhibitWebHost

    func makeUIView(context: Context) -> WKWebView { host.webView }
    func updateUIView(_ view: WKWebView, context: Context) {}
}

/// The room is the picture's: no status bar or home indicator over it.
struct ExhibitChrome: ViewModifier {
    let active: Bool
    func body(content: Content) -> some View {
        content.statusBarHidden(active).persistentSystemOverlays(active ? .hidden : .automatic)
    }
}
#endif
