//! The defaults an installation ships with, host-neutral.
//!
//! The execution machine (`machine`, `protocol`, `prompts`) holds no default:
//! every bound is the caller's. The values a host starts from are held here
//! and only here, and a host reads them through the `saved_work` entry's
//! actions `pipeline_defaults`, `normalize_limits` and `normalize_svg_limit`.
//! The values are the Server's (`pipeline_defaults.py`, `limits.py`), which
//! every host had copied.

use serde_json::{Map, Value, json};

/// The render limits with their defaults, in the Server's order.
const LIMIT_DEFAULTS: [(&str, i64); 9] = [
    ("max_expanded_primitives", 400),
    ("max_expanded_per_instruction", 240),
    ("literal_count_threshold", 240),
    ("represented_count_min", 80),
    ("represented_count_max", 120),
    ("ddl_count_max", 1000),
    ("ddl_count_max_grid", 2000),
    ("schema_count_max", 2000),
    ("max_instructions", 64),
];
const LIMIT_GROUPS: [(&str, &[&str]); 3] = [
    (
        "capability",
        &["max_expanded_primitives", "max_expanded_per_instruction"],
    ),
    (
        "legibility",
        &[
            "literal_count_threshold",
            "represented_count_min",
            "represented_count_max",
        ],
    ),
    (
        "safety",
        &[
            "max_instructions",
            "ddl_count_max",
            "ddl_count_max_grid",
            "schema_count_max",
        ],
    ),
];
/// A typo guard, not a tuning bound.
const LIMIT_ABSOLUTE_MAX: i128 = 100_000;
/// SVG bytes per mark, used by the settings panel to estimate drawing size.
///
/// Measured on the development Mac on 2026-10-31 with render engine 95:
/// 400 black horizontal lines of length 0.035 in a 20 by 20 grid, Score 0.24.0,
/// a 1000px square canvas, display profile and seed 1; SVG bytes divided by 400.
/// Technical pen and painting knife are the lightest and heaviest of twelve touches;
/// retain chalk as the earlier reference as well, matching the Server's table.
/// This is a unit conversion, not a bound; drawing code does not read it.
const BYTES_PER_MARK: [(&str, i64); 3] = [
    ("technical_pen", 161),
    ("chalk", 896),
    ("painting_knife", 8664),
];
/// How a set of limits is rounded, in the order the rules apply: the `target`
/// may not exceed the `ceiling`.
const LIMIT_CEILINGS: [(&str, &str); 3] = [
    ("represented_count_max", "literal_count_threshold"),
    ("represented_count_min", "represented_count_max"),
    ("max_expanded_per_instruction", "max_expanded_primitives"),
];
/// Where a mark budget the pipeline reads comes from in the limits.
const BUDGET_MAPPING: [(&str, &str); 4] = [
    ("primitive_marks", "max_expanded_primitives"),
    (
        "maximum_per_template_primitive_marks",
        "max_expanded_per_instruction",
    ),
    ("maximum_resolved_count", "schema_count_max"),
    ("object_templates", "max_instructions"),
];
/// The structural bounds a new work is given (a saved work keeps its own).
const STRUCTURAL_LIMITS: [(&str, i64); 6] = [
    ("logical_objects", 4096),
    ("template_nodes", 128),
    ("anchor_instances", 4096),
    ("transform_instances", 4096),
    ("placement_instances", 64),
    ("fill_instances", 64),
];

const SVG_MIN_MIB: i128 = 1;
const SVG_DEFAULT_MIB: i128 = 12;
const SVG_MAX_MIB: i128 = 32;

/// The longest description, DDL or sketch text a work is drawn from, counted
/// in characters (the Server's `RunOptions.sketch_text` and Android's limit).
/// A work pack's retired-edition DDL past it is not migrated (`saved_work` `import_work`).
pub(crate) const INPUT_MAX_CHARACTERS: i64 = 100_000;

const DEFAULT_RETRY_ATTEMPTS: i128 = 4;
const DEFAULT_RETRY_BASE_DELAY_SECONDS: f64 = 2.0;
const DEFAULT_REQUEST_TIMEOUT_SECONDS: f64 = 120.0;
const DEFAULT_STAGE1_ATTEMPT_TIMEOUT_SECONDS: f64 = 300.0;
const DEFAULT_STAGE1_TOTAL_TIMEOUT_SECONDS: f64 = 540.0;

/// A refusal: a stable `code` and a `reason` naming the field.
#[derive(Debug)]
pub struct Refused {
    pub code: &'static str,
    pub reason: String,
}

pub(crate) fn refused(code: &'static str, reason: impl Into<String>) -> Refused {
    Refused {
        code,
        reason: reason.into(),
    }
}

