//! The okugaki (colophon) rules every host shares: the fact sheet of a lineage branch,
//! the prefix-only generation request, the first-person repair of a reading, and the
//! evaluation-word warnings.
//!
//! The wording of the prompts stays with each host (`fixtures/okugaki-prompts.json`
//! keeps the copies identical). The signature date also stays with the host, because
//! it follows the host's configured time zone.
//!
//! Values the host reads as text must be text: a primitive or color that is not a
//! non-empty string reads as `unknown`. A place (`center`, `position`, `from`, `to`,
//! `at.region`) that is not a number reads as absent and the sheet is still made.

use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::OnceLock;

type Answer = Result<Value, String>;

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Option<Answer> {
    match action {
        "colophon_fact_sheet" => Some(fact_sheet_answer(request)),
        "colophon_request" => Some(request_answer(request)),
        "colophon_first_person" => Some(first_person_answer(request)),
        "colophon_warnings" => Some(warnings_answer(request)),
        _ => None,
    }
}

fn language(request: &Map<String, Value>) -> Answer {
    request
        .get("language")
        .filter(|value| value.is_string())
        .cloned()
        .ok_or_else(|| "language must be a string".to_string())
}

// ---------------------------------------------------------------------------
// Numbers

/// Python's `float(value)` for what a score holds: a number, a boolean or a numeric text.
fn float_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn pair(value: Option<&Value>) -> Option<(f64, f64)> {
    let list = value?.as_array()?;
    if list.len() < 2 {
        return None;
    }
    Some((float_of(&list[0])?, float_of(&list[1])?))
}

/// C `%g` with six significant digits, as Python's `format(x, "g")`.
fn format_g(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "nan".into()
        } else if value > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let trim = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text.to_string()
        }
    };
    if !(-4..6).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exponent.abs())
    } else {
        trim(&format!("{value:.*}", (5 - exponent).max(0) as usize))
    }
}

// ---------------------------------------------------------------------------
// Composition family and instruction features

fn instruction_center(item: &Map<String, Value>) -> Option<(f64, f64)> {
    if let Some(center) = pair(item.get("center")) {
        return Some(center);
    }
    let size = pair(item.get("size"));
    if let Some(position) = pair(item.get("position")) {
        let (width, height) = size.unwrap_or((0.0, 0.0));
        return Some((position.0 + width / 2.0, position.1 + height / 2.0));
    }
    if let (Some(start), Some(end)) = (pair(item.get("from")), pair(item.get("to"))) {
        return Some(((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0));
    }
    let region = item.get("at")?.as_object()?.get("region")?.as_array()?;
    if region.len() != 4 {
        return None;
    }
    let values: Option<Vec<f64>> = region.iter().map(float_of).collect();
    let values = values?;
    Some(((values[0] + values[2]) / 2.0, (values[1] + values[3]) / 2.0))
}

fn instructions_of(score: &Map<String, Value>) -> Vec<&Map<String, Value>> {
    score
        .get("instructions")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_object).collect())
        .unwrap_or_default()
}

/// The family with the most votes; a tie goes to the family that voted first.
pub(crate) fn composition_family(instructions: &[&Map<String, Value>]) -> &'static str {
    let mut votes: Vec<(&'static str, i64)> = Vec::new();
    let mut vote =
        |name: &'static str, count: i64| match votes.iter_mut().find(|(known, _)| *known == name) {
            Some(entry) => entry.1 += count,
            None => votes.push((name, count)),
        };
    let mut centers = Vec::new();
    for item in instructions {
        if let Some(center) = instruction_center(item) {
            centers.push(center);
        }
        let Some(arrangement) = item.get("arrangement").and_then(Value::as_object) else {
            continue;
        };
        match arrangement.get("path").and_then(Value::as_str) {
            Some("diagonal") => vote("diagonal_band", 2),
            Some("right_half") => vote("one_sided_focus", 2),
            Some("top_to_bottom") => vote("vertical_rhythm", 2),
            Some("left_to_right") => vote("horizontal_strata", 2),
            Some("wave") => vote("dispersal", 1),
            _ => {}
        }
        match arrangement.get("layout").and_then(Value::as_str) {
            Some("vertical") => vote("vertical_rhythm", 1),
            Some("horizontal") => vote("horizontal_strata", 1),
            Some("radial") => vote("radial_concentric", 2),
            Some("scatter" | "grid") => vote("dispersal", 1),
            _ => {}
        }
    }
    if !centers.is_empty() {
        let count = centers.len() as f64;
        let x = centers.iter().map(|point| point.0).sum::<f64>() / count;
        let y = centers.iter().map(|point| point.1).sum::<f64>() / count;
        if (0.42..=0.58).contains(&x) && (0.42..=0.58).contains(&y) {
            vote("central_stillness", 2);
        }
        if x < 0.25 || x > 0.75 || y < 0.25 || y > 0.75 {
            vote("edge_retreat", 2);
        } else if x < 0.40 || x > 0.60 {
            vote("one_sided_focus", 2);
        }
    }
    let mut best: Option<(&'static str, i64)> = None;
    for entry in votes {
        if best.is_none_or(|(_, count)| entry.1 > count) {
            best = Some(entry);
        }
    }
    best.map_or("dispersal", |(name, _)| name)
}

