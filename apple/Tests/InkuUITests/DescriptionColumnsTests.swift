import XCTest
@testable import InkuUI

/// Web `history-manager-description-mode.test.ts`: the rules of the columns and the timeline.
final class DescriptionColumnsTests: XCTestCase {
    private func entry(_ id: String, _ at: Int64, form: String? = nil, model: String? = nil) -> DescriptionEntry {
        DescriptionEntry(id: id, at: at, form: form, model: model)
    }

    func testFormColumnsStandInTableOrderOtherFormsAfterAndNoRecordLast() {
        let known = ["first", "second", "third"]
        let items = [entry("c", 3, form: "second"), entry("a", 2, form: "first"), entry("n", 1),
                     entry("k", 4, form: "first"), entry("z", 0, form: "a_form_from_a_newer_core"),
                     entry("y", 5, form: "a_form_before_it")]
        let columns = DescriptionColumns.byForm(items, knownForms: known)
        XCTAssertEqual(columns.map(\.key), ["first", "second", "a_form_before_it", "a_form_from_a_newer_core", nil])
        XCTAssertEqual(columns[0].ids, ["a", "k"])
        XCTAssertEqual(columns[4].ids, ["n"])
    }

    func testModelColumnsMostWorksFirstEqualCountsByTextNoRecordLastOldestFirstInside() {
        let items = [entry("a", 5, model: "m-b"), entry("b", 1, model: "m-b"), entry("c", 3, model: "m-a"),
                     entry("d", 2, model: "m-z"), entry("e", 4, model: " "), entry("f", 6, model: nil), entry("g", 7)]
        let columns = DescriptionColumns.byModel(items)
        XCTAssertEqual(columns.map(\.key), ["m-b", "m-a", "m-z", nil])
        XCTAssertEqual(columns[0].ids, ["b", "a"])
        XCTAssertEqual(columns[3].ids, ["e", "f", "g"])
    }

    func testTimelineIsNewestFirstAndEqualTimesGoById() {
        XCTAssertEqual(DescriptionColumns.timeline([entry("y", 2), entry("x", 2), entry("z", 9)]), ["z", "x", "y"])
    }

    func testOrderedIDsFollowTheChosenLayout() {
        let items = [entry("a", 5, form: "f2", model: "m-b"), entry("b", 1, form: "f1", model: "m-a"), entry("c", 3, form: "f1", model: "m-b")]
        XCTAssertEqual(DescriptionColumns.orderedIDs(items, order: .composition, knownForms: ["f1", "f2"]), ["b", "c", "a"])
        XCTAssertEqual(DescriptionColumns.orderedIDs(items, order: .model, knownForms: ["f1", "f2"]), ["c", "a", "b"])
        XCTAssertEqual(DescriptionColumns.orderedIDs(items, order: .chronological, knownForms: ["f1", "f2"]), ["a", "c", "b"])
    }

    func testAnUnknownStoredOrderFallsBackToComposition() {
        XCTAssertEqual(DescriptionOrder.of("model"), .model)
        XCTAssertEqual(DescriptionOrder.of("chronological"), .chronological)
        XCTAssertEqual(DescriptionOrder.of("bogus"), .composition)
        XCTAssertEqual(DescriptionOrder.of(nil), .composition)
    }

    func testModelHeadSplitsProviderAndModelIntoTwoLines() {
        let split = DescriptionColumns.modelHeadParts("Claude API (Cloud) / claude-haiku-5-5")
        XCTAssertEqual(split.model, "claude-haiku-5-5")
        XCTAssertEqual(split.provider, "Claude API (Cloud)")
        let bare = DescriptionColumns.modelHeadParts("gpt-6.1-sol")
        XCTAssertEqual(bare.model, "gpt-6.1-sol")
        XCTAssertNil(bare.provider)
    }
}
