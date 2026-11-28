import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class DescriptionRulesFixtureTests: XCTestCase {
    func testSharedRulesThroughUniFFI() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let directory = root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures")
        for name in ["description-lock.json", "derivation-kinds.json"] {
            let fixture = try ExactJSON(data: Data(contentsOf: directory.appendingPathComponent(name)))
            for row in try XCTUnwrap(fixture["cases"].array) {
                let answer = try ExactJSON(data: InkuCore.compositionRules(row["request"].data))
                let id = row["id"].string ?? ""
                XCTAssertEqual(answer["outcome"].string, row["outcome"].string ?? "ok", id)
                if row["result"] != .null { XCTAssertEqual(answer["result"], row["result"], id) }
            }
        }
    }
}
