import Foundation
import InkuHost
import XCTest
@testable import InkuUI

/// I-761 (2026-12-07): the generation information's token detail as Web shows it
/// (`generation-info-tokens.test.ts`, same inputs and the same rows), and the setting that chooses it.
final class TokenStagePresentationTests: XCTestCase {
    private func usage(_ sends: Int, _ input: Int? = 10, _ output: Int? = 2, extra: [String: ExactJSON] = [:]) -> ExactJSON {
        var fields: [String: ExactJSON] = ["sends": .integer(sends), "unreported_sends": .integer(0),
            "input_tokens": input.map { .integer($0) } ?? .null, "output_tokens": output.map { .integer($0) } ?? .null,
            "cached_input_tokens": .null]
        fields.merge(extra) { $1 }
        return .object(fields)
    }

    func testTheStagesThatSentAreRowedInTheOrderAWorkCallsThem() {
        let rows = SavedGenerationInformation.tokenStageRows(.object(["stage2": usage(1), "laws": usage(1), "stage1": usage(2),
                                                                     "later": usage(1), "colors": usage(0)]))
        XCTAssertEqual(rows.map(\.stage), ["stage1", "laws", "stage2", "later"])
        XCTAssertEqual(SavedGenerationInformation.tokenStageRows(nil), [])
    }

    func testLegacyAndSplitStageOneRecordsGiveTheSameSingleRow() {
        let old = SavedGenerationInformation.tokenStageRows(.object(["stage1": usage(3, 30, 6)]))
        let split = SavedGenerationInformation.tokenStageRows(.object(["stage1": usage(1, 10, 2), "sketch": usage(1, 10, 2),
                                                                      "catalog": usage(1, 10, 2)]))
        XCTAssertEqual(split, old)
        XCTAssertEqual(SavedGenerationInformation.tokenStageRows(.object(["sketch": usage(1)])).map(\.stage), ["stage1"])
        let unreported = SavedGenerationInformation.tokenStageRows(.object(["stage1": usage(1, nil, nil), "catalog": usage(1, nil, 4)]))
        XCTAssertEqual(unreported.first?.inputTokens, nil)
        XCTAssertEqual(unreported.first?.outputTokens, 4)
    }

    func testThinkingLevelsAreKeptAndDeduplicatedAcrossASplitStage() {
        let rows = SavedGenerationInformation.tokenStageRows(.object([
            "stage1": usage(1, extra: ["thinking_sent": .array([.string("default:adaptive")])]),
            "sketch": usage(1, extra: ["thinking_sent": .array([.string("default:adaptive"), .string("output_config.effort=low")])]),
            "catalog": usage(1)]))
        XCTAssertEqual(rows[0].thinkingSent, ["default:adaptive", "output_config.effort=low"])
        XCTAssertNil(SavedGenerationInformation.tokenStageRows(.object(["stage1": usage(1), "sketch": usage(1)]))[0].thinkingSent)
        XCTAssertEqual(SavedGenerationInformation.tokenStageRows(.object(["stage2": usage(1, extra: [
            "thinking_sent": .array([.string("enable_thinking=false")])])]))[0].thinkingSent, ["enable_thinking=false"])
    }

    func testEveryStageIsNamedFromWebCopyAndCountsAreGroupedAsWebGroupsThem() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<3 { root.deleteLastPathComponent() }
        let reference = try JSONDecoder().decode(ProductReference.self, from: Data(contentsOf: root.appendingPathComponent(
            "Sources/InkuUI/Resources/ui-reference.json")))
        for language in ["ja", "en"] {
            let copy = try XCTUnwrap(reference.copy[language])
            for stage in SavedGenerationInformation.tokenStages {
                let label = try XCTUnwrap(SavedGenerationInformation.tokenStageLabels[stage])
                XCTAssertNotNil(copy.texts[label.key], "\(language) \(stage)")
                if language == "ja" { XCTAssertEqual(copy.texts[label.key], label.fallback) }
            }
            XCTAssertNotNil(copy.texts["provenanceThinkingSent"])
            let template = try XCTUnwrap(copy.dynamicTexts?["provenanceTokenSends"])
            let english = language == "en"
            func sends(_ count: Int, _ unreported: Int) -> String {
                SavedGenerationInformation.tokenSends(count, unreported: unreported, english: english, template: template)
            }
            // ja.ts / en.ts `provenanceTokenSends` for the same counts.
            XCTAssertEqual(sends(3, 0), english ? "3 sends" : "送信 3 回")
            XCTAssertEqual(sends(1, 0), english ? "1 send" : "送信 1 回")
            XCTAssertEqual(sends(3, 1), english ? "3 sends, 1 without a count" : "送信 3 回、うち 1 回は数の報告なし")
        }
        XCTAssertEqual(SavedGenerationInformation.tokenCount(1_234_567), "1,234,567")
        XCTAssertEqual(SavedGenerationInformation.tokenCount(nil), "-")
    }

    func testAnOlderSettingsFileReadsTheTotalOnly() throws {
        XCTAssertFalse(DisplayPreferences().generationInfoTokenDetail)
        XCTAssertFalse(try DisplayPreferences.decodeInterfaceFile(Data(#"{"keepGenerationInfo":false}"#.utf8)).generationInfoTokenDetail)
        let chosen = try DisplayPreferences.decodeInterfaceFile(Data(#"{"generationInfoTokenDetail":true}"#.utf8))
        XCTAssertTrue(chosen.generationInfoTokenDetail)
        XCTAssertTrue(try DisplayPreferences.decodeInterfaceFile(JSONEncoder().encode(chosen.forPersistence())).generationInfoTokenDetail)
    }
}
