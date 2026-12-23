import Foundation
import SQLite3
import InkuCore
@testable import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class PlacementTests: XCTestCase {
    let source = "「上」（横0〜1、縦0〜1/3）に、赤い円を1個置く。"
    let record = Data(#"{"placements":[{"by":"composition","kind":"range","numbers":["0","1","0","1/3"],"sentence":"\ufffcに、赤い円を1個置く","words":"上","words_by":"core","layer":1}],"schema":"inku.placement-record.v1"}"#.utf8)

    func testDerivationKinds() throws {
        let reply = try ExactJSON(data: InkuCore.compositionRules(Data(#"{"action":"derivation_kinds"}"#.utf8)))
        let kinds = try XCTUnwrap(reply["result"]["kinds"].array)
        XCTAssertEqual(kinds.count, 25)
        XCTAssertEqual(kinds.filter { $0["saveable"].bool == true }.count, 24)
        XCTAssertTrue(kinds.contains { $0["kind"].string == "variation" })
        XCTAssertThrowsError(try CoreDerivations.requireWritable("variation"))
        try CoreDerivations.requireWritable("placement_change")
        XCTAssertTrue(CoreDerivations.copiesComposition("placement_change"))
    }

    func testUnquotedRangeNamesKeepPlaceColor() throws {
        let highlighter = DdlHighlighter(saijiki: try Bootstrap().saijiki)
        for (name, suffix, quote) in [
            ("右下", "（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。", "「右下」"),
            ("the bottom right", " (horizontal 2/3 to 1, vertical 2/3 to 1).", #""the bottom right""#)
        ] {
            let prefix = name == "右下" ? "" : "place one red circle at "
            for word in [name, quote] {
                let text = prefix + word + suffix
                let range = (text as NSString).range(of: name)
                let hits = highlighter.marks(text).filter { NSIntersectionRange($0.range, range).length > 0 }
                if word == name {
                    // The English name_span excludes the article.
                    let place = name == "右下" ? range : (text as NSString).range(of: "bottom right")
                    XCTAssertEqual(hits.map(\.range), [place])
                    XCTAssertEqual(hits.first?.style, .token(.place))
                } else { XCTAssertTrue(hits.isEmpty) }
            }
        }
    }

    func testMarksAndCoordinates() throws {
        let highlighter = DdlHighlighter(saijiki: try Bootstrap().saijiki)
        for (text, word) in [("🌙。「円の左」（横0.5、縦0.5）に、赤い円を1個置く。","円"),
                             (#"🌙 place one red circle at "circle left" (horizontal 0.5, vertical 0.5)."#,"circle")] {
            let rows = try PlacementQuery(source: text).states().rows
            let quoted = try XCTUnwrap(rows.first(where: \.quoted))
            let marks = highlighter.marks(text)
            XCTAssertFalse(marks.contains { NSIntersectionRange($0.range, quoted.words).length > 0 })
            XCTAssertTrue(marks.contains { (text as NSString).substring(with: $0.range) == word })
        }
        let paper = CGRect(x: -35, y: 50, width: 720, height: 360)
        XCTAssertEqual(CanvasInteraction.placementDrag(from: CGPoint(x: 0, y: 55), to: CGPoint(x: 40, y: 100), in: paper),
                       [35,5,75,50,720,360])
    }

    func testCanvasPlacementControlFollowsWorkAndNamedOrTurnRows() throws {
        let draft = PlacementDraft()
        XCTAssertFalse(draft.showsCanvasControl(workID: "a"))
        let named = PlacementQuery(source: source)
        draft.read(named, workID: "a", states: try named.states())
        XCTAssertTrue(draft.showsCanvasControl(workID: "a"))
        XCTAssertFalse(draft.showsCanvasControl(workID: "b"))
        let numeric = PlacementQuery(source: "横0.5、縦0.5に、赤い円を1個置く。")
        draft.read(numeric, workID: "a", states: try numeric.states())
        XCTAssertFalse(draft.showsCanvasControl(workID: "a"))
        let turn = PlacementQuery(source: "Place one red square side length 0.1 rotated 1 degree at horizontal 0.5, vertical 0.5.")
        draft.read(turn, workID: "a", states: try turn.states())
        XCTAssertTrue(draft.showsCanvasControl(workID: "a"))
    }

    func testAppRepositionMetadata() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let url = root.appendingPathComponent("works.sqlite")
        let script = PlacementScript()
        let app = AppModel(databaseURL: url, transport: script)
        await app.initialize()
        let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
            models: [ProviderModelSettings(id: "a"),ProviderModelSettings(id: "b")])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: ModelSelection(stage1Model: "check:a", stage2Model: "check:a")))
        try await app.selectSharedDrawingModel("check:a")
        let drawn = await app.drawNewDDL(#"place one red circle at "above" ()."#)
        XCTAssertTrue(drawn, app.errorText ?? app.status)
        let database = try InkuDatabase(url: url)
        let firstID = try XCTUnwrap(app.displayedWork?.id)
        var connection: OpaquePointer?
        XCTAssertEqual(sqlite3_open(url.path, &connection), SQLITE_OK)
        var statement: OpaquePointer?
        XCTAssertEqual(sqlite3_prepare_v2(connection, "UPDATE history SET stage1_model = NULL, stage2_model = NULL WHERE id = ?", -1, &statement, nil), SQLITE_OK)
        _ = firstID.withCString { sqlite3_bind_text(statement, 1, $0, -1, unsafeBitCast(-1, to: sqlite3_destructor_type.self)) }
        XCTAssertEqual(sqlite3_step(statement), SQLITE_DONE)
        sqlite3_finalize(statement)
        sqlite3_close(connection)
        let stored = try await database.work(id: firstID)
        let unrecorded = try XCTUnwrap(stored)
        XCTAssertNil(unrecorded.stage1Model)
        XCTAssertNil(unrecorded.stage2Model)
        await app.selectWork(unrecorded)
        for indices in [[0], []] {
            let parent = try XCTUnwrap(app.displayedWork)
            try await app.selectSharedDrawingModel("check:b")
            let source = try XCTUnwrap(parent.ddl)
            let draft = indices.isEmpty ? app.placementBox : PlacementDraft()
            let input = try await app.placementQuery(source: source, workID: parent.id, draft: nil)
            draft.read(input, workID: parent.id, states: try input.states())
            draft.editable = true
            func offer() -> RepositionOffer {
                RepositionOffer(model: app, draft: draft, work: parent, source: source, indices: indices,
                                finished: indices.isEmpty ? nil : {})
            }
            let before = await script.actions
            let cancelled = offer()
            XCTAssertTrue(cancelled.title.contains("LLM"))
            cancelled.cancel()
            await cancelled.confirm()
            let stale = offer()
            draft.editable = false
            await stale.confirm()
            draft.editable = true
            let accepted = offer()
            let staged = await script.actions
            XCTAssertEqual(before, staged)
            XCTAssertEqual(app.displayedWork?.id, parent.id)
            await accepted.confirm()
            await accepted.confirm()
            let sent = await script.actions
            XCTAssertEqual(sent.count, before.count + 1, app.errorText ?? app.status)
            let child = try XCTUnwrap(app.displayedWork)
            XCTAssertNotEqual(child.id, parent.id)
            let edge = try await database.edge(childNodeID: XCTUnwrap(child.lineageNodeID))
            XCTAssertEqual(edge?.derivationKind, "placement_change")
            let metadata = try ExactJSON(data: Data(XCTUnwrap(edge?.metadataJSON).utf8))
            XCTAssertEqual(metadata["indices"].array?.compactMap { $0.number.flatMap(Int.init) }, indices)
            XCTAssertEqual(metadata["model_before"].string, parent.stage1Model)
            XCTAssertEqual(metadata["model_after"].string, "check:b")
        }
        let actions = await script.actions
        XCTAssertEqual(actions, ["above","above","above"])
        let references = await script.modelReferences
        XCTAssertEqual(references, ["check:a", "check:b", "check:b"])
    }

    func testOneTimePlacementAtSendBoundary() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let url = root.appendingPathComponent("works.sqlite")
        let db = try InkuDatabase(url: url)
        let bootstrap = try Bootstrap()
        var request = try bootstrap.request(inputMode: "ddl", source: #"place one red circle at "above" ()."#,
            description: "", language: "en", catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: HostSettings())
        request.models = ModelSelection(stage1Model: "check:first", stage2Model: "check:second")
        let seeded = try await PipelineHost(database: db, transport: OfflineTransport()).generate(request)
        let id = try XCTUnwrap(seeded.savedWorkID)
        var connection: OpaquePointer?
        guard sqlite3_open(url.path, &connection) == SQLITE_OK else { return XCTFail("Fixture DB") }
        let sql = """
        INSERT INTO saijiki_migration(work_id,detail,placement)
        VALUES ('\(id)','{}','{"words":["above"],"consumed":false,"legacy_redraw":true}')
        """
        XCTAssertEqual(sqlite3_exec(connection, sql, nil, nil, nil), SQLITE_OK)
        sqlite3_close(connection)
        request.parentWorkID = id
        request.derivationKind = "ddl_edit"
        request.allowPlacement = true
        for stop in [PlacementScript.Stop.before, .after] {
            let script = PlacementScript(stop: stop)
            do {
                let result = try await PipelineHost(database: db, transport: script).generate(request)
                XCTAssertNil(result.savedWorkID)
            } catch is CancellationError {}
            let marker = try await db.migrationPlacement(workID: id)
            XCTAssertEqual(try ExactJSON(data: XCTUnwrap(marker))["consumed"].bool, stop == .after)
            let calls = await script.actions
            XCTAssertEqual(calls.count, stop == .after ? 1 : 0)
        }
        let script = PlacementScript()
        let child = try await PipelineHost(database: InkuDatabase(url: url), transport: script).generate(request)
        let marker = try await db.migrationPlacement(workID: XCTUnwrap(child.savedWorkID))
        XCTAssertEqual(try ExactJSON(data: XCTUnwrap(marker))["consumed"].bool, true)
        let calls = await script.actions
        XCTAssertTrue(calls.isEmpty)
        let pack = root.appendingPathComponent("migration.inkupack")
        try await db.exportWorkPack(ids: [XCTUnwrap(child.savedWorkID)], to: pack, host: "test", appVersion: "1", build: 1)
        let other = try InkuDatabase(url: root.appendingPathComponent("other.sqlite"))
        for _ in 0..<2 {
            _ = try await other.importWorkPack(WorkPackReader(url: pack), renderDefaults: bootstrap.workPackRenderDefaults(),
                                               colorMaps: bootstrap.workPackColorMaps())
            let imported = try await other.migrationPlacement(workID: XCTUnwrap(child.savedWorkID))
            XCTAssertEqual(try ExactJSON(data: XCTUnwrap(imported))["consumed"].bool, true)
        }
    }

    func testLegacyOnlyRangeMovesIntoPlacementSnapshot() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let db = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        let script = PlacementScript()
        let host = PipelineHost(database: db, transport: script)
        let source = "place one red circle at the top left (horizontal 2/3 to 1, vertical 2/3 to 1)."
        var request = try Bootstrap().request(inputMode: "ddl", source: source, description: "", language: "en",
            catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: HostSettings())
        request.models = ModelSelection(stage1Model: "check:first", stage2Model: "check:second")
        request.completionRanges = Data(#"{"schema":"inku.completion-ranges.v1","ranges":[{"words":"the bottom right","horizontal":["2/3","1"],"vertical":["2/3","1"],"sentence":"place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."}]}"#.utf8)
        request.allowPlacement = true
        let view = try await host.generate(request)
        let id = try XCTUnwrap(view.savedWorkID, view.phase)
        let actions = await script.actions
        XCTAssertEqual(actions, ["the top left"])
        XCTAssertNil(view.completionRangesJSON)
        XCTAssertNotNil(view.placementRecordJSON)
        let saved = try await host.savedAuthoringContext(workID: id)
        XCTAssertNil(saved.completionRanges)
        XCTAssertNotNil(saved.placementRecord)
        let context = try await db.performanceContext(workID: id)
        let body = try ExactJSON(data: XCTUnwrap(context))
        XCTAssertNil(body.object?["completion_ranges"])
        XCTAssertEqual(body["placement_record"]["placements"].array?.first?["words"].string, "the top left")
    }

    func testScriptedPlacement() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let db = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        let transport = PlacementScript()
        let host = PipelineHost(database: db, transport: transport)
        let bootstrap = try Bootstrap()
        let empty = "place one red circle at \"above\" ()."
        func make(_ text: String) throws -> GenerationRequest {
            var request = try bootstrap.request(inputMode: "ddl", source: text, description: "", language: "en",
                catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: HostSettings())
            request.models = ModelSelection(stage1Model: "check:first", stage2Model: "check:second")
            request.allowPlacement = true
            return request
        }
        var disabled = try make(empty)
        disabled.allowPlacement = false
        _ = try await host.generate(disabled)
        let before = await transport.actions
        XCTAssertEqual(before, [])
        let failure = try await PipelineHost(database: db, transport: PlacementScript(stop: .rejected)).generate(make(empty))
        XCTAssertNotNil(failure.savedWorkID)
        XCTAssertTrue(failure.visibleDDL?.contains("()") == true)
        let mixed = empty + "\n" + #"place one blue circle at "below" ()."#
        let partial = try await PipelineHost(database: db, transport: PlacementScript()).generate(make(mixed))
        XCTAssertNotNil(partial.savedWorkID)
        XCTAssertTrue(partial.visibleDDL?.contains("0.25") == true)
        XCTAssertTrue(partial.visibleDDL?.contains(#""below" ()"#) == true)
        let parent = try await host.generate(make(empty))
        let id = try XCTUnwrap(parent.savedWorkID, parent.phase)
        let saved = try await host.savedAuthoringContext(workID: id)
        let record = try ExactJSON(data: XCTUnwrap(saved.placementRecord))
        let placed = try XCTUnwrap(record["placements"].array?.first)
        XCTAssertEqual(placed["reader"].string, "check:first")
        let original = try XCTUnwrap(try ExactJSON(data: XCTUnwrap(saved.document))["source"].string)
        XCTAssertTrue(original.contains("0.25"))
        for indices in [[0], []] {
            var request = try make(original)
            request.parentWorkID = id
            request.derivationKind = "placement_change"
            request.reposition = indices
            let child = try await host.generate(request)
            XCTAssertNotNil(child.savedWorkID, child.phase)
            XCTAssertNotEqual(child.savedWorkID, id)
        }
        var explicit = try make(original)
        explicit.parentWorkID = id
        explicit.derivationKind = "placement_change"
        explicit.reposition = []
        let rejected = try await PipelineHost(database: db, transport: PlacementScript(stop: .rejected)).generate(explicit)
        XCTAssertNil(rejected.savedWorkID)
        XCTAssertEqual(rejected.phase, "failed")
        var renamed = try make(original.replacingOccurrences(of: "above", with: "below"))
        renamed.parentWorkID = id
        renamed.derivationKind = "ddl_edit"
        _ = try await host.generate(renamed)
        var moved = try make(original.replacingOccurrences(of: "0.25", with: "0.4"))
        moved.parentWorkID = id
        moved.derivationKind = "ddl_edit"
        _ = try await host.generate(moved)
        let actions = await transport.actions
        XCTAssertEqual(actions, ["above","above","above","below"])
    }

    func testNoSeedFallbackOnCompositionFailure() throws {
        for reason in ["binding_unavailable","invalid_request","internal_invariant","internal","invalid_response","recompose_failed"] {
            let result = Recomposition.choose(configuration: .null, source: source, mode: .chance, seed: "9",
                placementRecord: record, call: { _ in ExactJSON.object(["error": .string(reason)]).data })
            XCTAssertThrowsError(try result.sourceForDrawing(display: AppModel().display))
        }
        let broken = Recomposition.choose(configuration: .null, source: source, mode: .chance, seed: "9",
            placementRecord: record, call: { _ in
                Data(#"{"schema":"inku.composition-recompose.v1","outcome":"recomposed","source":"x"}"#.utf8)
            })
        XCTAssertThrowsError(try broken.sourceForDrawing(display: AppModel().display))
    }

    func testSaveAdoptAndChooseAgain() async throws {
        try await checkAdoption(stages: false)
    }

    func testGeneratedCompositionAfterRestart() async throws {
        try await checkAdoption(stages: true)
    }

    private func checkAdoption(stages: Bool) async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let url = root.appendingPathComponent("works.sqlite")
        let db = try InkuDatabase(url: url)
        let transport = OfflineTransport()
        let host = PipelineHost(database: db, transport: transport)
        let bootstrap = try Bootstrap()
        func make(_ text: String) throws -> GenerationRequest {
            try bootstrap.request(inputMode: "ddl", source: text, description: "", language: stages ? "en" : "ja", catalogID: "default",
                                  canvasID: "square", seed: "42", wild: false, settings: HostSettings())
        }
        var initial = try make(source)
        initial.placementRecord = record
        let view: PipelineView
        if stages {
            let script = PlacementStages()
            let description = "A red circle above black dots scattered at the bottom"
            var request = try bootstrap.request(inputMode: "description", source: description, description: description,
                language: "en", catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: HostSettings(), compositionSeed: "42")
            var config = try ExactJSON(data: request.configuration).object ?? [:]
            config.removeValue(forKey: "laws")
            config.removeValue(forKey: "colors")
            request.configuration = ExactJSON.object(config).data
            request.models = ModelSelection(stage1Model: "check:first", stage2Model: "check:second")
            view = try await PipelineHost(database: db, transport: script).generate(request)
            let calls = await script.calls
            XCTAssertEqual(calls, ["generate_normalized_ddl", "read_composition"])
            XCTAssertNotNil(view.placementRecordJSON)
        } else { view = try await host.generate(initial) }
        let original = try XCTUnwrap(view.savedWorkID)
        var id = original
        for seed in ["1","2"] {
            let reopened = PipelineHost(database: try InkuDatabase(url: url), transport: transport)
            let saved = try await reopened.savedAuthoringContext(workID: id)
            let prior = try XCTUnwrap(saved.placementRecord)
            let text = try XCTUnwrap(try ExactJSON(data: XCTUnwrap(saved.document))["source"].string)
            let config = try ExactJSON(data: saved.configuration)
            let choice = Recomposition.choose(configuration: config, source: text, mode: .principled,
                seed: seed, placementRecord: prior)
            let chosen = try XCTUnwrap(choice.source, choice.reason ?? "")
            var child = try make(chosen)
            child.parentWorkID = id
            child.derivationKind = "layout_change"
            child.placementRecord = try XCTUnwrap(choice.placementRecord)
            child.saveHistory = false
            let candidate = try await reopened.generate(child)
            let work = try await reopened.saveCandidate(executionID: candidate.executionID)
            let result = try await reopened.savedAuthoringContext(workID: work.id)
            let rows = try PlacementQuery(source: chosen, config: config,
                record: ExactJSON(data: XCTUnwrap(result.placementRecord))).states().rows
            XCTAssertTrue(rows.contains { $0.recordedBy == "composition" })
            XCTAssertTrue(rows.filter(\.quoted).allSatisfy { $0.state == "placed" })
            let previous = try await reopened.savedAuthoringContext(workID: id)
            XCTAssertEqual(previous.placementRecord, prior)
            id = work.id
        }
        let pack = root.appendingPathComponent("child.inkupack")
        try await db.exportWorkPack(ids: [id], to: pack, host: "test", appVersion: "1", build: 1)
        let other = try InkuDatabase(url: root.appendingPathComponent("other.sqlite"))
        _ = try await other.importWorkPack(WorkPackReader(url: pack), renderDefaults: bootstrap.workPackRenderDefaults(), colorMaps: bootstrap.workPackColorMaps())
        let result = try await PipelineHost(database: other, transport: transport).savedAuthoringContext(workID: id)
        let last = try await host.savedAuthoringContext(workID: id)
        XCTAssertEqual(result.placementRecord, last.placementRecord)
        if stages {
            // A self-contained review pack. No author database or live account is involved.
            let script = PlacementScript()
            var placed = try make(#"place one red circle at "above" ()."#)
            placed.models = ModelSelection(stage1Model: "check:first", stage2Model: "check:second")
            placed.allowPlacement = true
            let point = try await PipelineHost(database: db, transport: script).generate(placed)
            let square = try await host.generate(bootstrap.request(inputMode: "ddl",
                source: "「月」（横0.5、縦0.5）に、一辺0.3の回転30度の青い四角を1個置く。",
                description: "", language: "ja", catalogID: "default", canvasID: "square",
                seed: "42", wild: false, settings: HostSettings()))
            let ids = [original, try XCTUnwrap(point.savedWorkID), try XCTUnwrap(square.savedWorkID)]
            for workID in ids {
                try await db.setAnnotation(id: workID, note: "test data")
                let context = try await host.savedAuthoringContext(workID: workID)
                let text = try ExactJSON(data: XCTUnwrap(context.document))["source"]
                let states = try PlacementQuery(source: XCTUnwrap(text.string), config: ExactJSON(data: context.configuration),
                    record: context.placementRecord.map { try ExactJSON(data: $0) }).states()
                XCTAssertEqual(states.pending, 0)
                XCTAssertTrue(states.rows.contains(where: \.quoted))
                if workID == square.savedWorkID {
                    XCTAssertTrue(states.rows.contains { $0.raw["overlay"]["shape"].string == "turn" })
                }
            }
            let review = root.appendingPathComponent("placements.inkupack")
            try await db.exportWorkPack(ids: ids, to: review, host: "test", appVersion: "1", build: 1)
            let reviewer = try InkuDatabase(url: root.appendingPathComponent("review.sqlite"))
            _ = try await reviewer.importWorkPack(WorkPackReader(url: review), renderDefaults: bootstrap.workPackRenderDefaults(),
                                                   colorMaps: bootstrap.workPackColorMaps())
            for workID in ids {
                let note = try await reviewer.libraryAnnotation(id: workID)
                XCTAssertEqual(note.note, "test data")
            }
            if let folder = ProcessInfo.processInfo.environment["INKU_PLACEMENT_EXAMPLES_DIR"] {
                try FileManager.default.copyItem(at: review, to: URL(fileURLWithPath: folder).appendingPathComponent(review.lastPathComponent))
            }
        }
        let count = await transport.actions
        XCTAssertEqual(count, 0)
    }
}
