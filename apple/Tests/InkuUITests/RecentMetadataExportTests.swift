import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class RecentMetadataExportTests: XCTestCase {
    func testGeneratedWorkIsShownWithFullSVGWhenRecentListIsLightweight() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-recent-generation-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        // Drawing needs a selected provider; a local one that is never contacted (a DDL draw sends nothing).
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                       models: [ProviderModelSettings(id: "model", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        try? await app.selectSharedDrawingModel("fixture:model")
        app.inputMode = "ddl"
        app.ddlText = "place one green square at horizontal 0.5, vertical 0.5."
        app.seedText = "42"
        await app.generate()
        XCTAssertNil(app.errorText)
        XCTAssertEqual(app.works.count, 1)
        XCTAssertEqual(app.works.first?.svg, "")
        XCTAssertFalse(try XCTUnwrap(app.selectedWork?.svg).isEmpty)
    }

    func testMetadataListLoadsFullSVGForExport() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-recent-export-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let database = try app.auxiliaryDatabase()
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg"><rect width="2" height="3"/></svg>"#
        let work = SavedWork(id: "example", at: 1, input: "example", score: #"{"instructions":[]}"#, svg: svg,
                             renderHash: "hash", lineageNodeID: "node")
        try await database.save(work, node: LineageNode(id: "node", historyID: work.id, at: 1, renderHash: "hash"))
        await app.refreshWorks()
        let metadata = try XCTUnwrap(app.works.first)
        XCTAssertEqual(metadata.svg, "")
        XCTAssertEqual(metadata.score, "{}")
        let sources = try await app.prepareExportSources(works: [metadata])
        XCTAssertEqual(sources.first?.work.svg, svg)
        XCTAssertEqual(sources.first?.work.score, work.score)
        try await database.setTrashed(ids: [work.id], trashed: true)
        do {
            _ = try await app.prepareExportSources(works: [metadata])
            XCTFail("a work moved to the trash was exported from a stale selection")
        } catch { }
    }

    func testLibrarySelectionOpensWithoutSVGAndExportsFullSVG() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-selection-export-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let database = try app.auxiliaryDatabase()
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg"><rect width="2" height="3"/></svg>"#
        let work = SavedWork(id: "example", at: 1, input: "example", score: #"{"instructions":[]}"#, svg: svg,
                             renderHash: "hash", lineageNodeID: "node")
        try await database.save(work, node: LineageNode(id: "node", historyID: work.id, at: 1, renderHash: "hash"))
        app.library.selectedIDs = [work.id]
        let selected = try await app.library.selectedWorks()
        XCTAssertEqual(selected.first?.svg, "")
        let sources = try await app.prepareExportSources(works: selected)
        XCTAssertEqual(sources.first?.work.svg, svg)
        XCTAssertEqual(sources.first?.work.score, work.score)
    }
}
