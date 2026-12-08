import XCTest
@testable import InkuUI

final class LibraryPageTypingTests: XCTestCase {
    func testFirstKeyReplacesTheNumberWhenTheSelectionWasLost() {
        // The caret was placed after the number again: 1 then 2 gives 21 or 12; only the typed 2 stays.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "21", keys: 1), "2")
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "12", keys: 1), "2")
        // The number was selected: the field already holds the typed character alone.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "2", keys: 1), "2")
    }

    func testLaterKeysAppendToTheNumber() {
        // I-769: on page 1 the first 1 replaced the selected 1 without changing the text; the second 1 gives 11.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "11", keys: 2), "11")
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "12", keys: 2), "12")
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "2", old: "2", new: "21", keys: 2), "21")
    }

    func testChangeWithoutAKeyIsKept() {
        // The iPad's on-screen keyboard passes no key to the field.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "1", new: "12", keys: 0), "12")
    }

    func testEditedTextIsKept() {
        // The reader has already edited: typing appends as usual.
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "2", new: "23", keys: 1), "23")
        XCTAssertEqual(LibraryPageTyping.resolved(shown: "1", old: "", new: "1", keys: 1), "1")
    }
}
