import XCTest
import Foundation
import InkuCore
import InkuPersistence
import SQLite3
@testable import InkuHost

final class HostBoundaryTests: XCTestCase, @unchecked Sendable {
    func testUnrecordedModelsSurviveStorageAndFilter() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-unrecorded-models-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let row: ExactJSON = .object(["input": .string("test data"), "score": .object([:]),
            "render_hash": .string("render"), "description_hash": .string("description"),
            "stage1_model": .null, "stage2_model": .null])
        let work = try SavedRowFacts.work(row, id: "test", at: 1, svg: "<svg/>", elapsedMS: 0,
                                          visibility: "normal", lineageNodeID: "node")
        try await database.save(work, node: LineageNode(id: "node", historyID: work.id, at: 1))
        let loaded = try await database.work(id: work.id)
        XCTAssertNil(loaded?.stage1Model)
        XCTAssertNil(loaded?.stage2Model)
        let page = try await database.libraryPage(query: LibraryQuery(modelFilter: LibraryModelFilter(unrecorded: true)), limit: 10, includeSVG: false)
        XCTAssertEqual(page.items.map(\.id), [work.id])
    }

    func testCancelAllReleasesDatabaseExecutionUse() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-cancel-use-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: database, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let gate = CancelStartedGate()
        let request = try fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5."))
        let generation = Task { try await host.generate(request, onStarted: { id in await gate.enter(id) }) }
        let id = await gate.waitForStart()
        try await host.cancelAll()
        await gate.resume()
        _ = try? await generation.value
        let result = try await host.discardUnsavedExecution(id: id)
        XCTAssertNotEqual(result, .kept(.busy))
    }
    func testDrawingLogsKeepLegacySaijikiRecord() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-log-legacy-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: database, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let generated = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        let loaded = try await database.loadExecution(id: generated.executionID)
        let current = try XCTUnwrap(loaded)
        var wrapper = try XCTUnwrap(JSONSerialization.jsonObject(with: current.snapshot) as? [String: Any])
        let bytes = try XCTUnwrap(Data(base64Encoded: try XCTUnwrap(wrapper["snapshot"] as? String)))
        var core = try ExactJSON(data: bytes)
        XCTAssertEqual(core["document"]["saijiki"].string, "inku.saijiki.v5")
        let expectedView = try PipelineProjection.read(snapshot: bytes, facts: .object([
            "svg_refusal": .bool(false), "saved_revision": .bool(generated.savedWorkID != nil),
            "provider_failure": .bool(false)
        ]))["view"]
        core["document"]["saijiki"] = .string("inku.saijiki.v3")
        XCTAssertThrowsError(try PipelineProjection.read(snapshot: core.data, facts: .object([
            "svg_refusal": .bool(false), "saved_revision": .bool(generated.savedWorkID != nil),
            "provider_failure": .bool(false)
        ])))
        wrapper["snapshot"] = core.data.base64EncodedString()
        _ = try await database.compareAndSwapExecution(id: "legacy", expectedRevision: nil,
            snapshot: JSONSerialization.data(withJSONObject: wrapper))
        let logs = try await host.drawingLogs()
        XCTAssertEqual(logs.count, 2)
        let legacy = try XCTUnwrap(logs.first { $0.id == "legacy" })
        XCTAssertEqual(legacy.phase, core["phase"]["tag"].string ?? core["phase"].string)
        XCTAssertNil(legacy.logClosed)
        let modern = try XCTUnwrap(logs.first { $0.id == current.id })
        XCTAssertEqual(modern.phase, expectedView["phase"].string)
        XCTAssertEqual(modern.logClosed, expectedView["log_closed"].bool)
    }
    func testSavedRowKeepsSketchStates() async throws {
        for (mode, expected, text) in [("off", "off", Optional<String>.none), ("text", "supplemented", "a wide marsh"),
                                       ("empty", "not_needed", nil), ("failed", "fallback", nil)] {
            let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-row-sketch-\(UUID())")
            defer { try? FileManager.default.removeItem(at: folder) }
            let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
            let host = PipelineHost(database: database, transport: RowSketchProvider(mode: mode), credentials: EmptyCredentials())
            let request = try fixture(.description("a crane in a marsh", autoCatalog: false, sketch: mode == "off" ? .off : .on))
            let view = try await host.generate(request)
            let loaded = try await database.work(id: XCTUnwrap(view.savedWorkID))
            let work = try XCTUnwrap(loaded)
            XCTAssertEqual(work.sketchState, expected, mode)
            XCTAssertEqual(work.sketchText, text, mode)
            let catalogs = try PipelineDefaults.call(.object(["action": .string("color_catalogs")]))
            let catalog = try XCTUnwrap(catalogs["catalogs"].array?.first { $0["id"].string == work.renderColorCatalogID })
            XCTAssertEqual(work.renderColorCatalogName, catalog["name"].string)
            XCTAssertEqual(work.renderColorCatalogSub, catalog["sub"].string)
        }
    }
    func testUnknownCatalogKeepsLabelsEmpty() {
        var work = SavedWork(id: "unknown", at: 0, input: "", score: "{}", svg: "", renderColorCatalogID: "missing")
        SavedRowFacts.setCatalogLabels(&work, catalogs: [.object(["id": .string("known"), "name": .string("Name")])])
        XCTAssertNil(work.renderColorCatalogName)
        XCTAssertNil(work.renderColorCatalogSub)
    }
    func testChildDrawUsesSavedInheritance() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-row-child-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: database, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let parent = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        let parentID = try XCTUnwrap(parent.savedWorkID)
        let context = try await host.savedAuthoringContext(workID: parentID)
        XCTAssertNotNil(try ExactJSON(data: context.renderOptions)["canvas"].object)
        // Exercise the new row-input field against the currently shipped core before the core change lands.
        var connection: OpaquePointer?
        XCTAssertEqual(sqlite3_open(database.url.path, &connection), SQLITE_OK)
        defer { sqlite3_close(connection) }
        var statement: OpaquePointer?
        XCTAssertEqual(sqlite3_prepare_v2(connection, "UPDATE history SET stage1_model = NULL, stage2_model = NULL WHERE id = ?", -1, &statement, nil), SQLITE_OK)
        defer { sqlite3_finalize(statement) }
        _ = parentID.withCString { sqlite3_bind_text(statement, 1, $0, -1, unsafeBitCast(-1, to: sqlite3_destructor_type.self)) }
        XCTAssertEqual(sqlite3_step(statement), SQLITE_DONE)
        let unrecorded = try await database.work(id: parentID)
        XCTAssertNil(unrecorded?.stage1Model)
        XCTAssertNil(unrecorded?.stage2Model)
        let pack = folder.appendingPathComponent("unrecorded.inkupack")
        try await database.exportWorkPack(ids: [parentID], to: pack, host: "test", appVersion: "1", build: 1)
        let imported = try InkuDatabase(url: folder.appendingPathComponent("imported.sqlite"))
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let defaultsFixture = root.appendingPathComponent("persistence/fixtures/saved-context/import-mac-b409.request.json")
        let defaults = try ExactJSON(data: Data(contentsOf: defaultsFixture))["render_defaults"].data
        _ = try await imported.importWorkPack(WorkPackReader(url: pack), renderDefaults: defaults)
        let roundtrip = try await imported.work(id: parentID)
        XCTAssertNil(roundtrip?.stage1Model)
        XCTAssertNil(roundtrip?.stage2Model)
        var request = try fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5."))
        request.parentWorkID = parentID
        request.derivationKind = "ddl_edit"
        let child = try await host.generate(request)
        XCTAssertEqual(child.phase, "completed")
        XCTAssertNotEqual(child.savedWorkID, parentID)
    }
    func testPhoneSketchPendingDoesNotShowFailure() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-phone-sketch-pending-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImmediateProvider()
        let host = PipelineHost(database: database, transport: transport, credentials: EmptyCredentials())
        var request = try fixture(.description("a crane in a marsh", autoCatalog: false, sketch: .on))
        request.noProviderEffects = true
        let view = try await host.generate(request, onStarted: nil, phoneProcess: true)
        let projection = try ExactJSON(data: XCTUnwrap(view.projectionJSON))
        let material = try ExactJSON(data: XCTUnwrap(view.phoneProcessJSON))
        XCTAssertEqual(projection["sketch"]["state"].string, "pending")
        XCTAssertEqual(material["sketch_state"].string, "pending")
        XCTAssertEqual(material["sketch"], ExactJSON.null)
        XCTAssertNotEqual(material["sketch_state"].string, "fallback")
        let saved = try PipelineProjection.savedSketch(projection)
        XCTAssertNil(saved.state)
        XCTAssertNil(saved.text)
        let count = await transport.calls
        XCTAssertEqual(count, 0)
    }

    // Failure: reading step payloads changes the exact progress/attempt messages.
    func testI732StepReportsMatchBaselineBytes() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-i732-progress-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImmediateProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let capture = I732ReportCapture()
        let view = try await host.generate(fixture(.description("a red circle", autoCatalog: false))) { capture.receive($0) }
        XCTAssertEqual(view.phase, "completed")
        let calls = await transport.calls
        XCTAssertEqual(calls, 1)
        let reports = capture.reports
        XCTAssertFalse(reports.isEmpty)
        XCTAssertEqual(reports.filter { $0["provider_attempt"] != .null }.count, 1)
        XCTAssertEqual(reports.last?["run_progress"]["current"], .null)
        try i732CompareBaseline("q1-reports.json", bytes: ExactJSON.array(reports).data)
        print("I732 Q1 reports=\(reports.count) bytes=\(ExactJSON.array(reports).data.count)")
    }

    // Failure: joining compile/render changes a retained child's saved SVG, Score or metadata.
    func testRetainedChildInheritsParentModelsWithoutSending() async throws {
        for recorded in [false, true] {
            let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-retained-models-\(UUID())")
            defer { try? FileManager.default.removeItem(at: folder) }
            let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
            let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
            let original = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
            let parentID = try XCTUnwrap(original.savedWorkID)
            var connection: OpaquePointer?
            XCTAssertEqual(sqlite3_open(db.url.path, &connection), SQLITE_OK)
            let sql = recorded
                ? "UPDATE history SET stage1_model = 'model:A', stage2_model = 'model:A' WHERE id = ?"
                : "UPDATE history SET stage1_model = NULL, stage2_model = NULL WHERE id = ?"
            var statement: OpaquePointer?
            XCTAssertEqual(sqlite3_prepare_v2(connection, sql, -1, &statement, nil), SQLITE_OK)
            _ = parentID.withCString { sqlite3_bind_text(statement, 1, $0, -1, unsafeBitCast(-1, to: sqlite3_destructor_type.self)) }
            XCTAssertEqual(sqlite3_step(statement), SQLITE_DONE)
            sqlite3_finalize(statement)
            sqlite3_close(connection)
            let parent = try await db.work(id: parentID)
            XCTAssertEqual(parent?.stage1Model, recorded ? "model:A" : nil)
            XCTAssertEqual(parent?.stage2Model, recorded ? "model:A" : nil)
            let context = try await host.savedAuthoringContext(workID: parentID)
            var request = try fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5."))
            request.parentWorkID = parentID; request.derivationKind = "catalog_change"
            request.retainedDocument = context.document; request.retainedAuthority = context.authorityJSON
            request.models.stage1Model = "model:B"; request.models.stage2Model = "model:B"
            let child = try await host.generate(request)
            let loaded = try await db.work(id: XCTUnwrap(child.savedWorkID))
            XCTAssertEqual(loaded?.stage1Model, parent?.stage1Model)
            XCTAssertEqual(loaded?.stage2Model, parent?.stage2Model)
        }
    }

    func testI732RetainedOutputMatchesBaselineBytes() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-i732-retained-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let parent = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        let parentID = try XCTUnwrap(parent.savedWorkID)
        let context = try await host.savedAuthoringContext(workID: parentID)
        var request = try fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5."))
        request.parentWorkID = parentID; request.derivationKind = "catalog_change"
        request.retainedDocument = context.document; request.retainedAuthority = context.authorityJSON
        let child = try await host.generate(request)
        XCTAssertEqual(child.phase, "completed")
        let work = try await host.restoreSavedWork(workID: XCTUnwrap(child.savedWorkID))
        let rendered = try ExactJSON(data: XCTUnwrap(child.renderedJSON))
        let svg = Data(work.svg.utf8), score = Data(try XCTUnwrap(work.score).utf8)
        let metadata = rendered["metadata"].data
        XCTAssertFalse(svg.isEmpty); XCTAssertFalse(score.isEmpty); XCTAssertNotEqual(rendered["metadata"], .null)
        try i732CompareBaseline("q3-svg.txt", bytes: svg)
        try i732CompareBaseline("q3-score.json", bytes: score)
        try i732CompareBaseline("q3-metadata.json", bytes: metadata)
        print("I732 Q3 svg=\(svg.count) score=\(score.count) metadata=\(metadata.count)")
    }

    func testExactJSONStringAndNumberRoundTripTable() throws {
        let samples = ["plain / ASCII", "quote \" slash \\", "絵と😀", "\u{0000}\n\t", "\u{2028}"]
        let encoder = JSONEncoder(); encoder.outputFormatting = [.withoutEscapingSlashes]
        for sample in samples {
            let expected = try encoder.encode(sample)
            XCTAssertEqual(ExactJSON.string(sample).data, expected)
            XCTAssertEqual(try ExactJSON(data: expected), .string(sample))
        }
        let escaped = Data(#"["\uD83D\uDE00",1.2300,-0,6.02e+23]"#.utf8)
        let value = try ExactJSON(data: escaped)
        XCTAssertEqual(value.array?[0], .string("😀"))
        XCTAssertEqual(value.array?.dropFirst().compactMap(\.number), ["1.2300", "-0", "6.02e+23"])
        XCTAssertEqual(try ExactJSON(data: value.data), value)
    }

    func testCompletedDriversAreReleasedAndCandidateCanBeReopened() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-driver-release-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: database, transport: ImmediateProvider(), credentials: EmptyCredentials())
        var request = try fixture(.description("a red circle", autoCatalog: false))
        request.saveHistory = false
        var views: [PipelineView] = []
        for _ in 0..<3 { views.append(try await host.generate(request)) }
        let last = try XCTUnwrap(views.last)
        let restored = try await host.restore(executionID: last.executionID)
        XCTAssertEqual(restored.executionID, last.executionID)
        let saved = try await host.saveCandidate(executionID: last.executionID)
        XCTAssertEqual(saved.id, last.candidateWork?.id)
    }
    func testStartupCancelsInterruptedExecutionWithoutSendingOrChangingOtherRecords() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-startup-cancel-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let olderInterrupted = try await interruptedSnapshot(at: folder.appendingPathComponent("older.sqlite"), description: "a red circle")
        let recentInterrupted = try await interruptedSnapshot(at: folder.appendingPathComponent("recent.sqlite"), description: "a blue circle")
        XCTAssertNotEqual(olderInterrupted.id, recentInterrupted.id)

        let database = try InkuDatabase(url: folder.appendingPathComponent("next.sqlite"))
        let older = try await database.compareAndSwapExecution(id: olderInterrupted.id, expectedRevision: nil, snapshot: olderInterrupted.snapshot)
        let wrapper = try XCTUnwrap(JSONSerialization.jsonObject(with: older.snapshot) as? [String: Any])
        let bytes = try XCTUnwrap(Data(base64Encoded: try XCTUnwrap(wrapper["snapshot"] as? String)))
        var unchanged: [ExecutionSnapshot] = []
        for phase in ["awaiting_patch_approval", "needs_user_edit", "completed", "failed", "cancelled"] {
            var core = try ExactJSON(data: bytes)
            core["phase"]["tag"] = .string(phase)
            var record = wrapper
            record["snapshot"] = core.data.base64EncodedString()
            unchanged.append(try await database.compareAndSwapExecution(
                id: phase, expectedRevision: nil, snapshot: JSONSerialization.data(withJSONObject: record)))
        }
        let recent = try await database.compareAndSwapExecution(
            id: recentInterrupted.id, expectedRevision: nil, snapshot: recentInterrupted.snapshot)
        // The older interrupted record stands for one the v16 migration already marked inspected (outside the newest 100).
        try await database.markExecutionChecked(id: older.id, revision: older.revision)
        for index in 0..<(99 - unchanged.count) {
            _ = try await database.compareAndSwapExecution(id: "unrelated-\(index)", expectedRevision: nil, snapshot: Data("{}".utf8))
        }
        let nextTransport = ImmediateProvider()
        let next = PipelineHost(database: database, transport: nextTransport, credentials: EmptyCredentials())
        await next.cancelInterruptedExecutionsAtStartup()

        let olderAfterStartup = try await database.loadExecution(id: older.id)
        XCTAssertEqual(olderAfterStartup, older)
        let log = try await next.drawingLog(executionID: recent.id)
        XCTAssertEqual(log?.phase, "cancelled")
        XCTAssertTrue(log?.events.contains { $0.tag == "cancelled" } == true)
        for record in unchanged {
            let persisted = try await database.loadExecution(id: record.id)
            XCTAssertEqual(persisted, record)
        }
        let sends = await nextTransport.calls
        XCTAssertEqual(sends, 0)
        // The pre-marked record is not read. The cancelled record moved on to a new revision, so it is read once more
        // at the next start, found finished, and marked then. Records whose inspection failed stay unmarked.
        let remaining = try await database.uncheckedExecutions().map(\.id)
        XCTAssertFalse(remaining.contains(older.id))
        XCTAssertTrue(remaining.contains(recent.id))
        await next.cancelInterruptedExecutionsAtStartup()
        let afterSecond = try await database.uncheckedExecutions().map(\.id)
        XCTAssertFalse(afterSecond.contains(recent.id))
        XCTAssertFalse(afterSecond.contains(older.id))
        let olderAfterSecond = try await database.loadExecution(id: older.id)
        XCTAssertEqual(olderAfterSecond, older)
    }

    func testStartupMarksARecordThatNeedsTheSaijikiMigrationAndDoesNotReadItAgain() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-startup-old-saijiki-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImmediateProvider()
        let host = PipelineHost(database: database, transport: transport, credentials: EmptyCredentials())
        let generated = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        let loadedCurrent = try await database.loadExecution(id: generated.executionID)
        let current = try XCTUnwrap(loadedCurrent)
        var wrapper = try XCTUnwrap(JSONSerialization.jsonObject(with: current.snapshot) as? [String: Any])
        let bytes = try XCTUnwrap(Data(base64Encoded: try XCTUnwrap(wrapper["snapshot"] as? String)))
        var core = try ExactJSON(data: bytes)
        core["document"]["saijiki"] = .string("inku.saijiki.v3")
        wrapper["snapshot"] = core.data.base64EncodedString()
        let old = try await database.compareAndSwapExecution(id: "old-saijiki", expectedRevision: nil,
            snapshot: JSONSerialization.data(withJSONObject: wrapper))
        // The core refuses this snapshot as invalid, and it cannot be cancelled.
        XCTAssertThrowsError(try PipelineProjection.read(snapshot: core.data, facts: .object([
            "svg_refusal": .bool(false), "saved_revision": .bool(false), "provider_failure": .bool(false)]))) { error in
            XCTAssertEqual((error as? HostError)?.detail, "invalid/snapshot")
        }
        let before = try await database.uncheckedExecutions().map(\.id)
        XCTAssertTrue(before.contains(old.id))
        await host.cancelInterruptedExecutionsAtStartup()
        let marked = try await database.uncheckedExecutions().map(\.id)
        XCTAssertFalse(marked.contains(old.id), "a record the core refuses as an invalid snapshot is marked inspected")
        let after = try await database.loadExecution(id: old.id)
        XCTAssertEqual(after, old)
        // The second start does not read it again: nothing is left to inspect.
        await host.cancelInterruptedExecutionsAtStartup()
        let again = try await database.uncheckedExecutions().map(\.id)
        XCTAssertFalse(again.contains(old.id))
    }

    private func interruptedSnapshot(at url: URL, description: String) async throws -> ExecutionSnapshot {
        let originalDB = try InkuDatabase(url: url)
        let transport = CancelledObservationProvider()
        let original = PipelineHost(database: originalDB, transport: transport, credentials: EmptyCredentials())
        let progress = ViewCapture()
        let generation = Task {
            try await original.generate(fixture(.description(description, autoCatalog: false)), progress: { progress.receive($0) })
        }
        defer {
            generation.cancel()
            Task { await transport.release() }
        }
        for _ in 0..<300 {
            if await transport.waiting { break }
            try await Task.sleep(for: .milliseconds(5))
        }
        let waiting = await transport.waiting
        XCTAssertTrue(waiting)
        let id = try XCTUnwrap(progress.executionID)
        let interruptedLog = try await original.drawingLog(executionID: id)
        XCTAssertEqual(interruptedLog?.phase, "awaiting_llm")
        let previousRecord = try await originalDB.loadExecution(id: id)
        let interrupted = try XCTUnwrap(previousRecord)
        _ = try await original.cancel(executionID: id)
        await transport.release()
        _ = try? await generation.value
        return interrupted
    }

    func testCancelledProviderPersistsFinalObservation() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-cancelled-observation-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = CancelledObservationProvider()
        defer { Task { await transport.release() } }
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let progress = ViewCapture()
        let generation = Task {
            try await host.generate(fixture(.description("a red circle", autoCatalog: false)), progress: { progress.receive($0) })
        }
        for _ in 0..<300 {
            if await transport.waiting { break }
            try await Task.sleep(for: .milliseconds(5))
        }
        let waiting = await transport.waiting
        guard waiting, let id = progress.executionID else {
            generation.cancel(); await transport.release(); XCTFail("provider did not start"); return
        }
        let cancelled = try await host.cancel(executionID: id)
        XCTAssertEqual(cancelled.phase, "cancelled")
        await transport.release()
        _ = try? await generation.value
        let metrics = try await host.providerMetrics(executionID: id)
        XCTAssertEqual(metrics.count, 1)
        XCTAssertEqual(metrics.first?.outcome, .cancelled)
    }

    func testInvalidFailedViewReleasesGateForNextRead() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-gate-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let view = try await host.generate(fixture(.description("a red circle", autoCatalog: false)))
        let loaded = try await db.loadExecution(id: view.executionID)
        let record = try XCTUnwrap(loaded)
        var stored = try XCTUnwrap(JSONSerialization.jsonObject(with: record.snapshot) as? [String: Any])
        stored["svgFailure"] = "fixture"
        stored["rendered"] = Data("invalid JSON".utf8).base64EncodedString()
        _ = try await db.compareAndSwapExecution(id: view.executionID, expectedRevision: record.revision,
                                                  snapshot: JSONSerialization.data(withJSONObject: stored))
        let reopened = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        do { _ = try await reopened.resume(executionID: view.executionID); XCTFail("invalid view accepted") }
        catch let error as HostError { XCTAssertEqual(error.code, "invalid_json") }
        let flag = GateReadFlag()
        let read = Task {
            do { _ = try await reopened.restore(executionID: view.executionID) } catch { }
            await flag.mark()
        }
        for _ in 0..<200 {
            if await flag.finished { break }
            try await Task.sleep(for: .milliseconds(5))
        }
        let finished = await flag.finished
        if !finished { read.cancel() }
        XCTAssertTrue(finished, "next read stayed behind a leaked gate")
    }
    func testCancellationWhilePreparingReviewDoesNotSendReview() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-image-cancel-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImageProvider()
        let wait = ImageReviewLimit(provider: transport)
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials(), svgLimitBytes: { try await wait.limit() })
        let image = PreparedImageInput(jpeg: Data("fixture".utf8), width: 800, height: 600,
                                       originalWidth: 800, originalHeight: 600, nearestFormatID: "square")
        let request = try fixture(.image(input: image.authoringJSON, autoCatalog: false))
        let capture = ViewCapture()
        let task = Task { try await host.generate(request, image: image) { capture.receive($0) } }
        for _ in 0..<300 {
            if await wait.entered { break }
            try await Task.sleep(for: .milliseconds(10))
        }
        guard await wait.entered else { task.cancel(); XCTFail("review did not begin"); return }
        task.cancel()
        _ = try? await task.value
        if let id = capture.executionID { _ = try? await host.cancel(executionID: id) }
        let tags = await transport.actions.compactMap { $0["tag"].string }
        XCTAssertEqual(tags, ["write_image_ddl"])
        let rows = try await db.list()
        XCTAssertTrue(rows.isEmpty)
    }
    func testImageIsWrittenAndReviewedWithTransientImages() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-image-run-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImageProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let old = try await host.generate(fixture(.directDDL("place one blue circle at horizontal 0.5, vertical 0.5.")))
        let oldID = try XCTUnwrap(old.savedWorkID)
        let before = try await host.restoreSavedWork(workID: oldID)
        let image = PreparedImageInput(jpeg: Data("fixture".utf8), width: 800, height: 600,
                                       originalWidth: 800, originalHeight: 600, nearestFormatID: "square")
        var request = try fixture(.image(input: image.authoringJSON, autoCatalog: false))
        request.imageProvenance = "fixture provenance"
        let view = try await host.generate(request, image: image)
        XCTAssertEqual(view.phase, "completed")
        XCTAssertTrue(String(decoding: view.eventsJSON, as: UTF8.self).contains("image_ddl"))
        XCTAssertNotNil(view.savedWorkID)
        XCTAssertTrue(view.visibleDDL?.contains("Aspect ratio 4:3") == true)
        let actions = await transport.actions
        XCTAssertEqual(actions.map { $0["tag"].string }, ["write_image_ddl", "review_image_ddl"])
        XCTAssertEqual(actions[0]["_transient_images"].array?.count, 1)
        XCTAssertEqual(actions[1]["_transient_images"].array?.count, 2)
        XCTAssertTrue(actions[1]["_transient_images"].array?[1].string?.hasPrefix("data:image/png;base64,") == true)
        let provider = ProviderSettings(id: "anthropic", kind: .anthropic,
            baseURL: URL(string: "https://api.anthropic.com")!, requiresAPIKey: false)
        let wire = try ProviderWire.request(action: actions[1].data, provider: provider, model: "fixture", maxTokens: 8192, key: nil)
        let wireBody = String(decoding: try XCTUnwrap(wire.httpBody), as: UTF8.self)
        XCTAssertTrue(wireBody.contains(image.jpeg.base64EncodedString()))
        XCTAssertTrue(wireBody.contains("image/png"))
        let chatGPT = try ChatGPTPlanRuntime.request(parsed: ParsedProviderAction(actions[1].data), model: "fixture", argumentLimit: 1048576)
        let chatBody = String(decoding: chatGPT.body, as: UTF8.self)
        XCTAssertTrue(chatBody.contains("data:image/jpeg;base64,"))
        XCTAssertTrue(chatBody.contains("data:image/png;base64,"))
        let context = try await host.savedAuthoringContext(workID: XCTUnwrap(view.savedWorkID))
        XCTAssertEqual(context.authority, "ddl_authoritative")
        XCTAssertEqual(context.imageProvenance, "fixture provenance")
        let presentation = try await host.savedWorkPresentation(workID: XCTUnwrap(view.savedWorkID))
        let promptText = String(decoding: try XCTUnwrap(presentation.promptJSON), as: UTF8.self)
        XCTAssertTrue(promptText.contains("write_image_ddl")); XCTAssertTrue(promptText.contains("review_image_ddl"))
        XCTAssertFalse(promptText.contains("data:image")); XCTAssertFalse(promptText.contains("fixture provenance"))
        let summaries = try await host.savedAuthoringSummaries(workIDs: [XCTUnwrap(view.savedWorkID)])
        XCTAssertEqual(summaries[try XCTUnwrap(view.savedWorkID)]?.isImage, true)
        XCTAssertEqual(summaries[try XCTUnwrap(view.savedWorkID)]?.imageProvenance, "fixture provenance")
        let record = try ExactJSON(data: XCTUnwrap(context.imageDDL))
        XCTAssertEqual(record["image"]["sent"]["sha256"].string, image.sha256)
        XCTAssertFalse(String(decoding: try XCTUnwrap(context.imageDDL), as: UTF8.self).contains("data:image"))
        let loadedExecution = try await db.loadExecution(id: view.executionID)
        let execution = try XCTUnwrap(loadedExecution)
        let stored = try XCTUnwrap(JSONSerialization.jsonObject(with: execution.snapshot) as? [String: Any])
        for key in ["snapshot", "events", "prompts", "pendingProviderAction"] {
            guard let encoded = stored[key] as? String, let bytes = Data(base64Encoded: encoded) else { continue }
            let text = String(decoding: bytes, as: UTF8.self)
            XCTAssertFalse(text.contains("data:image"), "image URL persisted in \(key)")
            XCTAssertFalse(text.contains(image.jpeg.base64EncodedString()), "image bytes persisted in \(key)")
        }
        var childRequest = try fixture(.directDDL("place one blue circle at horizontal 0.5, vertical 0.5."))
        childRequest.parentWorkID = view.savedWorkID
        childRequest.derivationKind = "ddl_edit"
        let child = try await host.generate(childRequest)
        let childContext = try await host.savedAuthoringContext(workID: XCTUnwrap(child.savedWorkID))
        XCTAssertEqual(childContext.imageDDL, context.imageDDL)
        XCTAssertEqual(childContext.imageProvenance, context.imageProvenance)
        var retainedRequest = try fixture(.directDDL(try XCTUnwrap(view.visibleDDL)))
        retainedRequest.parentWorkID = view.savedWorkID
        retainedRequest.derivationKind = "catalog_change"
        retainedRequest.retainedDocument = context.document
        retainedRequest.retainedAuthority = context.authorityJSON
        let retained = try await host.generate(retainedRequest)
        let retainedContext = try await host.savedAuthoringContext(workID: XCTUnwrap(retained.savedWorkID))
        XCTAssertEqual(retainedContext.imageDDL, context.imageDDL)
        XCTAssertEqual(retainedContext.imageProvenance, context.imageProvenance)
        let after = try await host.restoreSavedWork(workID: oldID)
        XCTAssertEqual(before.ddl, after.ddl)
        XCTAssertEqual(before.score, after.score)
        XCTAssertEqual(before.svg, after.svg)
        let replay = try await host.prepareReplayComparison(work: after)
        XCTAssertEqual(replay.replayedSVG, before.svg)
    }
    func testImageAutoCatalogUsesThreeProviderCalls() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-image-auto-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImageProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let image = PreparedImageInput(jpeg: Data("fixture".utf8), width: 800, height: 600,
                                       originalWidth: 800, originalHeight: 600, nearestFormatID: "square")
        var request = try fixture(.image(input: image.authoringJSON, autoCatalog: true))
        var config = try ExactJSON(data: request.configuration)
        config["catalogs"] = .array([.object(["prompt": .object(["catalog_id": .string("default"),
            "label": .string("Default"), "description": .string("")]), "resolved": config["compiler"]["host"]])])
        request.configuration = config.data
        let view = try await host.generate(request, image: image)
        XCTAssertEqual(view.phase, "completed")
        let actions = await transport.actions
        XCTAssertEqual(actions.compactMap { $0["tag"].string }, ["select_image_catalog", "write_image_ddl", "review_image_ddl"])
        let presentation = try await host.savedWorkPresentation(workID: XCTUnwrap(view.savedWorkID))
        XCTAssertTrue(String(decoding: try XCTUnwrap(presentation.promptJSON), as: UTF8.self).contains("select_image_catalog"))
    }
    func testMissingImageCancelsBeforeSending() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-image-missing-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImmediateProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let input = PreparedImageInput(jpeg: Data("fixture".utf8), width: 800, height: 600,
                                       originalWidth: 800, originalHeight: 600, nearestFormatID: "square")
        let capture = ViewCapture()
        do {
            _ = try await host.generate(fixture(.image(input: input.authoringJSON, autoCatalog: false))) { capture.receive($0) }
            XCTFail("missing image accepted")
        } catch let error as HostError { XCTAssertEqual(error.code, "image_missing") }
        let calls = await transport.calls
        XCTAssertEqual(calls, 0)
        let id = try XCTUnwrap(capture.executionID)
        let restored = try await host.restore(executionID: id)
        XCTAssertEqual(restored.phase, "cancelled")
    }
    // Failure: converting a transport JSON number through Double silently rounds a saved seed.
    func testExactSeedAndMLXWire() throws {
        let value = try ExactJSON(data: Data(#"{"seed":18446744073709551615}"#.utf8))
        XCTAssertEqual(value["seed"].number, "18446744073709551615")
        XCTAssertEqual(try ExactJSON(data: value.data), value)
        // Failure: forcing a tool on Gemma 4 MLX repeats thought-channel markers.
        let action = ExactJSON.object(["payload": .object(["prompt": .object([
            "system": .string("core system"), "message": .string("core message"), "action_name": .string("generate_normalized_ddl"),
            "response_schema": .object(["type": .string("object"), "properties": .object([:])]),
        ])])])
        let provider = ProviderSettings(id: "local", baseURL: URL(string: "http://127.0.0.1:8080/v1")!, apiProfile: "mlx", requiresAPIKey: false)
        let request = try ProviderWire.request(action: action.data, provider: provider, model: "gemma-4-31b-it", maxTokens: 2048, key: nil)
        let body = try ExactJSON(data: XCTUnwrap(request.httpBody))
        XCTAssertEqual(body["response_format"]["type"].string, "json_schema")
        XCTAssertEqual(body["response_format"]["json_schema"]["schema"], action["payload"]["prompt"]["response_schema"])
        XCTAssertEqual(body["tools"], .null)
        XCTAssertEqual(body["enable_thinking"].bool, false)
        XCTAssertEqual(body["temperature"].number, "1.0")
        XCTAssertEqual(body["top_p"].number, "0.95")
        XCTAssertEqual(body["top_k"].number, "64")
        // Failure: a platform-specific hash replaces the Server contract's dh1/rh3 identity.
        XCTAssertEqual(try WorkIdentity.description(" \r\nA\u{030A}\r "), "dh1:0a94dc9d420d1142d6b71de60f9bf7e2f345a4d62c9f141b091539769ddf3075")
        let hashOptions: ExactJSON = .object(["render_seed": .string("18446744073709551615"), "wild": .bool(false), "catalog_id": .string("default")])
        let hashMetadata: ExactJSON = .object(["render_engine_id": .string("rust"), "render_engine_version": .string("1")])
        XCTAssertEqual(try WorkIdentity.render(score: .object(["instructions": .array([])]), options: hashOptions, metadata: hashMetadata),
                       "rh3:07e6e7bd570887e4b40fc6197e9f8f32ccb0230ca734f5190767fdc70e3e330a")
    }

    // Failure: a save becomes visible without its ACK/snapshot, or replay recompiles stored source.
    func testDirectDDLAndDescriptionSaveThenRestore() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-check-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImmediateProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let direct = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        XCTAssertEqual(direct.phase, "completed")
        XCTAssertTrue(direct.svg?.contains("<svg") == true)
        let id = try XCTUnwrap(direct.savedWorkID)
        let saved = try await host.restoreSavedWork(workID: id)
        XCTAssertEqual(saved.ddl, "place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertEqual(saved.svg, direct.svg)
        XCTAssertEqual(saved.compositionSeed, "18446744073709551615")
        let reopened = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let restored = try await reopened.restore(executionID: direct.executionID)
        XCTAssertEqual(restored.svg, saved.svg)
        XCTAssertEqual(restored.savedWorkID, id)
        let description = try await host.generate(fixture(.description("a red circle", autoCatalog: false)))
        XCTAssertEqual(description.phase, "completed")
        XCTAssertNotNil(description.savedWorkID)
        let rows = try await db.list()
        XCTAssertEqual(rows.count, 2)
        let calls = await transport.calls
        XCTAssertEqual(calls, 1)
        // A stale author revision cannot mutate or insert a history row.
        do {
            _ = try await host.perform(executionID: description.executionID, command: .commitUserDDL(expectedRevision: "0", source: "place one blue circle at horizontal 0.5, vertical 0.5."))
            XCTFail("stale revision accepted")
        } catch let error as HostError { XCTAssertEqual(error.code, "authority_conflict") }
        let after = try await db.list()
        XCTAssertEqual(after.count, 2)
    }

    // Failure: reading work A shows diagnostics or prompts from its execution's newer work B.
    func testSavedPresentationStaysWithEachWork() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-presentation-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        var request = try fixture(.description("a red circle", autoCatalog: false))
        request.provenance = GenerationProvenance(ddlVersion: "16", ddlEngineVersion: "57", build: "42", uiLanguage: "ja",
                                                batchRunID: "fixture-batch", batchLineNumber: 3)
        let first = try await host.generate(request)
        let firstID = try XCTUnwrap(first.savedWorkID)
        let before = try await host.savedWorkPresentation(workID: firstID)
        let firstDelivery = try ExactJSON(data: XCTUnwrap(before.deliveryJSON))
        let firstPrompts = try ExactJSON(data: XCTUnwrap(before.promptJSON))
        XCTAssertEqual(firstPrompts.array?.count, 1)
        let second = try await host.perform(executionID: first.executionID,
            command: .commitUserDDL(expectedRevision: first.revision, source: "place one blue circle at horizontal 0.5, vertical 0.5."))
        let secondID = try XCTUnwrap(second.savedWorkID)
        XCTAssertNotEqual(firstID, secondID)
        let newer = try await host.savedWorkPresentation(workID: secondID)
        XCTAssertNotEqual(firstDelivery, try ExactJSON(data: XCTUnwrap(newer.deliveryJSON)))
        let reopened = PipelineHost(database: db, credentials: EmptyCredentials())
        let after = try await reopened.savedWorkPresentation(workID: firstID)
        XCTAssertEqual(before.deliveryJSON, after.deliveryJSON)
        XCTAssertEqual(before.promptJSON, after.promptJSON)
        XCTAssertEqual(before.diagnosticsJSON, after.diagnosticsJSON)
        XCTAssertEqual(before.renderedJSON, after.renderedJSON)
        XCTAssertEqual(before.eventsJSON, after.eventsJSON)
        XCTAssertEqual(after.provenance?.ddlVersion, "16")
        XCTAssertEqual(after.provenance?.ddlEngineVersion, "57")
        XCTAssertEqual(after.provenance?.build, "42")
        XCTAssertEqual(after.provenance?.uiLanguage, "ja")
        XCTAssertEqual(after.provenance?.batchRunID, "fixture-batch")
        XCTAssertEqual(after.provenance?.batchLineNumber, 3)
        let firstOrigin = try await reopened.savedAuthoringContext(workID: firstID).originKind
        let secondOrigin = try await reopened.savedAuthoringContext(workID: secondID).originKind
        XCTAssertEqual(firstOrigin, .stage1Generated)
        // Editing changes authority. Its original Stage 1 provenance remains a recorded fact.
        XCTAssertEqual(secondOrigin, .stage1Generated)
        let secondAuthority = try await reopened.savedAuthoringContext(workID: secondID).authority
        XCTAssertEqual(secondAuthority, "ddl_authoritative")
        // A cancel after the durable save does not lose or repeat either save.
        _ = try await host.cancel(executionID: second.executionID)
        let rows = try await db.list()
        XCTAssertEqual(rows.count, 2)
        let afterCancel = try await reopened.savedWorkPresentation(workID: firstID)
        XCTAssertEqual(afterCancel.deliveryJSON, before.deliveryJSON)
    }

    // Failure: replay copies the old SVG or overwrites its parent instead of rendering the saved Score.
    func testSavedScoreReplayCreatesChildWithoutMutatingOriginal() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-replay-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let generated = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        let id = try XCTUnwrap(generated.savedWorkID)
        let original = try await host.restoreSavedWork(workID: id)
        // A fresh host recovers the immutable render options and policies from the durable save ACK.
        let reopened = PipelineHost(database: db, credentials: EmptyCredentials())
        let replayed = try await reopened.replay(workID: id)
        XCTAssertNotEqual(replayed.id, original.id)
        XCTAssertEqual(replayed.score, original.score)
        XCTAssertEqual(replayed.ddl, original.ddl)
        XCTAssertEqual(replayed.renderSeed, "18446744073709551615")
        XCTAssertEqual(replayed.svg, original.svg)
        let unchanged = try await reopened.restoreSavedWork(workID: id)
        XCTAssertEqual(unchanged, original)
        let edge = try await db.edge(childNodeID: XCTUnwrap(replayed.lineageNodeID))
        XCTAssertEqual(edge?.parentNodeID, original.lineageNodeID)
        let rows = try await db.list()
        XCTAssertEqual(rows.count, 2)
    }

    // Failure: a child of a batch's work says it is that batch's line, or loses the name on its card.
    func testOnlyAReplayStaysInTheBatchOfItsParent() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-batch-child-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        for label in ["#8", nil] {
            var request = try fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5."))
            request.provenance = GenerationProvenance(ddlVersion: "16", ddlEngineVersion: "57", build: "42", uiLanguage: "ja",
                                                      batchRunID: "fixture-batch", batchLineNumber: 8, displayLabel: label)
            let generated = try await host.generate(request)
            let id = try XCTUnwrap(generated.savedWorkID)
            let draft = try await host.grabDraft(workID: id)
            let unit = try await host.grabUnits(draft, at: nil, reach: nil).units[0]
            let shifted = try await host.shifted(draft, lines: unit.alone.lines, to: .by(dx: 0.1, dy: 0))
            let moved = try await host.previewGrab(shifted.draft)
            let recolored = try await host.previewSavedScoreReplay(host.makeSavedScoreReplayPlan(workID: id, derivationKind: "color_arrangement_change"))
            var children: [(work: SavedWork, inBatch: Bool)] = []
            for candidate in [moved, recolored] { children.append((try await host.saveCandidate(executionID: candidate.executionID), false)) }
            children.append((try await host.replay(workID: id), true))
            for child in children {
                let provenance = try await host.savedWorkPresentation(workID: child.work.id).provenance
                XCTAssertEqual(provenance?.batchRunID, child.inBatch ? "fixture-batch" : nil)
                XCTAssertEqual(provenance?.batchLineNumber, child.inBatch ? 8 : nil)
                XCTAssertEqual(provenance?.build, "42"); XCTAssertEqual(provenance?.uiLanguage, "ja")
                let executionID = try XCTUnwrap(child.work.id.split(separator: "_").first.map(String.init))
                let locations = [(workID: child.work.id, executionID: executionID, effectID: "save-render:0")]
                let labels = try await db.savedDisplayLabels(locations: locations), lines = try await db.savedBatchLineNumbers(locations: locations)
                XCTAssertEqual(labels, [child.work.id: "#8"])
                XCTAssertEqual(lines, child.inBatch ? [child.work.id: 8] : [:])
            }
            let parent = try await host.savedWorkPresentation(workID: id).provenance
            XCTAssertEqual(parent?.batchRunID, "fixture-batch"); XCTAssertEqual(parent?.batchLineNumber, 8); XCTAssertEqual(parent?.displayLabel, label)
        }
    }

    // Failure: a replay child keeps its parent's device and build (the copied row) instead of this drawing's
    // (2026-12-07). The saved provenance is left as the parent's; only the columns are the child's.
    func testDrawnWorkAndReplayChildRecordThisDeviceAndBuild() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-platform-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let db = try InkuDatabase(url: url)
        let host = PipelineHost(database: db, transport: ImmediateProvider(), credentials: EmptyCredentials())
        let generated = try await host.generate(fixture(.directDDL("place one red circle at horizontal 0.5, vertical 0.5.")))
        let id = try XCTUnwrap(generated.savedWorkID)
        let drawn = try await host.restoreSavedWork(workID: id)
        XCTAssertEqual(drawn.renderPlatform, RenderPlatform.current)
        XCTAssertEqual(drawn.renderBuildNumber, RenderPlatform.currentBuildNumber)
        // The parent as another device drew it, so a copied value would show.
        var handle: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &handle), SQLITE_OK)
        XCTAssertEqual(sqlite3_exec(handle, "UPDATE history SET render_platform = 'android', render_build_number = '148584' WHERE id = '\(id)'", nil, nil, nil), SQLITE_OK)
        sqlite3_close(handle)
        let parent = try await host.restoreSavedWork(workID: id)
        XCTAssertEqual(parent.renderPlatform, "android")
        let replayed = try await host.replay(workID: id)
        XCTAssertEqual(replayed.renderPlatform, RenderPlatform.current)
        XCTAssertEqual(replayed.renderBuildNumber, RenderPlatform.currentBuildNumber)
        let stored = try await host.restoreSavedWork(workID: replayed.id)
        XCTAssertEqual(stored.renderPlatform, RenderPlatform.current)
        XCTAssertEqual(stored.renderBuildNumber, RenderPlatform.currentBuildNumber)
        let unchanged = try await host.restoreSavedWork(workID: id)
        XCTAssertEqual(unchanged, parent)
    }

    func testUnmarkedRestoredRequestCanSend() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-unmarked-resume-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = ImmediateProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        var request = try fixture(.description("a red circle", autoCatalog: false))
        request.noProviderEffects = true
        let waiting = try await host.generate(request)
        let before = await transport.calls
        XCTAssertEqual(before, 0)
        let reopened = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let result = try await reopened.resume(executionID: waiting.executionID)
        XCTAssertEqual(result.phase, "completed")
        XCTAssertNotNil(result.savedWorkID)
        let after = await transport.calls
        XCTAssertEqual(after, 1)
    }

    func testLegacyApprovalThenAuthorCommandCanSend() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-legacy-approval-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = LegacyApprovalProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let waiting = try await host.generate(fixture(.directDDL("scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).")))
        XCTAssertEqual(waiting.phase, "awaiting_patch_approval")
        let proposal = try ExactJSON(data: XCTUnwrap(waiting.patchProposalJSON))
        let digest = try proposal.requiredString("proposal_digest")
        let loaded = try await db.loadExecution(id: waiting.executionID)
        let stored = try XCTUnwrap(loaded)
        var wrapper = try XCTUnwrap(JSONSerialization.jsonObject(with: stored.snapshot) as? [String: Any])
        wrapper.removeValue(forKey: "sendMarkKnown")
        wrapper.removeValue(forKey: "pendingProviderAction")
        _ = try await db.compareAndSwapExecution(id: waiting.executionID, expectedRevision: stored.revision,
                                                  snapshot: JSONSerialization.data(withJSONObject: wrapper))
        let reopened = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let restored = try await reopened.restore(executionID: waiting.executionID)
        XCTAssertEqual(restored.phase, "awaiting_patch_approval")
        XCTAssertFalse(restored.interruptedProvider)
        let approved = try await reopened.perform(executionID: waiting.executionID,
            command: .approvePatch(expectedRevision: restored.revision, proposalDigest: digest))
        XCTAssertEqual(approved.phase, "completed")
        let sent = try await reopened.perform(executionID: waiting.executionID,
            command: .commitUserDDL(expectedRevision: approved.revision, source: "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."))
        XCTAssertEqual(sent.phase, "awaiting_patch_approval")
        let actions = await transport.actions
        XCTAssertEqual(actions, ["complete_visible_ddl_holes", "complete_visible_ddl_holes"])
    }

    // Failure: a restored paid request is resent, or its late answer revives a cancelled execution.
    func testInterruptedCallAndLateResponseAreNotApplied() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-host-cancel-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let transport = SuspendedProvider()
        let host = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let progress = ViewCapture()
        let generation = Task { try await host.generate(fixture(.description("a red circle", autoCatalog: false)), progress: { progress.receive($0) }) }
        await transport.waitUntilStarted()
        let id = try XCTUnwrap(progress.executionID)
        let reopened = PipelineHost(database: db, transport: transport, credentials: EmptyCredentials())
        let interrupted = try await reopened.restore(executionID: id)
        XCTAssertTrue(interrupted.interruptedProvider)
        do {
            _ = try await reopened.resume(executionID: id)
            XCTFail("interrupted paid request resumed")
        } catch let error as HostError { XCTAssertEqual(error.code, "interrupted_execution_requires_cancel") }
        let callsBefore = await transport.calls
        XCTAssertEqual(callsBefore, 1)
        let cancelled = try await host.cancel(executionID: id)
        XCTAssertEqual(cancelled.phase, "cancelled")
        try await transport.releaseLateAnswer()
        let result = try await generation.value
        XCTAssertEqual(result.phase, "cancelled")
        XCTAssertNil(result.savedWorkID)
        let rows = try await db.list()
        XCTAssertTrue(rows.isEmpty)
        let callsAfter = await transport.calls
        XCTAssertEqual(callsAfter, 1)
    }
}

