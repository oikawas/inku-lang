//! What a work's provider sends used, and which prompts a work kept: the rules the
//! Server's `pipeline_product` and the saved row share (K9 B1a).
//!
//! The record is `provider_usage`, an object by stage; each stage holds `sends`,
//! `unreported_sends`, `input_tokens`, `output_tokens` and `cached_input_tokens`
//! (null until a send reports it), plus `output_limit_cuts`, `reduced_sends` and
//! `thinking_sent` only once a send made them. The Server, the Android host (since
//! I-762) and the Swift host (since I-761, 2026-12-07) pass each send's tokens and
//! `thinking_sent`. A stage whose sends named their action (`send_action`, the
//! send's tag, 2026-12-10) also holds `actions`, the same counts by action:
//! `sends`, `unreported_sends` and the three token counts, which add up to the
//! stage's own when every send named one.

use inku_pipeline::prompts::LlmStage;
use serde_json::{Map, Value, json};

const COUNTS: [&str; 3] = ["input_tokens", "output_tokens", "cached_input_tokens"];

fn total(entries: &[&Value], key: &str) -> Value {
    let mut seen = false;
    let mut sum = 0_i64;
    let mut sent = false;
    for entry in entries {
        sent |= entry["sends"].as_i64().unwrap_or(0) > 0;
        if let Some(n) = entry[key].as_i64() {
            seen = true;
            sum += n;
        }
    }
    // A count no send reported is null; a work that sent nothing used 0.
    if seen || !sent {
        json!(sum)
    } else {
        Value::Null
    }
}

/// The token columns of a performance from its sends by stage. Stage 2 is hole
/// completion and Stage 1 every other send, so the two add up to the total.
pub(crate) fn totals(usage: &Map<String, Value>) -> Map<String, Value> {
    let all: Vec<&Value> = usage.values().collect();
    let stage1: Vec<&Value> = usage
        .iter()
        .filter(|(name, _)| name.as_str() != "stage2")
        .map(|(_, v)| v)
        .collect();
    let stage2: Vec<&Value> = usage
        .iter()
        .filter(|(name, _)| name.as_str() == "stage2")
        .map(|(_, v)| v)
        .collect();
    let mut out = Map::new();
    for (name, entries, key) in [
        ("tokens_in", &all, "input_tokens"),
        ("tokens_out", &all, "output_tokens"),
        ("tokens_in_stage1", &stage1, "input_tokens"),
        ("tokens_out_stage1", &stage1, "output_tokens"),
        ("tokens_in_stage2", &stage2, "input_tokens"),
        ("tokens_out_stage2", &stage2, "output_tokens"),
    ] {
        out.insert(name.into(), total(entries, key));
    }
    out.insert(
        "provider_usage".into(),
        if usage.is_empty() {
            Value::Null
        } else {
            Value::Object(usage.clone())
        },
    );
    out
}

fn usage_of(request: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    match request.get("provider_usage") {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(map)) => Ok(map.clone()),
        Some(_) => Err("provider_usage".into()),
    }
}

/// `usage_totals`: `{"provider_usage": {...}|null}` to the token columns.
pub(crate) fn totals_answer(request: &Map<String, Value>) -> Result<Value, String> {
    let mut answer = totals(&usage_of(request)?);
    answer.insert("outcome".into(), json!("ok"));
    Ok(Value::Object(answer))
}

fn thinking_labels(thinking: &Value) -> Vec<String> {
    let Some(thinking) = thinking.as_object() else {
        return Vec::new();
    };
    let mut labels = Vec::new();
    for field in thinking
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let param = field["param"].as_str().unwrap_or_default();
        let text = match &field["value"] {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        labels.push(format!("{param}={text}"));
    }
    match thinking.get("default") {
        None | Some(Value::Null) => {}
        Some(Value::String(text)) => labels.push(format!("default:{text}")),
        Some(other) => labels.push(format!("default:{other}")),
    }
    labels
}

fn count(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|float| float as i64))
}

fn new_entry() -> Value {
    json!({"sends": 0, "unreported_sends": 0, "input_tokens": null,
           "output_tokens": null, "cached_input_tokens": null})
}

fn bump(entry: &mut Map<String, Value>, key: &str) {
    let next = entry.get(key).and_then(Value::as_i64).unwrap_or(0) + 1;
    entry.insert(key.into(), json!(next));
}

/// One send's sends and counts: an unreported send is counted apart, and a
/// count stays null until a send reports it.
fn add_counts(entry: &mut Map<String, Value>, used: Option<&Map<String, Value>>) {
    bump(entry, "sends");
    match used {
        None => bump(entry, "unreported_sends"),
        Some(used) => {
            for key in COUNTS {
                if let Some(n) = used.get(key).filter(|v| !v.is_null()).and_then(count) {
                    let before = entry.get(key).and_then(Value::as_i64).unwrap_or(0);
                    entry.insert(key.into(), json!(before + n));
                }
            }
        }
    }
}

