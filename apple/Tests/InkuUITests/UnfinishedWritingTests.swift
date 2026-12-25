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