fn word<'a>(value: Option<&'a Value>, fallback: &'a str) -> &'a str {
    match value.and_then(Value::as_str) {
        Some(text) if !text.is_empty() => text,
        _ => fallback,
    }
}

const SETS: [&str; 6] = [
    "primitives",
    "colors",
    "densities",
    "angles",
    "arrangement_paths",
    "score_elements",
];

fn instruction_features(score: &Map<String, Value>) -> Value {
    let instructions = instructions_of(score);
    let mut sets: [BTreeSet<String>; 6] = Default::default();
    for item in &instructions {
        let primitive = word(item.get("primitive"), "unknown");
        let color = word(item.get("color"), "unknown");
        let arrangement = item.get("arrangement").and_then(Value::as_object);
        let density = word(arrangement.and_then(|map| map.get("density")), "none");
        let path = match arrangement
            .and_then(|map| map.get("path"))
            .and_then(Value::as_str)
        {
            Some(text) if !text.is_empty() => text,
            _ => word(arrangement.and_then(|map| map.get("layout")), "none"),
        };
        sets[0].insert(primitive.into());
        sets[1].insert(color.into());
        sets[2].insert(density.into());
        sets[4].insert(path.into());
        sets[5].insert(format!("{primitive}:{color}:{density}:{path}"));
        let rotation = match item.get("rotation") {
            Some(Value::Number(number)) => number.as_f64(),
            Some(Value::Bool(flag)) => Some(f64::from(u8::from(*flag))),
            _ => None,
        };
        if let Some(rotation) = rotation {
            sets[3].insert(format!("rotation:{}", format_g(rotation.rem_euclid(360.0))));
        }
        if let (Some(start), Some(end)) = (pair(item.get("from")), pair(item.get("to"))) {
            let (dx, dy) = ((end.0 - start.0).abs(), (end.1 - start.1).abs());
            sets[3].insert(
                if dx > dy {
                    "horizontal"
                } else if dy > dx {
                    "vertical"
                } else {
                    "diagonal"
                }
                .into(),
            );
        }
    }
    let mut result = Map::new();
    result.insert(
        "composition_family".into(),
        json!(composition_family(&instructions)),
    );
    for (name, set) in SETS.iter().zip(sets) {
        result.insert((*name).into(), json!(set.into_iter().collect::<Vec<_>>()));
    }
    result.insert("instruction_count".into(), json!(instructions.len()));
    Value::Object(result)
}

// ---------------------------------------------------------------------------
// Fact sheet

fn strings(value: Option<&Value>) -> BTreeSet<String> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn feature_delta(before: &Value, after: &Value) -> Value {
    let mut result = Map::new();
    result.insert(
        "composition_family".into(),
        json!({
            "before": before.get("composition_family"),
            "after": after.get("composition_family"),
            "changed": before.get("composition_family") != after.get("composition_family"),
        }),
    );
    for key in SETS {
        let old = strings(before.get(key));
        let new = strings(after.get(key));
        result.insert(
            key.into(),
            json!({
                "added": new.difference(&old).collect::<Vec<_>>(),
                "removed": old.difference(&new).collect::<Vec<_>>(),
                "retained": old.intersection(&new).collect::<Vec<_>>(),
            }),
        );
    }
    result.insert(
        "instruction_count".into(),
        json!({
            "before": before.get("instruction_count").cloned().unwrap_or(json!(0)),
            "after": after.get("instruction_count").cloned().unwrap_or(json!(0)),
        }),
    );
    Value::Object(result)
}

