import XCTest
@testable import InkuUI

/// Web HistoryManager.svelte `isBatchLineLabel` (Build 1583, library-thumb-card-and-segments.test.ts): a thumbnail
/// card leaves out a batch line's bare "#12" label, which repeats the number on its image, and keeps the others.
final class LibraryCardLabelTests: XCTestCase {
    func testTheBatchLineMarkIsHidden() {
        XCTAssertNil(LibraryCardLabel.shown("#12"))
        XCTAssertNil(LibraryCardLabel.shown("#3"))
        XCTAssertNil(LibraryCardLabel.shown("#0"))
        XCTAssertTrue(LibraryCardLabel.isBatchLine("#12"))
    }

    func testOtherLabelsStay() {
        XCTAssertEqual(LibraryCardLabel.shown("[demo]"), "[demo]")
        XCTAssertEqual(LibraryCardLabel.shown("DDL"), "DDL")
        XCTAssertEqual(LibraryCardLabel.shown("#"), "#")
        XCTAssertEqual(LibraryCardLabel.shown("#a"), "#a")
        XCTAssertEqual(LibraryCardLabel.shown("#12a"), "#12a")
        XCTAssertEqual(LibraryCardLabel.shown("#12 note"), "#12 note", "only the bare mark is hidden")
        XCTAssertEqual(LibraryCardLabel.shown(" #12"), " #12")
        XCTAssertEqual(LibraryCardLabel.shown("#12\n"), "#12\n", "the Web's `$` does not stop before a final line break")
        // The Web's `\d` reads ASCII digits only.
        XCTAssertEqual(LibraryCardLabel.shown("#１２"), "#１２")
        XCTAssertEqual(LibraryCardLabel.shown("#٣"), "#٣")
    }

    func testNoLabelShowsNothing() {
        XCTAssertNil(LibraryCardLabel.shown(nil))
        XCTAssertNil(LibraryCardLabel.shown(""))
    }
}
