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

    /// Web `isAutoPngDescription` / `pngTemplateDescription` / `patchExportTemplate`: empty or "PNG / (Y軸|Y-axis) <n>px"
    /// naming the template's own height is automatic and shown in the display language; anything else is kept.
    @MainActor func testAutomaticPNGDescriptionFollowsTheDisplayLanguage() {
        XCTAssertTrue(ExportTemplate.isAutoPNGDescription("", pixelHeight: 1080))
        XCTAssertTrue(ExportTemplate.isAutoPNGDescription("  ", pixelHeight: 1080))
        XCTAssertTrue(ExportTemplate.isAutoPNGDescription("PNG / Y軸 1080px", pixelHeight: 1080))
        XCTAssertTrue(ExportTemplate.isAutoPNGDescription("PNG / Y-axis 2160px", pixelHeight: 2160))
        XCTAssertFalse(ExportTemplate.isAutoPNGDescription("PNG / Y軸 1080px", pixelHeight: 2160))
        XCTAssertFalse(ExportTemplate.isAutoPNGDescription("小さいPNG", pixelHeight: 1080))
        XCTAssertFalse(ExportTemplate.isAutoPNGDescription("PNG / Y軸 1080px 印刷用", pixelHeight: 1080))

        let display = DisplaySettings()
        display.preferences.language = "en"
        let shared = ExportTemplate.defaults[0]
        XCTAssertEqual(shared.description, "PNG / Y軸 1080px")
        XCTAssertEqual(display.pngTemplateDescription(shared), "PNG / Y-axis 1080px")
        XCTAssertEqual(display.pngTemplateDescription(.init(id: "new", description: "", pixelHeight: 3000)), "PNG / Y-axis 3000px")
        XCTAssertEqual(display.pngTemplateDescription(.init(id: "old", description: "PNG / Y軸 1080px", pixelHeight: 2160)), "PNG / Y軸 1080px")
        XCTAssertEqual(display.pngTemplateDescription(.init(id: "own", description: "小さいPNG", pixelHeight: 67)), "小さいPNG")
        display.preferences.language = "ja"
        XCTAssertEqual(display.pngTemplateDescription(shared), "PNG / Y軸 1080px")

        var taller = shared; taller.pixelHeight = 1200
        XCTAssertEqual(shared.edited(to: taller).description, "")
        var written = taller; written.description = "大きめ"
        XCTAssertEqual(shared.edited(to: written).description, "大きめ")
        var renamed = shared; renamed.name = "HD"
        XCTAssertEqual(shared.edited(to: renamed).description, "PNG / Y軸 1080px")
    }

    func testCoreBatchHistoryNormalizesEditorLineBreaks() {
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
