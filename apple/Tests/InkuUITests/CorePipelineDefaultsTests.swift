import Foundation
import InkuHost
import XCTest
@testable import InkuUI

final class CorePipelineDefaultsTests: XCTestCase {
    func testTemplateConfigUsesCoreNumbers() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<3 { root.deleteLastPathComponent() }
        let url = root.appendingPathComponent("Sources/InkuUI/Resources/server-defaults.json")
        let original = try ExactJSON(data: Data(contentsOf: url))
        let updated = try ExactJSON(data: Bootstrap.bytes(Bootstrap.coreDefaultsManifest(Data(contentsOf: url))))
        XCTAssertEqual(updated["pipeline"], original["pipeline"], "New-work pipeline config changed beyond the documented defaults")
        XCTAssertEqual(updated["render"], original["render"])
        XCTAssertEqual(updated["host_limits"], original["host_limits"])
        XCTAssertEqual(updated["provider"]["image_max_tokens"], .integer(16384))
        XCTAssertEqual(original["provider"]["image_max_tokens"], .integer(8192))
        XCTAssertEqual(updated["provider"]["max_tokens"], original["provider"]["max_tokens"])
        XCTAssertEqual(updated["provider"]["stage1_max_tokens"], original["provider"]["stage1_max_tokens"])
        XCTAssertEqual(updated["provider"]["stage1_model"], .null)
        XCTAssertEqual(updated["provider"]["stage2_model"], .null)
    }
}
