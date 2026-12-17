import CryptoKit
import Foundation
import InkuCore
import InkuPersistence
import XCTest
@testable import InkuHost

final class SavedWorkCoreFixtureTests: XCTestCase {
    func testSavedOnpuRoundsPortraitWidthToEven() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let file = root.appendingPathComponent("core/crates/inku-onpu-compose/tests/fixtures/works/w12_english_arcs.json")
        let input = try ExactJSON(data: Data(contentsOf: file))
        let options = input["request"]["options"]
        let work = SavedWork(id: "portrait", at: 1, input: "", score: input["request"]["score"].text,
            svg: "<svg/>", ddl: input["ddl"].string, catalogID: options["catalog_id"].string,
            renderColorMap: options["resolved_color_map"].text, renderCanvasAspectID: "vertical",
            renderSeed: "12", instructionLangResolved: "en")
        let request = try SavedPerformance.onpuRequest(work: work, context: nil, drawingLimits: nil)
        let canvas = request["request"]["options"]["canvas"]
        XCTAssertEqual(Double(canvas["width"].number ?? ""), 562)
        XCTAssertEqual(Double(canvas["height"].number ?? ""), 1000)
        let data = InkuCore.onpuFromWork(request.data)
        XCTAssertEqual(try ExactJSON(data: data)["seed"].string, "14315741823210067899")
        let json = try JSONSerialization.data(withJSONObject: JSONSerialization.jsonObject(with: data),
                                              options: [.sortedKeys, .withoutEscapingSlashes])
        var hash = SHA256()
        hash.update(data: Data("inku.onpu.v1\0".utf8))
        withUnsafeBytes(of: UInt64(json.count).bigEndian) { hash.update(bufferPointer: $0) }
        hash.update(data: json)
        XCTAssertEqual(hash.finalize().map { String(format: "%02x", $0) }.joined(),
                       "a154eba57a6b10ced54107f30eac875897fbce90b077d3ef4c1061c7c050eed4")
    }

    func testSharedSavedWorkFixtures() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let directory = root.appendingPathComponent("persistence/fixtures/saved-context")
        let requests = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
            .filter { $0.lastPathComponent.hasSuffix(".request.json") }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
        XCTAssertGreaterThanOrEqual(requests.count, 26)
        for request in requests {
            let name = request.lastPathComponent.replacingOccurrences(of: ".request.json", with: "")
            let expected = try Data(contentsOf: directory.appendingPathComponent(name + ".answer.json"))
            let actual = InkuCore.savedWork(try Data(contentsOf: request))
            XCTAssertEqual(actual, expected.trimmingTrailingNewline(), name)
        }
    }

    func testUnsavedLegacyCandidateUpgradesOnRead() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let directory = root.appendingPathComponent("persistence/fixtures/saved-context")
        let fixture = try ExactJSON(data: Data(contentsOf: directory.appendingPathComponent("upgrade-swift-performance-v1.request.json")))
        let history = fixture["facts"]["history"]
        let work = SavedWork(id: "run_0", at: 1, input: "", score: "{}", svg: "<svg/>",
            ddl: history["ddl"].string, catalogID: history["catalog_id"].string,
            renderColorCatalogID: history["render_color_catalog_id"].string,
            renderColorMap: history["render_color_map"].string,
            renderCanvasAspectID: history["render_canvas_aspect_id"].string,
            renderSeed: history["render_seed"].string, renderWild: history["render_wild"].number == "1",
            compositionSeed: history["composition_seed"].string)
        let old = fixture["context"].data
        let candidate = StoredCandidate(work: work, node: LineageNode(id: "n", historyID: work.id, at: 1), edge: nil, context: old)
        let upgraded = try SavedPerformance.candidateContext(candidate, executionID: "run")
        XCTAssertEqual(upgraded["schema"].string, "inku.saved-work-context.v1")
        XCTAssertEqual(candidate.context, old)
    }
}

private extension Data {
    func trimmingTrailingNewline() -> Data {
        var result = self
        if result.last == 10 { result.removeLast() }
        return result
    }
}
