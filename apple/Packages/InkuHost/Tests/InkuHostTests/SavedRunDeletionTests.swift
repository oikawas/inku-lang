import Foundation
import Testing
import InkuPersistence
@testable import InkuHost

/// A run whose picture on the way was saved goes on without a new picture; deleting its works takes the run's text too.
final class SavedRunDeletionTests: Sendable {
    /// Every library of a test; it goes with the test.
    private let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-saved-run-\(UUID())")
    deinit { try? FileManager.default.removeItem(at: root) }

    private static let source = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."

    private func run(_ answer: HoleProvider.Answer, in folder: URL? = nil,
                     then continueRun: (PipelineHost, PipelineView) async throws -> PipelineView) async throws -> (InkuDatabase, PipelineView) {
        let folder = folder ?? root.appendingPathComponent(UUID().uuidString)
        let url = folder.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: url)
        let host = PipelineHost(database: database, transport: HoleProvider(answer: answer), credentials: HoleCredentials())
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
        let folder = root.appendingPathComponent(UUID().uuidString)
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

    // A run cancelled after its picture was saved. The host clears `savedWorkID` then, so its text tells what it holds.

    private typealias Library = (url: URL, database: InkuDatabase, host: PipelineHost)

    private func library(_ transport: any ProviderTransport, at folder: URL? = nil) throws -> Library {
        let folder = folder ?? root.appendingPathComponent(UUID().uuidString)
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        return (folder, database, PipelineHost(database: database, transport: transport, credentials: HoleCredentials()))
    }

    /// Whether the run goes once its works are deleted one by one, in another opening of the library.
    private func cancelledRunGoes(_ folder: URL, _ executionID: String, works: Int, reversed: Bool = false) async throws -> Bool {
        #expect(try await library(HoleProvider(answer: .fails), at: folder).host.restore(executionID: executionID).phase == "cancelled")
        let database = try library(HoleProvider(answer: .fails), at: folder).database
        let ids = try await database.list().map(\.id).sorted()
        #expect(ids.count == works)
        for id in reversed ? ids.reversed() : ids {
            #expect(try await database.loadExecution(id: executionID) != nil)
            #expect(try await database.permanentlyDelete(ids: [id], requireTrashed: false) == 1)
        }
        return try await database.loadExecution(id: executionID) == nil
    }

