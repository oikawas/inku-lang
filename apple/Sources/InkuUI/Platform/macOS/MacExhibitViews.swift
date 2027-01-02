#if os(macOS)
import AppKit
import SwiftUI
import WebKit

@MainActor
enum ExhibitPlatform {
    static func configure(_ configuration: WKWebViewConfiguration) {}

    static func webView(_ configuration: WKWebViewConfiguration, onEscape: @escaping @MainActor () -> Void) -> WKWebView {
        WKWebView(frame: .zero, configuration: configuration)
    }

    static func prepare(_ webView: WKWebView) { webView.setValue(false, forKey: "drawsBackground") }

    static func focus(_ webView: WKWebView) { webView.window?.makeFirstResponder(webView) }

    /// Where the keyboard is now, to give it back when the exhibition leaves.
    static func keepFocus() -> () -> Void {
        guard let window = NSApp.keyWindow ?? NSApp.mainWindow else { return {} }
        var responder = window.firstResponder
        // A field being written in answers through the window's shared editor.
        if let editor = responder as? NSTextView, editor.isFieldEditor, let field = editor.delegate as? NSView { responder = field }
        return { [weak window, weak responder] in
            // After the window's views take input again.
            DispatchQueue.main.async {
                let view = responder as? NSView
                window?.makeFirstResponder(view?.window === window ? view : nil)
            }
        }
    }
}

struct ExhibitSurface: NSViewRepresentable {
    let host: ExhibitWebHost

    func makeNSView(context: Context) -> WKWebView { host.webView }
    func updateNSView(_ view: WKWebView, context: Context) {}
}

struct ExhibitChrome: ViewModifier {
    let active: Bool
    let onUnplug: @MainActor () -> Void
    func body(content: Content) -> some View { content }
}
#endif
