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

    /// Failure: a deleted service leaves its key behind, a key another service reads goes with it, or a key that could
    /// not be deleted loses the service it can be deleted from.
    func testADeletedServiceTakesItsOwnKey() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-service-key-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await app.initialize()
        func provider(_ id: String, key: String) -> ProviderSettings {
            ProviderSettings(id: id, baseURL: URL(string: "https://example.test/v1")!, requiresAPIKey: true, credentialID: key, models: [])
        }
        var host = await app.hostSettings()
        host.providers = [provider("alpha", key: "alpha"), provider("beta", key: "shared"), provider("gamma", key: "shared"), provider("delta", key: "delta")]
        try await app.updateHostSettings(host)
        let store = CountingCredentials(configured: ["alpha": true, "shared": true], refuses: ["alpha"])
        let settings = SettingsModel(credentials: store)
        await settings.load(model: app)

        do { try await settings.deleteProvider(providerID: "alpha", model: app); XCTFail("deleted") } catch {}
        var ids = await app.hostSettings().providers.map(\.id)
        XCTAssertTrue(ids.contains("alpha"))
        await store.allow()
        for (id, gone) in [("alpha", ["alpha"]), ("beta", ["alpha"]), ("gamma", ["alpha", "shared"]), ("delta", ["alpha", "shared"])] {
            try await settings.deleteProvider(providerID: id, model: app)
            let deleted = await store.deleted
            XCTAssertEqual(deleted, gone, id)
            ids = await app.hostSettings().providers.map(\.id)
            XCTAssertFalse(ids.contains(id))
            XCTAssertNil(settings.credentialStates[id])
        }
    }
}

private actor CountingCredentials: ProviderCredentialStore {
    private var configured: [String: Bool], refuses: Set<String>
    private(set) var asked: [String] = [], deleted: [String] = []
    init(configured: [String: Bool], refuses: Set<String> = []) { self.configured = configured; self.refuses = refuses }
    func allow() { refuses = [] }
    func key(for credentialID: String) async throws -> String? { nil }
    func isConfigured(for credentialID: String) async throws -> Bool { asked.append(credentialID); return configured[credentialID] ?? false }
    func setKey(_ key: String?, for credentialID: String) async throws {
        guard !refuses.contains(credentialID) else { throw HostError("credentials_write_failed") }
        configured[credentialID] = key != nil
        if key == nil { deleted.append(credentialID) }
    }
}
