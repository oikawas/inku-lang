import XCTest
import Foundation
import InkuCore
import InkuPersistence
import SQLite3
@testable import InkuHost

final class CompositionUpdateTests: XCTestCase, @unchecked Sendable {
    private func cases() throws -> ExactJSON {
        var path = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        while path.path != "/" {
            let file = path.appendingPathComponent("server/tests/data/composition-rules-server-cases.json")
            if FileManager.default.fileExists(atPath: file.path) { return try ExactJSON(data: Data(contentsOf: file)) }
            path.deleteLastPathComponent()
        }
        throw HostError("missing_composition_cases")
    }

    private func database() throws -> InkuDatabase {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-composition-\(UUID())")
        return try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
    }

    private func validContext(_ work: inout SavedWork, composition: ExactJSON?, config: ExactJSON = .object([:]),
                              authority: String = "description_authoritative") throws -> ExactJSON {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let dir = root.appendingPathComponent("persistence/fixtures/saved-context")
        let input = try ExactJSON(data: Data(contentsOf: dir.appendingPathComponent("upgrade-swift-performance-v1.request.json")))
        let answer = try ExactJSON(data: Data(contentsOf: dir.appendingPathComponent("upgrade-swift-performance-v1.answer.json")))
        let history = input["facts"]["history"]
        work.catalogID = history["catalog_id"].string
        work.renderColorCatalogID = history["render_color_catalog_id"].string
        work.renderColorMap = history["render_color_map"].string
        work.renderCanvasAspectID = history["render_canvas_aspect_id"].string
        work.renderSeed = history["render_seed"].string
        work.renderWild = history["render_wild"].number == "1"
        var original = try ExactJSON(data: Data(try answer.requiredString("bytes").utf8))
        if let composition {
            var answer = composition["answer"]
            if answer["thesis"].string == nil { answer["thesis"] = .string("") }
            if answer["form"].string == nil { answer["form"] = .string("grid") }
            if answer["main_law"].string == nil { answer["main_law"] = .string("B1") }
            answer["things"] = .array([])
            answer["laws"] = .object([:])
            answer["reason"] = .string("")
            original["description_ddl"]["composition"] = .object(["state": .string("used"), "answer": answer])
        }
        var changes: ExactJSON = .object(["variation_id": .string(work.id), "source": .string(work.ddl ?? ""),
            "authority": .object(["protocol_version": .string("inku.variation-authority.v1"), "revision": .string("0"),
                                  "origin": .string("stage1_generated"), "authority": .string(authority)])])
        if config["compiler"].object != nil { changes["config"] = config }
        return try SavedPerformance.coreContext(.object(["action": .string("derive"), "parent": .string(original.text), "changes": changes]))
    }

    private func saved(_ db: InkuDatabase, id: String, nodeID: String, parent: String? = nil,
                       kind: String? = nil, composition: ExactJSON, config: ExactJSON = .object([:]), ddl: String = "x",
                       authority: String = "description_authoritative") async throws -> SavedWork {
        var work = SavedWork(id: id + "_0", at: 1, input: "雪", score: "{}", svg: "<svg/>", ddl: ddl, lineageNodeID: nodeID)
        let context = try validContext(&work, composition: composition, config: config, authority: authority)
        let node = LineageNode(id: nodeID, historyID: work.id, at: 1)
        let edge = parent.map { LineageEdge(id: "edge-" + id, parentNodeID: $0, childNodeID: nodeID, derivationKind: kind!, at: 1) }
        let snapshot = Data("{}".utf8)
        let initial = try await db.compareAndSwapExecution(id: id, expectedRevision: nil, snapshot: snapshot)
        _ = try await db.commitEffect(id: id, expectedRevision: initial.revision, effectID: "save-render:0", snapshot: snapshot,
            acknowledgement: SavedPerformance.acknowledgement(workID: work.id, context: context), work: work, node: node, edge: edge,
            savedContext: context.data)
        return work
    }

