//! R-3 (2026-12-19). An object template's body is drawn by `paint_object_body`, a second
//! copy of the main route (`render_attempt`). The same instruction must leave the same
//! trace in either: a body that is the whole canvas, drawn as the template of a square
//! box, against the same instructions placed outside.

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};
use serde_json::{Value, json};

fn svg(score: &Value, profile: SvgProfile) -> String {
    seeded_svg(score, profile, 2718)
}

fn seeded_svg(score: &Value, profile: SvgProfile, seed: i128) -> String {
    let score: Score = serde_json::from_value(score.clone()).expect("a Score");
    render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(seed),
            composition_seed: Some(2718),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .expect("the Score renders")
    .svg
}

/// The instructions drawn by hand in the Score: the same ones placed outside.
fn outside(before: &[Value], body: &[Value]) -> Value {
    let instructions: Vec<Value> = before.iter().chain(body).cloned().collect();
    json!({"version": "0.25.0", "instructions": instructions})
}

/// The box that takes the whole canvas, owned by the square after `before`, and the
/// instructions of `body` as its template.
fn inside(before: &[Value], body: &[Value]) -> Value {
    let mut instructions: Vec<Value> = before.to_vec();
    instructions.push(json!({
        "primitive": "square", "position": [0.0, 0.0], "size": [1.0, 1.0],
        "weight": "pen", "color": "blue"
    }));
    json!({
        "version": "0.25.0",
        "instructions": instructions,
        "object_templates": [{
            "instruction_index": before.len(),
            "aspect": [1, 1],
            "body": {"version": "0.25.0", "instructions": body}
        }]
    })
}

// A minimal reader of the SVG the core writes: elements, attributes, no text.

#[derive(PartialEq)]
struct Node {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

impl Node {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The `d` of every `path` at or below this element.
    fn path_data(&self) -> Vec<String> {
        let mut found = Vec::new();
        self.collect(&mut |node| {
            if node.name == "path"
                && let Some(d) = node.attribute("d")
            {
                found.push(d.to_owned());
            }
        });
        found
    }

    fn collect(&self, visit: &mut impl FnMut(&Node)) {
        visit(self);
        for child in &self.children {
            child.collect(visit);
        }
    }

