import SwiftUI
import XCTest
@testable import InkuUI

@MainActor final class InkuConfirmationTests: XCTestCase {
    private let question = InkuConfirmation(heading: "書きかけを捨てて閉じますか？", message: "一\n二", runLabel: "捨てて閉じる",
                                            destructive: true, stayLabel: "書き続ける", secondaryLabel: "下書きを保存して閉じる")

    private func asking(_ confirmer: InkuConfirmer) async -> Task<InkuConfirmation.Answer, Never> {
        let task = Task { await confirmer.ask(question) }
        for _ in 0..<100 where !confirmer.isAsking { await Task.yield() }
        return task
    }

    func testOneQuestionTakesOneAnswer() async {
        let confirmer = InkuConfirmer()
        let first = await asking(confirmer)
        let second = await confirmer.ask(question)
        XCTAssertEqual(second, .stay, "a second question at the same time is not shown")
        confirmer.closed()
        confirmer.answer(.run)
        confirmer.answer(.stay)
        let answer = await first.value
        XCTAssertEqual(answer, .run, "a button that reports itself after the window closed is the answer")
        XCTAssertFalse(confirmer.isAsking)
    }

    func testAWindowClosedWithoutAButtonStays() async {
        let confirmer = InkuConfirmer()
        let task = await asking(confirmer)
        confirmer.closed()
        let answer = await task.value
        XCTAssertEqual(answer, .stay)
    }

    #if os(macOS)
    /// Failure: Return or Escape goes on and loses the writing, or a button gives another's answer.
    func testReturnAndEscapeStayAndEachButtonGivesItsAnswer() async throws {
        let confirmer = InkuConfirmer()
        let window = NSWindow(contentRect: CGRect(x: -5000, y: -5000, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: Color.clear.frame(width: 300, height: 200).inkuConfirmation(confirmer, display: DisplaySettings()))
        window.orderFront(nil)
        defer { window.close() }
        for (press, expected) in [("\r", InkuConfirmation.Answer.stay), ("\u{1b}", .stay), ("書き続ける", .stay), ("捨てて閉じる", .run), ("下書きを保存して閉じる", .secondary)] {
            let task = await asking(confirmer)
            let sheet = try await sheet(of: window)
            if press.count == 1 {
                let event = try XCTUnwrap(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: sheet.windowNumber,
                                                           context: nil, characters: press, charactersIgnoringModifiers: press, isARepeat: false,
                                                           keyCode: press == "\r" ? 36 : 53))
                NSApplication.shared.sendEvent(event)
            } else {
                try XCTUnwrap(buttons(in: sheet).first { $0.title == press }).performClick(nil)
            }
            for _ in 0..<200 where confirmer.isAsking { try await Task.sleep(for: .milliseconds(10)) }
            XCTAssertFalse(confirmer.isAsking, press.debugDescription)
            confirmer.answer(.stay)
            let answer = await task.value
            XCTAssertEqual(answer, expected, press.debugDescription)
        }
    }

    /// Failure: a question asked in answer to another is not shown, or shows the words of the one before.
    func testAQuestionRightAfterAnotherIsShown() async throws {
        let confirmer = InkuConfirmer()
        let window = NSWindow(contentRect: CGRect(x: -5000, y: -5000, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: Color.clear.frame(width: 300, height: 200).inkuConfirmation(confirmer, display: DisplaySettings()))
        window.orderFront(nil)
        defer { window.close() }
        var next = question
        next.runLabel = "次へ"
        let both = Task { [question] in [await confirmer.ask(question), await confirmer.ask(next)] }
        for label in ["捨てて閉じる", "次へ"] {
            var pressed = false
            for _ in 0..<300 where !pressed {
                if let sheet = window.attachedSheet, let button = buttons(in: sheet).first(where: { $0.title == label }) {
                    button.performClick(nil); pressed = true
                } else { try await Task.sleep(for: .milliseconds(10)) }
            }
            XCTAssertTrue(pressed, label)
        }
        confirmer.answer(.stay)
        let answers = await both.value
        XCTAssertEqual(answers, [.run, .run])
    }

    private func sheet(of window: NSWindow) async throws -> NSWindow {
        for _ in 0..<300 {
            if let sheet = window.attachedSheet, !buttons(in: sheet).isEmpty { return sheet }
            try await Task.sleep(for: .milliseconds(10))
        }
        return try XCTUnwrap(window.attachedSheet, "the question was not shown")
    }

    private func buttons(in window: NSWindow) -> [NSButton] {
        func all(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(all) }
        return window.contentView.map(all)?.compactMap { $0 as? NSButton } ?? []
    }
    #endif
}