    /// The run that saved the only work.
    private func executionID(in database: InkuDatabase) async throws -> String {
        String(try #require(try await database.list().first).id.prefix { $0 != "_" })
    }

    @Test func aRunStoppedDuringItsCompletionGoesWithItsWork() async throws {
        let provider = HoleProvider(answer: .waits)
        let (folder, database, host) = try library(provider)
        let task = Task { try await host.generate(fixture(.directDDL(Self.source))) }
        try await provider.asked()
        let id = try await executionID(in: database)
        #expect(try await host.cancel(executionID: id).phase == "cancelled")
        _ = try? await task.value
        #expect(try await cancelledRunGoes(folder, id, works: 1))
    }

    @Test func aRunInterruptedDuringItsCompletionGoesWithItsWork() async throws {
        let provider = HoleProvider(answer: .waits)
        let (folder, database, host) = try library(provider)
        let task = Task { try await host.generate(fixture(.directDDL(Self.source))) }
        try await provider.asked()
        let id = try await executionID(in: database)
        let stopped = folder.appendingPathExtension("stopped")
        try FileManager.default.copyItem(at: folder, to: stopped)
        _ = try await host.cancel(executionID: id); _ = try? await task.value
        try await library(HoleProvider(answer: .fails), at: stopped).host.cancelInterruptedExecutionsAtStartup()
        #expect(try await cancelledRunGoes(stopped, id, works: 1))
    }

    @Test func aRunRefusedBeforeItsCompletionWasSentGoesWithItsWork() async throws {
        let runtime = ChatGPTPlanRuntime(directory: root.appendingPathComponent("plan"))
        let (folder, database, host) = try library(PersonalPlanRoutingTransport(ordinary: HoleProvider(answer: .fails), runtime: runtime))
        do {
            _ = try await host.generate(fixture(.directDDL(Self.source)))
            Issue.record("The completion was sent without a model")
        } catch let error as HostError { #expect(error.savedBeforeCompletion) }
        #expect(try await cancelledRunGoes(folder, executionID(in: database), works: 1))
    }

    /// Two works of one run with different texts; the run waits for the author on the second's.
    private func twoWorks(_ host: PipelineHost) async throws -> PipelineView {
        let first = try await host.generate(fixture(.directDDL(Self.source)))
        let digest = try ExactJSON(data: #require(first.patchProposalJSON)).requiredString("proposal_digest")
        let declined = try await host.perform(executionID: first.executionID, command: .declinePatch(proposalDigest: digest))
        let second = try await host.perform(executionID: first.executionID,
            command: .commitUserDDL(expectedRevision: declined.revision, source: Self.source.replacingOccurrences(of: "orange", with: "blue")))
        #expect(second.phase == "awaiting_patch_approval" && second.savedWorkID != nil && second.savedWorkID != first.savedWorkID)
        return second
    }

    @Test(arguments: [false, true]) func aCancelledRunOfTwoWorksGoesWithTheLast(reversed: Bool) async throws {
        let (folder, _, host) = try library(HoleProvider(answer: .proposes))
        let view = try await twoWorks(host)
        _ = try await host.cancel(executionID: view.executionID)
        #expect(try await cancelledRunGoes(folder, view.executionID, works: 2, reversed: reversed))
    }

    /// The work whose text the run holds was deleted before the run was cancelled.
    @Test func aRunCancelledAfterItsOwnWorkWasDeletedGoesWithTheOther() async throws {
        let (folder, database, host) = try library(HoleProvider(answer: .proposes))
        let view = try await twoWorks(host)
        let id = try #require(view.savedWorkID)
        #expect(try await library(HoleProvider(answer: .fails), at: folder).database.permanentlyDelete(ids: [id], requireTrashed: false) == 1)
        let left = try #require(try await database.acknowledgement(executionID: view.executionID, effectID: "save-render:" + id.split(separator: "_").last!))
        #expect(!String(decoding: left, as: UTF8.self).contains("circles"))
        _ = try await host.cancel(executionID: view.executionID)
        #expect(try await cancelledRunGoes(folder, view.executionID, works: 1))
    }

    /// Drawing from the description again was stopped: only a description the author changed is not saved.
    @Test(arguments: ["a red circle", "the sea at night"]) func aRunCancelledWhileDrawnAgainStaysForItsNewDescription(description: String) async throws {
        let provider = HoleProvider(answer: .drawsThenWaits)
        let (folder, _, host) = try library(provider)
        let saved = try await host.generate(fixture(.description("a red circle", autoCatalog: false)))
        #expect(saved.phase == "completed")
        let task = Task {
            try await host.perform(executionID: saved.executionID,
                command: .generateFromDescription(expectedRevision: saved.revision, description: description, autoCatalog: false))
        }
        try await provider.asked()
        _ = try await host.cancel(executionID: saved.executionID); _ = try? await task.value
        #expect(try await cancelledRunGoes(folder, saved.executionID, works: 1) == (description == "a red circle"))
    }

    /// The app stopped with a new picture of the same text not saved yet; the run can still save it.
    @Test func aRunHoldingAnUnsavedPictureOfTheSameTextStays() async throws {
        let (folder, _, host) = try library(HoleProvider(answer: .draws))
        let stopped = folder.appendingPathExtension("stopped")
        let saved = try await host.generate(fixture(.description("a red circle", autoCatalog: false)))
        _ = try await host.perform(executionID: saved.executionID,
            command: .generateFromDescription(expectedRevision: saved.revision, description: "a red circle", autoCatalog: false)) { event in
            if case .changed(let view) = event, view.svg != nil, view.savedWorkID == nil { try? FileManager.default.copyItem(at: folder, to: stopped) }
        }
        let view = try await library(HoleProvider(answer: .fails), at: stopped).host.restore(executionID: saved.executionID)
        #expect(view.svg != nil && view.savedWorkID == nil)
        #expect(try await !runGoes(library(HoleProvider(answer: .fails), at: stopped).database, view, works: 1))
    }

    /// The app stopped after the author's new text, before the answer to its commit or before its picture was saved.
    @Test(arguments: [true, false]) func aRunCancelledOnNewTextStays(beforeItsCommit: Bool) async throws {
        let (folder, _, host) = try library(HoleProvider(answer: .fails))
        let stopped = folder.appendingPathExtension("stopped")
        let saved = try await host.generate(fixture(.directDDL(Self.source)))
        _ = try await host.perform(executionID: saved.executionID,
            command: .commitUserDDL(expectedRevision: saved.revision, source: "place one red circle at center.")) { event in
            if case .changed(let view) = event, beforeItsCommit ? view.phase == "awaiting_visible_ddl_commit" && view.savedWorkID != nil
                : view.svg != nil && view.savedWorkID == nil {
                try? FileManager.default.copyItem(at: folder, to: stopped)
            }
        }
        let reopened = try library(HoleProvider(answer: .fails), at: stopped).host
        if beforeItsCommit { await reopened.cancelInterruptedExecutionsAtStartup() } else { _ = try await reopened.cancel(executionID: saved.executionID) }
        #expect(try await !cancelledRunGoes(stopped, saved.executionID, works: 1))
    }
}

struct HoleCredentials: CredentialStore {
    func key(for credentialID: String) async throws -> String? { nil }
}

struct HoleProvider: ProviderTransport {
    enum Answer { case fails, proposes, waits, draws, drawsThenWaits }
    let answer: Answer
    private let waiting = AsyncStream<Void>.makeStream()
    private let asks = Asks()
    private actor Asks { private var count = 0; func next() -> Int { count += 1; return count } }
    init(answer: Answer) { self.answer = answer }

    /// Returns once a question is left without an answer; only cancelling the run ends it.
    func asked() async throws {
        let limit = Task { try await Task.sleep(for: .seconds(20)); waiting.continuation.finish() }
        defer { limit.cancel() }
        for await _ in waiting.stream { return }
        throw HostError("provider_not_asked")
    }

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        let ask = await asks.next()
        if answer == .waits || answer == .drawsThenWaits && ask > 1 {
            waiting.continuation.yield()
            try await Task.sleep(for: .seconds(60))
        }
        if answer == .draws || answer == .drawsThenWaits {
            return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
                "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
        }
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
