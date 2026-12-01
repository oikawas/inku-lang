import Foundation
import XCTest
import InkuCore
@testable import InkuHost

final class PluginDiagnosticNamesTests: XCTestCase {
    private func fixture() throws -> ExactJSON {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let data = try Data(contentsOf: root.appendingPathComponent("persistence/fixtures/d3b-row-cases.json"))
        let cases = try XCTUnwrap(ExactJSON(data: data)["cases"].array)
        return try XCTUnwrap(cases.first { $0["id"].string == "greek-name-missing-lock" })["request"]
    }

    private var installed: [PluginDiagnosticName] {
        [.init(name: "ΟΣ", qualifiedName: "Installed.Hidden", enabled: false)]
    }

    func testSaveRenderedPluginContextDiagnosesDisabledInstalledName() throws {
        var request = try fixture()
        request["snapshot"]["config"]["definitions"] = .array([])
        let document = request["snapshot"]["document"]
        request["row_input"]["plugin_context"] = SavedPresentation.pluginContext(document: document,
            disabled: ["Installed.Hidden"], enabled: ["Other.Enabled"], names: installed)
        XCTAssertEqual(request["row_input"]["plugin_context"]["enabled"], .array([.string("Other.Enabled")]))
        let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
        XCTAssertEqual(answer["outcome"].string, "ok")
        let diagnostic = try XCTUnwrap(answer["row_facts"]["pipeline_diagnostics"]["plugin_diagnostics"].array?.first)
        XCTAssertEqual(diagnostic["name"].string, "{ΟΣ}")
        XCTAssertEqual(diagnostic["reason"].string, "plugin_disabled")
    }

    func testDerivedPresentationDiagnosesDisabledInstalledName() throws {
        var request = try fixture()
        request["snapshot"]["config"]["definitions"] = .array([])
        let snapshot = request["snapshot"]
        let presentation = try SavedPresentation.capture(delivery: snapshot["delivery"],
            rendered: .object(["metadata": request["row_input"]["render_metadata"]]),
            prompts: nil, events: Data("[]".utf8), configuration: snapshot["config"], document: snapshot["document"],
            disabledPluginNames: ["Installed.Hidden"], enabledPluginNames: ["Other.Enabled"], pluginNames: installed)
        let diagnostic = try XCTUnwrap(presentation["diagnostics"]["plugin_diagnostics"].array?.first)
        XCTAssertEqual(diagnostic["name"].string, "{ΟΣ}")
        XCTAssertEqual(diagnostic["reason"].string, "plugin_disabled")
    }
}
