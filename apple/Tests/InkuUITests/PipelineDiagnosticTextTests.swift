import XCTest
import InkuHost
import InkuCore
@testable import InkuUI

@MainActor final class PipelineDiagnosticTextTests: XCTestCase {
    func testClosedPathDiagnostics() {
        let display = DisplaySettings()
        for (language, phrase) in [("ja", "幅を書かず始点に戻る線"), ("en", "returns to its start without a specified width")] {
            display.preferences.language = language
            for key in ["unsupported_surface_without_face", "unsupported_surface_brushmarks", "unsupported_process", "unsupported_surface_fineness", "unsupported_surface_underlayer"] {
                XCTAssertTrue(display.webCopy("diagnosticReason.\(key)", "").contains(phrase), key)
            }
        }
    }
    func testLegacyPluginDiagnosticsObjectMatchesArray() {
        let array = #"{"plugin_diagnostics":[{"start_byte":1,"end_byte":3,"reason":"unknown"}],"upstream_diagnostics":[{"span":{"start_byte":1,"end_byte":3}}]}"#
        let legacy = #"{"plugin_diagnostics":{"schema":"inku.plugin-diagnostics.v1","plugins":[{"start_byte":1,"end_byte":3,"reason":"unknown"}]},"upstream_diagnostics":[{"span":{"start_byte":1,"end_byte":3}}]}"#
        let current = PipelineDiagnosticText.entries(array)
        let older = PipelineDiagnosticText.entries(legacy)
        XCTAssertEqual(current.count, 1)
        XCTAssertEqual(older.count, 1)
        XCTAssertEqual(current.first?.channel, "plugin")
        XCTAssertEqual(older.first?.channel, "plugin")
        XCTAssertEqual(current.first?.value, older.first?.value)
    }
    func testOrderAndPluginExplanationsAndExecutionOmissions() {
        let raw = #"{"plugin_diagnostics":[{"start_byte":1,"end_byte":3}],"catalog_diagnostics":[{}],"upstream_diagnostics":[{"span":{"start_byte":1,"end_byte":3}},{"span":{"start_byte":4,"end_byte":6}}],"downstream_diagnostics":[{}],"resource_omissions":[{}],"relation_omissions":[{}],"render_diagnostics":{"diagnostics":[{}]},"resource_execution":{"omissions":[{}],"relation_omissions":[{}]},"render_warnings":[{}]}"#
        let entries = PipelineDiagnosticText.entries(raw)
        XCTAssertEqual(entries.map(\.channel), ["plugin", "catalog", "upstream", "downstream", "resource", "relation", "render", "resource", "relation", "warning"])
        XCTAssertEqual(entries[2].value["span"]["start_byte"].number, "4")
    }
    func testResourceOmissionAndPartialExecution() throws {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        let value = try ExactJSON(data: Data(#"{"cause":{"reason":{"kind":"budget_exceeded","value":{"dimension":"logical_objects","required":6945,"maximum":400}}},"owner":{"kind":"source_instruction","value":{"source_instruction_index":0}}}"#.utf8))
        XCTAssertEqual(PipelineDiagnosticText.format(value, channel: "resource", display: display), "原文の指示 1 の箇所。 描画対象の数は 6945 必要でしたが、上限は 400 でした。 原文の指示 1 を省略しました。 ほかの部分の描画は続けました。")
        let missing = try ExactJSON(data: Data(#"{"reason":{"kind":"missing_entity_head"},"span":{"start_byte":0,"end_byte":9}}"#.utf8))
        let text = PipelineDiagnosticText.format(missing, channel: "upstream", display: display)
        XCTAssertTrue(text.hasPrefix("原文のバイト位置 0〜9。"))
        XCTAssertTrue(text.contains("面・道具・揺らぎの語だけでは描けません。"))
    }
    func testRenderWarningsOfTheMakingProcessesHaveTextsOfTheirOwn() throws {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        let kept = try ExactJSON(data: Data(#"{"kind":"process_scrape_kept","instruction_index":0,"reason":"bytes"}"#.utf8))
        XCTAssertEqual(PipelineDiagnosticText.format(kept, channel: "warning", display: display), "書き出しが重すぎるため、削り跡の物を1つ削らずに描きました。")
        let reserveKept = try ExactJSON(data: Data(#"{"kind":"process_reserve_kept","instruction_index":1,"reason":"work"}"#.utf8))
        XCTAssertEqual(PipelineDiagnosticText.format(reserveKept, channel: "warning", display: display), "書き出しが重すぎるため、塗り残しの穴を開けずに物を描きました。")
        let unknown = try ExactJSON(data: Data(#"{"kind":"process_future"}"#.utf8))
        XCTAssertTrue(PipelineDiagnosticText.format(unknown, channel: "warning", display: display).contains("process_future"))
    }

    func testScoreWarningsMatchSharedNoticeKindsAndWebCopy() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        let fixture = try JSONDecoder().decode([String].self, from: Data(contentsOf: root.appendingPathComponent("fixtures/render-notice-kinds.json")))
        XCTAssertEqual(PipelineDiagnosticText.renderNoticeKinds, Set(fixture))
        let raw = #"{"render_warnings":[{"kind":"newer_score_version","name":"0.99.0"},{"kind":"unsupported_score_version","name":"unknown"},{"kind":"score_version_mismatch","name":"0.1.0"},{"kind":"invalid_color","name":"red"}]}"#
        let entries = PipelineDiagnosticText.entries(raw)
        XCTAssertEqual(PipelineDiagnosticText.renderNotices(entries), ["newer_score_version", "unsupported_score_version"])
        XCTAssertTrue(PipelineDiagnosticText.renderNotices([("upstream", entries[0].value)]).isEmpty)
        let display = DisplaySettings()
        for (language, newerNotice, unsupportedNotice, newer, unsupported, mismatch) in [
            ("ja", "このアプリより新しい版の作品です。一部を省いて描きました。アプリを更新してください。", "このアプリが知らない版の作品です。読めた部分だけで描きました。", "この作品は、このアプリが読める最新より新しい版（Score 0.99.0）で保存されています。読めない部分は省いて描いたため、元の絵と違って見えることがあります。アプリを更新すると正しく描けます。", "この作品の Score の版（unknown）は、このアプリが知らない版です。読めた部分だけで描いたため、元の絵と違って見えることがあります。", "この作品は、記された Score の版（0.1.0）より新しい欄を使っています。そのまま描きました。"),
            ("en", "A newer version of this work than this app reads. Some parts were left out. Update the app.", "A version of this work this app does not know. Only the readable parts were drawn.", "This work was saved in a newer Score version (0.99.0) than this app reads. Parts it cannot read were left out, so it may look different from the original. Update the app to draw it correctly.", "This work's Score version (unknown) is not one this app knows. It was drawn from the parts that could be read, so it may look different from the original.", "This work uses fields newer than its stated Score version (0.1.0). It was drawn as is.")
        ] {
            display.preferences.language = language
            XCTAssertEqual(display.webCopy("diagnosticNotice.newer_score_version", ""), newerNotice)
            XCTAssertEqual(display.webCopy("diagnosticNotice.unsupported_score_version", ""), unsupportedNotice)
            XCTAssertEqual(PipelineDiagnosticText.format(entries[2].value, channel: "warning", display: display), mismatch)
            XCTAssertEqual(PipelineDiagnosticText.format(entries[0].value, channel: "warning", display: display), newer)
            XCTAssertEqual(PipelineDiagnosticText.format(entries[1].value, channel: "warning", display: display), unsupported)
        }
    }

    func testScoreNoticeLocationDependsOnPhoneLayout() {
        let raw = #"{"render_warnings":[{"kind":"newer_score_version"},{"kind":"unsupported_score_version"},{"kind":"score_version_mismatch"}]}"#
        let expected = ["newer_score_version", "unsupported_score_version"]
        XCTAssertEqual(RenderNoticeLayout.codes(raw: raw, phone: true, location: .canvas), expected)
        XCTAssertEqual(RenderNoticeLayout.codes(raw: raw, phone: true, location: .diagnostics), [])
        XCTAssertEqual(RenderNoticeLayout.codes(raw: raw, phone: false, location: .canvas), [])
        XCTAssertEqual(RenderNoticeLayout.codes(raw: raw, phone: false, location: .diagnostics), expected)
        XCTAssertEqual(RenderNoticeLayout.codes(raw: "", phone: true, location: .canvas), [])
    }

    func testNewerSavedScoreRenderProducesNoticeWithoutProvider() throws {
        let request = ##"{"request":{"score":{"version":"0.31.0","instructions":[{"primitive":"circle","center":[0.3,0.3],"radius":0.15,"color":"red","glow":0.5}],"fill_clusters":[{"x":1}],"render_seed":7},"options":{"resolved_color_map":{"red":"#a2342a","blue":"#2c3e91","black":"#111111"},"catalog_id":null,"canvas":{"width":1000.0,"height":1000.0},"canvas_aspect_id":"square","svg_profile":"display","render_seed":7,"composition_seed":7,"wild":false,"error_policy":"omit_and_continue"}},"hard_policy":{"identity":"shipping-v1","budget":{"maximum":{"anchor_instances":400,"fill_instances":400,"logical_objects":400,"maximum_per_template_primitive_marks":240,"maximum_resolved_count":2000,"object_templates":64,"placement_instances":400,"primitive_marks":400,"template_nodes":400,"transform_instances":400}}},"operational_budget":{"maximum":{"anchor_instances":400,"fill_instances":400,"logical_objects":400,"maximum_per_template_primitive_marks":240,"maximum_resolved_count":2000,"object_templates":64,"placement_instances":400,"primitive_marks":400,"template_nodes":400,"transform_instances":400}},"clip":{"max_flattened_points":"200000","max_nodes":"50000","max_output_vertices":"200000","max_path_elements":"200000","max_work":"10000000","tolerance_pixels":0.1}}"##
        let result = InkuCore.renderSavedSvgLimited(Data(request.utf8), maxSvgBytes: 32 << 20)
        XCTAssertTrue(result.svg?.contains("<svg") == true)
        let answer = try ExactJSON(data: result.json)
        let warnings = try XCTUnwrap(answer["metadata"]["render_warnings"].array)
        XCTAssertEqual(warnings.first?["kind"].string, "newer_score_version")
        let diagnostics = ExactJSON.object(["render_warnings": .array(warnings)])
        let entries = PipelineDiagnosticText.entries(String(decoding: diagnostics.data, as: UTF8.self))
        XCTAssertEqual(PipelineDiagnosticText.renderNotices(entries), ["newer_score_version"])
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertTrue(PipelineDiagnosticText.format(entries[0].value, channel: "warning", display: display).contains("0.31.0"))
        XCTAssertEqual(display.webCopy("diagnosticNotice.newer_score_version", ""), "このアプリより新しい版の作品です。一部を省いて描きました。アプリを更新してください。")
    }
}
