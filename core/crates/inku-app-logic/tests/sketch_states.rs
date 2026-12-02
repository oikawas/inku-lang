use serde_json::{Value, json};
#[test]
fn sketch_states_fixture_matches_core() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../server/tests/data/sketch-states.json"
    ))
    .unwrap();
    let answer =
        inku_app_logic::shipping_defaults::answer("sketch_states", json!({}).as_object().unwrap())
            .unwrap()
            .unwrap();
    assert_eq!(answer["states"], fixture);
}
