import Foundation
import InkuPersistence
import Observation

/// The page of one exhibition: the web view (`ExhibitWebHost`), or a stand-in in the tests.
@MainActor
protocol ExhibitPage: AnyObject {
    func load()
    /// `window.inkuExhibit.open`, once the page has said it is ready.
    func open(_ input: String)
    /// `window.inkuExhibit.pause()`.
    func pause()
    /// `window.inkuExhibit.close()`: the exhibition is taken down at once, and the page says `closed`.
    func close()
    /// Whether the exhibition still stands on the page.
    func verify(_ answer: @escaping @MainActor (Bool) -> Void)
    /// Let the page and its sound go.
    func tearDown()
}

/// Which work the exhibition can show (Web CanvasPanel's condition for its button): a saved one, not in the trash, not
/// while anything draws, and with nothing else over the window or in the canvas's place.
enum ExhibitOffer {
    static func workID(of work: SavedWork?, unsaved: Bool, drawing: Bool, elsewhere: Bool) -> String? {
        guard let work, !work.id.isEmpty, !unsaved, !work.trashed, !drawing, !elsewhere else { return nil }
        return work.id
    }
}

/// One showing of a saved work in the exhibition, from its button to the release of its page. While `covers` it takes
/// the whole window and the app under it does nothing; after that it may still be letting its sound fade, out of sight.
@MainActor @Observable
public final class ExhibitSession {
    public enum Phase: Equatable, Sendable {
        /// The page is on its way.
        case loading
        /// The page has the work.
        case shown
        /// The page could not be loaded or was lost: retry, or go back.
        case failed(String)
        /// Gone from the screen, waiting for the sound to end.
        case leaving
        case gone
    }

    public let workID: String
    public private(set) var phase = Phase.loading
    /// The page's performance sounds or is on its way: the screen stays on.
    public private(set) var sounding = false
    /// Counts the pages, one for each try.
    public private(set) var attempt = 0
    public var covers: Bool { phase != .leaving && phase != .gone }

    private(set) var page: ExhibitPage?
    /// Once, when it no longer covers the window.
    var onLeave: () -> Void = {}
    /// Once, when the page is let go.
    var onGone: () -> Void = {}

    private let input: () throws -> String
    private let onpu: (String) async -> Data?
    private let settings: ExhibitSettings
    private let makePage: (ExhibitSession) -> ExhibitPage
    private let loadLimit: Duration
    /// The page itself gives its fade two seconds.
    private let closeLimit: Duration
    private var timer: Task<Void, Never>?
    private var left = false

    init(workID: String, input: @escaping () throws -> String, onpu: @escaping (String) async -> Data?,
         settings: ExhibitSettings = ExhibitSettings(), loadLimit: Duration = .seconds(15), closeLimit: Duration = .seconds(3),
         makePage: @escaping (ExhibitSession) -> ExhibitPage) {
        self.workID = workID; self.input = input; self.onpu = onpu; self.settings = settings
        self.loadLimit = loadLimit; self.closeLimit = closeLimit; self.makePage = makePage
    }

    func start() {
        guard phase == .loading, page == nil else { return }
        let page = makePage(self)
        self.page = page
        wait(loadLimit) { $0.fail("page_timeout") }
        page.load()
    }

    func retry() {
        guard case .failed = phase else { return }
        attempt += 1
        phase = .loading
        start()
    }

    /// From outside the page: another work, a work that can no longer be heard, the window closed, Back.
    func close() {
        switch phase {
        case .shown:
            leave()
            page?.close()
        case .loading, .failed: finish()
        case .leaving, .gone: break
        }
    }

    /// Headphones were taken out.
    func pause() {
        if phase == .shown { page?.pause() }
    }

    /// Let go at once, without waiting for the sound: something else is about to sound.
    func drop() { finish() }

    /// One message from the page (`web/src/exhibit-page/host.ts`).
    func receive(_ message: [String: Any]) {
        guard phase != .gone, let type = message["type"] as? String else { return }
        switch type {
        case "ready":
            guard phase == .loading, let page else { return }
            do {
                let input = try input()
                timer?.cancel(); timer = nil
                phase = .shown
                page.open(input)
            } catch {
                fail("input")
            }
        case "playing":
            if phase == .shown, let on = message["on"] as? Bool { sounding = on }
        case "settings":
            if let values = message["values"] as? [String: String] { settings.keep(values) }
        case "closing":
            // The page's own Exit, Esc or double press.
            if phase == .shown { leave() }
        case "closed":
            if phase == .leaving || phase == .shown { finish() }
        case "failed":
            guard let reason = message["reason"] as? String else { return }
            // `sound:*`: the page says so itself and stays.
            if reason == "input" { if phase == .shown { fail(reason) } }
            else if reason == "page" {
                if phase == .loading { fail(reason) }
                // An error in a standing page need not have broken it.
                else if phase == .shown { page?.verify { [weak self] stands in if !stands, self?.phase == .shown { self?.fail(reason) } } }
            }
        default: break
        }
    }

    /// The text `PipelineHost.onpu` answers for this work; nil where it has none.
    func answerOnpu(workID: String) async -> String? {
        guard workID == self.workID, phase != .gone else { return nil }
        return await onpu(workID).map { String(decoding: $0, as: UTF8.self) }
    }

    /// The page did not load, or its content process ended.
    func pageFailed(_ reason: String) {
        switch phase {
        case .loading, .shown: fail(reason)
        case .leaving: finish()
        case .failed, .gone: break
        }
    }

    private func fail(_ reason: String) {
        timer?.cancel(); timer = nil
        page?.tearDown(); page = nil
        sounding = false
        phase = .failed(String(reason.prefix(500)))
    }

    private func leave() {
        sounding = false
        phase = .leaving
        tellLeft()
        wait(closeLimit) { $0.finish() }
    }

    private func finish() {
        guard phase != .gone else { return }
        timer?.cancel(); timer = nil
        sounding = false
        phase = .gone
        tellLeft()
        page?.tearDown(); page = nil
        onGone()
    }

    private func tellLeft() {
        guard !left else { return }
        left = true
        onLeave()
    }

    /// The task keeps the session, so a page whose window is gone is still let go.
    private func wait(_ limit: Duration, then: @escaping @MainActor (ExhibitSession) -> Void) {
        timer?.cancel()
        timer = Task {
            try? await Task.sleep(for: limit)
            if !Task.isCancelled { then(self) }
        }
    }
}
