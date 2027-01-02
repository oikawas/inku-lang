import Foundation
import SwiftUI
import WebKit

/// Serves the bundled exhibition under `inku-exhibit://page/`, read-only, with its content security policy. Nothing
/// else is reachable: no path outside the folder and no network.
final class ExhibitSchemeHandler: NSObject, WKURLSchemeHandler {
    private let root: URL

    init(root: URL) { self.root = root }

    func webView(_ webView: WKWebView, start urlSchemeTask: any WKURLSchemeTask) {
        guard let url = urlSchemeTask.request.url else { return urlSchemeTask.didFailWithError(URLError(.badURL)) }
        let found = resource(for: url)
        let response = HTTPURLResponse(url: url, statusCode: found == nil ? 404 : 200, httpVersion: "HTTP/1.1",
                                       headerFields: ["Content-Type": found?.type ?? "text/plain; charset=utf-8",
                                                      "Content-Length": String(found?.data.count ?? 0),
                                                      "Content-Security-Policy": ExhibitInstallation.contentSecurityPolicy,
                                                      "Cache-Control": "no-store"])!
        urlSchemeTask.didReceive(response)
        if let found { urlSchemeTask.didReceive(found.data) }
        urlSchemeTask.didFinish()
    }

    func webView(_ webView: WKWebView, stop urlSchemeTask: any WKURLSchemeTask) {}

    func resource(for url: URL) -> (data: Data, type: String)? {
        guard url.scheme == ExhibitInstallation.scheme, url.host == ExhibitInstallation.host else { return nil }
        let parts = url.path.dropFirst().split(separator: "/", omittingEmptySubsequences: false)
        guard !parts.isEmpty, parts.allSatisfy({ part in
            !part.isEmpty && part != "." && part != ".."
                && part.unicodeScalars.allSatisfy { $0.isASCII && (CharacterSet.alphanumerics.contains($0) || "._-".unicodeScalars.contains($0)) }
        }) else { return nil }
        let file = parts.reduce(root) { $0.appendingPathComponent(String($1)) }
        var isDirectory: ObjCBool = false
        guard FileManager.default.fileExists(atPath: file.path, isDirectory: &isDirectory), !isDirectory.boolValue,
              let data = try? Data(contentsOf: file) else { return nil }
        let types = ["html": "text/html; charset=utf-8", "js": "text/javascript; charset=utf-8", "css": "text/css; charset=utf-8",
                     "wasm": "application/wasm", "json": "application/json", "txt": "text/plain; charset=utf-8"]
        return (data, types[file.pathExtension.lowercased()] ?? "application/octet-stream")
    }
}

/// WKUserContentController keeps its handlers; this one keeps the host only weakly.
private final class ExhibitMessageProxy: NSObject, WKScriptMessageHandler, WKScriptMessageHandlerWithReply {
    weak var session: ExhibitSession?
    init(session: ExhibitSession) { self.session = session }

    private func isThePage(_ message: WKScriptMessage) -> Bool {
        let origin = message.frameInfo.securityOrigin
        return message.frameInfo.isMainFrame && origin.protocol == ExhibitInstallation.scheme && origin.host == ExhibitInstallation.host
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard isThePage(message), let body = message.body as? [String: Any] else { return }
        session?.receive(body)
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage,
                               replyHandler: @escaping @MainActor @Sendable (Any?, String?) -> Void) {
        guard isThePage(message), let workID = (message.body as? [String: Any])?["workId"] as? String, let session else {
            return replyHandler(nil, nil)
        }
        Task { replyHandler(await session.answerOnpu(workID: workID), nil) }
    }
}

/// One page's web view: a non-persistent store, the app-only scheme, sound without a press inside the page, and no
/// navigation or window outside it.
@MainActor
public final class ExhibitWebHost: NSObject, ExhibitPage, WKNavigationDelegate, WKUIDelegate {
    public let webView: WKWebView
    private weak var session: ExhibitSession?

    init(root: URL, session: ExhibitSession) {
        self.session = session
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.setURLSchemeHandler(ExhibitSchemeHandler(root: root), forURLScheme: ExhibitInstallation.scheme)
        // The press that opens the exhibition is the app's, not the page's.
        configuration.mediaTypesRequiringUserActionForPlayback = []
        ExhibitPlatform.configure(configuration)
        let proxy = ExhibitMessageProxy(session: session)
        configuration.userContentController.add(proxy, name: "inkuExhibit")
        configuration.userContentController.addScriptMessageHandler(proxy, contentWorld: .page, name: "inkuExhibitOnpu")
        webView = ExhibitPlatform.webView(configuration) { [weak session] in session?.close() }
        super.init()
        webView.navigationDelegate = self
        webView.uiDelegate = self
        ExhibitPlatform.prepare(webView)
    }

    func load() {
        webView.load(URLRequest(url: URL(string: "\(ExhibitInstallation.scheme)://\(ExhibitInstallation.host)/index.html")!))
    }

    func open(_ input: String) {
        call("window.inkuExhibit.open(input)", ["input": input])
        // Esc and the page's own keys work without a press first.
        ExhibitPlatform.focus(webView)
    }

    func pause() { call("window.inkuExhibit && window.inkuExhibit.pause()") }

    func close() { call("window.inkuExhibit && window.inkuExhibit.close()") }

    func verify(_ answer: @escaping @MainActor (Bool) -> Void) {
        webView.callAsyncJavaScript("return !!document.querySelector('dialog[open] footer')", arguments: [:], in: nil, in: .page) {
            answer((try? $0.get()) as? Bool == true)
        }
    }

    func tearDown() {
        webView.stopLoading()
        webView.configuration.userContentController.removeAllScriptMessageHandlers()
        webView.navigationDelegate = nil
        webView.uiDelegate = nil
        // Leaving the page ends its audio context and workers.
        webView.loadHTMLString("", baseURL: nil)
    }

    private func call(_ script: String, _ arguments: [String: Any] = [:]) {
        webView.callAsyncJavaScript(script, arguments: arguments, in: nil, in: .page, completionHandler: nil)
    }

    public func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
                        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        guard let url = navigationAction.request.url else { return decisionHandler(.cancel) }
        let own = url.scheme == ExhibitInstallation.scheme && url.host == ExhibitInstallation.host
        decisionHandler(own || url.absoluteString == "about:blank" ? .allow : .cancel)
    }

    public func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) {
        pageFailed(error)
    }

    public func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) {
        pageFailed(error)
    }

    public func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { session?.pageFailed("page_terminated") }

    private func pageFailed(_ error: any Error) {
        let error = error as NSError
        guard !(error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled) else { return }
        session?.pageFailed("page_load_failed:\(error.domain):\(error.code)")
    }

    public func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                        for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? { nil }
}