fn invariants(generations: &[Value]) -> Value {
    let available: Vec<&Value> = generations
        .iter()
        .filter_map(|item| item.get("features").filter(|features| features.is_object()))
        .collect();
    let mut result = Map::new();
    let Some(first) = available.first() else {
        return Value::Object(result);
    };
    if available
        .iter()
        .all(|item| item.get("composition_family") == first.get("composition_family"))
    {
        result.insert(
            "composition_family".into(),
            first["composition_family"].clone(),
        );
    }
    for key in SETS {
        let mut common = strings(first.get(key));
        for item in &available[1..] {
            let other = strings(item.get(key));
            common.retain(|entry| other.contains(entry));
        }
        result.insert(key.into(), json!(common.into_iter().collect::<Vec<_>>()));
    }
    if available
        .iter()
        .all(|item| item.get("instruction_count") == first.get("instruction_count"))
    {
        result.insert(
            "instruction_count".into(),
            first["instruction_count"].clone(),
        );
    }
    Value::Object(result)
}

fn truthy_text(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

fn fact_sheet_answer(request: &Map<String, Value>) -> Answer {
    let nodes = request
        .get("nodes")
        .and_then(Value::as_array)
        .filter(|list| !list.is_empty())
        .ok_or("nodes must be a non-empty array")?;
    let edges = request
        .get("edges")
        .and_then(Value::as_array)
        .ok_or("edges must be an array")?;
    if edges.len() + 1 < nodes.len() {
        return Err("edges must hold one edge per node after the first".into());
    }
    let mut generations: Vec<Value> = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let node = node.as_object().ok_or("node must be an object")?;
        let id = node
            .get("id")
            .and_then(Value::as_str)
            .ok_or("node id must be a string")?;
        let state = node.get("state").cloned().ok_or("node state is missing")?;
        let at = node.get("at").cloned().ok_or("node at is missing")?;
        let child_count = node
            .get("child_count")
            .cloned()
            .filter(|value| !value.is_null())
            .unwrap_or(json!(0));
        let features = node
            .get("score")
            .and_then(Value::as_object)
            .map(instruction_features);
        let caption = if truthy_text(node.get("source_text")) {
            node["source_text"].clone()
        } else {
            node.get("input").cloned().unwrap_or(Value::Null)
        };
        let mut generation = json!({
            "index": index,
            "node_id": id,
            "state": state,
            "at": at,
            "child_count": child_count,
            "branch_split": child_count.as_f64().is_some_and(|count| count > 1.0),
            "caption": caption,
            "features": features.clone().unwrap_or(Value::Null),
        });
        if index > 0 {
            let edge = edges[index - 1]
                .as_object()
                .ok_or("edge must be an object")?;
            let kind = edge
                .get("derivation_kind")
                .cloned()
                .ok_or("edge derivation_kind is missing")?;
            let metadata = match edge.get("metadata") {
                Some(Value::Null) | None => json!({}),
                Some(Value::Object(map)) if map.is_empty() => json!({}),
                Some(value) => value.clone(),
            };
            generation["derivation"] = json!({"kind": kind, "metadata": metadata});
            let before = generations[index - 1]
                .get("features")
                .filter(|value| value.is_object());
            if let (Some(before), Some(after)) = (before, features.as_ref()) {
                generation["feature_delta"] = feature_delta(before, after);
            }
        }
        generations.push(generation);
    }
    let last = nodes[nodes.len() - 1]["id"].clone();
    let snapshot: Vec<Value> = nodes.iter().map(|node| node["id"].clone()).collect();
    let invariants = invariants(&generations);
    Ok(json!({
        "outcome": "ok",
        "fact_sheet": {
            "target_node_id": last,
            "branch_snapshot": snapshot,
            "generations": generations,
            "invariants": invariants,
        }
    }))
}

fn request_answer(request: &Map<String, Value>) -> Answer {
    let sheet = request
        .get("fact_sheet")
        .and_then(Value::as_object)
        .ok_or("fact_sheet must be an object")?;
    let generations = sheet
        .get("generations")
        .and_then(Value::as_array)
        .ok_or("generations must be an array")?;
    let index = request
        .get("index")
        .and_then(Value::as_u64)
        .ok_or("index must be a non-negative integer")? as usize;
    if index >= generations.len() {
        return Err("index is past the generations".into());
    }
    let prior = request
        .get("prior_observations")
        .and_then(Value::as_array)
        .ok_or("prior_observations must be an array")?;
    Ok(json!({
        "outcome": "ok",
        "request": {
            "generation_index": index,
            "known_generations": &generations[..=index],
            "prior_observations": &prior[..index.min(prior.len())],
            "current": &generations[index],
        }
    }))
}

