import XCTest
import InkuHost
import InkuPersistence
@testable import InkuUI

@MainActor final class BatchResumeTests: XCTestCase {
    func testResumeReconcilesSavedAndUnsavedInterruptedRows() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-batch-resume-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let transport = ResumeProvider()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                       models: [ProviderModelSettings(id: "model")])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:model", stage2Model: "fixture:model")))
        app.activeDrawTab = "batch_text"
        try? await app.selectSharedDrawingModel("fixture:model")
        app.selectDrawRoute("stages")
        app.sketchMode = "off"
        let original = AutomationModel()
        await original.connect(app: app)
        original.batchSketchMode = "off"
        original.batchText = "a red circle\na blue square"
        await original.startBatch(app: app)
        XCTAssertEqual(original.rows.map(\.state), [.succeeded, .succeeded])
        let savedID = try XCTUnwrap(original.rows.first?.workID)
        let savedExecution = try XCTUnwrap(original.rows.first?.executionID)
        let before = await transport.draws

        let journalURL = root.appendingPathComponent("batch-journal.json")
        let journal = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: journalURL)) as? [String: Any])
        let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]
        let originalRequests = try original.rows.map { try encoder.encode($0.request) }
        let directory = root.appendingPathComponent("batch-journal-v2-" + (try XCTUnwrap(journal["id"] as? String)))
        let interruptedID = UUID().uuidString
        for index in 0..<2 {
            let rowURL = directory.appendingPathComponent("row-\(index).json")
            var row = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: rowURL)) as? [String: Any])
            row["state"] = "uncertain"; row.removeValue(forKey: "workID")
            if index == 1 { row["executionID"] = interruptedID }
            try JSONSerialization.data(withJSONObject: row).write(to: rowURL, options: .atomic)
        }

        let resumed = AutomationModel()
        await resumed.connect(app: app)
        XCTAssertEqual(resumed.uncertainCount, 2)
        await resumed.resumeBatch(app: app)
        XCTAssertEqual(resumed.rows.map(\.state), [.succeeded, .succeeded])
        XCTAssertEqual(try resumed.rows.map { try encoder.encode($0.request) }, originalRequests)
        XCTAssertEqual(resumed.rows[0].workID, savedID)
        XCTAssertEqual(resumed.rows[0].executionID, savedExecution)
        XCTAssertNotNil(resumed.rows[1].workID)
        XCTAssertNotEqual(resumed.rows[1].executionID, interruptedID)
        let after = await transport.draws
        XCTAssertEqual(after, before + 1)
        let database = try InkuDatabase(url: root.appendingPathComponent("works.sqlite"))
        let saved = try await database.work(id: savedID)
        XCTAssertNotNil(saved)
        await resumed.newBatch(app: app)
        XCTAssertTrue(resumed.rows.isEmpty)
        XCTAssertTrue(resumed.batchText.isEmpty)
        XCTAssertNil(app.displayedWork)
        XCTAssertNil(app.selectedWorkID)
        XCTAssertTrue(app.currentSVG.isEmpty)
        let afterNew = AutomationModel()
        await afterNew.connect(app: app)
        XCTAssertFalse(afterNew.canResume)
        let preserved = try await database.work(id: savedID)
        XCTAssertNotNil(preserved)
    }

    func testLegacyJournalIsSetAsideWithoutError() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-batch-v1-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let original = root.appendingPathComponent("batch-journal.json")
        let data = Data(#"{"rows":[],"retries":0}"#.utf8)
        try data.write(to: original)
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: ResumeProvider())
        await app.initialize()
        let model = AutomationModel()
        await model.connect(app: app)
        XCTAssertFalse(FileManager.default.fileExists(atPath: original.path))
        let moved = try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)
            .filter { $0.lastPathComponent.hasPrefix("batch-journal.v1-") }
        XCTAssertEqual(moved.count, 1)
        XCTAssertEqual(try Data(contentsOf: XCTUnwrap(moved.first)), data)
        XCTAssertTrue(model.rows.isEmpty)
        XCTAssertFalse(model.canResume)
        XCTAssertTrue(model.errorText?.isEmpty ?? true)
    }
}

private actor ResumeProvider: ProviderTransport {
    private(set) var draws = 0
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        guard value["tag"].string == "generate_normalized_ddl" else {
            return ExactJSON.object(["tag": .string("provider_failed"), "identity": value["identity"],
                                     "failure": .string("provider_rejected"), "elapsed_ms": .string("1")]).data
        }
        draws += 1
        return ExactJSON.object(["tag": .string("normalized_ddl_generated"), "identity": value["identity"],
            "response": .string(#"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#), "elapsed_ms": .string("1")]).data
    }
}
