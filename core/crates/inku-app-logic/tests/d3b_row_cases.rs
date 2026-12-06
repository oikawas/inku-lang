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
        if case["id"] != "greek-name-missing-lock" {
            let shared: Value = serde_json::from_str(include_str!(
                "../../../../persistence/fixtures/d3b-render-hash-cases.json"
            ))
            .unwrap();
            let name = if case["id"] == "actual-image-performance" {
                "real-image-performance"
            } else {
                case["id"].as_str().unwrap()
            };
            let hash_case = shared["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["id"] == name)
                .unwrap();
            assert_eq!(row["render_hash"], hash_case["expected"]);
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

/// P9 (2026-12-06): a work from a description records whether the process
/// words took effect; a picture or a direct DDL records nothing.
#[test]
fn a_description_row_records_the_process_words_that_took_effect() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/d3b-row-cases.json"
    ))
    .unwrap();
    let base = &fixture["cases"][0]["request"];
    let row = |kind: &str, route: &str, kotei: Option<&str>| {
        let mut request = base.clone();
        let input = &mut request["row_input"];
        input["input_kind"] = json!(kind);
        input["host_options"]["route"] = json!(route);
        if let Some(kotei) = kotei {
            input["host_options"]["kotei"] = json!(kotei);
        }
        let answer: Value =
            serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(&request).unwrap()))
                .unwrap();
        assert_eq!(answer["outcome"], "ok", "{answer}");
        answer["row_facts"].clone()
    };
    for (route, kotei, expected) in [
        ("read_and_draw", Some("on"), "1"),
        ("read_and_draw", Some("off"), "0"),
        ("read_and_draw", None, "0"),
        // The stages never give the writer the words, whatever was asked.
        ("stages", Some("on"), "0"),
    ] {
        let facts = row("description", route, kotei);
        assert_eq!(facts["kotei_requested"], expected, "{route} {kotei:?}");
        assert_eq!(
            facts["draw_options"]["kotei"],
            if expected == "1" { "on" } else { "off" },
            "{route} {kotei:?}"
        );
    }
    let picture = row("image", "read_and_draw", Some("on"));
    assert!(picture.get("kotei_requested").is_none());
    assert!(picture["draw_options"]["kotei"].is_null());
}
