//! A broken line of a hand tool is its own stroke cut across (render engine 114).

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use serde_json::{Value, json};

const HANDS: [&str; 15] = [
    "silverpoint",
    "pencil",
    "pen",
    "crayon",
    "chalk",
    "brush_thin",
    "brush_thick",
    "gouache",
    "watercolor",
    "oil_paint",
    "oil_pastel",
    "painting_knife",
    "burin",
    "drypoint",
    "etching",
];
const PROFILES: [SvgProfile; 4] = [
    SvgProfile::Display,
    SvgProfile::Live,
    SvgProfile::Editable,
    SvgProfile::Compat,
];

fn request(instruction: &Value, profile: SvgProfile) -> RenderRequest {
    RenderRequest {
        score: serde_json::from_value(json!({
            "version": "0.27.0", "instructions": [instruction]
        }))
        .unwrap(),
        options: RenderOptions {
            resolved_color_map: [("red".to_owned(), "#cc0000".to_owned())].into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: profile,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    }
}

fn draw(instruction: &Value, profile: SvgProfile) -> String {
    render(request(instruction, profile)).unwrap().svg
}

fn mark(primitive: &str, weight: &str, style: &str) -> Value {
    let mut mark =
        json!({"primitive": primitive, "weight": weight, "style": style, "color": "red"});
    let place = match primitive {
        "line" | "free_line" => json!({"from": [0.1, 0.5], "to": [0.9, 0.5]}),
        "arc" => json!({"center": [0.5, 0.5], "radius": 0.3, "angle_start": 0, "angle_end": 200}),
        _ => json!({"center": [0.5, 0.5], "radius": 0.3}),
    };
    mark.as_object_mut()
        .unwrap()
        .extend(place.as_object().unwrap().clone());
    mark
}

/// The outlines of the paths of an SVG, one list of rings for each `d`.
fn paths(svg: &str) -> Vec<Vec<Vec<[f64; 2]>>> {
    svg.split(" d=\"")
        .skip(1)
        .map(|rest| {
            rest[..rest.find('"').unwrap()]
                .split('M')
                .skip(1)
                .map(|ring| {
                    let numbers = ring
                        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                        .filter(|word| !word.is_empty())
                        .map(|word| word.parse::<f64>().unwrap())
                        .collect::<Vec<_>>();
                    numbers.as_chunks::<2>().0.to_vec()
                })
                .collect()
        })
        .collect()
}

fn span(ring: &[[f64; 2]]) -> (f64, f64) {
    ring.iter().fold((f64::MAX, f64::MIN), |(low, high), p| {
        (low.min(p[0]), high.max(p[0]))
    })
}

#[test]
fn every_hand_tool_is_cut_and_no_thin_line_is_laid() {
    for weight in HANDS {
        for primitive in ["line", "free_line", "arc", "circle"] {
            for style in ["dotted", "dashed", "dash_dot"] {
                for profile in PROFILES {
                    let name = format!("{weight} {primitive} {style} {profile:?}");
                    let broken = draw(&mark(primitive, weight, style), profile);
                    assert!(!broken.contains("<line "), "{name}");
                    assert!(!broken.contains("<mask"), "{name}");
                    // Only a wash's parted pigment has dashes of its own.
                    assert!(
                        weight == "watercolor" || !broken.contains("stroke-dasharray"),
                        "{name}"
                    );
                    // One path holds every dash of a stroke; the knife lays
                    // its line down in several strokes.
                    let rings = paths(&broken).into_iter().map(|rings| rings.len());
                    let dashes = if weight == "painting_knife" {
                        rings.sum::<usize>()
                    } else {
                        rings.max().unwrap_or(0)
                    };
                    assert!(dashes >= 9, "{name}: {dashes}");
                }
            }
        }
    }
}

#[test]
fn a_dotted_line_has_open_gaps_and_keeps_its_two_ends() {
    for thinness in ["extra_fine", "thick", "extra_thick"] {
        let mut dotted = mark("line", "pen", "dotted");
        dotted["thinness"] = json!(thinness);
        let dots = paths(&draw(&dotted, SvgProfile::Editable));
        let dots = &dots[dots.len() - 1];
        assert!(dots.len() > 30, "{thinness}");
        let spans = dots.iter().map(|dot| span(dot)).collect::<Vec<_>>();
        assert!((spans[0].0 - 100.0).abs() < 0.5, "{thinness}");
        assert!((spans[spans.len() - 1].1 - 900.0).abs() < 0.5, "{thinness}");
        for pair in spans.windows(2) {
            let gap = pair[1].0 - pair[0].1;
            assert!(gap > 11.0, "{thinness}: a gap of {gap}");
            assert!(pair[0].1 - pair[0].0 < gap, "{thinness}: a dot is short");
        }
    }
}

#[test]
fn a_line_too_short_to_break_and_a_point_stay_whole() {
    for (style, whole) in [("dotted", 0.006), ("dashed", 0.02)] {
        let mut short = mark("line", "pen", style);
        short["to"] = json!([0.1 + whole, 0.5]);
        let one = paths(&draw(&short, SvgProfile::Editable));
        assert_eq!(one[one.len() - 1].len(), 1, "{style}");
        // Five times as long, it has its gap.
        short["to"] = json!([0.1 + whole * 5.0, 0.5]);
        let cut = paths(&draw(&short, SvgProfile::Editable));
        assert!(cut[cut.len() - 1].len() >= 2, "{style}");
    }
    let point = |style: &str| {
        json!({"primitive": "point", "center": [0.5, 0.5], "radius": 0.02, "filled": true,
               "weight": "pen", "style": style, "color": "red"})
    };
    // Its outline is two whole banks.
    let dot = paths(&draw(&point("dotted"), SvgProfile::Editable));
    assert_eq!(dot[dot.len() - 1].len(), 2);
}

#[test]
fn the_computer_and_the_drafting_pens_keep_their_dashes() {
    for weight in ["computer", "technical_pen", "rotring"] {
        for primitive in ["line", "free_line"] {
            let svg = draw(&mark(primitive, weight, "dashed"), SvgProfile::Display);
            assert!(svg.contains("stroke-dasharray=\"12,8\""), "{weight}");
        }
    }
}

#[cfg(feature = "geometry-export")]
#[test]
fn the_3d_reader_is_given_the_places_of_the_painted_dashes() {
    use inku_render::geometry_export::{export_geometry, export_geometry_marks};
    use inku_score::{HardResourcePolicy, OperationalResourceBudget, ResourceBudget};
    let budget: ResourceBudget = serde_json::from_value(json!({
        "maximum": {"logical_objects": 16, "primitive_marks": 16, "object_templates": 16,
            "maximum_per_template_primitive_marks": 16, "maximum_resolved_count": 16,
            "template_nodes": 16, "anchor_instances": 16, "transform_instances": 16,
            "placement_instances": 16, "fill_instances": 16}
    }))
    .unwrap();
    let hard = HardResourcePolicy {
        identity: "broken-line-test".into(),
        budget,
    };
    for primitive in ["line", "free_line", "arc"] {
        for weight in ["pen", "etching", "technical_pen"] {
            let request = request(&mark(primitive, weight, "dotted"), SvgProfile::Editable);
            let budget = OperationalResourceBudget(budget);
            let scene = export_geometry(&request, &hard, budget, 16).unwrap();
            let marks = export_geometry_marks(&request, &hard, budget, 16).unwrap();
            let painted = &scene.marks[0];
            assert_eq!(marks.marks[0].dash.len(), 2, "{primitive} {weight}");
            if weight == "technical_pen" {
                assert_eq!(painted.dash.len(), 2);
                assert!(painted.dash_spans.is_empty());
                continue;
            }
            assert!(painted.dash.is_empty(), "{primitive} {weight}");
            let spans = &painted.dash_spans;
            assert!(spans.len() > 20, "{primitive} {weight}");
            assert!(spans[0][0] < 0.002 && spans[spans.len() - 1][1] > 0.998);
            assert!(spans.windows(2).all(|pair| pair[1][0] > pair[0][1]));
            if primitive == "line" && weight == "pen" {
                // On the straight path a share is a place across the paper.
                let svg = draw(&mark("line", "pen", "dotted"), SvgProfile::Editable);
                let dots = paths(&svg);
                for (dot, [from, to]) in dots[dots.len() - 1].iter().zip(spans) {
                    let (left, right) = span(dot);
                    assert!((left - (100.0 + 800.0 * from)).abs() < 1.0, "{left} {from}");
                    assert!((right - (100.0 + 800.0 * to)).abs() < 1.0, "{right} {to}");
                }
            }
        }
    }
}
