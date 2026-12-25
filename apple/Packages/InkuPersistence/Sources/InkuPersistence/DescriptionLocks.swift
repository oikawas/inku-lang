import Foundation
import GRDB
import InkuCore

/// Reads the lineage a description lock walks and asks the core which works are held by their DDL, not by their description.
struct DescriptionLocks {
    /// A saved context's facts the lock reads: a v1 or v2 context with a text variation authority.
    struct ContextFacts {
        let authority: String
        let isImage: Bool
    }

    private struct Work {
        let lineageNodeID: String?, ddl: String?, ddlSourceOrigin: String?
    }

    private struct Edge {
        let parentNodeID: String, derivationKind: String
        /// The child's things were moved by hand.
        let movedByHand: Bool
        /// Whether the child was held when its parent was deleted, when the deletion kept that.
        let keptHold: Bool?
    }

    private struct Start: Encodable {
        let history_id: String, node_id: String?, variation_authority: String?, image_ddl: Bool
    }

    private struct Node: Encodable {
        let node_id: String, history_id: String?, parent_node_id: String?, derivation_kind: String?
        let ddl: String?, ddl_source_origin: String?, variation_authority: String?, image_ddl: Bool
    }

    private struct Request: Encodable {
        let action = "description_lock", starts: [Start], nodes: [Node], complete: Bool
    }

    private struct Response: Decodable {
        struct Result: Decodable { let locked: [String: Bool?] }
        let outcome: String, result: Result?
    }

    private var starts: [String: Work] = [:]
    private var walked: [String: (historyID: String?, edge: Edge?, work: Work?)] = [:]
    private var facts: [String: ContextFacts] = [:]

    /// One snapshot for a page and all of its shared ancestors.
    private init(workIDs: some Collection<String>, in db: Database) throws {
        func work(_ id: String) throws -> Work? {
            try Row.fetchOne(db, sql: "SELECT lineage_node_id, ddl, ddl_source_origin FROM history WHERE id = ?", arguments: [id]).map {
                Work(lineageNodeID: $0["lineage_node_id"], ddl: $0["ddl"], ddlSourceOrigin: $0["ddl_source_origin"])
            }
        }
        var unlinked = Set<String>(), missing = Set<String>()
        for workID in Set(workIDs) {
            guard let start = try work(workID) else { continue }
            starts[workID] = start
            guard let startNode = start.lineageNodeID else { unlinked.insert(workID); continue }
            var current: String? = startNode
            while let id = current, walked[id] == nil, !missing.contains(id) {
                guard let node = try Row.fetchOne(db, sql: "SELECT history_id FROM lineage_nodes WHERE id = ?", arguments: [id]) else {
                    missing.insert(id); break
                }
                let historyID: String? = node["history_id"]
                let edge = try Row.fetchOne(db, sql: """
                    SELECT parent_node_id, derivation_kind, \(DeletedNodeEdges.movedByHand) AS moved_by_hand, \(DeletedNodeEdges.keptHold) AS kept_hold
                    FROM lineage_edges WHERE child_node_id = ?
                    """, arguments: [id]).map {
                    Edge(parentNodeID: $0["parent_node_id"], derivationKind: $0["derivation_kind"], movedByHand: $0["moved_by_hand"], keptHold: $0["kept_hold"])
                }
                walked[id] = (historyID, edge, try historyID.flatMap(work))
                current = edge?.parentNodeID
            }
        }
        facts = try InkuDatabase.descriptionLockFacts(workIDs: walked.values.compactMap(\.historyID) + unlinked, in: db)
    }

