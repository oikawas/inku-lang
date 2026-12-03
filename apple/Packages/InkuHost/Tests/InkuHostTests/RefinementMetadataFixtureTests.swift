import Foundation
import XCTest
@testable import InkuHost

final class RefinementMetadataFixtureTests: XCTestCase {
    func testRefinementMetadataFixture() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/refinement-metadata-cases.json")))
        let cases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(cases.count, 9)
        for row in cases {
            let fields = try XCTUnwrap(row["request"].object)
            if let reason = row["refused"].string {
                XCTAssertThrowsError(try SavedVariants.refinementMetadata(fields), row["name"].string ?? "") {
                    XCTAssertEqual(($0 as? SavedVariantRefusal)?.reason, reason)
                }
            } else {
                XCTAssertEqual(try ExactJSON(data: SavedVariants.refinementMetadata(fields)), row["result"]["derivation_metadata"], row["name"].string ?? "")
            }
        }
    }
}
