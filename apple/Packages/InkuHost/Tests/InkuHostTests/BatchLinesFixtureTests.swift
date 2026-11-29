import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class BatchLinesFixtureTests: XCTestCase {
    func testBatchLinesThroughUniFFI() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/batch-lines.json")))
        let rows = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(rows.count, 6)
        for row in rows {
            let id = row["id"].string ?? ""
            let answer = try ExactJSON(data: InkuCore.savedWork(row["request"].data))
            if row["outcome"].string == "refused" {
                XCTAssertEqual(answer["outcome"], .string("refused"), id)
                XCTAssertEqual(answer["code"], row["code"], id)
                XCTAssertEqual(answer["reason"], row["reason"], id)
            } else {
                XCTAssertEqual(answer["outcome"], .string("ok"), id)
                XCTAssertEqual(answer["text"], row["result"]["text"], id)
                XCTAssertEqual(answer["lines"], row["result"]["lines"], id)
            }
        }
    }
}
