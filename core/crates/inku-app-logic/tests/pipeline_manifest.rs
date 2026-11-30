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
