import XCTest
@testable import InkuUI

final class LibraryPageTypingTests: XCTestCase {
    func testTypedCharacterReplacesTheNumberWhenTheSelectionWasLost() {
        // The caret was placed after the number again: 1 then 2 gives 21 or 12; only the typed 2 stays.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "21"), "2")
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "12"), "2")
        // The number was selected: the field already holds the typed character alone.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "2"), "2")
        // The reader has already edited: typing appends as usual.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "2", new: "23"), "23")
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "", new: "1"), "1")
    }
}
