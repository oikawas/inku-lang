import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// Things moved by hand in a saved work, from the core's answer to the one new work of the series.
@MainActor final class PhoneGrabSaveTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-grab-save-\(UUID())")
    }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func code(_ step: () async throws -> Void) async -> String? {
        do { try await step(); return nil } catch { return (error as? HostError)?.code ?? "\(error)" }
    }

    /// What must come over from the parent as it is.
    private func kept(_ work: SavedWork) -> [String?] {
        [work.catalogID, work.renderColorCatalogID, work.renderColorMap, work.renderCanvasAspectID, work.renderCanvasAspect,
         work.renderCanvasAspectRatio.map { String($0) }, work.renderSeed, work.compositionSeed, work.renderWild.map { String($0) },
         work.stage1Model, work.stage2Model, work.sourceText, work.input]
    }

    func testTwoMovesOfAWorkDrawnInWordsBecomeOneWork() async throws {
        let provider = RefineFixture()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: provider)
        app.usesDrawDefaults = true
        await app.initialize()
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                       models: [.init(id: "own", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:own", stage2Model: "fixture:own")))
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:own"; defaults["describe"]?.models.stage2 = "fixture:own"
        defaults["describe"]?.route = "read_and_draw"; defaults["describe"]?.composition = "on"; defaults["describe"]?.sketch = "off"
        defaults["describe"]?.catalog.mode = "fixed"
        try app.saveDrawDefaults(defaults)
        app.phoneDrawText = "紫の にほへる妹"
        let drawn = await app.drawPhoneDescription()
        let made = try XCTUnwrap(drawn, app.phoneDrawFailure ?? "")
        let database = try app.auxiliaryDatabase()
        let row = try await database.work(id: made.id)
        let parent = try XCTUnwrap(row)
        // The colors chosen for the next drawing are not the work's.
        app.catalogID = try XCTUnwrap(app.catalogs.first { $0.id != parent.renderColorCatalogID }).id
        let calls = await provider.tags

        let source = PhoneGrabSource(model: app)
        let draft = try await source.open(parent.id)
        XCTAssertEqual(draft.moveCount, 0)
        let empty = await code { _ = try await source.save(draft) }
        XCTAssertEqual(empty, "unchanged")
        let (units, picked) = try await draft.units(at: CGPoint(x: 0.38, y: 0.38), reach: 0.036)
        let things = units.filter { $0.title != nil }
        XCTAssertEqual(things.count, 2)
        let circle = try XCTUnwrap(units.first { $0.id == picked })
        let triangle = try XCTUnwrap(things.first { $0.id != circle.id })
        XCTAssertTrue(circle.text.contains("円")); XCTAssertTrue(circle.together.box.contains(CGPoint(x: 0.38, y: 0.38)))
        let beside = try await draft.units(at: CGPoint(x: 0.95, y: 0.05), reach: 0.036)
        XCTAssertNil(beside.picked)

        let layers = try await draft.layers(instructions: circle.together.instructions)
        XCTAssertTrue(layers.held.hasPrefix("<svg")); XCTAssertNotNil(layers.below)
        XCTAssertNotNil(layers.above, "the triangle is painted after the circle")

        let first = try await draft.shifted(lines: circle.together.lines, to: .by(dx: 0.2, dy: 0.1))
        XCTAssertEqual(first.dx, 0.2, accuracy: 1e-9); XCTAssertEqual(first.dy, 0.1, accuracy: 1e-9)
        XCTAssertEqual(first.draft.moveCount, 1); XCTAssertEqual(draft.moveCount, 0)
        let movedUnits = try await first.draft.units(at: nil, reach: nil).units
        XCTAssertEqual(movedUnits.map(\.id), units.map(\.id)); XCTAssertEqual(movedUnits.map(\.title), units.map(\.title))
        let moved = try XCTUnwrap(movedUnits.first { $0.id == circle.id })
        XCTAssertEqual(moved.alone.box.minX, circle.alone.box.minX + 0.2, accuracy: 1e-6)
        // Past the edge of the paper it stops, and says how far it went.
        let second = try await first.draft.shifted(lines: triangle.alone.lines, to: .by(dx: 0, dy: 0.9))
        XCTAssertEqual(second.dx, 0); XCTAssertEqual(second.dy, triangle.alone.dy.upperBound, accuracy: 1e-3)
        let still = await code { _ = try await first.draft.shifted(lines: triangle.alone.lines, to: .by(dx: 0, dy: 0)) }
        XCTAssertEqual(still, "unchanged")

        let storedKey = try await database.seriesKey(workID: parent.id)
        let key = try XCTUnwrap(storedKey)
        let child = try await source.save(second.draft)
        let series = try await database.seriesWorks(key: key)
        XCTAssertEqual(series.map(\.item.work.id), [parent.id, child.id])
        let parentNow = try await database.work(id: parent.id)
        XCTAssertEqual(parentNow, parent)
        XCTAssertEqual(kept(child), kept(parent))
        XCTAssertNotEqual(child.score, parent.score); XCTAssertNotEqual(child.svg, parent.svg)
        XCTAssertTrue(try XCTUnwrap(child.ddl).contains("横0.581966、縦0.481966"), child.ddl ?? "")
        let stored = try await database.edge(childNodeID: XCTUnwrap(child.lineageNodeID))
        let edge = try XCTUnwrap(stored)
        XCTAssertEqual(edge.derivationKind, "layout_change"); XCTAssertEqual(edge.parentNodeID, parent.lineageNodeID)
        let metadata = try ExactJSON(data: Data(edge.metadataJSON.utf8))
        XCTAssertEqual(metadata["moves"].array?.compactMap { $0["titles"].array?.first?.string }, [circle, triangle].compactMap(\.title))
        XCTAssertEqual(metadata["moves"].array?.first?["dx"].number.flatMap(Double.init), 0.2)
        XCTAssertNil(metadata["place"].string)

        let parentState = await state(of: parent, in: app), childState = await state(of: child, in: app)
        XCTAssertEqual(parentState, .description); XCTAssertEqual(childState, .userDDL)
        let host = PipelineHost(database: database, transport: provider)
        let context = try await host.savedAuthoringContext(workID: child.id)
        XCTAssertEqual(context.authority, "ddl_authoritative"); XCTAssertNil(context.descriptionDDL)

        // The child is moved again, and its texture changed, from its own places.
        let again = try await source.open(child.id)
        let childUnits = try await again.units(at: nil, reach: nil).units
        let draftUnits = try await second.draft.units(at: nil, reach: nil).units
        XCTAssertEqual(childUnits.map(\.alone.box), draftUnits.map(\.alone.box))
        let corner = try await again.shifted(lines: triangle.alone.lines, to: .place("golden_ll", about: triangle.alone.lines))
        let grandchild = try await source.save(corner.draft)
        let grandchildState = await state(of: grandchild, in: app)
        XCTAssertEqual(grandchildState, .userDDL)
        let tools = try await app.makeToolVariantPlans(work: child, mode: .uniform)
        XCTAssertTrue(try XCTUnwrap(tools.first).source.contains("横0.581966、縦0.481966"))
        let callsAfter = await provider.tags
        XCTAssertEqual(callsAfter, calls)

        // Through a work pack the child keeps what it can be refined by.
        let pack = root.appendingPathComponent("moved.inkupack")
        try await database.exportWorkPack(ids: [parent.id, child.id], to: pack, host: "test", appVersion: "1", build: 1)
        let other = AppModel(databaseURL: root.appendingPathComponent("other.sqlite"), transport: OfflineTransport())
        await other.initialize()
        _ = try await other.importWorkPack(WorkPackReader(url: pack))
        let read = try await other.auxiliaryDatabase().work(id: child.id)
        let imported = try XCTUnwrap(read)
        XCTAssertEqual(imported.ddl, child.ddl); XCTAssertEqual(kept(imported), kept(child))
        let importedState = await state(of: imported, in: other)
        XCTAssertEqual(importedState, .userDDL)
    }

    private func state(of work: SavedWork, in app: AppModel) async -> SavedWorkActionState? {
        await app.loadWorkActionStates(workIDs: [work.id])
        return app.workActionState(for: work)
    }

    func testAWorkFittedOntoAnotherPaperOrWithoutConditionsIsRefused() async throws {
        let transport = OfflineTransport()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        app.seedText = "42"
        let square = try XCTUnwrap(app.canvases.first { $0.widthRatio == $0.heightRatio })
        let paper = try XCTUnwrap(app.canvases.first { $0.widthRatio != $0.heightRatio })
        app.canvasID = square.id
        let drawn = await app.drawNewDDL("背景を白で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の赤の塗りの円を1個置く。")
        XCTAssertTrue(drawn, app.errorText ?? app.status)
        let parent = try XCTUnwrap(app.selectedWork)
        let source = PhoneGrabSource(model: app)
        // A work without titles is held sentence by sentence; its background is not offered.
        let units = try await source.open(parent.id).units(at: nil, reach: nil).units
        XCTAssertEqual(units.count, 1); XCTAssertNil(units.first?.title)
        app.canvasFitChoiceHandler = { _ in .contain }
        let fitted = await app.drawEditedDDL(work: parent, source: try XCTUnwrap(parent.ddl), paperID: paper.id)
        XCTAssertTrue(fitted, app.errorText ?? app.status)
        let child = try XCTUnwrap(app.selectedWork)
        let refused = await code { _ = try await source.open(child.id).units(at: nil, reach: nil) }
        XCTAssertEqual(refused, "fitted")
        let old = SavedWork(id: "old", at: 1, input: "old", score: "{}", svg: "<svg/>", ddl: parent.ddl, lineageNodeID: "n-old")
        try await app.auxiliaryDatabase().save(old, node: LineageNode(id: "n-old", historyID: "old", at: 1))
        let unrecorded = await code { _ = try await source.open("old") }
        XCTAssertEqual(unrecorded, "saved_performance_context_unavailable")
        let calls = await transport.actions
        XCTAssertEqual(calls, 0)
    }
}
