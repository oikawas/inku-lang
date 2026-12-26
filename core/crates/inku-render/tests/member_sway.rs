//! How the hand sways the members of a horizontal or vertical line (render engine 113):
//! bars stay as placed, and the parts of one thing sway as one body.

mod typed_score;

use inku_render::checked_performance::resolve_checked_performance_with_resources;
use inku_render::performance::{PerformancePlan, PerformanceRequest};
use inku_render::planning::instruction_anchor;
use inku_render::types::{CanvasSize, Instruction, Point, Score};
use inku_score::math::DetFloat;
use serde_json::{Value, json};
use typed_score::{arrangement, unlimited};

fn score(instructions: Vec<Value>, mirrors: Value) -> Score {
    serde_json::from_value(json!({
        "version": "0.27.0", "instructions": instructions, "mirror_relations": mirrors,
        "resource_policy": unlimited("test")
    }))
    .expect("a Score")
}

fn perform(instructions: Vec<Value>, mirrors: Value) -> PerformancePlan {
    let score = score(instructions, mirrors);
    let policy = score.resource_policy.clone().expect("a resource policy");
    resolve_checked_performance_with_resources(
        PerformanceRequest {
            score: &score,
            performance_seed: Some(2718),
            composition_seed: Some(2718),
            canvas: Some(CanvasSize::new(1000.0, 1000.0)),
        },
        Default::default(),
        &policy.hard_policy,
        policy.operational_budget,
    )
    .expect("the Score performs")
}

/// The performed members of each statement.
fn members(instructions: Vec<Value>) -> Vec<Vec<Instruction>> {
    let mut found = vec![Vec::new(); instructions.len()];
    let plan = perform(instructions, json!([]));
    for (instruction, entry) in plan.performed_instructions() {
        found[entry.original_instruction_index].push(instruction.clone());
    }
    found
}

/// `count` copies of `mark` on a horizontal line about (x, y).
fn row(owner: usize, count: u32, x: f64, y: f64, cell_width: f64, mark: Value) -> Value {
    let recipe = json!({"kind": "horizontal_line", "cell_width": cell_width});
    placed(owner, count, x, y, recipe, mark)
}

fn placed(owner: usize, count: u32, x: f64, y: f64, recipe: Value, mut mark: Value) -> Value {
    let region = json!([x, y, x, y]);
    mark["at"] = json!({"region": region});
    mark["arrangement"] = arrangement(
        owner,
        count,
        json!({"kind": "named", "region": region}),
        recipe,
    );
    mark
}

fn mark(primitive: &str, width: f64, height: f64, color: &str) -> Value {
    json!({
        "primitive": primitive, "size": [width, height], "weight": "gouache",
        "color": color, "filled": true
    })
}

fn turn(member: &Instruction) -> f64 {
    member.rotation.unwrap_or(0.0)
}

fn width(member: &Instruction) -> f64 {
    member.size.expect("a box").x
}

fn sways(members: &[Instruction]) -> bool {
    members
        .iter()
        .any(|member| (width(member) - width(&members[0])).abs() > 1.0e-6)
        && members.iter().any(|member| turn(member).abs() > 1.0)
}

fn close(left: Point, right: Point) -> bool {
    (left.x - right.x).abs() < 1.0e-9 && (left.y - right.y).abs() < 1.0e-9
}

/// Whether each part of `other` keeps the place it was given in the matching
/// member of `body`, `offset` from its center, at one tilt and one scale.
#[track_caller]
fn assert_one_body(body: &[Instruction], other: &[Instruction], offset: Point, ratio: f64) {
    for (body, part) in body.iter().zip(other) {
        assert!((turn(body) - turn(part)).abs() < 1.0e-9);
        assert!((width(part) / width(body) - ratio).abs() < 1.0e-9);
        let scale = width(body) / STATED_WIDTH;
        let (sin, cos) = turn(body).to_radians().dsin_cos();
        let center = instruction_anchor(body);
        let expected = Point::new(
            center.x + scale * (cos * offset.x - sin * offset.y),
            center.y + scale * (sin * offset.x + cos * offset.y),
        );
        assert!(close(instruction_anchor(part), expected));
    }
}

const STATED_WIDTH: f64 = 0.12;

