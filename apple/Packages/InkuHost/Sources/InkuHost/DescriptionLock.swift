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
    /// Whether each work is held by its DDL, with missing ancestry treated as held.
    public func descriptionLocks(workIDs: [String]) async throws -> [String: Bool] {
        try await database.descriptionLocks(workIDs: workIDs)
    }

    public func descriptionLocked(workID: String) async throws -> Bool {
        try await descriptionLocks(workIDs: [workID])[workID] ?? true
    }
}