/// The answer to one of the actions of this module, or `None` when `action`
/// is not one of them.
pub fn answer(action: &str, request: &Map<String, Value>) -> Option<Result<Value, Refused>> {
    Some(match action {
        "pipeline_defaults" => pipeline_defaults(request),
        "instruction_sections" => crate::instruction_sections::answer(request),
        "editor_text_spans" => {
            let Some(text) = request.get("text").and_then(Value::as_str) else {
                return Some(Err(refused("invalid", "text")));
            };
            let offsets: Vec<usize> = std::iter::once(0)
                .chain(text.chars().scan(0usize, |at, c| {
                    *at += c.len_utf16();
                    Some(*at)
                }))
                .collect();
            let convert = |rows: String| -> Vec<Value> {
                let rows: Vec<Value> = serde_json::from_str(&rows).expect("core span JSON");
                rows.iter().map(|r| {
                    let start = r[0].as_u64().unwrap() as usize;
                    let end = r[1].as_u64().unwrap() as usize;
                    json!({"start":start,"end":end,"start_utf16":offsets[start],"end_utf16":offsets[end],"value":r[2]})
                }).collect()
            };
            Ok(
                json!({"outcome":"ok", "titles":convert(crate::ddl_title_lines(text.to_owned())), "labels":convert(crate::description_label_spans(text.to_owned()))}),
            )
        }
        "draw_flow" => {
            let route = request.get("route").and_then(Value::as_str).unwrap_or("");
            if !["stages", "read_and_draw"].contains(&route) {
                Err(refused("invalid", "route"))
            } else {
                Ok(
                    json!({"outcome":"ok", "steps": inku_pipeline::draw_flow(route, request.get("sketch").and_then(Value::as_bool).unwrap_or(false), request.get("composition").and_then(Value::as_bool).unwrap_or(false))}),
                )
            }
        }
        "sketch_states" => Ok(json!({"outcome":"ok", "states":inku_pipeline::SKETCH_STATES})),
        "editor_text_limits" => Ok(
            json!({"outcome":"ok", "work_title":inku_pipeline::work_title::MAX_WORK_TITLE_CHARS, "thesis":inku_pipeline::machine::MAX_THESIS_CHARS}),
        ),
        "normalize_limits" => normalize_limits_action(request),
        "normalize_svg_limit" => normalize_svg_limit_action(request),
        _ => {
            return crate::settings_rules::answer(action, request)
                .or_else(|| crate::color_catalogs::answer(action, request))
                .or_else(|| crate::pipeline_manifest::answer(action, request))
                .or_else(|| crate::batch_lines::answer(action, request));
        }
    })
}

// ---------------------------------------------------------------------------
// `pipeline_defaults`

/// A number of seconds as whole milliseconds, truncated as Python's
/// `int(seconds * 1000)` does.
fn milliseconds(seconds: f64) -> i128 {
    (seconds * 1000.0) as i128
}

fn override_integer(
    overrides: &Map<String, Value>,
    name: &str,
    default: i128,
) -> Result<i128, Refused> {
    match overrides.get(name) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Number(number)) => number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from))
            .ok_or_else(|| refused("invalid_override", format!("{name} must be an integer"))),
        Some(_) => Err(refused(
            "invalid_override",
            format!("{name} must be an integer"),
        )),
    }
}

fn override_seconds(
    overrides: &Map<String, Value>,
    name: &str,
    default: f64,
) -> Result<f64, Refused> {
    match overrides.get(name) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Number(number)) => number
            .as_f64()
            .filter(|seconds| seconds.is_finite())
            .ok_or_else(|| refused("invalid_override", format!("{name} must be a number"))),
        Some(_) => Err(refused(
            "invalid_override",
            format!("{name} must be a number"),
        )),
    }
}

fn retry(max_attempts: i128, attempt_ms: i128, total_ms: i128, delay_ms: i128) -> Value {
    json!({
        "max_attempts": max_attempts,
        "attempt_timeout_ms": attempt_ms.to_string(),
        "total_timeout_ms": total_ms.to_string(),
        "retry_delay_ms": delay_ms.to_string(),
    })
}

fn budget_of(tag: &str) -> i64 {
    inku_pipeline::provider_wire::answer_budget(tag).map_or(0, |budget| budget.1)
}