#[test]
fn bars_in_a_line_keep_their_length_and_stand_straight() {
    for primitive in ["square", "ellipse", "triangle"] {
        let bars = members(vec![row(
            0,
            6,
            0.5,
            0.5,
            0.15,
            mark(primitive, 0.04, 0.5, "black"),
        )]);
        assert_eq!(bars[0].len(), 6);
        for bar in &bars[0] {
            assert_eq!(bar.rotation, None);
            assert!((width(bar) - 0.04).abs() < 1.0e-12);
        }
    }
    let rungs = members(vec![placed(
        0,
        6,
        0.5,
        0.5,
        json!({"kind": "vertical_line", "cell_height": 0.15}),
        mark("square", 0.5, 0.04, "black"),
    )]);
    assert!(rungs[0].iter().all(|rung| rung.rotation.is_none()));
}

#[test]
fn stout_members_and_bars_off_a_line_sway_as_before() {
    let boxes = members(vec![row(
        0,
        6,
        0.5,
        0.5,
        0.15,
        mark("square", 0.12, 0.12, "black"),
    )]);
    assert!(sways(&boxes[0]));
    let step = json!({"kind": "diagonal_line", "step": [0.12, 0.05]});
    let blades = members(vec![placed(
        0,
        6,
        0.5,
        0.5,
        step,
        mark("square", 0.04, 0.4, "black"),
    )]);
    assert!(sways(&blades[0]));
}

#[test]
fn the_parts_of_one_thing_sway_as_one_body() {
    // Five bodies, four bellies on the first four of them.
    let found = members(vec![
        row(
            0,
            5,
            0.5,
            0.5,
            0.18,
            mark("ellipse", STATED_WIDTH, 0.3, "black"),
        ),
        row(1, 4, 0.41, 0.53, 0.18, mark("ellipse", 0.06, 0.2, "white")),
    ]);
    assert!(sways(&found[0]));
    assert_one_body(&found[0], &found[1], Point::new(0.0, 0.03), 0.5);
}

#[test]
fn a_bar_or_a_tool_without_a_hand_holds_the_whole_thing_still() {
    let head = |weight: &str| {
        let mut head = mark("ellipse", 0.05, 0.06, "red");
        head["weight"] = json!(weight);
        head
    };
    for (stick, weight) in [
        (mark("square", 0.02, 0.4, "yellow"), "gouache"),
        (mark("square", 0.2, 0.4, "yellow"), "technical_pen"),
    ] {
        let found = members(vec![
            row(0, 5, 0.5, 0.5, 0.18, stick),
            row(1, 5, 0.5, 0.32, 0.18, head(weight)),
        ]);
        for member in found.iter().flatten() {
            assert_eq!(member.rotation, None);
        }
    }
}

#[test]
fn an_underlay_sways_with_its_row_at_either_offset() {
    for offset in [0.008, 0.016] {
        // The lowest color is printed first; one between them lies halfway.
        let laid = |owner: usize, off: f64, color: &str, mut size: Value| {
            size["color"] = json!(color);
            row(owner, 5, 0.5 + off, 0.5 + off, 0.18, size)
        };
        let size = mark("ellipse", STATED_WIDTH, 0.2, "red");
        let found = members(vec![
            laid(0, offset, "orange", size.clone()),
            laid(1, offset / 2.0, "white", size.clone()),
            laid(2, 0.0, "red", size),
        ]);
        assert!(sways(&found[2]));
        assert_one_body(&found[2], &found[0], Point::new(offset, offset), 1.0);
        let half = Point::new(offset / 2.0, offset / 2.0);
        assert_one_body(&found[2], &found[1], half, 1.0);
        // The offset passes a quarter of these marks' width.
        let small = mark("square", 0.03, 0.03, "red");
        let found = members(vec![
            laid(0, offset, "orange", small.clone()),
            laid(1, 0.0, "red", small),
        ]);
        assert!(sways(&found[1]));
        for (under, top) in found[0].iter().zip(&found[1]) {
            assert!((turn(under) - turn(top)).abs() < 1.0e-9);
            assert!((width(under) - width(top)).abs() < 1.0e-12);
        }
    }
}

