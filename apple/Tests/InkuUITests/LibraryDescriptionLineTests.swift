import XCTest
@testable import InkuUI

/// Web `historyDescriptionLine.ts` (Build 1579, library-description-line-and-numbers.test.ts): a folded library
/// description shows the characters up to the first `\r?\n`, and "…" is owed to a second line only when something
/// other than blank lines follows.
final class LibraryDescriptionLineTests: XCTestCase {
    private func split(_ text: String) -> [String] {
        let line = LibraryDescriptionLine.split(text)
        return [line.firstLine, line.hasMoreLines ? "more" : "one"]
    }

    func testFirstLineFollowsTheWeb() {
        XCTAssertEqual(split("one line"), ["one line", "one"])
        XCTAssertEqual(split("first\nsecond"), ["first", "more"])
        // "\r\n" is one Swift Character; the line still ends before its "\r", as the Web's /\r?\n/ finds it.
        XCTAssertEqual(split("first\r\nsecond"), ["first", "more"])
        // Trailing blank lines are not a second line: "…" would open the same text.
        XCTAssertEqual(split("first\n  \n"), ["first", "one"])
        XCTAssertEqual(split("first\r\n\u{3000}\r\n\u{FEFF}"), ["first", "one"])
        // A lone "\r" is not a line break on the Web either.
        XCTAssertEqual(split("first\rsecond"), ["first\rsecond", "one"])
        XCTAssertEqual(split("\nsecond"), ["", "more"])
        XCTAssertEqual(split(""), ["", "one"])
        XCTAssertEqual(split("春の海\nひねもす"), ["春の海", "more"])
    }
}
