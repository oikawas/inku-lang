import Foundation
import XCTest
@testable import InkuHost

final class EffectTableTests: XCTestCase {
    func testCoreEffectTable() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/effect-table.json")))
        for row in fixture["cases"].array ?? [] {
            let request = row["request"]
            let actual = try ProviderWire.evaluate(request.data)
            XCTAssertEqual(actual["outcome"].string, row["outcome"].string ?? "ok", row["id"].string ?? "")
            for (key, expected) in row["result"].object ?? [:] {
                XCTAssertEqual(actual[key], expected, "\(row["id"].string ?? ""): \(key)")
            }
        }
    }

    func testLegacyStageDisplaysByAction() throws {
        for (action, expected) in [("generate_sketch", ProviderObservationStage.sketch), ("select_description_catalog", .catalog)] {
            let metric = ProviderAttemptMetric(identity: ProviderActionIdentity(actionID: "a", attempt: 1, requestDigest: "d"),
                action: action, stage: .stage1, requestedModelReference: "m", timeoutMS: 1)
            let restored = try JSONDecoder().decode(ProviderAttemptMetric.self, from: JSONEncoder().encode(metric))
            XCTAssertEqual(restored.stage, .stage1)
            XCTAssertEqual(restored.displayStage, expected)
        }
    }
}
