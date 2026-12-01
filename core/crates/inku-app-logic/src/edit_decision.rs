//! Same-variation editing decisions for an active execution.
use serde_json::{Map, Value, json};

/// Host adapters translate their own storage names to these shared names.
const RUNTIME_KEYS: &[&str] = &[
    "stage1_model",
    "stage2_model",
    "stage1_max_tokens",
    "stage2_max_tokens",
    "catalog_id",
    "catalog_mode",
    "canvas_aspect",
    "canvas_fit",
    "render_seed",
    "wild",
    "composition_seed",
    "instruction_lang",
    "instruction_lang_resolved",
    "ui_lang",
    "sketch",
    "sketch_text",
    "route",
    "composition",
    "composition_form",
    "composition_main_law",
    "composition_thesis",
    "composition_thesis_source",
    "composition_thesis_prompt_digest",
    "auto_title",
];

pub(crate) fn answer(request: &Map<String, Value>) -> Result<Value, &'static str> {
    let map = |name: &str| {
        request
            .get(name)
            .and_then(Value::as_object)
            .ok_or("edit_decision object")
    };
    let old_config = map("old_config")?;
    let new_config = map("new_config")?;
    let old_options = map("old_options")?;
    let new_options = map("new_options")?;
    let runtime = |options: &Map<String, Value>| -> Result<Map<String, Value>, &'static str> {
        let values = options
            .get("runtime")
            .and_then(Value::as_object)
            .ok_or("runtime options")?;
        if values
            .keys()
            .any(|key| !RUNTIME_KEYS.contains(&key.as_str()))
        {
            return Err("unknown runtime option");
        }
        Ok(values.clone())
    };
    let old_runtime = runtime(old_options)?;
    let new_runtime = runtime(new_options)?;
    let records_valid = |options: &Map<String, Value>| {
        options.get("record").is_none_or(Value::is_object)
            && options
                .keys()
                .all(|key| key == "runtime" || key == "record")
    };
    if !records_valid(old_options) || !records_valid(new_options) {
        return Err("edit_decision options");
    }
    let source = request.get("old_source").ok_or("old_source")?;
    if !source.is_null() && !source.is_string() {
        return Err("old_source");
    }
    let new_source = request
        .get("new_source")
        .and_then(Value::as_str)
        .ok_or("new_source")?;
    let changed_source = source.as_str().is_some_and(|source| source != new_source);
    let same_config = old_config == new_config;
    let same_runtime = old_runtime == new_runtime;
    let same_options = old_options == new_options;
    let commit = same_config && same_runtime && (changed_source || same_options);
    Ok(
        json!({"outcome":"ok", "decision":if commit {"commit"} else {"fork"},
        "source_changed":changed_source,"same_config":same_config,"same_runtime":same_runtime,"same_options":same_options,
        "runtime_keys":RUNTIME_KEYS}),
    )
}
