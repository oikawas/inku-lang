import XCTest
@testable import InkuUI

@MainActor final class ValueMemoTests: XCTestCase {
    /// A changed input must show its own answer; an unchanged one must not be computed again.
    func testMemoRecomputesOnlyWhenTheKeyChanges() {
        let memo = ValueMemo<[String], String>()
        XCTAssertEqual(memo.value(for: ["ja", "青い線を引く。"]) { "ja" }, "ja")
        XCTAssertEqual(memo.value(for: ["ja", "青い線を引く。"]) { "never" }, "ja")
        XCTAssertEqual(memo.computations, 1)
        XCTAssertEqual(memo.value(for: ["ja", "Draw a blue line."]) { "en" }, "en")
        XCTAssertEqual(memo.value(for: ["en", "Draw a blue line."]) { "en2" }, "en2")
        XCTAssertEqual(memo.computations, 3)
        let note = ValueMemo<SketchNoteKey, String>()
        XCTAssertEqual(note.value(for: SketchNoteKey(record: nil, state: "a", japanese: true)) { "one" }, "one")
        XCTAssertEqual(note.value(for: SketchNoteKey(record: Data([1]), state: "a", japanese: true)) { "two" }, "two")
        XCTAssertEqual(note.value(for: SketchNoteKey(record: Data([1]), state: "a", japanese: false)) { "three" }, "three")
    }
}
