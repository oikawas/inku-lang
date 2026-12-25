import Foundation
import Testing
import InkuPersistence
@testable import InkuHost

/// A run whose picture on the way was saved goes on without a new picture; deleting its works takes the run's text too.
struct SavedRunDeletionTests {
    private static let source = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."

    private func run(_ answer: HoleProvider.Answer, in folder: URL? = nil,
                     then continueRun: (PipelineHost, PipelineView) async throws -> PipelineView) async throws -> (InkuDatabase, PipelineView) {
        let folder = folder ?? FileManager.default.temporaryDirectory.appendingPathComponent("inku-saved-run-\(UUID())")
        let url = folder.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: url)
        let host = PipelineHost(database: database, transport: HoleProvider(answer: answer), credentials: NoCredentials())
        let view = try await continueRun(host, try await host.generate(fixture(.directDDL(Self.source))))
        // Another opening of the library, where nothing uses the run.
        return (try InkuDatabase(url: url), view)
    }

    private func runGoes(_ database: InkuDatabase, _ view: PipelineView, works: Int) async throws -> Bool {
        let ids = try await database.list().map(\.id)
        #expect(ids.count == works)
        #expect(try await database.permanentlyDelete(ids: ids, requireTrashed: false) == works)
        return try await database.loadExecution(id: view.executionID) == nil
    }

    @Test func aRunWhoseCompletionFailedGoesWithItsWork() async throws {
        let (database, view) = try await run(.fails) { $1 }
        #expect(view.phase == "needs_user_edit")
        #expect(try await runGoes(database, view, works: 1))
    }

    @Test func aRunWhoseCompletionWasDeclinedGoesWithItsWork() async throws {
        let (database, view) = try await run(.proposes) { host, waiting in
            #expect(waiting.phase == "awaiting_patch_approval")
            let digest = try ExactJSON(data: #require(waiting.patchProposalJSON)).requiredString("proposal_digest")
            return try await host.perform(executionID: waiting.executionID, command: .declinePatch(proposalDigest: digest))
        }
        #expect(view.phase == "needs_user_edit")
        #expect(try await runGoes(database, view, works: 1))
    }

    @Test func aRunWaitingForApprovalGoesWithItsWork() async throws {
        let (database, view) = try await run(.proposes) { $1 }
        #expect(view.phase == "awaiting_patch_approval")
        #expect(try await runGoes(database, view, works: 1))
    }

    @Test func aRunWhoseCompletionWasApprovedGoesWithItsWorks() async throws {
        let (database, view) = try await run(.proposes) { host, waiting in
            let digest = try ExactJSON(data: #require(waiting.patchProposalJSON)).requiredString("proposal_digest")
            return try await host.perform(executionID: waiting.executionID, command: .approvePatch(expectedRevision: waiting.revision, proposalDigest: digest))
        }
        #expect(view.phase == "completed")
        #expect(try await runGoes(database, view, works: 2))
    }

    @Test func aRunWrittenOnWithoutAPictureStays() async throws {
        let (database, view) = try await run(.fails) { host, saved in
            try await host.perform(executionID: saved.executionID, command: .commitUserDDL(expectedRevision: saved.revision, source: "think of the sea."))
        }
        #expect(view.savedWorkID == nil && view.visibleDDL == "think of the sea.")
        #expect(try await !runGoes(database, view, works: 1))
    }

    /// The app stopped after the author's new text, before the answer to its commit or before its picture was saved.
    @Test(arguments: [true, false]) func aRunStoppedOnNewTextStays(beforeItsCommit: Bool) async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-saved-run-\(UUID())")
        let stopped = folder.appendingPathExtension("stopped")
        let (_, view) = try await run(.fails, in: folder) { host, saved in
            try await host.perform(executionID: saved.executionID,
                command: .commitUserDDL(expectedRevision: saved.revision, source: "place one red circle at center.")) { event in
                if case .changed(let view) = event, beforeItsCommit ? view.phase == "awaiting_visible_ddl_commit" && view.savedWorkID != nil
                    : view.svg != nil && view.savedWorkID == nil {
                    try? FileManager.default.copyItem(at: folder, to: stopped)
                }
            }
        }
        #expect(try await !runGoes(InkuDatabase(url: stopped.appendingPathComponent("works.sqlite")), view, works: 1))
    }
}

private struct NoCredentials: CredentialStore {
    func key(for credentialID: String) async throws -> String? { nil }
}

private struct HoleProvider: ProviderTransport {
    enum Answer { case fails, proposes }
    let answer: Answer

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        guard value["tag"].string == "complete_visible_ddl_holes" else { throw HostError("unexpected_provider_action") }
        if answer == .fails {
            return ExactJSON.object(["tag": .string("provider_failed"), "identity": value["identity"],
                "failure": .string("transport_unavailable"), "elapsed_ms": .string("1")]).data
        }
        let message = try ExactJSON(data: Data(try value["payload"]["prompt"].requiredString("message").utf8))
        guard let hole = message["selected_holes"].array?.first, let id = hole["id"].string, let source = hole["source"].string else {
            throw HostError("completion_fixture_missing_hole")
        }
        let result: ExactJSON = .object(["results": .array([.object(["id": .string(id), "status": .string("proposed"),
            "replacement": .string(source.replacingOccurrences(of: " randomly", with: ""))])])])
        return ExactJSON.object(["tag": .string("visible_ddl_hole_patch_generated"), "identity": value["identity"],
            "response": .string(result.text), "elapsed_ms": .string("1")]).data
    }
}
