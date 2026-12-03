import Foundation
import GRDB

/// The v15 migration: a work that has no recorded drawing route but whose saved context holds a description's reading
/// was drawn from a description (`read_and_draw`). Same rule as the Server's `draw_route_backfill` and the core's
/// migration: the route is filled when the context's top-level `description_ddl` is not JSON null, or
/// `config.description_ddl` is a non-null object (a flag the core writes only for `read_and_draw`).
/// Only `history.draw_route` is written; the context bytes stay as they are, so no digest moves.
enum DrawRouteBackfill {
    struct Report: Codable, Equatable {
        /// Works filled because the top-level `description_ddl` is not null.
        var filledTopLevel = 0
        /// Works filled because only `config.description_ddl` is a non-null object.
        var filledConfig = 0
        /// Works whose every saved context could not be read as a JSON object.
        var unreadableContext = 0
        /// Works with a readable context that holds neither mark.
        var withoutDescription = 0
        /// Works with an empty route and no saved context at all.
        var withoutContext = 0
        var filled: Int { filledTopLevel + filledConfig }
        var skipped: Int { unreadableContext + withoutDescription + withoutContext }
    }

    private enum Verdict: Int { case unreadable = 0, none, config, topLevel }

    private static func verdict(_ context: String) -> Verdict {
        guard let object = (try? JSONSerialization.jsonObject(with: Data(context.utf8))) as? [String: Any] else { return .unreadable }
        if let value = object["description_ddl"], !(value is NSNull) { return .topLevel }
        if let config = object["config"] as? [String: Any], config["description_ddl"] is [String: Any] { return .config }
        return .none
    }

    static func migrate(_ db: Database) throws -> Report {
        let targets = Set(try String.fetchAll(db, sql: "SELECT id FROM history WHERE draw_route IS NULL OR draw_route = ''"))
        var best: [String: Verdict] = [:]
        func note(_ workID: String?, _ context: String?) {
            guard let workID, targets.contains(workID), let context else { return }
            let verdict = Self.verdict(context)
            if best[workID].map({ verdict.rawValue > $0.rawValue }) ?? true { best[workID] = verdict }
        }
        if !targets.isEmpty {
            // The body split of v14 moves only the definitions out of a context; `description_ddl` stays in it.
            let acknowledgements = try Row.fetchCursor(db, sql: """
                SELECT json_extract(CAST(acknowledgement AS TEXT), '$.work_id') AS work_id,
                    json_extract(CAST(acknowledgement AS TEXT), '$.performance') AS context
                FROM effect_acknowledgements WHERE json_valid(CAST(acknowledgement AS TEXT))
                """)
            while let row = try acknowledgements.next() { note(row["work_id"], row["context"]) }
            let imported = try Row.fetchCursor(db, sql: "SELECT work_id, CAST(context AS TEXT) AS context FROM imported_performance_contexts")
            while let row = try imported.next() { note(row["work_id"], row["context"]) }
        }
        var report = Report()
        for id in targets.sorted() {
            switch best[id] {
            case .topLevel: report.filledTopLevel += 1
            case .config: report.filledConfig += 1
            case .unreadable: report.unreadableContext += 1
            case .some(.none): report.withoutDescription += 1
            case nil: report.withoutContext += 1
            }
            if best[id] == .topLevel || best[id] == .config {
                try db.execute(sql: "UPDATE history SET draw_route = 'read_and_draw' WHERE id = ? AND (draw_route IS NULL OR draw_route = '')", arguments: [id])
            }
        }
        return report
    }
}
