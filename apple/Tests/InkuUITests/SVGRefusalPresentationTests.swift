import XCTest
import InkuHost
@testable import InkuUI

@MainActor final class SVGRefusalPresentationTests: XCTestCase {
    func testNewAndLegacyRefusalUseSameMacAndPhoneText() {
        let projection: ExactJSON = .object(["svg_refusal": .object([
            "reason": .string("svg_output_too_large"), "limit_bytes": .integer(12 * 1_024 * 1_024), "measured": .string("final")
        ])])
        let legacy: ExactJSON = .object(["reason": .string("svg_too_large"), "svg_limit_mib": .integer(12)])
        let modernLimit = DrawingFailureMessage.svgRefusalLimit(projection: projection, failure: nil)
        let oldLimit = DrawingFailureMessage.svgRefusalLimit(projection: nil, failure: legacy)
        XCTAssertEqual(modernLimit, 12)
        XCTAssertEqual(modernLimit, oldLimit)
        XCTAssertTrue(DrawingFailureMessage.isSVGRefusal("svg_output_too_large"))
        XCTAssertTrue(DrawingFailureMessage.isSVGRefusal("svg_too_large"))
        let app = AppModel()
        for language in ["ja", "en"] {
            let text = DrawingFailureMessage.svgLimitText(modernLimit!, language: language)
            XCTAssertEqual(text, DrawingFailureMessage.svgLimitText(oldLimit!, language: language))
            XCTAssertTrue(text.contains("12 MiB"))
            XCTAssertEqual(app.phoneDrawingFailureText(text), text)
        }
    }

    func testStopControlHiddenForCoreRefusal() {
        let refusal: ExactJSON = .object(["svg_refusal": .object([
            "reason": .string("svg_output_too_large"), "limit_bytes": .integer(1_048_576), "measured": .string("final")
        ]), "can_cancel": .bool(false)])
        XCTAssertFalse(DrawingStopAvailability.visible(running: true, projection: refusal.data))
        XCTAssertTrue(DrawingStopAvailability.visible(running: true, projection: nil))
        XCTAssertFalse(DrawingStopAvailability.visible(running: false, projection: nil))
    }
}
