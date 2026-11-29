import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class PipelineManifestFixtureTests: XCTestCase {
    func testManifestAndRenderOptionsThroughUniFFI() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-pipeline/tests/fixtures/pipeline-manifest.json")))
        var results: [String: ExactJSON] = [:]
        func pointer(_ value: ExactJSON, _ path: String) -> ExactJSON {
            path.split(separator: "/").reduce(value) { value, piece in
                if let i = Int(piece), let array = value.array, array.indices.contains(i) { return array[i] }
                return value[String(piece)]
            }
        }
        for row in try XCTUnwrap(fixture["cases"].array) {
            let id = try XCTUnwrap(row["id"].string)
            var request = row["request"]
            if let parentID = row["parent_from"].string {
                var parent = try XCTUnwrap(results[parentID]?["config"])
                if let edit = row["parent_edits"]["/compiler/host/background"].string { parent["compiler"]["host"]["background"] = .string(edit) }
                request["parent"] = .object(["config": parent, "composition_seed": row["parent_seed"]])
                if row["parent_catalog_id"] != .null {
                    request["parent"]["catalog_id"] = row["parent_catalog_id"]
                    request["parent"]["color_map"] = row["parent_color_map"]
                }
            }
            if let manifestID = row["manifest_from"].string {
                let manifest = try XCTUnwrap(results[manifestID])
                let index = try XCTUnwrap(row["delivery_catalog_index"].number.flatMap(Int.init))
                let catalogs = try XCTUnwrap(manifest["config"]["catalogs"].array)
                var compiler = manifest["config"]["compiler"]
                compiler["host"] = catalogs[index]["resolved"]
                if row["invalid_canvas"] == .bool(true) { compiler["host"]["canvas_format_id"] = .string("unknown") }
                request["compiler_options"] = compiler
                request["color_maps"] = row["empty_color_maps"] == .bool(true) ? .object([:]) : manifest["color_maps"]
            }
            let result = try ExactJSON(data: InkuCore.savedWork(request.data))
            XCTAssertEqual(result["outcome"].string, row["outcome"].string ?? "ok", id)
            if row["code"] != .null { XCTAssertEqual(result["code"], row["code"], id) }
            for (path, expected) in row["at"].object ?? [:] { XCTAssertEqual(pointer(result, path), expected, "\(id): \(path)") }
            for path in row["missing"].array ?? [] { XCTAssertEqual(pointer(result, path.string ?? ""), .null, id) }
            for (path, expected) in row["array_lengths"].object ?? [:] { XCTAssertEqual(pointer(result, path).array?.count, expected.number.flatMap(Int.init), id) }
            for (path, expected) in row["map_lengths"].object ?? [:] { XCTAssertEqual(pointer(result, path).object?.count, expected.number.flatMap(Int.init), id) }
            results[id] = result
        }
    }
}
