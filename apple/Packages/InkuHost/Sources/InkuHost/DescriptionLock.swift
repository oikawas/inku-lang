import Foundation
import InkuCore
import InkuPersistence

public enum CoreDerivations {
    private static let kinds: [String: ExactJSON] = {
        let request: ExactJSON = .object(["action": .string("derivation_kinds")])
        guard let response = try? ExactJSON(data: InkuCore.compositionRules(request.data)), response["outcome"].string == "ok",
              let rows = response["result"]["kinds"].array else { preconditionFailure("Core derivation kinds unavailable") }
        return Dictionary(uniqueKeysWithValues: rows.compactMap { row in row["kind"].string.map { ($0, row) } })
    }()

    public static func copiesComposition(_ kind: String?) -> Bool { kinds[kind ?? ""]?["copies_composition_record"] == .bool(true) }
    public static func rereadsUnchanged(_ kind: String) -> Bool { kinds[kind]?["rereads_unchanged"] == .bool(true) }

    public static func requireWritable(_ kind: String) throws {
        guard kinds[kind]?["writable"] == .bool(true) else {
            throw HostError(kind == "variation" ? "variation_retired" : kind == "touch_change" ? "touch_refinement_retired" : "unknown_refinement_kind")
        }
    }
}

extension PipelineHost {
    /// A single core traversal for the requested works, with missing ancestry treated as locked.
    public func descriptionLocks(workIDs: [String]) async throws -> [String: Bool] {
        let batch = try await database.descriptionLockNodes(workIDs: workIDs)
        var starts: [ExactJSON] = [], nodes: [ExactJSON] = [], unknownStarts = Set<String>()
        func facts(_ data: Data?) -> (String?, Bool)? {
            guard let data, let context = try? ExactJSON(data: data),
                  ["inku.saved-work-context.v1", "inku.saved-work-context.v2"].contains(context["schema"].string ?? ""),
                  let authority = context["authority"]["authority"].string else { return nil }
            return (authority, context["image_ddl"].object != nil)
        }
        for (id, work) in batch.starts {
            let f = work.lineageNodeID.flatMap { batch.nodes[$0] }.flatMap { facts($0.context) } ?? facts(batch.unlinkedContexts[id])
            if work.lineageNodeID == nil && f == nil { unknownStarts.insert(id) }
            starts.append(.object(["history_id": .string(id), "node_id": work.lineageNodeID.map(ExactJSON.string) ?? .null,
                                   "variation_authority": f?.0.map(ExactJSON.string) ?? .null, "image_ddl": .bool(f?.1 ?? false)]))
        }
        for (id, stored) in batch.nodes {
            let f = facts(stored.context)
            // A missing historical work or unreadable context leaves a gap for core to report as unknown.
            if stored.node.historyID != nil && (stored.work == nil || f == nil) { continue }
            nodes.append(.object(["node_id": .string(id), "history_id": stored.node.historyID.map(ExactJSON.string) ?? .null,
                "parent_node_id": stored.edge.map { .string($0.parentNodeID) } ?? .null,
                "derivation_kind": stored.edge.map { .string($0.derivationKind) } ?? .null,
                "ddl": stored.work?.ddl.map(ExactJSON.string) ?? .null,
                "ddl_source_origin": stored.work?.ddlSourceOrigin.map(ExactJSON.string) ?? .null,
                "variation_authority": f?.0.map(ExactJSON.string) ?? .null, "image_ddl": .bool(f?.1 ?? false)]))
        }
        let request: ExactJSON = .object(["action": .string("description_lock"), "starts": .array(starts), "nodes": .array(nodes), "complete": .bool(false)])
        let answer = try ExactJSON(data: InkuCore.compositionRules(request.data))
        guard answer["outcome"].string == "ok", let locked = answer["result"]["locked"].object else { throw HostError("description_lock_unavailable") }
        return Dictionary(uniqueKeysWithValues: Set(workIDs).map { ($0, unknownStarts.contains($0) || locked[$0] != .bool(false)) })
    }

    public func descriptionLocked(workID: String) async throws -> Bool {
        try await descriptionLocks(workIDs: [workID])[workID] ?? true
    }
}
