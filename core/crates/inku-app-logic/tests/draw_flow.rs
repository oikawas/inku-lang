use serde_json::Value;
#[test]
fn draw_flow_fixture_matches_core() {
    let cases: Value =
        serde_json::from_str(include_str!("../../../../server/tests/data/draw-flow.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let actual = inku_pipeline::draw_flow(
            case["route"].as_str().unwrap(),
            case["sketch"].as_bool().unwrap(),
            case["composition"].as_bool().unwrap(),
        );
        assert_eq!(serde_json::to_value(actual).unwrap(), case["steps"]);
    }
}
