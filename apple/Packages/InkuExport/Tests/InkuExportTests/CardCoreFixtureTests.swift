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

    /// Server test_card_export: the card drops every catalog provider prefix (chatgpt, ollama-cloud, retired ovms)
    /// and the vendor names it dropped before, and keeps a prefix it does not know.
    func testCardModelLabelStripsCatalogProviders() {
        func label(_ stage2: String?, _ stage1: String? = nil) -> String {
            var work = SavedWork(id: "card-model", at: 1, input: "", score: "{}", svg: "")
            work.stage2Model = stage2; work.stage1Model = stage1
            return ExportService.cardModelLabel(work)
        }
        XCTAssertTrue(["openai", "anthropic", "gemini", "nvidia", "ollama", "ollama-cloud", "ovms", "chatgpt"]
            .allSatisfy(ExportService.knownModelProviders.contains))
        XCTAssertEqual(label("chatgpt:gpt-6.2-sol"), "gpt-6.2-sol")
        XCTAssertEqual(label("ChatGPT:gpt-6.2-sol"), "gpt-6.2-sol")
        XCTAssertEqual(label("ollama-cloud:gpt-oss:120b"), "gpt-oss:120b")
        XCTAssertEqual(label("ovms:gemma3-4b-api"), "gemma3-4b-api")
        XCTAssertEqual(label("openai:gpt-5"), "gpt-5")
        XCTAssertEqual(label("anthropic:claude-opus-4-7"), "claude-opus-4-7")
        XCTAssertEqual(label("gemini:gemma-4-31b-it"), "gemma-4-31b-it")
        XCTAssertEqual(label("deepseek:deepseek-chat"), "deepseek-chat")
        XCTAssertEqual(label("unknown:model"), "unknown:model")
        XCTAssertEqual(label("llama3:8b"), "llama3:8b")
        XCTAssertEqual(label("chatgpt:"), "chatgpt:")
        XCTAssertEqual(label(nil, "openai:gpt-5"), "gpt-5")
    }
}
