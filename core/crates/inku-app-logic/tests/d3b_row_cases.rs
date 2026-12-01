use inku_app_logic::saved_work_bytes;
use serde_json::{Value, json};

#[test]
fn recorded_rows_match_the_shared_contract() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/d3b-row-cases.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let answer: Value = serde_json::from_slice(&saved_work_bytes(
            &serde_json::to_vec(&case["request"]).unwrap(),
        ))
        .unwrap();
        assert_eq!(answer["outcome"], "ok", "{}: {answer}", case["id"]);
        let row = &answer["row_facts"];
        if let Some(expected) = case["expected"].as_object() {
            for (key, value) in expected {
                assert_eq!(&row[key], value, "{} / {key}", case["id"]);
            }
        }
        if case["id"] == "actual-image-performance" {
            let shared: Value = serde_json::from_str(include_str!(
                "../../../../persistence/fixtures/d3b-render-hash-cases.json"
            ))
            .unwrap();
            assert_eq!(row["render_hash"], shared["cases"][0]["expected"]);
        }
        if let Some(expected) = case.get("expected_plugin_diagnostic") {
            assert_eq!(
                row["pipeline_diagnostics"]["plugin_diagnostics"],
                json!([expected]),
                "{}",
                case["id"]
            );
            assert!(
                row["pipeline_diagnostics"]["plugin_diagnostics"][0]
                    .get("suggestion")
                    .is_none()
            );
        }
        assert!(row.get("elapsed_ms").is_none());
        assert!(row.get("ddl_source_origin").is_none());
    }
}
