//! Pure ChatGPT plan publication policy; the host owns storage and HTTP.
use super::sign_in::{chatgpt, count};
use super::*;

fn cache_seconds() -> f64 {
    count(&chatgpt()["models"]["cache_seconds"]) as f64
}

fn publication(profile: &Value, input_models: &Value, assessments: &Value) -> Value {
    let rows = if input_models.is_array() {
        input_models
    } else {
        &profile["catalog"]["models"]
    };
    let selected = array(profile.get("published_models"));
    let mut annotated = Vec::new();
    for model in array(Some(rows)) {
        let id = model["id"].as_str().unwrap_or("");
        let assessment = &assessments[id];
        let mut shared = assessment.as_object().cloned().unwrap_or_default();
        shared.remove("id");
        shared.remove("label");
        shared.remove("unsupported_purposes");
        shared.remove("allowed_unsupported_purposes");
        let tags = labels(&Value::Object(shared.clone()), catalog());
        let mut shown = model.as_object().cloned().unwrap_or_default();
        shown.extend(shared);
        shown.insert(
            "enabled".into(),
            json!(
                selected.contains(&json!(id))
                    && !truthy(&assessment["not_supported"])
                    && !truthy(&assessment["eol"])
                    && !truthy(&model["eol"])
            ),
        );
        let mut annotated_row = labelled(&Value::Object(shown), catalog());
        annotated_row["labels"] = json!(tags);
        annotated_row["fold"] = fold_of(&tags);
        annotated.push(annotated_row);
    }
    let enabled: Map<String, Value> = annotated
        .iter()
        .map(|m| {
            (
                m["id"].as_str().unwrap_or("").to_owned(),
                m["enabled"].clone(),
            )
        })
        .collect();
    json!({"profile_id":profile["id"],"generation":profile["generation"],"models":annotated,
        "enabled_models":enabled,"model_labels":catalog()["labels"],"assessment_keys":ASSESSMENT})
}

pub(super) fn run(request: &Value) -> Value {
    let profile = &request["profile"];
    match request["action"].as_str().unwrap_or("") {
        "chatgpt_usable" => {
            json!({"purposes":compatibility_purposes()})
        }
        "chatgpt_publication" => {
            json!({"publication":publication(profile, &request["models"], &request["assessments"])})
        }
        "chatgpt_offered" => {
            let model = &request["model"];
            json!({"offered":array(request.get("models")).iter().any(|m| &m["id"] == model && truthy(&m["enabled"]) && !truthy(&m["not_supported"]) && !truthy(&m["eol"]))})
        }
        "chatgpt_cache" => {
            let now = request["now"].as_f64().unwrap_or(0.0);
            json!({"fresh": !truthy(&request["force"]) && truthy(&request["cache"]) && request["cache"]["expires_at"].as_f64().is_some_and(|expiry| expiry > now), "expires_at":now + cache_seconds()})
        }
        "chatgpt_publication_update" => {
            let mut profile = profile.clone();
            let rows = array(profile["catalog"].get("models"));
            let offered: Vec<Value> = rows.iter().map(|m| m["id"].clone()).collect();
            let selected = &request["selected"];
            if !selected.is_null()
                && (!selected.is_array()
                    || array(Some(selected)).iter().any(|m| !offered.contains(m)))
            {
                return json!({"error":"chatgpt_model_not_offered"});
            }
            if let Some(rows) = profile["catalog"]["models"].as_array_mut() {
                for row in rows.iter_mut().filter(|row| row.is_object()) {
                    row["purposes"] = compatibility_purposes();
                }
            }
            if !selected.is_null() {
                if array(Some(selected)).iter().any(|id| {
                    let assessment = &request["assessments"][id.as_str().unwrap_or("")];
                    truthy(&assessment["not_supported"])
                        || truthy(&assessment["eol"])
                        || array(profile["catalog"].get("models"))
                            .iter()
                            .any(|row| row["id"] == *id && truthy(&row["eol"]))
                }) {
                    return json!({"error":"chatgpt_model_not_offered"});
                }
                let mut unique = Vec::new();
                for id in array(Some(selected)) {
                    if !unique.contains(id) {
                        unique.push(id.clone());
                    }
                }
                profile["published_models"] = json!(unique);
            }
            json!({"profile":profile})
        }
        _ => json!({"error":"unknown_action"}),
    }
}
