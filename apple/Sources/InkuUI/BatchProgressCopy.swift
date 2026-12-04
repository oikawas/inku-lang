import Foundation

/// The words of the batch tiles (Web `BatchRunSummary.svelte`, `features/batch/elapsed.ts`).
@MainActor
enum BatchProgressCopy {
    /// `batchRowOfTotal`: the line tile's tooltip and spoken name.
    static func rowOfTotal(current: Int, total: Int, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        // The exported templates contain positional placeholders in display order.
        return display.webCopyFormat("batchRowOfTotal", english ? "line %@ of %@" : "%@ 行中 %@ 行目",
                                     english ? current : total, english ? total : current)
    }

    /// `batchElapsed(batchElapsedTime(...))`: the elapsed tile's tooltip.
    static func elapsed(_ elapsed: TimeInterval, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        return display.webCopyFormat("batchElapsed", english ? "%@ since the batch started" : "バッチ開始から %@",
                                     elapsedTime(elapsed, display: display))
    }

    /// `batchAverageWork(batchElapsedTime(...))`: the average tile's tooltip.
    static func average(_ average: TimeInterval, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        return display.webCopyFormat("batchAverageWork", english ? "avg %@ per work" : "1 枚 平均 %@",
                                     elapsedTime(average, display: display))
    }

    /// `batchElapsedTime`: seconds alone under a minute, then minutes and two-digit seconds, then hours.
    static func elapsedTime(_ elapsed: TimeInterval, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        let seconds = Int(max(0, elapsed))
        if seconds >= 3_600 {
            return display.webCopyFormat("elapsedHours", english ? "%@ h %@ min %@ s" : "%@ 時間 %@ 分 %@ 秒",
                                         seconds / 3_600, String(format: "%02d", seconds / 60 % 60), String(format: "%02d", seconds % 60))
        }
        if seconds >= 60 {
            return display.webCopyFormat("elapsedMinutes", english ? "%@ min %@ s" : "%@ 分 %@ 秒",
                                         seconds / 60, String(format: "%02d", seconds % 60))
        }
        return display.webCopyFormat("elapsedSeconds", english ? "%@ s" : "%@ 秒", seconds)
    }

    /// `batchClockTime`: m:ss, and h:mm:ss from an hour.
    nonisolated static func clock(_ elapsed: TimeInterval) -> String {
        let total = Int(max(0, elapsed))
        let seconds = String(format: "%02d", total % 60)
        let minutes = total / 60
        if total < 3_600 { return "\(minutes):\(seconds)" }
        return "\(minutes / 60):" + String(format: "%02d", minutes % 60) + ":\(seconds)"
    }

    /// Web `BatchForecast`: how long the batch still takes and when it ends.
    struct Forecast: Equatable, Sendable {
        var remaining: TimeInterval
        var endsAt: Date
    }

    /// Web `batchForecast`: the works after the one being drawn take one mean each, and the one being drawn takes what is
    /// left of its mean (none once it has run past the mean). Nil without a mean or before the first line.
    nonisolated static func forecast(average: TimeInterval?, current: Int, total: Int, workStartedAt: Date?, now: Date) -> Forecast? {
        guard let average, current > 0, total > 0 else { return nil }
        let after = Double(max(0, total - current))
        let left = workStartedAt.map { max(0, average - max(0, now.timeIntervalSince($0))) } ?? average
        let remaining = after * average + left
        return Forecast(remaining: remaining, endsAt: now.addingTimeInterval(remaining))
    }

    /// Web `batchRemainingMinutes`: whole minutes rounded up, 0 stays 0.
    nonisolated static func remainingMinutes(_ remaining: TimeInterval) -> String {
        String(Int((max(0, remaining) / 60).rounded(.up)))
    }

    /// Web `batchEndClock`: the local wall-clock H:mm, with M/D in front only when the end falls on another day.
    nonisolated static func endClock(_ endsAt: Date, now: Date, calendar: Calendar = .current) -> String {
        let parts = calendar.dateComponents([.month, .day, .hour, .minute], from: endsAt)
        let clock = "\(parts.hour ?? 0):" + String(format: "%02d", parts.minute ?? 0)
        return calendar.isDate(endsAt, inSameDayAs: now) ? clock : "\(parts.month ?? 0)/\(parts.day ?? 0) \(clock)"
    }

    /// `batchRemaining(minutes)`: the remaining tile's tooltip.
    static func remaining(minutes: String, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        return display.webCopyFormat("batchRemaining", english ? "about %@ min left, from the average per work" : "1 枚の平均から、残り約 %@ 分", minutes)
    }

    /// `batchRemainingMinutes(minutes)`: the remaining tile's value.
    static func remainingValue(minutes: String, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        return display.webCopyFormat("batchRemainingMinutes", english ? "%@ min" : "%@ 分", minutes)
    }

    /// `batchEndsAt(clock)`: the end tile's tooltip.
    static func endsAt(clock: String, display: DisplaySettings) -> String {
        let english = display.preferences.language == "en"
        return display.webCopyFormat("batchEndsAt", english ? "expected to end around %@, from the average per work" : "1 枚の平均から、終了は %@ ごろ", clock)
    }
}
