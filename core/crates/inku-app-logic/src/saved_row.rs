//! Facts shared by the hosts when a pipeline performance becomes a history row.
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn plugin_facts(snapshot: &Value, input: &Value, source: &str) -> Result<(Value, Value), String> {
    let context = &input["plugin_context"];
    let has_upstream = snapshot["delivery"]["upstream_diagnostics"]
        .as_array()
        .is_some_and(|items| !items.is_empty());
    if has_upstream
        && ["enabled", "disabled", "plugin_names"]
            .iter()
            .any(|key| !context[*key].is_array())
    {
        return Err("plugin_context".into());
    }
    let mut enabled: BTreeSet<String> = context["enabled"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let disabled = context["disabled"].as_array().cloned().unwrap_or_default();
    let mut names = context["plugin_names"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut work = Vec::new();
    for definition in snapshot["config"]["definitions"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let Some(namespace) = definition["namespace"].as_str() else {
            continue;
        };
        let Some(id) = definition["id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .or_else(|| definition["heading"].as_str())
        else {
            continue;
        };
        let qualified = format!("{namespace}.{id}");
        if definition["schema"] == "inku.macro-definition.v2" {
            for language in ["ja", "en"] {
                for name in definition["names"][language]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    let visible = name;
                    work.push(json!({"name":visible,"qualified_name":qualified}));
                    enabled.insert(qualified.clone());
                    names.push(json!({"name":visible,"qualified_name":qualified,"enabled":true}));
                }
            }
        } else {
            let aliases = definition["aliases"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|alias| format!("{namespace}.{alias}"));
            for name in std::iter::once(qualified).chain(aliases) {
                enabled.insert(name.clone());
                work.push(json!(name));
                names.push(json!({"name":name,"qualified_name":name,"enabled":true}));
            }
        }
    }
    let upstream = snapshot["delivery"]["upstream_diagnostics"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if upstream.is_empty() {
        return Ok((json!(work), json!([])));
    }
    let request = json!({"source":source,"upstream_diagnostics":upstream,"enabled":enabled,"disabled":disabled,"plugin_names":names});
    let result = crate::plugin_diagnostics::explain_plugin_diagnostics(
        serde_json::to_vec(&request).map_err(|_| "plugin diagnostic request")?,
    );
    let value: Value = serde_json::from_slice(&result).map_err(|_| "plugin diagnostic result")?;
    if value["schema"] != "inku.plugin-diagnostics.v1" || !value["plugins"].is_array() {
        return Err("plugin diagnostic result".into());
    }
    Ok((json!(work), value["plugins"].clone()))
}

pub(crate) fn project(snapshot: &Value, input: &Value) -> Result<Value, String> {
    let settings = &input["host_options"];
    let performance = &input["performance_options"];
    let metadata = &input["render_metadata"];
    for (name, value) in [
        ("host_options", settings),
        ("performance_options", performance),
        ("render_metadata", metadata),
    ] {
        if !value.is_object() {
            return Err(name.into());
        }
    }
    let delivery = &snapshot["delivery"];
    let compiler = &delivery["compiler_options"];
    let score = delivery
        .get("score")
        .filter(|v| v.is_object())
        .ok_or("delivery.score")?;
    let source = snapshot["document"]["source"]
        .as_str()
        .ok_or("document.source")?;
    let (work_plugins, plugin_diagnostics) = plugin_facts(snapshot, input, source)?;
    let catalog = compiler["host"]["resolved_catalog_id"]
        .as_str()
        .ok_or("resolved_catalog_id")?;
    let canvas_id = performance["canvas_aspect_id"]
        .as_str()
        .ok_or("canvas_aspect_id")?;
    let canvas = inku_score::CANVAS_FORMAT_REGISTRY
        .iter()
        .find(|entry| entry.id == canvas_id)
        .ok_or("canvas_aspect_id")?;
    let max = &compiler["operational_resource_budget"]["maximum"];
    let limits = json!({"max_expanded_primitives":max["primitive_marks"],"max_expanded_per_instruction":max["maximum_per_template_primitive_marks"],"schema_count_max":max["maximum_resolved_count"],"max_instructions":max["object_templates"]});
    let description = if input["input_kind"] == "image" {
        ""
    } else {
        input["committed_description"].as_str().unwrap_or("")
    };
    let input_text = if input["input_kind"] == "image" {
        description
    } else {
        settings["history_input"].as_str().unwrap_or(description)
    };
    let source_text = if input["input_kind"] == "image" {
        description
    } else {
        settings["history_source_text"]
            .as_str()
            .unwrap_or(description)
    };
    let description_hash = inku_pipeline::identity::description_hash(source_text);
    let render_seed = settings["render_seed"]
        .as_u64()
        .or_else(|| {
            settings["render_seed"]
                .as_str()
                .and_then(|s| s.parse().ok())
        })
        .ok_or("render_seed")?;
    let composition_seed = match &compiler["composition_seed"] {
        Value::Null => Value::Null,
        value => json!(
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|s| s.parse::<u64>().ok()))
                .ok_or("composition_seed")?
        ),
    };
    let render_item = json!({"score":score,"render_seed":settings["render_seed"],"render_wild":performance["wild"],"render_engine_id":metadata["render_engine_id"],"render_engine_version":metadata["render_engine_version"],"render_color_catalog_id":catalog,"catalog_id":catalog});
    let render_hash = inku_pipeline::identity::render_hash(&render_item.to_string())
        .map_err(|e| e.to_string())?;
    let metrics = &input["metrics"];
    let elapsed = |key: &str| metrics[key].as_i64().unwrap_or(0);
    let usage = input["provider_usage"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let totals = crate::provider_usage::totals(&usage);
    // An explicit empty usage record and the host's lineage facts establish
    // that no model was used. Missing or null usage remains unknown.
    let no_model_used = input["input_kind"] == "direct_ddl"
        && input["earlier_sends"] != true
        && (input["has_parent"] == false || input["parent_models_unrecorded"] == true)
        && input
            .get("provider_usage")
            .and_then(Value::as_object)
            .is_some_and(|usage| usage.is_empty());
    let recorded_model = |key: &str| {
        if no_model_used {
            Value::Null
        } else {
            settings[key].clone()
        }
    };
    let mut result = json!({
      "ddl":source,"score":score,"input":input_text,"source_text":source_text,"description_hash":description_hash,
      "stage1_model":recorded_model("stage1_model"),"stage2_model":recorded_model("stage2_model"),"catalog_mode":settings["catalog_mode"],
      "catalog_id":catalog,"render_color_catalog_id":catalog,"render_color_map":performance["resolved_color_map"],
      "render_color_profile":{"id":"srgb","name":"sRGB IEC61966-2.1","standard":"IEC 61966-2-1:1999"},
      "render_canvas_aspect":canvas_id,"render_canvas_aspect_id":canvas_id,"render_canvas_aspect_ratio":canvas.ratio_f64(),
      "render_seed":render_seed,"render_wild":performance["wild"],"composition_seed":composition_seed,
      "render_engine_id":metadata["render_engine_id"],"render_engine_version":metadata["render_engine_version"],
      "variation_amplitude":compiler["stage15_variation"]["amplitude"],"variation_seed":compiler["stage15_variation"]["seed"],
      "instruction_lang_requested":settings["instruction_lang"],"instruction_lang_resolved":settings["instruction_lang_resolved"],"ui_lang":settings["ui_lang"],
      "render_limits":limits,"render_limits_source":input["render_limits_source"],
      "elapsed_stage1_ms":elapsed("stage1")+elapsed("sketch")+elapsed("catalog"),"elapsed_stage2_ms":elapsed("stage2"),
    });
    let extra = json!({
      "pipeline_variation_id":snapshot["variation_id"],"pipeline_revision":snapshot["authority"]["revision"],
      "render_hash":render_hash,"render_hash_short":render_hash[render_hash.len()-4..].to_uppercase(),
      "image_provenance":input["image_provenance"],"interpretation_seed":input["interpretation_seed"],"seed_text":input["seed_text"],
      "compiler_outcome":delivery["outcome"]
    });
    result
        .as_object_mut()
        .expect("row object")
        .extend(extra.as_object().expect("extra").clone());
    result.as_object_mut().expect("row object").extend(totals);
    let out = result.as_object_mut().expect("row object");
    if snapshot["title"]["state"] == "generated"
        && snapshot["title"]["text"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    {
        out.insert("title".into(), snapshot["title"]["text"].clone());
    }
    let reading = snapshot.get("description_ddl").filter(|v| !v.is_null());
    let (sketch_state, sketch_text) = if let Some(reading) = reading {
        match (
            reading["reading_state"].as_str(),
            reading["reading_text"].as_str(),
        ) {
            (Some("read" | "supplied"), Some(t)) if !t.is_empty() => ("supplemented", json!(t)),
            (Some("fallback"), _) => ("fallback", Value::Null),
            _ => ("off", Value::Null),
        }
    } else if let Some(sketch) = snapshot.get("sketch").filter(|v| !v.is_null()) {
        match (sketch["state"].as_str(), sketch["text"].as_str()) {
            (Some("supplemented" | "supplied"), Some(t)) if !t.is_empty() => {
                ("supplemented", json!(t))
            }
            (Some("not_needed"), _) => ("not_needed", Value::Null),
            _ => ("fallback", Value::Null),
        }
    } else {
        ("off", Value::Null)
    };
    out.insert("sketch_state".into(), json!(sketch_state));
    out.insert("sketch_text".into(), sketch_text);
    out.insert("sketch_grain".into(), Value::Null);
    out.insert("work_plugins".into(), work_plugins);
    out.insert(
        "pipeline_diagnostics".into(),
        json!({
            "upstream_diagnostics":delivery["upstream_diagnostics"],
            "downstream_diagnostics":delivery["downstream_diagnostics"],
            "resource_omissions":delivery["resource_omissions"],
            "relation_omissions":delivery["relation_omissions"],
            "render_diagnostics":metadata["execution"],
            "resource_execution":metadata["resource_execution"],
            "plugin_diagnostics":plugin_diagnostics
        }),
    );
    if metadata["render_warnings"]
        .as_array()
        .is_some_and(|warnings| !warnings.is_empty())
    {
        out.insert(
            "render_warnings".into(),
            metadata["render_warnings"].clone(),
        );
        out.get_mut("pipeline_diagnostics").expect("diagnostics")["render_warnings"] =
            metadata["render_warnings"].clone();
    }
    for key in ["catalog_reading", "description_ddl", "image_ddl"] {
        if let Some(value) = snapshot.get(key).filter(|v| !v.is_null()) {
            out.insert(key.into(), value.clone());
        }
    }
    if !out.contains_key("image_ddl")
        && let Some(image) = input.get("image_ddl").filter(|value| !value.is_null())
    {
        out.insert("image_ddl".into(), image.clone());
    }
    if reading.is_some() {
        out.insert(
            "elapsed_read_and_draw_ms".into(),
            json!(elapsed("read_and_draw")),
        );
    }
    if out.contains_key("image_ddl") {
        out.insert("elapsed_image_ms".into(), json!(elapsed("image")));
    }
    if input["input_kind"] == "description" {
        let route = settings["route"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("stages");
        out.insert("draw_route".into(), json!(route));
        out.insert(
            "sketch_requested".into(),
            json!(if input["sketch_request"]["mode"] == "off" {
                "0"
            } else {
                "1"
            }),
        );
        out.insert(
            "composition_requested".into(),
            json!(if route == "stages" || settings["composition"] == "on" {
                "1"
            } else {
                "0"
            }),
        );
        // The process words (P9, 2026-12-06) as they took effect: only read
        // and draw gives them to the writer, so the stages record "0" even
        // when a request or a parent asked for them.
        out.insert(
            "kotei_requested".into(),
            json!(if route == "read_and_draw" && settings["kotei"] == "on" {
                "1"
            } else {
                "0"
            }),
        );
    }
    let mut options_record = Value::Object(out.clone());
    options_record["placement"] = inku_pipeline::draw_options::placement_of_context(snapshot);
    options_record["render_wild"] = json!(if performance["wild"] == true {
        "1"
    } else {
        "0"
    });
    out.insert(
        "draw_options".into(),
        inku_pipeline::draw_options::options_of_work(&options_record),
    );
    let parent = input["has_parent"].as_bool().unwrap_or(false);
    let kind = settings["derivation_kind"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            if matches!(
                input["derivation_kind"].as_str(),
                Some("legacy_ddl_fork" | "variation_ddl_fork")
            ) {
                "ddl_edit".into()
            } else {
                "description_edit".into()
            }
        });
    out.insert(
        "derivation_kind".into(),
        if parent { json!(kind) } else { Value::Null },
    );
    Ok(result)
}
