import Foundation
import InkuPersistence

/// The words that say a description is held, by the reason (Web `heldWords`). `mark` stands beside "description",
/// `badge` alone.
struct HeldWords: Equatable {
    let mark: String, badge: String, reason: String, note: String, fork: String
}

extension DisplaySettings {
    func heldWords(_ by: DescriptionHold.Reason) -> HeldWords {
        if by == .edited {
            let mark = webCopy("descriptionLockedMark", "ロック")
            return HeldWords(mark: mark, badge: mark, reason: webCopy("descriptionLockedReason", ""),
                             note: webCopy("pipelineDescriptionLocked", ""), fork: webCopy("tooltipForkDescription", ""))
        }
        func words(_ part: String) -> String { webCopy("descriptionHeldBy.\(by.rawValue).\(part)", "") }
        return HeldWords(mark: words("mark"), badge: by == .either || by == .both ? webCopy("descriptionLockedShort", "ロック") : words("mark"),
                         reason: words("reason"), note: words("note"), fork: words("fork"))
    }
}

/// Why the core says a work's description is held, once its page was read (`loadWorkActionStates`). Never on the
/// iPhone, whose words stay its own.
extension AppModel {
    /// The words for one work read up to the root of its lineage: the description's box, a lineage card, the work's menu.
    func heldWords(for work: SavedWork) -> HeldWords? { heldReason(for: work, in: descriptionHolds).map(display.heldWords) }

    /// The words the strip gives, from the work and its edge to its parent alone (Web `heldBy(it, null)`).
    func stripHeldWords(for work: SavedWork) -> HeldWords? { heldReason(for: work, in: stripDescriptionHolds).map(display.heldWords) }

    private func heldReason(for work: SavedWork, in reasons: [String: DescriptionHold.Reason]) -> DescriptionHold.Reason? {
        guard !usesDrawDefaults, let state = workActionState(for: work), [.lockedDescription, .userDDL, .image].contains(state) else { return nil }
        return reasons[work.id]
    }

    /// Whether a work was drawn straight from instructions (Web `ddlOrigin`). Moving a thing or editing the
    /// instructions gives a work that has a description the same saved state.
    func drawnFromInstructions(_ work: SavedWork) -> Bool {
        guard workActionState(for: work) == .userDDL else { return false }
        guard !usesDrawDefaults, let reason = descriptionHolds[work.id] else { return true }
        return reason == .written
    }

    /// The heading of a work's menu: what the work is held by, or that it has no description.
    func workActionMenuTitle(_ work: SavedWork) -> String {
        let title = display.webCopy("workActionMenuTitle", "作品編集")
        if drawnFromInstructions(work) { return title + " " + display.webCopy("workActionDdlOrigin", "（DDL直接生成作品）") }
        if let held = heldWords(for: work) { return title + " " + held.mark }
        return workActionState(for: work) == .lockedDescription ? title + " " + display.webCopy("descriptionLockedMark", "ロック") : title
    }

    /// The composition record's numbers of the things moved by hand since the work whose composition this one shows.
    func thingsMovedByHand(in work: SavedWork, since ancestorWorkID: String?) async -> Set<Int> {
        guard !usesDrawDefaults, let ancestorWorkID, let database = try? auxiliaryDatabase() else { return [] }
        return (try? await database.descriptionHold(workID: work.id, compositionOf: ancestorWorkID))?.movedThings ?? []
    }
}
