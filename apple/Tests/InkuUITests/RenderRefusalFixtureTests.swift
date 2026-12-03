import Foundation
import InkuHost
import XCTest
@testable import InkuUI

@MainActor final class RenderRefusalFixtureTests: XCTestCase {
    func testEverySavedRenderRefusalHasLocalizedText() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let codes = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("fixtures/render-refusal-codes.json"))) as? [String])
        XCTAssertEqual(codes.count, 10)
        let app = AppModel()
        for language in ["ja", "en"] {
            app.display.preferences.language = language
            for code in codes {
                let message = app.failureMessage(HostError(code, svgLimitMiB: code == "svg_output_too_large" ? 7 : nil))
                XCTAssertNotEqual(message, code, "\(language) \(code)")
                if code == "svg_output_too_large" { XCTAssertTrue(message.contains("7")) }
            }
        }
    }
}
