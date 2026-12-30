import XCTest
import InkuHost
@testable import InkuUI

@MainActor final class ReadDrawPresentationTests: XCTestCase {
    func testCardShowsReviewReasonAndMotifInRecordedOrder() {
        let display = DisplaySettings()
        let view = ReadDrawInfoView(record: .null, display: display)
        let card = ExactJSON.object([
            "law": .string("C4"), "built": .bool(false), "reason": .string("rewritten_in_review"),
            "motif": .array([
                .object(["thing": .number("3"), "text": .string("一つ目の文。")]),
                .object(["thing": .number("1"), "text": .string("二つ目の文。")])
            ])
        ])
        display.preferences.language = "ja"
        XCTAssertEqual(view.card(card), "C4 · 作らなかった（見直しで描き手が書き直した） · 一つ目の文。 二つ目の文。")
        display.preferences.language = "en"
        XCTAssertEqual(view.card(card), "C4 · not built (rewritten in review) · 一つ目の文。 二つ目の文。")
    }

    func testCardKeepsStringMotifAndOmitsEmptyMotifs() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        let view = ReadDrawInfoView(record: .null, display: display)
        let built = ExactJSON.object(["law": .string("C1"), "built": .bool(true), "motif": .string("波を重ねる。")])
        XCTAssertEqual(view.card(built), "C1 · 作った · 波を重ねる。")
        var fields: [String: ExactJSON] = ["law": .string("C4"), "built": .bool(false), "reason": .string("other_reason")]
        for motif: ExactJSON? in [nil, .null, .string(""), .array([])] {
            fields["motif"] = motif
            XCTAssertEqual(view.card(.object(fields)), "C4 · 作らなかった（other_reason）")
        }
    }

    func testModelDisplayNamesUseCoreAndKeepEmptyPlaceholder() {
        let app = AppModel()
        XCTAssertEqual(app.modelDisplayName("chatgpt:gpt-6.1-sol"), "SIWC / gpt-6.1-sol")
        XCTAssertEqual(app.modelDisplayName("anthropic:claude-opus-4-7"), "Claude API / claude-opus-4-7")
        XCTAssertEqual(app.modelDisplayName("", empty: "選択してください"), "選択してください")
        XCTAssertEqual(app.modelDisplayName(nil), "")
    }
    func testJournalUsesCurrentActionAndNotAnEarlierAttempt() throws {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        let report = ExactJSON.object(["provider_attempt": .object(["action": .string("compose_description"),
            "attempt": .number("2"), "max_attempts": .number("4"), "asked_again": .bool(true)])]).data
        let attempt = try XCTUnwrap(ProviderProgressSnapshot.start(executionID: "run", report: report, beganAt: Date(), deadline: Date(), models: nil, comparison: false, previous: nil))
        func current(_ action: String, kind: String = "provider") -> ExactJSON {
            .object(["kind": .string(kind), "action": .string(action)])
        }
        XCTAssertEqual(RunJournalView.currentLabel(current("compose_description"), label: "batch", attempt: attempt, display: display), "構図と法則を決め直しています…")
        XCTAssertEqual(RunJournalView.currentLabel(current("write_description_ddl"), label: "batch", attempt: attempt, display: display), "指示書を書いています…")
        XCTAssertEqual(RunJournalView.currentLabel(current("select_description_catalog"), label: "batch", attempt: attempt, display: display), "色カタログ…")
        XCTAssertEqual(RunJournalView.currentLabel(current("draw_image_review", kind: "local"), label: "batch", attempt: attempt, display: display), "見比べ用に描いています…")
        XCTAssertEqual(RunJournalView.currentLabel(.null, label: "batch", attempt: attempt, display: display), display.message("batch"))
    }
    func testFlowAndSketchFollowWeb() {
        let stages = DrawPresentation.flow(route: "stages", sketch: true, composition: false, japanese: true)
        XCTAssertEqual(stages.map(\.label), ["記述", "写生", "型を埋める", "構図と法則", "配色", "画"])
        XCTAssertEqual(stages.map(\.kind), ["end", "switch", "fixed", "fixed", "fixed", "end"])
        let words = DrawPresentation.flow(route: "read_and_draw", sketch: false, composition: true, japanese: false)
        XCTAssertEqual(words.map(\.label), ["Description", "Composition and laws", "Writing", "Review", "Colors", "Picture"])
        XCTAssertEqual(words.map(\.kind), ["end", "switch", "fixed", "fixed", "switch", "end"])
        XCTAssertEqual(DrawPresentation.sketchShort(nil, japanese: false), "Sketch from life not recorded")
        XCTAssertEqual(DrawPresentation.sketchShort(nil, japanese: true, chosen: "on"), "写生あり（結果の記録なし）")
        XCTAssertEqual(DrawPresentation.sketchShort(nil, japanese: true, chosen: "off"), "写生なし")
        XCTAssertEqual(DrawPresentation.sketchShort("supplemented", japanese: true), "写生あり")
        XCTAssertEqual(DrawPresentation.sketchShort("off", japanese: true), "写生なし")
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertEqual([("wild", "on"), ("wild", "off"), ("composition", "on"), ("placement", "numbers")].map { display.stripOptionText($0.0, $0.1) },
                       ["制限なし", "制限あり", "構図あり", "位置は数だけ"], "lifting the limit is no limit")
        XCTAssertNil(display.stripOptionText("wild", nil))
    }
    func testSavedRecordsUseWebWords() throws {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        let record = try ExactJSON(data: Data(#"{"reading_state":"read","dropped_items":[{"kind":"scene","quote":"雲","image":"雲の形"}],"dropped_quotes":{"eye":"月"}}"#.utf8))
        let view = ReadDrawInfoView(record: record, display: display)
        XCTAssertEqual(view.reading, "記述を読み、その読みで書いた")
        XCTAssertEqual(view.dropped, ["scene 「雲」 雲の形", "eye 「月」"])
        let round = try ExactJSON(data: Data(#"{"stage":"review_description_ddl","asked_again":true,"instructions":4,"problems":2,"figures":[{"who":"speaker_part","what":"手"}]}"#.utf8))
        XCTAssertEqual(view.round(round), "見比べ（聞き直し） · 指示 4・直す行 2 · 語り手の体の一部: 手")
        XCTAssertEqual(view.compositionState(.object(["state": .string("fallback"), "fallback": .string("refused")])), "構図と法則を決められず、構図と法則なしで書いた（答えが決まりに合わなかった）")
        XCTAssertEqual(view.counts(["ok", "off", "ok"], table: ["ok": ("合う", "fits"), "off": ("少しずれ", "a little off")]), "合う 2、少しずれ 1")
        // 2026-12-07: colors with nothing to choose say why in words; other reasons stay as they are.
        XCTAssertEqual(view.colorsState(.object(["state": .string("fallback"), "fallback": .string("nothing_to_choose")])), "配色を当てられず、配色の前の指示書で確定した（記述が全ての色を言うので、塗り替えない）")
        XCTAssertEqual(view.colorsState(.object(["state": .string("fallback"), "fallback": .string("prompt")])), "配色を当てられず、配色の前の指示書で確定した（prompt）")
    }
    func testStageCopyAndAskedAgain() throws {
        let display = DisplaySettings()
        display.preferences.language = "en"
        for (action, again, expected) in [("read_description", true, "Reading the description…"), ("compose_description", true, "Deciding the composition and laws again…"), ("write_description_ddl", true, "Revising the instructions…"), ("review_description_ddl", false, "Correcting the instructions beside the drawing…")] {
            let report = ExactJSON.object(["provider_attempt": .object(["action": .string(action), "attempt": .number("1"), "max_attempts": .number("2"), "asked_again": .bool(again)])]).data
            let snapshot = try XCTUnwrap(ProviderProgressSnapshot.start(executionID: "x", report: report, beganAt: Date(), deadline: Date(), models: nil, comparison: false, previous: nil))
            XCTAssertEqual(snapshot.displayTitle(display), expected)
        }
        XCTAssertEqual(display.webCopy("descriptionDdlFailed", ""), "no instructions could be written from the description; change the model and draw again")
        XCTAssertEqual(display.webCopy("descriptionDdlUndrawable", ""), "the instructions written drew nothing; change the description or the model and draw again")
    }
}