private actor RowSketchProvider: ProviderTransport {
    let mode: String
    init(mode: String) { self.mode = mode }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let effect = try ExactJSON(data: action)
        if effect["tag"].string == "generate_sketch" {
            if mode == "failed" {
                return ExactJSON.object(["tag": .string("provider_failed"), "identity": effect["identity"],
                    "failure": .string("transport_unavailable"), "elapsed_ms": .string("1")]).data
            }
            let reading: ExactJSON = .object(["sketch": .string(mode == "empty" ? " " : "a wide marsh")])
            return ExactJSON.object(["tag": .string("sketch_generated"), "identity": effect["identity"],
                "response": .string(reading.text), "elapsed_ms": .string("1")]).data
        }
        return try response(action)
    }
}

private actor LegacyApprovalProvider: ProviderTransport {
    private(set) var actions: [String] = []
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        let tag = try value.requiredString("tag")
        actions.append(tag)
        if tag == "complete_visible_ddl_holes" {
            let message = try ExactJSON(data: Data(try value["payload"]["prompt"].requiredString("message").utf8))
            guard let hole = message["selected_holes"].array?.first, let id = hole["id"].string,
                  let source = hole["source"].string else { throw HostError("completion_fixture_missing_hole") }
            let replacement = source.replacingOccurrences(of: " randomly", with: "")

            let result: ExactJSON = .object(["results": .array([.object(["id": .string(id), "status": .string("proposed"), "replacement": .string(replacement)])])])
            return ExactJSON.object(["tag": .string("visible_ddl_hole_patch_generated"), "identity": value["identity"],
                "response": .string(result.text), "elapsed_ms": .string("1")]).data
        }
        guard tag == "generate_normalized_ddl" else { throw HostError("unexpected_provider_action") }
        return try response(action)
    }
}

