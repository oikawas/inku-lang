use serde_json::{Value, json};

#[test]
fn shared_cards_match_the_server_svg_bytes() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../fixtures/card-svg-cases.json")).unwrap();
    assert_eq!(fixture["schema"], "inku.card-svg-cases.v1");
    for case in fixture["cases"].as_array().unwrap() {
        let answer: Value = serde_json::from_slice(&inku_app_logic::saved_work_bytes(
            &serde_json::to_vec(&case["request"]).unwrap(),
        ))
        .unwrap();
        assert_eq!(
            answer,
            json!({"outcome":"ok", "svg":case["svg"], "width":case["width"], "height":case["height"]}),
            "{}",
            case["id"]
        );
    }
}
