import XCTest
@testable import InkuUI

final class ScoreDisplayTests: XCTestCase {
    /// The shown score must be what it was: the same line count and the same colouring for each scheme,
    /// and a changed score must not keep the old colouring.
    func testScoreDisplayMatchesDirectHighlighting() {
        let first = "{\n  \"a\": 1,\n  \"b\": [true, null]\n}"
        var display = ScoreDisplay(text: first)
        XCTAssertEqual(display.lineCount, 4)
        display.prepare(dark: false)
        XCTAssertEqual(display.highlighted(dark: false), JSONHighlight.attributed(first, dark: false))
        XCTAssertEqual(display.highlighted(dark: true), JSONHighlight.attributed(first, dark: true))
        let second = "{\n  \"c\": \"x\"\n}"
        var next = ScoreDisplay(text: second)
        next.prepare(dark: true)
        XCTAssertEqual(next.lineCount, 3)
        XCTAssertEqual(next.highlighted(dark: true), JSONHighlight.attributed(second, dark: true))
        XCTAssertNotEqual(next.highlighted(dark: true), display.highlighted(dark: true))
    }

    /// iOS (2026-12-09 A3): the score is shown a line at a time, coloured as the whole text colours that line, and its
    /// rows are as wide as the line with the most columns (a wide character counting two).
    func testScoreLinesMatchTheWholeColouring() {
        let text = "{\n  \"key\": \"値の文\",\n  \"number_with_longer_name\": 12,\n  \"b\": [true, null]\n}"
        var display = ScoreDisplay(text: text)
        XCTAssertEqual(display.lineCount, 5)
        display.prepare(dark: true, byLine: true)
        let lines = display.highlightedLines(dark: true)
        XCTAssertEqual(lines.count, 5)
        var joined = AttributedString()
        for (index, line) in lines.enumerated() {
            if index > 0 { joined.append(AttributedString("\n")) }
            joined.append(line)
        }
        XCTAssertEqual(joined, JSONHighlight.attributed(text, dark: true))
        XCTAssertEqual(display.widestLine, "  \"number_with_longer_name\": 12,")
        XCTAssertEqual(ScoreDisplay.columns("値の文"), 6)
        XCTAssertEqual(ScoreDisplay(text: "ab\n値値").widestLine, "値値")
    }
}
