import Foundation
import XCTest
import InkuCore
@testable import InkuHost

final class D3BSharedFixtureTests: XCTestCase {
    private func cases(_ file: String) throws -> [ExactJSON] {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("persistence/fixtures/\(file)")))
        return try XCTUnwrap(fixture["cases"].array)
    }

    private func equalJSON(_ actual: ExactJSON, _ expected: ExactJSON, _ message: String) throws {
        let lhs = try XCTUnwrap(JSONSerialization.jsonObject(with: actual.data, options: .fragmentsAllowed) as? NSObject)
        let rhs = try XCTUnwrap(JSONSerialization.jsonObject(with: expected.data, options: .fragmentsAllowed) as? NSObject)
        XCTAssertTrue(lhs.isEqual(rhs), "\(message): actual=\(actual.text), expected=\(expected.text)")
    }

    func testRowCases() throws {
        let rows = try cases("d3b-row-cases.json")
        XCTAssertEqual(rows.count, 4)
        for item in rows {
            let answer = try ExactJSON(data: InkuCore.savedWork(item["request"].data))
            let id = item["id"].string ?? "?"
            XCTAssertEqual(answer["outcome"].string, "ok", id)
            let row = answer["row_facts"]
            for (key, value) in item["expected"].object ?? [:] { try equalJSON(row[key], value, "\(id) / \(key)") }
            if item["expected_plugin_diagnostic"].object != nil {
                try equalJSON(row["pipeline_diagnostics"]["plugin_diagnostics"], .array([item["expected_plugin_diagnostic"]]), id)
                let snapshot = item["request"]["snapshot"]
                let presentation = try SavedPresentation.capture(delivery: snapshot["delivery"],
                    rendered: .object(["metadata": item["request"]["row_input"]["render_metadata"]]),
                    prompts: nil, events: Data("[]".utf8), configuration: snapshot["config"],
                    document: snapshot["document"], rowDiagnostics: row["pipeline_diagnostics"])
                try equalJSON(presentation["diagnostics"]["plugin_diagnostics"],
                              .array([item["expected_plugin_diagnostic"]]), id + " saved presentation")
            }
            XCTAssertNil(row.object?["elapsed_ms"], id)
            XCTAssertNil(row.object?["ddl_source_origin"], id)
        }
    }

    func testInheritCases() throws {
        let entries = try cases("d3b-inherit-cases.json")
        XCTAssertEqual(entries.count, 8)
        for item in entries {
            let answer = try ExactJSON(data: InkuCore.savedWork(item["request"].data))
            let id = item["id"].string ?? "?"
            XCTAssertEqual(answer["outcome"].string, "ok", id)
            for (key, value) in item["expected"].object ?? [:] { try equalJSON(answer["inherit"][key], value, "\(id) / \(key)") }
            if item["expected_diagnostics"].array != nil { try equalJSON(answer["diagnostics"], item["expected_diagnostics"], id) }
        }
    }

    func testEditDecisionCases() throws {
        let entries = try cases("edit-decision-cases.json")
        XCTAssertEqual(entries.count, 8)
        for item in entries {
            let answer = try ExactJSON(data: InkuCore.savedWork(item["request"].data))
            XCTAssertEqual(answer["outcome"].string, "ok", item["id"].string ?? "?")
            XCTAssertEqual(answer["decision"], item["expected"], item["id"].string ?? "?")
            XCTAssertFalse((answer["runtime_keys"].array ?? []).isEmpty)
        }
    }
}
