#if os(macOS)
import AppKit
#endif
import SwiftUI
import XCTest
@testable import InkuUI

@MainActor final class SettingsSaveTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")
    private var file: URL { root.appendingPathComponent("interface.json") }

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("settings-save-\(UUID())")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    }
    override func tearDown() async throws {
        try? lock(false)
        try? FileManager.default.removeItem(at: root)
    }
    private func lock(_ locked: Bool) throws {
        try FileManager.default.setAttributes([.posixPermissions: locked ? 0o500 : 0o700], ofItemAtPath: root.path)
    }
    private func wait(_ what: String, until condition: () -> Bool) async throws {
        for _ in 0..<300 where !condition() { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertTrue(condition(), what)
    }
    private func saved() throws -> DisplayPreferences { try .decodeInterfaceFile(Data(contentsOf: file)) }

    // MARK: - A save that fails

    func testEveryFailedSaveIsReportedAndGoesBackWithoutSavingAgain() async throws {
        let display = DisplaySettings()
        display.connect(directory: root)
        display.preferences.batchRetries = 2
        try await wait("saved") { (try? saved().batchRetries) == 2 }
        // The write is on disk a moment before the main actor hears of it.
        try await Task.sleep(for: .milliseconds(50))
        try lock(true)
        for (attempt, number) in [3, 4].enumerated() {
            display.preferences.batchRetries = number
            try await wait("failure \(attempt + 1)") { display.saveFailures == attempt + 1 }
            XCTAssertNotNil(display.saveError)
            XCTAssertTrue(display.returnToSavedPreferences())
            XCTAssertEqual(display.preferences.batchRetries, 2)
            XCTAssertNil(display.saveError)
            // Going back writes nothing, so nothing fails in turn, although the folder still refuses writes.
            try await Task.sleep(for: .milliseconds(150))
            XCTAssertEqual(display.saveFailures, attempt + 1)
            XCTAssertFalse(display.returnToSavedPreferences())
        }
        try lock(false)
        display.preferences.batchRetries = 5
        try await wait("saved again") { (try? saved().batchRetries) == 5 }
        XCTAssertEqual(display.saveFailures, 2)
    }

    func testSaveAgainStillSavesAChoiceThatWasKept() async throws {
        let display = DisplaySettings()
        display.connect(directory: root)
        try lock(true)
        display.preferences.batchRetries = 3
        try await wait("failure") { display.saveFailures == 1 }
        XCTAssertEqual(display.preferences.batchRetries, 3)
        try lock(false)
        display.retrySave()
        try await wait("saved") { (try? saved().batchRetries) == 3 }
        try await wait("no reason left") { display.saveError == nil }
    }

    func testFailedDrawingDefaultsStayAsChosen() async throws {
        let display = DisplaySettings()
        display.connect(directory: root)
        try lock(true)
        display.saveDrawDefaults(["describe": .empty])
        try await wait("failure") { display.saveFailures == 1 }
        XCTAssertFalse(display.returnToSavedPreferences())
        XCTAssertNotNil(display.preferences.drawDefaults)
        XCTAssertTrue(display.drawDefaultsSaveFailed)
    }

    // MARK: - The automatic backup

    func testOneEditEndsTheHourlyCycleAndARefusedOneDoesNot() throws {
        var preferences = DisplayPreferences()
        preferences.backupScheduleMode = "legacyHours"
        preferences.backupIntervalHours = 27
        XCTAssertThrowsError(try preferences.editBackupSchedule { $0.hour = 24 })
        XCTAssertTrue(preferences.usesLegacyBackupInterval)
        try preferences.editBackupSchedule { $0.intervalDays = 3 }
        XCTAssertFalse(preferences.usesLegacyBackupInterval)
        XCTAssertEqual(preferences.backupSchedule.intervalDays, 3)
        XCTAssertEqual(preferences.backupSchedule.hour, BackupSchedule().hour)
    }

    /// The number field's own path: neither Return on an unchanged number nor leaving the field saves.
    func testANumberFieldLeftAsItWasSavesNothing() async {
        let entry = InkuNumberEntry(value: 7, rule: InkuNumberRule(range: 1...365))
        var saves: [Int?] = []
        await entry.leave { saves.append($0) }
        await entry.commit { saves.append($0) }
        XCTAssertEqual(saves, [])
        entry.type("400")
        await entry.commit { saves.append($0) }
        XCTAssertEqual(saves, [])
        XCTAssertEqual(entry.text, "400")
        XCTAssertEqual(entry.reason, .problem(.outOfRange))
        await entry.step(by: -1) { saves.append($0) }
        XCTAssertEqual(saves, [365])
    }

    #if os(macOS)
    func testOpeningAndClosingTheDatabasePageKeepsTheHourlyCycle() async throws {
        for phone in [false, true] {
            let folder = root.appendingPathComponent(phone ? "phone" : "wide")
            let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
            await app.initialize()
            app.display.preferences.backupScheduleMode = "legacyHours"
            app.display.preferences.backupIntervalHours = 27
            let before = app.display.preferences
            let view = SettingsView(model: app, automation: AutomationModel(), maintenance: LocalMaintenance(),
                                    section: .constant(.database), phoneLayout: phone,
                                    phonePage: .constant(phone ? .database : nil))
                .environment(\.inkuPhoneLayout, phone).environment(InkuFileDialogs())
            let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 2400), styleMask: [.titled], backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = NSHostingView(rootView: view)
            window.layoutIfNeeded()
            try await Task.sleep(for: .milliseconds(400))
            // The page is really there: the Mac's has one field more for each number of the schedule.
            let fields = Self.fields(in: try XCTUnwrap(window.contentView)).map(\.stringValue)
            if !phone { XCTAssertTrue(["7", "4", "3", "0"].allSatisfy(fields.contains), "\(fields)") }
            window.contentView = nil
            window.close()
            try await Task.sleep(for: .milliseconds(200))
            XCTAssertEqual(app.display.preferences, before, phone ? "phone" : "wide")
            XCTAssertTrue(app.display.preferences.usesLegacyBackupInterval)
        }
    }

    private static func fields(in view: NSView) -> [NSTextField] {
        (view as? NSTextField).map { $0.isEditable ? [$0] : [] } ?? view.subviews.flatMap { fields(in: $0) }
    }
    #endif

    // MARK: - Seconds

    func testSecondsAreTakenInTenthsAndRefusedOutOfRange() {
        XCTAssertEqual(ExportSeconds.parse(" 1.5 "), 1.5)
        XCTAssertNil(ExportSeconds.parse("0"))
        XCTAssertNil(ExportSeconds.parse("31"))
        XCTAssertNil(ExportSeconds.parse("nan"))
        XCTAssertNil(ExportSeconds.parse("一"))
        XCTAssertEqual(ExportSeconds.stepped(0.3, by: 1), 0.4)
        XCTAssertEqual(ExportSeconds.stepped(0.1, by: -1), 0.1)
        XCTAssertEqual(ExportSeconds.text(ExportSeconds.stepped(0.2, by: 1)), "0.3")
    }
}
