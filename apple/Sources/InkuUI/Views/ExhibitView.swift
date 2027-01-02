import InkuPersistence
import SwiftUI
import WebKit

/// The exhibition over the whole window: the Web's page, and in its place, when the page cannot be shown, a way to try
/// again or go back.
struct ExhibitView: View {
    let session: ExhibitSession
    @Environment(DisplaySettings.self) private var display

    /// The dark room's `--bg` (web `.exhibit-dark`), so nothing flashes before the page paints.
    static let background = Color(red: 0x17 / 255, green: 0x17 / 255, blue: 0x16 / 255)

    var body: some View {
        ZStack {
            Self.background.ignoresSafeArea()
            if case .failed(let reason) = session.phase {
                failure(reason)
            } else if let host = session.page as? ExhibitWebHost {
                ExhibitSurface(host: host).id(session.attempt)
            }
        }
        // While the page has the keyboard it answers Esc itself.
        .background {
            if session.phase != .shown && session.covers {
                Button("") { session.close() }.keyboardShortcut(.escape, modifiers: [])
                    .frame(width: 0, height: 0).opacity(0).accessibilityHidden(true)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        // VoiceOver's two-finger Z (the iPhone and the iPad).
        .accessibilityAction(.escape) { session.close() }
        // The iPhone turns here as on the work's own page.
        .inkuAllowsLandscape()
        .inkuKeepsScreenOn(while: session.sounding)
        .modifier(ExhibitChrome(active: session.covers, onUnplug: { session.pause() }))
    }

    private func failure(_ reason: String) -> some View {
        VStack(spacing: 12) {
            Text(display.label("展示を表示できませんでした。", "The exhibition could not be shown."))
                .inkuFont(13).multilineTextAlignment(.center)
            DisclosureGroup(display.label("詳細", "Details")) {
                Text(reason).inkuFont(12, design: .monospaced).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.top, 4)
            }
            .inkuFont(12)
            .frame(maxWidth: 390)
            HStack(spacing: 8) {
                Button(display.label("再試行", "Retry")) { session.retry() }
                Button(display.label("戻る", "Back")) { session.close() }
            }
            .buttonStyle(InkuGhostButtonStyle())
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .environment(\.colorScheme, .dark)
    }
}

/// The exhibition over the window it is a state of. It closes when the work it shows can no longer be shown or another
/// takes its place, and when the window goes; after it has left the screen it stays out of sight until its sound ends.
struct ExhibitWindow: ViewModifier {
    let session: ExhibitSession?
    let display: DisplaySettings
    let exhibitableWorkID: String?
    let onpuWorkID: String?

    func body(content: Content) -> some View {
        content
            .overlay {
                if let session {
                    ExhibitView(session: session)
                        .environment(display)
                        .environment(\.inkuTextScale, display.preferences.textScale)
                        // Moved away rather than hidden: a hidden page stops its sound at once.
                        .offset(x: session.covers ? 0 : 20_000)
                        .allowsHitTesting(session.covers)
                        .accessibilityHidden(!session.covers)
                        .id(ObjectIdentifier(session))
                }
            }
            .onChange(of: exhibitableWorkID) { _, id in if session?.workID != id { session?.close() } }
            // Listen is about to sound: no fade is left under it.
            .onChange(of: onpuWorkID) { _, id in if id != nil, session?.covers == false { session?.drop() } }
            .onDisappear { session?.close() }
    }
}

extension ExhibitSession {
    /// The exhibition of a saved work of the app: its Onpu is the one Listen plays.
    static func of(_ work: SavedWork, model: AppModel, registration: ExhibitInstallation.Registered,
                   settings: ExhibitSettings = ExhibitSettings(),
                   prepare: @escaping @MainActor (WKWebView) -> Void = { _ in }) -> ExhibitSession {
        let display = model.display
        return ExhibitSession(
            workID: work.id,
            input: {
                try ExhibitInput.json(work: work, language: display.preferences.language,
                                      textScale: display.preferences.textScale, tooltips: display.preferences.showTooltips,
                                      settings: settings.values)
            },
            onpu: { [weak model] id in try? await model?.savedOnpu(workID: id) },
            settings: settings,
            makePage: {
                let host = ExhibitWebHost(root: registration.root, session: $0)
                prepare(host.webView)
                return host
            })
    }
}

/// InkuAppCheck `--exhibit-only`: the exhibition of a saved work alone in a hosting view, as ContentView shows it, over
/// the copy the check names (the build's copy in the source tree).
@MainActor
public enum ExhibitProbe {
    /// `prepare` meets each web view before its page is loaded (the check silences the sound there).
    public static func session(_ work: SavedWork, model: AppModel, registration: ExhibitInstallation.Registered,
                               defaults: UserDefaults, prepare: @escaping @MainActor (WKWebView) -> Void) -> ExhibitSession {
        .of(work, model: model, registration: registration, settings: ExhibitSettings(defaults: defaults), prepare: prepare)
    }

    public static func start(_ session: ExhibitSession) { session.start() }
    public static func close(_ session: ExhibitSession) { session.close() }
    public static func host(_ session: ExhibitSession) -> ExhibitWebHost? { session.page as? ExhibitWebHost }
    public static func view(_ session: ExhibitSession, display: DisplaySettings) -> some View {
        ExhibitView(session: session).environment(display)
    }
}
