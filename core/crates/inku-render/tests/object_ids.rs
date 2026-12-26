//! Several words in one Score, whose bodies perform more marks than they state, must
//! not write one id twice: every id is defined once and every reference has its target.

use std::collections::BTreeSet;

use inku_render::compat_clip::ClipLimits;
use inku_render::render::{CompatFillClipPolicy, render_with_resources};
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};
use serde_json::{Value, json};

fn svg(score: &Value, profile: SvgProfile) -> String {
    let score: Score = serde_json::from_value(score.clone()).expect("a Score");
    let policy = score.resource_policy.clone().expect("a resource policy");
    let clip = CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: ClipLimits {
            max_nodes: 50_000,
            max_path_elements: 200_000,
            max_flattened_points: 200_000,
            max_work: 10_000_000,
            max_output_vertices: 200_000,
        },
    };
    let request = RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(2718),
            composition_seed: Some(2718),
            wild: false,
            error_policy: Default::default(),
        },
    };
    render_with_resources(
        request,
        &policy.hard_policy,
        policy.operational_budget,
        clip,
    )
    .expect("the Score renders")
    .svg
}

fn unlimited(identity: &str) -> Value {
    let maximum: Value = [
        "logical_objects",
        "primitive_marks",
        "object_templates",
        "maximum_per_template_primitive_marks",
        "maximum_resolved_count",
        "template_nodes",
        "anchor_instances",
        "transform_instances",
        "placement_instances",
        "fill_instances",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), json!(4096)))
    .collect::<serde_json::Map<_, _>>()
    .into();
    json!({
        "accounting_id": "inku.resource-accounting.v1",
        "hard_policy": {"identity": identity, "budget": {"maximum": maximum}},
        "operational_budget": {"maximum": maximum}
    })
}

fn arrangement(owner: usize, count: u32, anchor: Value, recipe: Value) -> Value {
    let origin = match anchor["kind"].as_str() {
        Some("enclosing_group") => "template_single",
        _ if count == 1 => "omitted_default",
        _ => "explicit",
    };
    json!({
        "count": count, "layout": "horizontal",
        "resolved": {
            "owner": {"kind": "source_instruction", "instruction_index": owner},
            "count_origin": {"kind": origin},
            "anchor": anchor, "recipe": recipe, "domain": [1.0, 1.0],
            "first_instance_ordinal": 0,
            "ordinal_scheme": "source_member_then_instance_v1"
        }
    })
}

/// `words` copies of one word side by side; its body is `body`, with `fill` groups.
fn score(words: usize, body: &[Value], fill: &[Value]) -> Value {
    let instructions: Vec<Value> = (0..words)
        .map(|index| {
            let anchor = json!({"kind": "numeric", "point": [0.3 + 0.4 * index as f64, 0.5]});
            json!({
                "primitive": "square", "size": [0.6, 0.6], "weight": "pen", "color": "black",
                "arrangement": arrangement(index, 1, anchor, json!({"kind": "place"}))
            })
        })
        .collect();
    let templates: Vec<Value> = (0..words)
        .map(|index| {
            json!({
                "instruction_index": index, "aspect": [1, 1],
                "body": {
                    "version": "0.27.0", "instructions": body, "fill_groups": fill,
                    "resource_policy": unlimited("inku.object-template.v1")
                }
            })
        })
        .collect();
    json!({
        "version": "0.27.0", "instructions": instructions, "object_templates": templates,
        "resource_policy": unlimited("test")
    })
}

/// A filled leaf: two arcs that touch and carry one fill, at `first` and `first + 1`.
fn leaf(first: usize, x: f64, weight: &str) -> [Value; 2] {
    let arc = |index: usize, y: f64, start: f64, end: f64| {
        let anchor = json!({"kind": "numeric", "point": [x, y]});
        json!({
            "primitive": "arc", "center": [x, y], "radius": 0.0833, "weight": weight,
            "angle_start": start, "angle_end": end, "color": "green", "filled": true,
            "arrangement": arrangement(index, 1, anchor, json!({"kind": "place"}))
        })
    };
    let mut second = arc(first + 1, 0.53, 143.13, 36.87);
    second["relation"] = json!({
        "type": "touching", "target_instruction_index": first,
        "position_authority": "named_movable",
        "touching_constraints": {"dimensions_fixed": true, "direction_fixed": false}
    });
    [arc(first, 0.47, -143.13, -36.87), second]
}

/// Four circles in a row.
fn counted_four(owner: usize, weight: &str) -> Value {
    let mut mark = counted(weight);
    mark["arrangement"]["count"] = json!(4);
    mark["arrangement"]["resolved"]["owner"]["instruction_index"] = json!(owner);
    mark
}