#[test]
fn rows_that_take_turns_or_lie_on_each_other_sway_apart() {
    let square = |color: &str| mark("square", 0.05, 0.05, color);
    let apart = |found: &[Vec<Instruction>]| {
        assert!(sways(&found[0]) && sways(&found[1]));
        assert!(
            found[0]
                .iter()
                .zip(&found[1])
                .any(|(left, right)| (turn(left) - turn(right)).abs() > 1.0)
        );
    };
    // Red and blue in turn, half the spacing apart.
    apart(&members(vec![
        row(0, 5, 0.48, 0.5, 0.12, square("red")),
        row(1, 5, 0.54, 0.5, 0.12, square("blue")),
    ]));
    // Small marks in turn, closer to each other than an underlay may lie.
    let dot = |color: &str| mark("square", 0.012, 0.012, color);
    apart(&members(vec![
        row(0, 9, 0.5, 0.5, 0.03, dot("red")),
        row(1, 9, 0.515, 0.5, 0.03, dot("blue")),
    ]));
    // The bands of a rainbow: only the sway shows the lower color.
    apart(&members(vec![
        row(0, 5, 0.5, 0.5, 0.18, square("red")),
        row(1, 5, 0.5, 0.5, 0.18, square("orange")),
    ]));
}

#[test]
fn a_mirror_follows_a_thing_the_hand_moved() {
    let circle = |radius: f64, color: &str| {
        json!({
            "primitive": "circle", "radius": radius, "weight": "gouache",
            "color": color, "filled": true
        })
    };
    // Eyes high on their faces move with the faces' size and tilt; the last row
    // is the eyes' mirror image.
    let plan = perform(
        vec![
            row(0, 5, 0.5, 0.3, 0.18, mark("ellipse", 0.1, 0.2, "black")),
            row(1, 5, 0.5, 0.24, 0.18, circle(0.02, "white")),
            row(2, 5, 0.5, 0.8, 0.18, circle(0.02, "white")),
        ],
        json!([{
            "target": {"kind": "instruction", "instruction_index": 1},
            "follower": {"kind": "instruction", "instruction_index": 2},
            "follower_facts": {"dimensions_fixed": false}
        }]),
    );
    let diagnostics = &plan.execution.as_ref().expect("a summary").diagnostics;
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let of = |owner: usize| {
        plan.performed_instructions()
            .filter(|(_, entry)| entry.original_instruction_index == owner)
            .map(|(instruction, _)| instruction.clone())
            .collect::<Vec<_>>()
    };
    let (eyes, images) = (of(1), of(2));
    let placed_x = |index: usize| 0.5 + (index as f64 - 2.0) * 0.18;
    assert!(
        eyes.iter()
            .enumerate()
            .any(|(index, eye)| (instruction_anchor(eye).x - placed_x(index)).abs() > 1.0e-3)
    );
    for (eye, image) in eyes.iter().zip(&images) {
        assert!((eye.radius.unwrap() - image.radius.unwrap()).abs() < 1.0e-12);
    }
}

/// The 3D export and the export that paints nothing read the same performance
/// as the drawing.
#[cfg(feature = "geometry-export")]
#[test]
fn both_exports_place_the_marks_where_the_drawing_does() {
    use inku_render::geometry_export::{GeometryShape, export_geometry, export_geometry_marks};
    use inku_render::types::{RenderOptions, RenderRequest, SvgProfile};

    let eye = json!({
        "primitive": "circle", "radius": 0.02, "weight": "gouache", "color": "white", "filled": true
    });
    let instructions = vec![
        row(0, 5, 0.5, 0.5, 0.18, mark("ellipse", 0.1, 0.2, "black")),
        row(1, 5, 0.5, 0.44, 0.18, eye),
    ];
    let eyes = members(instructions.clone()).remove(1);
    let request = RenderRequest {
        score: score(instructions, json!([])),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(2718),
            composition_seed: Some(2718),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let policy = request.score.resource_policy.clone().expect("a policy");
    let (hard, budget) = (&policy.hard_policy, policy.operational_budget);
    for scene in [
        export_geometry(&request, hard, budget, 100).expect("a scene"),
        export_geometry_marks(&request, hard, budget, 100).expect("the marks"),
    ] {
        let marks = scene.marks.iter().filter(|mark| mark.source_index == 1);
        assert_eq!(marks.clone().count(), eyes.len());
        for (mark, eye) in marks.zip(&eyes) {
            let GeometryShape::Round {
                center: [x, y],
                radii,
            } = mark.shape
            else {
                panic!("a round mark");
            };
            let [a, b, c, d, e, f] = mark.transform;
            let at = Point::new(a * x + c * y + e, b * x + d * y + f);
            let center = eye.center.expect("a center");
            assert!((at.x - center.x).abs() < 1.0e-9);
            assert!((at.y - center.y).abs() < 1.0e-9);
            assert!((radii[0] - eye.radius.expect("a radius")).abs() < 1.0e-9);
        }
    }
}
