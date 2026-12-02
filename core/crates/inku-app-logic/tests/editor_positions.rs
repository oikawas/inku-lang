use serde_json::{Value, json};
fn ask(request: Value) -> Value {
    inku_app_logic::shipping_defaults::answer(
        request["action"].as_str().unwrap(),
        request.as_object().unwrap(),
    )
    .unwrap()
    .unwrap()
}
#[test]
fn positions_count_supplementary_characters_and_original_line_breaks() {
    let spans = ask(json!({"action":"editor_text_spans", "text":"😀[注]\n「題」"}));
    assert_eq!(
        spans["labels"][0],
        json!({"start":1,"end":4,"start_utf16":2,"end_utf16":5,"value":"comment"})
    );
    assert_eq!(spans["titles"][0]["start_utf16"], 6);
    let lines = ask(json!({"action":"batch_line_positions", "text":"😀\r\n次\u{2028}"}));
    assert_eq!(
        lines["line_starts"],
        json!([{"start":0,"start_utf16":0},{"start":3,"start_utf16":4},{"start":5,"start_utf16":6}])
    );
}
