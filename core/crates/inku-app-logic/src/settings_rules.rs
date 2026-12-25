//! Host-neutral normalization of saved user settings.
use std::{collections::HashSet, sync::LazyLock};

use serde_json::{Map, Value, json};

use crate::shipping_defaults::{Mode, Refused, mode_of, python_int, refused};

const FIELDS: [&str; 4] = ["generation", "model", "engine_version", "bytes"];

/// Example descriptions: at most this many in each language, each at most this long.
const EXAMPLE_COUNT: usize = 10;
const EXAMPLE_TEXT: usize = 1000;
const EXAMPLE_LANGUAGES: [&str; 2] = ["ja", "en"];

/// The examples every user starts with. The two languages are separate sets,
/// not translations of each other, and the texts are used as they are.
static EXAMPLES: LazyLock<Value> = LazyLock::new(|| {
    let file: Value = serde_json::from_str(include_str!("../data/example-descriptions.json"))
        .expect("example-descriptions.json");
    json!({"ja": file["ja"], "en": file["en"]})
});

fn exports() -> Value {
    json!([
        {"id":"png-1080","name":"PNG 1080px","description":"PNG / Y軸 1080px","y_px":1080},
        {"id":"png-2160","name":"PNG 2160px","description":"PNG / Y軸 2160px","y_px":2160},
        {"id":"png-4320","name":"PNG 4320px","description":"PNG / Y軸 4320px","y_px":4320}
    ])
}

fn demo() -> Value {
    json!({"save_db":false,"save_files":false,"prompt_provider":"nvidia",
        "prompt_model":"google/gemma-4-31b-it","seed_phrase":"日本の四季を感じさせる文章を40語以内で生成",
        "interval_seconds":30,"timeout_seconds":3600})
}

fn defaults() -> Value {
    json!({"outcome":"ok", "export_templates": exports(), "demo_settings": demo(),
        "history_strip_fields":["generation","model"],
        "example_descriptions": *EXAMPLES,
        "limits":{"export_templates":{"count":20,"id":80,"name":80,"description":240,"y_px":{"min":64,"max":12000}},
            "batch_prompt_history":{"count":50,"text":20000},
            "demo_settings":{"seed_phrase":1000,"interval_seconds":{"min":1,"max":3600},"timeout_seconds":{"min":60,"max":86400}},
            "history_strip_fields":{"count":3,"allowed":FIELDS},
            "example_descriptions":{"count":EXAMPLE_COUNT,"text":EXAMPLE_TEXT}}})
}

fn cut(text: &str, length: usize) -> String {
    text.trim().chars().take(length).collect()
}

fn export_templates(value: &Value, mode: Mode) -> Result<Value, Refused> {
    let Some(items) = value.as_array() else {
        return if mode == Mode::Round {
            Ok(exports())
        } else {
            Err(refused(
                "export_templates_not_list",
                "export templates must be a list",
            ))
        };
    };
    if items.len() == 2
        && items[0].get("id") == Some(&json!("png-1024"))
        && items[0].get("y_px").and_then(Value::as_f64) == Some(1024.0)
        && items[1].get("id") == Some(&json!("png-2048"))
        && items[1].get("y_px").and_then(Value::as_f64) == Some(2048.0)
    {
        return Ok(exports());
    }
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        let Some(item) = item.as_object() else {
            if mode == Mode::Round {
                continue;
            }
            return Err(refused(
                "export_template_not_object",
                "export template must be an object",
            ));
        };
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .map(|s| cut(s, 80))
            .unwrap_or_default();
        if id.is_empty() {
            if mode == Mode::Round {
                continue;
            }
            return Err(refused(
                "export_template_id_required",
                "export template id is required",
            ));
        }
        if seen.contains(&id) {
            continue;
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let name = match name {
            Some(name) => cut(name, 80),
            None if mode == Mode::Round => "PNG".to_owned(),
            None => {
                return Err(refused(
                    "export_template_name_required",
                    "export template name is required",
                ));
            }
        };
        let description = match item.get("description") {
            None => String::new(),
            Some(Value::String(text)) => cut(text, 240),
            Some(_) if mode == Mode::Round => String::new(),
            Some(_) => {
                return Err(refused(
                    "export_template_description_not_string",
                    "export template description must be a string",
                ));
            }
        };
        let number = item.get("y_px").and_then(python_int);
        let Some(number) = number else {
            if mode == Mode::Round {
                continue;
            }
            return Err(refused(
                "export_template_y_px_not_integer",
                "export template y_px must be an integer",
            ));
        };
        if !(64..=12000).contains(&number) && mode == Mode::Refuse {
            return Err(refused(
                "export_template_y_px_out_of_range",
                "export template y_px must be between 64 and 12000",
            ));
        }
        result.push(
            json!({"id":id,"name":name,"description":description,"y_px":number.clamp(64,12000)}),
        );
        seen.insert(id);
        if result.len() == 20 {
            break;
        }
    }
    Ok(if result.is_empty() {
        exports()
    } else {
        json!(result)
    })
}

