import Foundation
import XCTest
@testable import InkuHost

final class ColophonCoreFixtureTests: XCTestCase {
    func testFactSheetsAndPromptText() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let facts = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/colophon-fact-sheet.json")))
        for row in try XCTUnwrap(facts["cases"].array) {
            let answer = try AuxiliaryProvider.core(.object(["action": .string("colophon_fact_sheet"), "nodes": row["nodes"], "edges": row["edges"]]))
            XCTAssertEqual(answer["fact_sheet"], row["fact_sheet"], row["name"].string ?? "")
        }
        let prompts = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("fixtures/okugaki-prompts.json")))
        for language in ["ja", "en"] {
            XCTAssertEqual(AuxiliaryProvider.colophonSystem(language), prompts["system"][language].string)
            for paired in [false, true] {
                let request: ExactJSON = .object(["generation_index": .integer(paired ? 1 : 0)])
                let expected = try XCTUnwrap(prompts["generation"][language][paired ? "paired" : "single"].string)
                XCTAssertEqual(AuxiliaryProvider.generationMessage(request, language: language, hasImage: paired), expected + request.pythonText)
            }
            let invariants: ExactJSON = .object([:])
            XCTAssertEqual(AuxiliaryProvider.invariantMessage(invariants, language: language), (prompts["invariant"][language].string ?? "") + invariants.pythonText)
        }
    }
}
