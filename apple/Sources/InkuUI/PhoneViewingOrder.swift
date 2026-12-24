import Foundation
import InkuPersistence
import Observation

@MainActor @Observable
final class PhoneViewingEvents {
    var savedWork: SavedWork?
    var selectSavedWork = false
    var refinementWork: SavedWork?
}

/// A viewing session keeps its opening order even when the library filter changes underneath it. It goes from series
/// to series; each shows one work.
struct PhoneViewingOrder: Equatable {
    struct Entry: Equatable {
        let series: String
        var workID: String
    }

    private(set) var entries: [Entry]
    private var currentSeries: String?

    /// `current` may show another work of its series than the listing does.
    init(entries: [Entry], current: Entry) {
        var seen = Set<String>()
        self.entries = entries.filter { seen.insert($0.series).inserted }
        currentSeries = current.series
        if let index = self.entries.firstIndex(where: { $0.series == current.series }) { self.entries[index] = current }
        else { self.entries.append(current) }
    }

    var ids: [String] { entries.map(\.workID) }
    var currentID: String? { entries.first { $0.series == currentSeries }?.workID }

    mutating func move(_ delta: Int) {
        guard let index = entries.firstIndex(where: { $0.series == currentSeries }) else { return }
        let next = index + delta
        guard entries.indices.contains(next) else { return }
        currentSeries = entries[next].series
    }
    mutating func first() { currentSeries = entries.first?.series }
    mutating func last() { currentSeries = entries.last?.series }
    mutating func append(_ more: [Entry]) {
        var known = Set(entries.map(\.series))
        entries.append(contentsOf: more.filter { known.insert($0.series).inserted })
    }
    /// A newly saved work: its series shows it in place, or a new series comes first.
    mutating func insertFirst(_ entry: Entry, select: Bool) {
        if let index = entries.firstIndex(where: { $0.series == entry.series }) { entries[index] = entry }
        else { entries.insert(entry, at: 0) }
        if select { currentSeries = entry.series }
    }
    mutating func remove(_ workID: String) {
        guard let index = entries.firstIndex(where: { $0.workID == workID }) else { return }
        let removed = entries.remove(at: index)
        if currentSeries == removed.series {
            currentSeries = entries.isEmpty ? nil : entries[min(index, entries.count - 1)].series
        }
    }
}

/// The series continue with the filter that was active when the viewer opened.
struct PhoneViewingPageReader: Equatable {
    let starred: Bool
    func page(database: InkuDatabase, offset: Int, limit: Int) async throws -> (entries: [PhoneViewingOrder.Entry], total: Int) {
        let page = try await database.librarySeries(starred: starred, limit: limit, offset: offset)
        return (page.series.map { PhoneViewingOrder.Entry(series: $0.key, workID: $0.item.id) }, page.total)
    }
}

/// The iPhone viewer's two read-only exceptions do not unlock other saved-work actions.
struct PhoneViewingPermissions {
    let browsingLocked: Bool
    let writingLocked: Bool
    let mutating: Bool
    let trashed: Bool
    let sharing: Bool
    var canStar: Bool { !mutating && !trashed }
    var canShare: Bool { !trashed && !sharing }
    var canBrowse: Bool { !browsingLocked && !trashed }
    var canWrite: Bool { !browsingLocked && !writingLocked && !trashed }
}

/// The items of the iPhone viewer's "…" menu, in order (2026-12-09 A2). The caption's display moved to Settings →
/// Display and controls; "Work info" folded into the generation information's details; the instructions lead.
enum PhoneViewerMenuItem: Equatable {
    case instructions, generationInformation, listen, lineage, openInCreation, export, copyImage, revisionMark, copyID, newest, oldest, trash

    /// A work without instructions (none saved, or only blanks) has no instructions item; one in the trash has no
    /// "move to trash".
    static func items(instructions: String?, inTrash: Bool, showsOnpu: Bool = false) -> [PhoneViewerMenuItem] {
        var items: [PhoneViewerMenuItem] = []
        if hasInstructions(instructions) { items.append(.instructions) }
        items.append(.generationInformation)
        if showsOnpu { items.append(.listen) }
        items += [.lineage, .openInCreation, .export, .copyImage, .revisionMark, .copyID, .newest, .oldest]
        if !inTrash { items.append(.trash) }
        return items
    }

    /// The library's long-press menu (2026-12-09, the author: "the same"): the viewer's items in the viewer's order,
    /// without the viewer's own moves (newest, oldest) and its "move to trash", which the long-press menu keeps at its
    /// end with the list's own items.
    static func libraryItems(instructions: String?) -> [PhoneViewerMenuItem] {
        items(instructions: instructions, inTrash: true).filter { $0 != .newest && $0 != .oldest }
    }

    static func hasInstructions(_ text: String?) -> Bool {
        !(text ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
}