private actor GateReadFlag {
    private(set) var finished = false
    func mark() { finished = true }
}

private actor CancelledObservationProvider: ObservedProviderTransport {
    private(set) var waiting = false
    private var continuation: CheckedContinuation<Void, Never>?
    func release() { continuation?.resume(); continuation = nil }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        throw HostError("unexpected_unobserved_transport")
    }
    func performObserved(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                         observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                         didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        let tag = try value.requiredString("tag")
        guard let stage = ProviderObservationStage(action: tag),
              let timeout = value["timeout_ms"].string.flatMap(UInt64.init) else { throw HostError("invalid_fixture") }
        var metric = ProviderAttemptMetric(identity: try ProviderActionIdentity(action: action), action: tag, stage: stage,
                                           requestedModelReference: models.stage1Model, timeoutMS: timeout)
        try await willSend(.init(metric: metric))
        waiting = true
        await withCheckedContinuation { continuation = $0 }
        metric.outcome = .cancelled
        metric.sent = true
        try await didFinish(.init(metric: metric))
        throw CancellationError()
    }
}

private actor CancelStartedGate {
    private var id: String?
    private var startWaiter: CheckedContinuation<String, Never>?
    private var resumeWaiter: CheckedContinuation<Void, Never>?

    func enter(_ id: String) async {
        self.id = id
        startWaiter?.resume(returning: id)
        startWaiter = nil
        await withCheckedContinuation { resumeWaiter = $0 }
    }

    func waitForStart() async -> String {
        if let id { return id }
        return await withCheckedContinuation { startWaiter = $0 }
    }

    func resume() {
        resumeWaiter?.resume()
        resumeWaiter = nil
    }
}