fn batch_history(value: &Value, mode: Mode) -> Result<Value, Refused> {
    let Some(items) = value.as_array() else {
        return if mode == Mode::Round {
            Ok(json!([]))
        } else {
            Err(refused(
                "batch_prompt_history_not_list",
                "batch prompt history must be a list",
            ))
        };
    };
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        let Some(text) = item.as_str() else {
            if mode == Mode::Round {
                continue;
            }
            return Err(refused(
                "batch_prompt_history_not_string",
                "batch prompt history must contain strings",
            ));
        };
        let text =
            crate::batch_lines::normalize(crate::input_whitespace::trim_input_whitespace(text));
        if text.is_empty() || seen.contains(&text) {
            continue;
        }
        if text.chars().count() > 20000 {
            if mode == Mode::Round {
                continue;
            }
            return Err(refused(
                "batch_prompt_history_too_long",
                "batch prompt history item is too long",
            ));
        }
        seen.insert(text.clone());
        result.push(text);
        if result.len() == 50 {
            break;
        }
    }
    Ok(json!(result))
}

/// One language's list: blank ones dropped, the order kept, an empty list kept.
fn example_list(items: &Value, mode: Mode) -> Result<Vec<String>, Refused> {
    let not_list = || {
        refused(
            "example_descriptions_not_list",
            "example descriptions must be a list",
        )
    };
    let mut texts = Vec::new();
    for item in items.as_array().ok_or_else(not_list)? {
        let text = item.as_str().map(|text| {
            crate::input_whitespace::trim_input_whitespace(
                &text.replace("\r\n", "\n").replace('\r', "\n"),
            )
            .to_owned()
        });
        let problem = match &text {
            None => Some((
                "example_description_not_string",
                "example descriptions must be strings",
            )),
            Some(text) if text.chars().count() > EXAMPLE_TEXT => Some((
                "example_description_too_long",
                "example description is too long",
            )),
            Some(_) => None,
        };
        if let Some((code, reason)) = problem {
            if mode == Mode::Round {
                continue;
            }
            return Err(refused(code, reason));
        }
        texts.extend(text.filter(|text| !text.is_empty()));
    }
    if texts.len() > EXAMPLE_COUNT {
        if mode == Mode::Refuse {
            return Err(refused(
                "example_descriptions_too_many",
                "too many example descriptions",
            ));
        }
        texts.truncate(EXAMPLE_COUNT);
    }
    Ok(texts)
}

