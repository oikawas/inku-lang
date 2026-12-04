import XCTest
@testable import InkuUI

final class LineageKeepAliveTests: XCTestCase {
    // Failure: a lineage opened once keeps reloading behind the work tab for good, or goes the moment the tab is left.
    func testLineageGoesOnlyAfterTheTabHasBeenLeftForAWhile() {
        let keep = CreationView.lineageKeepSeconds
        XCTAssertFalse(CreationView.shouldUnmountLineage(tab: "lineage", awaySeconds: keep * 10))
        XCTAssertFalse(CreationView.shouldUnmountLineage(tab: "artwork", awaySeconds: 1))
        XCTAssertTrue(CreationView.shouldUnmountLineage(tab: "artwork", awaySeconds: keep))
    }
}
