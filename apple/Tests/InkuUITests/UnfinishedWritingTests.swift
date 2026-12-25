import ImageIO
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The cases of `web/src/lib/features/work/unfinished-writing.test.ts`.
@MainActor final class UnfinishedWritingTests: XCTestCase {
    private typealias U = UnfinishedWriting

    func testWhatCountsAsUnsaved() {
        for (name, box, expected) in [
            ("the text the app put there", WritingBox(text: "月", settled: "月"), false),
            ("a rewritten text", WritingBox(text: "月と舟", settled: "月"), true),
            ("a first text in an empty box", WritingBox(text: "月", settled: ""), true),
            ("only the spaces around it changed", WritingBox(text: "\n 月 \n", settled: "月"), false),
            ("an emptied box", WritingBox(text: "  ", settled: "月"), false),
            ("no box at all", WritingBox(), false),
            ("a text being drawn", WritingBox(text: "月と舟", settled: "月", drawing: true), false),
        ] { XCTAssertEqual(box.holdsUnsavedWriting, expected, name) }
        let written = WritingBox(text: "b")
        XCTAssertEqual(U.fields([.picture: written, .batch: written, .folder: WritingBox(text: "b", drawing: true)]), [.batch, .picture])
        XCTAssertEqual(U.fields([.moved: WritingBox(text: "2")]), [.moved])
        XCTAssertEqual(U.fields([.moved: WritingBox()]), [])
    }

    func testWhatEachStepLoses() {
        let all: [WritingField] = [.description, .instructions, .sourceNote, .batch, .picture, .folder]
        XCTAssertEqual(U.lostByOpening(all, imageWork: false, batch: false), [.description, .instructions])
        XCTAssertEqual(U.lostByOpening(all, imageWork: true, batch: false), [.description, .instructions, .sourceNote, .picture])
        XCTAssertEqual(U.lostByOpening(all, imageWork: nil, batch: false), [.description, .instructions, .sourceNote, .picture], "not known yet")
        XCTAssertEqual(U.lostByOpening(all, imageWork: true, batch: true), [.description, .instructions], "the batch tab stays")
        XCTAssertEqual(U.lostByOpening([.moved], imageWork: false, batch: true), [.moved])
        XCTAssertEqual(U.lostByNew(all, tab: .single), [.description, .instructions])
        XCTAssertEqual(U.lostByNew(all, tab: .image), [.instructions, .sourceNote, .picture])
        XCTAssertEqual(U.lostByNew(all, tab: .batch), [.instructions, .batch])
        XCTAssertEqual(U.lostByNew(all, tab: .folder), [.instructions, .folder])
        for tab in ["describe", "batch_text", "batch_image", "image"] {
            XCTAssertEqual(U.lostByNew([.title, .moved], tab: .init(drawTab: tab)), [.moved], tab)
        }
        for run in [U.StartedRun.demo, .batch, .folder, .fork] { XCTAssertEqual(U.lostByRun(all, run), [.instructions]) }
        XCTAssertEqual(U.lostByRun(all, .batchAgain), [.instructions, .batch])
        XCTAssertEqual(U.lostByRun(all, .newInstructions), [.description, .instructions])
        XCTAssertEqual(U.lostByRun([.description, .instructions, .moved], .draw), [.moved])
        for run in U.StartedRun.allCases { XCTAssertTrue(U.lostByRun([.title, .moved], run).contains(.moved)) }
    }

    func testClosingTheEditorOffersTheDraftWhereOneCanBeKept() {
        func ask(_ value: String = "edited", opened: String = "saved", draft: String? = nil, can: Bool = true) -> U.EditorQuestion {
            U.editorClose(value: value, opened: opened, draft: draft, canKeepDraft: can)
        }
        XCTAssertEqual(ask(), .discardOrDraft)
        XCTAssertEqual(ask(can: false), .discard)
        XCTAssertEqual(ask(" saved\n"), .none)
        XCTAssertEqual(ask(draft: "edited"), .none)
        XCTAssertEqual(ask(draft: "older"), .discardOrDraft)
        XCTAssertEqual(ask("", opened: ""), .none)
    }