    fn find_by_id(&self, id: &str) -> Option<&Node> {
        if self.attribute("id") == Some(id) {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find_by_id(id))
    }
}

fn parse(svg: &str) -> Node {
    let bytes = svg.as_bytes();
    let mut position = 0;
    let mut stack = vec![Node {
        name: String::new(),
        attributes: Vec::new(),
        children: Vec::new(),
    }];
    while position < bytes.len() {
        if bytes[position] != b'<' {
            position += 1;
            continue;
        }
        position += 1;
        if bytes[position] == b'/' {
            let node = stack.pop().expect("a balanced SVG");
            stack.last_mut().expect("a root").children.push(node);
            while bytes[position] != b'>' {
                position += 1;
            }
            position += 1;
            continue;
        }
        let name_start = position;
        while !matches!(bytes[position], b' ' | b'/' | b'>') {
            position += 1;
        }
        let name = svg[name_start..position].to_owned();
        let mut attributes = Vec::new();
        let mut closed = false;
        loop {
            while bytes[position] == b' ' {
                position += 1;
            }
            match bytes[position] {
                b'/' => {
                    closed = true;
                    position += 1;
                }
                b'>' => {
                    position += 1;
                    break;
                }
                _ => {
                    let key_start = position;
                    while bytes[position] != b'=' {
                        position += 1;
                    }
                    let key = svg[key_start..position].to_owned();
                    position += 2;
                    let value_start = position;
                    while bytes[position] != b'"' {
                        position += 1;
                    }
                    attributes.push((key, svg[value_start..position].to_owned()));
                    position += 1;
                }
            }
        }
        let node = Node {
            name,
            attributes,
            children: Vec::new(),
        };
        if closed {
            stack.last_mut().expect("a root").children.push(node);
        } else {
            stack.push(node);
        }
    }
    let mut root = stack.pop().expect("a root");
    assert!(stack.is_empty(), "a balanced SVG");
    root.children.remove(0)
}

fn count(svg: &str, needle: &str) -> usize {
    svg.matches(needle).count()
}

// The closed arc pair's ink spread.

fn closed_arc_pair(weight: &str) -> Vec<Value> {
    vec![
        json!({"primitive": "arc", "center": [0.5, 0.47], "radius": 0.0833,
               "angle_start": -143.13, "angle_end": -36.87, "color": "green",
               "weight": weight,
               "ink_spread": "bleed"}),
        json!({"primitive": "arc", "center": [0.5, 0.53], "radius": 0.0833,
               "angle_start": 143.13, "angle_end": 36.87, "color": "green",
               "weight": weight,
               "filled": true, "ink_spread": "bleed",
               "relation": {"type": "touching", "target_instruction_index": 0,
                            "position_authority": "named_movable",
                            "touching_constraints": {"dimensions_fixed": true,
                                                     "direction_fixed": false}}}),
    ]
}

/// A closed arc pair with ink spread has one spread, on its fill, in the body as outside:
/// the two arcs are not spread again.
#[test]
fn a_body_spreads_a_closed_arc_pair_once() {
    for weight in ["pen", "watercolor"] {
        for profile in [SvgProfile::Display, SvgProfile::Editable, SvgProfile::Live] {
            let pair = closed_arc_pair(weight);
            let placed = svg(&outside(&[], &pair), profile);
            let boxed = svg(&inside(&[], &pair), profile);
            assert!(
                placed.contains("closed-arc-pair-fill-v1"),
                "{weight} {profile:?}"
            );
            assert!(
                boxed.contains("closed-arc-pair-fill-v1"),
                "{weight} {profile:?}"
            );
            for needle in ["class=\"ink-spread-v1\"", "result=\"inkSpreadOuter\""] {
                assert_eq!(
                    count(&placed, needle),
                    1,
                    "{weight} {profile:?} outside {needle}"
                );
                assert_eq!(
                    count(&boxed, needle),
                    count(&placed, needle),
                    "{weight} {profile:?} body {needle}"
                );
            }
        }
    }
}

// The free line turns away from the marks drawn before it.

fn big_circle() -> Value {
    json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.3,
           "weight": "pen", "color": "blue"})
}

// The knife lays a gradient on each plane. Its first stop is the pigment
// before thinning. Read the midpoint in paper coordinates, including a half turn.
fn knife_planes(ground: &str, turned: bool, boxed: bool) -> Vec<(f64, String)> {
    let below = json!({"primitive":"square","position":[0.1,0.0],"size":[0.8,0.32],
        "weight":"pen","filled":true,"color":ground});
    let mut band = json!({"primitive":"square","position":[0.46,0.06],"size":[0.08,0.88],
        "weight":"painting_knife","filled":true,"color":"blue"});
    if turned {
        band["rotation"] = json!(180.);
    }
    let score = if boxed {
        inside(&[below], &[band])
    } else {
        outside(&[below], &[band])
    };
    // Match the seed of copy zero of instruction one when drawing it outside.
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(format!("2718:object-copy:{}", 1_i128 << 64));
    let copy_seed = i128::from(u64::from_be_bytes(digest[..8].try_into().unwrap()));
    let mut planes = Vec::new();
    parse(&seeded_svg(
        &score,
        SvgProfile::Display,
        if boxed { 2718 } else { copy_seed },
    ))
    .collect(&mut |node| {
        if node.name == "linearGradient"
            && node
                .attribute("id")
                .is_some_and(|id| id.starts_with("pk-thin"))
        {
            let y = |key| node.attribute(key).unwrap().parse::<f64>().unwrap();
            let mid = (y("y1") + y("y2")) * 0.5;
            let color = node.children[0].attribute("stop-color").unwrap().to_owned();
            planes.push((if turned { 1000. - mid } else { mid }, color));
        }
    });
    planes
}

