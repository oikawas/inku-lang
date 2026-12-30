//! How the hand sways the members of a straight row (render engine 119):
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
    on_paper(instructions, mirrors, CanvasSize::new(1000., 1000.))
}

fn on_paper(instructions: Vec<Value>, mirrors: Value, canvas: CanvasSize) -> PerformancePlan {
    let score = score(instructions, mirrors);
    let policy = score.resource_policy.clone().expect("a resource policy");
    resolve_checked_performance_with_resources(
        PerformanceRequest {
            score: &score,
            performance_seed: Some(2718),
            composition_seed: Some(2718),
            canvas: Some(canvas),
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
fn default_arcs_still_sway_in_horizontal_and_vertical_rows() {
    // The DDL default has a 6/25 chord and 3/50 sagitta.
    let default = inku_render::arc::arc_from_endpoints_and_sagitta(
        Point::new(0., 0.),
        Point::new(0.24, 0.),
        0.06,
    )
    .unwrap();
    let mut mark = arc(default.angle_end - default.angle_start);
    mark["radius"] = json!(default.radius);
    for recipe in [
        json!({"kind":"vertical_line","cell_height":0.25}),
        json!({"kind":"horizontal_line","cell_width":0.25}),
    ] {
        let row = members(vec![placed(0, 4, 0.5, 0.5, recipe, mark.clone())]);
        assert!(
            row[0]
                .iter()
                .any(|i| (i.radius.unwrap() - default.radius).abs() > 1e-6)
        );
        assert!(row[0].iter().any(|i| turn(i).abs() > 1.));
    }
}

#[test]
fn shallow_arc_threshold_uses_the_written_sweep_on_oblong_paper() {
    let limit = 4. * 2.0_f64.datan2(5.).to_degrees();
    for recipe in [
        json!({"kind":"vertical_line","cell_height":0.15}),
        json!({"kind":"horizontal_line","cell_width":0.15}),
    ] {
        for (angle, still) in [
            (limit, true),
            (-limit, true),
            (limit - 0.001, true),
            (limit + 0.5e-9, true),
            (limit + 2e-9, false),
            (limit + 0.001, false),
            (180., false),
            (300., false),
        ] {
            let plan = on_paper(
                vec![placed(0, 4, 0.5, 0.5, recipe.clone(), arc(angle))],
                json!([]),
                CanvasSize::new(800., 1200.),
            );
            assert_eq!(
                plan.score.instructions.iter().all(arc_still),
                still,
                "{angle}"
            );
        }
    }
}

fn arc(angle: f64) -> Value {
    json!({"primitive":"arc","radius":0.05,"angle_start":0.0,"angle_end":angle,"weight":"gouache","color":"black"})
}
fn arc_still(i: &Instruction) -> bool {
    (i.radius.unwrap() - 0.05).abs() < 1e-10 && turn(i) == 0.
}

#[test]
fn shallow_arcs_off_a_line_still_sway() {
    for recipe in [
        json!({"kind":"polyline","points":[[0.1,0.2],[0.5,0.5],[0.9,0.2]]}),
        json!({"kind":"scatter_uniform_with_centroid_translation"}),
    ] {
        let rows = members(vec![placed(0, 4, 0.5, 0.5, recipe, arc(60.))]);
        assert!(rows[0].iter().any(|a| !arc_still(a)));
    }
}

#[test]
fn only_shallow_arcs_hold_each_other_still() {
    let first = row(0, 4, 0.5, 0.5, 0.15, arc(60.));
    let paired = |part| members(vec![first.clone(), row(1, 4, 0.5, 0.5, 0.15, part)]);
    let arcs = paired(arc(80.));
    assert!(arcs.iter().flatten().all(arc_still));
    assert!(paired(arc(90.))[0].iter().any(|a| !arc_still(a)));
    let bars = paired(mark("square", 0.02, 0.10, "blue"));
    assert!(bars[0].iter().all(arc_still));
    let circles =
        paired(json!({"primitive":"circle","radius":0.08,"weight":"gouache","color":"blue"}));
    assert!(circles[0].iter().any(|a| !arc_still(a)));
    for (arc, circle) in circles[0].iter().zip(&circles[1]) {
        assert!((arc.radius.unwrap() / 0.05 - circle.radius.unwrap() / 0.08).abs() < 1e-9);
    }
}

fn frame(w: f64, h: f64) -> Value {
    placed(
        0,
        1,
        0.5,
        0.5,
        json!({"kind":"place"}),
        mark("square", w, h, "black"),
    )
}

#[test]
fn a_pane_row_fills_an_earlier_upright_frame_and_holds_its_highlights() {
    let panes = row(1, 2, 0.5, 0.5, 0.2, mark("square", 0.18, 0.16, "blue"));
    let mut border = frame(0.4, 0.3);
    border["filled"] = json!(false);
    let mut explicit = panes.clone();
    explicit["rotation"] = json!(0.);
    let shine = row(2, 2, 0.5, 0.5, 0.2, mark("ellipse", 0.04, 0.04, "white"));
    let held = members(vec![border, explicit, shine]);
    for (parts, size) in held[1..].iter().zip([0.18, 0.04]) {
        assert!(
            parts
                .iter()
                .all(|i| turn(i) == 0. && (width(i) - size).abs() < 1e-10)
        );
    }
    let mut tilted = frame(0.4, 0.3);
    tilted["rotation"] = json!(1.);
    for border in [
        tilted,
        frame(0.36, 0.3),
        frame(0.8, 0.3),
        frame(0.4, 0.33),
        row(0, 2, 0.5, 0.5, 0.01, mark("square", 0.4, 0.3, "black")),
    ] {
        assert!(sways(&members(vec![border, panes.clone()])[1]));
    }
    let mut tilted = panes.clone();
    tilted["rotation"] = json!(5.);
    assert!(
        members(vec![frame(0.4, 0.3), tilted])[1]
            .iter()
            .any(|i| (width(i) - 0.18).abs() > 1e-6)
    );
    assert!(sways(
        &members(vec![
            row(0, 2, 0.5, 0.5, 0.2, mark("square", 0.18, 0.16, "blue")),
            placed(
                1,
                1,
                0.5,
                0.5,
                json!({"kind":"place"}),
                mark("square", 0.4, 0.3, "black")
            )
        ])[0]
    ));
}

#[test]
fn one_grid_cell_can_frame_panes_but_a_diagonal_is_not_a_pane_row() {
    let border = placed(
        0,
        1,
        0.3,
        0.35,
        json!({"kind":"grid","columns":1,"rows":1,"filled_count":1,"cell_width":0.4,"cell_height":0.3,"centroid":[0.2,0.15],"translate_to_numeric_anchor":false}),
        mark("square", 0.4, 0.3, "black"),
    );
    let pane = mark("square", 0.18, 0.16, "blue");
    let rows = members(vec![border, row(1, 2, 0.5, 0.5, 0.2, pane.clone())]);
    assert!(
        rows[1]
            .iter()
            .all(|m| turn(m) == 0. && (width(m) - 0.18).abs() < 1e-10)
    );
    let diagonal = placed(
        1,
        2,
        0.5,
        0.5,
        json!({"kind":"diagonal_line","step":[0.2,0.05]}),
        pane,
    );
    assert!(sways(&members(vec![frame(0.4, 0.3), diagonal])[1]));
}

#[test]
fn vertical_panes_allow_two_percent_of_the_frames_short_side() {
    for (height, held) in [(0.368, true), (0.3679, false)] {
        let panes = placed(
            1,
            2,
            0.5,
            0.5,
            json!({"kind":"vertical_line","cell_height":0.2}),
            mark("square", 0.15, 0.18, "blue"),
        );
        let rows = members(vec![frame(0.3, height), panes]);
        assert_eq!(rows[1].iter().all(|i| turn(i) == 0.), held);
    }
}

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
    assert!(
        blades[0]
            .iter()
            .all(|b| turn(b) == 0. && (width(b) - 0.04).abs() < 1e-10)
    );
    for recipe in [
        json!({"kind":"scatter_uniform_with_centroid_translation"}),
        json!({"kind":"place"}),
        json!({"kind":"polyline","points":[[0.1,0.2],[0.5,0.5],[0.9,0.2]]}),
        json!({"kind":"grid","columns":3,"rows":2,"filled_count":6,"cell_width":0.2,"cell_height":0.25,"centroid":[0.3,0.25],"translate_to_numeric_anchor":false}),
    ] {
        let bars = members(vec![placed(
            0,
            6,
            0.5,
            0.5,
            recipe.clone(),
            mark("square", 0.04, 0.4, "black"),
        )]);
        if recipe["kind"] == "grid" {
            assert!(bars[0].iter().all(|b| width(b) == 0.04 && turn(b) == 0.));
        } else {
            assert!(sways(&bars[0]));
        }
    }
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

#[test]
fn reversing_a_row_or_counting_from_the_fading_end_keeps_it_straight() {
    for step in [
        [-0.15, 0.],
        [0., -0.15],
        [0.15, 0.],
        [0., 0.15],
        [-0.12, 0.08],
    ] {
        let recipe = json!({"kind":"diagonal_line","step":step});
        for fade in ["none", "directional"] {
            let row = |shape| {
                let mut line = placed(0, 5, 0.5, 0.5, recipe.clone(), shape);
                line["arrangement"]["fade"] = json!(fade);
                members(vec![line]).remove(0)
            };
            let bars = row(mark("square", 0.02, 0.16, "black"));
            assert_eq!(bars.len(), 5);
            assert!(
                bars.iter()
                    .all(|b| turn(b) == 0. && (width(b) - 0.02).abs() < 1e-10)
            );
            assert!(row(arc(60.)).iter().all(arc_still));
            assert!(sways(&row(mark("square", 0.1, 0.1, "blue"))));
        }
    }
}

#[test]
fn coincident_colors_counted_from_opposite_ends_still_show_the_lower_color() {
    for (forward, step) in [
        (
            json!({"kind":"horizontal_line","cell_width":0.15}),
            [-0.15, 0.],
        ),
        (
            json!({"kind":"vertical_line","cell_height":0.15}),
            [0., -0.15],
        ),
        (
            json!({"kind":"diagonal_line","step":[0.12,-0.08]}),
            [-0.12, 0.08],
        ),
    ] {
        let rows = members(vec![
            placed(0, 5, 0.5, 0.5, forward, mark("ellipse", 0.12, 0.1, "red")),
            placed(
                1,
                5,
                0.5,
                0.5,
                json!({"kind":"diagonal_line","step":step}),
                mark("ellipse", 0.12, 0.1, "blue"),
            ),
        ]);
        let mut visible = false;
        for (lower, upper) in rows[0].iter().zip(rows[1].iter().rev()) {
            assert!(close(instruction_anchor(lower), instruction_anchor(upper)));
            visible |= width(lower) > width(upper) + 1e-6;
        }
        assert!(visible);
    }
}

#[test]
fn diagonal_highlights_and_outlines_follow_the_body_on_any_paper() {
    for (w, h) in [(1000., 1000.), (2000., 1000.), (1000., 2000.)] {
        let line = |i, x, y, m| {
            placed(
                i,
                5,
                x,
                y,
                json!({"kind":"diagonal_line","step":[0.12,-0.09]}),
                m,
            )
        };
        let mut outline = mark("ellipse", 0.12, 0.12, "black");
        outline["filled"] = json!(false);
        // The highlight offset is perpendicular to the step in short-side units.
        let plan = on_paper(
            vec![
                line(0, 0.5, 0.5, mark("ellipse", 0.12, 0.12, "red")),
                line(
                    1,
                    0.5 + 18. / w,
                    0.5 + 24. / h,
                    mark("ellipse", 0.03, 0.03, "white"),
                ),
                line(2, 0.5, 0.5, outline),
            ],
            json!([]),
            CanvasSize::new(w, h),
        );
        let mut rows = [vec![], vec![], vec![]];
        for (i, e) in plan.performed_instructions() {
            let mut m = i.clone();
            let a = instruction_anchor(i);
            m.center = Some(Point::new(a.x * w / 1000., a.y * h / 1000.));
            rows[e.original_instruction_index].push(m);
        }
        assert!(sways(&rows[0]));
        assert_one_body(&rows[0], &rows[1], Point::new(0.018, 0.024), 0.25);
        assert_one_body(&rows[0], &rows[2], Point::new(0., 0.), 1.);
    }
}
