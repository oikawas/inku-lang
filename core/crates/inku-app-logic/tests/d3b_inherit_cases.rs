use inku_app_logic::saved_work_bytes;
use serde_json::Value;

#[test]
fn derivation_inherits_the_recorded_parent_facts() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/d3b-inherit-cases.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let answer: Value = serde_json::from_slice(&saved_work_bytes(
            &serde_json::to_vec(&case["request"]).unwrap(),
        ))
        .unwrap();
        assert_eq!(answer["outcome"], "ok", "{}: {answer}", case["id"]);
        for (key, expected) in case["expected"].as_object().unwrap() {
            assert_eq!(&answer["inherit"][key], expected, "{} / {key}", case["id"]);
        }
        if let Some(expected) = case.get("expected_diagnostics") {
            assert_eq!(&answer["diagnostics"], expected, "{}", case["id"]);
            assert_eq!(
                answer["context"]["host"],
                serde_json::from_str::<Value>(case["request"]["bytes"].as_str().unwrap()).unwrap()
                    ["host"]
            );
        }
        assert_eq!(answer["inherit"]["config"], answer["context"]["config"]);
        assert_eq!(answer["inherit"]["render"], answer["context"]["render"]);
    }
}

#[test]
fn unknown_diagnostic_object_schema_is_refused() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/d3b-inherit-cases.json"
    ))
    .unwrap();
    let mut request = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == "diagnostics-object")
        .unwrap()["request"]
        .clone();
    request["diagnostics"]["plugin_diagnostics"]["schema"] = "other".into();
    let answer: Value =
        serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(&request).unwrap())).unwrap();
    assert_eq!(answer["outcome"], "refused");
}
