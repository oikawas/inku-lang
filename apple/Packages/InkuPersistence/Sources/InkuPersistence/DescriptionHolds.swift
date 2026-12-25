import Foundation
import GRDB
import InkuCore

/// Why a held work's description is held, as the core's `held_by` answers it.
public struct DescriptionHold: Sendable, Equatable {
    public enum Reason: String, Sendable, CaseIterable {
        /// Its things were moved by hand, its instructions were edited, or both.
        case moved, edited, both
        /// What was read does not say which of the two.
        case either
        /// Drawn from an image, or written as instructions without a description.
        case picture, written
    }

    public let reason: Reason
    /// The composition record's numbers of the things moved by hand since the work whose composition was asked about.
    public let movedThings: Set<Int>

    public init(reason: Reason, movedThings: Set<Int> = []) { self.reason = reason; self.movedThings = movedThings }
}

extension InkuDatabase {
    /// Why one work's description is held, read up to the root of its lineage; nil when it is not held or there is no
    /// such work. `movedThings` is empty without `compositionOf`, the work whose composition this one shows.
    public func descriptionHold(workID: String, compositionOf ancestorWorkID: String? = nil) throws -> DescriptionHold? {
        let picture = try !pictures(among: [workID]).isEmpty
        return try queue.read { db in
            guard let work = try HeldWork.read(workID, in: db),
                  try DescriptionLocks.locked(workIDs: [workID], in: db)[workID] != false else { return nil }
            return try Self.askHold([
                "action": "held_by", "start": work.start(picture: picture, edge: nil),
                "ancestor_history_id": ancestorWorkID ?? NSNull(),
                "nodes": HeldLineage(above: [work], in: db).path(from: work)
            ])
        }
    }

    /// The held works among these, each with the same reason as `descriptionHold`. The lineage they share is read once.
    public func descriptionHolds(workIDs: [String]) throws -> [String: DescriptionHold.Reason] {
        let pictures = try pictures(among: workIDs)
        return try queue.read { db in
            var works: [String: HeldWork] = [:]
            for id in try DescriptionLocks.locked(workIDs: workIDs, in: db).filter(\.value).keys { works[id] = try HeldWork.read(id, in: db) }
            let lineage = try HeldLineage(above: works.values, in: db)
            return try works.reduce(into: [:]) { reasons, item in
                reasons[item.key] = try Self.askHold(["action": "held_by", "start": item.value.start(picture: pictures.contains(item.key), edge: nil),
                                                      "nodes": lineage.path(from: item.value)]).reason
            }
        }
    }

    /// The held works among these, each with what the work and its edge to its parent alone tell, for a list.
    public func descriptionHoldReasons(workIDs: [String]) throws -> [String: DescriptionHold.Reason] {
        let pictures = try pictures(among: workIDs)
        return try queue.read { db in
            let held = try DescriptionLocks.locked(workIDs: workIDs, in: db).filter(\.value).keys
            var reasons: [String: DescriptionHold.Reason] = [:]
            for id in held {
                guard let work = try HeldWork.read(id, in: db) else { continue }
                let edge = try work.nodeID.flatMap { try HeldEdge.read(child: $0, in: db) }
                reasons[id] = try Self.askHold(["action": "held_by", "start": work.start(picture: pictures.contains(id), edge: edge)]).reason
            }
            return reasons
        }
    }

    /// The works drawn from an image. What a work was drawn from never changes, so this may be another read.
    private func pictures(among workIDs: [String]) throws -> Set<String> {
        let saved = try savedAuthoringSummaries(locations: Set(workIDs).map { id in
            let place = Self.saveLocation(workID: id)
            return (workID: id, executionID: place?.executionID ?? "", effectID: place?.effectID ?? "")
        })
        return Set(saved.filter { $0.value.isImage || $0.value.imageProvenance != nil }.keys)
    }

    private static func askHold(_ request: [String: Any]) throws -> DescriptionHold {
        let answer = try JSONSerialization.jsonObject(with: InkuCore.compositionRules(JSONSerialization.data(withJSONObject: request))) as? [String: Any]
        guard let result = answer?["result"] as? [String: Any], let reason = (result["held_by"] as? String).flatMap(DescriptionHold.Reason.init),
              let things = result["things"] as? [Int] else { throw PersistenceError.invalidRecord("description_hold_unavailable") }
        return DescriptionHold(reason: reason, movedThings: Set(things))
    }
}

private struct HeldWork {
    let nodeID: String?, written: Bool

    static func read(_ id: String, in db: Database) throws -> HeldWork? {
        try Row.fetchOne(db, sql: "SELECT lineage_node_id, input, source_text FROM history WHERE id = ?", arguments: [id]).map { row in
            HeldWork(nodeID: row["lineage_node_id"], written: !DDLSource.hasBody(row["source_text"]) && !DDLSource.hasBody(row["input"]))
        }
    }

    func start(picture: Bool, edge: HeldEdge?) -> [String: Any] {
        var fields = edge?.fields ?? [:]
        if let nodeID { fields["node_id"] = nodeID }
        fields["picture"] = picture; fields["written"] = written
        return fields
    }
}

/// The nodes from some works up to their roots, as `held_by` takes them.
private struct HeldLineage {
    private var nodes: [String: [String: Any]] = [:]
    private var parents: [String: String] = [:]

    init(above works: some Sequence<HeldWork>, in db: Database) throws {
        var rows: [String: (historyID: String?, deleted: Bool, edge: HeldEdge?)] = [:]
        for work in works {
            var current = work.nodeID
            while let id = current, rows[id] == nil,
                  let node = try Row.fetchOne(db, sql: "SELECT history_id, state FROM lineage_nodes WHERE id = ?", arguments: [id]) {
                let edge = try HeldEdge.read(child: id, in: db)
                rows[id] = (node["history_id"], node["state"] as String == "tombstone", edge)
                current = edge?.parentNodeID
            }
        }
        let locks = try DescriptionLocks.locked(workIDs: rows.values.compactMap(\.historyID), in: db)
        for (id, row) in rows {
            var fields = row.edge?.fields ?? [:]
            fields["node_id"] = id
            if let historyID = row.historyID {
                fields["history_id"] = historyID
                // An unknown lock counts as held, so only a known one is told.
                if locks[historyID] == false { fields["description_locked"] = false }
            } else if row.deleted { fields["deleted"] = true }
            nodes[id] = fields
            parents[id] = row.edge?.parentNodeID
        }
    }

    func path(from work: HeldWork) -> [[String: Any]] {
        var path: [[String: Any]] = [], seen = Set<String>(), current = work.nodeID
        while let id = current, seen.insert(id).inserted, let node = nodes[id] { path.append(node); current = parents[id] }
        return path
    }
}

private struct HeldEdge {
    let parentNodeID: String, kind: String, metadata: String

    static func read(child: String, in db: Database) throws -> HeldEdge? {
        try Row.fetchOne(db, sql: "SELECT parent_node_id, derivation_kind, metadata_json FROM lineage_edges WHERE child_node_id = ?", arguments: [child]).map {
            HeldEdge(parentNodeID: $0["parent_node_id"], kind: $0["derivation_kind"], metadata: $0["metadata_json"])
        }
    }

    var fields: [String: Any] {
        ["parent_node_id": parentNodeID, "derivation_kind": kind,
         "metadata": (try? JSONSerialization.jsonObject(with: Data(metadata.utf8))) ?? NSNull()]
    }
}
