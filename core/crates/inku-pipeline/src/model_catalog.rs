//! The shared model catalog, labels, and model-picker decisions.
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::OnceLock;
mod chatgpt_auth_policy;
mod chatgpt_policy;
mod model_refresh;
mod provider_settings;
mod routing;
pub(crate) mod sign_in;
mod sign_in_flow;
mod sign_in_transfer;
mod sign_in_view;
mod strip_label;

const SOURCE: &str = include_str!("../data/model_catalog.json");
const PROVIDERS: &str = include_str!("../data/provider-definitions.json");
const RETIRED_PROVIDERS: &str = include_str!("../data/retired-providers.json");
const STORED: [(&str, &str); 1] = [("eol", "eol")];
/// Only a provider's end of life folds a model away; the other labels are badges.
fn fold_of(tags: &[String]) -> Value {
    if tags.iter().any(|tag| tag == "eol") {
        json!("eol")
    } else {
        Value::Null
    }
}
const MEASUREMENTS: [&str; 14] = [
    "recommendation_llm",
    "recommendation_vision",
    "recommendation_stage1",
    "recommendation_stage2",
    "recommendation_level",
    "speed_class",
    "speed_label",
    "speed_llm_seconds",
    "speed_vision_seconds",
    "cost_usd_llm",
    "cost_usd_vision",
    "comment_ja",
    "comment_en",
    "drawing_quality_llm",
];
const ASSESSMENT: [&str; 14] = [
    "not_supported",
    "recommendation_llm",
    "recommendation_stage1",
    "recommendation_stage2",
    "recommendation_vision",
    "speed_class",
    "speed_label",
    "cost_usd_llm",
    "cost_usd_vision",
    "speed_llm_seconds",
    "speed_vision_seconds",
    "comment_ja",
    "comment_en",
    "drawing_quality_llm",
];

