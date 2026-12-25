import SwiftUI
import XCTest
@testable import InkuUI

@MainActor final class InkuFieldControlsTests: XCTestCase {
    private struct Refused: LocalizedError { var errorDescription: String? { "保存できませんでした" } }

    private func entry(_ value: Int?, _ range: ClosedRange<Int> = 1...100, step: Int = 1, allowsEmpty: Bool = false) -> InkuNumberEntry {
        InkuNumberEntry(value: value, rule: InkuNumberRule(range: range, step: step, allowsEmpty: allowsEmpty))
    }

    func testReturnTakesTheTypedNumberOnce() async {
        let field = entry(5)
        var saved: [Int?] = []
        field.type("4")
        field.type("42")
        XCTAssertEqual(saved, [], "typing alone saves nothing")
        await field.commit { saved.append($0) }
        XCTAssertEqual(saved, [42])
        XCTAssertEqual(field.value, 42)
        await field.commit { saved.append($0) }
        XCTAssertEqual(saved, [42], "the same number is not saved again")
    }

    /// Web `change`: leaving the field takes what was typed, once; an untouched one, or one just taken, saves nothing.
    func testLeavingTheFieldTakesTheTypedNumberOnce() async {
        let field = entry(5)
        var saved: [Int?] = []
        await field.leave { saved.append($0) }
        field.type("42")
        await field.leave { saved.append($0) }
        await field.leave { saved.append($0) }
        XCTAssertEqual(saved, [42])
        field.type("7")
        await field.commit { _ in throw Refused() }
        await field.leave { saved.append($0) }
        XCTAssertEqual(saved, [42], "a refused save is not repeated by leaving")
        field.type("500")
        await field.leave { saved.append($0) }
        XCTAssertEqual(field.text, "500")
        XCTAssertEqual(field.reason, .problem(.outOfRange))
        let open = entry(5, allowsEmpty: true)
        open.type("")
        await open.leave { saved.append($0) }
        XCTAssertEqual(saved, [42], "a field with its own Save button takes nothing when left")
    }

    func testATextThatIsNotTakenStaysWithItsReason() async {
        let field = entry(5)
        for (typed, problem) in [("0", InkuNumberRule.Problem.outOfRange), ("101", .outOfRange), ("99999999999999999999", .outOfRange),
                                 ("", .notANumber), ("abc", .notANumber), ("1.5", .notANumber), ("1,2", .notANumber)] {
            field.type(typed)
            await field.commit { _ in XCTFail("saved \(typed)") }
            XCTAssertEqual(field.text, typed)
            XCTAssertEqual(field.value, 5)
            XCTAssertEqual(field.reason, .problem(problem), typed)
        }
        field.type("7")
        XCTAssertNil(field.reason, "typing again clears the reason")
    }

    func testAnEmptyFieldIsUnsetOnlyWhereAllowed() async {
        let field = entry(5, allowsEmpty: true)
        var saved: [Int?] = []
        field.type(" ")
        await field.commit { saved.append($0) }
        XCTAssertEqual(saved, [nil])
        XCTAssertNil(field.value)
        XCTAssertEqual(field.text, "")
        XCTAssertNil(field.reason)
        await field.step(by: 1) { saved.append($0) }
        XCTAssertEqual(saved, [nil, 1], "from an unset number, the least")
    }

    func testAFailedSaveKeepsTheTextAndCanBeTriedAgain() async {
        let field = entry(5)
        field.type("8")
        await field.commit { _ in throw Refused() }
        XCTAssertEqual(field.text, "8")
        XCTAssertEqual(field.value, 5)
        XCTAssertEqual(field.reason, .failure("保存できませんでした"))
        await field.commit { _ in }
        XCTAssertEqual(field.value, 8)
        XCTAssertNil(field.reason)
    }

