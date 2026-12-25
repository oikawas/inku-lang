import Foundation
import GRDB
import Testing
@testable import InkuPersistence

struct OrphanExecutionCleanupTests {
    private func directory() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("inku-cleanup-\(UUID().uuidString)")
    }
    private func work(_ id: String) -> (SavedWork, LineageNode) {
        let nodeID = "node-" + id
        return (SavedWork(id: id, at: 1, input: "test", score: "{}", svg: "<svg/>", lineageNodeID: nodeID),
                LineageNode(id: nodeID, historyID: id, at: 1))
    }

    @Test func linkedAndTrashedWorksAreKeptAndAcknowledgementsAreDeleted() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("db.sqlite"))
        let bytes = Data("{}".utf8)
        _ = try await db.compareAndSwapExecution(id: "saved", expectedRevision: nil, snapshot: bytes)
        let (saved, node) = work("saved_1"); try await db.save(saved, node: node)
        _ = try await db.setTrashed(ids: [saved.id], trashed: true)
        #expect(try await db.discardUnsavedExecution(id: "saved") == .kept(.linked))
        _ = try await db.compareAndSwapExecution(id: "referenced", expectedRevision: nil, snapshot: Data(#"{"savedWorkID":"saved_1"}"#.utf8))
        #expect(try await db.discardUnsavedExecution(id: "referenced") == .kept(.linked))
        _ = try await db.compareAndSwapExecution(id: "orphan", expectedRevision: nil, snapshot: bytes)
        _ = try await db.commitEffect(id: "orphan", expectedRevision: 0, effectID: "prepare", snapshot: bytes, acknowledgement: bytes)
        #expect(try await db.discardUnsavedExecution(id: "orphan", expectedRevision: 0) == .kept(.revisionMoved))
        #expect(try await db.discardUnsavedExecution(id: "orphan") == .discarded)
        #expect(try await db.acknowledgement(executionID: "orphan", effectID: "prepare") == nil)
        #expect(try await db.discardUnsavedExecution(id: "orphan") == .absent)
    }

    @Test func backupMismatchAndGracePeriodKeepExecution() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        let file = folder.appendingPathComponent("db.sqlite"), backup = folder.appendingPathComponent("backup.sqlite")
        let db = try InkuDatabase(url: file), bytes = Data("{}".utf8)
        _ = try await db.compareAndSwapExecution(id: "old", expectedRevision: nil, snapshot: bytes)
        _ = try await db.commitEffect(id: "old", expectedRevision: 0, effectID: "earlier", snapshot: bytes, acknowledgement: bytes)
        let raw = try DatabaseQueue(path: file.path)
        try await raw.write { try $0.execute(sql: "UPDATE execution_snapshots SET updated_at = 1 WHERE id = 'old'") }
        try await db.backup(to: backup)
        #expect(try await db.discardUnsavedExecution(id: "old", olderThan: 1, backupURL: backup) == .kept(.tooRecent))
        try await raw.write { try $0.execute(sql: "INSERT INTO effect_acknowledgements (execution_id, effect_id, revision, snapshot_sha256, acknowledgement, save_payload_sha256) SELECT execution_id, 'later', revision, snapshot_sha256, acknowledgement, save_payload_sha256 FROM effect_acknowledgements WHERE execution_id = 'old' AND effect_id = 'earlier'") }
        #expect(try await db.discardUnsavedExecution(id: "old", olderThan: 2, backupURL: backup) == .kept(.tooRecent))
        #expect(try await db.loadExecution(id: "old") != nil)
    }

    @Test func casAndEffectAdvanceUpdatedAt() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        let file = folder.appendingPathComponent("db.sqlite"), db = try InkuDatabase(url: file), bytes = Data("{}".utf8)
        _ = try await db.compareAndSwapExecution(id: "e", expectedRevision: nil, snapshot: bytes)
        let raw = try DatabaseQueue(path: file.path)
        try await raw.write { try $0.execute(sql: "UPDATE execution_snapshots SET updated_at = 1 WHERE id = 'e'") }
        _ = try await db.compareAndSwapExecution(id: "e", expectedRevision: 0, snapshot: bytes)
        #expect(try await raw.read { try Int64.fetchOne($0, sql: "SELECT updated_at FROM execution_snapshots WHERE id = 'e'") } ?? 0 > 1)
        try await raw.write { try $0.execute(sql: "UPDATE execution_snapshots SET updated_at = 1 WHERE id = 'e'") }
        _ = try await db.commitEffect(id: "e", expectedRevision: 1, effectID: "effect", snapshot: bytes, acknowledgement: bytes)
        #expect(try await raw.read { try Int64.fetchOne($0, sql: "SELECT updated_at FROM execution_snapshots WHERE id = 'e'") } ?? 0 > 1)
    }

    @Test func activeExecutionsAreKept() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("db.sqlite")), bytes = Data("{}".utf8)
        _ = try await db.compareAndSwapExecution(id: "running", expectedRevision: nil, snapshot: bytes)
        await db.beginExecutionUse("running")
        #expect(try await db.discardUnsavedExecution(id: "running") == .kept(.busy))
        let (saved, node) = work("running_0")
        _ = try await db.commitEffect(id: "running", expectedRevision: 0, effectID: "save-render:0", snapshot: bytes, acknowledgement: bytes, work: saved, node: node)
        _ = try await db.permanentlyDelete(ids: [saved.id], requireTrashed: false)
        #expect(try await db.loadExecution(id: "running") != nil)
        await db.endExecutionUse("running")
    }

    @Test func migrationV11DatesExistingExecutions() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appendingPathComponent("db.sqlite")
        let resources = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("Sources/InkuPersistence/Resources")
        let raw = try DatabaseQueue(path: file.path)
        try await raw.write { db in
            for name in ["schema-v1", "migration-v2", "migration-v3", "migration-v4", "migration-v5", "migration-v6", "migration-v7", "migration-v8", "migration-v9-prepare", "migration-v9", "migration-v10"] {
                try db.execute(sql: String(contentsOf: resources.appendingPathComponent(name + ".sql"), encoding: .utf8))
            }
            try db.execute(sql: "INSERT INTO schema_migrations(identifier) VALUES ('swift-v9-vacuum-complete')")
            try db.execute(sql: "INSERT INTO execution_snapshots(id, revision, snapshot) VALUES ('old', 0, ?)", arguments: [Data("{}".utf8)])
        }
        try raw.close()
        let started = Int64(Date().timeIntervalSince1970 * 1000) - 100
        let db = try InkuDatabase(url: file)
        #expect(try await db.loadExecution(id: "old") != nil)
        let reader = try DatabaseQueue(path: file.path)
        #expect((try await reader.read { try Int64.fetchOne($0, sql: "SELECT updated_at FROM execution_snapshots WHERE id = 'old'") } ?? 0) >= started)
    }

    @Test func deletingWorksKeepsOtherWorksAndAdvancedExecutions() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("db.sqlite")), bytes = Data("{}".utf8)
        _ = try await db.compareAndSwapExecution(id: "e", expectedRevision: nil, snapshot: bytes)
        let (first, firstNode) = work("e_1"), (second, secondNode) = work("e_2")
        _ = try await db.commitEffect(id: "e", expectedRevision: 0, effectID: "save-render:1", snapshot: bytes, acknowledgement: bytes, work: first, node: firstNode)
        _ = try await db.commitEffect(id: "e", expectedRevision: 1, effectID: "save-render:2", snapshot: bytes, acknowledgement: bytes, work: second, node: secondNode)
        _ = try await db.permanentlyDelete(ids: [first.id], requireTrashed: false)
        #expect(try await db.loadExecution(id: "e") != nil)
        _ = try await db.compareAndSwapExecution(id: "e", expectedRevision: 2, snapshot: bytes)
        _ = try await db.permanentlyDelete(ids: [second.id], requireTrashed: false)
        #expect(try await db.loadExecution(id: "e")?.revision == 3)
        _ = try await db.compareAndSwapExecution(id: "last", expectedRevision: nil, snapshot: bytes)
        let (last, lastNode) = work("last_0")
        _ = try await db.commitEffect(id: "last", expectedRevision: 0, effectID: "save-render:0", snapshot: bytes, acknowledgement: bytes, work: last, node: lastNode)
        _ = try await db.permanentlyDelete(ids: [last.id], requireTrashed: false)
        #expect(try await db.loadExecution(id: "last") == nil)
        #expect(try await db.acknowledgement(executionID: "last", effectID: "save-render:0") == nil)
    }

    /// One run saved a drawing on the way and the completed one, and each is deleted by itself.
    @Test func worksOfOneRunLeaveNothingInAnyOrder() async throws {
        for order in [["e_1", "e_3"], ["e_3", "e_1"]] {
            let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
            let file = folder.appendingPathComponent("db.sqlite"), db = try InkuDatabase(url: file), snapshot = Data("{}".utf8)
            _ = try await db.compareAndSwapExecution(id: "e", expectedRevision: nil, snapshot: snapshot)
            func save(_ id: String, _ sequence: Int, from revision: Int64) async throws -> EffectCommitResult {
                var (saved, node) = work(id)
                saved.sourceText = "words"; saved.ddl = "place words"
                return try await db.commitEffect(id: "e", expectedRevision: revision, effectID: "save-render:\(sequence)", snapshot: snapshot,
                    acknowledgement: Data(#"{"performance":{"description":"words of \#(id)"},"work_id":"\#(id)"}"#.utf8), work: saved, node: node)
            }
            _ = try await save("e_1", 1, from: 0)
            _ = try await db.commitEffect(id: "e", expectedRevision: 1, effectID: "action", snapshot: snapshot, acknowledgement: snapshot)
            _ = try await save("e_3", 3, from: 2)
            let raw = try DatabaseQueue(path: file.path)
            try await raw.write { db in
                for (sequence, sha) in [(1, "body-1"), (3, "body-3")] {
                    try db.execute(sql: "INSERT INTO saved_context_bodies VALUES (?, 'words')", arguments: [sha])
                    try db.execute(sql: "INSERT INTO saved_context_body_refs (execution_id, effect_id, sha256) VALUES ('e', ?, ?)", arguments: ["save-render:\(sequence)", sha])
                }
            }
            _ = try await db.permanentlyDelete(ids: [order[0]], requireTrashed: false)
            let sequence = order[0].dropFirst(2), left = order[1].dropFirst(2)
            // Only a digest of the deleted work's text stays.
            let emptied = try JSONDecoder().decode([String: String].self, from: #require(try await db.acknowledgement(executionID: "e", effectID: "save-render:\(sequence)")))
            #expect(emptied.keys.sorted() == ["text_sha256"] && emptied["text_sha256"]?.utf8.count == 64)
            #expect(try await db.acknowledgement(executionID: "e", effectID: "save-render:\(left)")?.contains(Data("words".utf8)) == true)
            #expect(try await raw.read { try String.fetchAll($0, sql: "SELECT sha256 FROM saved_context_bodies") } == ["body-\(left)"])
            // The same save again is answered, and brings no work back.
            let again = try await save(order[0], Int(sequence)!, from: Int64(sequence)! - 1)
            #expect(again.wasAlreadyCommitted)
            #expect(try await db.work(id: order[0]) == nil)
            _ = try await db.permanentlyDelete(ids: [order[1]], requireTrashed: false)
            for table in ["history", "execution_snapshots", "effect_acknowledgements", "saved_context_bodies"] {
                #expect(try await raw.read { try Int.fetchOne($0, sql: "SELECT COUNT(*) FROM \(table)") } == 0, "\(table) \(order)")
            }
        }
    }

    /// A pack brings back a work whose acknowledgement was emptied: its record is the pack's.
    @Test func anImportedWorkIsNotReadFromAnEmptiedAcknowledgement() async throws {
        let folder = directory(); defer { try? FileManager.default.removeItem(at: folder) }
        let file = folder.appendingPathComponent("db.sqlite"), db = try InkuDatabase(url: file), bytes = Data("{}".utf8)
        _ = try await db.compareAndSwapExecution(id: "e", expectedRevision: nil, snapshot: bytes)
        for (id, revision) in [("e_1", Int64(0)), ("e_2", 1)] {
            let (saved, node) = work(id)
            _ = try await db.commitEffect(id: "e", expectedRevision: revision, effectID: "save-render:\(revision + 1)", snapshot: bytes, acknowledgement: bytes, work: saved, node: node)
        }
        _ = try await db.permanentlyDelete(ids: ["e_1"], requireTrashed: false)
        let back = SavedWork(id: "e_1", at: 1, input: "test", score: "{}", svg: "<svg/>", lineageNodeID: "node-back")
        try await db.save(back, node: LineageNode(id: "node-back", historyID: "e_1", at: 1))
        let context = #"{"schema":"inku.saved-work-context.v1","config":{},"render":{},"authority":{"authority":"ddl_authoritative","origin":"direct_ddl","revision":"1"},"host":{"presentation":{"provenance":{"displayLabel":"label","batchRunID":"b","batchLineNumber":4}}}}"#
        try await DatabaseQueue(path: file.path).write { try $0.execute(sql: "INSERT INTO imported_performance_contexts (work_id, context) VALUES ('e_1', ?)", arguments: [Data(context.utf8)]) }
        let location = [(workID: "e_1", executionID: "e", effectID: "save-render:1")]
        #expect(try await db.savedAuthoringSummaries(locations: location)["e_1"]?.authority == "ddl_authoritative")
        #expect(try await db.savedDisplayLabels(locations: location)["e_1"] == "label")
        #expect(try await db.savedBatchLineNumbers(locations: location)["e_1"] == 4)
        #expect(try await db.performanceContext(workID: "e_1") == Data(context.utf8))
    }
}