fn catalog() -> &'static Value {
    static CATALOG: OnceLock<Value> = OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(SOURCE).expect("embedded model catalog"))
}
fn provider_definitions_source() -> &'static Vec<Value> {
    static DEFINITIONS: OnceLock<Vec<Value>> = OnceLock::new();
    DEFINITIONS
        .get_or_init(|| serde_json::from_str(PROVIDERS).expect("embedded provider definitions"))
}
fn retired_providers() -> &'static Vec<Value> {
    static RETIRED: OnceLock<Vec<Value>> = OnceLock::new();
    RETIRED.get_or_init(|| {
        serde_json::from_str(RETIRED_PROVIDERS).expect("embedded retired providers")
    })
}
fn array(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}
fn contains(value: Option<&Value>, text: &str) -> bool {
    array(value).iter().any(|v| v.as_str() == Some(text))
}
// Transitional wire format for hosts which still filter model rows.
fn compatibility_purposes() -> Value {
    json!(["llm", "vision"])
}
fn labels(model: &Value, source: &Value) -> Vec<String> {
    let mut names: HashSet<&str> = STORED
        .iter()
        .filter_map(|(label, key)| (model.get(*key) == Some(&Value::Bool(true))).then_some(*label))
        .collect();
    // A row is measured when it holds at least one measured value; the labels
    // come from the row alone, so the catalog does not write them.
    let measured = MEASUREMENTS.iter().any(|key| {
        model.get(*key).is_some_and(|value| {
            !value.is_null()
                && value.as_str() != Some("")
                && !value.as_array().is_some_and(Vec::is_empty)
        })
    });
    names.insert(if measured { "measured" } else { "unmeasured" });
    let table = array(source.get("labels"));
    table
        .iter()
        .filter_map(|l| l.get("id").and_then(Value::as_str))
        .filter(|id| names.contains(id))
        .map(str::to_owned)
        .collect()
}
fn number(model: &Value, key: &str) -> Option<f64> {
    model.get(key).and_then(Value::as_f64)
}
/// The tier a recommendation level prints as (the author, 2026-10-13): the stored
/// levels keep their five steps, and 4-5 read as 3, 3 as 2, 1-2 as 1, below 1 as 0.
pub fn recommendation_tier(level: f64) -> u8 {
    if level >= 4.0 {
        3
    } else if level >= 3.0 {
        2
    } else if level >= 1.0 {
        1
    } else {
        0
    }
}
fn level(model: &Value, stage: &str) -> f64 {
    let llm = number(model, "recommendation_llm")
        .or_else(|| number(model, "recommendation_level"))
        .unwrap_or(0.0);
    let s1 = number(model, "recommendation_stage1");
    let s2 = number(model, "recommendation_stage2");
    let llm = match stage {
        "stage1" => s1.unwrap_or(llm),
        "stage2" => s2.unwrap_or(llm),
        "both" => match (s1, s2) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) | (None, Some(a)) => a,
            _ => llm,
        },
        _ => llm,
    };
    llm.clamp(0.0, 5.0)
}
fn sort_name(model: &Value) -> String {
    let name = model
        .get("label")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| model.get("id").and_then(Value::as_str))
        .unwrap_or("");
    static COLLATOR: OnceLock<icu_collator::CollatorBorrowed<'static>> = OnceLock::new();
    let collator = COLLATOR.get_or_init(|| {
        icu_collator::Collator::try_new(Default::default(), Default::default())
            .expect("compiled Unicode collation data")
    });
    let mut key = Vec::new();
    collator
        .write_sort_key_to(name, &mut key)
        .expect("a vector cannot reject a collation key");
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn labelled(model: &Value, source: &Value) -> Value {
    let mut object = model.as_object().cloned().unwrap_or_default();
    object.insert("purposes".into(), compatibility_purposes());
    let tags = labels(model, source);
    let blocked = array(source.get("labels"))
        .iter()
        .any(|row| row["publishable"] == false && tags.iter().any(|tag| row["id"] == *tag));
    let mut levels = Map::new();
    let mut tiers = Map::new();
    let mut sort_keys = Map::new();
    let name_key = sort_name(model);
    for p in ["none", "llm", "vision"] {
        let mut stages = Map::new();
        let mut tier_stages = Map::new();
        let mut keys = Map::new();
        for s in ["none", "stage1", "stage2", "both"] {
            let value = level(model, s);
            stages.insert(s.to_owned(), json!(value));
            tier_stages.insert(s.to_owned(), json!(recommendation_tier(value)));
            keys.insert(
                s.to_owned(),
                json!(format!(
                    "{}{:016x}{}",
                    u8::from(blocked),
                    (5.0 - value).to_bits(),
                    name_key
                )),
            );
        }
        levels.insert(p.to_owned(), Value::Object(stages));
        tiers.insert(p.to_owned(), Value::Object(tier_stages));
        sort_keys.insert(p.to_owned(), Value::Object(keys));
    }
    // Drawing quality is shown beside the fast-and-cheap stars and never orders the list.
    let drawing_level = number(model, "drawing_quality_llm")
        .unwrap_or(0.0)
        .clamp(0.0, 5.0);
    object.insert("fold".into(), fold_of(&tags));
    object.insert("labels".into(), json!(tags));
    object.insert(
        "selection".into(),
        json!({"unselectable": blocked,
        "drawing": {"level": drawing_level, "tier": recommendation_tier(drawing_level)},
        "levels": levels, "tiers": tiers, "sort_keys": sort_keys}),
    );
    Value::Object(object)
}
fn internal(record: &Value) -> Value {
    let mut out = record.as_object().cloned().unwrap_or_default();
    for (label, key) in STORED {
        if contains(record.get("labels"), label) {
            out.insert(key.into(), json!(true));
        }
    }
    out.remove("labels");
    Value::Object(out)
}
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|number| number != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(value) => !value.is_empty(),
        Value::Object(value) => !value.is_empty(),
    }
}
fn python_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::String(text) => {
            let quote = if text.contains('\'') && !text.contains('"') {
                '"'
            } else {
                '\''
            };
            let mut out = String::from(quote);
            for c in text.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if c == quote => {
                        out.push('\\');
                        out.push(c);
                    }
                    c if c.is_control() && (c as u32) < 256 => {
                        out.push_str(&format!("\\x{:02x}", c as u32))
                    }
                    c => out.push(c),
                }
            }
            out.push(quote);
            out
        }
        value => value.to_string(),
    }
}
fn python_str(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| python_repr(value), str::to_owned)
}
fn problems(source: &Value, provider_order: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if source.get("schema").and_then(Value::as_str) != Some("inku.model-catalog.v2") {
        let shown = python_repr(source.get("schema").unwrap_or(&Value::Null));
        out.push(format!("schema {shown}"));
    }
    let table = array(source.get("labels"));
    let ids: Vec<Value> = table
        .iter()
        .map(|row| row.get("id").cloned().unwrap_or(Value::Null))
        .collect();
    if ids
        .iter()
        .map(Value::to_string)
        .collect::<HashSet<_>>()
        .len()
        != ids.len()
        || table.iter().any(|row| {
            !row["publishable"].is_boolean() || !truthy(&row["ja"]) || !truthy(&row["en"])
        })
    {
        out.push("label table".into());
    }
    for (label, _) in STORED {
        if !ids.contains(&json!(label)) {
            out.push(format!("stored label {label} missing from the table"));
        }
    }
    if let Some(providers) = source.get("providers").and_then(Value::as_object) {
        let order: Vec<&str> = if provider_order.is_empty() {
            providers.keys().map(String::as_str).collect()
        } else {
            provider_order.iter().map(String::as_str).collect()
        };
        for provider_id in order {
            let Some(provider) = providers.get(provider_id) else {
                continue;
            };
            let records = array(provider.get("models"));
            let ids: Vec<Value> = records
                .iter()
                .map(|row| row.get("id").cloned().unwrap_or(Value::Null))
                .collect();
            if ids.iter().any(|id| id.as_str().is_none_or(str::is_empty))
                || ids
                    .iter()
                    .map(Value::to_string)
                    .collect::<HashSet<_>>()
                    .len()
                    != ids.len()
            {
                out.push(format!("{provider_id}: model ids"));
            }
            for id in array(provider.get("defaults")) {
                if !ids.contains(id) {
                    out.push(format!(
                        "{provider_id}: default {} has no entry",
                        python_str(id)
                    ));
                }
            }
            for record in records {
                let id = python_str(&record["id"]);
                let mut unknown: Vec<_> = record
                    .as_object()
                    .into_iter()
                    .flat_map(|o| o.keys())
                    .filter(|key| {
                        ![
                            "id",
                            "label",
                            "notes",
                            "purposes",
                            "labels",
                            "eol_date",
                            "cost_free",
                        ]
                        .contains(&key.as_str())
                            && !MEASUREMENTS.contains(&key.as_str())
                    })
                    .collect();
                unknown.sort();
                if !unknown.is_empty() {
                    out.push(format!(
                        "{provider_id}/{id}: unknown keys [{}]",
                        unknown
                            .iter()
                            .map(|s| python_repr(&json!(s)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                if record
                    .get("cost_free")
                    .is_some_and(|v| v != &Value::Bool(true))
                {
                    out.push(format!("{provider_id}/{id}: cost_free is not true"));
                }
                for label in array(record.get("labels")) {
                    if !STORED.iter().any(|(name, _)| label.as_str() == Some(*name)) {
                        out.push(format!(
                            "{provider_id}/{id}: label {} is not written in the catalog",
                            python_str(label)
                        ));
                    }
                }
                if record.get("purposes").is_some()
                    && array(record.get("purposes"))
                        .iter()
                        .any(|v| !matches!(v.as_str(), Some("llm" | "vision")))
                {
                    out.push(format!("{provider_id}/{id}: purposes"));
                }
            }
        }
    }
    out
}
fn provider_order(input: &[u8]) -> Vec<String> {
    use crate::identity::{Value as PythonValue, python_loads};
    fn member<'a>(value: &'a PythonValue, key: &str) -> Option<&'a PythonValue> {
        match value {
            PythonValue::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }
    let Some(request) = std::str::from_utf8(input)
        .ok()
        .and_then(|text| python_loads(text).ok())
    else {
        return vec![];
    };
    let Some(PythonValue::Object(providers)) =
        member(&request, "catalog").and_then(|value| member(value, "providers"))
    else {
        return vec![];
    };
    providers.iter().map(|(name, _)| name.clone()).collect()
}
fn info() -> &'static Value {
    static INFO: OnceLock<Value> = OnceLock::new();
    INFO.get_or_init(|| {
    let source = catalog();
    let canonical = crate::identity::canonical_json(SOURCE).expect("canonical model catalog");
    let hash: String = Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let mut defaults = Map::new();
    if let Some(providers) = source["providers"].as_object() {
        for (id, provider) in providers {
            let models = array(provider.get("models"));
            let rows: Vec<Value> = array(provider.get("defaults"))
                .iter()
                .filter_map(|wanted| {
                    models
                        .iter()
                        .find(|item| item.get("id") == Some(wanted))
                        .map(internal)
                })
                .collect();
            defaults.insert(id.clone(), json!(rows));
        }
    }
    json!({"catalog":source, "version":format!("{}+{}", catalog()["version"].as_str().unwrap_or(""), &hash[..12]),
        "defaults":defaults, "stored_label_keys":STORED.into_iter().collect::<std::collections::BTreeMap<_, _>>(),
        "measurement_keys":MEASUREMENTS, "assessment_keys":ASSESSMENT})

    })
}

fn provider_definitions(host: &str) -> Vec<Value> {
    let mut definitions = provider_definitions_source().clone();
    let defaults = &info()["defaults"];
    definitions.retain(|provider| host != "android" || provider["id"] != "ollama");
    for provider in &mut definitions {
        let id = provider["id"].as_str().expect("provider id").to_owned();
        provider["models"] = defaults[&id].clone();
    }
    if host == "android" {
        definitions.insert(0, android_local_definition());
    }
    definitions
}
fn android_local_definition() -> Value {
    json!({"id":"local-litert-lm","label":"LiteRT-LM / Local",
    "kind":"litert_lm","api_key_env":"","base_url_env":"",
    "default_base_url":"local://litert-lm","requires_api_key":false,"cost_free":true,"models":[]})
}
/// A provider that costs nothing to call: free of charge (NVIDIA NIM) or
/// running on the user's machine (Ollama, MLX, LiteRT-LM). Its models show a
/// cost of 0, where a model of another provider without a cost shows N/A
/// (the author, 2026-12-08). The mark comes from the provider definitions,
/// the catalog's provider entry and the Android local definition.
/// A catalog row marked `cost_free` is free inside a provider that is not
/// (the author, 2026-12-08: some providers offer only some models free). The
/// Gemma rows of the Gemini API carry it: the API bills them on no paid tier
/// (the author, 2026-12-10); its other rows do not.
fn model_cost_free(source: &Value, provider: &str, model: &str) -> bool {
    array(source["providers"][provider].get("models"))
        .iter()
        .any(|row| row["id"] == model && truthy(&row["cost_free"]))
}
fn cost_free(id: &str, builtin: Option<&Value>) -> bool {
    builtin.is_some_and(|d| truthy(&d["cost_free"]))
        || truthy(&catalog()["providers"][id]["cost_free"])
        || [android_local_definition()]
            .iter()
            .any(|d| d["id"] == id && truthy(&d["cost_free"]))
}

pub(crate) fn split_ref<'a>(reference: &'a str, providers: &Value) -> (Option<&'a str>, &'a str) {
    if let Some((head, rest)) = reference.split_once(':')
        && !head.is_empty()
        && !rest.is_empty()
        && (sign_in::is_service(head)
            || retired_providers().iter().any(|p| p["id"] == head)
            || providers.get(head).is_some())
    {
        return (Some(head), rest);
    }
    (None, reference)
}

pub(crate) fn qualify_ref(provider: &str, reference: &str, providers: &Value) -> String {
    let provider = provider.trim();
    let reference = reference.trim();
    if provider.is_empty() || reference.is_empty() || split_ref(reference, providers).0.is_some() {
        reference.to_owned()
    } else {
        format!("{provider}:{reference}")
    }
}

/// The providers a drawing default may name: the built-in catalog, the host's
/// own (`extra`, shaped like the catalog's: `{id: {"models": [{"id"}]}}`,
/// e.g. a custom provider an administrator or a macOS user added), and the
/// legacy keys' providers. Without the host's, a model on a provider only the
/// host knows could not be read and fell back to the legacy setting.
pub(crate) fn draw_option_providers(user: &Value, extra: &Value) -> Value {
    let mut providers = catalog()["providers"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    for (id, row) in extra.as_object().into_iter().flatten() {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        let models = row["models"]
            .as_array()
            .map(|models| {
                models
                    .iter()
                    .filter(|model| model["id"].as_str().is_some_and(|m| !m.trim().is_empty()))
                    .map(|model| json!({"id":model["id"]}))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        providers
            .entry(id.to_owned())
            .or_insert(json!({"models":models}));
    }
    for key in ["stage1_provider", "vision_provider"] {
        if let Some(id) = user[key]
            .as_str()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        {
            providers
                .entry(id.to_owned())
                .or_insert(json!({"models":[]}));
        }
    }
    Value::Object(providers)
}

fn user_defaults() -> Value {
    let mut settings = json!({
        "okugaki_provider":"nvidia", "okugaki_model":"meta/llama-3.2-90b-vision-instruct",
        "model_inspection_selected_models":[], "instruction_caption_visible":true,
        "instruction_caption_writing_mode":"horizontal", "instruction_caption_position":"left",
        "ui_text_size":1, "sketch_open":true,
        "generation_info_follows_selection":true, "generation_info_token_detail":false,
        "composition_open":false, "auto_title":false});
    // The drawing and vision models and the catalog a user has not chosen
    // come from the release's drawing defaults (one file decides them).
    if let (Some(settings), Some(legacy)) = (
        settings.as_object_mut(),
        crate::draw_options::release_legacy_settings().as_object(),
    ) {
        settings.extend(legacy.clone());
    }
    settings["draw_defaults"] = crate::draw_options::release_draw_defaults();
    settings
}

/// Legacy model and catalog keys that a stored settings object keeps only
/// when the user (or an older build) saved them.
pub(crate) const LEGACY_DRAW_KEYS: &[&str] = &[
    "stage1_provider",
    "stage1_model",
    "stage2_provider",
    "stage2_model",
    "vision_provider",
    "vision_model",
    "color_catalog_id",
];

fn normalize_user(
    input: &Value,
    color_ids: &Value,
    default_color: &str,
    host_providers: &Value,
) -> Value {
    let mut clean = user_defaults();
    if !input.is_object() {
        return clean;
    }
    for key in [
        "stage1_provider",
        "stage2_provider",
        "vision_provider",
        "okugaki_provider",
    ] {
        if let Some(text) = input[key].as_str().filter(|s| !s.trim().is_empty()) {
            clean[key] = json!(text);
        }
    }
    for key in [
        "stage1_model",
        "stage2_model",
        "vision_model",
        "okugaki_model",
    ] {
        if let Some(text) = input[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            clean[key] = json!(text);
        }
    }
    let definitions = provider_definitions_source();
    let providers: Map<String, Value> = definitions
        .iter()
        .filter_map(|p| p["id"].as_str().map(|id| (id.to_owned(), json!({}))))
        .collect();
    let okugaki = clean["okugaki_model"].as_str().unwrap().to_owned();
    let (prefix, bare) = split_ref(&okugaki, &Value::Object(providers));
    if let Some(prefix) = prefix {
        clean["okugaki_provider"] = json!(prefix);
        clean["okugaki_model"] = json!(bare);
    }
    clean["stage2_provider"] = clean["stage1_provider"].clone();
    clean["stage2_model"] = clean["stage1_model"].clone();
    let mut seen = HashSet::new();
    let selected: Vec<&str> = array(input.get("model_inspection_selected_models"))
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .take(4)
        .collect();
    clean["model_inspection_selected_models"] = json!(selected);
    for key in [
        "instruction_caption_visible",
        "sketch_open",
        "generation_info_follows_selection",
    ] {
        clean[key] = json!(input.get(key) != Some(&Value::Bool(false)));
    }
    for key in [
        "generation_info_token_detail",
        "composition_open",
        "auto_title",
    ] {
        clean[key] = json!(input.get(key) == Some(&Value::Bool(true)));
    }
    for (key, valid, fallback) in [
        (
            "instruction_caption_writing_mode",
            &["horizontal", "vertical"][..],
            "horizontal",
        ),
        (
            "instruction_caption_position",
            &["left", "right"][..],
            "left",
        ),
    ] {
        clean[key] = json!(
            input[key]
                .as_str()
                .filter(|s| valid.contains(s))
                .unwrap_or(fallback)
        );
    }
    let choice = input["color_catalog_id"].as_str().unwrap_or("").trim();
    clean["color_catalog_id"] = json!(if choice == "auto" || contains(Some(color_ids), choice) {
        choice
    } else {
        default_color
    });
    clean["ui_text_size"] = json!(
        input["ui_text_size"]
            .as_i64()
            .filter(|v| (0..5).contains(v))
            .unwrap_or(1)
    );
    // The stored settings, not the filled ones: a filled value is not a choice.
    clean["draw_defaults"] = crate::draw_options::normalize_draw_defaults(
        &input["draw_defaults"],
        input,
        color_ids,
        host_providers,
    );
    clean
}

/// The settings to store after `patch`. Only what the user saved is stored:
/// the legacy model and catalog keys and `draw_defaults` stay absent until
/// saved, so the release's defaults (and a later release's new ones) keep
/// applying to them.
fn update_user(
    current: &Value,
    patch: &Value,
    colors: &Value,
    default_color: &str,
    providers: &Value,
) -> Value {
    let mut stored = if current.is_object() {
        current.clone()
    } else {
        json!({})
    };
    for key in [
        "stage1_provider",
        "stage2_provider",
        "vision_provider",
        "okugaki_provider",
        "stage1_model",
        "stage2_model",
        "vision_model",
        "okugaki_model",
    ] {
        if let Some(text) = patch[key].as_str().filter(|s| !s.trim().is_empty()) {
            stored[key] = json!(if key.ends_with("_model") {
                text.trim()
            } else {
                text
            });
        }
    }
    for key in [
        "instruction_caption_visible",
        "sketch_open",
        "generation_info_follows_selection",
        "generation_info_token_detail",
        "composition_open",
        "auto_title",
    ] {
        if let Some(value) = patch.get(key) {
            stored[key] = json!(truthy(value));
        }
    }
    for key in [
        "instruction_caption_writing_mode",
        "instruction_caption_position",
        "model_inspection_selected_models",
        "color_catalog_id",
        "ui_text_size",
    ] {
        if let Some(value) = patch.get(key) {
            stored[key] = value.clone();
        }
    }
    if let Some(patch_defaults) = patch.get("draw_defaults").filter(|v| v.is_object()) {
        // A patch may name some tabs and keys; the rest keep what is in effect now.
        let mut merged =
            normalize_user(&stored, colors, default_color, providers)["draw_defaults"].clone();
        for (tab, options) in patch_defaults.as_object().into_iter().flatten() {
            if merged.get(tab).is_none() {
                continue;
            }
            for (key, value) in options.as_object().into_iter().flatten() {
                merged[tab][key] = value.clone();
            }
        }
        stored["draw_defaults"] = merged;
    }
    let mut clean = normalize_user(&stored, colors, default_color, providers);
    let saved = |key: &str| stored[key].as_str().is_some_and(|s| !s.trim().is_empty());
    let object = clean.as_object_mut().expect("user settings");
    for &key in LEGACY_DRAW_KEYS {
        let source = key.replace("stage2_", "stage1_");
        if !saved(&source) {
            object.remove(key);
        }
    }
    if !stored["draw_defaults"].is_object() {
        object.remove("draw_defaults");
    }
    clean
}

fn model_rows(payload: &Value) -> Result<Vec<Value>, &'static str> {
    let rows = payload
        .get("data")
        .filter(|v| !v.is_null())
        .or_else(|| payload.get("models"));
    let Some(rows) = rows.and_then(Value::as_array) else {
        return Err("model list response did not contain models");
    };
    let mut result = Vec::new();
    for row in rows.iter().filter(|row| row.is_object()) {
        let text = |keys: &[&str]| {
            keys.iter()
                .filter_map(|k| row.get(*k))
                .find(|v| truthy(v))
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| python_repr(v))
                })
                .unwrap_or_default()
        };
        let id = text(&["id", "name"]);
        let id = id.trim().strip_prefix("models/").unwrap_or(id.trim());
        if id.is_empty() {
            continue;
        }
        let label = text(&["display_name", "displayName"]);
        let label = if label.trim().is_empty() {
            id
        } else {
            label.trim()
        };
        result.push(json!({"id":id,"label":label,"purposes":compatibility_purposes()}));
    }
    if result.is_empty() {
        return Err("model list response was empty");
    }
    Ok(result)
}

fn masked_secret(secret: &str) -> Value {
    let chars: Vec<char> = secret.chars().collect();
    if chars.is_empty() {
        Value::Null
    } else if chars.len() <= 8 {
        json!("****")
    } else {
        json!(format!(
            "{}...{}",
            chars[..4].iter().collect::<String>(),
            chars[chars.len() - 4..].iter().collect::<String>()
        ))
    }
}

fn normalize_models(models: &Value) -> Vec<Value> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for model in array(Some(models)).iter().filter(|m| m.is_object()) {
        let id = model
            .get("id")
            .filter(|v| truthy(v))
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| python_repr(v))
            })
            .unwrap_or_default();
        let id = id.trim().to_owned();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let label = model
            .get("label")
            .filter(|v| truthy(v))
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| python_repr(v))
            })
            .unwrap_or_else(|| id.clone());
        let label = if label.trim().is_empty() {
            id.clone()
        } else {
            label.trim().to_owned()
        };
        let mut out = Map::new();
        out.insert("id".into(), json!(id));
        out.insert("label".into(), json!(label));
        if let Some(text) = model["notes"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            out.insert("notes".into(), json!(text));
        }
        out.insert("purposes".into(), compatibility_purposes());
        if let Some(n) = model["recommendation_llm"]
            .as_i64()
            .or_else(|| model["recommendation_level"].as_i64())
        {
            out.insert("recommendation_llm".into(), json!(n.clamp(1, 5)));
        }
        for key in [
            "recommendation_vision",
            "recommendation_stage1",
            "recommendation_stage2",
            "drawing_quality_llm",
        ] {
            if let Some(n) = model[key].as_i64() {
                out.insert(key.into(), json!(n.clamp(1, 5)));
            }
        }
        for key in [
            "speed_class",
            "speed_label",
            "comment_ja",
            "comment_en",
            "eol_date",
        ] {
            if let Some(text) = model[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                out.insert(key.into(), json!(text));
            }
        }
        for key in [
            "cost_usd_llm",
            "cost_usd_vision",
            "speed_llm_seconds",
            "speed_vision_seconds",
        ] {
            if let Some(n) = model[key].as_f64().filter(|n| {
                n.is_finite()
                    && if key.starts_with("speed_") {
                        *n > 0.0
                    } else {
                        *n >= 0.0
                    }
            }) {
                // A 0 on a row marked cost_free is the one provider_catalog
                // gave; the mark brings it back, so it is not stored.
                if key.starts_with("cost_") && n == 0.0 && truthy(&model["cost_free"]) {
                    continue;
                }
                out.insert(key.into(), json!(n));
            }
        }
        for key in ["eol", "not_supported", "legacy"] {
            if model[key] == true {
                out.insert(key.into(), json!(true));
            }
        }
        for (label, key) in STORED {
            if contains(model.get("labels"), label) {
                out.insert(key.into(), json!(true));
            }
        }
        result.push(Value::Object(out));
    }
    result
}

