import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class DeveloperModeTests: XCTestCase {
    func testEffectiveModeIsEnvironmentOrPreference() {
        for value in ["1", "TRUE", " yes ", "On"] {
            XCTAssertTrue(ProviderObservationPolicy.effectiveDeveloperMode(environment: value, stored: false))
        }
        for value: String? in [nil, "", "0", "false", "other"] {
            XCTAssertFalse(ProviderObservationPolicy.effectiveDeveloperMode(environment: value, stored: false))
            XCTAssertTrue(ProviderObservationPolicy.effectiveDeveloperMode(environment: value, stored: true))
        }
    }

    func testSettingPersistsAndOpensHostGate() async throws {
        guard !ProviderObservationPolicy.environmentEnabled else { throw XCTSkip("Requires environment mode off") }
        let defaults = UserDefaults.standard
        let key = ProviderObservationPolicy.developerModeKey
        let previous = defaults.object(forKey: key)
        defer {
            if let previous { defaults.set(previous, forKey: key) } else { defaults.removeObject(forKey: key) }
        }
        defaults.set(false, forKey: key)
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = AppModel(databaseURL: folder.appendingPathComponent("app.sqlite"))
        let host = PipelineHost(database: try InkuDatabase(url: folder.appendingPathComponent("host.sqlite")))
        XCTAssertFalse(app.developerModeEnabled)
        do {
            _ = try await host.providerObservations(executionID: "missing")
            XCTFail("The host gate must be closed")
        } catch {
            XCTAssertEqual(error as? HostError, HostError("developer_provider_observations_not_available"))
        }
        app.developerModeSetting = true
        XCTAssertTrue(app.developerModeEnabled)
        XCTAssertTrue(defaults.bool(forKey: key))
        XCTAssertTrue(AppModel(databaseURL: folder.appendingPathComponent("other.sqlite")).developerModeEnabled)
        do {
            _ = try await host.providerObservations(executionID: "missing")
            XCTFail("The execution does not exist")
        } catch {
            XCTAssertEqual(error as? HostError, HostError("execution_not_found"))
        }
        app.developerModeSetting = false
        XCTAssertFalse(app.developerModeEnabled)
        XCTAssertFalse(ProviderObservationPolicy.developerModeEnabled)
    }
}