fn pipeline_defaults(request: &Map<String, Value>) -> Result<Value, Refused> {
    let overrides = match request.get("overrides") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(refused("invalid", "overrides must be an object")),
    };
    const KNOWN: [&str; 6] = [
        "retry_attempts",
        "retry_base_delay_seconds",
        "request_timeout_seconds",
        "stage1_attempt_timeout_seconds",
        "stage1_total_timeout_seconds",
        "image_ddl_max_tokens",
    ];
    if let Some(unknown) = overrides
        .keys()
        .find(|name| !KNOWN.contains(&name.as_str()))
    {
        return Err(refused("invalid_override", format!("unknown {unknown}")));
    }
    let max_attempts =
        override_integer(&overrides, "retry_attempts", DEFAULT_RETRY_ATTEMPTS)?.max(1);
    let delay_ms = milliseconds(override_seconds(
        &overrides,
        "retry_base_delay_seconds",
        DEFAULT_RETRY_BASE_DELAY_SECONDS,
    )?)
    .max(0);
    let timeout_ms = milliseconds(override_seconds(
        &overrides,
        "request_timeout_seconds",
        DEFAULT_REQUEST_TIMEOUT_SECONDS,
    )?)
    .max(1);
    let stage1_attempt_ms = milliseconds(override_seconds(
        &overrides,
        "stage1_attempt_timeout_seconds",
        DEFAULT_STAGE1_ATTEMPT_TIMEOUT_SECONDS,
    )?)
    .max(1);
    let stage1_total_ms = milliseconds(override_seconds(
        &overrides,
        "stage1_total_timeout_seconds",
        DEFAULT_STAGE1_TOTAL_TIMEOUT_SECONDS,
    )?)
    .max(stage1_attempt_ms);
    let image_tokens = override_integer(
        &overrides,
        "image_ddl_max_tokens",
        i128::from(budget_of("write_description_ddl")),
    )?
    .max(1);
    let plain = retry(max_attempts, timeout_ms, timeout_ms, delay_ms);
    let stage1 = retry(max_attempts, stage1_attempt_ms, stage1_total_ms, delay_ms);
    let defaults: Map<String, Value> = LIMIT_DEFAULTS
        .iter()
        .map(|(name, value)| ((*name).to_owned(), json!(value)))
        .collect();
    let groups: Vec<Value> = LIMIT_GROUPS
        .iter()
        .map(|(group, fields)| json!({"group": group, "fields": fields}))
        .collect();
    let normalization: Vec<Value> = LIMIT_CEILINGS
        .iter()
        .map(|(target, ceiling)| json!({"target": target, "ceiling": ceiling}))
        .collect();
    let mapping: Map<String, Value> = BUDGET_MAPPING
        .iter()
        .map(|(budget, field)| ((*budget).to_owned(), json!(field)))
        .collect();
    let structural: Map<String, Value> = STRUCTURAL_LIMITS
        .iter()
        .map(|(name, value)| ((*name).to_owned(), json!(value)))
        .collect();
    Ok(json!({
        "outcome": "ok",
        "retry": {
            "catalog": plain,
            "hole": plain,
            "stage1": stage1,
            "sketch": stage1,
            "composition": stage1,
            "laws": stage1,
            "colors": stage1,
        },
        "limits": {
            "defaults": defaults,
            "bytes_per_mark": BYTES_PER_MARK.into_iter().map(|(name, value)| (name.to_owned(), json!(value))).collect::<Map<_, Value>>(),
            "groups": groups,
            "absolute_maximum": LIMIT_ABSOLUTE_MAX,
            "normalization": normalization,
            "budget_mapping": mapping,
            "structural": structural,
        },
        "svg": {"min_mib": SVG_MIN_MIB, "default_mib": SVG_DEFAULT_MIB, "max_mib": SVG_MAX_MIB},
        "input": {"max_characters": INPUT_MAX_CHARACTERS},
        "answer_tokens": {
            "max_tokens": budget_of("complete_visible_ddl_holes"),
            "stage1_max_tokens": budget_of("generate_normalized_ddl"),
            "image_max_tokens": image_tokens,
        },
        "macro_expansion_limits": {
            "max_invocations": "64", "max_depth": "16", "max_evaluation_steps": "8192",
            "max_nodes_per_invocation": "128", "max_total_nodes": "128",
        },
        "prompt_limits": {
            "max_catalog_entries": 64, "max_summary_bytes": 8192, "max_offered_plugins": 8,
            "max_catalog_serialized_bytes": 1_048_576, "max_source_bytes": 400_000,
            "max_response_bytes": 1_048_576,
        },
        "envelope_limits": {
            "max_input_bytes": 16 * 1024 * 1024,
            "max_snapshot_bytes": 32 * 1024 * 1024,
            "max_output_bytes": 64 * 1024 * 1024,
        },
        "clip": {
            "tolerance_pixels": 0.1, "max_nodes": "50000", "max_path_elements": "200000",
            "max_flattened_points": "200000", "max_work": "10000000",
            "max_output_vertices": "200000",
        },
        "host_limits": {"max_workers": 4, "max_effect_steps": 32, "max_retained_runs": 8},
    }))
}

// ---------------------------------------------------------------------------
// Rounding

