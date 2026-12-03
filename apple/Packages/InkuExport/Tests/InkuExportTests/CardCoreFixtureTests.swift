import Foundation
import InkuCore
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuExport

final class CardCoreFixtureTests: XCTestCase {
    func testCardSVGAndHeadnoteFixtures() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        func read(_ name: String) throws -> ExactJSON {
            try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/" + name)))
        }
        let cards = try XCTUnwrap(try read("card-svg-cases.json")["cases"].array)
        let lines = try XCTUnwrap(try read("card-headnote-wrap.json")["cases"].array)
        XCTAssertEqual(cards.count, 8); XCTAssertEqual(lines.count, 17)
        for row in cards {
            let result = try ExactJSON(data: InkuCore.savedWork(row["request"].data))
            for key in ["svg", "width", "height"] { XCTAssertEqual(result[key], row[key], row["id"].string ?? "") }
        }
        for row in cards.prefix(2) {
            let request = row["request"]
            var work = SavedWork(id: "fixture", at: 1, input: try XCTUnwrap(request["headnote"].string),
                                 score: "{}", svg: try XCTUnwrap(request["work_svg"].string))
            work.sourceText = ""
            var options = ExportOptions(); options.cardSeal = request["seal"].bool ?? false
            options.pixelHeight = try XCTUnwrap(row["height"].number.flatMap(Int.init))
            let image = try ExportService.cardImage(source: ExportSource(work: work), options: options)
            XCTAssertEqual(image.width, 1080); XCTAssertEqual(image.height, options.pixelHeight)
        }
        for row in lines {
            var request: ExactJSON = .object(["action": .string("card_headnote_lines"), "text": row["text"], "max_em": row["max_em"]])
            if row["max_lines"] != .null { request["max_lines"] = row["max_lines"] }
            let result = try ExactJSON(data: InkuCore.savedWork(request.data))
            XCTAssertEqual(result["lines"], row["lines"], row["name"].string ?? "")
            XCTAssertEqual(result["truncated"], row["truncated"], row["name"].string ?? "")
        }
    }
}
