//! Stateless routing and selection decisions; credentials and transport stay with hosts.
use super::*;
use crate::prompts::LlmStage;

fn refused(reason: &str) -> Value {
    json!({"outcome":"refused", "reason":reason})
}

fn operation(request: &Value) -> Result<(&'static str, bool), &'static str> {
    let host = request["host"].as_str().unwrap_or("");
    if !["server", "swift", "android"].contains(&host) {
        return Err("invalid_host");
    }
    match request["operation"].as_str().unwrap_or("") {
        "pipeline" => {
            let tag = request["effect"].as_str().ok_or("invalid_effect")?;
            let stage = LlmStage::ALL
                .into_iter()
                .find(|s| s.action_name() == tag)
                .ok_or("invalid_effect")?;
            Ok((if stage.with_images() { "vision" } else { "llm" }, true))
        }
        "vision_advice" | "camera" => Ok(("vision", true)),
        "camera_observation" => Ok(("vision", false)),
        "okugaki" => Ok(("vision", host != "android")),
        "demo" => Ok(("llm", host == "server")),
        "model_inspection" => match request["inspection_kind"].as_str() {
            Some("text") => Ok(("llm", false)),
            Some("image") => Ok(("vision", host == "android")),
            _ => Err("invalid_inspection_kind"),
        },
        _ => Err("invalid_operation"),
    }
}

/// This check only rejects URL components prohibited by every host. Each host
/// still validates its own schemes, network permissions and URL syntax.
fn url_valid(url: &str) -> bool {
    if url.contains(['?', '#']) {
        return false;
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or("");
    !authority.contains('@')
}

fn providers(request: &Value) -> Result<Value, &'static str> {
    let rows = request["providers"]
        .as_object()
        .ok_or("invalid_providers")?;
    if rows
        .iter()
        .any(|(id, row)| id.is_empty() || !row.is_object() || sign_in::is_service(id))
    {
        return Err("invalid_providers");
    }
    for (id, row) in rows {
        if row["api_key"].as_str().is_some_and(|key| !key.is_empty()) {
            return Err("secret_not_allowed");
        }
        if row
            .get("id")
            .is_some_and(|value| !value.is_null() && value.as_str() != Some(id))
            || row
                .get("active")
                .is_some_and(|v| !v.is_null() && !v.is_boolean())
            || row
                .get("requires_api_key")
                .is_some_and(|v| !v.is_null() && !v.is_boolean())
            || ["label", "kind", "base_url", "default_base_url"]
                .iter()
                .any(|key| {
                    row.get(*key)
                        .is_some_and(|v| !v.is_null() && !v.is_string())
                })
            || row.get("models").is_some_and(|value| {
                !value.is_null()
                    && !value.as_array().is_some_and(|models| {
                        models.iter().all(|model| {
                            model.is_object()
                                && model["id"].as_str().is_some_and(|id| !id.is_empty())
                        })
                    })
            })
            || row.get("enabled_models").is_some_and(|value| {
                !value.is_null()
                    && !value
                        .as_object()
                        .is_some_and(|enabled| enabled.values().all(Value::is_boolean))
            })
        {
            return Err("invalid_providers");
        }
    }
    let host = request["host"].as_str().unwrap_or("");
    let mut merged = Map::new();
    let definitions: Vec<Value> = provider_definitions("server")
        .into_iter()
        .chain(provider_definitions(host))
        .collect();
    for definition in &definitions {
        if let Some(id) = definition["id"].as_str() {
            merged.insert(id.to_owned(), json!({"active":false,"models":[]}));
        }
    }
    for (id, row) in rows {
        let mut row = row.clone();
        row["id"] = json!(id);
        if let Some(models) = row.get("models").filter(|models| !models.is_null()) {
            row["models"] = json!(normalize_models(models));
        }
        if row["active"].is_null() {
            row.as_object_mut().unwrap().remove("active");
        }
        if row["label"].is_null() {
            let label = definitions
                .iter()
                .find(|definition| definition["id"] == *id)
                .and_then(|definition| definition["label"].as_str().map(str::to_owned))
                .unwrap_or_else(|| id.clone());
            row["label"] = json!(label);
        }
        merged.insert(id.clone(), row);
    }
    Ok(Value::Object(merged))
}

fn sign_in_state(
    request: &Value,
    model: &str,
    purpose: &str,
    allowed: bool,
) -> (bool, Option<&'static str>) {
    if !allowed {
        return (false, Some("chatgpt_operation_not_supported"));
    }
    let sign_in = &request["sign_in"];
    if sign_in["connected"] != true || sign_in["eligible"] != true {
        return (false, Some("chatgpt_not_connected"));
    }
    let owner = sign_in["owner"].as_str().filter(|s| !s.is_empty());
    let profile = sign_in["profile_id"].as_str().filter(|s| !s.is_empty());
    let generation = sign_in["generation"].as_u64().filter(|n| *n > 0);
    if owner.is_none()
        || profile.is_none()
        || generation.is_none()
        || sign_in["owner"] != sign_in["active_owner"]
        || sign_in["profile_id"] != sign_in["active_profile_id"]
        || sign_in["generation"] != sign_in["active_generation"]
    {
        return (false, Some("chatgpt_session_changed"));
    }
    let answer = |purpose| {
        chatgpt_policy::run(
            &json!({"action":"chatgpt_offered", "models":sign_in["models"], "model":model, "purpose":purpose}),
        )["offered"]
            == true
    };
    let camera_requires_llm = request["host"] == "android" && request["operation"] == "camera";
    if answer(purpose) && (!camera_requires_llm || answer("llm")) {
        (true, None)
    } else {
        (false, Some("chatgpt_unpublished"))
    }
}

/// What one request fixes for every model it asks about: built once, then
/// borrowed by each per-model decision.
struct Route {
    purpose: &'static str,
    plan_allowed: bool,
    providers: Value,
    settings: Value,
    fallback: String,
    fallback_model: String,
    builtin: Vec<Value>,
    groups: std::cell::RefCell<std::collections::HashMap<(String, &'static str), Vec<Value>>>,
}

fn route(request: &Value) -> Result<Route, Value> {
    let (purpose, plan_allowed) = operation(request).map_err(refused)?;
    let stage = match request["stage"].as_str() {
        Some(stage @ ("stage1" | "stage2" | "vision")) => stage,
        _ => return Err(refused("invalid_stage")),
    };
    let providers = providers(request).map_err(refused)?;
    if !request["keys"].is_object()
        || request["keys"]
            .as_object()
            .unwrap()
            .values()
            .any(|v| !v.is_boolean())
    {
        return Err(refused("invalid_keys"));
    }
    let user = &request["user_settings"];
    if !user.is_null() && !user.is_object() {
        return Err(refused("invalid_user_settings"));
    }
    let defaults = user_defaults();
    let provider_key = format!("{stage}_provider");
    let model_key = format!("{stage}_model");
    let fallback = user[&provider_key]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| defaults[&provider_key].as_str())
        .unwrap_or("")
        .to_owned();
    let fallback_model = user[&model_key]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| defaults[&model_key].as_str())
        .unwrap_or("")
        .to_owned();
    let builtin = provider_definitions("server")
        .into_iter()
        .chain(provider_definitions(
            request["host"].as_str().unwrap_or("server"),
        ))
        .collect();
    let settings = json!({"providers":providers});
    Ok(Route {
        purpose,
        plan_allowed,
        providers,
        settings,
        fallback,
        fallback_model,
        builtin,
        groups: Default::default(),
    })
}

