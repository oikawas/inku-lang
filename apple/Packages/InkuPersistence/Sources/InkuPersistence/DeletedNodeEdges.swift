import Foundation
import GRDB
import InkuCore

/// What the edges touching a permanently deleted work's node keep, as the Server's `HistoryPermanentDeleteWriter`.
enum DeletedNodeEdges {
    /// The kinds whose child keeps its laws records on its edge (the Server's `LAWS_RECORD_DERIVATIONS`), as a JSON list.
    private static let lawsRecordKinds: String = {
        let input = Data(#"{"action":"derivation_kinds"}"#.utf8)
        guard let response = try? JSONSerialization.jsonObject(with: InkuCore.compositionRules(input)) as? [String: Any],
              let result = response["result"] as? [String: Any], let rows = result["kinds"] as? [[String: Any]],
              let list = try? JSONSerialization.data(withJSONObject: rows.filter { $0["carries_laws_record"] as? Bool == true }
                .compactMap { $0["kind"] as? String }) else { preconditionFailure("Core derivation kinds unavailable") }
        return String(decoding: list, as: UTF8.self)
    }()

    /// Whether an edge's child was made by moving its parent's things by hand (the Server's `moves_by_hand`).
    static let movedByHand = """
        (lineage_edges.derivation_kind = 'layout_change' AND CASE WHEN json_valid(lineage_edges.metadata_json) THEN
            json_type(lineage_edges.metadata_json, '$.moves') IS 'array'
            AND EXISTS (SELECT 1 FROM json_each(lineage_edges.metadata_json, '$.moves') AS move
                WHERE move.type = 'object' AND json_type(move.value, '$.dx') IS NOT NULL AND json_type(move.value, '$.dy') IS NOT NULL)
            ELSE 0 END)
        """

    /// What `DescriptionLocks.Below` kept on an edge, or NULL.
    static let keptHold = """
        CASE WHEN json_valid(lineage_edges.metadata_json) THEN
            CASE json_type(lineage_edges.metadata_json, '$.description_locked') WHEN 'true' THEN 1 WHEN 'false' THEN 0 END END
        """

    /// The edge of a child that stays keeps the moves by hand that made it and its laws records, spelled as they
    /// were saved. When the child goes too, before or after its parent, the edge ends up empty.
    static func emptyMetadata(touching nodeID: String, in db: Database) throws {
        try db.execute(sql: "UPDATE lineage_edges SET metadata_json = '{}' WHERE child_node_id = ?", arguments: [nodeID])
        try db.execute(sql: """
            UPDATE lineage_edges SET metadata_json = CASE WHEN json_valid(metadata_json) THEN (
                SELECT json_group_object(key, json(value)) FROM json_each(lineage_edges.metadata_json) AS record
                WHERE (record.key IN ('laws_layers', 'laws_basis') AND record.type = 'object'
                        AND lineage_edges.derivation_kind IN (SELECT value FROM json_each(?)))
                    OR (record.key = 'moves' AND \(movedByHand))
            ) ELSE '{}' END
            WHERE parent_node_id = ?
            """, arguments: [lawsRecordKinds, nodeID])
    }
}
