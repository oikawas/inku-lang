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

    /// The table is kept between reads, and a changed settings value or routing fact must still change what is offered.
    func testPickerTableFollowsSettingsAndFacts() {
        func provider(_ id: String) -> ProviderSettings {
            ProviderSettings(id: id, baseURL: URL(string: "https://example.test/v1")!, requiresAPIKey: true,
                             models: [ProviderModelSettings(id: "m-\(id)")])
        }
        let table = PickerTable()
        let facts = ProviderRoutingFacts(keys: ["a": true, "b": true])
        let one = HostSettings(providers: [provider("a")])
        table.refresh(settings: one, facts: facts, purpose: "llm")
        table.refresh(settings: one, facts: facts, purpose: "llm")
        XCTAssertEqual(table.builds, 1)
        XCTAssertEqual(table.groups.map(\.id), ["a"])
        let two = HostSettings(providers: [provider("a"), provider("b")])
        table.refresh(settings: two, facts: facts, purpose: "llm")
        XCTAssertEqual(table.builds, 2)
        XCTAssertEqual(Set(table.groups.map(\.id)), ["a", "b"])
        XCTAssertEqual(table.sorted["b"]?.map(\.id), ["m-b"])
        table.refresh(settings: two, facts: ProviderRoutingFacts(keys: ["a": true, "b": false]), purpose: "llm")
        XCTAssertEqual(table.builds, 3)
    }
}
