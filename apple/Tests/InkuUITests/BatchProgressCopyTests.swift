import XCTest
@testable import InkuUI

@MainActor final class BatchProgressCopyTests: XCTestCase {
    func testTileWordsFollowTheWebTemplates() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertEqual(BatchProgressCopy.rowOfTotal(current: 3, total: 180, display: display), "180 行中 3 行目")
        XCTAssertEqual(BatchProgressCopy.elapsed(45, display: display), "バッチ開始から 45 秒")
        XCTAssertEqual(BatchProgressCopy.elapsed(723, display: display), "バッチ開始から 12 分 03 秒")
        XCTAssertEqual(BatchProgressCopy.elapsed(3723, display: display), "バッチ開始から 1 時間 02 分 03 秒")
        XCTAssertEqual(BatchProgressCopy.average(83, display: display), "1 枚 平均 1 分 23 秒")
        display.preferences.language = "en"
        XCTAssertEqual(BatchProgressCopy.rowOfTotal(current: 3, total: 180, display: display), "line 3 of 180")
        XCTAssertEqual(BatchProgressCopy.elapsed(723, display: display), "12 min 03 s since the batch started")
        XCTAssertEqual(BatchProgressCopy.average(83, display: display), "avg 1 min 23 s per work")
        // elapsed.ts batchClockTime
        XCTAssertEqual(BatchProgressCopy.clock(5), "0:05")
        XCTAssertEqual(BatchProgressCopy.clock(723), "12:03")
        XCTAssertEqual(BatchProgressCopy.clock(3723), "1:02:03")
    }

    /// state.svelte.ts `summaryCurrent`: a retry round's position reads as a position among the whole plan.
    func testLineAmongThePlanInARetryRound() {
        var summary = BatchRunSummary()
        summary.start(planTotal: 10, at: Date(timeIntervalSince1970: 0))
        XCTAssertEqual(summary.current, 0)
        summary.beginRound(10)
        summary.beginWork(position: 4)
        XCTAssertEqual(summary.current, 4)
        summary.beginRound(2)
        XCTAssertEqual(summary.current, 0)
        summary.beginWork(position: 1)
        XCTAssertEqual(summary.current, 9)
        summary.beginWork(position: 2)
        XCTAssertEqual(summary.current, 10)
    }

    /// state.svelte.ts `recordWorkDuration`: only saved works make the average.
    func testAverageCountsOnlySavedWorks() {
        let start = Date(timeIntervalSince1970: 0)
        var summary = BatchRunSummary()
        summary.start(planTotal: 3, at: start)
        summary.beginRound(3)
        XCTAssertNil(summary.averageWork)
        summary.beginWork(position: 1, at: start)
        summary.finishWork(saved: false, at: start.addingTimeInterval(500))
        XCTAssertNil(summary.averageWork)
        summary.beginWork(position: 2, at: start)
        summary.finishWork(saved: true, at: start.addingTimeInterval(60))
        summary.beginWork(position: 3, at: start)
        summary.finishWork(saved: true, at: start.addingTimeInterval(120))
        XCTAssertEqual(summary.averageWork, 90)
    }

    /// score-version.ts: no Score, a Score without a version, and a recorded version are three answers.
    func testScoreVersionReadsTheSavedJSONAsItIs() {
        XCTAssertNil(ScoreVersionDisplay.text(scoreJSON: "", notRecorded: "記録なし"))
        XCTAssertEqual(ScoreVersionDisplay.text(scoreJSON: #"{"instructions":[]}"#, notRecorded: "記録なし"), "記録なし")
        XCTAssertEqual(ScoreVersionDisplay.text(scoreJSON: #"{"version":"0.24.0","instructions":[]}"#, notRecorded: "記録なし"), "0.24.0")
    }

    private func local(_ day: Int, _ hour: Int, _ minute: Int) -> Date {
        Calendar.current.date(from: DateComponents(year: 2026, month: 11, day: day, hour: hour, minute: minute))!
    }

    /// elapsed.test.ts "batch forecast counts the works after the current one and what is left of the current one".
    func testForecastCountsTheWorksAfterAndWhatIsLeftOfTheCurrentOne() {
        let now = local(27, 14, 0)
        XCTAssertNil(BatchProgressCopy.forecast(average: nil, current: 2, total: 10, workStartedAt: now, now: now))
        XCTAssertNil(BatchProgressCopy.forecast(average: 60, current: 0, total: 10, workStartedAt: nil, now: now))
        XCTAssertNil(BatchProgressCopy.forecast(average: 60, current: 3, total: 0, workStartedAt: nil, now: now))
        // line 3 of 10, 20 s into a 60 s mean: 7 more works plus 40 s.
        let forecast = BatchProgressCopy.forecast(average: 60, current: 3, total: 10, workStartedAt: now.addingTimeInterval(-20), now: now)
        XCTAssertEqual(forecast, BatchProgressCopy.Forecast(remaining: 7 * 60 + 40, endsAt: now.addingTimeInterval(460)))
        // past the mean, the current work adds nothing.
        XCTAssertEqual(BatchProgressCopy.forecast(average: 60, current: 10, total: 10, workStartedAt: now.addingTimeInterval(-90), now: now)?.remaining, 0)
        XCTAssertEqual(BatchProgressCopy.forecast(average: 60, current: 9, total: 10, workStartedAt: nil, now: now)?.remaining, 120)
    }

    /// elapsed.test.ts "batch forecast shows whole minutes rounded up and the local end time".
    func testForecastShowsWholeMinutesRoundedUpAndTheLocalEndClock() {
        XCTAssertEqual([0, 0.001, 60, 60.001, 460].map(BatchProgressCopy.remainingMinutes), ["0", "1", "1", "2", "8"])
        let now = local(27, 14, 0)
        XCTAssertEqual(BatchProgressCopy.endClock(local(27, 15, 7), now: now), "15:07")
        XCTAssertEqual(BatchProgressCopy.endClock(local(28, 1, 5), now: now), "11/28 1:05")
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertEqual(BatchProgressCopy.remainingValue(minutes: "8", display: display), "8 分")
        XCTAssertEqual(BatchProgressCopy.remaining(minutes: "8", display: display), "1 枚の平均から、残り約 8 分")
        XCTAssertEqual(BatchProgressCopy.endsAt(clock: "15:07", display: display), "1 枚の平均から、終了は 15:07 ごろ")
        display.preferences.language = "en"
        XCTAssertEqual(BatchProgressCopy.remainingValue(minutes: "8", display: display), "8 min")
        XCTAssertEqual(BatchProgressCopy.remaining(minutes: "8", display: display), "about 8 min left, from the average per work")
    }
}
