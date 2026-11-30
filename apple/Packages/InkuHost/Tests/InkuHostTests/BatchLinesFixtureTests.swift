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
        XCTAssertEqual(rows.count, 8)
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

    func testDescriptionWhitespaceMatchesSharedFixture() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/batch-lines.json")))
        let rows = try XCTUnwrap(fixture["cases"].array)
        let row = try XCTUnwrap(rows.first { $0["id"].string == "whitespace-set-and-non-whitespace" })
        let input = try XCTUnwrap(row["request"]["text"].string)
        let lines = input.components(separatedBy: "\n")
        let white = try XCTUnwrap(lines.first?.components(separatedBy: "雪").first)
        let nonwhite = try XCTUnwrap(lines.last?.components(separatedBy: "雪").first)
        for scalar in white.unicodeScalars {
            XCTAssertTrue(DescriptionLabels.descriptionWhitespace.contains(scalar), "U+\(String(scalar.value, radix: 16))")
            XCTAssertFalse(DescriptionLabels.hasDrawableText(String(scalar)), "U+\(String(scalar.value, radix: 16))")
        }
        for scalar in nonwhite.unicodeScalars {
            XCTAssertFalse(DescriptionLabels.descriptionWhitespace.contains(scalar), "U+\(String(scalar.value, radix: 16))")
            XCTAssertTrue(DescriptionLabels.hasDrawableText(String(scalar)), "U+\(String(scalar.value, radix: 16))")
        }
        XCTAssertTrue(DescriptionLabels.hasDrawableText(nonwhite + "雪" + nonwhite))
    }

    func testRewordsUsesDescriptionEdgeWhitespace() throws {
        XCTAssertFalse(try DescriptionLabels.rewords("\u{FEFF} 雪 \u{FEFF}", "雪"))
        XCTAssertTrue(try DescriptionLabels.rewords("\u{200B}雪\u{200B}", "雪"))
        XCTAssertFalse(try DescriptionLabels.rewords("\u{200B}雪\u{200B}", "\u{FEFF}\u{200B}雪\u{200B}\u{FEFF}"))
    }
}
