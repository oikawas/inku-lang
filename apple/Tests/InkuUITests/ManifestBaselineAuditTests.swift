import Foundation
import InkuHost
import InkuCore
import XCTest
@testable import InkuUI

final class ManifestBaselineAuditTests: XCTestCase {
    func testBaselineAgainstCoreManifest() throws {
        guard ProcessInfo.processInfo.environment["INKU_MANIFEST_BASELINE_AUDIT"] == "1" else { throw XCTSkip("Explicit baseline audit only") }
        let bootstrap = try Bootstrap()
        let settings = HostSettings()
        let limits = bootstrap.drawingLimitDefinition.normalized(settings.drawingLimits)
        let cases = ["en", "ja"].flatMap { language in
            [("description", "fixed", language), ("description", "auto", language), ("ddl", "fixed", language), ("image", "fixed", language)]
        }
        let baselinePath = try XCTUnwrap(ProcessInfo.processInfo.environment["INKU_MANIFEST_BASELINE_PATH"])
        let baseline = try XCTUnwrap(try JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: baselinePath))) as? [String: Any])
        func differences(_ old: Any, _ new: Any, path: String) -> [String] {
            if let a = old as? [String: Any], let b = new as? [String: Any] {
                return Set(a.keys).union(b.keys).sorted().flatMap { key in
                    guard let x = a[key], let y = b[key] else { return [path + "/" + key] }
                    return differences(x, y, path: path + "/" + key)
                }
            }
            if let a = old as? [Any], let b = new as? [Any] {
                if a.count != b.count { return [path + "/count"] }
                return a.indices.flatMap { differences(a[$0], b[$0], path: path + "/\($0)") }
            }
            return (old as AnyObject).isEqual(new) ? [] : [path]
        }
        for (kind, mode, language) in cases {
            let request = try bootstrap.request(inputMode: kind, source: "place a circle.", description: "a circle", language: language,
                catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: settings, catalogMode: mode)
            var old = try ExactJSON(data: request.configuration)
            if kind == "image" { old["image"] = .object(["review": .bool(true)]); var compiler = old["compiler"]; var host = compiler["host"]; host["canvas_fit"] = .string("contain"); compiler["host"] = host; old["compiler"] = compiler }
            var input: ExactJSON = .object(["action": .string("pipeline_manifest"), "kind": .string(kind), "language": .string(language),
                "canvas_format_id": .string("square"), "catalog": .object(["id": .string("default"), "mode": .string(mode)]),
                "render_seed": .string("42"), "composition_read": .bool(true), "route": .string("stages"), "reads_images": .bool(false),
                "limits": .object(limits.mapValues { .integer(Int($0)) }), "definitions": old["definitions"], "macro_summaries": old["macro_summaries"]])
            if kind == "image" { input["canvas_fit"] = .string("contain") }
            let answer = try PipelineDefaults.call(input)
            let a = try JSONSerialization.jsonObject(with: old.data), b = try JSONSerialization.jsonObject(with: answer["config"].data)
            let changed = differences(a, b, path: "")
            print("MANIFEST_AUDIT \(kind) \(mode) \(language): \(changed.count) \(changed.joined(separator: ", "))")
            XCTAssertTrue(changed.isEmpty, "Unexpected config differences: \(changed)")
            let previous = try XCTUnwrap(baseline["\(kind)-\(mode)-\(language)"])
            let fromBaseline = differences(previous, a, path: "")
            print("MANIFEST_CANDIDATE \(kind) \(mode) \(language): \(fromBaseline.count) \(fromBaseline.joined(separator: ", "))")
            XCTAssertTrue(fromBaseline.isEmpty, "Unexpected candidate differences: \(fromBaseline)")
        }
        for language in ["en", "ja"] {
            for mode in ["fixed", "auto"] {
                let template = try bootstrap.request(inputMode: "description", source: "", description: "a circle", language: language,
                    catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: settings, catalogMode: mode)
                let invariant = try bootstrap.batchInvariant(languages: [language], settings: settings)
                let candidate = try bootstrap.reseedBatchRequest(template, seed: "43", language: language, invariant: invariant)
                var legacy = try ExactJSON(data: template.configuration)
                let answer = try PipelineDefaults.call(.object(["action": .string("color_catalogs")]))
                let records = try XCTUnwrap(JSONSerialization.jsonObject(with: answer["catalogs"].data) as? [[String: Any]])
                func palette(_ id: String) throws -> ExactJSON {
                    let record = try XCTUnwrap(records.first { $0["id"] as? String == id })
                    let map = try XCTUnwrap(record["render_color_map"] as? [String: String])
                    let background = try Bootstrap.object(legacy["compiler"]["host"].data)["background"] ?? "white"
                    var value = try Bootstrap.object(InkuCore.resolvePalette(Bootstrap.bytes(["color_map": map, "catalog_id": id, "render_seed": "43", "background": background])))
                    let key = language == "ja" ? "name_ja" : "name"
                    var names: [String: String] = [:]
                    for entry in record["palette"] as? [[String: Any]] ?? [] {
                        guard let code = entry["code"] as? String else { continue }
                        names[code.lowercased()] = (entry[key] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? entry["name"] as? String
                    }
                    value["paints"] = (value["observations"] as? [[String: Any]] ?? []).map { item -> Any in
                        let rgb = (item["concrete_rgb"] as? [Any] ?? []).compactMap { ($0 as? NSNumber)?.intValue }
                        guard rgb.count == 3 else { return NSNull() }
                        return names[String(format: "#%02x%02x%02x", rgb[0], rgb[1], rgb[2])] ?? NSNull()
                    }
                    return try ExactJSON(data: Bootstrap.bytes(value))
                }
                legacy["compiler"]["host"]["palette"] = try palette("default")
                legacy["colors"]["render_seed"] = .string("43")
                if mode == "auto" {
                    legacy["catalog_seed"] = .string("43")
                    var catalogs = try XCTUnwrap(legacy["catalogs"].array)
                    for index in catalogs.indices {
                        catalogs[index]["resolved"]["palette"] = try palette(try XCTUnwrap(catalogs[index]["prompt"]["catalog_id"].string))
                    }
                    legacy["catalogs"] = .array(catalogs)
                }
                let changed = differences(try JSONSerialization.jsonObject(with: legacy.data), try JSONSerialization.jsonObject(with: candidate.configuration), path: "")
                print("MANIFEST_BATCH \(language) \(mode): \(changed.count) \(changed.joined(separator: ", "))")
                XCTAssertTrue(changed.isEmpty, "Unexpected batch differences: \(changed)")
            }
        }
        let parentRequest = try bootstrap.request(inputMode: "description", source: "", description: "a circle", language: "en",
            catalogID: "default", canvasID: "square", seed: "41", wild: false, settings: settings)
        for read in [false, true] {
            for fit in [false, true] {
                var parent = try ExactJSON(data: parentRequest.configuration)
                parent["composition"]["read"] = .bool(read)
                parent["compiler"]["composition_seed"] = .string("9")
                if fit { parent["compiler"]["host"]["canvas_fit"] = .string("contain") }
                let child = try bootstrap.request(inputMode: "ddl", source: "place a circle.", description: "a circle", language: "en",
                    catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: settings,
                    parentWorkID: "parent", derivationKind: "ddl_edit", savedConfiguration: parent.data,
                    parentCompositionSeed: "9", parentCatalogID: "default", parentColorMap: try ExactJSON(data: parentRequest.renderOptions)["resolved_color_map"].data)
                let old = try ExactJSON(data: child.configuration)
                let options = try ExactJSON(data: parentRequest.renderOptions)
                let input: ExactJSON = .object(["action": .string("pipeline_manifest"), "kind": .string("ddl"), "language": .string("en"),
                    "canvas_format_id": .string("square"), "catalog": .object(["id": .string("default"), "mode": .string("fixed")]),
                    "render_seed": .string("42"), "composition_read": .bool(read), "route": .string("stages"), "reads_images": .bool(false),
                    "parent": .object(["config": parent, "composition_seed": .string("9"), "catalog_id": .string("default"), "color_map": options["resolved_color_map"]])])
                let answer = try PipelineDefaults.call(input)
                let a = try JSONSerialization.jsonObject(with: old.data), b = try JSONSerialization.jsonObject(with: answer["config"].data)
                let changed = differences(a, b, path: "")
                print("MANIFEST_AUDIT fork read=\(read) fit=\(fit): \(changed.count) \(changed.joined(separator: ", "))")
                XCTAssertTrue(changed.isEmpty, "Candidate disagrees with core: \(changed)")
                let previous = try XCTUnwrap(baseline["fork-read-\(read)-fit-\(fit)"])
                let fromBaseline = differences(previous, a, path: "")
                print("MANIFEST_CANDIDATE fork read=\(read) fit=\(fit): \(fromBaseline.count) \(fromBaseline.joined(separator: ", "))")
                XCTAssertEqual(fromBaseline, ["/compiler/composition_seed"])
                if fit {
                    var paper = try ExactJSON(data: JSONSerialization.data(withJSONObject: previous))
                    var host = try XCTUnwrap(paper["compiler"]["host"].object)
                    // The baseline drawEditedDDL(..., fit: .paper) removes this key.
                    host.removeValue(forKey: "canvas_fit")
                    paper["compiler"]["host"] = .object(host)
                    let oldPaper = try JSONSerialization.jsonObject(with: paper.data)
                    let paperChild = try bootstrap.request(inputMode: "ddl", source: "place a circle.", description: "a circle", language: "en",
                        catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: settings,
                        parentWorkID: "parent", derivationKind: "ddl_edit", savedConfiguration: parent.data,
                        canvasFit: "none", parentCompositionSeed: "9", parentCatalogID: "default", parentColorMap: options["resolved_color_map"].data)
                    let currentPaper = try JSONSerialization.jsonObject(with: paperChild.configuration)
                    let paperDiff = differences(oldPaper, currentPaper, path: "")
                    print("MANIFEST_PAPER_AUDIT fork read=\(read): \(paperDiff.count) \(paperDiff.joined(separator: ", "))")
                    XCTAssertEqual(paperDiff, ["/compiler/composition_seed"])
                    XCTAssertNil(try ExactJSON(data: paperChild.configuration)["compiler"]["host"].object?["canvas_fit"])
                    let inheritedDiff = differences(oldPaper, a, path: "")
                    print("MANIFEST_NO_QUESTION fork read=\(read): \(inheritedDiff.count) \(inheritedDiff.joined(separator: ", "))")
                    XCTAssertEqual(inheritedDiff, ["/compiler/composition_seed", "/compiler/host/canvas_fit"])
                    let auto = try bootstrap.request(inputMode: "description", source: "", description: "a circle", language: "en",
                        catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: settings,
                        parentWorkID: "parent", derivationKind: "description_edit", catalogMode: "auto", savedConfiguration: parent.data,
                        canvasFit: "none", parentCompositionSeed: "9", parentCatalogID: "default", parentColorMap: options["resolved_color_map"].data)
                    let autoConfig = try ExactJSON(data: auto.configuration)
                    XCTAssertNil(autoConfig["compiler"]["host"].object?["canvas_fit"])
                    XCTAssertTrue(try XCTUnwrap(autoConfig["catalogs"].array).allSatisfy { $0["resolved"].object?["canvas_fit"] == nil })
                }
            }
        }
    }
}