/// Python's `int(value)` of a decoded JSON value, or `None` where it raises.
pub(crate) fn python_int(value: &Value) -> Option<i128> {
    match value {
        Value::Bool(flag) => Some(i128::from(*flag)),
        Value::Number(number) => number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from))
            .or_else(|| {
                number
                    .as_f64()
                    .filter(|float| float.is_finite())
                    .map(|float| float as i128)
            }),
        Value::String(text) => text.trim().parse::<i128>().ok(),
        _ => None,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Mode {
    Round,
    Refuse,
}

pub(crate) fn mode_of(request: &Map<String, Value>) -> Result<Mode, Refused> {
    match request.get("mode").and_then(Value::as_str) {
        Some("round") => Ok(Mode::Round),
        Some("refuse") => Ok(Mode::Refuse),
        _ => Err(refused("invalid", "mode must be round or refuse")),
    }
}

fn value_of(clean: &[(&str, i128)], name: &str) -> i128 {
    clean
        .iter()
        .find(|entry| entry.0 == name)
        .map_or(0, |entry| entry.1)
}

fn set(clean: &mut [(&str, i128)], name: &str, value: i128) {
    if let Some(entry) = clean.iter_mut().find(|entry| entry.0 == name) {
        entry.1 = value;
    }
}

/// The limits filled with the defaults and rounded until they cannot
/// contradict themselves (the Server's `normalize_limits`). A field that is not
/// a whole number keeps its default under `round`; under `refuse` it is
/// refused. A number outside 1..=100000 is rounded to the nearest end in both.
fn normalize_limits_action(request: &Map<String, Value>) -> Result<Value, Refused> {
    let mode = mode_of(request)?;
    let settings = match request.get("settings") {
        Some(Value::Object(map)) => Some(map),
        None | Some(Value::Null) => None,
        // The Server reads anything but an object as no settings.
        Some(_) if mode == Mode::Round => None,
        Some(_) => return Err(refused("invalid", "settings must be an object")),
    };
    let mut clean: Vec<(&str, i128)> = LIMIT_DEFAULTS
        .iter()
        .map(|(name, value)| (*name, i128::from(*value)))
        .collect();
    let mut adjustments = Vec::new();
    if let Some(settings) = settings {
        for (name, _) in LIMIT_DEFAULTS {
            let Some(raw) = settings.get(name) else {
                continue;
            };
            match python_int(raw) {
                Some(number) => {
                    let rounded = number.clamp(1, LIMIT_ABSOLUTE_MAX);
                    set(&mut clean, name, rounded);
                    if rounded != number {
                        adjustments.push(json!({"field": name, "from": raw, "to": rounded}));
                    }
                }
                None if mode == Mode::Refuse => {
                    return Err(refused("invalid_drawing_limit_value", name));
                }
                None => {
                    let default = value_of(&clean, name);
                    adjustments.push(json!({"field": name, "from": raw, "to": default}));
                }
            }
        }
    }
    for (target, ceiling) in LIMIT_CEILINGS {
        let before = value_of(&clean, target);
        let rounded = before.min(value_of(&clean, ceiling));
        if rounded != before {
            set(&mut clean, target, rounded);
            adjustments.push(json!({"field": target, "from": before, "to": rounded}));
        }
    }
    let limits: Map<String, Value> = clean
        .iter()
        .map(|(name, value)| ((*name).to_owned(), json!(value)))
        .collect();
    Ok(json!({"outcome": "ok", "limits": limits, "adjustments": adjustments}))
}

/// The SVG output limit in MiB. `round` is the Server's `normalize_svg_limit_mib`:
/// a bool, a non-number or a fractional number gives the default 12 and a whole
/// number is clamped to 1..=32. `refuse` takes only a whole number in 1..=32 and
/// refuses anything else with `invalid_svg_limit`.
fn normalize_svg_limit_action(request: &Map<String, Value>) -> Result<Value, Refused> {
    let mode = mode_of(request)?;
    let value = request.get("value").unwrap_or(&Value::Null);
    let whole = match value {
        Value::Bool(_) => None,
        Value::Number(number) if number.is_f64() => number
            .as_f64()
            .filter(|float| float.is_finite() && float.fract() == 0.0)
            .map(|float| float as i128),
        other => python_int(other),
    };
    match mode {
        Mode::Round => Ok(json!({
            "outcome": "ok",
            "mib": whole.map_or(SVG_DEFAULT_MIB, |mib| mib.clamp(SVG_MIN_MIB, SVG_MAX_MIB)),
        })),
        Mode::Refuse => match whole {
            Some(mib)
                if !matches!(value, Value::String(_))
                    && (SVG_MIN_MIB..=SVG_MAX_MIB).contains(&mib) =>
            {
                Ok(json!({"outcome": "ok", "mib": mib}))
            }
            _ => Err(refused("invalid_svg_limit", "value")),
        },
    }
}
