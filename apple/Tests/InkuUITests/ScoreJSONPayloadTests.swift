import XCTest
import InkuHost
import InkuPersistence
@testable import InkuUI

/// The Score (JSON) tab as Web's `scoreJsonPayload` (2026-12-07): the work's facts in Web's order, then `score`;
/// a fact the work has not recorded is left out.
final class ScoreJSONPayloadTests: XCTestCase {
    func testTheWrapperNamesTheFactsInWebOrderAndEndsWithTheScore() throws {
        var work = SavedWork(id: "w", at: 1, input: "a", score: #"{"b":1,"a":[true]}"#, svg: "",
                             elapsedMS: 1200, stage1Model: "m1", stage2Model: "m2", renderEngineVersion: "9",
                             renderColorMap: ##"{"x":"#000000"}"##, renderCanvasAspectRatio: 1.5,
                             renderSeed: "18446744073709551615", instructionLangResolved: "ja", renderHash: "rh")
        work.renderPlatform = "apple-macos"; work.renderBuildNumber = "608"
        let facts = ScoreJSONPayload.Facts(uiLanguage: "en", tokensIn: 10, tokensOut: 20, derivationKind: "replay",
                                           derivationMetadataJSON: #"{"stage1_language":"en"}"#)
        let keys = ScoreJSONPayload.fields(work, facts: facts).map(\.0)
        XCTAssertEqual(keys, ["stage1_model", "stage2_model", "render_platform", "render_build_number", "render_engine_version",
                              "render_canvas_aspect_ratio", "instruction_lang_resolved", "stage1_instruction_lang",
                              "stage2_instruction_lang", "ui_lang", "render_hash", "render_color_map", "render_seed",
                              "elapsed_ms", "tokens_in", "tokens_out", "derivation_kind", "derivation_metadata"])
        let text = ScoreJSONPayload.text(work, facts: facts)
        let parsed = try ExactJSON(data: Data(text.utf8))
        XCTAssertEqual(parsed["render_platform"].string, "apple-macos")
        XCTAssertEqual(parsed["render_build_number"].string, "608", "the build is text")
        XCTAssertEqual(parsed["stage1_instruction_lang"].string, "en")
        XCTAssertEqual(parsed["stage2_instruction_lang"].string, "ja")
        XCTAssertEqual(parsed["render_color_map"]["x"].string, "#000000")
        XCTAssertEqual(parsed["tokens_in"].number, "10")
        XCTAssertEqual(parsed["score"], try ExactJSON(data: Data(work.score.utf8)))
        XCTAssertTrue(text.hasPrefix("{\n  \"stage1_model\" : \"m1\",\n  \"stage2_model\" : \"m2\",\n  \"render_platform\" : \"apple-macos\",\n  \"render_build_number\" : \"608\",\n"))
        XCTAssertTrue(text.hasSuffix("  \"score\" : {\n    \"a\" : [\n      true\n    ],\n    \"b\" : 1\n  }\n}"))
    }

    func testAnUnrecordedDeviceAndBuildAreLeftOut() throws {
        let work = SavedWork(id: "w", at: 1, input: "a", score: "{}", svg: "")
        let parsed = try ExactJSON(data: Data(ScoreJSONPayload.text(work, facts: .init()).utf8))
        XCTAssertNil(parsed.object?["render_platform"])
        XCTAssertNil(parsed.object?["render_build_number"])
        XCTAssertNil(parsed.object?["derivation_kind"])
        XCTAssertEqual(parsed["elapsed_ms"], .null)
        XCTAssertEqual(parsed["stage1_instruction_lang"], .null)
        XCTAssertEqual(parsed["score"], .object([:]))
    }

    func testTheBuildIsShownWithItsDeviceAsWebDoes() {
        XCTAssertEqual(RenderBuild.text(platform: "apple-macos", build: "608"), "608 (apple-macos)")
        XCTAssertEqual(RenderBuild.text(platform: "apple-ios", build: nil), "apple-ios")
        XCTAssertEqual(RenderBuild.text(platform: nil, build: "1490"), "1490")
        XCTAssertEqual(RenderBuild.text(platform: nil, build: nil), "")
    }
}