fn check_knife_overlap(turned: bool) {
    let red = knife_planes("red", turned, false);
    let green = knife_planes("green", turned, false);
    assert_eq!(red.len(), green.len());
    let mut near = false;
    let mut far = false;
    for ((y, pigment), (other_y, other)) in red.into_iter().zip(green) {
        assert_eq!(y, other_y);
        if (60.0..320.0).contains(&y) && pigment != other {
            near = true;
        }
        // At 80 px wide, each plane is at most 32 * 0.8 * 1.25 * 3.6 px long.
        if (320. + 2. * 115.2..940.).contains(&y) {
            far = true;
            assert_eq!(pigment, other, "at y={y}");
        }
    }
    assert!(near && far);
}

#[test]
fn knife_planes_pick_up_only_nearby_paint() {
    check_knife_overlap(false);
}

#[test]
fn knife_planes_follow_the_overlap_after_a_half_turn() {
    check_knife_overlap(true);
}

#[test]
fn knife_planes_take_the_same_colors_inside_an_object() {
    let outside = knife_planes("red", false, false);
    assert!(!outside.is_empty());
    assert_eq!(outside, knife_planes("red", false, true));
}

#[test]
fn an_overlapping_face_cuts_only_the_following_edge_even_inside_an_object() {
    let circle = |x, angle| {
        json!({"primitive":"circle","center":[x,0.5],"radius":0.08,
        "weight":"gouache","filled":true,"color":"blue","rotation":angle})
    };
    let a = circle(0.45, 0.);
    let b = circle(0.55, 30.);
    let pair = [a.clone(), b.clone()];
    for score in [outside(&[], &pair), inside(&[], &pair)] {
        let picture = svg(&score, SvgProfile::Display);
        assert_eq!(picture.matches("id=\"edge-").count(), 1);
        let mask = picture
            .split_once("id=\"edge-")
            .unwrap()
            .1
            .split_once("</mask>")
            .unwrap()
            .0;
        assert!(mask.contains("fill=\"white\""));
        assert!(mask.contains("fill=\"black\""));
        // The earlier disk covers the left extremity (470), not the right (630).
        assert!(mask.contains("M 530 500 C"), "{mask}");
        assert!(mask.contains("rotate(-30 550 500)"), "{mask}");
        assert!(
            picture
                .split_once("mask=\"url(#edge-")
                .unwrap()
                .1
                .contains("contour-stroke-v1")
        );
        assert!(!svg(&score, SvgProfile::Compat).contains("<mask "));
    }
    let mut other = b.clone();
    other["color"] = json!("red");
    for score in [
        outside(&[], &[a.clone(), other]),
        outside(&[], &[a.clone(), far_line(), b.clone()]),
        outside(&[], &[a.clone(), circle(0.8, 0.)]),
        inside(&[a], &[b]),
    ] {
        assert!(!svg(&score, SvgProfile::Display).contains("id=\"edge-"));
    }
}

/// A mark a free line does not avoid (a line), far from the free line.
fn far_line() -> Value {
    json!({"primitive": "line", "from": [0.05, 0.05], "to": [0.2, 0.05],
           "weight": "pen", "color": "blue"})
}

fn free_line() -> Value {
    json!({"primitive": "free_line", "from": [0.05, 0.5], "to": [0.95, 0.5],
           "weight": "pen", "color": "red"})
}

/// The path data of the group of the free line outside, by its id (Editable).
fn outside_free_line(score: &Value, index: usize) -> Vec<String> {
    let root = parse(&svg(score, SvgProfile::Editable));
    let id = format!("instruction_{index:03}_free_line_red");
    root.find_by_id(&id)
        .expect("the free line's group")
        .path_data()
}

/// The path data of the body's `child`-th instruction group, in the box owned by the
/// square at `owner` (Editable).
fn body_instruction(score: &Value, owner: usize, child: usize) -> Vec<String> {
    let root = parse(&svg(score, SvgProfile::Editable));
    let id = format!("instruction_{owner:03}_square_blue");
    let group = root.find_by_id(&id).expect("the box's group");
    assert_eq!(group.children.len(), 1, "the body is the box's one child");
    group.children[0].children[child].path_data()
}

