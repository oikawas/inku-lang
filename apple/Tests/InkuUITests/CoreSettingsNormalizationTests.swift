import InkuExport
import InkuHost
import Foundation
import XCTest
@testable import InkuUI

final class CoreSettingsNormalizationTests: XCTestCase {
    func testTemplatesRoundAndDiscardEmptyIDs() {
        let values: [ExportTemplate] = [.init(id: "low", pixelHeight: 63), .init(id: "high", pixelHeight: 12001),
                                        .init(id: "", pixelHeight: 500)]
        let result = ExportTemplate.normalized(values)
        XCTAssertEqual(result.map(\.id), ["low", "high"])
        XCTAssertEqual(result.map(\.pixelHeight), [64, 12000])
    }

    func testBatchEditorLineRulesPrecedeCoreHistoryNormalization() {
        let input = [" a\u{0085}b ", "a\u{2028}b", "a\u{2029}b", "a\r\nb"]
        XCTAssertEqual(BatchPromptHistory.normalized(input), ["a\nb"])
        XCTAssertEqual(BatchPromptHistory.normalizedRaw(.array([.string(" a\u{2028}b "), .integer(3), .string("a\nb")])), ["a\nb"])
    }

    func testSavedTemplatesUseCoreBeforeTypedDecoding() throws {
        let data = Data(#"{"exportTemplates":[{"id":"valid","name":"v","description":"","y_px":"12001"},false,{"id":"","name":"x","y_px":100}]}"#.utf8)
        let value = try DisplayPreferences.decodeInterfaceFile(data)
        XCTAssertEqual(value.savedPNGTemplates.map(\.id), ["valid"])
        XCTAssertEqual(value.savedPNGTemplates.map(\.pixelHeight), [12000])
    }

    func testDemoRoundKeepsOtherFields() throws {
        let result = try CoreDemoSettings.normalize(.object(["interval": .integer(-10), "duration": .integer(90000),
            "seedPhrase": .string("hello"), "saveWorks": .bool(true)]))
        XCTAssertEqual(result["interval_seconds"], .integer(1))
        XCTAssertEqual(result["timeout_seconds"], .integer(86400))
        XCTAssertEqual(result["seed_phrase"], .string("hello"))
        XCTAssertEqual(result["save_db"], .bool(true))
    }
}