/// Seven circles in a row.
fn counted(weight: &str) -> Value {
    json!({
        "primitive": "circle", "radius": 0.05, "weight": weight, "color": "blue", "filled": true,
        "at": {"region": [0.5, 0.5, 0.5, 0.5]},
        "arrangement": arrangement(
            0, 7,
            json!({"kind": "named", "region": [0.5, 0.5, 0.5, 0.5]}),
            json!({"kind": "horizontal_line", "cell_width": 0.14})
        )
    })
}

/// Eight circles in a circle.
fn filling(weight: &str) -> (Value, Value) {
    (
        json!({
            "primitive": "circle", "radius": 0.16, "weight": weight, "color": "blue", "filled": true,
            "arrangement": arrangement(
                0, 1, json!({"kind": "enclosing_group"}), json!({"kind": "place"})
            )
        }),
        json!({
            "boundary": "clip_to_target", "start": 0, "end": 1, "logical_count": 8,
            "ordinal_scheme": "source_member_then_instance_v1",
            "owner": {"kind": "instruction", "source_instruction_index": 0},
            "recipe": "uniform_in_region",
            "members": [{"start": 0, "end": 1, "symbolic": {
                "count_origin": {"kind": "explicit"}, "first_instance_ordinal": 0,
                "instance_count": 8, "kind": "primitive", "member_ordinal": 0,
                "owner": {"kind": "source_instruction", "instruction_index": 0}
            }}],
            "target": {
                "geometry": {
                    "kind": "shape", "primitive": "circle",
                    "anchor": {"kind": "numeric", "point": [0.5, 0.5]},
                    "dimensions": {"kind": "circle", "radius": 0.25}
                },
                "owner": {
                    "kind": "inline_shape", "source": {"clause_index": 1, "region_index": 1},
                    "source_instruction_index": 7
                },
                "reference_area": 0.196_349_540_849_375
            }
        }),
    )
}

fn between<'a>(svg: &'a str, open: &str, close: char) -> Vec<&'a str> {
    svg.split(open)
        .skip(1)
        .map(|rest| rest.split(close).next().expect("a value"))
        .collect()
}

#[track_caller]
fn check(svg: &str) {
    let ids = between(svg, " id=\"", '"');
    let known: BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), known.len(), "an id is defined twice");
    assert!(!ids.is_empty());
    for reference in between(svg, "url(#", ')')
        .into_iter()
        .chain(between(svg, "href=\"#", '"'))
    {
        assert!(known.contains(reference), "{reference} has no definition");
    }
}

#[test]
fn words_that_count_their_marks_write_every_id_once() {
    for weight in [
        "watercolor",
        "painting_knife",
        "computer",
        "pencil",
        "etching",
    ] {
        for profile in [
            SvgProfile::Display,
            SvgProfile::Editable,
            SvgProfile::Compat,
        ] {
            check(&svg(&score(2, &[counted(weight)], &[]), profile));
        }
    }
}

#[test]
fn words_that_fill_a_range_write_every_id_once() {
    for weight in ["watercolor", "painting_knife", "computer"] {
        let (mark, fill) = filling(weight);
        check(&svg(&score(2, &[mark], &[fill]), SvgProfile::Display));
    }
}

#[test]
fn words_with_a_surface_write_every_id_once() {
    for texture in ["stipple", "hatch", "grain", "wash"] {
        let mut mark = counted("pen");
        mark["filled"] = json!(false);
        mark["surface"] = json!({"texture": texture, "density": 0.5, "scale": 1.0, "opacity": 0.8});
        check(&svg(&score(2, &[mark], &[]), SvgProfile::Display));
    }
}

#[test]
fn only_an_id_that_repeats_takes_a_suffix() {
    let single = svg(
        &score(1, &[counted("watercolor")], &[]),
        SvgProfile::Display,
    );
    let double = svg(
        &score(2, &[counted("watercolor")], &[]),
        SvgProfile::Display,
    );
    let suffixed = |svg: &str| {
        between(svg, " id=\"", '"')
            .iter()
            .filter(|id| id.ends_with("-w1"))
            .count()
    };
    assert_eq!(suffixed(&single), 0);
    assert!(suffixed(&double) > 0);
}

#[test]
fn words_with_leaves_write_every_id_once() {
    for weight in ["pen", "oil_paint", "computer", "brush_thick"] {
        // The second leaf of the first word performs at the numbers of the first
        // leaf of the second word.
        let mut body = leaf(0, 0.25, weight).to_vec();
        body.push(counted_four(2, weight));
        body.extend(leaf(3, 0.75, weight));
        let svg = svg(&score(2, &body, &[]), SvgProfile::Display);
        assert!(svg.contains("closed-arc-pair-fill-v1"), "{weight}");
        check(&svg);
    }
}