    func testTheQuestionNamesWhatGoes() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertEqual(display.leaveWritingMessage([.description, .instructions]), "記述・指示書の書きかけは、まだ保存していません。")
        XCTAssertEqual(display.leaveWritingMessage([.picture]), "選んだ画像は、まだ描いていません。")
        XCTAssertEqual(display.leaveWritingMessage([.sourceNote, .picture]), "来歴の書きかけは、まだ保存していません。\n選んだ画像は、まだ描いていません。")
        XCTAssertEqual(display.leaveWritingMessage([.moved]), "動かした物は、まだ残していません。")
        XCTAssertEqual(display.lossByGoingOn([]), [])
        XCTAssertEqual(display.lossByGoingOn([.moved]).last, "続けると、動かした物は元に戻ります。")
        XCTAssertEqual(display.lossByGoingOn([.description, .moved]).last, "続けると、書きかけは消えます。")
        func asked(_ lost: [WritingField], _ step: U.Step) -> [String] {
            let question = display.leaveQuestion(lost, step)
            return [question.heading, question.runLabel, question.cancelLabel]
        }
        XCTAssertEqual(asked([.moved], .open), ["動かした物を捨てて移りますか？", "捨てて移る", "動かし続ける"])
        XCTAssertEqual(asked([.moved], .new), ["動かした物を捨てて新しく始めますか？", "捨てて始める", "動かし続ける"])
        XCTAssertEqual(asked([.description], .open), ["書きかけを捨てて移りますか？", "捨てて移る", "書き続ける"])
        XCTAssertEqual(asked([.description, .moved], .open), ["書きかけを捨てて移りますか？", "捨てて移る", "このまま続ける"])
        XCTAssertEqual(asked([.description], .replace), ["書きかけを捨てて入れ替えますか？", "捨てて入れ替える", "書き続ける"])
        XCTAssertEqual(display.leaveQuestion([.description, .moved], .open).message.split(separator: "\n").count, 2)
        display.preferences.language = "en"
        XCTAssertEqual(display.leaveWritingMessage([.description, .instructions]), "Not saved yet: Description, Instructions.")
        XCTAssertEqual(asked([.moved], .open), ["Discard the moves and open the other work?", "Discard and open", "Keep moving things"])
    }
}

