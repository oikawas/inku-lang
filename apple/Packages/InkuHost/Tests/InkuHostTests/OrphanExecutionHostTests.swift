import Foundation
import Testing
import InkuPersistence
@testable import InkuHost

struct OrphanExecutionHostTests {
    @Test func discardedCandidateCannotBeSaved() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-cleanup-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("db.sqlite"))
        let host = PipelineHost(database: database)
        _ = try await database.compareAndSwapExecution(id: "gone", expectedRevision: nil, snapshot: Data("{}".utf8))
        #expect(try await host.discardUnsavedExecution(id: "gone") == .discarded)
        do { _ = try await host.saveCandidate(executionID: "gone"); Issue.record("saved a deleted candidate") }
        catch let error as HostError { #expect(error.code == "candidate_not_found") }
        #expect(try await database.list().isEmpty)
    }

}