    func testStepsStayInTheRangeAndStartFromTheTypedNumber() async {
        let field = entry(5, step: 10)
        await field.step(by: 1) { _ in }
        XCTAssertEqual(field.value, 15)
        field.type("95")
        await field.step(by: 1) { _ in }
        XCTAssertEqual(field.value, 100)
        XCTAssertFalse(field.canStep(by: 1))
        XCTAssertTrue(field.canStep(by: -1))
        field.type("500")
        XCTAssertFalse(field.canStep(by: 1))
        await field.step(by: -1) { _ in }
        XCTAssertEqual(field.value, 100)
        field.type("1")
        XCTAssertFalse(field.canStep(by: -1))
    }

    /// Failure: two quick presses save out of order, or the second starts from the first number.
    func testQuickStepsEndAtTheLastNumber() async {
        let field = entry(5)
        var saved: [Int?] = []
        let save: InkuNumberEntry.Save = { number in
            try? await Task.sleep(for: .milliseconds(number == 6 ? 30 : 1))
            saved.append(number)
        }
        let first = Task { await field.step(by: 1, save) }
        await Task.yield()
        let second = Task { await field.step(by: 1, save) }
        let third = Task { await field.step(by: 1, save) }
        await first.value; await second.value; await third.value
        XCTAssertEqual(saved.last, 8)
        XCTAssertEqual(field.value, 8)
        XCTAssertEqual(field.text, "8")
    }

    func testAChangeElsewhereLeavesTypedTextAlone() {
        let field = entry(5)
        field.show(9)
        XCTAssertEqual(field.text, "9")
        field.type("12")
        field.show(20)
        XCTAssertEqual(field.text, "12")
        XCTAssertEqual(field.value, 20)
    }

    func testThousandsAndTheReasonSentence() async {
        let field = entry(1500, 1...36500)
        XCTAssertEqual(field.text, "1,500")
        field.type("2,000")
        await field.commit { _ in }
        XCTAssertEqual(field.value, 2000)
        let display = DisplaySettings()
        let rule = InkuNumberRule(range: 1...36500), open = InkuNumberRule(range: 1...36500, allowsEmpty: true)
        XCTAssertEqual(InkuNumberField.rangeSentence(rule, display: display), "1〜36,500 の整数を入れてください。")
        display.preferences.language = "en"
        XCTAssertEqual(InkuNumberField.rangeSentence(rule, display: display), "Enter a whole number from 1 to 36,500.")
        XCTAssertEqual(InkuNumberField.rangeSentence(open, display: display), "Enter a whole number from 1 to 36,500, or leave the field blank.")
        XCTAssertEqual(InkuNumberField.stepName("Interval", direction: 1, display: display), "Increase Interval")
        display.preferences.language = "ja"
        XCTAssertEqual(InkuNumberField.stepName("間隔", direction: -1, display: display), "間隔を減らす")
    }

    #if os(macOS)
    func testLeavingTheFieldOnScreenSaves() async throws {
        var saved: [Int?] = []
        let window = NSWindow(contentRect: CGRect(x: -5000, y: -5000, width: 300, height: 100), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: InkuNumberField(display: DisplaySettings(), label: "間隔", value: 5, rule: InkuNumberRule(range: 1...100)) { saved.append($0) })
        window.orderFront(nil)
        defer { window.close() }
        try await Task.sleep(for: .milliseconds(100))
        func all(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(all) }
        let field = try XCTUnwrap(window.contentView.map(all)?.compactMap { $0 as? NSTextField }.first { $0.isEditable })
        XCTAssertTrue(window.makeFirstResponder(field))
        try await Task.sleep(for: .milliseconds(100))
        let editor = try XCTUnwrap(field.currentEditor() as? NSTextView)
        editor.selectAll(nil)
        editor.insertText("42", replacementRange: editor.selectedRange())
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertEqual(saved, [])
        window.makeFirstResponder(nil)
        for _ in 0..<100 where saved.isEmpty { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertEqual(saved, [42])
    }

    /// Web `.close-btn`: a 30 square, whatever the sheet around it.
    func testTheCloseButtonIsAThirtySquareWithItsName() {
        let button = InkuCloseButton(label: "設定を閉じる") {}
        XCTAssertEqual(NSHostingView(rootView: button).fittingSize, NSSize(width: 30, height: 30))
        XCTAssertEqual(button.label, "設定を閉じる")
    }
    #endif
}
