//! A saved Score that stores a resource policy (a compact Score, the form every
//! host's compiler writes) is drawn, with a warning, when its version is newer
//! than the core, names no edition, or is behind the fields it uses, and when
//! one of its instructions names a value this core does not know.
//!
//! The Scores are real saved works of the editions 0.10.0 to 0.24.0 (drawings
//! only; no text), with the resource policy they were compiled under.
use inku_app_logic::render_saved_with_svg_limit;
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/compact_scores.json")).expect("fixture JSON")
}

fn works() -> Vec<(String, Value, Value, Value)> {
    fixture()["works"]
        .as_array()
        .expect("works")
        .iter()
        .map(|work| {
            (
                work["name"].as_str().unwrap().to_owned(),
                work["score"].clone(),
                work["hard_policy"].clone(),
                work["operational_budget"].clone(),
            )
        })
        .collect()
}

/// The answer of the replay the hosts use, with its SVG put back.
fn draw(score: &Value, hard_policy: &Value, operational_budget: &Value) -> Value {
    let input = json!({
        "request": {"score": score, "options": {
            "resolved_color_map": fixture()["resolved_color_map"],
            "catalog_id": null, "canvas": {"width": 1000.0, "height": 1000.0},
            "canvas_aspect_id": "square", "svg_profile": "display",
            "render_seed": 7, "composition_seed": 7, "wild": false,
            "error_policy": "omit_and_continue"
        }},
        "hard_policy": hard_policy,
        "operational_budget": operational_budget,
        "clip": {"max_flattened_points": "200000", "max_nodes": "50000",
            "max_output_vertices": "200000", "max_path_elements": "200000",
            "max_work": "10000000", "tolerance_pixels": 0.1}
    });
    let (bytes, svg) = render_saved_with_svg_limit(serde_json::to_vec(&input).unwrap(), 32 << 20);
    let mut answer: Value = serde_json::from_slice(&bytes).unwrap();
    if let Some(svg) = svg {
        answer["svg"] = json!(svg);
    }
    answer
}

fn warnings(answer: &Value) -> Vec<Value> {
    answer["metadata"]["render_warnings"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn with_version(score: &Value, version: &str) -> Value {
    let mut score = score.clone();
    score["version"] = json!(version);
    score
}

#[test]
fn the_known_works_draw_without_a_warning() {
    for (name, score, hard, budget) in works() {
        let answer = draw(&score, &hard, &budget);
        assert!(answer["svg"].is_string(), "{name}: {answer}");
        assert_eq!(warnings(&answer), Vec::<Value>::new(), "{name}");
    }
}

#[test]
fn a_version_no_edition_has_is_drawn_as_the_work_was_with_a_warning() {
    for (name, score, hard, budget) in works() {
        let known = draw(&score, &hard, &budget);
        for version in ["9.x", "0.9.5", ""] {
            let answer = draw(&with_version(&score, version), &hard, &budget);
            assert!(answer["svg"].is_string(), "{name} {version:?}: {answer}");
            assert_eq!(answer["svg"], known["svg"], "{name} {version:?}");
            let warned = warnings(&answer);
            assert_eq!(warned.len(), 1, "{name} {version:?}: {answer}");
            assert_eq!(warned[0]["kind"], "unsupported_score_version");
            assert_eq!(warned[0]["name"], version);
        }
    }
}

#[test]
fn a_version_behind_the_fields_is_drawn_as_the_work_was_with_a_warning() {
    for (name, score, hard, budget) in works() {
        let known = draw(&score, &hard, &budget);
        for version in ["0.1.0", "0.9.0"] {
            let answer = draw(&with_version(&score, version), &hard, &budget);
            assert!(answer["svg"].is_string(), "{name} {version}: {answer}");
            assert_eq!(answer["svg"], known["svg"], "{name} {version}");
            let warned = warnings(&answer);
            assert_eq!(warned.len(), 1, "{name} {version}: {answer}");
            assert_eq!(warned[0]["kind"], "score_version_mismatch");
            assert_eq!(warned[0]["name"], version);
        }
    }
}

#[test]
fn a_newer_version_is_drawn_with_a_warning() {
    for (name, score, hard, budget) in works() {
        let answer = draw(&with_version(&score, "0.27.0"), &hard, &budget);
        assert!(answer["svg"].is_string(), "{name}: {answer}");
        let warned = warnings(&answer);
        assert_eq!(warned.len(), 1, "{name}: {answer}");
        assert_eq!(warned[0]["kind"], "newer_score_version");
    }
}

#[test]
fn a_newer_work_leaves_out_only_the_instruction_with_an_unknown_value() {
    for (name, score, hard, budget) in works() {
        let count = score["instructions"].as_array().unwrap().len();
        // The first, the last, and one in the middle: a compact Score's groups
        // and anchors name instructions by their places, which must hold.
        for index in [0, count / 2, count - 1] {
            let mut unknown = with_version(&score, "0.27.0");
            unknown["instructions"][index]["weight"] = json!("hologram");
            let answer = draw(&unknown, &hard, &budget);
            assert!(answer["svg"].is_string(), "{name} #{index}: {answer}");
            let warned = warnings(&answer);
            assert_eq!(warned.len(), 1, "{name} #{index}: {answer}");
            assert_eq!(warned[0]["omitted_instructions"], json!([index]));
            assert!(warned[0]["reason"].as_str().unwrap().contains("hologram"));
        }
    }
}

#[test]
fn an_unknown_value_in_a_known_version_is_still_refused() {
    for (name, score, hard, budget) in works() {
        let mut unknown = score.clone();
        unknown["instructions"][0]["weight"] = json!("hologram");
        let answer = draw(&unknown, &hard, &budget);
        assert_eq!(answer["error"], "invalid_saved_performance", "{name}");
    }
}
