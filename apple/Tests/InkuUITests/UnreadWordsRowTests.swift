import XCTest
@testable import InkuUI

final class UnreadWordsRowTests: XCTestCase {
    // Failure: the iPhone list keeps only the word column and hides frequency and the last and first record.
    func testPhoneRowCarriesFrequencyAndBothRecordTimes() {
        XCTAssertEqual(UnreadWordsView.rowFrequency(7, label: "頻度"), "頻度 7")
        XCTAssertEqual(UnreadWordsView.rowRecorded(last: "L", first: "F", lastLabel: "最終記録", firstLabel: "初回記録"), "最終記録: L (初回記録: F)")
    }
}
