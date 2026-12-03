import Foundation
import XCTest
@testable import InkuHost

final class AuxiliarySystemPromptFixtureTests: XCTestCase {
    func testDemoAndAdvicePromptsMatchSharedFixtureVerbatim() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let data = try Data(contentsOf: root.appendingPathComponent("fixtures/auxiliary-system-prompts.json"))
        let fixture = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: [String: String]])
        for language in ["en", "ja"] {
            XCTAssertEqual(AuxiliaryProvider.demoSystem(language), fixture["demo"]?[language], "demo \(language)")
            XCTAssertEqual(AuxiliaryProvider.adviceSystem(language), fixture["advice"]?[language], "advice \(language)")
        }
    }
}
