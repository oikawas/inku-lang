import Foundation
import InkuCore
import XCTest
@testable import InkuHost

final class PluginWorkFixtureTests: XCTestCase {
    private var root: URL {
        var path = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { path.deleteLastPathComponent() }
        return path
    }
    private func read(_ path: String) throws -> [String: Any] {
        try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent(path))) as? [String: Any])
    }
    private func ask(_ request: [String: Any]) throws -> [String: Any] {
        let bytes = try JSONSerialization.data(withJSONObject: request, options: [.fragmentsAllowed])
        let exact = try ExactJSON(data: bytes)
        let raw = try ExactJSON(data: InkuCore.savedWork(exact.data))
        if raw["outcome"].string == "ok" { XCTAssertEqual(try PluginWorkCore.call(exact), raw) }
        return try XCTUnwrap(JSONSerialization.jsonObject(with: raw.data) as? [String: Any])
    }
    private func pointer(_ path: String, in value: Any) -> Any? {
        path.split(separator: "/").reduce(Optional(value)) { current, part in
            guard let value = current else { return nil }
            if let object = value as? [String: Any] { return object[String(part)] }
            if let array = value as? [Any], let index = Int(part), array.indices.contains(index) { return array[index] }
            return nil
        }
    }
    private func equal(_ actual: Any?, _ expected: Any?, _ message: String) {
        XCTAssertEqual(actual as? NSObject, expected as? NSObject, message)
    }
    func testSharedPluginWorkFixtures() throws {
        let simple = try read("persistence/fixtures/plugin-work-cases.json")
        let cases = try XCTUnwrap(simple["cases"] as? [[String: Any]])
        XCTAssertFalse(cases.isEmpty)
        for row in cases {
            let answer = try ask(try XCTUnwrap(row["request"] as? [String: Any]))
            for (path, expected) in try XCTUnwrap(row["at"] as? [String: Any]) {
                equal(pointer(path, in: answer), expected, "\(row["id"] ?? "") \(path)")
            }
            if row["round_trip"] as? Bool == true {
                let file = try XCTUnwrap(answer["file"] as? [String: Any])
                let parsed = try DDLPackageImport.parse(JSONSerialization.data(withJSONObject: file))
                XCTAssertTrue(parsed.sourceIsNull, "\(row["id"] ?? "")")
                XCTAssertEqual(parsed.ddlSourceOrigin, file["ddl_source_origin"] as? String, "\(row["id"] ?? "")")
                if (row["request"] as? [String: Any])?["ddl_source_origin"] is NSNull {
                    XCTAssertNil(file["ddl_source_origin"])
                }
            }
        }
        let exports = try XCTUnwrap(try read("persistence/fixtures/plugin-work-host-export.json")["cases"] as? [[String: Any]])
        XCTAssertFalse(exports.isEmpty)
        for row in exports {
            let answer = try ask(try XCTUnwrap(row["request"] as? [String: Any]))
            equal(answer["file"], row["expected_file"], "export \(row["id"] ?? "")")
        }
        let contexts = try read("persistence/fixtures/plugin-work-host-context.json")
        let base = try XCTUnwrap(contexts["base"] as? [String: Any])
        let rows = try XCTUnwrap(contexts["cases"] as? [[String: Any]])
        XCTAssertFalse(rows.isEmpty)
        for row in rows {
            let kind = try XCTUnwrap(row["work_kind"] as? String)
            var context = try XCTUnwrap(base["context"] as? [String: Any])
            if let digest = row["lock_digest"] as? String {
                var document = try XCTUnwrap(context["document"] as? [String: Any])
                var locks = try XCTUnwrap(document["macro_locks"] as? [[String: Any]])
                locks[0]["digest"] = digest; document["macro_locks"] = locks; context["document"] = document
            }
            let contextText = String(decoding: try JSONSerialization.data(withJSONObject: context), as: UTF8.self)
            var request: [String: Any] = ["action": "work_plugin_context", "work_kind": kind, "language": "ja", "disabled_packages": row["disabled_packages"] ?? []]
            request[kind == "execution" ? "snapshot_bytes" : kind == "legacy" ? "legacy_bytes" : "context_bytes"] = kind == "legacy" ? "{\"metadata\":{}}" : contextText
            if let drawKind = row["draw_kind"] { request["draw_kind"] = drawKind }
            if kind == "legacy" || row["draw_kind"] as? String == "description" { request["manifest"] = base["manifest"] }
            var expected = try XCTUnwrap(base["expected"] as? [String: Any])
            expected.merge(try XCTUnwrap(row["expected_overrides"] as? [String: Any])) { _, new in new }
            let answer = try ask(request)
            for (key, value) in expected { equal(answer[key], value, "\(row["id"] ?? "") \(key)") }
        }
        let catalog = try XCTUnwrap(try read("persistence/fixtures/plugin-work-host-catalog.json")["cases"] as? [[String: Any]])
        XCTAssertFalse(catalog.isEmpty)
        let package = try read("core/crates/inku-ddl/assets/nature-leaves-v2/package.json")
        let original = try XCTUnwrap((package["words"] as? [[String: Any]])?.first?["definition"] as? [String: Any])
        for row in catalog {
            let input = try XCTUnwrap(row["input"] as? [String: Any]), expected = try XCTUnwrap(row["expected"] as? [String: Any])
            var definition = original; definition["version"] = input["version"]
            definition.merge(input["definition_changes"] as? [String: Any] ?? [:]) { _, new in new }
            let request: [String: Any] = ["action": "work_plugin_context", "work_kind": "new", "language": "en", "manifest": base["manifest"]!, "imported": [["definition": definition, "note": ""]]]
            let answer = try ask(request)
            equal(answer["diagnostics"], expected["diagnostics"], "catalog \(row["id"] ?? "")")
            equal((answer["summaries"] as? [Any])?.first, expected["summary"], "catalog summary")
            equal((answer["locks"] as? [[String: Any]])?.first?["qualified_name"], expected["qualified_name"], "catalog lock")
        }
    }
}
