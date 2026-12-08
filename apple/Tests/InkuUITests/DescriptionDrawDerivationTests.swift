import XCTest
@testable import InkuUI

/// Web `derivation.ts` `submitDerivationKind` and its caller in `features/work/state.svelte.ts` `submit`, row by row.
final class DescriptionDrawDerivationTests: XCTestCase {
    private func kind(parent: Bool = true, fork: Bool = false, _ description: String, _ source: String?) -> String {
        DescriptionDrawDerivation.kind(hasParent: parent, fork: fork, description: description, parentSource: source)
    }

    func testWebTable() {
        XCTAssertEqual(kind(parent: false, "雪", "雪"), "new")
        XCTAssertEqual(kind(parent: false, "雨", "雪"), "new")
        XCTAssertEqual(kind(parent: false, fork: true, "雪", "雪"), "new")
        XCTAssertEqual(kind("雪", "雪"), "replay")
        XCTAssertEqual(kind("雨", "雪"), "description_edit")
        XCTAssertEqual(kind(fork: true, "雪", "雪"), "description_edit")
        XCTAssertEqual(kind(fork: true, "雨", "雪"), "description_edit")
        // No shown source: Web compares the input with itself.
        XCTAssertEqual(kind("雪", nil), "replay")
    }

    func testOnlyTheEdgesAreTrimmedAsWebTrimBatchWhitespace() {
        XCTAssertEqual(kind(" \u{3000}雪\n\t", "雪"), "replay")
        XCTAssertEqual(kind("\u{FEFF}雪\u{00A0}", "\u{2028}雪\u{0085}"), "replay")
        XCTAssertEqual(kind("雪 の 朝", "雪の朝"), "description_edit")
        // U+200B is not in Web's EDGE_WHITESPACE.
        XCTAssertEqual(kind("\u{200B}雪", "雪"), "description_edit")
    }
}