/// `usage_add`: one send added to its stage. `{"provider_usage", "stage", "used":
/// {...}|null, "cut", "reduced", "thinking_sent": {...}|null, "send_action":
/// "<tag>"|null}` to the new record. Every send counts, retries and cut answers
/// included; one that reported no usage is counted apart so a total is known to
/// be partial. A send that names its action is counted under the stage's
/// `actions` too, by the same rule; one that names none adds no `actions`.
pub(crate) fn add_answer(request: &Map<String, Value>) -> Result<Value, String> {
    let mut usage = usage_of(request)?;
    let stage = request
        .get("stage")
        .and_then(Value::as_str)
        .ok_or("stage")?;
    let send_action = match request.get("send_action") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.as_str()),
        Some(_) => return Err("send_action".into()),
    };
    let used = match request.get("used") {
        None | Some(Value::Null) => None,
        Some(Value::Object(used)) => Some(used),
        Some(_) => return Err("used".into()),
    };
    let flag = |name: &str| request.get(name).and_then(Value::as_bool).unwrap_or(false);
    let entry = usage
        .entry(stage.to_owned())
        .or_insert_with(new_entry)
        .as_object_mut()
        .ok_or("provider_usage entry")?;
    add_counts(entry, used);
    match request.get("thinking_sent") {
        None | Some(Value::Null) => {}
        Some(thinking) => {
            let labels = entry
                .entry("thinking_sent")
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or("thinking_sent")?;
            for label in thinking_labels(thinking) {
                if !labels.iter().any(|known| known.as_str() == Some(&label)) {
                    labels.push(json!(label));
                }
            }
        }
    }
    if flag("cut") {
        bump(entry, "output_limit_cuts");
    }
    if flag("reduced") {
        bump(entry, "reduced_sends");
    }
    if let Some(name) = send_action {
        let by_action = entry
            .entry("actions")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("actions")?
            .entry(name.to_owned())
            .or_insert_with(new_entry)
            .as_object_mut()
            .ok_or("actions entry")?;
        add_counts(by_action, used);
    }
    Ok(json!({"outcome": "ok", "provider_usage": usage}))
}

/// Whether the prompt tab also keeps the message a stage sent: every stage that is
/// not Stage 1 or Stage 2. The Server kept 12 of them and Android 10; both sets
/// are kept (K9 B1a, the union), so the description DDL stages and the title stage
/// keep their message on every host.
pub fn keeps_message(prompt_stage: &str) -> bool {
    !matches!(prompt_stage, "stage1" | "stage2")
}

/// `system_prompt_record`: `{"system_prompts": {...}|null, "send": {"tag",
/// "identity": {"attempt"}, "payload": {"prompt": {...}}}}`. The last attempt of a
/// stage replaces an earlier one. An action with no prompt or no prompt stage
/// records nothing (`"recorded": false`); a prompt missing a member it must carry
/// is refused with `prompt_incomplete`.
pub(crate) fn prompt_answer(request: &Map<String, Value>) -> Result<Value, (&'static str, String)> {
    let invalid = |name: &str| ("invalid", name.to_owned());
    let mut prompts = match request.get("system_prompts") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(invalid("system_prompts")),
    };
    let action = request
        .get("send")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("send"))?;
    let tag = action
        .get("tag")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("send.tag"))?;
    let prompt = action
        .get("payload")
        .and_then(|payload| payload.get("prompt"));
    let unrecorded = |prompts: Map<String, Value>| {
        Ok(json!({"outcome": "ok", "recorded": false, "system_prompts": prompts}))
    };
    let (Some(prompt), Some(stage)) = (
        prompt.and_then(Value::as_object),
        LlmStage::ALL
            .into_iter()
            .find(|stage| stage.action_name() == tag),
    ) else {
        return unrecorded(prompts);
    };
    let prompt_id = prompt.get("prompt_id").and_then(Value::as_str);
    let stage_name = stage.prompt_stage(prompt_id);
    let incomplete = |name: &str| ("prompt_incomplete", name.to_owned());
    let mut record = Map::new();
    for key in [
        "system",
        "prompt_id",
        "prompt_digest",
        "instruction_language",
    ] {
        record.insert(
            key.into(),
            prompt.get(key).cloned().ok_or_else(|| incomplete(key))?,
        );
    }
    let attempt = action
        .get("identity")
        .and_then(|identity| identity.get("attempt"))
        .and_then(|attempt| attempt.as_i64().or_else(|| attempt.as_str()?.parse().ok()))
        .ok_or_else(|| incomplete("identity.attempt"))?;
    record.insert("attempt".into(), json!(attempt));
    // The record never stops a send: a prompt without a message keeps none.
    if let Some(message) = prompt
        .get("message")
        .filter(|message| message.is_string() && keeps_message(stage_name))
    {
        record.insert("message".into(), message.clone());
    }
    prompts.insert(stage_name.into(), Value::Object(record));
    Ok(json!({"outcome": "ok", "recorded": true, "stage": stage_name, "system_prompts": prompts}))
}
