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
}
