import XCTest
@testable import InkuUI

final class LineageTabTextTests: XCTestCase {
    func testMatchesWebGenerationLabelsAndHints() {
        let ja = LineageTabText(japanese: true, hasWork: true, pending: false, maximum: 3, current: 2)
        XCTAssertEqual(ja.label, "系譜 3-2")
        XCTAssertEqual(ja.tooltip, "作品の派生関係を表示します。3-2 は、この系譜のいちばん深い世代が 3、表示中の作品が 2 世代目であることを表します（起点が 1）。")
        let en = LineageTabText(japanese: false, hasWork: true, pending: false, maximum: 3, current: 2)
        XCTAssertEqual(en.label, "Lineage 3-2")
        XCTAssertEqual(en.tooltip, "Shows how this work was derived. 3-2 means the deepest generation in this lineage is 3 and the displayed work is generation 2 (the origin is 1).")
        XCTAssertEqual(LineageTabText(japanese: true, hasWork: true, pending: false, maximum: nil, current: nil).label, "系譜 1-1")
        XCTAssertEqual(LineageTabText(japanese: true, hasWork: false, pending: false, maximum: nil, current: nil).label, "系譜")
        XCTAssertEqual(LineageTabText(japanese: true, hasWork: true, pending: true, maximum: nil, current: nil).label, "系譜")
    }
}
