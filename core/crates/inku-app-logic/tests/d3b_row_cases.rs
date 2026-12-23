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
            let name = if let Some(name) = case["render_hash_case"].as_str() {
                name
            } else if case["id"] == "actual-image-performance" {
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

#[test]
fn separate_saves_use_usage_at_each_save_time() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/d3b-row-cases.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let request = |id: &str| cases.iter().find(|case| case["id"] == id).unwrap()["request"].clone();
    let provisional = request("provisional-direct-before-send");
    let completed = request("completed-direct-after-send");
    let save = |request: &Value| {
        let answer: Value =
            serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(request).unwrap()))
                .unwrap();
        assert_eq!(answer["outcome"], "ok", "{answer}");
        answer["row_facts"].clone()
    };
    let first_row = save(&provisional);
    let second_row = save(&completed);
    assert!(first_row["stage1_model"].is_null());
    assert!(first_row["stage2_model"].is_null());
    assert_eq!(second_row["stage1_model"], "provider:first");
    assert_eq!(second_row["stage2_model"], "provider:second");
    assert_eq!(save(&provisional), first_row);
}

#[test]
fn direct_ddl_without_sends_changes_only_recorded_models() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/d3b-row-cases.json"
    ))
    .unwrap();
    let request = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == "direct-new-no-sends")
        .unwrap()["request"]
        .clone();
    let row = |request: &Value| {
        let answer: Value =
            serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(request).unwrap()))
                .unwrap();
        assert_eq!(answer["outcome"], "ok", "{answer}");
        answer["row_facts"].clone()
    };
    let mut without_sends = row(&request);
    assert!(without_sends["stage1_model"].is_null());
    assert!(without_sends["stage2_model"].is_null());
    assert!(without_sends["draw_options"]["models"].is_null());

    // An unknown usage record preserves the historical behavior; everything
    // else in the row must remain the same as an explicitly empty record.
    let mut unknown_request = request.clone();
    unknown_request["row_input"]["provider_usage"] = Value::Null;
    let mut unknown = row(&unknown_request);
    assert_eq!(unknown["stage1_model"], "provider:first");
    assert_eq!(unknown["stage2_model"], "provider:second");
    for value in [&mut without_sends, &mut unknown] {
        value.as_object_mut().unwrap().remove("stage1_model");
        value.as_object_mut().unwrap().remove("stage2_model");
        value["draw_options"]
            .as_object_mut()
            .unwrap()
            .remove("models");
    }
    assert_eq!(without_sends, unknown);

    // Opening a row with no recorded model keeps the caller's chosen default.
    let facts = row(&request);
    let selected = json!({"models":{"stage1":"chosen:model", "stage2":"chosen:model"}});
    let options = inku_pipeline::draw_options::options_for_recorded(
        &facts["draw_options"],
        "describe",
        &selected,
    )
    .unwrap();
    assert_eq!(options["models"], selected["models"]);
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
