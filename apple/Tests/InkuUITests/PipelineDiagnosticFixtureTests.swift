import Foundation
import XCTest
@testable import InkuUI

@MainActor final class PipelineDiagnosticFixtureTests: XCTestCase {
    func testSharedDiagnosticVocabulary() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let fixture = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("fixtures/pipeline-diagnostic-reasons.json"))) as? [String: Any])
        let reasons = try XCTUnwrap(fixture["reasons"] as? [String])
        let indices = try XCTUnwrap(fixture["index_keys"] as? [[String: String]])
        XCTAssertEqual(reasons.count, 49); XCTAssertEqual(indices.count, 7)
        XCTAssertEqual(Dictionary(uniqueKeysWithValues: PipelineDiagnosticText.indices), Dictionary(uniqueKeysWithValues: indices.compactMap { row in
            guard let field = row["field"], let label = row["label"] else { return nil }; return (field, label)
        }))
        let bytes = try Data(contentsOf: root.appendingPathComponent("apple/Sources/InkuUI/Resources/ui-reference.json"))
        let reference = try JSONDecoder().decode(ProductReference.self, from: bytes)
        for language in ["ja", "en"] {
            let copy = try XCTUnwrap(reference.copy[language])
            for reason in reasons + ["invalid_exact_decimal", "invalid_numeric_position", "unsupported_numeric_position"] {
                XCTAssertFalse(copy.texts["diagnosticReason." + reason, default: ""].isEmpty, "\(language): \(reason)")
            }
        }
    }
}
