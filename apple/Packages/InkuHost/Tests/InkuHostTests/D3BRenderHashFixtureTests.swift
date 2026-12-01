import Foundation
import XCTest
@testable import InkuHost

final class D3BRenderHashFixtureTests: XCTestCase {
    func testExistingRenderHashMatchesSharedCases() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let data = try Data(contentsOf: root.appendingPathComponent("persistence/fixtures/d3b-render-hash-cases.json"))
        let fixture = try ExactJSON(data: data)
        XCTAssertEqual(fixture["schema"].string, "inku.d3b-render-hash-cases.v1")
        let cases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(cases.count, 3)
        for item in cases {
            let performance = item["performance"]
            let actual = try WorkIdentity.render(score: performance["score"], options: performance["options"], metadata: performance["metadata"])
            XCTAssertEqual(actual, item["expected"].string, item["id"].string ?? "")
        }
    }
}