/// Every model row of every provider in `settings` is an object, the form
/// `provider_catalog` writes its labels into.
fn model_rows_are_objects(settings: &Value) -> bool {
    settings["providers"].as_object().is_none_or(|providers| {
        providers
            .values()
            .all(|provider| array(provider.get("models")).iter().all(Value::is_object))
    })
}

fn provider_catalog(
    settings: &Value,
    order: &Value,
    include_disabled: bool,
    include_developer: bool,
    _purpose: &str,
) -> Vec<Value> {
    let providers = &settings["providers"];
    let definitions = provider_definitions_source();
    let mut result = Vec::new();
    for id in array(Some(order)).iter().filter_map(Value::as_str) {
        let provider = &providers[id];
        if provider.get("active").is_some_and(|v| !truthy(v)) {
            continue;
        }
        let builtin = definitions.iter().find(|d| d["id"] == id);
        if !include_developer && builtin.is_some_and(|d| truthy(&d["developer_only"])) {
            continue;
        }
        let hide_speed =
            !include_developer && builtin.is_some_and(|d| truthy(&d["speed_developer_only"]));
        let free = cost_free(id, builtin);
        let mut models = Vec::new();
        for model in array(provider.get("models")) {
            let model_id = model["id"].as_str().unwrap_or("");
            let enabled = provider["enabled_models"]
                .get(model_id)
                .map(truthy)
                .unwrap_or(true);
            if include_disabled
                || (enabled && model["eol"] != true && model["not_supported"] != true)
            {
                let mut row = model.clone();
                row["enabled"] = json!(enabled);
                // Shown by the name its provider's API takes (the author, 2026-11-18).
                row["label"] = json!(model_id);
                let mut shown = labelled(&row, catalog());
                // After the labels: a cost given here is no measurement, so
                // the row keeps its Measured or Unmeasured label.
                if free || model_cost_free(catalog(), id, model_id) {
                    let object = shown.as_object_mut().unwrap();
                    // Marks the given 0 so a save of this row drops it again
                    // (normalize_models): stored, it would turn the row Measured.
                    object.insert("cost_free".into(), json!(true));
                    object.entry("cost_usd_llm").or_insert(json!(0.0));
                }
                if hide_speed {
                    for key in [
                        "speed_class",
                        "speed_label",
                        "speed_llm_seconds",
                        "speed_vision_seconds",
                    ] {
                        shown.as_object_mut().unwrap().remove(key);
                    }
                }
                models.push(shown);
            }
        }
        let mut row = Map::new();
        for key in [
            "id",
            "label",
            "kind",
            "api_key_env",
            "base_url_env",
            "default_base_url",
            "requires_api_key",
        ] {
            row.insert(key.into(), provider[key].clone());
        }
        row.insert(
            "builtin".into(),
            provider.get("builtin").cloned().unwrap_or(json!(false)),
        );
        row.insert(
            "active".into(),
            provider.get("active").cloned().unwrap_or(json!(true)),
        );
        row.insert("models".into(), json!(models));
        if include_disabled {
            row.insert(
                "memo".into(),
                json!(provider["memo"].as_str().unwrap_or("")),
            );
        }
        result.push(Value::Object(row));
    }
    result
}

