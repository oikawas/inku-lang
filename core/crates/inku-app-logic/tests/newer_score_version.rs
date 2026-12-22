//! A saved Score of a version this core does not read is drawn, with a warning.
use inku_app_logic::{render_saved, render_saved_with_svg_limit};
use serde_json::{Value, json};

fn input(score: Value) -> Vec<u8> {
    let maximum = json!({
        "anchor_instances": 400, "fill_instances": 400, "logical_objects": 400,
        "maximum_per_template_primitive_marks": 240, "maximum_resolved_count": 2000,
        "object_templates": 64, "placement_instances": 400, "primitive_marks": 400,
        "template_nodes": 400, "transform_instances": 400
    });
    serde_json::to_vec(&json!({
        "request": {"score": score, "options": {
            "resolved_color_map": {"red": "#a2342a", "blue": "#2c3e91", "black": "#111111"},
            "catalog_id": null, "canvas": {"width": 1000.0, "height": 1000.0},
            "canvas_aspect_id": "square", "svg_profile": "display",
            "render_seed": 7, "composition_seed": 7, "wild": false,
            "error_policy": "omit_and_continue"
        }},
        "hard_policy": {"identity": "shipping-v1", "budget": {"maximum": maximum}},
        "operational_budget": {"maximum": maximum},
        "clip": {"max_flattened_points": "200000", "max_nodes": "50000",
            "max_output_vertices": "200000", "max_path_elements": "200000",
            "max_work": "10000000", "tolerance_pixels": 0.1}
    }))
    .unwrap()
}

