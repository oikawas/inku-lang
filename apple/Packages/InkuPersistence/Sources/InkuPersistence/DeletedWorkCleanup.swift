import Foundation
import GRDB
import os

/// What earlier permanent deletions left, removed at startup by the rules a deletion follows now (2026-12-25).
extension InkuDatabase {
    private static let cleanupLogger = Logger(subsystem: "app.inku", category: "deleted-work-cleanup")
    /// An emptied acknowledgement is shorter. SQLite reads a value's length without the value.
    private static let emptiedLength = 100
    private static let savedWorkID = "a.execution_id || '_' || substr(a.effect_id, 13)"

    /// A picture adopted from the author's options was saved under the run's sequence at the adoption, not under the
    /// one its work ID names, so nothing found its saved conditions (until 2026-12-25). Gives those records their number.
    /// The move to Saijiki v5 did not find them either: where it changed the work's DDL, the record still has the old
    /// words and could not be read as the work's, so it keeps its number and the work goes on without saved conditions.
    /// Works with their record in place cost one index lookup each.
    @discardableResult
    public func renumberAdoptedSaves() throws -> Int {
        let works = try queue.read { db in
            try String.fetchAll(db, sql: """
                WITH named AS (SELECT id, rtrim(id, '0123456789') AS head FROM history WHERE id GLOB '?*_[0-9]*')
                SELECT id FROM named WHERE head GLOB '?*_' AND length(head) < length(id)
                AND EXISTS(SELECT 1 FROM effect_acknowledgements a WHERE a.execution_id = substr(head, 1, length(head) - 1) AND a.effect_id GLOB 'save-render:*')
                AND NOT EXISTS(SELECT 1 FROM effect_acknowledgements a WHERE a.execution_id = substr(head, 1, length(head) - 1)
                    AND a.effect_id = 'save-render:' || substr(id, length(head) + 1))
                """)
        }
        var renumbered = 0
        for id in works {
            guard let location = Self.saveLocation(workID: id), activeExecutionUsers[location.executionID] == nil else { continue }
            do {
                renumbered += try queue.write { db in
                    let saves = try Row.fetchAll(db, sql: """
                        SELECT effect_id, acknowledgement FROM effect_acknowledgements
                        WHERE execution_id = ? AND effect_id GLOB 'save-render:*' AND length(acknowledgement) > ?
                        """, arguments: [location.executionID, Self.emptiedLength])
                    let own = saves.filter { SavedRecord($0["acknowledgement"])?.work_id == id }
                    guard own.count == 1, let effect: String = own[0]["effect_id"],
                          let drawn = SavedRecord(own[0]["acknowledgement"])?.performance?.document?.source,
                          let ddl = try String.fetchOne(db, sql: "SELECT ddl FROM history WHERE id = ?", arguments: [id]),
                          drawn.utf8.elementsEqual(ddl.utf8) else { return 0 }
                    try db.execute(sql: "PRAGMA defer_foreign_keys = ON")
                    for table in ["effect_acknowledgements", "saved_context_body_refs"] {
                        try db.execute(sql: "UPDATE \(table) SET effect_id = ? WHERE execution_id = ? AND effect_id = ?",
                                       arguments: [location.effectID, location.executionID, effect])
                    }
                    return 1
                }
            } catch { Self.cleanupLogger.error("Could not renumber a save: \(String(describing: type(of: error)), privacy: .public)") }
        }
        return renumbered
    }

    /// Empties the save records of works deleted for good, drops the runs that saved only such works and hold nothing
    /// unsaved, and drops the records of saved pictures refused for their size. Everything written after `cutoff`,
    /// every run in use and every run that never saved a work stays; so does what cannot be read. Each run is one short
    /// write, so drawing goes on between them. Returns how many runs changed.
    @discardableResult
    public nonisolated func cleanUpAfterDeletedWorks(before cutoff: Int64) async -> Int {
        var changed = 0
        do {
            for id in try await runsWithDeletedWorks() where !Task.isCancelled {
                do { if try await cleanUpRun(id, before: cutoff) { changed += 1 } }
                catch { Self.cleanupLogger.error("Could not clean up a run: \(String(describing: type(of: error)), privacy: .public)") }
            }
            for id in try await possibleSizeRefusals() where !Task.isCancelled {
                do { if try await dropSizeRefusal(id, before: cutoff) { changed += 1 } }
                catch { Self.cleanupLogger.error("Could not clean up a refused picture: \(String(describing: type(of: error)), privacy: .public)") }
            }
        } catch { Self.cleanupLogger.error("Could not look for what deletions left: \(String(describing: type(of: error)), privacy: .public)") }
        return changed
    }

    /// Runs with the full record of a deleted work, and runs whose works are all deleted. No record or snapshot is read.
    private func runsWithDeletedWorks() throws -> [String] {
        try queue.read { db in
            try String.fetchAll(db, sql: """
                SELECT DISTINCT a.execution_id FROM effect_acknowledgements a WHERE a.effect_id GLOB 'save-render:*'
                AND NOT EXISTS(SELECT 1 FROM history h WHERE h.id = \(Self.savedWorkID))
                AND (length(a.acknowledgement) > ? OR NOT EXISTS(
                    SELECT 1 FROM history h WHERE h.id >= a.execution_id || '_' AND h.id < a.execution_id || '`'))
                """, arguments: [Self.emptiedLength])
        }
    }

