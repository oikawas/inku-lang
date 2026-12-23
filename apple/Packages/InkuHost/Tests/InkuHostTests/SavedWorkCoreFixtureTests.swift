import CryptoKit
import Foundation
import InkuCore
import InkuPersistence
import XCTest
@testable import InkuHost

final class SavedWorkCoreFixtureTests: XCTestCase {
    func testUnrecordedModelsAreReceivedAndParentFactsUseBothFields() throws {
        let row: ExactJSON = .object(["input": .string("test"), "score": .object([:]),
            "render_hash": .string("render"), "description_hash": .string("description"),
            "stage1_model": .null, "stage2_model": .null])
        var work = try SavedRowFacts.work(row, id: "w", at: 1, svg: "<svg/>", elapsedMS: 0,
                                          visibility: "normal", lineageNodeID: "node")
        XCTAssertNil(work.stage1Model)
        XCTAssertNil(work.stage2Model)
        XCTAssertTrue(SavedRowFacts.parentModelsUnrecorded(work))
        XCTAssertFalse(SavedRowFacts.parentModelsUnrecorded(nil))
        work.stage1Model = "provider:model"
        XCTAssertFalse(SavedRowFacts.parentModelsUnrecorded(work))
        work.stage1Model = nil
        work.stage2Model = "provider:model"
        XCTAssertFalse(SavedRowFacts.parentModelsUnrecorded(work))
        work.stage1Model = " \t"
        work.stage2Model = ""
        XCTAssertTrue(SavedRowFacts.parentModelsUnrecorded(work))
    }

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
        let onpu = try ExactJSON(data: data)
        XCTAssertEqual(onpu["seed"].string, "14315741823210067899")
        XCTAssertEqual(onpu["engine_version"], .integer(12))
        XCTAssertEqual(onpu["provenance"]["render_engine_version"].string, "112")
        XCTAssertEqual(onpu["provenance"]["mapping_asset_sha256"].string, "16f9c16beb5cbd5a8cdaf95775f5b716ff40e0104ddbbdcd4833bf12c8190cb4")
        XCTAssertEqual(onpu["provenance"]["material_digest"].string, "cd8f69fb409096d41685f3cce4e28c52f70b6c839f3c0571e2f9b750c2e8ecb5")
        let json = try JSONSerialization.data(withJSONObject: JSONSerialization.jsonObject(with: data),
                                              options: [.sortedKeys, .withoutEscapingSlashes])
        var hash = SHA256()
        hash.update(data: Data("inku.onpu.v1\0".utf8))
        withUnsafeBytes(of: UInt64(json.count).bigEndian) { hash.update(bufferPointer: $0) }
        hash.update(data: json)
        XCTAssertEqual(hash.finalize().map { String(format: "%02x", $0) }.joined(),
                       "cbc3776af36a8f1b088ab800465681f696990a921d7e8fc1d25be7f08e9788cc")

        // As in Server test_onpu_route.py, restore only v11 provenance and check the entire old answer.
        var old = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        var provenance = try XCTUnwrap(old["provenance"] as? [String: Any])
        old["engine_version"] = 11
        provenance["render_engine_version"] = "111"
        provenance["mapping_asset_sha256"] = "9f47b2109a76864db83f7d72e3c6b6c720f7dd9b3fd3a7c5e44d2eef9a904f3e"
        provenance["material_digest"] = "786d4b3e563c7eb47605881bddc2de0217fab16c16bf632c6283868297528d8e"
        old["provenance"] = provenance
        let oldBytes = try JSONSerialization.data(withJSONObject: old, options: [.sortedKeys, .withoutEscapingSlashes])
        var oldHash = SHA256()
        oldHash.update(data: Data("inku.onpu.v1\0".utf8))
        withUnsafeBytes(of: UInt64(oldBytes.count).bigEndian) { oldHash.update(bufferPointer: $0) }
        oldHash.update(data: oldBytes)
        XCTAssertEqual(oldHash.finalize().map { String(format: "%02x", $0) }.joined(),
                       "8d9928034568a2b2854c6f9138e8629dd6f2ec94fcd9f8c37094c5ba7ce132c9")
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