/// What each entrance of the window asks, and what staying leaves. No drawing starts here.
@MainActor final class LeavingQuestionTests: XCTestCase {
    private static let ddl = "place one blue circle at horizontal 0.5, vertical 0.5."
    private var root: URL!
    private var app: AppModel!
    private var work: SavedWork!
    private var asked: [InkuConfirmation] = []

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("leaving-\(UUID())")
        app = try await WritingFixture.app(root: root, transport: WritingFixture())
        app.display.preferences.language = "ja"
        app.descriptionText = "a red circle"
        await app.generate()
        work = try XCTUnwrap(app.selectedWork)
    }
    override func tearDown() async throws { app = nil; try? FileManager.default.removeItem(at: root) }

    /// Runs one step and gives each question it asks this answer.
    private func press<T: Sendable>(_ answer: InkuConfirmation.Answer, _ step: @escaping @MainActor () async -> T) async -> T {
        asked = []
        let app = app!
        let answering = Task { @MainActor in
            while !Task.isCancelled {
                for confirmer in [app.windowConfirmer, app.editorConfirmer] where confirmer.isAsking {
                    asked.append(confirmer.question!); confirmer.answer(answer)
                }
                try? await Task.sleep(for: .milliseconds(2))
            }
        }
        let value = await step()
        answering.cancel(); _ = await answering.value
        return value
    }
    private func write() { app.descriptionText = "still writing"; app.setDdlBoxText(Self.ddl, for: work) }
    private func picture() { app.setImageInput(PreparedImageInput.fixture, fileName: "a.jpg", automaticProvenance: "auto") }

    func testNothingIsAskedWithoutWriting() async {
        let work = work!, app = app!
        for step in [{ await app.openWorkForAuthor(work, then: {}) }, { await app.mayStartNew() }, { await app.mayStart(.fork) },
                     { await app.mayStart(.demo) }, { await app.mayStart(.batch) }, { await app.mayStart(.batchAgain) },
                     { await app.mayReplaceBatchText() }, { await app.askBeforeDrawing(fromPicture: false) == .draw }] as [@MainActor () async -> Bool] {
            let goes = await press(.stay, step)
            XCTAssertTrue(goes); XCTAssertEqual(asked, [])
        }
    }

    func testStayingLeavesTheWorkAndTheWords() async throws {
        let app = app!, first = work!
        app.descriptionText = "a blue circle"
        await app.generate()
        work = try XCTUnwrap(app.selectedWork)
        write()
        var steps = 0
        let stayed = await press(.stay) { await app.openWorkForAuthor(first, leaving: { steps += 1 }) { steps += 1 } }
        XCTAssertFalse(stayed); XCTAssertEqual(steps, 0)
        XCTAssertEqual(asked.map(\.heading), ["書きかけを捨てて移りますか？"])
        XCTAssertEqual(asked.first?.stayLabel, "書き続ける")
        XCTAssertEqual(app.selectedWorkID, work.id)
        XCTAssertEqual(app.descriptionText, "still writing"); XCTAssertEqual(app.ddlBoxText(for: work), Self.ddl)
        let went = await press(.run) { await app.openWorkForAuthor(first, leaving: { steps += 1 }) { steps += 1 } }
        XCTAssertTrue(went); XCTAssertEqual(steps, 2); XCTAssertEqual(asked.count, 1)
        // Looking on through the works asks no more.
        let next = work!
        let on = await press(.stay) { await app.openWorkForAuthor(next, then: {}) }
        XCTAssertTrue(on); XCTAssertEqual(asked, [])
    }

    func testAPictureIsAskedAboutOnlyWhereAPicturesWorkTakesItsTab() async {
        let app = app!, work = work!
        picture()
        let opened = await press(.stay) { await app.openWorkForAuthor(work, then: {}) }
        XCTAssertTrue(opened); XCTAssertEqual(asked, [])
        XCTAssertEqual(app.unfinishedWriting(), [.picture])
        app.activeDrawTab = "image"
        let new = await press(.stay) { await app.mayStartNew() }
        XCTAssertFalse(new); XCTAssertEqual(asked.count, 1)
    }

    func testEachStartAsksOnceAboutWhatItReplaces() async {
        let app = app!
        write()
        let starts: [(UnfinishedWriting.StartedRun, Int)] = [(.draw, 0), (.fork, 1), (.demo, 1), (.batch, 1), (.batchAgain, 1), (.folder, 1)]
        for (run, questions) in starts {
            let goes = await press(.stay) { await app.mayStart(run) }
            XCTAssertEqual(goes, questions == 0, "\(run)")
            XCTAssertEqual(asked.map(\.heading), Array(repeating: "書きかけを捨てて新しく始めますか？", count: questions), "\(run)")
        }
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
    }

    func testEditedInstructionsCanBeDrawnInstead() async {
        let app = app!
        write()
        for (answer, start) in [(.stay, .stay), (.secondary, .instructions), (.run, .draw)] as [(InkuConfirmation.Answer, AppModel.DrawStart)] {
            let result = await press(answer) { await app.askBeforeDrawing(fromPicture: false) }
            XCTAssertEqual(result, start)
            XCTAssertEqual(asked.map(\.heading), ["編集した指示書"])
            XCTAssertEqual(asked.first?.secondaryLabel, "指示書から描画")
        }
        app.ddlBoxRangeBlocked = true
        _ = await press(.stay) { await app.askBeforeDrawing(fromPicture: false) }
        XCTAssertNil(asked.first?.secondaryLabel, "instructions that cannot be drawn are not offered")
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
    }

    func testTheNoticeAboutPicturesIsTheSameQuestion() async {
        let app = app!
        write()
        app.imageWarningAcknowledged = false
        let stayed = await press(.stay) { await app.askBeforeDrawing(fromPicture: true) }
        XCTAssertEqual(stayed, .stay); XCTAssertFalse(app.imageWarningAcknowledged)
        XCTAssertEqual(asked.map(\.heading), ["画像のアップロード"])
        XCTAssertTrue(asked[0].message.contains("指示書の編集結果が失われます"))
        let folder = await press(.run) { await app.mayStartFolder() }
        XCTAssertTrue(folder); XCTAssertEqual(asked.map(\.heading), ["画像のアップロード"])
        XCTAssertTrue(asked[0].message.contains("続けると、書きかけは消えます。")); XCTAssertTrue(app.imageWarningAcknowledged)
        _ = await press(.stay) { await app.mayStartFolder() }
        XCTAssertEqual(asked.map(\.heading), ["書きかけを捨てて新しく始めますか？"])
    }

    func testTheWindowOfNewInstructionsAsksOnce() async {
        let app = app!
        write()
        var papers: [[WritingField]] = []
        app.canvasFitChoiceHandler = { papers.append($0.losing); return .cancel }
        let stayed = await press(.stay) { await app.drawNewDDLForAuthor(Self.ddl, imported: nil, placementDraft: nil, writing: .newInstructions) }
        XCTAssertFalse(stayed); XCTAssertEqual(asked.count, 1); XCTAssertTrue(papers.isEmpty)
        // With a question about the paper, that one names the writing.
        let other = await press(.stay) { await app.drawNewDDLForAuthor("Aspect ratio 16:9. " + Self.ddl, imported: nil, placementDraft: nil, writing: .newInstructions) }
        XCTAssertFalse(other)
        XCTAssertEqual(papers, [[.description, .instructions]]); XCTAssertEqual(asked, [])
        XCTAssertEqual(app.unfinishedWriting(), [.description, .instructions])
        XCTAssertEqual(app.selectedWorkID, work.id)
    }

    func testAPastBatchAndTheBatchsStart() async {
        let app = app!, work = work!
        let automation = AutomationModel()
        await automation.connect(app: app)
        automation.batchText = "a circle\na square"
        let stayed = await press(.stay) { await app.mayReplaceBatchText() }
        XCTAssertFalse(stayed)
        XCTAssertEqual(asked.map(\.heading), ["書きかけを捨てて入れ替えますか？"])
        XCTAssertEqual(automation.batchText, "a circle\na square")
        // What the author let go does not stay behind the batch's pictures.
        write()
        app.activeDrawTab = "batch_text"
        try? await app.selectSharedDrawingModel("fixture:model")
        app.selectDrawRoute("stages"); app.sketchMode = "off"; app.catalogMode = "fixed"
        await automation.startBatch(app: app)
        XCTAssertEqual(app.unfinishedWriting(), [.description])
        XCTAssertEqual(app.ddlBoxText(for: work), work.ddl)
    }

    /// Failure: what was moved goes without a word, is asked about twice, or a drawing that keeps the boxes blames the writing.
    func testMovedThingsAreAskedAboutAtEveryStep() async {
        let app = app!, work = work!
        // Nothing here moves a thing: only the count is given.
        app.writingSources[.moved] = { WritingBox(text: "1") }
        let steps: [(String, @MainActor () async -> Bool)] = [
            ("動かした物を捨てて移りますか？", { await app.openWorkForAuthor(work, then: {}) }),
            ("動かした物を捨てて移りますか？", { await app.mayLeaveMoves(for: work.id) }),
            ("動かした物を捨てて新しく始めますか？", { await app.mayStartNew() }),
            ("動かした物を捨てて新しく始めますか？", { await app.askBeforeDrawing(fromPicture: false) == .draw }),
            ("動かした物を捨てて新しく始めますか？", { await app.mayStart(.fork) }), ("動かした物を捨てて新しく始めますか？", { await app.mayStart(.demo) }),
            ("動かした物を捨てて新しく始めますか？", { await app.mayStart(.batch) }), ("動かした物を捨てて新しく始めますか？", { await app.mayStart(.batchAgain) }),
        ]
        for (heading, step) in steps {
            for (answer, goes) in [(InkuConfirmation.Answer.stay, false), (.run, true)] {
                let went = await press(answer, step)
                XCTAssertEqual(went, goes, heading)
                XCTAssertEqual(asked.map(\.heading), [heading]); XCTAssertEqual(asked.first?.stayLabel, "動かし続ける")
                XCTAssertEqual(asked.first?.message, "動かした物は、まだ残していません。")
            }
        }
        // A past batch replaces its box only.
        let batch = await press(.stay) { await app.mayReplaceBatchText() }
        XCTAssertTrue(batch); XCTAssertEqual(asked, [])

        write()
        _ = await press(.stay) { await app.openWorkForAuthor(work, then: {}) }
        XCTAssertEqual(asked.map(\.heading), ["書きかけを捨てて移りますか？"]); XCTAssertEqual(asked.first?.stayLabel, "このまま続ける")
        XCTAssertEqual(asked.first?.message, "記述・指示書の書きかけは、まだ保存していません。\n動かした物は、まだ残していません。")
        _ = await press(.stay) { await app.askBeforeDrawing(fromPicture: false) }
        XCTAssertEqual(asked.map(\.heading), ["編集した指示書"]); XCTAssertTrue(asked[0].message.hasSuffix("動かした物は、まだ残していません。"))
        // Replacing the database leaves the boxes: only the moves are named, in the question asked there anyway.
        XCTAssertEqual(app.display.lossByGoingOn(app.lostByRestoring), ["動かした物は、まだ残していません。", "続けると、動かした物は元に戻ります。"])
        app.writingSources[.moved] = nil
        XCTAssertEqual(app.lostByRestoring, [])
    }

    func testTheIPhoneIsNotAsked() async {
        let app = app!, work = work!
        write()
        app.usesDrawDefaults = true
        let goes = await press(.stay) {
            let new = await app.mayStartNew(), demo = await app.mayStart(.demo), draw = await app.askBeforeDrawing(fromPicture: false)
            let open = await app.openWorkForAuthor(work, then: {})
            return new && demo && draw == .draw && open
        }
        XCTAssertTrue(goes); XCTAssertEqual(asked, [])
    }
}

private extension PreparedImageInput {
    static var fixture: PreparedImageInput {
        let context = CGContext(data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 0,
                                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        let data = NSMutableData()
        let destination = CGImageDestinationCreateWithData(data, "public.jpeg" as CFString, 1, nil)!
        CGImageDestinationAddImage(destination, context.makeImage()!, nil)
        CGImageDestinationFinalize(destination)
        return try! ImageInput.prepare(data as Data)
    }
}
