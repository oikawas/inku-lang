import Foundation
import InkuHost
import XCTest
@testable import InkuUI

@MainActor final class PluginWorkAdapterTests: XCTestCase {
    private var root: URL {
        var path = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { path.deleteLastPathComponent() }
        return path
    }
    func testImportedDiagnosticsAndSavedPicturePolicy() throws {
        let bootstrap = try Bootstrap()
        let fixture = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("persistence/fixtures/plugin-work-host-catalog.json")))
        let package = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-ddl/assets/nature-leaves-v2/package.json")))
        let original = try XCTUnwrap(package["words"].array?.first?["definition"])
        for row in try XCTUnwrap(fixture["cases"].array) {
            var definition = original
            definition["version"] = row["input"]["version"]
            for (key, value) in row["input"]["definition_changes"].object ?? [:] { definition[key] = value }
            let catalog = try bootstrap.macroCatalogValue(language: "en", importedPlugins: [.init(definition: definition, note: "")])
            XCTAssertEqual(catalog["diagnostics"], row["expected"]["diagnostics"], row["id"].string ?? "")
        }
        let contexts = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("persistence/fixtures/plugin-work-host-context.json")))
        var stored = contexts["base"]["context"]
        let matching = try bootstrap.pluginWorkContext(language: "ja", settings: .init(), kind: "saved", bytes: stored.data)
        XCTAssertEqual(matching["pictures_allowed"]["Nature.YoungLeaves"].bool, true)
        var document = stored["document"], locks = try XCTUnwrap(document["macro_locks"].array)
        locks[0]["digest"] = .string("sha256:" + String(repeating: "0", count: 64))
        document["macro_locks"] = .array(locks); stored["document"] = document
        let changed = try bootstrap.pluginWorkContext(language: "ja", settings: .init(), kind: "saved", bytes: stored.data)
        XCTAssertEqual(changed["pictures_allowed"]["Nature.YoungLeaves"].bool, false)
    }
}
