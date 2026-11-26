import Foundation
import GRDB
import InkuCore

enum SavedContextUpgrade {
    struct Refusal: Codable {
        let workID: String
        let reason: String
    }

    struct Report: Codable {
        var checked = 0
        var refusals: [Refusal] = []
    }

    static func inspect(_ db: Database, apply: Bool) throws -> Report {
        let columns = try db.columns(in: "history").map(\.name)
        let jsonFields = columns.map { "'\($0)', h.\"\($0)\"" }.joined(separator: ", ")
        var report = Report()
        let acknowledgements = try Row.fetchAll(db, sql: """
            SELECT a.execution_id, a.effect_id, a.acknowledgement,
                   json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id') AS work_id,
                   json_object(\(jsonFields)) AS history
            FROM effect_acknowledgements a
            LEFT JOIN history h ON h.id = json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id')
            WHERE json_valid(CAST(a.acknowledgement AS TEXT))
              AND json_type(CAST(a.acknowledgement AS TEXT), '$.performance') = 'object'
            """)
        let hasImportedTable = try db.tableExists("imported_performance_contexts")
        let imported = hasImportedTable ? try Row.fetchAll(db, sql: """
            SELECT i.work_id, i.context, json_object(\(jsonFields)) AS history
            FROM imported_performance_contexts i LEFT JOIN history h ON h.id = i.work_id
            """) : []
        for row in acknowledgements + imported {
            report.checked += 1
            guard let id: String = row["work_id"] else {
                report.refusals.append(Refusal(workID: "(missing)", reason: "work_id_missing"))
                continue
            }
            let isImported = row.hasColumn("context")
            let historyText: String = row["history"]
            guard let history = try JSONSerialization.jsonObject(with: Data(historyText.utf8)) as? [String: Any],
                  history["id"] is String else {
                report.refusals.append(Refusal(workID: id, reason: "history_missing"))
                continue
            }
            let context: Any
            if isImported {
                guard let decoded = try? JSONSerialization.jsonObject(with: row["context"] as Data) else {
                    report.refusals.append(Refusal(workID: id, reason: "record_unreadable: context JSON"))
                    continue
                }
                context = decoded
            } else {
                let ack = try JSONSerialization.jsonObject(with: row["acknowledgement"] as Data) as? [String: Any]
                guard let performance = ack?["performance"] else {
                    report.refusals.append(Refusal(workID: id, reason: "context_missing"))
                    continue
                }
                context = performance
            }
            let variation = isImported ? UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
                : row["execution_id"] as String
            let facts: [String: Any] = ["variation_id": variation, "history": history, "fill": isImported]
            let request = try JSONSerialization.data(withJSONObject: ["action": "upgrade", "from": "swift_performance_v1", "context": context, "facts": facts])
            let result = try JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any]
            guard result?["outcome"] as? String == "ok", let bytes = result?["bytes"] as? String else {
                let code = result?["code"] as? String ?? "invalid_response"
                let reason = result?["reason"] as? String ?? ""
                report.refusals.append(Refusal(workID: id, reason: code + ": " + reason))
                continue
            }
            guard apply else { continue }
            if isImported {
                try db.execute(sql: "UPDATE imported_performance_contexts SET context = ? WHERE work_id = ?", arguments: [Data(bytes.utf8), id])
                if let fill = result?["history_fill"] as? [String: Any] {
                    for column in ["draw_route", "sketch_requested", "composition_requested", "catalog_mode"] {
                        guard let value = fill[column], !(value is NSNull) else { continue }
                        let json = try JSONSerialization.data(withJSONObject: [value])
                        try db.execute(sql: "UPDATE history SET \"\(column)\" = json_extract(?, '$[0]') WHERE id = ? AND \"\(column)\" IS NULL",
                                       arguments: [String(decoding: json, as: UTF8.self), id])
                    }
                }
            } else {
                try db.execute(sql: """
                    UPDATE effect_acknowledgements
                    SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT), '$.performance', json(?)) AS BLOB)
                    WHERE execution_id = ? AND effect_id = ?
                    """, arguments: [bytes, row["execution_id"] as String, row["effect_id"] as String])
            }
        }
        return report
    }
}

extension InkuDatabase {
    public nonisolated static func savedContextUpgradeDryRun(at url: URL) throws -> Data {
        var configuration = Configuration()
        configuration.readonly = true
        let queue = try DatabaseQueue(path: url.path, configuration: configuration)
        let version = try queue.read { try Int.fetchOne($0, sql: "PRAGMA user_version") }
        guard version == 11 || version == 12 else {
            throw PersistenceError.invalidRecord("saved-context dry run requires schema v11 or v12")
        }
        let report = try queue.read { try SavedContextUpgrade.inspect($0, apply: false) }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try encoder.encode(report)
    }
}
