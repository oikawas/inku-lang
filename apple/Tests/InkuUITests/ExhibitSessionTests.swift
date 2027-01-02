import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor private final class StandInPage: ExhibitPage {
    var calls: [String] = []
    var opened: [String] = []
    var stands = true
    func load() { calls.append("load") }
    func open(_ input: String) { calls.append("open"); opened.append(input) }
    func pause() { calls.append("pause") }
    func close() { calls.append("close") }
    func verify(_ answer: @escaping @MainActor (Bool) -> Void) { answer(stands) }
    func tearDown() { calls.append("tearDown") }
}

/// When the exhibition closes, what is left behind, and what it keeps.
@MainActor final class ExhibitSessionTests: XCTestCase {
    private var suite = ""
    private var defaults = UserDefaults.standard

    override func setUp() async throws {
        suite = "exhibit-tests-\(UUID())"
        defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    }
    override func tearDown() async throws { defaults.removePersistentDomain(forName: suite) }

    private var pages: [StandInPage] = []
    private var left = 0, gone = 0

    private func session(loadLimit: Duration = .seconds(5), closeLimit: Duration = .seconds(5)) -> ExhibitSession {
        pages = []; left = 0; gone = 0
        let settings = ExhibitSettings(defaults: defaults)
        let session = ExhibitSession(workID: "w", input: { "input with \(settings.values.sorted { $0.key < $1.key })" },
            onpu: { _ in Data("{\"schema\":\"inku.onpu.v1\"}".utf8) }, settings: settings,
            loadLimit: loadLimit, closeLimit: closeLimit) { [unowned self] _ in
                let page = StandInPage()
                pages.append(page)
                return page
            }
        session.onLeave = { [unowned self] in left += 1 }
        session.onGone = { [unowned self] in gone += 1 }
        session.start()
        return session
    }

    private func shown(closeLimit: Duration = .seconds(5)) -> ExhibitSession {
        let session = session(closeLimit: closeLimit)
        session.receive(["type": "ready"])
        return session
    }

    private func until(_ done: () -> Bool, line: UInt = #line) async throws {
        for _ in 0..<1_000 where !done() { try await Task.sleep(for: .milliseconds(5)) }
        XCTAssertTrue(done(), "it never came", line: line)
    }

    func testOnlyASavedWorkThatIsNotBeingDrawnIsOffered() {
        var work = SavedWork(id: "w", at: 1, input: "a", score: "{}", svg: "<svg/>")
        func offer(_ work: SavedWork?, unsaved: Bool = false, drawing: Bool = false, elsewhere: Bool = false) -> String? {
            ExhibitOffer.workID(of: work, unsaved: unsaved, drawing: drawing, elsewhere: elsewhere)
        }
        XCTAssertEqual(offer(work), "w")
        XCTAssertNil(offer(nil)); XCTAssertNil(offer(work, unsaved: true)); XCTAssertNil(offer(work, drawing: true))
        XCTAssertNil(offer(work, elsewhere: true))
        work.trashed = true
        XCTAssertNil(offer(work))
    }

    func testThePagesOwnExitLeavesTheScreenAtOnceAndLetsThePageGoWhenItHasClosed() {
        let session = shown()
        XCTAssertEqual(session.phase, .shown); XCTAssertTrue(session.covers)
        XCTAssertEqual(pages[0].calls, ["load", "open"])
        session.receive(["type": "closing"])
        XCTAssertFalse(session.covers); XCTAssertEqual(left, 1); XCTAssertEqual(gone, 0)
        XCTAssertFalse(pages[0].calls.contains("tearDown"))
        session.receive(["type": "closed"])
        XCTAssertEqual(session.phase, .gone); XCTAssertEqual(pages[0].calls.last, "tearDown")
        XCTAssertEqual(left, 1); XCTAssertEqual(gone, 1)
    }

    func testClosingFromOutsideTellsThePageAndDoesNotWaitForItForever() async throws {
        let session = shown(closeLimit: .milliseconds(20))
        session.close()
        XCTAssertFalse(session.covers); XCTAssertEqual(pages[0].calls, ["load", "open", "close"])
        try await until { session.phase == .gone }
        XCTAssertEqual(pages[0].calls.last, "tearDown"); XCTAssertEqual(left, 1); XCTAssertEqual(gone, 1)
    }

