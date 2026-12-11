import Foundation
import InkuPersistence
import InkuUI

/// One rebuild of the "by description" groups on a disposable copy of a real database (code review 12-11 CR-04),
/// opened as the app opens its library (no list SVG, grid). Each scene runs once: starring one work (written to the
/// copy) and changing the search text by one character. The scheduled read's 180 ms pause is not included.
///
/// Usage: `InkuAppCheck --library-description-perf-only --database <copy> [--query <text>]`
@MainActor
func runLibraryDescriptionPerformance(arguments: [String]) async throws {
    func value(_ flag: String) -> String? {
        guard let index = arguments.firstIndex(of: flag), arguments.indices.contains(index + 1) else { return nil }
        return arguments[index + 1]
    }
    guard let path = value("--database") else { throw CheckFailure.message("--database <disposable copy> is required") }
    let url = try disposableDatabaseCopy(URL(fileURLWithPath: path))
    let typed = value("--query") ?? "の"
    func ms(_ start: ContinuousClock.Instant) -> String { String(format: "%.1f", Double((ContinuousClock.now - start) / .microseconds(1)) / 1000) }

    let database = try InkuDatabase(url: url)
    let library = LibraryModel(includeListSVG: false)
    library.grouping = .description
    LibraryPerformanceProbe.reset()
    LibraryPerformanceProbe.counting = true
    defer { LibraryPerformanceProbe.counting = false }
    let opening = ContinuousClock.now
    await library.connect(database: database)
    print("Opened by description: \(library.total) groups, \(LibraryPerformanceProbe.descriptionGroupBuilds) build, \(ms(opening)) ms")
    guard library.errorText == nil, let starred = library.works.first else {
        throw CheckFailure.message("The copy did not open by description: \(library.errorText ?? "no works")")
    }

    var builds = LibraryPerformanceProbe.descriptionGroupBuilds
    let star = ContinuousClock.now
    await library.toggleStar(starred)
    let starMS = ms(star)
    guard library.errorText == nil, LibraryPerformanceProbe.descriptionGroupBuilds == builds + 1 else {
        throw CheckFailure.message("Starring did not rebuild the groups once: \(LibraryPerformanceProbe.descriptionGroupBuilds - builds) builds, \(library.errorText ?? "")")
    }
    print("Scene 2, star one work: \(starMS) ms (groups \(library.total))")

    builds = LibraryPerformanceProbe.descriptionGroupBuilds
    library.query = typed
    let search = ContinuousClock.now
    // The read the search schedules, without its pause: setPage cancels the scheduled one and reads now.
    await library.setPage(0)
    let searchMS = ms(search)
    guard library.errorText == nil, LibraryPerformanceProbe.descriptionGroupBuilds == builds + 1 else {
        throw CheckFailure.message("The search did not rebuild the groups once: \(LibraryPerformanceProbe.descriptionGroupBuilds - builds) builds, \(library.errorText ?? "")")
    }
    let matched = try await database.libraryPage(query: library.filter, limit: 1, offset: 0, includeSVG: false).total
    print("Scene 1, search \"\(typed)\": \(searchMS) ms (\(matched) works in \(library.total) groups)")
}