/// `examples` is what to show, both languages filled. `saved` holds only the
/// languages the user changed, so a language left alone, or put back to the
/// first texts, keeps following the release's own.
fn example_descriptions(value: &Value, mode: Mode) -> Result<Value, Refused> {
    let empty = Map::new();
    let given = match value.as_object() {
        Some(given) => given,
        None if mode == Mode::Round => &empty,
        None => {
            return Err(refused(
                "example_descriptions_not_object",
                "example descriptions must be an object",
            ));
        }
    };
    let mut examples = EXAMPLES.clone();
    let mut saved = Map::new();
    for language in EXAMPLE_LANGUAGES {
        let Some(items) = given.get(language).filter(|items| !items.is_null()) else {
            continue;
        };
        match example_list(items, mode) {
            Ok(texts) if json!(texts) != EXAMPLES[language] => {
                examples[language] = json!(texts);
                saved.insert(language.to_owned(), json!(texts));
            }
            Ok(_) => {}
            Err(_) if mode == Mode::Round => {}
            Err(refusal) => return Err(refusal),
        }
    }
    Ok(json!({"outcome":"ok","examples":examples,"saved":saved}))
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn demo_settings(value: &Value, mode: Mode) -> Result<Value, Refused> {
    let mut result = demo();
    let Some(settings) = value.as_object() else {
        return if mode == Mode::Round {
            Ok(result)
        } else {
            Err(refused(
                "demo_settings_not_object",
                "demo settings must be an object",
            ))
        };
    };
    for field in ["save_db", "save_files"] {
        if let Some(value) = settings.get(field) {
            result[field] = json!(truthy(value));
        }
    }
    for (field, code, reason) in [
        (
            "prompt_provider",
            "demo_prompt_provider_required",
            "demo prompt provider is required",
        ),
        (
            "prompt_model",
            "demo_prompt_model_required",
            "demo prompt model is required",
        ),
    ] {
        if let Some(value) = settings.get(field) {
            match value.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                Some(value) => result[field] = json!(value),
                None if mode == Mode::Refuse => return Err(refused(code, reason)),
                None => {}
            }
        }
    }
    if let Some(value) = settings.get("seed_phrase") {
        let problem = match value.as_str() {
            None => Some((
                "demo_seed_phrase_not_string",
                "demo seed phrase must be a string",
            )),
            Some(text) if text.trim().is_empty() => {
                Some(("demo_seed_phrase_required", "demo seed phrase is required"))
            }
            Some(text) if text.trim().chars().count() > 1000 => {
                Some(("demo_seed_phrase_too_long", "demo seed phrase is too long"))
            }
            Some(text) => {
                result["seed_phrase"] = json!(text.trim());
                None
            }
        };
        if let Some((code, reason)) = problem
            && mode == Mode::Refuse
        {
            return Err(refused(code, reason));
        }
    }
    for (field, min, max, invalid_code, invalid_reason, range_code, range_reason) in [
        (
            "interval_seconds",
            1,
            3600,
            "demo_interval_not_integer",
            "demo interval must be an integer",
            "demo_interval_out_of_range",
            "demo interval must be between 1 and 3600 seconds",
        ),
        (
            "timeout_seconds",
            60,
            86400,
            "demo_timeout_not_integer",
            "demo timeout must be an integer",
            "demo_timeout_out_of_range",
            "demo timeout must be between 60 and 86400 seconds",
        ),
    ] {
        if let Some(value) = settings.get(field) {
            match python_int(value) {
                None if mode == Mode::Refuse => return Err(refused(invalid_code, invalid_reason)),
                None => {}
                Some(number) if !(min..=max).contains(&number) && mode == Mode::Refuse => {
                    return Err(refused(range_code, range_reason));
                }
                Some(number) => result[field] = json!(number.clamp(min, max)),
            }
        }
    }
    Ok(result)
}

fn strip_fields(value: &Value) -> Value {
    let Some(items) = value.as_array() else {
        return json!(["generation", "model"]);
    };
    json!(
        FIELDS
            .into_iter()
            .filter(|field| items.iter().any(|item| item.as_str() == Some(field)))
            .take(3)
            .collect::<Vec<_>>()
    )
}

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Option<Result<Value, Refused>> {
    Some(match action {
        "settings_defaults" => Ok(defaults()),
        "normalize_history_strip_fields" => Ok(
            json!({"outcome":"ok","fields":strip_fields(request.get("value").unwrap_or(&Value::Null))}),
        ),
        "normalize_export_templates" => mode_of(request)
            .and_then(|mode| export_templates(request.get("items").unwrap_or(&Value::Null), mode))
            .map(|items| json!({"outcome":"ok","items":items})),
        "normalize_batch_prompt_history" => mode_of(request)
            .and_then(|mode| batch_history(request.get("items").unwrap_or(&Value::Null), mode))
            .map(|items| json!({"outcome":"ok","items":items})),
        "normalize_example_descriptions" => mode_of(request).and_then(|mode| {
            example_descriptions(request.get("examples").unwrap_or(&Value::Null), mode)
        }),
        "normalize_demo_settings" => mode_of(request)
            .and_then(|mode| demo_settings(request.get("settings").unwrap_or(&Value::Null), mode))
            .map(|settings| json!({"outcome":"ok","settings":settings})),
        _ => return None,
    })
}
