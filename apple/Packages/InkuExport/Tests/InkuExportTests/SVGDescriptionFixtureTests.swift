import Foundation
import InkuPersistence
import XCTest
@testable import InkuExport

final class SVGDescriptionFixtureTests: XCTestCase {
    private struct Case: Decodable {
        let svg: String
        let description: String
        let expected: String
    }

    func testDisplayDescriptionMatchesSharedServerFixture() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let rows = try JSONDecoder().decode([Case].self, from: Data(contentsOf: root.appendingPathComponent("fixtures/svg-desc-injection.json")))
        XCTAssertFalse(rows.isEmpty)
        for (index, row) in rows.enumerated() {
            let work = SavedWork(id: "fixture", at: 0, input: "", score: "{}", svg: row.svg, sourceText: row.description)
            let actual = try ExportSource(work: work).svg(profile: "display")
            XCTAssertEqual(Data(actual.utf8), Data(row.expected.utf8),
                           "case \(index + 1): expected \(row.expected.debugDescription), got \(actual.debugDescription)")
        }
    }
}
