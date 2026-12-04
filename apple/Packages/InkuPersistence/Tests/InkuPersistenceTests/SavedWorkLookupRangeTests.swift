import Foundation
import GRDB
import Testing
@testable import InkuPersistence

struct SavedWorkLookupRangeTests {
    private func makeURL() throws -> (URL, URL) {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-range-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return (directory, directory.appendingPathComponent("works.sqlite"))
    }

    @Test func savedWorkLookupDoesNotPickUpAnotherExecutionsWorks() async throws {
        let (directory, url) = try makeURL()
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: url)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        try await raw.write { db in
            // "run" and "run_x" share a head; "run_x" is a different execution whose own works start with "run_x_".
            for id in ["run_x_1", "run_x_2", "run`1", "run-1"] {
                try db.execute(sql: "INSERT INTO history (id,at,input,score,svg) VALUES (?,1,'fixture','{}','<svg/>')", arguments: [id])
            }
        }
        #expect(try await database.hasSavedWorks(executionID: "run") == false)
        #expect(try await database.hasSavedWorks(executionID: "run_x") == true)
        try await raw.write { db in
            try db.execute(sql: "INSERT INTO history (id,at,input,score,svg) VALUES ('run_3',1,'fixture','{}','<svg/>')")
        }
        #expect(try await database.hasSavedWorks(executionID: "run") == true)
        #expect(try await database.hasSavedWorks(executionID: "ru") == false)
    }

    @Test func discardKeepsALinkedExecutionByTheRangeLookupOnly() async throws {
        let (directory, url) = try makeURL()
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: url)
        let raw = try DatabaseQueue(path: url.path)
        defer { try? raw.close() }
        _ = try await database.compareAndSwapExecution(id: "run", expectedRevision: nil, snapshot: Data("{}".utf8))
        _ = try await database.compareAndSwapExecution(id: "run_x", expectedRevision: nil, snapshot: Data("{}".utf8))
        try await raw.write { db in
            try db.execute(sql: "INSERT INTO history (id,at,input,score,svg) VALUES ('run_x_1',1,'fixture','{}','<svg/>')")
        }
        #expect(try await database.discardUnsavedExecution(id: "run") == .discarded)
        #expect(try await database.discardUnsavedExecution(id: "run_x") == .kept(.linked))
    }
}
