import Foundation
import GRDB
import InkuCore

enum SavedContextBodies {
    struct Body { let sha256: String; let text: String }
    struct Compact { let bytes: String; let digest: String; let bodies: [Body] }
    struct Report: Codable {
        var compacted = 0
        var refused = 0
        var nonV1 = 0
        var orphaned = 0
        var catalogPromptRisk = 0
        var v1MarkerMissing = false
    }

    static func compact(_ bytes: Data) throws -> Compact {
        let request = try JSONSerialization.data(withJSONObject: ["action": "compact", "bytes": String(decoding: bytes, as: UTF8.self)])
        guard let answer = try JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any],
              answer["outcome"] as? String == "ok", let text = answer["bytes"] as? String,
              let digest = answer["digest"] as? String, let values = answer["bodies"] as? [[String: Any]] else {
            throw PersistenceError.invalidRecord("saved_context_compact_refused")
        }
        let bodies = try values.map { value -> Body in
            guard let sha = value["sha256"] as? String, let text = value["text"] as? String else {
                throw PersistenceError.invalidRecord("saved_context_body_invalid")
            }
            return Body(sha256: sha, text: text)
        }
        return Compact(bytes: text, digest: digest, bodies: bodies)
    }

    static func insert(_ bodies: [Body], executionID: String? = nil, effectID: String? = nil,
                       workID: String? = nil, in db: Database) throws {
        for body in bodies {
            try db.execute(sql: "INSERT OR IGNORE INTO saved_context_bodies(sha256,text) VALUES (?,?)", arguments: [body.sha256, body.text])
            guard try String.fetchOne(db, sql: "SELECT text FROM saved_context_bodies WHERE sha256 = ?", arguments: [body.sha256]) == body.text else {
                throw PersistenceError.invalidRecord("saved_context_body_collision")
            }
            try db.execute(sql: "INSERT OR IGNORE INTO saved_context_body_refs(execution_id,effect_id,work_id,sha256) VALUES (?,?,?,?)",
                           arguments: [executionID, effectID, workID, body.sha256])
        }
    }

    static func clean(_ db: Database) throws {
        guard try db.tableExists("saved_context_bodies") else { return }
        try db.execute(sql: "DELETE FROM saved_context_bodies WHERE NOT EXISTS (SELECT 1 FROM saved_context_body_refs r WHERE r.sha256 = saved_context_bodies.sha256)")
    }

    static func migrate(_ db: Database) throws -> Report {
        var report = Report()
        guard try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE identifier = 'swift-v13-saved-work-context')") == true else {
            report.v1MarkerMissing = true
            return report
        }
        let ackSQL = """
            SELECT a.execution_id, a.effect_id, json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id') AS work_id,
                json_extract(CAST(a.acknowledgement AS TEXT), '$.performance') AS context, h.id AS history_id,
                h.catalog_mode
            FROM effect_acknowledgements a LEFT JOIN history h ON h.id = json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id')
            WHERE json_valid(CAST(a.acknowledgement AS TEXT)) AND json_type(CAST(a.acknowledgement AS TEXT), '$.performance') = 'object'
            """
        let importedSQL = """
            SELECT i.work_id, CAST(i.context AS TEXT) AS context, h.id AS history_id, h.catalog_mode
            FROM imported_performance_contexts i LEFT JOIN history h ON h.id = i.work_id
            """
        var catalogRiskWorks = Set<String>()
        for sql in [ackSQL, importedSQL] {
          let rows = try Row.fetchCursor(db, sql: sql)
          while let row = try rows.next() {
            guard let workID: String = row["history_id"] else { report.orphaned += 1; continue }
            guard let context: String = row["context"],
                  let value = try? JSONSerialization.jsonObject(with: Data(context.utf8)) as? [String: Any],
                  value["schema"] as? String == "inku.saved-work-context.v1" else { report.nonV1 += 1; continue }
            let host = value["host"] as? [String: Any]
            let presentation = host?["presentation"] as? [String: Any]
            let prompts = presentation?["prompts"] as? [[String: Any]] ?? []
            let hasCatalogPrompt = prompts.contains { $0["action"] as? String == "select_description_catalog" }
            let config = value["config"] as? [String: Any]
            let catalogs = config?["catalogs"] as? [Any] ?? []
            if !hasCatalogPrompt && !catalogs.isEmpty && (row["catalog_mode"] as String?) != "auto" { catalogRiskWorks.insert(workID) }
            let compact: Compact
            do { compact = try self.compact(Data(context.utf8)) }
            catch { report.refused += 1; continue }
            if row.hasColumn("execution_id") {
                let execution: String = row["execution_id"], effect: String = row["effect_id"]
                try db.execute(sql: "UPDATE effect_acknowledgements SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT), '$.performance', json(?)) AS BLOB) WHERE execution_id = ? AND effect_id = ?", arguments: [compact.bytes, execution, effect])
                try insert(compact.bodies, executionID: execution, effectID: effect, in: db)
            } else {
                try db.execute(sql: "UPDATE imported_performance_contexts SET context = ? WHERE work_id = ?", arguments: [Data(compact.bytes.utf8), workID])
                try insert(compact.bodies, workID: workID, in: db)
            }
            report.compacted += 1
          }
        }
        report.catalogPromptRisk = catalogRiskWorks.count
        return report
    }

    static func read(_ bytes: Data, workID: String, executionID: String?, effectID: String?, in db: Database) throws -> Data {
        guard let object = try? JSONSerialization.jsonObject(with: bytes) as? [String: Any],
              object["schema"] as? String == "inku.saved-work-context.v2" else { return bytes }
        let rows = try Row.fetchAll(db, sql: """
            SELECT b.sha256, b.text FROM saved_context_body_refs r JOIN saved_context_bodies b ON b.sha256 = r.sha256
            WHERE (r.work_id = ?) OR (r.execution_id = ? AND r.effect_id = ?)
            """, arguments: [workID, executionID, effectID])
        let bodies: [[String: String]] = rows.map { ["sha256": $0["sha256"], "text": $0["text"]] }
        let request = try JSONSerialization.data(withJSONObject: ["action": "read", "bytes": String(decoding: bytes, as: UTF8.self), "bodies": bodies])
        guard let answer = try JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any],
              answer["outcome"] as? String == "ok" else { throw PersistenceError.invalidRecord("saved_context_read_refused") }
        return (answer["bytes"] as? String).map { Data($0.utf8) } ?? bytes
    }
}