/// Outside, a free line turns away from a circle drawn before it: its path is not the
/// one it takes when the mark before it is a line, which it does not avoid.
#[test]
fn the_free_line_outside_avoids_a_circle_before_it() {
    let avoiding = outside_free_line(&outside(&[], &[big_circle(), free_line()]), 1);
    let free = outside_free_line(&outside(&[], &[far_line(), free_line()]), 1);
    assert!(!avoiding.is_empty());
    assert!(avoiding != free, "the path did not turn");
}

/// The same in a body: the free line avoids a mark of the body drawn before it.
#[test]
fn a_body_free_line_avoids_the_marks_of_its_body_before_it() {
    let avoiding = body_instruction(&inside(&[], &[big_circle(), free_line()]), 0, 1);
    let free = body_instruction(&inside(&[], &[far_line(), free_line()]), 0, 1);
    assert!(!avoiding.is_empty());
    assert!(avoiding != free, "the path did not turn");
}

/// A body free line avoids the marks outside drawn before the box.
#[test]
fn a_body_free_line_avoids_the_marks_outside_before_its_box() {
    let avoiding = body_instruction(&inside(&[big_circle()], &[free_line()]), 1, 0);
    let free = body_instruction(&inside(&[far_line()], &[free_line()]), 1, 0);
    assert!(!avoiding.is_empty());
    assert!(avoiding != free, "the path did not turn");
}

/// A free line outside, after the box, avoids the marks of the body (they are drawn).
#[test]
fn a_free_line_after_a_box_avoids_the_marks_of_its_body() {
    let after = [free_line()];
    let avoiding = outside_free_line(&inside_then(&[big_circle()], &after), 1);
    let free = outside_free_line(&inside_then(&[far_line()], &after), 1);
    assert!(!avoiding.is_empty());
    assert!(avoiding != free, "the path did not turn");
}

/// The box at index 0 holding `body`, and `after` outside following it.
fn inside_then(body: &[Value], after: &[Value]) -> Value {
    let mut score = inside(&[], body);
    for instruction in after {
        score["instructions"]
            .as_array_mut()
            .expect("instructions")
            .push(instruction.clone());
    }
    score
}

fn disk(weight: &str, color: &str, x: f64) -> Value {
    json!({"primitive":"circle","center":[x,0.5],"radius":0.14,"filled":true,"weight":weight,"color":color})
}

