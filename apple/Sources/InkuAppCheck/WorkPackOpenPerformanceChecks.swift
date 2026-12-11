import Foundation
import InkuPersistence

/// Opening a large work pack until its preview shows (code review 12-11 CR-06). The newest `count` works of a
/// disposable copy of a real database are exported into a pack beside the copy (fewer when the pack would pass its
/// 256 MiB cap), and the pack is opened against an empty disposable database in the three steps the window takes:
/// reading it, planning it against the library, and the previews. Each step runs once.
///
/// Usage: `InkuAppCheck --workpack-open-perf-only --database <copy> [--count <N>]`
@MainActor
func runWorkPackOpenPerformance(arguments: [String]) async throws {
    func value(_ flag: String) -> String? {
        guard let index = arguments.firstIndex(of: flag), arguments.indices.contains(index + 1) else { return nil }
        return arguments[index + 1]
    }
    guard let path = value("--database") else { throw CheckFailure.message("--database <disposable copy> is required") }
    let url = try disposableDatabaseCopy(URL(fileURLWithPath: path))
    guard let requested = Int(value("--count") ?? "480"), requested > 0 else { throw CheckFailure.message("--count takes a positive number") }
    func ms(_ start: ContinuousClock.Instant) -> String { String(format: "%.1f", Double((ContinuousClock.now - start) / .microseconds(1)) / 1000) }
    let folder = url.deletingLastPathComponent()
    let pack = folder.appendingPathComponent("workpack-open-perf.inkupack")
    let emptyURL = folder.appendingPathComponent("workpack-open-perf-empty.sqlite")
    guard !FileManager.default.fileExists(atPath: pack.path), !FileManager.default.fileExists(atPath: emptyURL.path) else {
        throw CheckFailure.message("Remove the earlier pack and empty database beside the copy first")
    }

    let source = try InkuDatabase(url: url)
    var count = requested
    while true {
        let ids = try await source.libraryPage(limit: count, offset: 0, includeSVG: false).items.map(\.id)
        count = ids.count
        let export = ContinuousClock.now
        do {
            try await source.exportWorkPack(ids: ids, to: pack, host: "macos", appVersion: "perf", build: 0)
            print("Exported \(count) works in \(ms(export)) ms (not measured)")
            break
        } catch WorkPackError.tooLarge where count > 1 {
            print("\(count) works pass the 256 MiB cap")
            count = count * 9 / 10
        }
    }
    let bytes = (try FileManager.default.attributesOfItem(atPath: pack.path)[.size] as? Int) ?? 0
    print("Pack: \(count) works (asked \(requested)), \(String(format: "%.1f", Double(bytes) / 1_048_576)) MiB")

    let empty = try InkuDatabase(url: emptyURL)
    let reading = ContinuousClock.now
    let reader = try await Task.detached(priority: .userInitiated) { try WorkPackReader(url: pack) }.value
    let readMS = ms(reading)
    let planning = ContinuousClock.now
    let decision = try await empty.previewWorkPack(reader)
    let planMS = ms(planning)
    let previewing = ContinuousClock.now
    let previews = try reader.previews()
    let previewMS = ms(previewing)
    print("WorkPackReader(url:) \(readMS) ms, previewWorkPack \(planMS) ms, previews() \(previewMS) ms")
    print("Records \(reader.counts.sorted { $0.key < $1.key }.map { "\($0.key) \($0.value)" }.joined(separator: ", ")); "
          + "\(decision.workIDs.count) works to import, \(previews.count) previews")
}