private struct EmptyCredentials: CredentialStore {
    func key(for credentialID: String) async throws -> String? { nil }
}

private final class I732ReportCapture: @unchecked Sendable {
    private let lock = NSLock()
    private var values: [ExactJSON] = []
    var reports: [ExactJSON] { lock.withLock { values } }
    func receive(_ progress: PipelineProgress) {
        let bytes: Data
        switch progress {
        case .runProgress(_, let report), .providerAttempt(_, let report, _, _): bytes = report
        default: return
        }
        // Keep each message's original bytes, including member order, for the baseline comparison.
        if let value = try? ExactJSON(data: bytes) {
            lock.withLock { values.append(.object(["bytes": .string(bytes.base64EncodedString()),
                "run_progress": value["run_progress"], "provider_attempt": value["provider_attempt"]])) }
        }
    }
}

private func i732CompareBaseline(_ name: String, bytes: Data) throws {
    let environment = ProcessInfo.processInfo.environment
    if let directory = environment["INKU_I732_WRITE_BASELINE"] {
        try bytes.write(to: URL(fileURLWithPath: directory).appendingPathComponent(name))
    }
    if let directory = environment["INKU_I732_BASELINE"] {
        XCTAssertEqual(bytes, try Data(contentsOf: URL(fileURLWithPath: directory).appendingPathComponent(name)), name)
    }
}
private actor ImmediateProvider: ProviderTransport {
    var calls = 0
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        calls += 1
        return try response(action)
    }
}
private actor ImageProvider: ProviderTransport {
    var actions: [ExactJSON] = []
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let effect = try ExactJSON(data: action)
        actions.append(effect)
        let tag: String, response: String
        switch effect["tag"].string {
        case "select_image_catalog": tag = "image_catalog_selected"; response = #"{"catalog_id":"default"}"#
        case "write_image_ddl": tag = "image_ddl_written"; response = #"{"ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#
        default: tag = "image_ddl_reviewed"; response = #"{"ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#
        }
        return ExactJSON.object(["tag": .string(tag), "identity": effect["identity"],
            "response": .string(response), "elapsed_ms": .string("1")]).data
    }
}
private actor ImageReviewLimit {
    let provider: ImageProvider
    var afterWrite = 0
    var entered = false
    init(provider: ImageProvider) { self.provider = provider }
    func limit() async throws -> UInt64 {
        if await provider.actions.count == 1 {
            afterWrite += 1
            if afterWrite == 1 { entered = true; try await Task.sleep(for: .seconds(30)) }
        }
        return 16 * 1024 * 1024
    }
}
private actor SuspendedProvider: ProviderTransport {
    var calls = 0
    var continuation: CheckedContinuation<Data, Never>?
    var startedWaiter: CheckedContinuation<Void, Never>?
    var action: Data?
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        calls += 1; self.action = action
        return await withCheckedContinuation { continuation in
            self.continuation = continuation; startedWaiter?.resume(); startedWaiter = nil
        }
    }
    func waitUntilStarted() async {
        if continuation != nil { return }
        await withCheckedContinuation { startedWaiter = $0 }
    }
    func releaseLateAnswer() throws {
        guard let continuation, let action else { return }
        self.continuation = nil; continuation.resume(returning: try response(action))
    }
}
private final class ViewCapture: @unchecked Sendable {
    private let lock = NSLock()
    private var id: String?
    var executionID: String? { lock.withLock { id } }
    func receive(_ progress: PipelineProgress) {
        if case .changed(let view) = progress { lock.withLock { id = view.executionID } }
    }
}
private func response(_ action: Data) throws -> Data {
    let effect = try ExactJSON(data: action)
    return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": effect["identity"],
                             "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
}