#[test]
fn a_wash_in_an_object_follows_the_lower_hand() {
    let mut base = disk("gouache", "red", 0.5);
    let top = disk("watercolor", "blue", 0.5);
    let clip = |lower: Value| {
        let svg = svg(&inside(&[], &[lower, top.clone()]), SvgProfile::Display);
        svg.split_once("wc-clip")
            .unwrap()
            .1
            .split_once(" d=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap()
            .to_owned()
    };
    let plain = clip(base.clone());
    base["variation"] = json!({"amplitude":"fine","frequency":"medium","quality":"perlin","dimensions":["position_x","position_y"]});
    assert_ne!(plain, clip(base));
}

#[test]
fn unmixed_media_ignore_the_underpainting() {
    for weight in [
        "oil_pastel",
        "gouache",
        "pencil",
        "pen",
        "chalk",
        "etching",
        "brush_thick",
        "brush_thin",
    ] {
        let blue = disk(weight, "blue", 0.5);
        let draw = |before: &[Value]| {
            svg(
                &outside(before, std::slice::from_ref(&blue)),
                SvgProfile::Editable,
            )
        };
        let alone = draw(&[]);
        let over = draw(&[disk(weight, "red", 0.4)]);
        // Only the instruction index in the group IDs and paint references changes.
        let alone = parse(&alone);
        let over = parse(
            &over
                .replace("instruction_001_circle_blue", "instruction_000_circle_blue")
                .replace("mark_001_", "mark_000_")
                .replace("tool-fill-1-", "tool-fill-0-")
                .replace("-f1-0-", "-f0-0-"),
        );
        let id = "instruction_000_circle_blue";
        assert!(
            alone.find_by_id(id).unwrap() == over.find_by_id(id).unwrap(),
            "{weight}"
        );
    }
}

#[test]
fn far_or_later_paint_cannot_tint_a_mark() {
    for weight in ["watercolor", "painting_knife", "oil_paint"] {
        let blue = disk(weight, "blue", 0.5);
        let draw = |marks: &[Value]| parse(&svg(&outside(&[], marks), SvgProfile::Editable));
        let alone = draw(std::slice::from_ref(&blue));
        let later = draw(&[blue.clone(), disk("pen", "red", 0.5)]);
        let id = "instruction_000_circle_blue";
        assert!(
            alone.find_by_id(id).unwrap() == later.find_by_id(id).unwrap(),
            "{weight}"
        );
        let over = |color| draw(&[disk("watercolor", color, 0.15), blue.clone()]);
        let id = "instruction_001_circle_blue";
        assert!(
            over("red").find_by_id(id).unwrap() == over("green").find_by_id(id).unwrap(),
            "{weight}"
        );
    }
}

fn blooms(svg: &str) -> Vec<&str> {
    svg.split("<ellipse ")
        .skip(1)
        .map(|s| {
            s.split_once("fill=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
        })
        .collect()
}

#[test]
fn a_neighbour_reaches_the_rim_but_only_an_underpainting_reaches_the_blooms() {
    let paint = |x| {
        svg(
            &outside(
                &[],
                &[disk("pen", "red", x), disk("watercolor", "blue", 0.5)],
            ),
            SvgProfile::Editable,
        )
    };
    let far = paint(0.15);
    let near = paint(0.21); // 1% of the paper between the two circles.
    let over = paint(0.45);
    let rim = |s: &str| s.contains("stroke=\"#87385f\"");
    assert!(!rim(&far) && rim(&near) && rim(&over));
    assert_eq!(blooms(&near), blooms(&far));
    assert_eq!(blooms(&over), ["#a2342a"; 3]);
    let alone = svg(
        &outside(&[], &[disk("watercolor", "blue", 0.5)]),
        SvgProfile::Editable,
    );
    let tones = blooms(&alone);
    assert_eq!(tones.len(), 3);
    assert!(tones.iter().all(|c| matches!(*c, "#121a6b" | "#4a61b8")));
}

#[test]
fn an_object_shares_paint_with_its_surroundings_in_both_directions() {
    let below = disk("pen", "red", 0.45);
    let wash = disk("watercolor", "blue", 0.5);
    for score in [
        inside(&[], &[below.clone(), wash.clone()]),
        inside(std::slice::from_ref(&below), std::slice::from_ref(&wash)),
        inside_then(&[below], &[wash]),
    ] {
        assert_eq!(blooms(&svg(&score, SvgProfile::Display)), ["#a2342a"; 3]);
    }
}

/// A drafting pen's round is curved only where a transform draws it as a polygon.
#[test]
fn a_drafting_pens_circle_in_a_box_curves_its_face_and_edge() {
    let circle = json!({"primitive":"circle","center":[0.5,0.5],"radius":0.3,
        "weight":"technical_pen","color":"blue","filled":true,"surface":{"texture":"sweep"}});
    let mut boxed = inside(&[], std::slice::from_ref(&circle));
    boxed["version"] = json!("0.27.0");
    boxed["object_templates"][0]["body"]["version"] = json!("0.27.0");
    boxed["instructions"][0]["size"] = json!([0.8, 0.8]);
    // The surface's face, then the edge.
    let paths = parse(&svg(&boxed, SvgProfile::Display)).path_data();
    assert_eq!(paths.len(), 2);
    for d in &paths {
        assert!(d.contains(" C ") && !d.contains(" L "), "{d}");
    }
    // Without a transform the edge stays a circle and the face its polygon.
    let plain = svg(
        &json!({"version":"0.27.0","instructions":[circle]}),
        SvgProfile::Display,
    );
    assert!(plain.contains("<circle "));
    assert!(!plain.contains(" C "));
}
