import Foundation
import XCTest
@testable import InkuHost

final class LegacyDDLImportTests: XCTestCase {
    func testImportedNamesFollowDDLBodyWhenFileLanguageDiffers() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let bytes = try Data(contentsOf: root.appendingPathComponent("persistence/fixtures/plugin-work-cases.json"))
        let fixture = try XCTUnwrap(JSONSerialization.jsonObject(with: bytes) as? [String: Any])
        let rows = try XCTUnwrap(fixture["cases"] as? [[String: Any]])
        let row = try XCTUnwrap(rows.first { $0["id"] as? String == "import-name-uses-ddl-language" })
        let request = try XCTUnwrap(row["request"] as? [String: Any])
        let text = try XCTUnwrap(request["text"] as? String)
        let parsed = try DDLPackageImport.parse(Data(text.utf8))
        XCTAssertEqual(parsed.language, "ja")
        XCTAssertEqual(parsed.source, "Draw a circle.")
        XCTAssertEqual(parsed.names, ["{young leaves}"])
    }

    func testLegacyHistoryAndExpandedOnlyPackageUseCoreSource() throws {
        for schema in ["inku.history_item", "inku.ddl-export.v2"] {
            let input: ExactJSON = .object(["schema": .string(schema), "saijiki": .string("inku.saijiki.v4"),
                "ddl": .string(" \n"), "expanded_ddl": .string("draw a line."), "plugins": .array([])])
            let parsed = try DDLPackageImport.parse(input.data)
            XCTAssertEqual(parsed.source, "draw a line.", schema)
            XCTAssertEqual(parsed.ddlSourceOrigin, "legacy_expanded", schema)
        }
        let preferred: ExactJSON = .object(["schema": .string("inku.history_item"), "saijiki": .string("inku.saijiki.v4"),
            "ddl": .string("write a circle."), "expanded_ddl": .string("draw a line."), "plugins": .array([])])
        let parsed = try DDLPackageImport.parse(preferred.data)
        XCTAssertEqual(parsed.source, "write a circle.")
        XCTAssertNil(parsed.ddlSourceOrigin)
        let noBody: ExactJSON = .object(["schema": .string("inku.ddl-export.v2"), "saijiki": .string("inku.saijiki.v4"), "ddl": .null])
        let empty = try DDLPackageImport.parse(noBody.data)
        XCTAssertTrue(empty.sourceIsNull)
        XCTAssertEqual(empty.source, "")
    }
}
