import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class PhoneSettingsTests: XCTestCase {
    private func makeRoot() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("phone-settings-\(UUID())")
    }

    func testThePhoneListsItsOwnPagesAndCommands() {
        XCTAssertEqual(Array(SettingsSection.phone.prefix(7)), [.display, .drawDefaults, .examples, .models, .personalPlan, .export, .database])
        XCTAssertEqual(DrawDefaultsSettingsView.tabs(phone: true), ["describe", "image"])
        XCTAssertEqual(DrawDefaultsSettingsView.tabs(phone: false), ["describe", "image", "batch_text", "batch_image"])
        XCTAssertEqual(InkuCommandAction.phone, [.settings, .library, .drawingLogs])
    }

    /// A device that saved "by type" keeps it: the first start of the new screens writes nothing over it.
    func testASavedWayOfDrawingSurvives() async throws {
        let root = makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        var saved = app.drawDefaults
        saved["describe"]?.route = "stages"
        try app.saveDrawDefaults(saved)
        app.initializePhoneDrawDefaults()
        XCTAssertEqual(app.drawDefaults["describe"]?.route, "stages")
        XCTAssertEqual(app.display.preferences.drawDefaults?["describe"]?.route, "stages")
    }

    func testTheTrashIsRestoredOrEmptiedWholeAndStaysOutOfTheExport() async throws {
        let root = makeRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let database = try app.auxiliaryDatabase()
        for index in 1...3 {
            let id = "work-\(index)", node = "node-\(index)"
            try await database.save(SavedWork(id: id, at: Int64(index), input: "moon", score: "{}", svg: "<svg/>", lineageNodeID: node),
                                    node: LineageNode(id: node, historyID: id, at: Int64(index), rootNodeID: node))
        }
        await app.library.trash(ids: ["work-1", "work-3"])
        var exported = try await database.exportableWorkIDs()
        XCTAssertEqual(exported, ["work-2"])
        await app.library.restoreAllTrashed()
        exported = try await database.exportableWorkIDs()
        XCTAssertEqual(exported, ["work-1", "work-2", "work-3"])
        await app.library.trash(ids: ["work-1"])
        await app.library.emptyTrash()
        let gone = try await database.work(id: "work-1")
        XCTAssertNil(gone)
        exported = try await database.exportableWorkIDs()
        XCTAssertEqual(exported, ["work-2", "work-3"])
    }
}