    /// The core's answer for each start, nil where a work without readable saved conditions leaves it open. With
    /// `asServer` such a work says nothing of its own and the walk goes on through it, so that every answer is known.
    private func ask(asServer: Bool) throws -> [String: Bool?] {
        let startRows = starts.map { id, work in
            Start(history_id: id, node_id: work.lineageNodeID, variation_authority: facts[id]?.authority, image_ddl: facts[id]?.isImage ?? false)
        }
        let nodeRows: [Node] = walked.compactMap { id, row in
            let known = row.historyID.flatMap { facts[$0] }
            // What a permanent deletion kept is read while the edge's parent is deleted.
            let kept = row.edge.flatMap { edge in walked[edge.parentNodeID]?.historyID == nil ? edge.keptHold : nil }
            let held = kept ?? (row.edge?.movedByHand == true ? true : nil)
            if row.historyID != nil, row.work == nil || (known == nil && held == nil), !asServer { return nil }
            // Not held when its parent was deleted: nothing of its own or above it says otherwise.
            let edge = kept == false ? nil : row.edge
            return Node(node_id: id, history_id: row.historyID, parent_node_id: edge?.parentNodeID, derivation_kind: edge?.derivationKind,
                        ddl: row.work?.ddl, ddl_source_origin: row.work?.ddlSourceOrigin,
                        variation_authority: held.map { $0 ? "ddl_authoritative" : nil } ?? known?.authority,
                        image_ddl: held == nil && known?.isImage == true)
        }
        let request = try JSONEncoder().encode(Request(starts: startRows, nodes: nodeRows, complete: asServer))
        let response = try JSONDecoder().decode(Response.self, from: InkuCore.compositionRules(request))
        guard response.outcome == "ok", let locked = response.result?.locked else { throw PersistenceError.invalidRecord("description_lock_unavailable") }
        return starts.reduce(into: [:]) { answers, start in
            let unread = !asServer && start.value.lineageNodeID == nil && facts[start.key] == nil
            answers[start.key] = .some(unread ? nil : locked[start.key] ?? nil)
        }
    }

    /// Whether each work is held. One that cannot be told is treated as held.
    static func locked(workIDs: [String], in db: Database) throws -> [String: Bool] {
        let answers = try DescriptionLocks(workIDs: workIDs, in: db).ask(asServer: false)
        return Dictionary(uniqueKeysWithValues: Set(workIDs).map { ($0, (answers[$0] ?? nil) ?? true) })
    }

    /// The nearest works left below works that are about to be deleted for good, and whether each is held.
    ///
    /// As the Server's `keep_holds_below`: once the works are gone from the lineage, `keep` writes the answer on the edge
    /// of each work whose lock would read otherwise, and the works below it read it there. A work whose lock cannot be
    /// told is held only for want of its records, or of those above it, so the Server's reading stands for it.
    struct Below {
        private var heirs: [String: String] = [:]
        private var before: [String: Bool] = [:]
        private var untold: Set<String> = []

        init(nodeIDs: [String], in db: Database) throws {
            var gone = Set(nodeIDs), above = nodeIDs
            while !above.isEmpty {
                let ids = String(decoding: try JSONEncoder().encode(above), as: UTF8.self)
                above = []
                for row in try Row.fetchAll(db, sql: """
                    SELECT e.id, e.child_node_id, n.history_id FROM json_each(?) AS gone
                    CROSS JOIN lineage_edges e ON e.parent_node_id = gone.value JOIN lineage_nodes n ON n.id = e.child_node_id
                    """, arguments: [ids]) {
                    let child: String = row["child_node_id"]
                    guard !gone.contains(child) else { continue }
                    if let historyID: String = row["history_id"] {
                        heirs[historyID] = row["id"]
                    } else { // Deleted earlier: the works below it still read through it.
                        gone.insert(child); above.append(child)
                    }
                }
            }
            guard !heirs.isEmpty else { return }
            let locks = try DescriptionLocks(workIDs: heirs.keys, in: db)
            for (id, answer) in try locks.ask(asServer: false) {
                if let answer { before[id] = answer } else { untold.insert(id) }
            }
            if !untold.isEmpty {
                for (id, answer) in try locks.ask(asServer: true) where untold.contains(id) { before[id] = answer }
            }
        }

        func keep(in db: Database) throws {
            guard !heirs.isEmpty else { return }
            let locks = try DescriptionLocks(workIDs: heirs.keys, in: db)
            let now = try locks.ask(asServer: false), asServer = try untold.isEmpty ? [:] : locks.ask(asServer: true)
            for (id, held) in before {
                let answer = (now[id] ?? nil) ?? (untold.contains(id) ? asServer[id] ?? nil : nil)
                guard answer != held else { continue }
                // First in the sorted order of the canonical text; the rest stays spelled as it was saved.
                try db.execute(sql: """
                    UPDATE lineage_edges SET metadata_json = '{"description_locked":' || ?
                        || CASE json_remove(metadata_json, '$.description_locked') WHEN '{}' THEN '' ELSE ',' END
                        || substr(json_remove(metadata_json, '$.description_locked'), 2)
                    WHERE id = ?
                    """, arguments: [held ? "true" : "false", heirs[id]])
            }
        }
    }
}