    func testLegacyUnknownParentCanSaveMetadataButDDLAuthorityCannot() async throws {
        let db = try database(), host = PipelineHost(database: db)
        let composition: ExactJSON = .object(["answer": .object(["form": .string("grid")])])
        for (index, authority) in ["legacy_unknown", "ddl_authoritative"].enumerated() {
            let parent = "legacy\(index)", nodeID = "parent\(index)"
            _ = try await saved(db, id: parent, nodeID: nodeID, composition: composition, authority: authority)
            let id = "child\(index)"
            var work = SavedWork(id: id + "_0", at: 2, input: "雪", score: "{}", svg: "<svg/>", ddl: "x", lineageNodeID: id)
            let edge = LineageEdge(id: "edge-" + id, parentNodeID: nodeID, childNodeID: id, derivationKind: "composition_form_change", at: 2)
            let settings: ExactJSON = .object(["lineage_parent_node_id": .string(nodeID), "composition_form": .string("bands")])
            let context = try validContext(&work, composition: nil)
            let stored = StandaloneCandidate(candidate: StoredCandidate(work: work, node: LineageNode(id: id, historyID: work.id, at: 2), edge: edge, context: context.data, compositionRuleSettings: settings.data))
            _ = try await db.compareAndSwapExecution(id: id, expectedRevision: nil, snapshot: JSONEncoder().encode(stored))
            if authority == "legacy_unknown" { _ = try await host.saveCandidate(executionID: id) }
            else {
                do { _ = try await host.saveCandidate(executionID: id); XCTFail("locked parent saved") }
                catch let error as HostError { XCTAssertEqual(error.code, "description_locked") }
            }
        }
    }

    func testCopiedRecordUsesWalkAndOwnFormChangeWins() async throws {
        let db = try database(), host = PipelineHost(database: db)
        let parentRecord: ExactJSON = .object(["answer": .object(["form": .string("grid"), "thesis": .string("海")])])
        _ = try await saved(db, id: "parent", nodeID: "p", composition: parentRecord)
        let copied = try await saved(db, id: "copy", nodeID: "c", parent: "p", kind: "tool_change", composition: parentRecord)
        let inherited = try await host.compositionRecord(work: copied)
        XCTAssertNil(inherited.own)
        XCTAssertEqual(inherited.inherited?["via"], .array([.string("tool_change")]))
        XCTAssertEqual(inherited.inherited?["answer"]["form"].string, "grid")
        let changed: ExactJSON = .object(["answer": .object(["form": .string("bands")])])
        let child = try await saved(db, id: "form", nodeID: "f", parent: "p", kind: "composition_form_change", composition: changed)
        let own = try await host.compositionRecord(work: child)
        XCTAssertEqual(own.own?["answer"]["form"].string, "bands")
        let batched = try await host.compositionRecords(works: [copied, child])
        XCTAssertEqual(batched[copied.id]?.inherited, inherited.inherited)
        XCTAssertEqual(batched[child.id]?.own, own.own)
    }

    /// A `replay` copied its record only when it keeps its parent's DDL (the core's `Reads::ByDdl`); a redraw from
    /// unchanged words read them again and shows its own, as the Server does.
    func testReplayRecordIsCopiedOnlyWithTheParentsDDL() async throws {
        let db = try database(), host = PipelineHost(database: db)
        let parentRecord: ExactJSON = .object(["answer": .object(["form": .string("grid")])])
        let childRecord: ExactJSON = .object(["answer": .object(["form": .string("bands")])])
        _ = try await saved(db, id: "parent", nodeID: "p", composition: parentRecord, ddl: "雪 が 降る")
        let score = try await saved(db, id: "score", nodeID: "s", parent: "p", kind: "replay", composition: parentRecord,
                                    ddl: "  雪\n が\u{3000}降る ")
        let read = try await saved(db, id: "read", nodeID: "r", parent: "p", kind: "replay", composition: childRecord, ddl: "雨")
        let edit = try await saved(db, id: "edit", nodeID: "e", parent: "p", kind: "description_edit", composition: childRecord, ddl: "雨")
        let copied = try await host.compositionRecord(work: score)
        XCTAssertNil(copied.own)
        XCTAssertEqual(copied.inherited?["via"], .array([.string("replay")]))
        for work in [read, edit] {
            let own = try await host.compositionRecord(work: work)
            XCTAssertEqual(own.own?["answer"]["form"].string, "bands")
            XCTAssertNil(own.inherited)
        }
        let batched = try await host.compositionRecords(works: [score, read, edit])
        XCTAssertNil(batched[score.id]?.own)
        XCTAssertEqual(batched[score.id]?.inherited, copied.inherited)
        XCTAssertEqual(batched[read.id]?.own?["answer"]["form"].string, "bands")
        XCTAssertEqual(batched[edit.id]?.own?["answer"]["form"].string, "bands")
    }

