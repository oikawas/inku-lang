import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class ProviderUsageFixtureTests: XCTestCase {
    func testSharedUsageAndPromptPolicies() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/provider-usage-cases.json")))
        let prompts = try XCTUnwrap(fixture["prompt_cases"].array)
        let usageCases = try XCTUnwrap(fixture["cases"].array)
        XCTAssertEqual(prompts.count, 20); XCTAssertEqual(usageCases.count, 12)
        for row in prompts {
            let answer = try ExactJSON(data: InkuCore.savedWork(row["request"].data))
            XCTAssertEqual(answer, row["result"], row["name"].string ?? "")
            let record = PromptRecordPolicy.record(row["request"]["send"])
            if answer["recorded"] == .bool(true), let stage = answer["stage"].string {
                XCTAssertEqual(record["prompt"].object?["message"], answer["system_prompts"][stage].object?["message"])
            }
        }
        for (action, stage) in SavedPresentation.promptStages {
            let promptID = stage == "catalog_reading" ? "inku.description-color-reading-prompt.v1" : "id"
            let send: ExactJSON = .object(["tag": .string(action), "identity": .object(["attempt": .string("1")]),
                "payload": .object(["prompt": .object(["system": .string("s"), "prompt_id": .string(promptID),
                    "prompt_digest": .string("d"), "instruction_language": .string("ja")])])])
            XCTAssertEqual(PromptRecordPolicy.answer(send)?["stage"].string, stage, action)
        }
        XCTAssertEqual(SavedPresentation.promptStages.count, 16)
        for row in usageCases {
            var usage: ExactJSON = .null
            for var step in try XCTUnwrap(row["steps"].array) {
                step["action"] = .string("usage_add"); step["provider_usage"] = usage
                usage = try ExactJSON(data: InkuCore.savedWork(step.data))["provider_usage"]
            }
            XCTAssertEqual(usage, row["provider_usage"], row["name"].string ?? "")
            let totals = try ExactJSON(data: InkuCore.savedWork(ExactJSON.object(["action": .string("usage_totals"), "provider_usage": usage]).data))
            for (key, value) in try XCTUnwrap(row["totals"].object) { XCTAssertEqual(totals[key], value, key) }
        }
    }
}
