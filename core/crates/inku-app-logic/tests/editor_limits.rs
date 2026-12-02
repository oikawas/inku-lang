use serde_json::{Value, json};
#[test]
fn editor_limits_fixture_matches_core() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../server/tests/data/editor-text-limits.json"
    ))
    .unwrap();
    let answer = inku_app_logic::shipping_defaults::answer(
        "editor_text_limits",
        &json!({}).as_object().unwrap().clone(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(answer["work_title"], fixture["work_title"]);
    assert_eq!(answer["thesis"], fixture["thesis"]);
}
