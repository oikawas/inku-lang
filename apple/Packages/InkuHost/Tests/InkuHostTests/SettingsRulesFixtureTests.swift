import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class SettingsRulesFixtureTests: XCTestCase {
    func testRoundAndSettingsDefaultsThroughUniFFI() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/settings-rules.json")))
        var checked = 0
        for row in try XCTUnwrap(fixture["cases"].array) {
            let request = row["request"]
            guard request["mode"].string == "round" || ["settings_defaults", "normalize_history_strip_fields"].contains(request["action"].string ?? "") else { continue }
            let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
            XCTAssertEqual(answer["outcome"].string, "ok", row["id"].string ?? "")
            for (pointer, expected) in row["at"].object ?? [:] {
                let actual = pointer.split(separator: "/").reduce(answer) { value, component in
                    if let index = Int(component), let array = value.array, array.indices.contains(index) { return array[index] }
                    return value[String(component)]
                }
                XCTAssertEqual(actual, expected, "\(row["id"].string ?? ""): \(pointer)")
            }
            checked += 1
        }
        XCTAssertGreaterThan(checked, 0)
    }
}
