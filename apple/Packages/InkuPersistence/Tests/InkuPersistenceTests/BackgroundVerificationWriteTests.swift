import Foundation
import GRDB
import Testing
@testable import InkuPersistence

private final class Done: @unchecked Sendable { var value = false }

struct BackgroundVerificationWriteTests {
    /// A long read on a connection opened SQLITE_OPEN_READONLY makes a writer's BEGIN IMMEDIATE fail at once
    /// with SQLITE_IOERR_LOCK instead of waiting. The background check must not open its connection that way.
    @Test func writesDuringTheBackgroundCheckWaitInsteadOfFailingWithAnIOError() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-bgverify-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: url)
        for index in 0..<20 {
            _ = try await database.compareAndSwapExecution(id: "run-\(index)", expectedRevision: nil, snapshot: Data(count: 20_000_000))
        }
        let done = Done()
        let check = Task { defer { done.value = true }; try await InkuDatabase.verifyInBackground(url: url) }
        try await Task.sleep(nanoseconds: 30_000_000)
        var attempts = 0
        var failures: [String] = []
        let start = Date()
        while !done.value, Date().timeIntervalSince(start) < 30 {
            do { try await database.markExecutionChecked(id: "run-\(attempts % 20)", revision: 0) }
            catch { failures.append("\(error)") }
            attempts += 1
            try await Task.sleep(nanoseconds: 5_000_000)
        }
        try await check.value
        #expect(attempts > 0)
        #expect(failures.isEmpty, "writes failed during the background check: \(failures.first ?? "")")
        #expect(try await database.uncheckedExecutions().count < 20)
    }
}
