import AppKit
import Foundation
import InkuHost
import InkuPersistence
import InkuUI
import SwiftUI
import WebKit

/// The exhibition as the app shows it: the page, the viewer and the synthesizer from the copy the app build makes
/// (apple/scripts/sync-exhibit.py), a work saved in a temporary database, and its Onpu from the app's own core.
/// It shows a window of this process for about half a minute, because a page that is not seen draws and sounds
/// nothing. Silent: every audio context of the page ends in a gain of zero before any script of the page runs.
/// No provider or network. `--exhibit-only [folder for pictures of the window]`.
@MainActor
func runExhibitChecks(arguments: [String]) async throws {
    setvbuf(stdout, nil, _IOLBF, 0)
    let product = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
    let copy = product.appendingPathComponent("apple/Sources/InkuUI/Resources/exhibit", isDirectory: true)
    guard let registration = ExhibitInstallation.registration(in: copy) else {
        throw CheckFailure.message("No copy of the exhibition at \(copy.path): run `python3 apple/scripts/sync-exhibit.py`")
    }
    let notices = ExhibitNotices.all(registration)
    print("Exhibition: viewer \(registration.viewerBuild), \(registration.onpuDirectory), page \(registration.pageVersion); notices "
          + notices.map { "\($0.name) \($0.version) (\($0.license), \($0.componentCount))" }.joined(separator: "; "))
    guard notices.count == 3, notices.allSatisfy({ $0.componentCount > 0 }) else {
        throw CheckFailure.message("The exhibition's parts carry no readable notices")
    }
    let output = arguments.firstIndex(of: "--exhibit-only").flatMap { index -> URL? in
        arguments.indices.contains(index + 1) ? URL(fileURLWithPath: arguments[index + 1], isDirectory: true) : nil
    }

    let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-exhibit-check-\(UUID())")
    let suite = "app.inku.exhibit-check-\(UUID())"
    guard let defaults = UserDefaults(suiteName: suite) else { throw CheckFailure.message("No defaults for the check") }
    defer { try? FileManager.default.removeItem(at: root); defaults.removePersistentDomain(forName: suite) }
    let model = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: ExhibitNoProvider())
    await model.initialize()
    guard await model.drawNewDDL("背景を白で埋める。\n画面の横0.3、縦0.6の位置に、直径0.3の赤の塗りの円を1個置く。\n画面の横0.65、縦0.4の位置に、直径0.2の青の塗りの円を1個置く。"),
          let work = model.displayedWork else {
        throw CheckFailure.message("No saved work for the check: \(model.errorText ?? model.status)")
    }

    _ = NSApplication.shared
    NSApp.setActivationPolicy(.accessory)
    let screen = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1280, height: 800)
    let window = NSWindow(contentRect: NSRect(x: screen.maxX - 1100, y: screen.minY, width: 1100, height: 720),
                          styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.level = .floating
    defer { window.contentView = nil; window.close() }

    var gone = false
    func show() async throws -> (ExhibitSession, WKWebView) {
        let session = ExhibitProbe.session(work, model: model, registration: registration, defaults: defaults) { webView in
            webView.configuration.userContentController.addUserScript(
                WKUserScript(source: exhibitWatch, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        }
        ExhibitProbe.start(session)
        window.contentView = NSHostingView(rootView: ExhibitProbe.view(session, display: model.display))
        window.orderFrontRegardless()
        guard let web = ExhibitProbe.host(session)?.webView else { throw CheckFailure.message("No web view for the exhibition") }
        try await wait("the page", seconds: 20) { session.phase == .shown }
        guard try await script(web, "return window.__seen.muted") as? Bool == true else {
            ExhibitProbe.close(session)
            throw CheckFailure.message("The page's sound is not silenced; stopped")
        }
        return (session, web)
    }
    func wait(_ what: String, seconds: Double, until done: () -> Bool) async throws {
        let clock = ContinuousClock(), start = clock.now
        while !done() {
            if clock.now - start > .seconds(seconds) { throw CheckFailure.message("\(what) did not arrive within \(seconds) s") }
            try await Task.sleep(for: .milliseconds(20))
        }
    }
    func script(_ web: WKWebView, _ body: String) async throws -> Any? {
        try await web.callAsyncJavaScript(body, arguments: [:], contentWorld: .page)
    }
    /// The sound and the picture as they stand, one second apart.
    func performing(_ web: WKWebView) async throws -> [String: Any] {
        let text = try await script(web, """
        const first = window.inkuExhibit.sound();
        await new Promise(r => setTimeout(r, 1000));
        const second = window.inkuExhibit.sound();
        return JSON.stringify({ status: second.status, context: second.context, from: first.position, to: second.position,
          canvas: [...document.querySelectorAll('dialog canvas')].some(c => !c.classList.contains('conceal') && c.width > 0),
          notice: document.querySelector('.notice')?.textContent ?? '', csp: __seen.csp, errors: __seen.errors });
        """) as? String
        return (try JSONSerialization.jsonObject(with: Data((text ?? "{}").utf8)) as? [String: Any]) ?? [:]
    }
    func waitForSound(_ web: WKWebView) async throws {
        for _ in 0..<60 {
            if try await script(web, "return window.inkuExhibit.sound().status === 'playing' && !![...document.querySelectorAll('dialog canvas')].find(c => !c.classList.contains('conceal'))") as? Bool == true { return }
            try await Task.sleep(for: .milliseconds(500))
        }
        throw CheckFailure.message("No solids and sound within 30 s: \(try await performing(web))")
    }
    func picture(_ web: WKWebView, _ name: String) async throws {
        guard let output else { return }
        let image: NSImage? = await withCheckedContinuation { done in web.takeSnapshot(with: nil) { image, _ in done.resume(returning: image) } }
        guard let tiff = image?.tiffRepresentation, let png = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]) else {
            throw CheckFailure.message("No picture of the window")
        }
        try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
        try png.write(to: output.appendingPathComponent(name))
    }

    // The native Onpu and the saved work reach the page: solids, and sound whose place moves.
    var (session, web) = try await show()
    try await waitForSound(web)
    let first = try await performing(web)
    print("Performing: \(first)")
    guard first["status"] as? String == "playing", first["context"] as? String == "running",
          let from = first["from"] as? Double, let to = first["to"] as? Double, to != from,
          first["canvas"] as? Bool == true, (first["csp"] as? [String])?.isEmpty == true,
          (first["errors"] as? [String])?.isEmpty == true else {
        throw CheckFailure.message("The exhibition is not performing: \(first)")
    }
    try await picture(web, "mac-exhibit-check.png")
    // Nothing leaves the app's own origin.
    let outside = try await script(web, """
    const before = __seen.csp.length;
    let reached = true;
    try { await fetch('https://example.invalid/'); } catch { reached = false; }
    await new Promise(r => setTimeout(r, 100));
    return String(reached) + ' ' + __seen.csp.slice(before).join(',');
    """) as? String ?? ""
    print("Outside fetch: \(outside)")
    guard outside.hasPrefix("false connect-src") else { throw CheckFailure.message("The page reached outside, or the policy is not applied: \(outside)") }

    // A choice made in the page is kept by the app.
    _ = try await script(web, "document.querySelector('footer button[aria-expanded]').click(); await new Promise(r => setTimeout(r, 300)); document.querySelector('.options input[value=beat]').click(); return true")
    try await wait("the kept choice", seconds: 5) {
        (defaults.dictionary(forKey: "exhibit.settings") as? [String: String])?["inku.ddl3d.museum.style"] == "beat"
    }
    // The page's own Exit: off the screen at once, and let go once the sound has ended.
    _ = try await script(web, "setTimeout(() => [...document.querySelectorAll('footer button')].at(-1).click(), 0); return true")
    let exit = ContinuousClock().now
    try await wait("Exit", seconds: 2) { !session.covers }
    try await wait("the release after Exit", seconds: 4) { session.phase == .gone }
    print("Exit: let go after \(ContinuousClock().now - exit)")

    // Opened again, the choice is there; closed from outside, the sound ends and the page is let go.
    (session, web) = try await show()
    try await waitForSound(web)
    let restored = try await script(web, "document.querySelector('footer button[aria-expanded]').click(); await new Promise(r => setTimeout(r, 300)); return !!document.querySelector('.options input[value=beat]')?.checked") as? Bool
    guard restored == true else { throw CheckFailure.message("The kept choice did not come back") }
    let closing = ContinuousClock().now
    ExhibitProbe.close(session)
    guard !session.covers else { throw CheckFailure.message("close() left the exhibition over the window") }
    try await wait("the release after close()", seconds: 4) { session.phase == .gone }
    gone = true
    try await Task.sleep(for: .milliseconds(500))
    let after = try await script(web, "return typeof window.inkuExhibit") as? String
    print("close(): let go after \(ContinuousClock().now - closing); the web view's page afterwards: inkuExhibit \(after ?? "-")")
    guard gone, after == "undefined" else { throw CheckFailure.message("The page stayed after close()") }
    print("Exhibition passed: native Onpu and saved work performed (context running, position moving), no request left the page, "
          + "the choice was kept and restored, Exit and close() let the page go.")
}

/// Before any script of the page: silence the output, and keep what is needed to watch it.
private let exhibitWatch = #"""
(() => {
  const real = Object.getOwnPropertyDescriptor(BaseAudioContext.prototype, 'destination').get;
  const sinks = new WeakMap();
  const seen = window.__seen = { csp: [], errors: [], muted: false };
  Object.defineProperty(BaseAudioContext.prototype, 'destination', { configurable: true, get() {
    let sink = sinks.get(this);
    if (!sink) { sink = this.createGain(); sink.gain.value = 0; sink.connect(real.call(this)); sinks.set(this, sink); }
    return sink;
  } });
  seen.muted = Object.getOwnPropertyDescriptor(BaseAudioContext.prototype, 'destination').get !== real;
  addEventListener('securitypolicyviolation', e => seen.csp.push(e.violatedDirective + ' ' + e.blockedURI));
  addEventListener('error', e => seen.errors.push(String(e.message)));
  addEventListener('unhandledrejection', e => seen.errors.push(String(e.reason)));
})();
"""#

private actor ExhibitNoProvider: ProviderTransport {
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        throw HostError("unexpected_provider_action")
    }
}