fn resolve_ref(
    reference: &str,
    providers: &Value,
    default_provider: &str,
    default_model: &str,
) -> Value {
    if reference.is_empty() {
        return json!({"provider":default_provider, "model":default_model});
    }
    let (qualified, model) = split_ref(reference, providers);
    if let Some(provider) = qualified {
        return json!({"provider":provider, "model":model});
    }
    let owners: Vec<&str> = providers
        .as_object()
        .into_iter()
        .flat_map(|entries| entries.iter())
        .filter(|(id, _)| !sign_in::is_service(id))
        .filter(|(_, provider)| {
            provider
                .get("active")
                .and_then(Value::as_bool)
                .unwrap_or(true)
        })
        .filter(|(_, provider)| {
            array(provider.get("models"))
                .iter()
                .any(|model| model["id"].as_str() == Some(reference))
        })
        .map(|(id, _)| id.as_str())
        .collect();
    json!({"provider":if owners.len() == 1 { owners[0] } else { default_provider }, "model":reference})
}

/// One host-neutral JSON request and answer.
#[must_use]
pub fn model_catalog_json(input: &[u8]) -> Vec<u8> {
    let request: Value = match serde_json::from_slice(input) { Ok(v) => v, Err(_) => return br#"{"schema":"inku.model-catalog.v1","outcome":"refused","reason":"invalid_json"}"#.to_vec() };
    if request.get("schema").and_then(Value::as_str) != Some("inku.model-catalog-request.v1") {
        return br#"{"schema":"inku.model-catalog.v1","outcome":"refused","reason":"invalid_schema"}"#.to_vec();
    }
    // A sign-in service's action under its general name (step 3); the old
    // names and the parts no host sends are closed (step 6).
    let mut request = request;
    if let Some(action) = request.get("action").and_then(Value::as_str) {
        match sign_in::gate(action, request.get("service").and_then(Value::as_str)) {
            Ok(Some(named)) => request["action"] = json!(named),
            Ok(None) => {}
            Err(sign_in::Refused::UnknownAction) => {
                return finish(json!({"outcome":"refused","reason":"unknown_action"}));
            }
            Err(sign_in::Refused::UnknownService) => {
                return finish(json!({"outcome":"refused","reason":"unknown_sign_in_service"}));
            }
        }
    }
    model_catalog_inside(&request, input)
}

/// The catalog's answer to a request that passed the entry's gate: the
/// core's own procedures ask their parts here, under the inside names.
pub(crate) fn model_catalog_inside(request: &Value, input: &[u8]) -> Vec<u8> {
    if request.get("action").and_then(Value::as_str) == Some("catalog") {
        static ANSWER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        return ANSWER.get_or_init(|| finish(info().clone())).clone();
    }
    let source = catalog();
    let result = match request.get("action").and_then(Value::as_str) {
        Some(
            "send_target"
            | "model_choices"
            | "model_readiness"
            | "initial_model_selection"
            | "url_valid",
        ) => routing::run(request),
        Some("recommendation_tiers") => {
            json!({"tiers": (0..=5).map(|level| (level.to_string(), json!(recommendation_tier(f64::from(level))))).collect::<Map<_, _>>()})
        }
        Some("provider_metadata") => {
            json!({"recommendation":&provider_settings::METADATA[3..8], "measurement":&provider_settings::METADATA[10..14],
            "metadata":&provider_settings::METADATA[..17], "catalog":provider_settings::METADATA})
        }
        Some("retired_providers") => json!({"providers":retired_providers()}),
        Some("sign_in_services" | "provider_groups") => sign_in::run(request),
        Some("sign_in_connection_view" | "sign_in_publication_draft") => sign_in_view::run(request),
        Some(
            "chatgpt_publication"
            | "chatgpt_publication_update"
            | "chatgpt_usable"
            | "chatgpt_offered"
            | "chatgpt_cache",
        ) => chatgpt_policy::run(request),
        Some(
            "chatgpt_auth_url"
            | "chatgpt_auth_endpoint"
            | "chatgpt_auth_claims"
            | "chatgpt_auth_callback"
            | "chatgpt_auth_tokens"
            | "chatgpt_auth_access"
            | "chatgpt_auth_session"
            | "chatgpt_auth_transition"
            | "chatgpt_auth_preserve"
            | "chatgpt_auth_discovery"
            | "chatgpt_auth_identity"
            | "chatgpt_auth_generation"
            | "chatgpt_auth_constants"
            | "chatgpt_auth_callback_client"
            | "chatgpt_auth_select"
            | "chatgpt_auth_pause_quota"
            | "chatgpt_auth_http"
            | "chatgpt_auth_key"
            | "chatgpt_auth_publication_active"
            | "chatgpt_auth_resume_quota"
            | "chatgpt_auth_quota_failure"
            | "chatgpt_auth_failure_scope"
            | "chatgpt_auth_save_check"
            | "chatgpt_auth_pending_check"
            | "chatgpt_auth_display"
            | "chatgpt_auth_refresh_profile"
            | "chatgpt_auth_revocation"
            | "chatgpt_auth_callback_query"
            | "chatgpt_auth_callback_use"
            | "chatgpt_auth_attempt"
            | "chatgpt_auth_previous"
            | "chatgpt_auth_operation"
            | "chatgpt_auth_publication_input"
            | "chatgpt_auth_delete",
        ) => chatgpt_auth_policy::run(request),
        Some("chatgpt_flow_start" | "chatgpt_flow_next") => sign_in_flow::run(request),
        Some("chatgpt_transfer_check" | "chatgpt_transfer_import") => {
            sign_in_transfer::run(request)
        }
        Some("reference_batch") => {
            let results: Vec<Value> = array(request.get("queries"))
                .iter()
                .map(|query| {
                    if ![
                        "split_ref",
                        "qualify_ref",
                        "resolve_ref",
                        "resolve_display",
                        "resolve_stage_default",
                    ]
                    .contains(&query["action"].as_str().unwrap_or(""))
                    {
                        return json!({"outcome":"refused","reason":"unknown_action"});
                    }
                    let mut input = query.as_object().cloned().unwrap_or_default();
                    input.insert("schema".into(), json!("inku.model-catalog-request.v1"));
                    input.insert("providers".into(), request["providers"].clone());
                    if !input.contains_key("language") && !request["language"].is_null() {
                        input.insert("language".into(), request["language"].clone());
                    }
                    serde_json::from_slice(&model_catalog_json(
                        &serde_json::to_vec(&input).expect("reference query"),
                    ))
                    .expect("reference answer")
                })
                .collect();
            json!({"results":results})
        }
        Some("mask_secret") => {
            let secret = request["secret"].as_str().unwrap_or("");
            json!({"masked":masked_secret(secret)})
        }
        Some("public_settings") => {
            let mut providers = Map::new();
            let defs = provider_definitions_source();
            for id in array(request.get("order")).iter().filter_map(Value::as_str) {
                let p = &request["settings"]["providers"][id];
                if p.get("active").is_some_and(|v| !truthy(v)) {
                    continue;
                }
                if request["include_developer"] == false
                    && defs
                        .iter()
                        .find(|d| d["id"] == id)
                        .is_some_and(|d| truthy(&d["developer_only"]))
                {
                    continue;
                }
                let key = request["keys"][id].as_str().unwrap_or("");
                providers.insert(id.into(), json!({"base_url":if truthy(&p["base_url"]) {p["base_url"].clone()} else {p["default_base_url"].clone()},
                    "api_key_set":!key.is_empty(), "api_key_hint":masked_secret(key), "enabled_models":p["enabled_models"], "rate_limits":p["rate_limits"]}));
            }
            json!({"settings":{"providers":providers}})
        }
        Some("provider_concurrency") => {
            let id = request["provider"].as_str().unwrap_or("");
            let definitions = provider_definitions_source();
            let limit = definitions
                .iter()
                .find(|d| d["id"] == id)
                .and_then(|d| d["max_concurrency"].as_u64())
                .unwrap_or(0);
            json!({"limit":limit})
        }
        Some("connection") => {
            let id = request["provider"].as_str().unwrap_or("");
            let provider = &request["settings"]["providers"][id];
            if !provider.is_object() {
                json!({"error":format!("unknown model provider: {id}")})
            } else {
                json!({"connection":{"id":id,"kind":if provider["kind"] == "mlx" {json!("openai_compatible")} else {provider["kind"].clone()},
                "api_profile":provider["kind"], "base_url":if truthy(&provider["base_url"]) {provider["base_url"].clone()} else {provider["default_base_url"].clone()},
                "requires_api_key":provider["requires_api_key"],"rate_limits":provider["rate_limits"]}})
            }
        }
        Some(
            "default_settings" | "normalize_settings" | "update_settings" | "validate_settings",
        ) => provider_settings::run(request),
        Some(
            "refresh_prepare" | "refresh_finish" | "access_probe" | "access_enabled"
            | "access_targets" | "access_apply",
        ) => model_refresh::run(request),
        Some("normalize_models") => json!({"models":normalize_models(&request["models"])}),
        Some("provider_catalog" | "model_offered")
            if !model_rows_are_objects(&request["settings"]) =>
        {
            json!({"outcome":"refused","reason":"invalid_settings"})
        }
        Some("provider_catalog") => {
            json!({"providers":provider_catalog(&request["settings"], &request["order"],
            request["include_disabled"].as_bool().unwrap_or(true), request["include_developer"].as_bool().unwrap_or(true),
            request["purpose"].as_str().unwrap_or(""))})
        }
        Some("model_offered") => {
            let groups = provider_catalog(
                &request["settings"],
                &request["order"],
                false,
                true,
                request["purpose"].as_str().unwrap_or(""),
            );
            let offered = groups
                .iter()
                .find(|group| group["id"] == request["provider"])
                .is_some_and(|group| {
                    array(group.get("models"))
                        .iter()
                        .any(|model| model["id"] == request["model"])
                });
            json!({"offered":offered})
        }
        Some("model_rows") => match model_rows(&request["payload"]) {
            Ok(models) => json!({"models": models}),
            Err(reason) => json!({"error":reason}),
        },
        Some("model_list_start") => {
            let kind = request["kind"].as_str().unwrap_or("");
            let base =
                crate::provider_url::api_root(kind, request["base_url"].as_str().unwrap_or(""));
            let key = request["api_key"].as_str().unwrap_or("");
            let mut headers = Map::new();
            headers.insert("Accept".into(), json!("application/json"));
            let (path, items, query) = match kind {
                "anthropic" => {
                    if !key.is_empty() {
                        headers.insert("x-api-key".into(), json!(key));
                    }
                    headers.insert("anthropic-version".into(), json!("2023-06-01"));
                    ("/v1/models", "data", json!({"limit":"1000"}))
                }
                "gemini" => {
                    if !key.is_empty() {
                        headers.insert("x-goog-api-key".into(), json!(key));
                    }
                    ("/v1beta/models", "models", json!({"pageSize":"1000"}))
                }
                _ => {
                    if !key.is_empty() {
                        headers.insert("Authorization".into(), json!(format!("Bearer {key}")));
                    }
                    ("/models", "", Value::Null)
                }
            };
            json!({"url":format!("{base}{path}"), "headers":headers, "items_key":items, "query":query, "page_limit":20})
        }
        Some("model_list_next") => {
            let page = &request["page"];
            let next = match request["kind"].as_str().unwrap_or("") {
                "anthropic" if truthy(&page["has_more"]) && truthy(&page["last_id"]) => {
                    json!({"after_id":page["last_id"]})
                }
                "gemini" if truthy(&page["nextPageToken"]) => {
                    json!({"pageToken":page["nextPageToken"]})
                }
                _ => Value::Null,
            };
            json!({"query":next})
        }
        Some("user_defaults") => json!({"settings":user_defaults()}),
        Some("options_of_work") => {
            json!({"options":crate::draw_options::options_of_work(&request["record"])})
        }
        Some("placement_of_context") => {
            json!({"placement":crate::draw_options::placement_of_context(&request["context"])})
        }
        Some("options_for_tab") => match crate::draw_options::options_for_tab(
            &request["record"],
            request["tab"].as_str().unwrap_or(""),
            &request["defaults"],
        ) {
            Some(options) => json!({"options":options}),
            None => json!({"outcome":"refused", "reason":"invalid_tab"}),
        },
        Some("options_for_recorded") => match crate::draw_options::options_for_recorded(
            &request["options"],
            request["tab"].as_str().unwrap_or(""),
            &request["defaults"],
        ) {
            Some(options) => json!({"options":options}),
            None => json!({"outcome":"refused", "reason":"invalid_tab"}),
        },
        Some("release_defaults") => {
            json!({"release":crate::draw_options::release_defaults(),
                "draw_options":crate::draw_options::DRAW_OPTIONS.iter().map(|(key, _)| *key).collect::<Vec<_>>()})
        }
        // `providers` (optional, all four): the host's own providers, shaped
        // like the catalog's `{id: {"models": [{"id"}]}}`, so a drawing
        // default on a provider only the host knows is kept.
        Some("default_draw_defaults") => {
            json!({"draw_defaults":crate::draw_options::default_draw_defaults(&Value::Null, &request["providers"])})
        }
        Some("normalize_draw_defaults") => {
            json!({"draw_defaults":crate::draw_options::normalize_draw_defaults(&request["draw_defaults"], &Value::Null, &request["color_ids"], &request["providers"])})
        }
        Some("normalize_user") => {
            json!({"settings":normalize_user(&request["settings"], &request["color_ids"], request["default_color"].as_str().unwrap_or("default"), &request["providers"])})
        }
        Some("update_user") => {
            json!({"settings":update_user(&request["settings"], &request["patch"], &request["color_ids"], request["default_color"].as_str().unwrap_or("default"), &request["providers"])})
        }
        Some("rate_limits") => {
            let gemini = request["provider"].as_str() == Some("gemini");
            let incoming = &request["value"];
            let defaults = if gemini {
                [30, 16000, 14400]
            } else {
                [0, 0, 0]
            };
            let values: Map<String, Value> = ["rpm", "tpm", "rpd"]
                .into_iter()
                .zip(defaults)
                .map(|(key, default)| {
                    let value = incoming
                        .get(key)
                        .and_then(Value::as_i64)
                        .filter(|value| (0..=1_000_000_000).contains(value))
                        .unwrap_or(default);
                    (key.to_owned(), json!(value))
                })
                .collect();
            json!({"rate_limits":values})
        }
        Some("providers") => {
            json!({"providers": provider_definitions(request["host"].as_str().unwrap_or("server"))})
        }
        Some("split_ref") => {
            let (provider, model) =
                split_ref(request["ref"].as_str().unwrap_or(""), &request["providers"]);
            json!({"provider":provider, "model":model})
        }
        Some("qualify_ref") => {
            let qualified = qualify_ref(
                request["provider"].as_str().unwrap_or(""),
                request["ref"].as_str().unwrap_or(""),
                &request["providers"],
            );
            json!({"ref":qualified})
        }
        Some("resolve_ref") => {
            let defaults = user_defaults();
            let fallback = request["default_provider"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(defaults["stage1_provider"].as_str().unwrap());
            resolve_ref(
                request["ref"].as_str().unwrap_or(""),
                &request["providers"],
                fallback,
                request["default_model"].as_str().unwrap_or(""),
            )
        }
        Some("resolve_stage_default") => {
            let settings = &request["user_settings"];
            let stage = request["stage"].as_str().unwrap_or("stage1");
            let model_key = if stage == "vision" {
                "vision_model"
            } else {
                "stage1_model"
            };
            let provider_key = if stage == "vision" {
                "vision_provider"
            } else {
                "stage1_provider"
            };
            let defaults = user_defaults();
            let default_model = defaults[model_key].as_str().unwrap();
            let model = settings[model_key]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(default_model);
            let provider = settings[provider_key]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(defaults[provider_key].as_str().unwrap());
            let reference = if split_ref(model, &request["providers"]).0.is_some() {
                model.to_owned()
            } else {
                format!("{provider}:{model}")
            };
            json!({"ref":reference})
        }
        Some("resolve_display") => {
            let reference = request["ref"].as_str().unwrap_or("");
            let providers = &request["providers"];
            let language = match sign_in::language(request) {
                Ok(language) => language,
                Err(refused) => return finish(refused),
            };
            let defaults = user_defaults();
            let fallback = request["default_provider"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(defaults["stage1_provider"].as_str().unwrap());
            let retired = retired_providers();
            let mut resolved = resolve_ref(reference, providers, fallback, "");
            let explicit = split_ref(reference, providers).0.is_some();
            let owners: Vec<&str> = providers
                .as_object()
                .into_iter()
                .flat_map(|p| p.iter())
                .filter(|(id, _)| !sign_in::is_service(id))
                .filter(|(_, p)| p.get("active").map(truthy).unwrap_or(true))
                .filter(|(_, p)| array(p.get("models")).iter().any(|m| m["id"] == reference))
                .map(|(id, _)| id.as_str())
                .collect();
            if !explicit && owners.len() != 1 {
                let previous: Vec<&str> = retired
                    .iter()
                    .filter(|p| array(p.get("models")).iter().any(|m| m["id"] == reference))
                    .filter_map(|p| p["id"].as_str())
                    .collect();
                if previous.len() == 1 {
                    resolved["provider"] = json!(previous[0]);
                }
            }
            let provider = resolved["provider"].as_str().unwrap_or("");
            let model = resolved["model"].as_str().unwrap_or("");
            let selected = providers
                .get(provider)
                .filter(|p| p.is_object())
                .or_else(|| retired.iter().find(|p| p["id"] == provider));
            let provider_label = selected
                .and_then(|p| p["label"].as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(provider);
            // A model is named by the name its provider's API takes (the author, 2026-11-18);
            // a catalog or sign-in label is no longer shown.
            let model_label = model;
            match sign_in::service(provider) {
                Some(service) => {
                    let abbreviation = service["abbreviation"].as_str().unwrap_or("");
                    let provider_label = sign_in::label(service, language);
                    // Sign in with ChatGPT is too long beside a model: SIWC / gpt-6.1-sol.
                    json!({"provider":provider,"model":model,"provider_label":provider_label,
                        "provider_abbreviation":abbreviation,"model_label":model_label,
                        "display_name":format!("{abbreviation} / {model_label}"),
                        "strip_label":strip_label::strip_label(provider_label.as_str().unwrap_or(""), Some(abbreviation), model)})
                }
                None => json!({"provider":provider,"model":model,"provider_label":provider_label,
                    "model_label":model_label,"display_name":format!("{provider_label} / {model_label}"),
                    "strip_label":strip_label::strip_label(provider_label, None, model)}),
            }
        }
        Some("strip_label") => json!({"strip_label": strip_label::strip_label(
            request["owner"].as_str().unwrap_or(""),
            request["owner_abbreviation"].as_str(),
            request["name"].as_str().unwrap_or(""),
        )}),
        Some("internal") => {
            let mut model = internal(&request["model"]);
            model["purposes"] = compatibility_purposes();
            json!({"model":model})
        }
        Some("label") => json!({"model": labelled(&request["model"], source)}),
        Some("problems") => {
            json!({"problems": problems(request.get("catalog").unwrap_or(source), &provider_order(input))})
        }
        Some("fold") => {
            let selected = contains(request.get("labels"), "eol").then_some("eol");
            json!({"fold":selected})
        }
        Some("sort") => {
            let purpose = request["purpose"].as_str().unwrap_or("none");
            let stage = request["stage"].as_str().unwrap_or("none");
            if !["none", "llm", "vision"].contains(&purpose)
                || !["none", "stage1", "stage2", "both"].contains(&stage)
            {
                json!({"outcome":"refused", "reason":"invalid_selection"})
            } else {
                let mut models: Vec<_> = array(request.get("models"))
                    .iter()
                    .map(|m| labelled(m, source))
                    .collect();
                models.sort_by_key(|m| {
                    m["selection"]["sort_keys"][purpose][stage]
                        .as_str()
                        .unwrap()
                        .to_owned()
                });
                json!({"models":models})
            }
        }
        _ => json!({"outcome":"refused", "reason":"unknown_action"}),
    };
    finish(result)
}

fn finish(result: Value) -> Vec<u8> {
    let mut output = result.as_object().cloned().unwrap_or_default();
    output.insert("schema".into(), json!("inku.model-catalog.v1"));
    output.entry("outcome").or_insert(json!("ok"));
    serde_json::to_vec(&output).expect("model catalog answer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_flags_never_affect_publication_or_ranking() {
        for flags in [
            json!(["llm"]),
            json!(["vision"]),
            json!([]),
            Value::Null,
            json!(["unknown"]),
        ] {
            let mut row = json!({"id":"a","recommendation_level":1,"recommendation_llm":4,"recommendation_vision":2,"recommendation_stage1":3});
            if !flags.is_null() {
                row["purposes"] = flags.clone();
            }
            let normalized = normalize_models(&json!([row]));
            assert_eq!(normalized[0]["purposes"], json!(["llm", "vision"]));
            assert_eq!(normalize_models(&json!(normalized)), normalized);
            let settings = json!({"providers":{"openai":{"models":[row,{"id":"b"},{"id":"retired","eol":true}],"enabled_models":{"a":true,"b":false}}}});
            let groups = provider_catalog(&settings, &json!(["openai"]), false, true, "llm");
            assert_eq!(
                groups,
                provider_catalog(&settings, &json!(["openai"]), false, true, "vision")
            );
            assert_eq!(groups[0]["models"].as_array().unwrap().len(), 1);
            let model = &groups[0]["models"][0];
            assert_eq!(model["id"], "a");
            assert_eq!(model["purposes"], json!(["llm", "vision"]));
            let selection = &model["selection"];
            for key in ["levels", "tiers", "sort_keys"] {
                assert_eq!(selection[key]["none"], selection[key]["llm"]);
                assert_eq!(selection[key]["vision"], selection[key]["llm"]);
            }
            assert_eq!(selection["levels"]["vision"]["none"], 4.0);
            assert_eq!(selection["levels"]["vision"]["stage1"], 3.0);
            let profile = json!({"published_models":["a"],"model_purposes":{"a":flags,"b":[]},"catalog":{"models":[row,{"id":"b"}]}});
            let p = chatgpt_policy::run(&json!({"action":"chatgpt_publication","profile":profile}));
            assert_eq!(
                p["publication"]["enabled_models"],
                json!({"a":true,"b":false})
            );
            assert_eq!(
                p["publication"]["models"][0]["purposes"],
                json!(["llm", "vision"])
            );
        }
    }

    /// A saved or fetched model row that is not an object is passed over, not
    /// indexed into: indexing a number or a string to write panics.
    #[test]
    fn a_model_row_that_is_not_an_object_does_not_panic() {
        let previous = json!({"models": [7, "old", null, {"id": "kept"}, {"id": "gone"}]});
        let rows = json!([1, "text", null, [], {"id": "kept"}, {"id": "new"}]);
        let prepared = model_refresh::run(
            &json!({"action": "refresh_prepare", "provider": "openai", "models": rows, "previous": previous}),
        );
        assert_eq!(
            prepared["models"],
            json!([{"id": "kept","purposes":["llm","vision"]}, {"id": "new","purposes":["llm","vision"]}])
        );
        let finished = model_refresh::run(
            &json!({"action": "refresh_finish", "models": prepared["models"], "previous": previous, "today": "2026-11-28"}),
        );
        let ids: Vec<&str> = finished["models"]
            .as_array()
            .unwrap()
            .iter()
            .map(|model| model["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["kept", "new", "gone"]);
        let applied = model_refresh::run(
            &json!({"action": "access_apply", "models": [3, {"id": "b"}], "answers": [{"retired": "2026-10-28"}, {"retired": "2026-10-29"}]}),
        );
        assert_eq!(applied["models"][0], 3);
        assert_eq!(applied["models"][1]["eol_date"], "2026-10-29");
    }

    #[test]
    fn chatgpt_auth_addendum_cases() {
        let rows: Value = serde_json::from_str(include_str!(
            "../../../../server/tests/data/chatgpt-auth-addendum-cases.json"
        ))
        .unwrap();
        for row in rows.as_array().unwrap() {
            let mut request = row["request"].clone();
            request["schema"] = json!("inku.model-catalog-request.v1");
            let actual: Value =
                serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&request).unwrap()))
                    .unwrap();
            for (key, expected) in row["expect"].as_object().unwrap() {
                assert_eq!(&actual[key], expected, "{}: {key}", row["name"]);
            }
        }
    }

    #[test]
    fn chatgpt_auth_11_15_cases() {
        let rows: Value = serde_json::from_str(include_str!(
            "../../../../server/tests/data/chatgpt-auth-11-15-cases.json"
        ))
        .unwrap();
        for row in rows.as_array().unwrap() {
            let mut request = row["request"].clone();
            request["schema"] = json!("inku.model-catalog-request.v1");
            let actual: Value =
                serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&request).unwrap()))
                    .unwrap();
            for (key, expected) in row["expect"].as_object().unwrap() {
                assert_eq!(&actual[key], expected, "{}: {key}", row["name"]);
            }
        }
    }

    /// Step 6: the rows of the parts no host sends answer as before, asked
    /// inside under their inside names.
    #[test]
    fn every_part_row_answers_inside_as_before() {
        let parts: Value =
            serde_json::from_str(include_str!("../data/sign-in-part-cases.json")).unwrap();
        let mut compared = 0;
        for key in ["auth_11_15", "auth_addendum"] {
            for row in parts[key].as_array().unwrap() {
                let mut request = row["request"].clone();
                request["schema"] = json!("inku.model-catalog-request.v1");
                let bytes = serde_json::to_vec(&request).unwrap();
                let actual: Value =
                    serde_json::from_slice(&model_catalog_inside(&request, &bytes)).unwrap();
                for (name, expected) in row["expect"].as_object().unwrap() {
                    assert_eq!(&actual[name], expected, "{}: {name}", row["name"]);
                }
                compared += 1;
            }
        }
        assert_eq!(compared, 50);
    }

    #[test]
    fn chatgpt_policy_matches_frozen_server() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../server/tests/data/provider-wire-cases.json"
        ))
        .unwrap();
        for row in array(fixture.get("chatgpt"))
            .iter()
            .filter(|row| row["request"]["schema"] == "inku.model-catalog-request.v1")
        {
            let actual: Value = serde_json::from_slice(&model_catalog_json(
                &serde_json::to_vec(&row["request"]).unwrap(),
            ))
            .unwrap();
            for (key, expected) in row["expect"].as_object().unwrap() {
                assert_eq!(&actual[key], expected, "{}: {key}", row["why"]);
            }
        }
    }

    #[test]
    fn provider_definitions_match_server_baseline() {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../server/tests/data/provider-settings-cases.json"
        ))
        .unwrap();
        assert_eq!(json!(provider_definitions("server")), cases["definitions"]);
        assert_eq!(json!(provider_definitions("macos")), cases["definitions"]);
        assert!(
            provider_definitions("android")
                .iter()
                .all(|provider| provider["id"] != "ollama")
        );
        let android = &cases["android_local"];
        let android_defs = provider_definitions("android");
        assert_eq!(android_defs[0], android["definition"]);
        assert_eq!(android_defs.len(), provider_definitions("server").len());
        let local = json!({"providers":{"local-litert-lm":{"kind":"litert_lm","active":false,
            "models":[android["model"]],"base_url":android["url"],"requires_api_key":true}}});
        let normalized =
            provider_settings::run(&json!({"action":"normalize_settings","host":"android",
            "settings":local,"order":["local-litert-lm"],"env":{}}));
        let row = &normalized["settings"]["providers"]["local-litert-lm"];
        assert_eq!(row["kind"], android["kind"]);
        assert_eq!(row["base_url"], android["url"]);
        assert_eq!(row["active"], true);
        assert_eq!(row["builtin"], true);
        assert_eq!(row["requires_api_key"], false);
        let resolved = resolve_ref(
            android["reference"].as_str().unwrap(),
            &normalized["settings"]["providers"],
            "nvidia",
            "",
        );
        assert_eq!(resolved["provider"], "local-litert-lm");
        assert_eq!(resolved["model"], "gemma-4-e2b");
        let updated = provider_settings::run(&json!({"action":"update_settings","host":"android",
            "settings":normalized["settings"],"order":normalized["order"],"env":{},
            "patch":{"providers":{"local-litert-lm":{"delete":true}}},"patch_order":["local-litert-lm"]}));
        assert_eq!(
            updated["settings"]["providers"]["local-litert-lm"]["active"],
            true
        );
        let connection: Value = serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&json!({
            "schema":"inku.model-catalog-request.v1","action":"connection","provider":"local-litert-lm","settings":updated["settings"]
        })).unwrap())).unwrap();
        assert_eq!(connection["connection"]["kind"], android["kind"]);
        assert_eq!(connection["connection"]["base_url"], android["url"]);
        let providers = &cases["reference_settings"]["providers"];
        for row in array(cases.get("references")) {
            let reference = row["ref"].as_str().unwrap();
            let (provider, model) = split_ref(reference, providers);
            assert_eq!(json!([provider, model]), row["split"]);
            let resolved = resolve_ref(reference, providers, "nvidia", "google/gemma-4-31b-it");
            assert_eq!(
                json!([resolved["provider"], resolved["model"]]),
                row["stage1"]
            );
        }
        for row in array(cases.get("user_normalization")) {
            let actual =
                normalize_user(&row["input"], &json!(["default"]), "default", &Value::Null);
            assert_eq!(actual, row["result"]);
        }
        for row in array(cases.get("user_updates")) {
            let actual = update_user(
                &row["input"],
                &row["patch"],
                &json!(["default"]),
                "default",
                &Value::Null,
            );
            assert_eq!(actual, row["result"]);
        }
        for row in array(cases.get("models_normalization")) {
            assert_eq!(json!(normalize_models(&row["input"])), row["result"]);
        }
        for row in array(cases.get("normalization")) {
            let order: Vec<String> = row["input"]["providers"]
                .as_object()
                .map(|v| v.keys().cloned().collect())
                .unwrap_or_default();
            let request = json!({"action":"normalize_settings", "settings":row["input"],"order":order,"env":{}});
            assert_eq!(provider_settings::run(&request)["settings"], row["result"]);
            let mut macos = request;
            macos["host"] = json!("macos");
            assert_eq!(provider_settings::run(&macos)["settings"], row["result"]);
        }
        for row in array(cases.get("updates")) {
            let order: Vec<String> = row["patch"]["providers"]
                .as_object()
                .map(|v| v.keys().cloned().collect())
                .unwrap_or_default();
            let request = json!({"action":"update_settings", "settings":row["input"],"patch":row["patch"],"order":[],"patch_order":order,"env":{}});
            assert_eq!(provider_settings::run(&request)["settings"], row["result"]);
            let mut macos = request;
            macos["host"] = json!("macos");
            assert_eq!(provider_settings::run(&macos)["settings"], row["result"]);
        }
        for row in array(cases.get("refresh_cases")) {
            let prepared = model_refresh::run(
                &json!({"action":"refresh_prepare","provider":row["provider"],"models":row["models"],"previous":row["previous"]}),
            );
            let finished = model_refresh::run(
                &json!({"action":"refresh_finish","models":prepared["models"],"previous":row["previous"],"today":row["today"]}),
            );
            assert_eq!(finished, row["result"]);
        }
        for row in array(cases.get("access_cases")) {
            let answer = model_refresh::run(
                &json!({"action":"access_probe", "stage":row["stage"],"status":row["status"],"text":row["text"],"today":row["today"]}),
            );
            assert_eq!(answer["answer"], row["answer"]);
        }
        let rows = json!([{"id":"a"},{"id":"b"},{"id":"old","eol":true}]);
        let targets = model_refresh::run(&json!({"action":"access_targets","models":rows}));
        assert_eq!(targets["models"].as_array().unwrap().len(), 2);
        let applied = model_refresh::run(
            &json!({"action":"access_apply","models":rows,"answers":[{},{"retired":"2026-10-28"}]}),
        );
        assert_eq!(
            applied["models"][0],
            json!({"id":"a","purposes":["llm","vision"]})
        );
        assert_eq!(applied["models"][1]["eol_date"], "2026-10-28");
        for row in array(cases.get("validation_cases")) {
            let mut request = row["input"].as_object().unwrap().clone();
            request.insert("action".into(), json!("validate_settings"));
            assert_eq!(
                provider_settings::run(&Value::Object(request)),
                row["result"]
            );
        }
        for row in array(cases.get("resolution_cases")) {
            let result = resolve_ref(
                row["ref"].as_str().unwrap(),
                &row["settings"]["providers"],
                row["settings"]["stage1_provider"].as_str().unwrap(),
                row["settings"]["stage1_model"].as_str().unwrap(),
            );
            assert_eq!(json!([result["provider"], result["model"]]), row["result"]);
        }
        for row in array(cases.get("fetch_plan_cases")) {
            let request = json!({"schema":"inku.model-catalog-request.v1","action":"model_list_start","kind":row["kind"],"base_url":row["base_url"],"api_key":row["api_key"]});
            let actual: Value =
                serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&request).unwrap()))
                    .unwrap();
            for key in ["url", "headers", "items_key", "query"] {
                assert_eq!(actual[key], row[key]);
            }
            let request = json!({"schema":"inku.model-catalog-request.v1","action":"model_list_next","kind":row["kind"],"page":row["next_page"]});
            let actual: Value =
                serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&request).unwrap()))
                    .unwrap();
            assert_eq!(actual["query"], row["next_query"]);
        }
    }

    #[test]
    fn shared_catalog_cases_keep_labels_and_picker_decisions() {
        let cases: Value =
            serde_json::from_str(include_str!("../data/model-catalog-cases.json")).unwrap();
        let source = catalog();
        assert_eq!(array(cases.get("cases")).len(), 9);
        for row in array(cases.get("cases")) {
            let model = internal(&row["model"]);
            let result = labelled(&model, source);
            assert_eq!(result["labels"], row["labels"], "{}", row["name"]);
            assert_eq!(result["fold"], row["fold"], "{}", row["name"]);
            assert_eq!(
                !result["selection"]["unselectable"].as_bool().unwrap(),
                row["publishable"]
            );
        }
        for row in array(cases.get("selection_cases")) {
            let result = labelled(&row["model"], source);
            let p = row["purpose"].as_str().unwrap();
            let s = row["stage"].as_str().unwrap();
            assert_eq!(result["selection"]["unselectable"], row["unselectable"]);
            assert_eq!(
                result["selection"]["levels"][p][s].as_f64(),
                row["level"].as_f64()
            );
            assert_eq!(
                result["selection"]["tiers"][p][s].as_u64(),
                row["tier"].as_u64(),
                "{}",
                row["name"]
            );
        }
        for row in array(cases.get("drawing_cases")) {
            let result = labelled(&row["model"], source);
            let drawing = &result["selection"]["drawing"];
            assert_eq!(
                drawing["level"].as_f64(),
                row["level"].as_f64(),
                "{}",
                row["name"]
            );
            assert_eq!(
                drawing["tier"].as_u64(),
                row["tier"].as_u64(),
                "{}",
                row["name"]
            );
            if let Some(level) = row["llm_level"].as_f64() {
                assert_eq!(
                    result["selection"]["levels"]["llm"]["none"].as_f64(),
                    Some(level)
                );
            }
        }
        for row in array(cases.get("cost_cases")) {
            let id = row["provider"].as_str().unwrap();
            let settings = json!({"providers": {id: {"models": [row["model"]]}}});
            let shown = provider_catalog(&settings, &json!([id]), true, true, "");
            let model = &shown[0]["models"][0];
            for key in ["cost_usd_llm", "cost_usd_vision"] {
                assert_eq!(
                    model.get(key).and_then(Value::as_f64),
                    row[key].as_f64(),
                    "{} {key}",
                    row["name"]
                );
            }
            assert_eq!(model["labels"], row["labels"], "{}", row["name"]);
        }
        for row in array(cases.get("cost_row_cases")) {
            assert_eq!(
                model_cost_free(
                    &row["catalog"],
                    row["provider"].as_str().unwrap(),
                    row["model"].as_str().unwrap()
                ),
                row["cost_free"],
                "{}",
                row["name"]
            );
        }
        for row in array(cases.get("normalize_cost_cases")) {
            assert_eq!(
                json!(normalize_models(&json!([row["model"]]))[0]),
                row["stored"],
                "{}",
                row["name"]
            );
        }
        for row in array(cases.get("tier_cases")) {
            assert_eq!(
                u64::from(recommendation_tier(row["level"].as_f64().unwrap())),
                row["tier"].as_u64().unwrap(),
                "{}",
                row["level"]
            );
        }
        let table = model_catalog_inside(&json!({"action":"recommendation_tiers"}), b"");
        let table: Value = serde_json::from_slice(&table).unwrap();
        assert_eq!(table["tiers"], cases["tier_table"]);
        for row in array(cases.get("sort_cases")) {
            let mut models: Vec<_> = array(row.get("models"))
                .iter()
                .map(|m| labelled(m, source))
                .collect();
            models.sort_by_key(|m| {
                m["selection"]["sort_keys"]["llm"]["none"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            });
            let ids: Vec<_> = models.iter().map(|m| m["id"].as_str().unwrap()).collect();
            assert_eq!(json!(ids), row["order"]);
        }
        for row in array(cases.get("problem_cases")) {
            let order: Vec<String> = array(row.get("provider_order"))
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            assert_eq!(json!(problems(&row["catalog"], &order)), row["problems"]);
        }
        assert!(problems(source, &[]).is_empty());
    }

    #[test]
    fn shared_model_display_cases_give_each_history_strip_name() {
        let cases: Value =
            serde_json::from_str(include_str!("../data/model-display-cases.json")).unwrap();
        assert_eq!(array(cases.get("cases")).len(), 21);
        for row in array(cases.get("cases")) {
            let request = json!({"schema":"inku.model-catalog-request.v1","action":"strip_label",
                "owner":row["owner"],"owner_abbreviation":row["owner_abbreviation"],"name":row["name"]});
            let actual: Value =
                serde_json::from_slice(&model_catalog_json(&serde_json::to_vec(&request).unwrap()))
                    .unwrap();
            assert_eq!(actual["strip_label"], row["strip_label"], "{row}");
        }
    }

    #[test]
    fn shared_sign_in_cases_answer_through_the_json_entry() {
        let cases: Value =
            serde_json::from_str(include_str!("../data/sign-in-cases.json")).unwrap();
        assert_eq!(array(cases.get("cases")).len(), 60);
        let mut answers = Map::new();
        for row in array(cases.get("cases")) {
            let actual: Value = serde_json::from_slice(&model_catalog_json(
                &serde_json::to_vec(&row["request"]).unwrap(),
            ))
            .unwrap();
            answers.insert(
                row["name"].as_str().unwrap_or("").to_owned(),
                actual.clone(),
            );
            if std::env::var_os("INKU_DUMP_SIGN_IN_ANSWERS").is_none() {
                assert_eq!(actual, row["answer"], "{}", row["name"]);
            }
        }
        if let Some(path) = std::env::var_os("INKU_DUMP_SIGN_IN_ANSWERS") {
            std::fs::write(path, Value::Object(answers).to_string()).unwrap();
        }
    }

    /// Step 3: the sign-in values moved to `sign-in-services.json` answer as
    /// the constants did.
    #[test]
    fn the_sign_in_constants_are_the_ones_the_code_held() {
        let answer: Value = serde_json::from_slice(&model_catalog_json(
            br#"{"schema":"inku.model-catalog-request.v1","action":"sign_in_auth_constants","service":"chatgpt"}"#,
        ))
        .unwrap();
        assert_eq!(
            answer,
            json!({"schema":"inku.model-catalog.v1","outcome":"ok",
                "issuer":"https://auth.openai.com",
                "authorize":"https://auth.openai.com/api/accounts/authorize",
                "token":"https://auth.openai.com/api/accounts/oauth/token",
                "resource":"https://api.openai.com/v1",
                "scopes":"openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
                "image_effects":["select_image_catalog","write_image_ddl","review_image_ddl","review_description_ddl"],
                "effects":["generate_sketch","select_description_catalog","generate_normalized_ddl","read_composition",
                    "choose_laws","choose_colors","complete_visible_ddl_holes","place_words","read_description","compose_description",
                    "write_description_ddl","generate_title"],
                "registrations":8,"callback_header_bytes":16384,
                "public_codes":["subscription_sharing_usage_limit_exceeded","subscription_sharing_user_not_eligible",
                    "subscription_sharing_unsupported_capability","subscription_sharing_route_not_supported",
                    "subscription_sharing_invalid_user","chatpass_v2_scope_not_authorized",
                    "chatpass_v2_invalid_authorization_context","subscription_sharing_usage_unavailable",
                    "subscription_sharing_user_unavailable"],
                "failure_actions":["usage","retry","consent","settings","models","edit","reconnect","diagnose"]})
        );
    }

    /// A settings row that is not an object used to panic inside the catalog;
    /// the host is told the settings are invalid instead.
    #[test]
    fn a_model_row_that_is_not_an_object_is_refused_not_panicked() {
        for action in ["provider_catalog", "model_offered"] {
            let request = json!({
                "schema": "inku.model-catalog-request.v1", "action": action,
                "order": ["openai"], "provider": "openai", "model": "x",
                "settings": {"providers": {"openai": {"id": "openai", "models": ["not-an-object"]}}},
            });
            let bytes = serde_json::to_vec(&request).unwrap();
            let answer = std::panic::catch_unwind(|| model_catalog_json(&bytes))
                .unwrap_or_else(|_| panic!("{action} panicked on a model row that is a string"));
            let answer: Value = serde_json::from_slice(&answer).unwrap();
            assert_eq!(answer["outcome"], "refused", "{action}: {answer}");
            assert_eq!(answer["reason"], "invalid_settings", "{action}: {answer}");
        }
    }
}
