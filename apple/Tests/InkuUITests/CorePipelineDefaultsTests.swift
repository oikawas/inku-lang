import Foundation
import InkuHost
import XCTest
@testable import InkuUI

final class CorePipelineDefaultsTests: XCTestCase {
    func testRetiredCatalogParentUsesSavedMapOrDefault() throws {
        let bootstrap = try Bootstrap()
        let settings = HostSettings()
        let original = try bootstrap.request(inputMode: "description", source: "", description: "circle", language: "en",
            catalogID: "default", canvasID: "square", seed: "41", wild: false, settings: settings)
        var parent = try ExactJSON(data: original.configuration)
        parent["compiler"]["host"]["resolved_catalog_id"] = .string("desert_mineral")
        let recordedMap = try ExactJSON(data: original.renderOptions)["resolved_color_map"]
        for saved in [true, false] {
            let child = try bootstrap.request(inputMode: "ddl", source: "place a circle.", description: "circle", language: "en",
                catalogID: "desert_mineral", canvasID: "square", seed: "42", wild: false, settings: settings,
                parentWorkID: "parent", derivationKind: "ddl_edit", savedConfiguration: parent.data,
                parentCatalogID: "desert_mineral", parentColorMap: saved ? recordedMap.data : nil)
            let options = try ExactJSON(data: child.renderOptions)
            XCTAssertEqual(options["catalog_id"].string, saved ? "desert_mineral" : "default")
            if saved { XCTAssertEqual(options["resolved_color_map"], recordedMap) }
        }
    }

    func testTemplateConfigUsesCoreNumbers() throws {
        XCTAssertEqual(PipelineDefaults.value["answer_tokens"]["image_max_tokens"], .integer(16384))
        let values = try Bootstrap().drawingLimitDefinition.bytesPerMark
        XCTAssertEqual(values["technical_pen"], 161)
        XCTAssertEqual(values.values.min(), 161)
        XCTAssertEqual(values.values.max(), 8664)
        XCTAssertEqual(values["chalk"], 896)
        XCTAssertEqual(values["painting_knife"], 8664)
    }
}