// ---------------------------------------------------------------------------
// First person and warnings

/// Python's `str.isspace` for one character.
fn is_py_space(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}

fn py_strip(text: &str) -> &str {
    text.trim_matches(is_py_space)
}

const ECHOED_GUIDANCE: [&str; 4] = [
    "画像は左が前世代、右が現世代です。両者の見える差を読んでください。",
    "画像は現世代です。見える物理だけを読んでください。",
    "The image places the previous generation on the left and the current generation on the right. Describe their visible difference.",
    "The image is the current generation. Describe only its visible physical features.",
];

fn first_person_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"(?i)\bI\b|\bme\b|\bmy\b").expect("pattern"))
}

pub(crate) fn first_person(text: &str, language: &str) -> String {
    let mut clean = py_strip(text);
    for prefix in ECHOED_GUIDANCE {
        if let Some(rest) = clean.strip_prefix(prefix) {
            clean = rest.trim_start_matches(is_py_space);
            break;
        }
    }
    let ja = language == "ja";
    let clean = if clean.is_empty() {
        if ja {
            "見える差を特定できなかった。"
        } else {
            "no visible difference could be identified."
        }
    } else {
        clean
    };
    if ja {
        if clean.contains('私') || clean.contains("わたし") {
            clean.to_string()
        } else {
            format!("私には、{clean}")
        }
    } else if first_person_pattern().is_match(clean) {
        clean.to_string()
    } else {
        format!("I see {clean}")
    }
}

fn first_person_answer(request: &Map<String, Value>) -> Answer {
    let text = request
        .get("text")
        .and_then(Value::as_str)
        .ok_or("text must be a string")?;
    let language = language(request)?;
    Ok(json!({"outcome": "ok", "text": first_person(text, language.as_str().unwrap_or_default())}))
}

const EVALUATION_JA: [&str; 10] = [
    "良い",
    "美しい",
    "成功",
    "失敗",
    "洗練",
    "優れ",
    "劣る",
    "最高",
    "最悪",
    "完成",
];
const EVALUATION_EN: [&str; 10] = [
    "good",
    "beautiful",
    "successful",
    "failure",
    "refined",
    "superior",
    "inferior",
    "best",
    "worst",
    "perfect",
];

fn numeric_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)\b\d+(?:\.\d+)?\s*(?:/|点|stars?|score)").expect("pattern")
    })
}

pub(crate) fn evaluation_warnings(body: &str, language: &str) -> Vec<String> {
    let lowered = body.to_lowercase();
    let words: &[&str] = match language {
        "ja" => &EVALUATION_JA,
        "en" => &EVALUATION_EN,
        _ => &[],
    };
    let mut found: Vec<String> = words
        .iter()
        .filter(|word| lowered.contains(&word.to_lowercase()))
        .map(|word| format!("evaluation_word:{word}"))
        .collect();
    if numeric_pattern().is_match(body) {
        found.push("numeric_evaluation".into());
    }
    found
}

fn warnings_answer(request: &Map<String, Value>) -> Answer {
    let body = request
        .get("body")
        .and_then(Value::as_str)
        .ok_or("body must be a string")?;
    let language = language(request)?;
    Ok(
        json!({"outcome": "ok", "warnings": evaluation_warnings(body, language.as_str().unwrap_or_default())}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g_format_matches_python() {
        assert_eq!(format_g(0.0), "0");
        assert_eq!(format_g(45.0), "45");
        assert_eq!(format_g(359.5), "359.5");
        assert_eq!(format_g(12.3456789), "12.3457");
        assert_eq!(format_g(0.0001), "0.0001");
        assert_eq!(format_g(0.00001), "1e-05");
        assert_eq!(format_g(360.0), "360");
        assert_eq!(format_g(100.0), "100");
    }

    #[test]
    fn evaluation_checks() {
        assert_eq!(
            evaluation_warnings("Perfect 5 stars", "en"),
            ["evaluation_word:perfect", "numeric_evaluation"]
        );
        assert_eq!(evaluation_warnings("3/10", "ja"), ["numeric_evaluation"]);
        assert!(evaluation_warnings("version 2.5 x", "en").is_empty());
    }
}
