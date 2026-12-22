import Foundation
import XCTest
@testable import InkuUI

@MainActor final class PipelineDiagnosticFixtureTests: XCTestCase {
    func testSavedPaperEdgeOmission() {
        let display = AppModel().display
        let saved = #"{"downstream_diagnostics":[{"reason":{"type":"geometry_extent_out_of_bounds"},"disposition":{"kind":"omitted","unit":{"kind":"source_instruction","instruction_index":0}}}]}"#
        for (language, text) in [("ja", "紙からはみ出した"), ("en", "extended beyond the paper")] {
            display.preferences.language = language
            let message = PipelineDiagnosticText.formatDocument(saved, display: display)
            XCTAssertTrue(message.contains(text), message)
            XCTAssertFalse(message.contains("geometry_extent_out_of_bounds"))
        }
    }

    func testSharedDiagnosticVocabulary() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let fixture = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("fixtures/pipeline-diagnostic-reasons.json"))) as? [String: Any])
        let reasons = try XCTUnwrap(fixture["reasons"] as? [String])
        let indices = try XCTUnwrap(fixture["index_keys"] as? [[String: String]])
        XCTAssertEqual(reasons.count, 50); XCTAssertEqual(indices.count, 7)
        XCTAssertTrue(reasons.contains("unsupported_ink_spread_for_technical_pen"))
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
