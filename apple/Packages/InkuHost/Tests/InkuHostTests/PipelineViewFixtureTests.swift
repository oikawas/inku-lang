import Foundation
import XCTest
@testable import InkuHost

final class PipelineViewFixtureTests: XCTestCase {
    func testSavedSketchKeepsPendingSeparateFromFinishedResults() throws {
        for state in ["pending", "fallback", "off", "not_needed", "supplemented"] {
            let view: ExactJSON = .object(["sketch": .object([
                "state": .string(state), "text": state == "supplemented" ? .string("a wide marsh") : .null
            ])])
            let saved = try PipelineProjection.savedSketch(view)
            XCTAssertEqual(saved.state, state == "pending" ? nil : state)
            XCTAssertEqual(saved.text, state == "supplemented" ? "a wide marsh" : nil)
        }
    }
    private func fixture(_ name: String) throws -> ExactJSON {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        return try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/\(name)")))
    }

    func testStoredSendMarkAndFailureFromSharedExecution() throws {
        let shared = try fixture("pipeline-view-execution.json")
        let pending = shared["pending_snapshot"].data
        func next(_ mark: Bool) throws -> String? {
            try PipelineProjection.read(snapshot: pending, facts: .object([
                "svg_refusal": .bool(false), "send_mark": .bool(mark), "has_rendered": .bool(false),
                "image_sha256_present": .array([]), "provider_failure": .bool(false), "saved_revision": .bool(false)
            ]))["next"]["kind"].string
        }
        XCTAssertEqual(try next(false), "send")
        XCTAssertEqual(try next(true), "cancel_interrupted_send")
        let failed = shared["failed_step"]["payload"]
        XCTAssertEqual(failed["render_invalidated"].bool, true)
        let view = try PipelineProjection.read(snapshot: failed["result"]["snapshot"].data, facts: .object([
            "svg_refusal": .bool(false), "provider_failure": .object(["stage": .string("stage1"), "failure": .string("provider_rejected")])
        ]))["view"]
        XCTAssertEqual(view["phase"].string, "failed")
        XCTAssertEqual(view["reason_stage"].string, "stage1")
        XCTAssertEqual(view["show_provider_cause"].bool, true)
        XCTAssertEqual(view["log_closed"].bool, true)
    }

    func testHoleIssuesUseSharedProjectedRows() throws {
        let shared = try fixture("pipeline-view-cases.json")
        XCTAssertEqual(shared["schema"].string, "inku.pipeline-view-cases.v1")
        for item in shared["cases"].array ?? [] where item["issues"].array != nil {
            let expected = item["issues"].array ?? []
            let actual = HoleCompletionIssue.issues(view: .object(["hole_completion_issues": .array(expected)]))
            XCTAssertEqual(actual.count, expected.count, item["id"].string ?? "")
            for (issue, row) in zip(actual, expected) {
                XCTAssertEqual(issue.holeID, row["hole_id"].string)
                XCTAssertEqual(issue.source, row["source"].string)
                XCTAssertEqual(issue.reason, row["reason"].string)
            }
        }
    }
}
