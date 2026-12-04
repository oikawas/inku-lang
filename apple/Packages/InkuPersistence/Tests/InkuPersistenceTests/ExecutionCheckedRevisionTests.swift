import Foundation
import GRDB
import Testing
@testable import InkuPersistence

struct ExecutionCheckedRevisionTests {
    private func makeURL() throws -> (URL, URL) {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-v16-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return (directory, directory.appendingPathComponent("works.sqlite"))
    }

    @Test func v15DatabaseMigratesToV16MarksAllButTheNewest100AndKeepsRows() async throws {
        let (directory, url) = try makeURL()
        defer { try? FileManager.default.removeItem(at: directory) }
        _ = try InkuDatabase(url: url, migrationLimit: 15)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        try await raw.write { db in
            for index in 0..<130 {
                try db.execute(sql: "INSERT INTO execution_snapshots(id,revision,snapshot,updated_at) VALUES (?,?,?,?)",
                               arguments: ["run-\(index)", index % 3, Data("body-\(index)".utf8), 1000 + index])
            }
        }
        let before = try await raw.read { try Row.fetchAll($0, sql: "SELECT id, revision, snapshot, updated_at FROM execution_snapshots ORDER BY rowid").map { [$0["id"] as String, "\($0["revision"] as Int64)", ($0["snapshot"] as Data).base64EncodedString(), "\($0["updated_at"] as Int64)"] } }
        let database = try InkuDatabase(url: url)
        let after = try await raw.read { try Row.fetchAll($0, sql: "SELECT id, revision, snapshot, updated_at FROM execution_snapshots ORDER BY rowid").map { [$0["id"] as String, "\($0["revision"] as Int64)", ($0["snapshot"] as Data).base64EncodedString(), "\($0["updated_at"] as Int64)"] } }
        #expect(before == after)
        #expect(try await raw.read { try Int.fetchOne($0, sql: "PRAGMA user_version") } == InkuDatabase.currentSchemaVersion)
        // Only the newest 100 rows (rowid 31...130) stay unchecked, so an interrupted run among them is still found.
        let unchecked = try await database.uncheckedExecutions().map(\.id)
        #expect(unchecked == (30..<130).reversed().map { "run-\($0)" })
        let marked = try await raw.read { try Int.fetchOne($0, sql: "SELECT COUNT(*) FROM execution_checks c JOIN execution_snapshots s ON s.id = c.execution_id AND s.revision = c.revision") }
        #expect(marked == 30)
        #expect(try await raw.read { try Int.fetchOne($0, sql: "SELECT COUNT(*) FROM execution_checks") } == 30)
    }

    @Test func checkedRowsAreNotReadAgainUntilTheRevisionMovesOn() async throws {
        let (directory, url) = try makeURL()
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: url)
        let first = try await database.compareAndSwapExecution(id: "a", expectedRevision: nil, snapshot: Data("1".utf8))
        let other = try await database.compareAndSwapExecution(id: "b", expectedRevision: nil, snapshot: Data("1".utf8))
        #expect(try await database.uncheckedExecutions().map(\.id) == ["b", "a"])
        try await database.markExecutionChecked(id: first.id, revision: first.revision)
        try await database.markExecutionChecked(id: other.id, revision: other.revision)
        #expect(try await database.uncheckedExecutions().isEmpty)
        // A resumed run advances its revision and is read again.
        let moved = try await database.compareAndSwapExecution(id: "a", expectedRevision: 0, snapshot: Data("2".utf8))
        let listed = try await database.uncheckedExecutions()
        #expect(listed.map(\.id) == ["a"] && listed.first?.revision == moved.revision)
        // A mark for the revision that was read earlier does nothing once the revision has moved on.
        try await database.markExecutionChecked(id: "a", revision: 0)
        #expect(try await database.uncheckedExecutions().map(\.id) == ["a"])
        try await database.markExecutionChecked(id: "a", revision: moved.revision)
        #expect(try await database.uncheckedExecutions().isEmpty)
        // A mark never touches the stored record.
        #expect(try await database.loadExecution(id: "a") == moved)
    }

    @Test func deletingAnExecutionDeletesItsCheckRow() async throws {
        let (directory, url) = try makeURL()
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: url)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        let run = try await database.compareAndSwapExecution(id: "gone", expectedRevision: nil, snapshot: Data("{}".utf8))
        try await database.markExecutionChecked(id: run.id, revision: run.revision)
        #expect(try await raw.read { try Int.fetchOne($0, sql: "SELECT COUNT(*) FROM execution_checks") } == 1)
        #expect(try await database.discardUnsavedExecution(id: "gone") == .discarded)
        #expect(try await raw.read { try Int.fetchOne($0, sql: "SELECT COUNT(*) FROM execution_checks") } == 0)
    }
}
