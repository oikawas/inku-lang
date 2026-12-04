import XCTest
@testable import InkuUI

final class DemoStatisticsTickTests: XCTestCase {
    // Failure: the statistics redraw every second after the demo ended or before it started, which drops a text selection.
    func testOnlyARunningDemoTicks() {
        let start = Date(timeIntervalSince1970: 1_000)
        XCTAssertTrue(AutomationView.demoStatisticsTick(startedAt: start, endedAt: nil))
        XCTAssertFalse(AutomationView.demoStatisticsTick(startedAt: start, endedAt: start.addingTimeInterval(5)))
        XCTAssertFalse(AutomationView.demoStatisticsTick(startedAt: nil, endedAt: nil))
    }
}
