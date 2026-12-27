import InkuPersistence
import XCTest
@testable import InkuUI

/// What ending the app loses, and that one way out asks once at most. The app itself is not started here.
@MainActor final class AppEndingTests: XCTestCase {
    private var root: URL!
    private var app: AppModel!
    private var work: SavedWork!

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("ending-\(UUID())")
        app = try await WritingFixture.app(root: root, transport: WritingFixture())
        app.display.preferences.language = "ja"
        app.descriptionText = "a red circle"
        await app.generate()
        work = try XCTUnwrap(app.selectedWork)
    }
    override func tearDown() async throws { app = nil; try? FileManager.default.removeItem(at: root) }

    private final class Options: StoppableRun, HoldsCandidates {
        var hasUnsaved = true
        var isStoppableRunActive: Bool { false }
        func stop(app: AppModel) async {}
    }

    func testNothingIsAskedWithoutWriting() {
        XCTAssertTrue(app.lostByEnding().isEmpty)
        XCTAssertNil(app.endingQuestion())
    }

    func testEveryBoxAndWindowCounts() async {
        let app = app!, work = work!
        let automation = AutomationModel()
        await automation.connect(app: app)
        app.descriptionText = "still writing"; app.setDdlBoxText("place one blue circle.", for: work)
        automation.batchText = "a circle\na square"
        app.titleEdit.open(workID: work.id, title: nil, of: "")
        app.titleEdit.draft = "a title"
        XCTAssertEqual(app.lostByEnding().writing, [.description, .instructions, .batch, .title])
        await app.selectWork(work)
        app.titleEdit.close(); automation.batchText = ""
        XCTAssertTrue(app.lostByEnding().isEmpty)
        // The windows over the main one: open and unchanged, changed, closed.
        let session = DdlEditingSession(work: work), edit = WorkEditModel(work: work, mode: .description)
        let editor = UUID(), description = UUID()
        app.ending.windowOpened(editor) { session.window.question(session.draft) == .none ? nil : .instructions }
        app.ending.windowOpened(description) { edit.writing.holdsUnsavedWriting ? .description : nil }
        XCTAssertTrue(app.lostByEnding().isEmpty)
        session.draft = "place one blue circle."; edit.draftText = "another"
        XCTAssertEqual(app.lostByEnding().writing, [.description, .instructions])
        app.ending.windowClosed(editor); app.ending.windowClosed(description)
        XCTAssertTrue(app.lostByEnding().isEmpty)
    }

    /// Failure: the text a drawing was sent from is lost without a word, as its work is not saved yet.
    func testTextBeingDrawnCounts() async throws {
        let transport = WritingFixture(completion: .waits)
        let other = root.appendingPathComponent("waiting")
        let app = try await WritingFixture.app(root: other, transport: transport)
        app.descriptionText = "a red circle"
        let drawing = Task { await app.generate() }
        while !(await transport.waiting) { try await Task.sleep(for: .milliseconds(2)) }
        XCTAssertEqual(app.unfinishedWriting(), [])
        XCTAssertEqual(app.lostByEnding().writing, [.description])
        await transport.release(); await drawing.value
        XCTAssertTrue(app.lostByEnding().isEmpty)
    }

    func testUnsavedOptionsSavesUnderWayTheDemoAndTheIPhone() {
        let app = app!, options = Options()
        app.runStops.track(options)
        XCTAssertEqual(app.lostByEnding(), EndingLoss(candidates: true))
        options.hasUnsaved = false
        XCTAssertTrue(app.lostByEnding().isEmpty)
        app.ending.savesUnderWay = { true }
        XCTAssertEqual(app.lostByEnding(), EndingLoss(saving: true))
        app.writingSources[.moved] = { WritingBox(text: "2") }
        XCTAssertEqual(app.lostByEnding(), EndingLoss(writing: [.moved], saving: true))
        app.ending.demoRunning = { true }
        XCTAssertTrue(app.lostByEnding().isEmpty)
        app.ending.demoRunning = { false }; app.usesDrawDefaults = true
        XCTAssertTrue(app.lostByEnding().isEmpty)
    }

    func testTheQuestionNamesWhatGoes() {
        let display = app.display
        XCTAssertEqual(display.endingQuestion(EndingLoss(writing: [.description, .title])),
                       InkuConfirmation(heading: "書きかけを捨てて終了しますか？", message: "記述・作品名の書きかけは、まだ保存していません。",
                                        runLabel: "捨てて終了", destructive: true, stayLabel: "書き続ける"))
        let options = display.endingQuestion(EndingLoss(candidates: true))
        XCTAssertEqual([options.heading, options.message, options.stayLabel],
                       ["推敲の候補を捨てて終了しますか？", "推敲の候補は、まだ保存していません。", "このまま続ける"])
        XCTAssertEqual(display.endingQuestion(EndingLoss(writing: [.description], candidates: true)).heading,
                       "書きかけを捨てて終了しますか？")
        XCTAssertEqual(display.endingQuestion(EndingLoss(writing: [.moved])),
                       InkuConfirmation(heading: "動かした物を捨てて終了しますか？", message: "動かした物は、まだ残していません。",
                                        runLabel: "捨てて終了", destructive: true, stayLabel: "動かし続ける"))
        let written = display.endingQuestion(EndingLoss(writing: [.description, .moved]))
        XCTAssertEqual([written.heading, written.stayLabel], ["書きかけを捨てて終了しますか？", "このまま続ける"])
        XCTAssertEqual(written.message, "記述の書きかけは、まだ保存していません。\n動かした物は、まだ残していません。")
        let saving = display.endingQuestion(EndingLoss(saving: true))
        XCTAssertEqual([saving.heading, saving.message, saving.stayLabel],
                       ["動かした物を捨てて終了しますか？", "動かした物を保存している途中です。", "このまま続ける"])
        let both = display.endingQuestion(EndingLoss(writing: [.description, .moved], candidates: true, saving: true))
        XCTAssertEqual(both.message.split(separator: "\n").count, 4); XCTAssertEqual(both.stayLabel, "このまま続ける")
        display.preferences.language = "en"
        XCTAssertEqual(display.endingQuestion(EndingLoss(writing: [.description])).heading, "Discard your changes and quit?")
        XCTAssertEqual(display.endingQuestion(EndingLoss(candidates: true)).heading, "Discard the refinement options and quit?")
    }

    func testOneWayOutAsksOnce() {
        let ending = AppEnding(), question = app.display.endingQuestion(EndingLoss(candidates: true))
        var asked = 0, reopened = 0
        func request(_ answer: InkuConfirmation.Answer, _ question: InkuConfirmation?) -> Bool {
            ending.mayEnd(asking: { question }) { _ in
                asked += 1
                // Another request while the question is on screen neither asks nor ends the app under it.
                XCTAssertFalse(ending.mayEnd(asking: { question }) { _ in XCTFail("asked twice"); return .run })
                return answer
            }
        }
        ending.mainWindowOpened { reopened += 1 }
        XCTAssertTrue(request(.stay, nil)); XCTAssertEqual(asked, 0)
        XCTAssertFalse(request(.stay, question)); XCTAssertFalse(request(.stay, question))
        XCTAssertEqual(asked, 2, "staying is asked again the next time"); XCTAssertEqual(reopened, 0)
        XCTAssertTrue(request(.run, question)); XCTAssertEqual(asked, 3)
        // The main window closed with nothing to ask, and the writing is still there.
        XCTAssertFalse(ending.mainWindowClosed())
        XCTAssertFalse(request(.stay, question)); XCTAssertEqual(reopened, 1)
        // Let go at the main window: the end that follows does not ask; the window opened again does.
        ending.mainWindowOpened {}
        ending.letGoNow()
        XCTAssertTrue(ending.mainWindowClosed())
        asked = 0
        XCTAssertTrue(request(.stay, question)); XCTAssertEqual(asked, 0)
        ending.mainWindowOpened {}
        XCTAssertFalse(request(.stay, question)); XCTAssertEqual(asked, 1)
    }

    #if os(macOS)
    func testTheDelegateAnswersAtOnce() {
        let app = app!, delegate = MacAppDelegate()
        XCTAssertEqual(delegate.applicationShouldTerminate(.shared), .terminateNow, "before there is a model")
        delegate.model = app
        app.ending.mainWindowOpened {}
        var asked: [InkuConfirmation] = [], answer = InkuConfirmation.Answer.stay
        delegate.ask = { asked.append($0); return answer }
        XCTAssertEqual(delegate.applicationShouldTerminate(.shared), .terminateNow); XCTAssertEqual(asked, [])
        app.descriptionText = "still writing"
        XCTAssertEqual(delegate.applicationShouldTerminate(.shared), .terminateCancel)
        XCTAssertEqual(asked.map(\.heading), ["書きかけを捨てて終了しますか？"]); XCTAssertEqual(app.descriptionText, "still writing")
        answer = .run
        XCTAssertEqual(delegate.applicationShouldTerminate(.shared), .terminateNow); XCTAssertEqual(asked.count, 2)
    }

    func testReturnStaysInTheDelegatesAlert() {
        let alert = MacEndingAlert.make(app.display.endingQuestion(EndingLoss(writing: [.description])))
        XCTAssertEqual(alert.buttons.map(\.title), ["書き続ける", "捨てて終了"])
        XCTAssertEqual(alert.buttons.map(\.keyEquivalent), ["\r", ""])
        XCTAssertEqual(alert.buttons.map(\.hasDestructiveAction), [false, true])
    }
    #endif
}