    /// A broken saved context costs only its own work the record: a `description_ddl` that is not an object gives none,
    /// and an acknowledgement naming another work is passed over for the work's imported context.
    func testBrokenSavedContextLeavesOnlyThatWorkWithoutARecord() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-broken-context-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let db = try InkuDatabase(url: url), host = PipelineHost(database: db)
        let grid: ExactJSON = .object(["answer": .object(["form": .string("grid")])])
        let good = try await saved(db, id: "good", nodeID: "g", composition: grid)
        let broken = try await saved(db, id: "broken", nodeID: "b", composition: grid)
        let moved = try await saved(db, id: "moved", nodeID: "m", composition: grid)
        var handle: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &handle), SQLITE_OK)
        defer { sqlite3_close(handle) }
        let sql = """
            UPDATE effect_acknowledgements SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT), '$.performance.description_ddl', 'words') AS BLOB) WHERE execution_id = 'broken';
            INSERT INTO imported_performance_contexts(work_id, context) SELECT 'moved_0', CAST(json_set(json_extract(CAST(acknowledgement AS TEXT), '$.performance'), '$.description_ddl.composition.answer.form', 'bands') AS BLOB) FROM effect_acknowledgements WHERE execution_id = 'moved';
            UPDATE effect_acknowledgements SET acknowledgement = CAST(json_set(CAST(acknowledgement AS TEXT), '$.work_id', 'other_0') AS BLOB) WHERE execution_id = 'moved';
            """
        XCTAssertEqual(sqlite3_exec(handle, sql, nil, nil, nil), SQLITE_OK)
        let records = try await host.compositionRecords(works: [good, broken, moved])
        XCTAssertEqual(records[good.id]?.own?["answer"]["form"].string, "grid")
        XCTAssertNotNil(records[broken.id])
        XCTAssertNil(records[broken.id]?.own)
        XCTAssertEqual(records[moved.id]?.own?["answer"]["form"].string, "bands")
    }

    /// A description draw takes no image record from its parent (the Server's `start`), whatever its kind.
    func testDescriptionDrawTakesNoInheritedImage() throws {
        let inherit: ExactJSON = .object(["image_ddl": .object(["schema": .string("x")]), "image_provenance": .string("photo")])
        let description = PipelineHost.inheritedImage(inherit, authoring: .description("雪", autoCatalog: false))
        XCTAssertNil(description.ddl)
        XCTAssertNil(description.provenance)
        let direct = PipelineHost.inheritedImage(inherit, authoring: .directDDL("x"))
        XCTAssertEqual(direct.ddl, inherit["image_ddl"].data)
        XCTAssertEqual(direct.provenance, "photo")
    }

    func testCandidateStoredBeforeV14CanBeSavedAfterMigration() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-old-candidate-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let before = try InkuDatabase(url: url)
        var work = SavedWork(id: "candidate_0", at: 2, input: "雪", score: "{}", svg: "<svg/>", ddl: "x", lineageNodeID: "candidate")
        let context = try validContext(&work, composition: nil)
        let stored = StandaloneCandidate(candidate: StoredCandidate(work: work,
            node: LineageNode(id: "candidate", historyID: work.id, at: 2), edge: nil, context: context.data))
        _ = try await before.compareAndSwapExecution(id: "candidate", expectedRevision: nil, snapshot: JSONEncoder().encode(stored))
        var handle: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &handle), SQLITE_OK)
        let sql = "DROP TABLE saijiki_migration; DELETE FROM schema_migrations WHERE identifier = 'swift-v20-saijiki-v5'; DELETE FROM schema_migrations WHERE identifier = 'swift-v19-render-platform-build'; ALTER TABLE history DROP COLUMN render_build_number; ALTER TABLE history DROP COLUMN render_platform; DELETE FROM schema_migrations WHERE identifier = 'swift-v18-kotei-requested'; ALTER TABLE history DROP COLUMN kotei_requested; DELETE FROM schema_migrations WHERE identifier = 'swift-v17-work-title'; ALTER TABLE history DROP COLUMN title; DELETE FROM schema_migrations WHERE identifier = 'swift-v16-execution-checked-revision'; DROP TABLE execution_checks; DELETE FROM schema_migrations WHERE identifier = 'swift-v15-draw-route-backfill'; DROP TABLE saved_context_body_refs; DROP TABLE saved_context_bodies; DELETE FROM schema_migrations WHERE identifier = 'swift-v14-saved-context-bodies'; PRAGMA user_version = 13;"
        XCTAssertEqual(sqlite3_exec(handle, sql, nil, nil, nil), SQLITE_OK)
        sqlite3_close(handle)
        let after = try InkuDatabase(url: url)
        let host = PipelineHost(database: after)
        let saved = try await host.saveCandidate(executionID: "candidate")
        XCTAssertEqual(saved.id, work.id)
        let restored = try await host.savedPerformanceContext(workID: work.id)
        XCTAssertEqual(restored["schema"].string, "inku.saved-work-context.v1")
    }

    func testV2PreservesLibraryAndAncestryFacts() async throws {
        var work = SavedWork(id: "compare_0", at: 1, input: "雪", score: "{}", svg: "<svg/>", ddl: "x", lineageNodeID: "node")
        let composition: ExactJSON = .object(["answer": .object(["form": .string("grid"), "thesis": .string("海")])])
        var context = try validContext(&work, composition: composition)
        context["host"] = .object(["presentation": .object(["provenance": .object(["displayLabel": .string("fixture label")])])])
        let node = LineageNode(id: "node", historyID: work.id, at: 1)
        var summaries: [SavedAuthoringSummary?] = [], labels: [String?] = [], locks: [Bool?] = [], records: [ExactJSON?] = []
        for compact in [false, true] {
            let db = try database(), host = PipelineHost(database: db)
            let snapshot = Data("{}".utf8)
            let initial = try await db.compareAndSwapExecution(id: "compare", expectedRevision: nil, snapshot: snapshot)
            _ = try await db.commitEffect(id: "compare", expectedRevision: initial.revision, effectID: "save-render:0", snapshot: snapshot,
                acknowledgement: SavedPerformance.acknowledgement(workID: work.id, context: context), work: work, node: node,
                savedContext: compact ? context.data : nil)
            summaries.append(try await host.savedAuthoringSummaries(workIDs: [work.id])[work.id])
            labels.append(try await host.savedDisplayLabels(workIDs: [work.id])[work.id])
            locks.append(try await host.descriptionLocks(workIDs: [work.id])[work.id])
            records.append(try await host.compositionRecord(work: work).own)
            let pluginBytes = try await host.pluginSavedContextBytes(workID: work.id)
            XCTAssertEqual(try ExactJSON(data: pluginBytes)["schema"].string, "inku.saved-work-context.v1")
        }
        XCTAssertEqual(summaries[0], summaries[1]); XCTAssertNotNil(summaries[1])
        XCTAssertEqual(labels[0], labels[1]); XCTAssertEqual(labels[1], "fixture label")
        XCTAssertEqual(locks[0], locks[1]); XCTAssertNotNil(locks[1])
        XCTAssertEqual(records[0], records[1]); XCTAssertNotNil(records[1])
    }

    func testSavedEdgesUseCoreMetadata() async throws {
        let db = try database(), host = PipelineHost(database: db)
        let parent: ExactJSON = .object(["answer": .object(["form": .string("grid"), "main_law": .string("B1"), "thesis": .string("前")])])
        _ = try await saved(db, id: "parent", nodeID: "node", composition: parent)
        let rows = try XCTUnwrap(cases()["metadata"].array)
        for index in [0, 2, 3, 5] {
            let input = rows[index]["input"], expected = rows[index]["expected"]["metadata"]
            let id = "candidate\(index)"
            var work = SavedWork(id: id + "_0", at: 2, input: "雪", score: "{}", svg: "<svg/>", ddl: "x", lineageNodeID: id)
            let node = LineageNode(id: id, historyID: work.id, at: 2)
            let edge = LineageEdge(id: "edge-" + id, parentNodeID: "node", childNodeID: id, derivationKind: input["derivation_kind"].string!, at: 2)
            let context = try validContext(&work, composition: nil)
            let stored = StandaloneCandidate(candidate: StoredCandidate(work: work, node: node, edge: edge, context: context.data, compositionRuleSettings: input["settings"].data))
            _ = try await db.compareAndSwapExecution(id: id, expectedRevision: nil, snapshot: JSONEncoder().encode(stored))
            _ = try await host.saveCandidate(executionID: id)
            let result = try await db.edge(childNodeID: id)
            XCTAssertEqual(try ExactJSON(data: Data(XCTUnwrap(result).metadataJSON.utf8)), expected)
        }
    }

    func testThesisWireBodiesAndOneRetry() throws {
        let ask: ExactJSON = .object(["description": .string("雪"), "language": .string("ja")])
        let request = try CompositionTheses.request(ask: ask)["request"]
        let effect = try CompositionTheses.effect(request: request, actionID: "fixture")
        let provider = ProviderSettings(id: "anthropic", kind: .anthropic, baseURL: URL(string: "https://api.anthropic.com/v1")!, requiresAPIKey: false)
        let claude = try ProviderWire.prepare(action: effect.data, provider: provider, model: "claude-test", maxTokens: 4096, key: "fixture").request
        let chat = try ChatGPTWire.request(model: "gpt-test", prompt: effect["payload"]["prompt"].data, answerLimit: 16384)
        for body in [try XCTUnwrap(claude.httpBody), chat.body] {
            let text = String(decoding: body, as: UTF8.self)
            let parsed = try ExactJSON(data: body)
            XCTAssertTrue(text.contains("theses")); XCTAssertTrue(parsed.text.contains("雪"))
            XCTAssertTrue(parsed.text.contains("構図の係")); XCTAssertTrue(parsed.text.contains("additionalProperties"))
        }
        let retry = try CompositionTheses.retry(ask: ask, answer: "{}", attempt: 1)
        XCTAssertEqual(retry["next"].string, "send")
        XCTAssertEqual(retry["prompt_digest"].string, try CompositionTheses.digest(request: retry["request"]))
        let second = try CompositionTheses.retry(ask: ask, answer: #"{"theses":["雪を大きく描く。","雪を端に集める。","雪を帯に並べる。","雪を広く散らす。"]}"#, attempt: 2)
        XCTAssertEqual(second["next"].string, "accept")
    }

    func testDescriptionGroupsExcludeImagesAndKeepSelectedSingleton() throws {
        let rows = try XCTUnwrap(cases()["groups"].array)
        for row in rows {
            let actual = try ExactJSON(data: InkuCore.descriptionGroups(row["input"].data))
            XCTAssertEqual(actual["groups"], row["expected"]["groups"])
            XCTAssertEqual(actual["total"], row["expected"]["total"])
        }
    }

    func testWorkBoxesExposeCoreCurrentPlaceAndFittedHasNone() throws {
        var input = try XCTUnwrap(cases()["boxes"].array?.first)["input"]
        input["ddl"] = .string("画面比1:1。\n\n「丸」\n画面の横0.5、縦0.5の位置に、直径0.1の白の塗りの円を1個置く。")
        let normal = try ExactJSON(data: InkuCore.chunkMoves(input.data))
        XCTAssertEqual(normal["units"].array?.first?["at"].string, "center")
        input["derivation_kind"] = .string("canvas_fit")
        let fitted = try ExactJSON(data: InkuCore.chunkMoves(input.data))
        XCTAssertEqual(fitted["units"].array?.first?["at"], .null)
    }

    func testPlaceChildIsDDLAuthoritativeAndSavedConfigProducesBoxes() async throws {
        let db = try database(), host = PipelineHost(database: db)
        let boxCase = try XCTUnwrap(cases()["boxes"].array?.first)
        let input = boxCase["input"]
        let ddl = try input.requiredString("ddl")
        let request = try fixture(.directDDL(ddl))
        var config = try ExactJSON(data: request.configuration)
        config["language"] = .string("ja")
        let options = try ExactJSON(data: request.renderOptions)
        let record: ExactJSON = .object(["answer": .object(["form": .string("grid"), "thesis": .string("海")])])
        let work = try await saved(db, id: "placeparent", nodeID: "placeparent", composition: record, config: config, ddl: ddl)
        let boxes = try await host.compositionWorkBoxes(work: work)
        XCTAssertEqual(boxes["units"], boxCase["expected"]["units"])
        let moved = try await host.compositionPlace(work: work, chunk: "大海の", at: "center")
        var child = try fixture(.directDDL(moved.requiredString("ddl")))
        child.configuration = config.data; child.renderOptions = options.data
        child.description = work.effectiveSourceText; child.parentWorkID = work.id; child.derivationKind = "layout_change"
        child.noProviderEffects = true
        let view = try await host.generate(child)
        let context = try await host.savedAuthoringContext(workID: XCTUnwrap(view.savedWorkID))
        XCTAssertEqual(context.authority, "ddl_authoritative")
    }
}
