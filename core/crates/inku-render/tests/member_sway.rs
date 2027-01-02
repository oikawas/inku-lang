//! How the hand sways the members of a straight row (render engine 120):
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
    // A stated length is a field of Score 0.31.0.
    let version = if instructions
        .iter()
        .any(|mark| mark["arrangement"]["fixed_length"] == json!(true))
    {
        "0.31.0"
    } else {
        "0.27.0"
    };
    serde_json::from_value(json!({
        "version": version, "instructions": instructions, "mirror_relations": mirrors,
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
fn bamboo_joints_sway_with_their_shadows() {
    let layer = |index, y, width, color| {
        placed(
            index,
            5,
            0.5,
            y,
            json!({"kind":"vertical_line","cell_height":0.15}),
            mark("ellipse", width, 0.016, color),
        )
    };
    let rows = members(vec![
        layer(0, 0.5, 0.052, "black"),
        layer(1, 0.506, 0.048, "blue"),
    ]);
    assert!(sways(&rows[0]));
    for (joint, shadow) in rows[0].iter().zip(&rows[1]) {
        assert!((turn(joint) - turn(shadow)).abs() < 1e-9);
        assert!((width(joint) / 0.052 - width(shadow) / 0.048).abs() < 1e-9);
    }
}

fn singles(marks: Vec<Value>) -> Vec<Value> {
    marks
        .into_iter()
        .enumerate()
        .map(|(index, mark)| placed(index, 1, 0.5, 0.5, json!({"kind":"place"}), mark))
        .collect()
}

#[test]
fn only_consecutive_matching_marks_inherit_the_first_hand() {
    let line =
        json!({"primitive":"line","from":[0.2,0.5],"to":[0.8,0.5],"weight":"pen","color":"red"});
    let circle = json!({"primitive":"circle","radius":0.1,"weight":"pen","color":"blue"});
    let moon = json!({"primitive":"arc","arc_form":"crescent","filled":true,"size":[0.2,0.2],"weight":"pen","color":"blue"});
    let plan = perform(
        singles(vec![
            line.clone(),
            line.clone(),
            line.clone(),
            circle.clone(),
            circle,
            moon.clone(),
            moon,
            line,
        ]),
        json!([]),
    );
    let seeds = plan.instruction_seed_overrides();
    assert_eq!(seeds.len(), 8);
    assert!(seeds[0].is_some());
    assert_eq!(seeds[..3], [seeds[0]; 3]);
    assert_ne!(seeds[3], seeds[4]);
    assert_ne!(seeds[5], seeds[6]);
    assert_ne!(seeds[2], seeds[7]);
}

#[cfg(feature = "geometry-export")]
#[test]
fn nested_clouds_scale_together_and_two_color_dashes_align() {
    use inku_render::geometry_export::{GeometryShape, export_geometry};
    use inku_render::types::{RenderOptions, RenderRequest, SvgProfile};
    let mut marks = vec![
        mark("cloudform", 0.4, 0.32, "red"),
        mark("cloudform", 0.2, 0.16, "blue"),
    ];
    for mut shape in [
        arc(160.),
        json!({"primitive":"line","from":[0.2,0.5],"to":[0.8,0.5]}),
    ] {
        shape["weight"] = json!("pen");
        shape["style"] = json!("dashed");
        for color in ["red", "blue"] {
            shape["color"] = json!(color);
            marks.push(shape.clone());
        }
    }
    let req = RenderRequest {
        score: score(singles(marks), json!([])),
        options: RenderOptions {
            resolved_color_map: [
                ("red".into(), "#cc0000".into()),
                ("blue".into(), "#0000cc".into()),
            ]
            .into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000., 1000.),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(2718),
            composition_seed: Some(2718),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let policy = req.score.resource_policy.clone().unwrap();
    let scene = export_geometry(&req, &policy.hard_policy, policy.operational_budget, 10).unwrap();
    let marks = scene.marks;
    assert_eq!(marks.len(), 6);
    let [
        GeometryShape::Contour { points: a },
        GeometryShape::Contour { points: b },
    ] = [&marks[0].shape, &marks[1].shape]
    else {
        panic!("expected cloud contours")
    };
    // Geometry export samples three points per cloud control point.
    assert_eq!(a.len(), 49 * 3);
    assert_eq!(b.len(), a.len());
    for (p, q) in a.iter().zip(b) {
        for axis in 0..2 {
            assert!(((p[axis] - a[0][axis]) - 2. * (q[axis] - b[0][axis])).abs() < 1e-8);
        }
    }
    for pair in marks[2..].as_chunks::<2>().0 {
        assert_ne!(pair[0].color, pair[1].color);
        assert!(pair[0].dash_spans.len() > 1);
        assert_eq!(pair[0].dash_spans, pair[1].dash_spans);
    }
}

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

#[test]
fn a_pile_of_one_shape_sways_one_by_one_with_its_linings() {
    // Three rows of slices, each lying on the next, with a white lining each.
    let slice = |owner: usize, y: f64| {
        [
            row(owner, 3, 0.5, y, 0.16, mark("ellipse", 0.14, 0.138, "red")),
            row(
                owner + 1,
                3,
                0.5,
                y + 0.007,
                0.16,
                mark("ellipse", 0.12, 0.126, "white"),
            ),
        ]
    };
    let found = members([slice(0, 0.3), slice(2, 0.373), slice(4, 0.446)].concat());
    assert!(sways(&found[0]));
    for pair in found.chunks(2) {
        for (red, white) in pair[0].iter().zip(&pair[1]) {
            assert_eq!(turn(red), turn(white));
        }
    }
    for (index, first) in found[0].iter().enumerate() {
        let x = instruction_anchor(first).x;
        for row in [2, 4] {
            assert!((instruction_anchor(&found[row][index]).x - x).abs() < 0.001);
        }
    }
}

#[test]
fn a_roof_stays_on_its_wall() {
    let wall = || {
        row(
            0,
            5,
            0.5,
            0.5,
            0.18,
            mark("square", STATED_WIDTH, 0.05, "black"),
        )
    };
    let on_top = |primitive: &str, width: f64, y: f64| {
        row(1, 5, 0.5, y, 0.18, mark(primitive, width, 0.05, "black"))
    };
    let found = members(vec![wall(), on_top("triangle", STATED_WIDTH, 0.45)]);
    assert!(sways(&found[0]));
    assert_one_body(&found[0], &found[1], Point::new(0.0, -0.05), 1.0);

    // Narrower than half the wall, apart from it, or the same shape: no.
    for other in [
        on_top("triangle", 0.05, 0.45),
        on_top("triangle", STATED_WIDTH, 0.44),
        on_top("square", STATED_WIDTH, 0.45),
    ] {
        let y = other["at"]["region"][1].as_f64().unwrap();
        let found = members(vec![wall(), other]);
        for part in &found[1] {
            assert!((instruction_anchor(part).y - y).abs() < 1.0e-9);
        }
    }
}

/// Whether every part keeps its place about the first in all members: one body.
fn is_one_body(found: &[Vec<Instruction>], widths: &[f64], places: &[f64]) -> bool {
    (0..found[0].len()).all(|index| {
        let first = instruction_anchor(&found[0][index]);
        let scale = breadth(&found[0][index]) / widths[0];
        found.iter().zip(places).all(|(row, y)| {
            let part = instruction_anchor(&row[index]);
            let far = (part.x - first.x).dhypot(part.y - first.y);
            (far - scale * (y - places[0]).abs()).abs() < 1.0e-9
        })
    })
}

fn breadth(member: &Instruction) -> f64 {
    member
        .size
        .map_or_else(|| 2.0 * member.radius.expect("a circle"), |size| size.x)
}

fn column(parts: &[(&str, f64, f64, f64)]) -> bool {
    let rows = parts
        .iter()
        .enumerate()
        .map(|(owner, &(primitive, width, height, y))| {
            row(
                owner,
                5,
                0.5,
                y,
                0.18,
                mark(primitive, width, height, "black"),
            )
        })
        .collect();
    let widths: Vec<f64> = parts.iter().map(|part| part.1).collect();
    let places: Vec<f64> = parts.iter().map(|part| part.3).collect();
    is_one_body(&members(rows), &widths, &places)
}

#[test]
fn marks_on_longer_parts_do_not_take_a_doll_or_a_house_apart() {
    // The eyes and the button are one shape, on a head that lies on a body.
    assert!(column(&[
        ("ellipse", 0.1, 0.13, 0.5),
        ("ellipse", 0.085, 0.075, 0.427),
        ("square", 0.012, 0.012, 0.42),
        ("square", 0.012, 0.012, 0.52),
    ]));
    // Two floors of windows on one wall.
    assert!(column(&[
        ("square", 0.12, 0.16, 0.5),
        ("square", 0.03, 0.03, 0.46),
        ("square", 0.03, 0.03, 0.49),
        ("square", 0.03, 0.03, 0.52),
    ]));
    // A chimney is a square like the wall, but not the largest part of the roof.
    assert!(column(&[
        ("square", 0.12, 0.08, 0.5),
        ("triangle", 0.12, 0.06, 0.43),
        ("square", 0.015, 0.04, 0.42),
    ]));
}

#[test]
fn a_pile_comes_apart_when_its_sizes_differ_a_little_but_kasane_stays_whole() {
    let pile = |step: f64, apart: f64| -> Vec<(&str, f64, f64, f64)> {
        (0..5)
            .map(|tier| {
                let tier = f64::from(tier);
                (
                    "ellipse",
                    0.14 - step * tier,
                    0.138 - step * tier,
                    0.3 + apart * tier,
                )
            })
            .collect()
    };
    assert!(!column(&pile(0.0, 0.073)));
    assert!(!column(&pile(0.001, 0.073)));
    assert!(column(&pile(0.0, 0.015)));
    let mut backwards = pile(0.0, 0.015);
    backwards.reverse();
    assert!(column(&backwards));
}

#[test]
fn a_roof_of_exactly_half_the_wall_stays_on_every_house() {
    for y in [0.31, 0.45, 0.5, 0.63] {
        assert!(column(&[
            ("square", 0.1, 0.05, y),
            ("triangle", 0.05, 0.05, y - 0.05),
        ]));
        assert!(column(&[
            ("square", 0.1, 0.05, y),
            ("triangle", 0.1, 0.05, y - 0.052),
        ]));
    }
}

#[test]
fn writing_order_and_paper_shape_keep_the_same_parts_together() {
    // Each tuple gives a part and the tier it belongs to. Compare distances
    // in short sides so the paper's aspect ratio cannot hide a split.
    let house = [
        ("square", 0.12, 0.08, 0.5, 0),
        ("triangle", 0.12, 0.06, 0.43, 0),
        ("square", 0.015, 0.04, 0.42, 0),
    ];
    let doll = [
        ("ellipse", 0.1, 0.13, 0.5, 0),
        ("ellipse", 0.085, 0.075, 0.427, 0),
        ("square", 0.012, 0.012, 0.42, 0),
        ("square", 0.012, 0.012, 0.52, 0),
    ];
    let slices = [
        ("ellipse", 0.14, 0.138, 0.3, 0),
        ("ellipse", 0.12, 0.126, 0.307, 0),
        ("ellipse", 0.14, 0.138, 0.373, 1),
        ("ellipse", 0.12, 0.126, 0.380, 1),
        ("ellipse", 0.14, 0.138, 0.446, 2),
        ("ellipse", 0.12, 0.126, 0.453, 2),
    ];
    for parts in [&house[..], &doll[..], &slices[..]] {
        let mut order = (0..parts.len()).collect::<Vec<_>>();
        for pass in 0..3 {
            if pass == 1 {
                order.reverse();
            }
            if pass == 2 {
                order.sort_by_key(|i| i % 2);
            }
            for (w, h) in [(1., 1.), (2., 1.), (1., 2.)] {
                let rows = order
                    .iter()
                    .enumerate()
                    .map(|(owner, &i)| {
                        let (shape, width, height, y, _) = parts[i];
                        row(
                            owner,
                            3,
                            0.5,
                            0.5 + (y - 0.5) / h,
                            0.16,
                            mark(shape, width, height, "black"),
                        )
                    })
                    .collect();
                let plan = on_paper(rows, json!([]), CanvasSize::new(w * 1000., h * 1000.));
                let mut found = vec![vec![]; parts.len()];
                for (m, e) in plan.performed_instructions() {
                    let mut m = m.clone();
                    // Boxes use a corner, ellipses use a center. Both are
                    // canvas fractions, while their sizes are in short sides.
                    let short = |p: Point| Point::new(p.x * w, p.y * h);
                    m.center = m.center.map(short);
                    m.position = m.position.map(short);
                    found[order[e.original_instruction_index]].push(m);
                }
                for (i, part) in parts.iter().enumerate() {
                    assert_eq!(found[i].len(), 3);
                    for j in 0..i {
                        let together = is_one_body(
                            &[found[i].clone(), found[j].clone()],
                            &[part.1, parts[j].1],
                            &[part.3, parts[j].3],
                        );
                        assert_eq!(
                            together,
                            part.4 == parts[j].4,
                            "{parts:?} {order:?} {w}x{h}: {i}, {j}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn repeated_tiers_unequal_counts_and_strokes_stay_separate() {
    let wall = || row(0, 5, 0.5, 0.5, 0.18, mark("square", 0.12, 0.05, "black"));
    let rows = members(vec![
        wall(),
        row(1, 5, 0.5, 0.45, 0.18, mark("triangle", 0.12, 0.05, "black")),
        row(2, 5, 0.5, 0.4, 0.18, mark("square", 0.12, 0.05, "black")),
    ]);
    for (row, y) in rows.iter().zip([0.5, 0.45, 0.4]) {
        assert!(
            row.iter()
                .all(|m| (instruction_anchor(m).y - y).abs() < 1e-9)
        );
    }
    for other in [
        row(1, 3, 0.5, 0.45, 0.18, mark("triangle", 0.12, 0.05, "black")),
        row(1, 5, 0.5, 0.425, 0.18, arc(360.)),
        row(
            1,
            5,
            0.5,
            0.475,
            0.18,
            json!({"primitive":"line","from":[0.44,0.475],"to":[0.56,0.475],"weight":"gouache"}),
        ),
    ] {
        let rows = members(vec![wall(), other]);
        assert!(!rows[1].is_empty());
        assert!(
            rows[0]
                .iter()
                .all(|m| (instruction_anchor(m).y - 0.5).abs() < 1e-9)
        );
    }
}

#[test]
fn only_the_original_house_joins_at_the_roof() {
    let plan = perform(
        vec![
            row(0, 5, 0.5, 0.3, 0.18, mark("square", 0.12, 0.05, "black")),
            row(1, 5, 0.5, 0.25, 0.18, mark("triangle", 0.12, 0.05, "black")),
            row(2, 5, 0.5, 0.7, 0.18, mark("square", 0.12, 0.05, "black")),
            row(3, 5, 0.5, 0.75, 0.18, mark("triangle", 0.12, 0.05, "black")),
        ],
        Value::Array(
            (0..2)
                .map(|i| {
                    json!({
                        "target":{"kind":"instruction","instruction_index":i},
                        "follower":{"kind":"instruction","instruction_index":i+2},
                        "follower_facts":{"dimensions_fixed":false}
                    })
                })
                .collect(),
        ),
    );
    let mut rows = [vec![], vec![], vec![], vec![]];
    for (m, e) in plan.performed_instructions() {
        rows[e.original_instruction_index].push(m.clone());
    }
    assert!(rows.iter().all(|r| r.len() == 5));
    assert_one_body(&rows[0], &rows[1], Point::new(0., -0.05), 1.);
    for (row, y) in rows[2..].iter().zip([0.7, 0.75]) {
        assert!(
            row.iter()
                .all(|m| (instruction_anchor(m).y - y).abs() < 1e-9)
        );
    }
}

#[test]
fn vertical_fish_and_diagonal_houses_join_across_the_row() {
    let vertical = json!({"kind":"vertical_line","cell_height":0.18});
    let fish = members(vec![
        placed(
            0,
            5,
            0.5,
            0.5,
            vertical.clone(),
            mark("ellipse", 0.12, 0.08, "black"),
        ),
        placed(
            1,
            5,
            0.41,
            0.5,
            vertical,
            mark("triangle", 0.06, 0.08, "black"),
        ),
    ]);
    assert_one_body(&fish[0], &fish[1], Point::new(-0.09, 0.), 0.5);
    let (sin, cos) = 15_f64.to_radians().dsin_cos();
    let diagonal = json!({"kind":"diagonal_line","step":[0.18*cos,0.18*sin]});
    let houses = members(vec![
        placed(
            0,
            5,
            0.5,
            0.5,
            diagonal.clone(),
            mark("square", 0.12, 0.05, "black"),
        ),
        placed(
            1,
            5,
            0.5,
            0.45,
            diagonal,
            mark("triangle", 0.12, 0.05, "black"),
        ),
    ]);
    assert_one_body(&houses[0], &houses[1], Point::new(0., -0.05), 1.);
}

#[test]
fn rows_of_the_same_shape_apart_sway_by_their_own_hands() {
    let line = |index, y| row(index, 5, 0.5, y, 0.18, mark("ellipse", 0.1, 0.06, "black"));
    let found = members(vec![line(0, 0.3), line(1, 0.7)]);
    // The first row keeps the sizes and tilts it had (render engine 128).
    let first = [
        (0.07146727600285488, -18.435035352929273),
        (0.08492748818591411, -9.886349246112244),
        (0.1257886885806892, -1.2298018253012113),
        (0.08958919136658991, 13.140432456540978),
        (0.12048608584690049, 24.523652613517747),
    ];
    for (member, (size, tilt)) in found[0].iter().zip(first) {
        assert!((width(member) - size).abs() < 1.0e-12);
        assert!((turn(member) - tilt).abs() < 1.0e-9);
    }
    for (upper, lower) in found[0].iter().zip(&found[1]) {
        assert!((width(upper) - width(lower)).abs() > 1.0e-6);
    }
    // The second row is the first one's sizes and tilts in another order.
    let hands = |row: &[Instruction]| {
        let mut hands: Vec<_> = row.iter().map(|m| (width(m), turn(m))).collect();
        hands.sort_by(|a, b| a.0.total_cmp(&b.0));
        hands
    };
    for (upper, lower) in hands(&found[0]).iter().zip(hands(&found[1])) {
        assert!((upper.0 - lower.0).abs() < 1.0e-12);
        assert!((upper.1 - lower.1).abs() < 1.0e-9);
    }
}

#[test]
fn heads_keep_their_bodies_hand_and_touching_tiers_take_their_own() {
    let head = json!({
        "primitive": "circle", "radius": 0.03, "weight": "gouache", "color": "red", "filled": true
    });
    let found = members(vec![
        row(0, 5, 0.5, 0.3, 0.18, head),
        row(1, 5, 0.5, 0.5, 0.18, mark("square", 0.08, 0.08, "black")),
    ]);
    assert!(sways(&found[1]));
    for (head, body) in found[0].iter().zip(&found[1]) {
        assert!((head.radius.unwrap() / 0.03 - width(body) / 0.08).abs() < 1.0e-9);
    }
    // Alike shapes that only meet at their edges are rows of their own.
    let tier = |index, y| row(index, 5, 0.5, y, 0.18, mark("square", 0.06, 0.06, "black"));
    let tower = members(vec![tier(0, 0.4), tier(1, 0.46), tier(2, 0.52)]);
    for (lower, upper) in [(0, 1), (0, 2), (1, 2)] {
        assert!(
            tower[lower]
                .iter()
                .zip(&tower[upper])
                .any(|(a, b)| (width(a) - width(b)).abs() > 1.0e-6)
        );
    }
    // Two rows of houses that meet: each roof keeps its wall, not the other's.
    let house = |owner, y: f64| {
        [
            row(owner, 5, 0.5, y, 0.18, mark("square", 0.1, 0.06, "black")),
            row(
                owner + 1,
                5,
                0.5,
                y - 0.06,
                0.18,
                mark("triangle", 0.1, 0.06, "black"),
            ),
        ]
    };
    let found = members([house(0, 0.4), house(2, 0.52)].concat());
    for (wall, roof) in [(0, 1), (2, 3)] {
        for (wall, roof) in found[wall].iter().zip(&found[roof]) {
            assert!((width(wall) - width(roof)).abs() < 1.0e-12);
        }
    }
    assert!(
        found[0]
            .iter()
            .zip(&found[2])
            .any(|(a, b)| (width(a) - width(b)).abs() > 1.0e-6)
    );
}

fn line(color: &str, stated: bool, mut placed: Value) -> Value {
    placed["primitive"] = json!("line");
    placed["from"] = json!([0.4, 0.5]);
    placed["to"] = json!([0.63, 0.5]);
    placed["weight"] = json!("gouache");
    placed["color"] = json!(color);
    if stated {
        placed["arrangement"]["fixed_length"] = json!(true);
    }
    placed
}

fn lengths(lines: &[Instruction]) -> Vec<f64> {
    lines
        .iter()
        .map(|line| {
            let (from, to) = (line.from_.unwrap(), line.to.unwrap());
            (to.x - from.x).dhypot(to.y - from.y)
        })
        .collect()
}

fn as_stated(lines: &[Instruction]) -> bool {
    lengths(lines)
        .iter()
        .all(|length| (length - 0.23).abs() < 1e-9)
}

#[test]
fn lines_of_a_stated_length_keep_it() {
    let row_of = |stated| {
        line(
            "black",
            stated,
            placed(
                0,
                7,
                0.5,
                0.5,
                json!({"kind":"vertical_line","cell_height":0.09}),
                json!({}),
            ),
        )
    };
    assert!(as_stated(&members(vec![row_of(true)])[0]));
    assert!(!as_stated(&members(vec![row_of(false)])[0]));
}

#[test]
fn a_thing_keeps_its_size_when_its_lines_have_a_stated_length_and_still_tilts() {
    // A square and a line at each of five places.
    let thing = |stated| {
        let at = |index, mark: Value| {
            let recipe = json!({"kind":"horizontal_line","cell_width":0.17});
            placed(index, 5, 0.5, 0.5, recipe, mark)
        };
        members(vec![
            at(0, mark("square", 0.12, 0.1, "black")),
            line("white", stated, at(1, json!({}))),
        ])
    };
    let kept = thing(true);
    assert!(as_stated(&kept[1]));
    assert!(kept[0].iter().all(|m| (width(m) - 0.12).abs() < 1e-9));
    assert!(kept[0].iter().any(|m| turn(m).abs() > 1.0));
    let free = thing(false);
    assert!(sways(&free[0]) && !as_stated(&free[1]));
}
