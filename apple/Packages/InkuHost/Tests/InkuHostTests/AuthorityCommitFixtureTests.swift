import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class AuthorityCommitFixtureTests: XCTestCase {
    func testAuthorityCommitFixture() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/authority-commit-check.json")))
        let cases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(cases.count, 67)
        for row in cases {
            let answer = try ExactJSON(data: InkuCore.savedWork(row["request"].data))
            XCTAssertEqual(answer, row["result"], row["name"].string ?? "")
        }
    }
}