    private func cleanUpRun(_ id: String, before cutoff: Int64) throws -> Bool {
        guard activeExecutionUsers[id] == nil else { return false }
        return try queue.write { db in
            guard let run = try Row.fetchOne(db, sql: "SELECT snapshot, updated_at FROM execution_snapshots WHERE id = ?", arguments: [id]),
                  let updated: Int64 = run["updated_at"], updated <= cutoff else { return false }
            // A record that cannot be read, or that names a work still there, keeps the run.
            var changed = false, mayGo = Self.schema(run["snapshot"]) != nil
            for row in try Row.fetchAll(db, sql: """
                SELECT a.effect_id, a.acknowledgement FROM effect_acknowledgements a WHERE a.execution_id = ? AND a.effect_id GLOB 'save-render:*'
                AND length(a.acknowledgement) > ? AND NOT EXISTS(SELECT 1 FROM history h WHERE h.id = \(Self.savedWorkID))
                """, arguments: [id, Self.emptiedLength]) {
                guard let record = SavedRecord(row["acknowledgement"]), let workID = record.work_id else { mayGo = false; continue }
                guard try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM history WHERE id = ?)", arguments: [workID]) != true else { mayGo = false; continue }
                let effect: String = row["effect_id"]
                // The record has no description, so the run's own is the work's only if it never read another one.
                try db.execute(sql: "UPDATE effect_acknowledgements SET acknowledgement = ? WHERE execution_id = ? AND effect_id = ?",
                               arguments: [Self.descriptionOfEverySave(run["snapshot"]).map {
                                   Self.emptiedAcknowledgement(executionID: id, description: $0, ddl: record.performance?.document?.source)
                               } ?? Self.emptiedAcknowledgement(executionID: id, description: "", ddl: nil), id, effect])
                try db.execute(sql: "DELETE FROM saved_context_body_refs WHERE execution_id = ? AND effect_id = ?", arguments: [id, effect])
                changed = true
            }
            if mayGo, try Self.deleteRunOfDeletedWorks(id, in: db) { changed = true }
            if changed { try SavedContextBodies.clean(db) }
            return changed
        }
    }

    /// The run's description, when no request to write a DDL followed its first DDL: only such a request reads a
    /// description again, and could have changed it after a save.
    private static func descriptionOfEverySave(_ snapshot: Data) -> String? {
        struct Run: Decodable { let description: String?, events: Data? }
        struct Event: Decodable { struct Payload: Decodable { let tag: String? }; let tag: String, payload: Payload? }
        let decoder = JSONDecoder()
        guard let run = try? decoder.decode(Run.self, from: snapshot),
              let events = run.events.flatMap({ try? decoder.decode([Event].self, from: $0) }),
              let first = events.firstIndex(where: { $0.tag == "visible_ddl_ready" }),
              events[first...].allSatisfy({ $0.tag != "effect_requested"
                  || ["commit_visible_normalized_ddl", "complete_visible_ddl_holes", "place_words"].contains($0.payload?.tag ?? "") }) else { return nil }
        return run.description
    }

    /// A record of a refused picture is one row, never written again and without effects.
    private func possibleSizeRefusals() throws -> [String] {
        try queue.read { db in
            try String.fetchAll(db, sql: """
                SELECT s.id FROM execution_snapshots s WHERE s.revision = 0
                AND NOT EXISTS(SELECT 1 FROM effect_acknowledgements a WHERE a.execution_id = s.id)
                """)
        }
    }

    private func dropSizeRefusal(_ id: String, before cutoff: Int64) throws -> Bool {
        guard activeExecutionUsers[id] == nil else { return false }
        return try queue.write { db in
            guard let row = try Row.fetchOne(db, sql: "SELECT snapshot, updated_at FROM execution_snapshots WHERE id = ? AND revision = 0", arguments: [id]),
                  let updated: Int64 = row["updated_at"], updated <= cutoff,
                  Self.schema(row["snapshot"]) == "inku.swift-svg-failure.v1" else { return false }
            try db.execute(sql: "DELETE FROM execution_snapshots WHERE id = ?", arguments: [id])
            return true
        }
    }

    /// The full records of a work under another number than its ID names, each with the DDL it was drawn from.
    static func misnumberedSaves(of workID: String, executionID: String, except effectID: String, in db: Database) throws -> [(effectID: String, ddl: String?)] {
        try Row.fetchAll(db, sql: """
            SELECT effect_id, acknowledgement FROM effect_acknowledgements
            WHERE execution_id = ? AND effect_id GLOB 'save-render:*' AND effect_id <> ? AND length(acknowledgement) > ?
            """, arguments: [executionID, effectID, emptiedLength]).compactMap { row in
            guard let record = SavedRecord(row["acknowledgement"]), record.work_id == workID else { return nil }
            return (row["effect_id"], record.performance?.document?.source)
        }
    }

    private static func schema(_ snapshot: Data) -> String? {
        struct Header: Decodable { let schema: String }
        return (try? JSONDecoder().decode(Header.self, from: snapshot))?.schema
    }

    private struct SavedRecord: Decodable {
        struct Performance: Decodable { struct Document: Decodable { let source: String? }; let document: Document? }
        let work_id: String?, performance: Performance?
        init?(_ bytes: Data) {
            guard let value = try? JSONDecoder().decode(Self.self, from: bytes) else { return nil }
            self = value
        }
    }
}