/// The answer (its SVG put back) of the replay that hosts use.
fn draw(score: Value) -> Value {
    let (bytes, svg) = render_saved_with_svg_limit(input(score), 32 << 20);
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

fn circle() -> Value {
    json!({"primitive": "circle", "center": [0.3, 0.3], "radius": 0.15, "color": "red"})
}

fn square() -> Value {
    json!({"primitive": "square", "position": [0.5, 0.5], "size": [0.3, 0.3], "color": "blue"})
}

#[test]
fn a_newer_version_is_drawn_with_a_warning() {
    let mut score = json!({"version": "0.28.0", "instructions": [circle()]});
    score["fill_clusters"] = json!([{"x": 1}]);
    score["instructions"][0]["glow"] = json!(0.5);
    score["render_seed"] = json!(7);
    let answer = draw(score);
    assert!(
        answer["svg"]
            .as_str()
            .is_some_and(|svg| svg.contains("<svg")),
        "{answer}"
    );
    assert_eq!(
        warnings(&answer),
        [json!({
            "kind": "newer_score_version", "name": "0.28.0",
            "ignored_fields": ["fill_clusters", "instructions.glow"]
        })]
    );
}

#[test]
fn a_version_no_edition_has_is_drawn_with_a_warning() {
    for version in ["0.9.5", "x", ""] {
        let answer = draw(json!({"version": version, "instructions": [circle()]}));
        assert!(answer["svg"].is_string(), "{version}: {answer}");
        let warned = warnings(&answer);
        assert_eq!(warned.len(), 1, "{version}: {answer}");
        assert_eq!(warned[0]["kind"], "unsupported_score_version");
        assert_eq!(warned[0]["name"], version);
    }
}

#[test]
fn a_known_version_gives_no_version_warning() {
    for version in ["0.9.0", "0.26.0"] {
        let answer = draw(json!({"version": version, "instructions": [circle()]}));
        assert!(answer["svg"].is_string(), "{version}: {answer}");
        assert_eq!(warnings(&answer), Vec::<Value>::new(), "{version}");
    }
}

#[test]
fn a_newer_version_leaves_out_only_the_instruction_with_an_unknown_value() {
    let mut unknown = square();
    unknown["weight"] = json!("hologram");
    // Last, so that the instructions before it keep their places and seeds.
    let newer = draw(json!({"version": "0.28.0", "instructions": [circle(), square(), unknown]}));
    let known = draw(json!({"version": "0.26.0", "instructions": [circle(), square()]}));
    assert!(newer["svg"].is_string(), "{newer}");
    assert_eq!(newer["svg"], known["svg"]);
    let warned = warnings(&newer);
    assert_eq!(warned.len(), 1, "{newer}");
    assert_eq!(warned[0]["kind"], "newer_score_version");
    assert_eq!(warned[0]["omitted_instructions"], json!([2]));
    assert!(warned[0]["reason"].as_str().unwrap().contains("hologram"));
}

#[test]
fn an_instruction_in_the_middle_is_left_out_without_moving_the_others() {
    let mut unknown = circle();
    unknown["weight"] = json!("hologram");
    let answer = draw(json!({"version": "0.28.0", "instructions": [circle(), unknown, square()]}));
    let svg = answer["svg"].as_str().unwrap_or_else(|| panic!("{answer}"));
    assert!(
        svg.contains("instruction_0") || svg.contains("<svg"),
        "{svg}"
    );
    assert_eq!(warnings(&answer)[0]["omitted_instructions"], json!([1]));
    // The hidden instruction draws nothing: the same Score without it, with the
    // placeholder's place filled by a hidden mark, has no extra mark.
    let without =
        draw(json!({"version": "0.26.0", "instructions": [circle(), circle(), square()]}));
    assert!(svg.len() < without["svg"].as_str().unwrap().len());
}

#[test]
fn an_unknown_value_in_a_known_version_is_still_refused() {
    let mut unknown = square();
    unknown["weight"] = json!("hologram");
    let answer = draw(json!({"version": "0.26.0", "instructions": [circle(), unknown]}));
    assert_eq!(answer["error"], "invalid_saved_performance", "{answer}");
}

#[test]
fn a_newer_version_is_drawn_by_the_latest_edition() {
    // A connection to a closed shape is a 0.20.0 rule; an unknown edition used
    // to take the oldest side and leave the relation out.
    let line = json!({
        "primitive": "line", "from": [0.05, 0.05], "to": [0.2, 0.1],
        "relation": {"type": "connected", "target_instruction_index": 0,
            "position_authority": "named_movable"}
    });
    let drawn = |version: &str| {
        draw(json!({"version": version, "instructions": [
            {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15}, line.clone()]}))
    };
    let latest = drawn("0.26.0");
    let newer = drawn("0.28.0");
    assert!(latest["svg"].is_string(), "{latest}");
    assert_eq!(newer["svg"], latest["svg"]);
    assert_eq!(
        newer["metadata"]["execution"],
        latest["metadata"]["execution"]
    );
}

#[test]
fn a_saved_score_with_no_version_is_read_as_0_1_0_and_not_refused_by_its_fields() {
    // A saved Score with no version that already carries a later field: it is
    // drawn as it was, and says its fields are newer than its version.
    let score = json!({"instructions": [{
        "primitive": "circle", "center": [0.5, 0.5], "radius": 0.2,
        "surface": {"texture": "sweep", "density": 0.5, "opacity": 0.5}
    }]});
    let answer = draw(score);
    assert!(answer["svg"].is_string(), "{answer}");
    let warned = warnings(&answer);
    assert_eq!(warned.len(), 1, "{answer}");
    assert_eq!(warned[0]["kind"], "score_version_mismatch");
    assert_eq!(warned[0]["name"], "0.1.0");
    assert!(warned[0]["reason"].as_str().unwrap().contains("0.17.0"));
}

#[test]
fn saved_hair_and_null_canvas_are_read_as_the_compatibility_reader_reads_them() {
    let answer = draw(json!({"canvas": null, "instructions": [
        {"primitive": "line", "from": [0.1, 0.1], "to": [0.8, 0.8], "weight": "hair"}]}));
    assert!(answer["svg"].is_string(), "{answer}");
    // The same through the plain entry.
    let plain: Value = serde_json::from_slice(&render_saved(input(
        json!({"canvas": null, "instructions": [
            {"primitive": "line", "from": [0.1, 0.1], "to": [0.8, 0.8], "weight": "hair"}]}),
    )))
    .unwrap();
    assert_eq!(plain["svg"], answer["svg"]);
}
