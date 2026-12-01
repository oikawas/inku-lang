import Foundation
import InkuHost
import XCTest
@testable import InkuUI

@MainActor final class BatchModelPickerReadinessTests: XCTestCase {
    func testMissingKeyDisablesModelCardAndShowsReason() {
        let entry = ProviderModelSettings(id: "example")
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "https://example.test/v1")!,
                                        requiresAPIKey: true, models: [entry])
        let settings = HostSettings(providers: [provider])
        let display = DisplaySettings()
        let missing = BatchModelPickerView.cardReadiness(entry: entry, provider: provider, purpose: "llm", settings: settings,
            facts: .init(keys: ["fixture": false]), display: display)
        XCTAssertFalse(missing.available)
        XCTAssertEqual(missing.reason, "APIキー未設定")
        let configured = BatchModelPickerView.cardReadiness(entry: entry, provider: provider, purpose: "llm", settings: settings,
            facts: .init(keys: ["fixture": true]), display: display)
        XCTAssertTrue(configured.available)
        XCTAssertNil(configured.reason)
    }
}
