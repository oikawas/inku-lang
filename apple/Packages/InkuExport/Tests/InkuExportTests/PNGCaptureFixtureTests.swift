import Foundation
import XCTest
@testable import InkuExport

final class PNGCaptureFixtureTests: XCTestCase {
    func testSharedCaptureDateBytes() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("fixtures/png-capture-date.json"))) as? [String: Any])
        let input = try XCTUnwrap(Data(base64Encoded: try XCTUnwrap(fixture["input_png_base64"] as? String)))
        let cases = try XCTUnwrap(fixture["cases"] as? [[String: Any]])
        XCTAssertEqual(cases.count, 6)
        for row in cases {
            let epoch = try XCTUnwrap(row["epoch_ms"] as? NSNumber).int64Value
            let offset = try XCTUnwrap(row["utc_offset_minutes"] as? Int)
            let expected = try XCTUnwrap(Data(base64Encoded: try XCTUnwrap(row["expected_png_base64"] as? String)))
            let zone = try XCTUnwrap(TimeZone(secondsFromGMT: offset * 60))
            XCTAssertEqual(try ExportService.stampPNG(input, date: Date(timeIntervalSince1970: Double(epoch) / 1000), timeZone: zone), expected, row["name"] as? String ?? "")
        }
    }
}