impl Route {
    fn groups(&self, provider: &str, purpose: &'static str) -> Vec<Value> {
        self.groups
            .borrow_mut()
            .entry((provider.to_owned(), purpose))
            .or_insert_with(|| {
                provider_catalog(&self.settings, &json!([provider]), false, true, purpose)
            })
            .clone()
    }
}

fn send_target(request: &Value, inspection_ignores_publication: bool) -> Value {
    let route = match route(request) {
        Ok(route) => route,
        Err(refusal) => return refusal,
    };
    let reference = match request.get("ref") {
        None | Some(Value::Null) => route.fallback_model.as_str(),
        Some(Value::String(s)) if s.is_empty() => route.fallback_model.as_str(),
        Some(Value::String(s)) => s,
        _ => return refused("invalid_ref"),
    };
    send_target_with(request, &route, reference, inspection_ignores_publication)
}

fn send_target_with(
    request: &Value,
    route: &Route,
    reference: &str,
    inspection_ignores_publication: bool,
) -> Value {
    let Route {
        purpose,
        plan_allowed,
        providers,
        fallback,
        fallback_model,
        ..
    } = route;
    let (purpose, plan_allowed) = (*purpose, *plan_allowed);
    if reference == "chatgpt" || reference == "chatgpt:" {
        return json!({"provider":"chatgpt","model":"","purpose":purpose,"offered":false,"available":false,"reason":"provider_selection_required","connection":null});
    }
    let resolved = resolve_ref(reference, providers, fallback, fallback_model);
    let provider = resolved["provider"].as_str().unwrap_or("");
    let model = resolved["model"].as_str().unwrap_or("");
    if provider.is_empty() || model.is_empty() {
        return json!({"provider":provider,"model":model,"purpose":purpose,"offered":false,"available":false,"reason":"provider_selection_required","connection":null});
    }
    if sign_in::is_service(provider) {
        let (offered, reason) = sign_in_state(request, model, purpose, plan_allowed);
        let connection = json!({"id":provider,"kind":sign_in::chatgpt()["kind"],"api_profile":sign_in::chatgpt()["kind"],"base_url":null,"requires_api_key":false,"rate_limits":null,"max_concurrency":0});
        return json!({"provider":provider,"model":model,"purpose":purpose,"offered":offered,"available":reason.is_none(),"reason":reason,"connection":connection});
    }
    let row = &providers[provider];
    let builtin = route.builtin.iter().find(|p| p["id"] == provider);
    let fallback_definition =
        builtin.or_else(|| retired_providers().iter().find(|p| p["id"] == provider));
    if !row.is_object() && fallback_definition.is_none() {
        return json!({"provider":provider,"model":model,"purpose":purpose,"offered":false,"available":false,"reason":"provider_not_found","connection":null});
    }
    let definition = fallback_definition.unwrap_or(&Value::Null);
    let choose = |key: &str| {
        row.get(key)
            .filter(|v| !v.is_null())
            .or_else(|| definition.get(key))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let kind = choose("kind");
    let requires_key = row["requires_api_key"]
        .as_bool()
        .or_else(|| definition["requires_api_key"].as_bool())
        .unwrap_or(false);
    let base = row["base_url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| row["default_base_url"].as_str().filter(|s| !s.is_empty()))
        .or_else(|| definition["default_base_url"].as_str())
        .unwrap_or("");
    let allowed_url = url_valid(base);
    let connection = json!({"id":provider,"kind":if kind == "mlx" {json!("openai_compatible")} else {kind.clone()},
        "api_profile":kind, "base_url":if allowed_url {json!(base)} else {Value::Null}, "requires_api_key":requires_key,
        "rate_limits":provider_settings::limits(&row["rate_limits"], provider),
        "max_concurrency":definition["max_concurrency"].as_u64().unwrap_or(0)});
    let groups = route.groups(provider, purpose);
    let offered_for_purpose = |groups: &[Value]| {
        groups
            .iter()
            .flat_map(|group| array(group.get("models")))
            .any(|m| m["id"] == model && m["selection"]["unselectable"] != true)
    };
    let camera_requires_llm = request["host"] == "android" && request["operation"] == "camera";
    let offered = offered_for_purpose(&groups)
        && (!camera_requires_llm || offered_for_purpose(&route.groups(provider, "llm")));
    let reason = if !row.is_object() || row["active"] == false {
        Some("provider_not_found")
    } else if !offered
        && !(inspection_ignores_publication && request["operation"] == "model_inspection")
    {
        Some("model_not_offered")
    } else if requires_key && request["keys"][provider] != true {
        Some("api_key_missing")
    } else if base.is_empty() || kind.is_null() {
        Some("provider_configuration_invalid")
    } else if !allowed_url {
        Some("provider_url_invalid")
    } else {
        None
    };
    json!({"provider":provider,"model":model,"purpose":purpose,"offered":offered,"available":reason.is_none(),"reason":reason,"connection":connection})
}

fn model_choices(request: &Value) -> Value {
    let (purpose, _) = match operation(request) {
        Ok(v) => v,
        Err(e) => return refused(e),
    };
    let providers = match providers(request) {
        Ok(v) => v,
        Err(e) => return refused(e),
    };
    let language = match sign_in::language(request) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if !request["keys"].is_object()
        || request["keys"]
            .as_object()
            .unwrap()
            .values()
            .any(|v| !v.is_boolean())
    {
        return refused("invalid_keys");
    }
    if !matches!(
        request["stage"].as_str(),
        Some("stage1" | "stage2" | "vision")
    ) {
        return refused("invalid_stage");
    }
    if !request["user_settings"].is_null() && !request["user_settings"].is_object() {
        return refused("invalid_user_settings");
    }
    let route = match route(request) {
        Ok(route) => route,
        Err(refusal) => return refusal,
    };
    let order: Vec<&str> = providers
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let rows = provider_catalog(
        &json!({"providers":providers}),
        &json!(order),
        true,
        true,
        purpose,
    );
    let mut groups = Map::new();
    for row in rows {
        let id = row["id"].as_str().unwrap_or("");
        if id.is_empty() {
            continue;
        }
        let mut models = Vec::new();
        for model in array(row.get("models")) {
            let model_id = model["id"].as_str().unwrap_or("");
            if model_id.is_empty() {
                continue;
            }
            let target = send_target_with(request, &route, &format!("{id}:{model_id}"), false);
            let blocked = model["selection"]["unselectable"] == true;
            let reason = if blocked {
                json!("model_unselectable")
            } else {
                target["reason"].clone()
            };
            models.push(json!({"id":model_id,"label":model_id,"ref":format!("{id}:{model_id}"),"offered":target["offered"],"available":reason.is_null(),"reason":reason,"selection":model["selection"]}));
        }
        groups.insert(
            id.to_owned(),
            json!({"id":id,"label":row["label"],"models":models}),
        );
    }
    let mut sign_in_first = Vec::new();
    if request["sign_in"]["connected"] == true {
        let mut models = Vec::new();
        for model in array(request["sign_in"].get("models")) {
            let Some(id) = model["id"].as_str().filter(|id| !id.is_empty()) else {
                continue;
            };
            let target = send_target_with(request, &route, &format!("chatgpt:{id}"), false);
            models.push(json!({"id":id,"label":id,"ref":format!("chatgpt:{id}"),"offered":target["offered"],"available":target["available"],"reason":target["reason"]}));
        }
        groups.insert("chatgpt".into(), json!({"id":"chatgpt","label":sign_in::label(sign_in::chatgpt(), language),"models":models}));
        sign_in_first.push("chatgpt");
    }
    json!({"purpose":purpose,"groups":groups,"sign_in_first":sign_in_first})
}

/// How ready the selected model is, from the groups a host lists: `groups` is
/// `[{id, requires_api_key?, api_key_set?, models:[{ref, available?, reason?,
/// unselectable?}]}]` (`available`/`reason` are the routing answer of
/// `model_choices` for that model, absent while unknown), `selected` is the
/// chosen reference and `plan_available` whether the ChatGPT plan is usable.
/// The answer is `{state, provider?, alternative}`; wording and which action
/// to offer (settings or choose again) stay with the host, which also owns the
/// loading state and a device's own download state.
fn model_readiness(request: &Value) -> Value {
    let Some(groups) = request["groups"].as_array() else {
        return refused("invalid_groups");
    };
    let Some(selected) = request["selected"].as_str() else {
        return refused("invalid_selected");
    };
    let plan_available = request["plan_available"] == true;
    let key_missing = |group: &Value| {
        group["id"] != "chatgpt"
            && group["requires_api_key"] == true
            && group["api_key_set"] == false
    };
    let models: Vec<(&Value, &Value)> = groups
        .iter()
        .flat_map(|group| {
            array(group.get("models"))
                .iter()
                .map(move |model| (group, model))
        })
        .collect();
    let chosen = models.iter().find(|(_, model)| model["ref"] == selected);
    let state = |state: &str| json!({"state":state,"alternative":false});
    if selected.starts_with("chatgpt:") {
        if !plan_available {
            return state("chatgpt_unavailable");
        }
        if chosen.is_none() {
            return state("chatgpt_unpublished");
        }
    }
    if models.is_empty() {
        return state("no_models");
    }
    let Some((group, model)) = chosen else {
        return state("not_offered");
    };
    if model["reason"] == "api_key_missing" || key_missing(group) {
        let alternative = models.iter().any(|(other, candidate)| {
            other["id"] != group["id"]
                && candidate["available"] != false
                && !key_missing(other)
                && candidate["unselectable"] != true
                && (other["id"] != "chatgpt" || plan_available)
        });
        return json!({"state":"api_key_missing","provider":group["id"],"alternative":alternative});
    }
    if model["available"] == false {
        return state("unavailable");
    }
    state("ready")
}

pub(super) fn run(request: &Value) -> Value {
    match request["action"].as_str().unwrap_or("") {
        "send_target" => send_target(request, true),
        "model_choices" => model_choices(request),
        "model_readiness" => model_readiness(request),
        "url_valid" => match request["url"].as_str() {
            Some(url) => json!({"valid":url_valid(url)}),
            None => refused("invalid_url"),
        },
        "initial_model_selection" => match request["host"].as_str() {
            Some("android") => {
                json!({"stage1_model":"local-litert-lm:gemma-4-e2b","stage2_model":"local-litert-lm:gemma-4-e2b"})
            }
            Some("swift" | "server") => {
                let defaults = user_defaults();
                let known = draw_option_providers(&defaults, &json!({}));
                json!({"stage1_model":qualify_ref(defaults["stage1_provider"].as_str().unwrap_or(""), defaults["stage1_model"].as_str().unwrap_or(""), &known),
                    "stage2_model":qualify_ref(defaults["stage2_provider"].as_str().unwrap_or(""), defaults["stage2_model"].as_str().unwrap_or(""), &known)})
            }
            _ => refused("invalid_host"),
        },
        _ => refused("unknown_action"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merge(target: &mut Value, changes: &Value) {
        if let (Some(target), Some(changes)) = (target.as_object_mut(), changes.as_object()) {
            for (key, value) in changes {
                if value.is_object() && target.get(key).is_some_and(Value::is_object) {
                    merge(target.get_mut(key).unwrap(), value);
                } else {
                    target.insert(key.clone(), value.clone());
                }
            }
        }
    }

    fn contains_expected(actual: &Value, expected: &Value, path: &str) {
        if let Some(expected) = expected.as_object() {
            let actual = actual
                .as_object()
                .unwrap_or_else(|| panic!("{path}: expected object, got {actual}"));
            for (key, value) in expected {
                contains_expected(
                    actual
                        .get(key)
                        .unwrap_or_else(|| panic!("{path}: missing {key}")),
                    value,
                    &format!("{path}.{key}"),
                );
            }
        } else if let Some(expected) = expected.as_array() {
            let actual = actual
                .as_array()
                .unwrap_or_else(|| panic!("{path}: expected array, got {actual}"));
            assert_eq!(actual.len(), expected.len(), "{path}");
            for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                contains_expected(actual, expected, &format!("{path}[{index}]"));
            }
        } else {
            assert_eq!(actual, expected, "{path}");
        }
    }

    #[test]
    fn shared_readiness_cases_are_answered_by_the_core() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../data/model-routing-cases.json")).unwrap();
        let cases = fixture["readiness_cases"].as_array().unwrap();
        assert!(cases.len() >= 12);
        for case in cases {
            let mut request = case["request"].clone();
            request["schema"] = json!("inku.model-catalog-request.v1");
            request["action"] = json!("model_readiness");
            let bytes = serde_json::to_vec(&request).unwrap();
            let answer: Value = serde_json::from_slice(&model_catalog_json(&bytes)).unwrap();
            contains_expected(&answer, &case["expected"], case["name"].as_str().unwrap());
        }
    }

    #[test]
    fn shared_routing_cases_exercise_json_actions() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../data/model-routing-cases.json")).unwrap();
        assert_eq!(fixture["schema"], "inku.model-routing-cases.v1");
        let mut actions = std::collections::BTreeSet::new();
        for case in fixture["cases"].as_array().unwrap() {
            let mut request = fixture["base"].clone();
            merge(&mut request, &case["request"]);
            actions.insert(request["action"].as_str().unwrap().to_owned());
            let bytes = serde_json::to_vec(&request).unwrap();
            let answer: Value = serde_json::from_slice(&model_catalog_json(&bytes)).unwrap();
            assert_eq!(answer["schema"], "inku.model-catalog.v1");
            contains_expected(&answer, &case["expected"], case["name"].as_str().unwrap());
            assert!(answer.get("api_key").is_none());
            assert!(answer["connection"].get("api_key").is_none());
        }
        assert_eq!(
            actions,
            [
                "initial_model_selection",
                "model_choices",
                "send_target",
                "url_valid"
            ]
            .into_iter()
            .map(str::to_owned)
            .collect()
        );
    }
}
