import CryptoKit
import Foundation
import SQLite3
import Testing
import InkuCore
import InkuPersistence
@testable import InkuHost

/// What a permanent deletion before 2026-12-25 left, a run and the whole record of its deleted work, goes at a start.
final class DeletedWorkCleanupTests: Sendable {
    private let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-deleted-cleanup-\(UUID())")
    deinit { try? FileManager.default.removeItem(at: root) }

    private static let source = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
    private static var now: Int64 { Int64(Date().timeIntervalSince1970 * 1000) }
    private var file: URL { root.appendingPathComponent("works.sqlite") }

    private func host(_ answer: HoleProvider.Answer) throws -> (database: InkuDatabase, host: PipelineHost) {
        let database = try InkuDatabase(url: file)
        return (database, PipelineHost(database: database, transport: HoleProvider(answer: answer), credentials: HoleCredentials()))
    }

    /// A drawing with the bundled plugin words, whose definitions the saved works share.
    private func drawing(_ authoring: GenerationAuthoring, language: String = "en") throws -> GenerationRequest {
        let words = try ExactJSON(data: InkuCore.savedWork(ExactJSON.object(["action": .string("work_plugin_context"), "work_kind": .string("new"),
            "language": .string(language), "packages": .array([]), "disabled_packages": .array([]), "imported": .array([]),
            "manifest": .object(["kind": .string("ddl"), "language": .string(language), "catalog": .object(["id": .string("default"), "mode": .string("fixed")]),
                "render_seed": .string("0"), "composition_read": .bool(true), "route": .string("stages"), "reads_images": .bool(false)])]).data))
        let definitions = try #require(words["definitions"].array), summaries = try #require(words["summaries"].array)
        let entries = try #require(ExactJSON(data: InkuCore.resolveMacroCatalog(ExactJSON.object(["maximum_entries": .integer(definitions.count), "language": .string(language),
            "canonical": .array(zip(definitions, summaries).enumerated().map { .object(["source_id": .string("work:\($0)"), "definition_json": .string($1.0.text), "summary": $1.1]) }),
            "legacy": .array([]), "bundled_packages": .array([])]).data))["entries"].array)
        var request = try fixture(authoring), configuration = try ExactJSON(data: request.configuration)
        configuration["language"] = .string(language)
        configuration["definitions"] = .array(entries.map { $0["definition"] })
        configuration["macro_summaries"] = .array(entries.map { $0["summary"] })
        request.configuration = configuration.data
        return request
    }

    /// One value of the library, read or written past the app.
    @discardableResult
    private func sql(_ text: String) throws -> String? {
        var handle: OpaquePointer?, statement: OpaquePointer?
        defer { sqlite3_finalize(statement); sqlite3_close(handle) }
        guard sqlite3_open(file.path, &handle) == SQLITE_OK, sqlite3_prepare_v2(handle, text, -1, &statement, nil) == SQLITE_OK else {
            throw HostError("sql: \(String(cString: sqlite3_errmsg(handle)))")
        }
        let step = sqlite3_step(statement)
        guard step == SQLITE_ROW || step == SQLITE_DONE else { throw HostError("sql: \(String(cString: sqlite3_errmsg(handle)))") }
        return step == SQLITE_ROW ? sqlite3_column_text(statement, 0).map { String(cString: $0) } : nil
    }

    private func deleteAsBefore(_ workID: String) throws {
        try sql("UPDATE lineage_nodes SET state = 'tombstone', history_id = NULL, description_hash = NULL, render_hash = NULL WHERE history_id = '\(workID)'")
        try sql("DELETE FROM history WHERE id = '\(workID)'")
    }

    /// A start: how many runs it changed. The next start must write nothing.
    @discardableResult
    private func start(before cutoff: Int64? = nil) async throws -> Int {
        let changed = try await InkuDatabase(url: file).cleanUpAfterDeletedWorks(before: cutoff ?? Self.now)
        let bytes = try Data(contentsOf: file)
        #expect(try await InkuDatabase(url: file).cleanUpAfterDeletedWorks(before: cutoff ?? Self.now) == 0)
        #expect(try Data(contentsOf: file) == bytes)
        return changed
    }

    private func isStored(_ executionID: String) throws -> Bool { try sql("SELECT 1 FROM execution_snapshots WHERE id = '\(executionID)'") != nil }
    /// The full records of saved works.
    private func records() throws -> String? { try sql("SELECT COUNT(*) FROM effect_acknowledgements WHERE effect_id GLOB 'save-render:*' AND instr(CAST(acknowledgement AS TEXT), 'performance')") }

    /// Whether saved works use shared definitions. Every record that uses them must be a full one.
    private func sharesBodies() throws -> Bool {
        #expect(try sql("SELECT COUNT(*) FROM saved_context_body_refs WHERE NOT EXISTS (SELECT 1 FROM effect_acknowledgements a WHERE a.execution_id = saved_context_body_refs.execution_id AND a.effect_id = saved_context_body_refs.effect_id AND length(a.acknowledgement) > 100)") == "0")
        let refs = try sql("SELECT COUNT(*) FROM saved_context_body_refs"), bodies = try sql("SELECT COUNT(*) FROM saved_context_bodies")
        #expect((refs == "0") == (bodies == "0"))
        return refs != "0"
    }

    /// Gives a saved work's record the number an adoption gave it before 2026-12-25.
    private func misnumber() throws {
        for table in ["effect_acknowledgements", "saved_context_body_refs"] {
            try sql("UPDATE \(table) SET effect_id = 'save-render:' || (substr(effect_id, 13) + 1000) WHERE effect_id GLOB 'save-render:*'")
        }
    }

    enum End: CaseIterable { case failed, waiting, cancelled }
    @Test(arguments: End.allCases) func aRunLeftByADeletionGoes(end: End) async throws {
        let (_, host) = try host(end == .failed ? .fails : .proposes)
        let view = try await host.generate(drawing(.directDDL(Self.source)))
        if end == .cancelled { _ = try await host.cancel(executionID: view.executionID) }
        try deleteAsBefore(#require(view.savedWorkID))
        #expect(try records() == "1" && sharesBodies())
        #expect(try await start() == 1)
        #expect(try !isStored(view.executionID) && records() == "0" && !sharesBodies())
    }

    /// The deleted work's record goes, the work that is left keeps everything it had.
    @Test func theRunOfAWorkThatIsLeftStaysWithoutTheDeletedWorksText() async throws {
        let (database, host) = try host(.proposes)
        let first = try await host.generate(drawing(.directDDL(Self.source)))
        let digest = try ExactJSON(data: #require(first.patchProposalJSON)).requiredString("proposal_digest")
        let second = try await host.perform(executionID: first.executionID, command: .approvePatch(expectedRevision: first.revision, proposalDigest: digest))
        let (gone, left) = (try #require(first.savedWorkID), try #require(second.savedWorkID))
        try deleteAsBefore(gone)
        let backup = root.appendingPathComponent("backup.sqlite")
        try await database.backup(to: backup)
        func facts() async throws -> [String] {
            let (database, host) = try self.host(.fails)
            let context = try await host.savedAuthoringContext(workID: left), view = try await host.restore(executionID: second.executionID)
            let list = try await database.libraryPage(limit: 10).items.map(\.id).joined()
            let kept = try await InkuDatabase(url: file).discardUnsavedExecution(id: second.executionID, backupURL: backup)
            return [String(decoding: context.authorityJSON, as: UTF8.self), String(decoding: context.document ?? Data(), as: UTF8.self),
                    view.phase, view.svg ?? "", list, "\(kept)", try await host.drawingLogs().map(\.id).joined()]
        }
        let before = try await facts()
        #expect(try await start() == 1)
        #expect(try await facts() == before && before[4] == left)
        #expect(try records() == "1" && isStored(second.executionID) && sharesBodies())
        // Deleted now, it takes the run with it.
        #expect(try await InkuDatabase(url: file).permanentlyDelete(ids: [left], requireTrashed: false) == 1)
        #expect(try !isStored(second.executionID))
    }

    /// The run holds a description, a DDL or a picture no work had; only the deleted work's record goes.
    @Test(arguments: ["description", "ddl", "picture"]) func aRunHoldingWhatNoWorkHadStays(what: String) async throws {
        let provider = HoleProvider(answer: what == "ddl" ? .fails : what == "description" ? .drawsThenWaits : .draws)
        let database = try InkuDatabase(url: file), stopped = root.appendingPathComponent("stopped.sqlite")
        let host = PipelineHost(database: database, transport: provider, credentials: HoleCredentials())
        let saved = try await host.generate(drawing(what == "ddl" ? .directDDL(Self.source) : .description("a red circle", autoCatalog: false)))
        if what == "description" {
            let task = Task { try await host.perform(executionID: saved.executionID,
                command: .generateFromDescription(expectedRevision: saved.revision, description: "the sea at night", autoCatalog: false)) }
            try await provider.asked()
            _ = try await host.cancel(executionID: saved.executionID); _ = try? await task.value
        } else {
            let command: PipelineCommand = what == "ddl" ? .commitUserDDL(expectedRevision: saved.revision, source: "think of the sea.")
                : .generateFromDescription(expectedRevision: saved.revision, description: "a red circle", autoCatalog: false)
            _ = try await host.perform(executionID: saved.executionID, command: command) { [file] event in
                if what == "picture", case .changed(let view) = event, view.svg != nil, view.savedWorkID == nil { try? FileManager.default.copyItem(at: file, to: stopped) }
            }
            if what == "picture" { _ = try FileManager.default.replaceItemAt(file, withItemAt: stopped) }
        }
        try deleteAsBefore(#require(saved.savedWorkID))
        #expect(try records() == "1" && sharesBodies())
        #expect(try await start() == 1)
        #expect(try isStored(saved.executionID) && records() == "0" && !sharesBodies())
    }

    @Test func aTrashedWorkKeepsItsRunAndRecord() async throws {
        let (database, host) = try host(.fails)
        let view = try await host.generate(drawing(.directDDL(Self.source)))
        #expect(try await database.setTrashed(ids: [#require(view.savedWorkID)], trashed: true) == 1)
        #expect(try await start() == 0)
        #expect(try isStored(view.executionID) && records() == "1")
    }

    @Test func aDrawingThatWasNeverSavedStays() async throws {
        let (_, host) = try host(.draws)
        var request = try drawing(.description("a red circle", autoCatalog: false))
        request.saveHistory = false
        let view = try await host.generate(request)
        #expect(try await start() == 0)
        #expect(try await self.host(.fails).host.saveCandidate(executionID: view.executionID).id == view.candidateWork?.id)
    }

    @Test func aRunInUseOrWrittenAfterTheStartWaits() async throws {
        let (_, host) = try host(.fails)
        let view = try await host.generate(drawing(.directDDL(Self.source)))
        try deleteAsBefore(#require(view.savedWorkID))
        let written = try #require(try sql("SELECT updated_at FROM execution_snapshots").flatMap(Int64.init))
        #expect(try await start(before: written - 1) == 0)
        let database = try InkuDatabase(url: file)
        await database.beginExecutionUse(view.executionID)
        #expect(await database.cleanUpAfterDeletedWorks(before: written) == 0)
        #expect(try records() == "1" && isStored(view.executionID))
        await database.endExecutionUse(view.executionID)
        #expect(await database.cleanUpAfterDeletedWorks(before: written) == 1)
        #expect(try !isStored(view.executionID))
    }

    @Test(arguments: ["snapshot", "record"]) func whatCannotBeReadStaysAndStopsNothing(what: String) async throws {
        let (_, host) = try host(.fails)
        let broken = try await host.generate(drawing(.directDDL(Self.source))), other = try await host.generate(drawing(.directDDL(Self.source)))
        for view in [broken, other] { try deleteAsBefore(#require(view.savedWorkID)) }
        // Both runs stand where their work was saved, so only reading tells them apart.
        try sql("UPDATE effect_acknowledgements SET revision = (SELECT revision FROM execution_snapshots WHERE id = execution_id) WHERE effect_id GLOB 'save-render:*'")
        let garbage = "CAST('{' || hex(zeroblob(100)) AS BLOB)"
        if what == "snapshot" { try sql("UPDATE execution_snapshots SET snapshot = \(garbage) WHERE id = '\(broken.executionID)'") }
        else { try sql("UPDATE effect_acknowledgements SET acknowledgement = \(garbage) WHERE execution_id = '\(broken.executionID)' AND effect_id GLOB 'save-render:*'") }
        #expect(try await start() == (what == "snapshot" ? 2 : 1))
        #expect(try isStored(broken.executionID) && !isStored(other.executionID) && records() == "0")
    }

    @Test func recordsOfRefusedPicturesGoButThoseOfThisStart() async throws {
        let database = try InkuDatabase(url: file)
        for (id, snapshot) in [("draft", Data(#"{"schema":"other"}"#.utf8)), ("refused", try JSONEncoder().encode(StoredSVGFailure(description: "the sea", models: .init(), limitMiB: 32)))] {
            _ = try await database.compareAndSwapExecution(id: id, expectedRevision: nil, snapshot: snapshot)
        }
        let written = try #require(try sql("SELECT updated_at FROM execution_snapshots WHERE id = 'refused'").flatMap(Int64.init))
        #expect(try await start(before: written - 1) == 0)
        await database.beginExecutionUse("refused")
        #expect(await database.cleanUpAfterDeletedWorks(before: written) == 0)
        await database.endExecutionUse("refused")
        #expect(try await start(before: written) == 1)
        #expect(try !isStored("refused") && isStored("draft"))
    }

    /// The picture on the way was offered, and the run went on before the author adopted it.
    @Test(arguments: [false, true]) func anAdoptedPictureIsFoundByItsWork(savedBefore: Bool) async throws {
        let (database, host) = try host(.proposes)
        var request = try drawing(.directDDL(Self.source))
        request.saveHistory = false
        let view = try await host.generate(request)
        #expect(view.phase == "awaiting_patch_approval")
        let work = try await host.saveCandidate(executionID: view.executionID)
        if savedBefore {
            try misnumber()
            await #expect(throws: (any Error).self) { try await host.savedAuthoringContext(workID: work.id) }
            #expect(try await InkuDatabase(url: file).cleanUpAfterDeletedWorks(before: Self.now) == 0)
            // A process of its own could be drawing on.
            await database.beginExecutionUse(view.executionID)
            #expect(try await database.renumberAdoptedSaves() == 0)
            await database.endExecutionUse(view.executionID)
        }
        #expect(try await database.renumberAdoptedSaves() == (savedBefore ? 1 : 0))
        #expect(try await database.renumberAdoptedSaves() == 0)
        let context = try await host.savedAuthoringContext(workID: work.id)
        #expect(try ExactJSON(data: #require(context.document))["source"].string == work.ddl && sharesBodies())
        #expect(try await InkuDatabase(url: file).permanentlyDelete(ids: [work.id], requireTrashed: false) == 1)
        #expect(try records() == "0" && !isStored(view.executionID) && !sharesBodies())
    }

    @Test(arguments: ["another work", "no work", "the work twice", "another text"]) func aRecordThatIsNotSurelyTheWorksKeepsItsNumber(names: String) async throws {
        let (database, host) = try host(.proposes)
        let view = try await host.generate(drawing(.directDDL(Self.source))), id = try #require(view.savedWorkID)
        #expect(try await host.cancel(executionID: view.executionID).phase == "cancelled")
        try misnumber()
        switch names {
        case "the work twice": try sql("INSERT INTO effect_acknowledgements SELECT execution_id, effect_id || '0', revision, snapshot_sha256, acknowledgement, save_payload_sha256 FROM effect_acknowledgements WHERE effect_id GLOB 'save-render:*'")
        case "another text": try sql("UPDATE history SET ddl = ddl || ' '")
        default: try sql("UPDATE effect_acknowledgements SET acknowledgement = CAST(\(names == "no work" ? "json_remove(CAST(acknowledgement AS TEXT), '$.work_id')" : "json_set(CAST(acknowledgement AS TEXT), '$.work_id', 'other_1')") AS BLOB) WHERE effect_id GLOB 'save-render:*'")
        }
        let bytes = try Data(contentsOf: file)
        #expect(try await database.renumberAdoptedSaves() == 0)
        #expect(try Data(contentsOf: file) == bytes)
        guard names == "the work twice" || names == "another text" else { return }
        // Deleting the work takes its text from every record of it, whatever their numbers, also while the run is in use.
        let another = try InkuDatabase(url: file)
        await another.beginExecutionUse(view.executionID)
        #expect(try await another.permanentlyDelete(ids: [id], requireTrashed: false) == 1)
        #expect(try records() == "0" && !sharesBodies() && isStored(view.executionID))
        #expect(try await start() == 1)
        #expect(try !isStored(view.executionID))
    }

    /// The move to Saijiki v5 changed the words of an adopted work and did not find its record.
    @Test func anAdoptedWorkWhoseWordsChangedSinceStaysReadable() async throws {
        let old = "隅に、青い円を1個置く。"
        let view = try await host(.fails).host.generate(drawing(.directDDL("横0.5、縦0.5に、赤い円を1個置く。"), language: "ja"))
        let id = try #require(view.savedWorkID)
        try misnumber()
        try sql("UPDATE history SET ddl = '\(old)', instruction_lang_resolved = 'ja'")
        try sql("""
            UPDATE effect_acknowledgements SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT), '$.performance.document.source', '\(old)',
            '$.performance.document.saijiki', 'inku.saijiki.v4', '$.performance.ddl_digest', '\(SHA256.hash(data: Data(old.utf8)).map { String(format: "%02x", $0) }.joined())') AS BLOB) WHERE effect_id GLOB 'save-render:*'
            """)
        try sql("DROP TABLE saijiki_migration"); try sql("DELETE FROM schema_migrations WHERE identifier GLOB 'swift-v20*'"); try sql("PRAGMA user_version = 19")
        let (database, host) = try host(.fails)
        #expect(try await database.work(id: id)?.ddl != old)
        let music = try await host.onpu(workID: id, drawingLimits: nil)
        #expect(try await database.renumberAdoptedSaves() == 0)
        #expect(try await host.onpu(workID: id, drawingLimits: nil) == music)
        #expect(try await start() == 0)
        #expect(try records() == "1" && sharesBodies())
        #expect(try await InkuDatabase(url: file).permanentlyDelete(ids: [id], requireTrashed: false) == 1)
        #expect(try records() == "0" && !isStored(view.executionID) && !sharesBodies())
    }

    /// The record names a work that is still there and whose ID is not one of the run's.
    @Test func aRunWhoseRecordNamesAnyWorkThatIsLeftStays() async throws {
        let (_, host) = try host(.fails)
        let view = try await host.generate(drawing(.directDDL(Self.source)))
        try sql("UPDATE history SET id = 'other'"); try sql("UPDATE lineage_nodes SET history_id = 'other'")
        try sql("UPDATE effect_acknowledgements SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT), '$.work_id', 'other') AS BLOB) WHERE effect_id GLOB 'save-render:*'")
        #expect(try await start() == 0)
        #expect(try isStored(view.executionID) && records() == "1" && sharesBodies())
    }
}
