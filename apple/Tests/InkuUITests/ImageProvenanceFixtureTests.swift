import Foundation
import XCTest
@testable import InkuUI

final class ImageProvenanceFixtureTests: XCTestCase {
    func testProvenanceLines() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let fixture = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("fixtures/image-provenance-cases.json"))) as? [String: Any])
        let rows = try XCTUnwrap(fixture["line_cases"] as? [[String: Any]])
        XCTAssertEqual(rows.count, 22)
        for row in rows {
            let lines = try ImageProvenance.lines(try XCTUnwrap(row["facts"] as? [String: Any]))
            XCTAssertEqual(lines.0, row["first"] as? [String], row["name"] as? String ?? "")
            XCTAssertEqual(lines.1, row["second"] as? [String], row["name"] as? String ?? "")
        }
    }
}
