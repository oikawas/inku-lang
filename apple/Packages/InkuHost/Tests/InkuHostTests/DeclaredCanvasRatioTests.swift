import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class DeclaredCanvasRatioTests: XCTestCase {
    func testSharedCases() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/declared-canvas-ratio.json")))
        let cases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(cases.count, 17)
        for row in cases {
            let answer = try ExactJSON(data: InkuCore.compositionRules(row["request"].data))
            XCTAssertEqual(answer["outcome"].string, "ok", row["id"].string ?? "")
            XCTAssertEqual(answer["result"], row["result"], row["id"].string ?? "")
        }
    }
}