    func testAPageThatIsLostCanBeTriedAgainOrLeft() async throws {
        let session = session(loadLimit: .milliseconds(20))
        try await until { session.phase == .failed("page_timeout") }
        XCTAssertTrue(session.covers); XCTAssertEqual(pages[0].calls, ["load", "tearDown"])
        session.retry()
        XCTAssertEqual(session.phase, .loading); XCTAssertEqual(session.attempt, 1); XCTAssertEqual(pages.count, 2)
        session.receive(["type": "ready"])
        session.pageFailed("page_terminated")
        XCTAssertEqual(session.phase, .failed("page_terminated")); XCTAssertEqual(pages[1].calls, ["load", "open", "tearDown"])
        session.close()
        XCTAssertEqual(session.phase, .gone); XCTAssertEqual(left, 1); XCTAssertEqual(gone, 1)
    }

    func testOnlyAFailureThatBreaksThePageEndsTheExhibition() {
        let session = shown()
        session.receive(["type": "failed", "reason": "sound:onpu"])
        session.receive(["type": "failed", "reason": "page"])
        XCTAssertEqual(session.phase, .shown)
        pages[0].stands = false
        session.receive(["type": "failed", "reason": "page"])
        XCTAssertEqual(session.phase, .failed("page"))
    }

    func testAPageLostWhileLeavingIsSimplyLetGo() {
        let session = shown()
        session.close()
        session.pageFailed("page_terminated")
        XCTAssertEqual(session.phase, .gone)
        session.drop()
        XCTAssertEqual(gone, 1)
    }

    func testTheChoicesAreKeptAndHandedBackAndTheOnpuIsOnlyThisWorks() async {
        let first = shown()
        first.receive(["type": "settings", "values": ["inku.ddl3d.museum.style": "beat"]])
        let answer = await first.answerOnpu(workID: "w")
        XCTAssertEqual(answer, "{\"schema\":\"inku.onpu.v1\"}")
        let other = await first.answerOnpu(workID: "another")
        XCTAssertNil(other)
        first.drop()
        _ = shown()
        XCTAssertEqual(pages[0].opened, ["input with [(key: \"inku.ddl3d.museum.style\", value: \"beat\")]"])
    }

    /// Failure: the screen stays lit over a paused, closed or lost performance.
    func testTheScreenIsHeldOnlyWhileAShownPageSounds() {
        func sounding() -> ExhibitSession {
            let session = shown()
            session.receive(["type": "playing", "on": true])
            XCTAssertTrue(session.sounding)
            return session
        }
        let paused = sounding()
        paused.receive(["type": "playing", "on": false])
        XCTAssertFalse(paused.sounding)
        let closed = sounding()
        closed.close()
        XCTAssertFalse(closed.sounding)
        // A late word from a page that is leaving is not heard.
        closed.receive(["type": "playing", "on": true])
        XCTAssertFalse(closed.sounding)
        let lost = sounding()
        lost.pageFailed("page_terminated")
        XCTAssertFalse(lost.sounding)
    }

    func testAnUnplugReachesOnlyAShownPage() {
        let session = session()
        session.pause()
        XCTAssertEqual(pages[0].calls, ["load"])
        session.receive(["type": "ready"])
        session.pause()
        XCTAssertEqual(pages[0].calls, ["load", "open", "pause"])
        session.close()
        session.pause()
        XCTAssertEqual(pages[0].calls, ["load", "open", "pause", "close"])
    }

    /// Failure: a seed loses digits or the picture is left out, and the page refuses the work or draws another.
    func testTheInputIsTheSavedWorkAsTheWebsExhibitionReceivesIt() throws {
        let work = SavedWork(id: "w", at: 1, input: "a \"red\" circle\n", score: #"{"instructions":[]}"#, svg: "<svg id=\"a\"/>",
                             renderSeed: "18446744073709551615")
        let json = try ExhibitInput.json(work: work, language: "en", textScale: 1.2, tooltips: false,
                                         settings: ["inku.ddl3d.museum.view": "{\"w\":\"solid\"}"])
        let read = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any])
        let shown = try XCTUnwrap(read["work"] as? [String: Any])
        let result = try XCTUnwrap(shown["result"] as? [String: Any])
        XCTAssertEqual(result["svg"] as? String, "<svg id=\"a\"/>")
        XCTAssertEqual(result["render_seed"] as? String, "18446744073709551615")
        XCTAssertNotNil(result["score"] as? [String: Any])
        XCTAssertEqual(shown["description"] as? String, "a \"red\" circle\n")
        XCTAssertEqual(read["language"] as? String, "en")
        XCTAssertEqual(read["tooltips"] as? Bool, false)
        XCTAssertEqual(read["settings"] as? [String: String], ["inku.ddl3d.museum.view": "{\"w\":\"solid\"}"])
    }
}
