import Foundation
import InkuHost
import XCTest
@testable import InkuUI

@MainActor final class SettingsCredentialReloadTests: XCTestCase {
    /// A save must not blank or re-ask the keys already known, yet a service added later, or a page entered again,
    /// must show the Keychain's current answer.
    func testReloadKeepsKnownKeysAndAsksForNewOnes() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-credential-reload-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await app.initialize()
        func provider(_ id: String) -> ProviderSettings {
            ProviderSettings(id: id, baseURL: URL(string: "https://example.test/v1")!, requiresAPIKey: true, models: [])
        }
        var host = await app.hostSettings()
        host.providers = [provider("alpha")]
        try await app.updateHostSettings(host)
        let store = CountingCredentials(configured: ["alpha": true, "beta": true])
        let settings = SettingsModel(credentials: store)
        await settings.load(model: app)
        XCTAssertEqual(settings.credentialStates["alpha"], true)
        let first = await store.asked
        // A save changes the settings: the known state stays, nothing is asked again.
        await settings.load(model: app)
        let afterSave = await store.asked
        XCTAssertEqual(afterSave, first)
        XCTAssertEqual(settings.credentialStates["alpha"], true)
        // A service added later is asked about, the known one is not.
        host.providers = [provider("alpha"), provider("beta")]
        try await app.updateHostSettings(host)
        await settings.load(model: app)
        let afterAdd = await store.asked
        XCTAssertEqual(Array(afterAdd.dropFirst(first.count)).map { $0 }, ["beta"])
        XCTAssertEqual(settings.credentialStates["beta"], true)
        // Entering the page again asks about every service.
        settings.markCredentialsStale()
        await settings.load(model: app)
        let afterEntry = await store.asked
        XCTAssertEqual(afterEntry.count, afterAdd.count + 2)
    }
}

private actor CountingCredentials: ProviderCredentialStore {
    let configured: [String: Bool]
    private(set) var asked: [String] = []
    init(configured: [String: Bool]) { self.configured = configured }
    func key(for credentialID: String) async throws -> String? { nil }
    func isConfigured(for credentialID: String) async throws -> Bool { asked.append(credentialID); return configured[credentialID] ?? false }
    func setKey(_ key: String?, for credentialID: String) async throws {}
}
