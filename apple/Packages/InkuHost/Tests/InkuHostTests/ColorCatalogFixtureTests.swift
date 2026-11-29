import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class ColorCatalogFixtureTests: XCTestCase {
    func testSharedCatalogCasesThroughUniFFI() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/color-catalogs.json")))
        for row in try XCTUnwrap(fixture["cases"].array) {
            let answer = try ExactJSON(data: InkuCore.savedWork(row["request"].data))
            let id = row["id"].string ?? ""
            XCTAssertEqual(answer["outcome"].string, row["outcome"].string ?? "ok", id)
            if let code = row["code"].string { XCTAssertEqual(answer["code"].string, code, id) }
            func pointer(_ path: String) -> ExactJSON {
                path.split(separator: "/").reduce(answer) { value, piece in
                    if let index = Int(piece), let array = value.array, array.indices.contains(index) { return array[index] }
                    return value[String(piece)]
                }
            }
            for (path, expected) in row["at"].object ?? [:] { XCTAssertEqual(pointer(path), expected, "\(id): \(path)") }
            for (path, expected) in row["map_lengths"].object ?? [:] { XCTAssertEqual(pointer(path).object?.count, expected.number.flatMap(Int.init), "\(id): \(path)") }
        }
    }
}
