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

    /// The seed alone picks this catalog's bright vermilion; 「真っ赤」 fixes the red, and a child of the work keeps it.
    func testOutrightWordsFixThePaintAndAnEditedChildKeepsIt() throws {
        let bootstrap = try Bootstrap()
        let settings = HostSettings()
        func red(_ request: GenerationRequest) throws -> [ExactJSON]? {
            try ExactJSON(data: request.configuration)["compiler"]["host"]["palette"]["observations"].array?
                .first { $0["abstract_color"].string == "red" }?["concrete_rgb"].array
        }
        func described(_ description: String) throws -> GenerationRequest {
            try bootstrap.request(inputMode: "description", source: "", description: description, language: "ja",
                catalogID: "ink_porcelain", canvasID: "square", seed: "2", wild: false, settings: settings)
        }
        let vermilion: [ExactJSON] = [.integer(255), .integer(77), .integer(0)]
        let cinnabar: [ExactJSON] = [.integer(201), .integer(31), .integer(36)]
        let porcelain: [ExactJSON] = [.integer(0), .integer(87), .integer(168)]
        XCTAssertEqual(try red(described("赤い丸")), vermilion)
        let named = try described("真っ赤な丸")
        XCTAssertEqual(try red(named), cinnabar)
        let map = try ExactJSON(data: named.renderOptions)["resolved_color_map"]
        XCTAssertEqual(map["recolor:#ff4d00"].string, "#c91f24")
        func child(catalog: String, colors: ExactJSON) throws -> GenerationRequest {
            try bootstrap.request(inputMode: "ddl", source: "大きな赤い円を置く。", description: "真っ赤な丸", language: "ja",
                catalogID: catalog, canvasID: "square", seed: "2", wild: false, settings: settings,
                parentWorkID: "parent", derivationKind: "ddl_edit", savedConfiguration: named.configuration,
                parentCatalogID: "ink_porcelain", parentColorMap: colors.data, parentRenderOptions: named.renderOptions)
        }
        let edited = try child(catalog: "ink_porcelain", colors: map)
        XCTAssertEqual(try red(edited), cinnabar)
        XCTAssertEqual(try ExactJSON(data: edited.renderOptions)["resolved_color_map"], map)
        // A changed color arrangement lives in the same entries, and another catalog takes none of them.
        var arranged = map
        arranged["recolor:#c91f24"] = .string("#0057a8"); arranged["recolor:#ff4d00"] = .string("#0057a8")
        XCTAssertEqual(try red(child(catalog: "ink_porcelain", colors: arranged)), porcelain)
        let moved = try ExactJSON(data: child(catalog: "default", colors: arranged).renderOptions)["resolved_color_map"]
        XCTAssertNil(moved["recolor:#c91f24"].string)
        // The words choose again among the new catalog's paints.
        XCTAssertEqual(moved["recolor:#7c2f26"].string, "#a2342a")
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
