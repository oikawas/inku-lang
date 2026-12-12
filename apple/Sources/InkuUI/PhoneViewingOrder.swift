import Foundation
import InkuPersistence
import Observation

@MainActor @Observable
final class PhoneViewingEvents {
    var savedWork: SavedWork?
    var selectSavedWork = false
    var refinementWork: SavedWork?
}

/// A viewing session keeps its opening order even when the library filter changes underneath it.
struct PhoneViewingOrder: Equatable {
    private(set) var ids: [String]
    private(set) var currentID: String?

    init(ids: [String], currentID: String) {
        var seen = Set<String>()
        self.ids = ids.filter { seen.insert($0).inserted }
        if !seen.contains(currentID) { self.ids.append(currentID) }
        self.currentID = currentID
    }

    mutating func move(_ delta: Int) {
        guard let currentID, let index = ids.firstIndex(of: currentID) else { return }
        let next = index + delta
        guard ids.indices.contains(next) else { return }
        self.currentID = ids[next]
    }
    mutating func first() { currentID = ids.first }
    mutating func last() { currentID = ids.last }
    mutating func append(_ more: [String]) {
        var known = Set(ids)
        ids.append(contentsOf: more.filter { known.insert($0).inserted })
    }
    mutating func insertFirst(_ id: String, select: Bool) {
        ids.removeAll { $0 == id }; ids.insert(id, at: 0)
        if select { currentID = id }
    }
    mutating func remove(_ id: String) {
        guard let index = ids.firstIndex(of: id) else { return }
        ids.remove(at: index)
        if currentID == id { currentID = ids.isEmpty ? nil : ids[min(index, ids.count - 1)] }
    }
}

/// The timeline continues with the filter that was active when the viewer opened.
struct PhoneViewingPageReader {
    let query: LibraryQuery
    func page(database: InkuDatabase, offset: Int, limit: Int) async throws -> LibraryPage {
        try await database.libraryPage(query: query, limit: limit, offset: offset, includeSVG: false)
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
