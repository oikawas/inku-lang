import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class PipelineDefaultsTests: XCTestCase {
    func testSharedShippingDefaults() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/shipping-defaults.json")))
        for row in try XCTUnwrap(fixture["cases"].array) {
            let result = try ExactJSON(data: InkuCore.savedWork(row["request"].data))
            let id = row["id"].string ?? ""
            XCTAssertEqual(result["outcome"].string, row["outcome"].string ?? "ok", id)
            if let code = row["code"].string { XCTAssertEqual(result["code"].string, code, id) }
            for (key, expected) in row["result"].object ?? [:] { XCTAssertEqual(result[key], expected, "\(id): \(key)") }
            for (path, expected) in row["at"].object ?? [:] {
                let value = path.split(separator: "/").reduce(result) { $0[String($1)] }
                XCTAssertEqual(value, expected, "\(id): \(path)")
            }
        }
    }
}