func fixture(_ authoring: GenerationAuthoring) throws -> GenerationRequest {
    let seed = "18446744073709551615"
    let registry = try ExactJSON(data: InkuCore.canvasRegistry)
    let palette = try ExactJSON(data: InkuCore.resolvePalette(ExactJSON.object(["color_map": .object([:]), "catalog_id": .string("default"), "render_seed": .string(seed), "background": .string("white")]).data))
    let budget: ExactJSON = .object(["maximum": .object([
        "logical_objects": .integer(4096), "primitive_marks": .integer(400), "object_templates": .integer(64),
        "maximum_per_template_primitive_marks": .integer(240), "maximum_resolved_count": .integer(2000),
        "template_nodes": .integer(128), "anchor_instances": .integer(4096), "transform_instances": .integer(4096),
        "placement_instances": .integer(64), "fill_instances": .integer(64),
    ])])
    let compiler: ExactJSON = .object([
        "host": .object(["canvas_format_id": .string("square"), "canvas_format_registry_id": registry["registry"]["schema"], "canvas_format_registry_digest": registry["digest"],
                          "resolved_catalog_id": .string("default"), "catalog_mode": .string("default"), "background": .string("white"), "palette": palette]),
        "composition_seed": .string(seed), "macro_expansion_limits": .object(["max_invocations": .string("64"), "max_depth": .string("16"), "max_evaluation_steps": .string("8192"), "max_nodes_per_invocation": .string("128"), "max_total_nodes": .string("128")]),
        "stage15_variation": .null, "error_policy": .string("omit_and_continue"),
        "hard_resource_policy": .object(["identity": .string("apple.host-check.v1"), "budget": budget]), "operational_resource_budget": budget,
    ])
    let retry: ExactJSON = .object(["max_attempts": .integer(1), "attempt_timeout_ms": .string("120000"), "total_timeout_ms": .string("120000"), "retry_delay_ms": .string("0")])
    var config: ExactJSON = .object([
        "envelope_limits": .object(["max_input_bytes": .integer(16 * 1024 * 1024), "max_snapshot_bytes": .integer(32 * 1024 * 1024), "max_output_bytes": .integer(64 * 1024 * 1024)]),
        "language": .string("en"), "compiler": compiler, "definitions": .array([]), "macro_summaries": .array([]), "catalogs": .array([]),
        "prompt_limits": .object(["max_catalog_entries": .integer(64), "max_summary_bytes": .integer(8192), "max_catalog_serialized_bytes": .integer(1048576), "max_source_bytes": .integer(400000), "max_response_bytes": .integer(1048576)]),
        "catalog_retry": retry, "stage1_retry": retry, "hole_retry": retry,
    ])
    if case .image = authoring {
        let input: ExactJSON = .object(["action": .string("pipeline_manifest"), "kind": .string("image"),
            "language": .string("en"), "canvas_format_id": .string("square"),
            "catalog": .object(["id": .string("default"), "mode": .string("fixed")]),
            "render_seed": .string("42"), "composition_read": .bool(true),
            "route": .string("stages"), "reads_images": .bool(false)])
        let manifest = try ExactJSON(data: InkuCore.savedWork(input.data))
        config["image"] = manifest["config"]["image"]
    }
    let options: ExactJSON = .object(["resolved_color_map": .object([:]), "catalog_id": .string("default"), "canvas": .object(["width": .integer(128), "height": .integer(128)]), "canvas_aspect_id": .string("square"), "svg_profile": .string("display"), "render_seed": .string(seed), "composition_seed": .string(seed), "wild": .bool(false), "error_policy": .string("omit_and_continue")])
    let clip: ExactJSON = .object(["tolerance_pixels": .number("0.1"), "max_nodes": .string("50000"), "max_path_elements": .string("200000"), "max_flattened_points": .string("200000"), "max_work": .string("10000000"), "max_output_vertices": .string("200000")])
    return GenerationRequest(authoring: authoring, configuration: config.data, renderOptions: options.data, clipPolicy: clip.data)
}
