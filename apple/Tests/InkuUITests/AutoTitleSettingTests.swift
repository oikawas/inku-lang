import Foundation
import InkuHost
import XCTest
@testable import InkuUI

/// Web `work-title.test.ts`: the setting rides on the request of a new, saved description and on nothing else. No
/// provider is called; the request is only built.
@MainActor final class AutoTitleSettingTests: XCTestCase {
    private func model() async throws -> (AppModel, URL) {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-auto-title-" + UUID().uuidString)
        let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "http://localhost:1")!, requiresAPIKey: false, models: [.init(id: "model")])
        try await app.updateHostSettings(HostSettings(providers: [provider], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        try? await app.selectSharedDrawingModel("fixture:model")
        return (app, folder)
    }

    func testTheSettingIsOffByDefaultAndTheRequestCarriesItEitherWay() async throws {
        let (app, folder) = try await model()
        defer { try? FileManager.default.removeItem(at: folder) }
        XCTAssertFalse(app.display.preferences.autoTitle)
        var request = try app.requestForCurrentInput(inputMode: "description", source: "", description: "a red circle")
        XCTAssertEqual(request.autoTitle, false)
        XCTAssertFalse(request.asksForAutoTitle)
        app.display.preferences.autoTitle = true
        request = try app.requestForCurrentInput(inputMode: "description", source: "", description: "a red circle")
        XCTAssertEqual(request.autoTitle, true)
        XCTAssertTrue(request.asksForAutoTitle)
    }

    func testOnlyANewSavedDescriptionAsksTheCoreForATitle() async throws {
        let (app, folder) = try await model()
        defer { try? FileManager.default.removeItem(at: folder) }
        app.display.preferences.autoTitle = true
        var request = try app.requestForCurrentInput(inputMode: "description", source: "", description: "a red circle")
        request.saveHistory = false
        XCTAssertFalse(request.asksForAutoTitle, "a preview that is not kept is not named")
        request.saveHistory = true
        request.parentWorkID = "parent"
        XCTAssertFalse(request.asksForAutoTitle, "a refinement takes its parent's title instead")
        let ddl = try app.requestForCurrentInput(inputMode: "ddl", source: "place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertNotEqual(ddl.autoTitle, true, "a direct DDL has no description to name it from")
        XCTAssertFalse(ddl.asksForAutoTitle)
    }

    func testTheBatchRequestsCarryTheSetting() async throws {
        let (app, folder) = try await model()
        defer { try? FileManager.default.removeItem(at: folder) }
        app.activeDrawTab = "batch_text"; try? await app.selectSharedDrawingModel("fixture:model")
        for enabled in [false, true] {
            app.display.preferences.autoTitle = enabled
            let rows = try await app.makeBatchRows([(1, "a red circle")], sketchMode: "off", batchRunID: "fixture")
            XCTAssertEqual(rows.first?.request.autoTitle, enabled)
        }
    }

    func testTheSettingSurvivesTheMissingKeyOfAnOlderPreferenceFile() throws {
        let old = Data(#"{"language":"en"}"#.utf8)
        let decoded = try TolerantPreferences.decode(DisplayPreferences.self, from: old, defaults: DisplayPreferences())
        XCTAssertFalse(decoded.autoTitle)
        let saved = Data(#"{"autoTitle":true}"#.utf8)
        XCTAssertTrue(try TolerantPreferences.decode(DisplayPreferences.self, from: saved, defaults: DisplayPreferences()).autoTitle)
    }
}
