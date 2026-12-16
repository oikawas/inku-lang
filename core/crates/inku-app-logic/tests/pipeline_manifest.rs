//! Contract examples for the host-selected manifest.
use std::collections::BTreeMap;

use inku_app_logic::shipping_defaults;
use inku_pipeline::machine::PipelineConfig;
use serde_json::{Value, json};

#[test]
fn shared_manifest_cases_are_valid_pipeline_configs() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/pipeline-manifest.json"
    ))
    .unwrap();
    let mut results = BTreeMap::<String, Value>::new();
    for case in fixture["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let mut request = case["request"].clone();
        if let Some(parent_id) = case["parent_from"].as_str() {
            let mut parent_config = results[parent_id]["config"].clone();
            for (pointer, value) in case["parent_edits"].as_object().into_iter().flatten() {
                *parent_config
                    .pointer_mut(pointer)
                    .expect("parent edit target") = value.clone();
            }
            request["parent"] =
                json!({"config":parent_config, "composition_seed":case["parent_seed"]});
            if let Some(catalog_id) = case.get("parent_catalog_id") {
                request["parent"]["catalog_id"] = catalog_id.clone();
                request["parent"]["color_map"] = case["parent_color_map"].clone();
            }
        }
        if let Some(manifest_id) = case["manifest_from"].as_str() {
            let manifest = &results[manifest_id];
            let mut compiler = manifest["config"]["compiler"].clone();
            let index = case["delivery_catalog_index"].as_u64().unwrap() as usize;
            compiler["host"] = manifest["config"]["catalogs"][index]["resolved"].clone();
            if case["invalid_canvas"] == true {
                compiler["host"]["canvas_format_id"] = json!("unknown");
            }
            request["compiler_options"] = compiler;
            request["color_maps"] = if case["empty_color_maps"] == true {
                json!({})
            } else {
                manifest["color_maps"].clone()
            };
        }
        let map = request.as_object().unwrap();
        let result = shipping_defaults::answer(map["action"].as_str().unwrap(), map)
            .unwrap()
            .unwrap_or_else(|e| json!({"outcome":"refused","code":e.code,"reason":e.reason}));
        if case["outcome"] == "refused" {
            assert_eq!(result["outcome"], "refused", "{id}: {result}");
            assert_eq!(result["code"], case["code"], "{id}: {result}");
        } else {
            assert_eq!(result["outcome"], "ok", "{id}: {result}");
            if map["action"] == "pipeline_manifest" {
                serde_json::from_value::<PipelineConfig>(result["config"].clone())
                    .unwrap_or_else(|e| panic!("{id}: invalid PipelineConfig: {e}"));
            }
            for (pointer, expected) in case["at"].as_object().unwrap() {
                assert_eq!(result.pointer(pointer), Some(expected), "{id} {pointer}");
            }
            for pointer in case["missing"].as_array().into_iter().flatten() {
                let pointer = pointer.as_str().unwrap();
                assert!(result.pointer(pointer).is_none(), "{id} {pointer}");
            }
            for (pointer, expected) in case["array_lengths"].as_object().into_iter().flatten() {
                assert_eq!(
                    result.pointer(pointer).unwrap().as_array().unwrap().len() as u64,
                    expected.as_u64().unwrap(),
                    "{id} {pointer}"
                );
            }
            for (pointer, expected) in case["map_lengths"].as_object().into_iter().flatten() {
                assert_eq!(
                    result.pointer(pointer).unwrap().as_object().unwrap().len() as u64,
                    expected.as_u64().unwrap(),
                    "{id} {pointer}"
                );
            }
        }
        results.insert(id.to_string(), result);
    }
}

fn description_auto_request() -> serde_json::Map<String, Value> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/pipeline-manifest.json"
    ))
    .unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == "description-auto")
        .unwrap();
    case["request"].as_object().unwrap().clone()
}

#[test]
fn a_request_without_kotei_keeps_the_description_config_as_it_was() {
    let request = description_auto_request();
    assert!(!request.contains_key("kotei"));
    let result = shipping_defaults::answer("pipeline_manifest", &request)
        .unwrap()
        .unwrap();
    assert_eq!(
        result["config"]["description_ddl"],
        json!({"review": true, "placement":"words", "colors": true})
    );
    // `kotei: false` is the same as leaving it out.
    let mut request = request;
    request.insert("kotei".into(), json!(false));
    let result = shipping_defaults::answer("pipeline_manifest", &request)
        .unwrap()
        .unwrap();
    assert_eq!(
        result["config"]["description_ddl"],
        json!({"review": true, "placement":"words", "colors": true})
    );
}

#[test]
fn kotei_on_adds_one_key_to_the_description_config_and_it_reads_back() {
    let mut request = description_auto_request();
    request.insert("kotei".into(), json!(true));
    let result = shipping_defaults::answer("pipeline_manifest", &request)
        .unwrap()
        .unwrap();
    assert_eq!(
        result["config"]["description_ddl"],
        json!({"review": true, "placement":"words", "colors": true, "kotei": true})
    );
    let config: PipelineConfig = serde_json::from_value(result["config"].clone()).unwrap();
    assert!(config.description_ddl.unwrap().kotei);
    // A route that does not read and draw has no such config to add it to.
    request.insert("route".into(), json!("stages"));
    let result = shipping_defaults::answer("pipeline_manifest", &request)
        .unwrap()
        .unwrap();
    assert!(result["config"].get("description_ddl").is_none());
}

#[test]
fn child_uses_run_not_parent_and_snapshot_preserves_explicit_numbers() {
    let mut request = description_auto_request();
    let first = shipping_defaults::answer("pipeline_manifest", &request)
        .unwrap()
        .unwrap();
    request.insert("parent".into(), json!({"config":first["config"]}));
    for mode in ["numbers", "words"] {
        request.insert("placement".into(), json!(mode));
        let answer = shipping_defaults::answer("pipeline_manifest", &request)
            .unwrap()
            .unwrap();
        let config: PipelineConfig = serde_json::from_value(answer["config"].clone()).unwrap();
        assert_eq!(json!(config)["description_ddl"]["placement"], mode);
    }
}
