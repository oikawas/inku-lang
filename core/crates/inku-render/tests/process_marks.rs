//! The making processes of a mark in drawing (相の筆 P4a, Score 0.25.0): a
//! scraped mark (削り跡), a reserve (塗り残し) and a restated mark (重ね描き)
//! in the Display, Editable and Live exports. Compat draws every mark as if it
//! named no process (P4b).

use std::collections::BTreeSet;

use inku_render::compat_clip::ClipLimits;
use inku_render::determinism::instruction_seed;
use inku_render::render::{
    CompatFillClipPolicy, render, render_instruction_prefix_with_resources, render_with_resources,
};
use inku_render::types::{
    CanvasSize, RenderOptions, RenderRequest, RenderWarning, Score, SvgProfile,
};
use inku_score::{HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand};
use serde_json::{Value, json};

const PROFILES: [SvgProfile; 3] = [SvgProfile::Display, SvgProfile::Editable, SvgProfile::Live];

fn request(score: &Value, profile: SvgProfile, seed: i128) -> RenderRequest {
    RenderRequest {
        score: serde_json::from_value(score.clone()).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(seed),
            composition_seed: Some(seed),
            wild: false,
            error_policy: Default::default(),
        },
    }
}

fn svg_with(score: &Value, profile: SvgProfile, seed: i128) -> String {
    render(request(score, profile, seed)).unwrap().svg
}

fn svg(score: &Value, profile: SvgProfile) -> String {
    svg_with(score, profile, 7)
}

fn warnings(score: &Value, profile: SvgProfile) -> Vec<RenderWarning> {
    render(request(score, profile, 7))
        .unwrap()
        .metadata
        .render_warnings
}

fn hard_policy() -> HardResourcePolicy {
    let maximum = ResourceDemand {
        logical_objects: 4096,
        primitive_marks: 400,
        object_templates: 64,
        maximum_per_template_primitive_marks: 240,
        maximum_resolved_count: 2000,
        template_nodes: 128,
        anchor_instances: 4096,
        transform_instances: 4096,
        placement_instances: 64,
        fill_instances: 64,
    };
    HardResourcePolicy {
        identity: "process-marks-test.v1".into(),
        budget: ResourceBudget { maximum },
    }
}

fn clip() -> CompatFillClipPolicy {
    CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: ClipLimits {
            max_nodes: 50_000,
            max_path_elements: 200_000,
            max_flattened_points: 200_000,
            max_work: 10_000_000,
            max_output_vertices: 200_000,
        },
    }
}

fn score(instructions: Vec<Value>) -> Value {
    json!({"version": "0.25.0", "instructions": instructions})
}

fn with(mut instruction: Value, process: &str) -> Value {
    instruction["process"] = json!(process);
    instruction
}

fn square() -> Value {
    json!({"primitive": "square", "position": [0.05, 0.05], "size": [0.3, 0.3],
           "filled": true, "color": "red", "weight": "gouache"})
}

fn circle() -> Value {
    json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.1,
           "filled": true, "color": "blue", "weight": "gouache"})
}

fn plain_pair() -> Vec<Value> {
    vec![square(), circle()]
}

/// A reserve far from every mark.
fn far_reserve() -> Value {
    with(
        json!({"primitive": "ellipse", "center": [0.92, 0.92], "size": [0.08, 0.08]}),
        "reserved",
    )
}

/// A reserve inside the circle.
fn near_reserve() -> Value {
    with(
        json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.1, 0.06]}),
        "reserved",
    )
}

/// Equal texts, or the place where they part.
fn assert_same(left: &str, right: &str, message: &str) {
    if left == right {
        return;
    }
    let at = left
        .bytes()
        .zip(right.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(left.len().min(right.len()));
    let window = |text: &str| text[at.saturating_sub(120)..(at + 160).min(text.len())].to_owned();
    panic!(
        "{message}: parts at {at}\n left: {}\nright: {}",
        window(left),
        window(right)
    );
}

fn ids(svg: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = svg;
    while let Some(at) = rest.find(" id=\"") {
        rest = &rest[at + 5..];
        let end = rest.find('"').unwrap();
        found.push(rest[..end].to_owned());
    }
    found
}

fn no_duplicate_ids(svg: &str) {
    let all = ids(svg);
    let unique = all.iter().collect::<BTreeSet<_>>();
    assert_eq!(all.len(), unique.len(), "a duplicate id in {all:?}");
}

/// The text of the first element that begins with `open`, to its end tag.
fn element<'a>(svg: &'a str, open: &str) -> &'a str {
    let start = svg.find(open).unwrap_or_else(|| panic!("{open} drawn"));
    let name_end = start
        + 1
        + svg[start + 1..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap();
    let name = &svg[start + 1..name_end];
    let (open_tag, close) = (format!("<{name}"), format!("</{name}>"));
    let tag_end = start + svg[start..].find('>').unwrap();
    if svg[..tag_end].ends_with('/') {
        return &svg[start..=tag_end];
    }
    let mut depth = 1;
    let mut cursor = tag_end + 1;
    loop {
        let next_open = svg[cursor..].find(&open_tag).map(|o| cursor + o);
        let next_close = cursor + svg[cursor..].find(&close).expect("end tag");
        match next_open {
            Some(position) if position < next_close => {
                let end = position + svg[position..].find('>').unwrap();
                if !svg[..end].ends_with('/') {
                    depth += 1;
                }
                cursor = end + 1;
            }
            _ => {
                depth -= 1;
                cursor = next_close + close.len();
                if depth == 0 {
                    return &svg[start..cursor];
                }
            }
        }
    }
}

#[test]
fn the_seeds_of_marks_without_a_process_are_what_they_were() {
    let plain: Score = serde_json::from_value(score(plain_pair())).unwrap();
    let mut marked = plain_pair();
    marked.push(near_reserve());
    marked.push(with(
        json!({"primitive": "circle", "center": [0.2, 0.7], "radius": 0.05}),
        "restated",
    ));
    let marked: Score = serde_json::from_value(score(marked)).unwrap();
    for (index, instruction) in plain.instructions.iter().enumerate() {
        assert_eq!(
            instruction_seed(instruction, Some(7)),
            instruction_seed(&marked.instructions[index], Some(7))
        );
    }
    // A word does not move the seed of its own mark, so its form is the form it
    // had without the word.
    for index in [2, 3] {
        let mut bare = marked.instructions[index].clone();
        bare.process = None;
        assert_eq!(
            instruction_seed(&marked.instructions[index], Some(7)),
            instruction_seed(&bare, Some(7))
        );
    }
}

#[test]
fn a_reserve_that_meets_no_mark_leaves_every_export_as_it_was() {
    let plain = score(plain_pair());
    let mut far = plain_pair();
    far.push(far_reserve());
    let far = score(far);
    for profile in PROFILES {
        assert_eq!(svg(&plain, profile), svg(&far, profile), "{profile:?}");
    }
}

#[test]
fn compat_draws_a_mark_with_a_word_as_it_is_drawn_without() {
    let mut words = plain_pair();
    words.push(near_reserve());
    words.push(with(
        json!({"primitive": "circle", "center": [0.2, 0.7], "radius": 0.05}),
        "restated",
    ));
    words.push(with(
        json!({"primitive": "square", "position": [0.6, 0.6], "size": [0.2, 0.2], "filled": true}),
        "scraped",
    ));
    let words = score(words);
    let mut bare = words.clone();
    for instruction in bare["instructions"].as_array_mut().unwrap() {
        instruction.as_object_mut().unwrap().remove("process");
    }
    let compat = render(request(&words, SvgProfile::Compat, 7)).unwrap();
    let plain = render(request(&bare, SvgProfile::Compat, 7)).unwrap();
    assert_eq!(compat.svg, plain.svg);
    assert!(!compat.svg.contains("mask"));
    assert_eq!(
        compat.metadata.render_warnings,
        plain.metadata.render_warnings
    );
}

#[test]
fn a_reserve_is_one_mask_on_the_groups_it_meets_and_draws_no_mark_of_its_own() {
    let mut meeting = plain_pair();
    meeting.push(near_reserve());
    let meeting = score(meeting);
    let plain = score(plain_pair());
    for profile in [SvgProfile::Editable, SvgProfile::Live] {
        let with_reserve = svg(&meeting, profile);
        let without = svg(&plain, profile);
        // One definition, one reference; the reserve has no group or mark.
        assert_eq!(
            with_reserve.matches("<mask id=\"process-reserve\"").count(),
            1
        );
        assert_eq!(
            with_reserve
                .matches("mask=\"url(#process-reserve)\"")
                .count(),
            1
        );
        assert!(with_reserve.contains("mask-type:alpha"));
        assert!(
            !ids(&with_reserve)
                .iter()
                .any(|id| id.contains("instruction_002"))
        );
        // The mask sits on the circle's group (the square it does not meet), and
        // nothing else differs: the same groups with the same ids, one level deep.
        let circle_group = element(&with_reserve, "<g id=\"instruction_001");
        assert!(circle_group.starts_with("<g id=\"instruction_001"));
        assert!(
            circle_group
                .split('>')
                .next()
                .unwrap()
                .contains("mask=\"url(#process-reserve)\"")
        );
        let square_group = element(&with_reserve, "<g id=\"instruction_000");
        assert!(!square_group.split('>').next().unwrap().contains("mask="));
        let stripped = with_reserve.replace(" mask=\"url(#process-reserve)\"", "");
        let definition = element(&stripped, "<mask id=\"process-reserve\"").to_owned();
        let stripped = stripped.replace(&definition, "");
        assert_eq!(
            stripped, without,
            "{profile:?}: the structure is the structure without"
        );
        assert_eq!(
            ids(&with_reserve).len(),
            ids(&without).len() + 1,
            "{profile:?}"
        );
        no_duplicate_ids(&with_reserve);
    }
}

#[test]
fn a_display_export_groups_only_the_marks_a_reserve_meets() {
    let mut meeting = plain_pair();
    meeting.push(near_reserve());
    let with_reserve = svg(&score(meeting), SvgProfile::Display);
    let without = svg(&score(plain_pair()), SvgProfile::Display);
    assert_eq!(
        with_reserve
            .matches("<g mask=\"url(#process-reserve)\"")
            .count(),
        1
    );
    let stripped = with_reserve.replace("<g mask=\"url(#process-reserve)\">", "<g>");
    assert_eq!(
        stripped.matches("<g>").count(),
        without.matches("<g>").count() + 1
    );
}

#[test]
fn reserves_that_overlap_make_one_mask_whose_pieces_do_not_overlap() {
    let mut instructions = plain_pair();
    for center in [[0.45, 0.5], [0.52, 0.5], [0.59, 0.5]] {
        instructions.push(with(
            json!({"primitive": "ellipse", "center": center, "size": [0.12, 0.06]}),
            "reserved",
        ));
    }
    let output = svg(&score(instructions), SvgProfile::Editable);
    assert_eq!(output.matches("<mask id=\"process-reserve\"").count(), 1);
    let mask = element(&output, "<mask id=\"process-reserve\"");
    // The union is trapezoids, melted from three overlapping outlines; the
    // evenodd path of the paper and pieces has no piece twice.
    let d = mask
        .split(" d=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let pieces = d
        .split(" Z")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>();
    assert!(pieces.len() > 2, "the paper and the melted pieces");
    let unique = pieces.iter().collect::<BTreeSet<_>>();
    assert_eq!(pieces.len(), unique.len());
    assert!(mask.contains("fill-rule=\"evenodd\""));
}

#[test]
fn a_frame_writes_no_definition_and_no_reference_of_a_reserve_it_does_not_show() {
    let mut instructions = plain_pair();
    instructions.push(near_reserve());
    let value = score(instructions);
    let hard = hard_policy();
    for profile in PROFILES {
        let frame = |limit: usize| {
            render_instruction_prefix_with_resources(
                request(&value, profile, 7),
                &hard,
                OperationalResourceBudget(hard.budget),
                clip(),
                limit,
            )
            .unwrap()
            .svg
        };
        for limit in [0, 1, 2] {
            let shown = frame(limit);
            assert!(
                !shown.contains("process-reserve"),
                "{profile:?} limit {limit}"
            );
        }
        let last = frame(3);
        assert!(last.contains("process-reserve"), "{profile:?}");
        // The last frame is the saved work.
        let saved = render_with_resources(
            request(&value, profile, 7),
            &hard,
            OperationalResourceBudget(hard.budget),
            clip(),
        )
        .unwrap()
        .svg;
        assert_eq!(last, saved, "{profile:?}");
    }
}

#[test]
fn a_reserve_that_meets_nothing_is_one_warning_and_a_reserve_that_covers_a_mark_is_another() {
    let mut instructions = plain_pair();
    instructions.push(far_reserve());
    assert_eq!(
        warnings(&score(instructions), SvgProfile::Editable),
        vec![RenderWarning::ProcessReserveUnused {
            instruction_index: 2
        }]
    );
    let mut covering = plain_pair();
    covering.push(with(
        json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.6, 0.6]}),
        "reserved",
    ));
    assert_eq!(
        warnings(&score(covering), SvgProfile::Editable),
        vec![RenderWarning::ProcessReserveCovers {
            instruction_index: 1
        }]
    );
    // The warning is the same in every export, and the work is drawn.
    let mut covering = plain_pair();
    covering.push(with(
        json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.6, 0.6]}),
        "reserved",
    ));
    for profile in PROFILES {
        assert_eq!(
            warnings(&score(covering.clone()), profile).len(),
            1,
            "{profile:?}"
        );
    }
}

#[test]
fn a_scraped_mark_gains_a_mask_and_no_mark() {
    for profile in PROFILES {
        let plain = score(vec![json!({"primitive": "square", "position": [0.2, 0.2],
            "size": [0.5, 0.4], "filled": true, "color": "red", "weight": "gouache"})]);
        let mut scraped = plain.clone();
        scraped["instructions"][0]["process"] = json!("scraped");
        let drawn = svg(&scraped, profile);
        let before = svg(&plain, profile);
        assert_eq!(
            drawn.matches("<mask id=\"process-scrape-0-0\"").count(),
            1,
            "{profile:?}"
        );
        assert!(drawn.contains("mask-type:alpha"));
        assert_eq!(drawn.matches("url(#process-scrape-0-0)").count(), 1);
        // Take away the mask, its definition and its reference, and the work is
        // the work without the word: nothing was added.
        let mask = element(&drawn, "<mask id=\"process-scrape-0-0\"").to_owned();
        let mut stripped = drawn.replace(&mask, "");
        stripped = stripped.replace(" mask=\"url(#process-scrape-0-0)\"", "");
        stripped = stripped.replace("<g mask=\"url(#process-scrape-0-0)\">", "<g>");
        if stripped != before {
            // A wrapper group stands where the mark carries a transform.
            assert_same(
                &strip_mark_id(&stripped)
                    .replace("<g>", "")
                    .replace("</g>", ""),
                &strip_mark_id(&before)
                    .replace("<g>", "")
                    .replace("</g>", ""),
                &format!("{profile:?}"),
            );
        }
        no_duplicate_ids(&drawn);
        // The mask paints white only (Skia's table reads an alpha mask as white).
        assert!(!mask.contains("fill=\"black\""));
        assert!(!mask.contains("<line"));
    }
}

#[test]
fn a_scraped_line_is_masked_through_a_group_not_on_the_line() {
    let line =
        json!({"primitive": "line", "from": [0.1, 0.5], "to": [0.9, 0.5], "process": "scraped"});
    for profile in PROFILES {
        let drawn = svg(&score(vec![line.clone()]), profile);
        assert!(drawn.contains("url(#process-scrape-0-0)"));
        for tag in drawn.split('<').filter(|tag| tag.starts_with("line")) {
            assert!(!tag.contains("mask="), "a mask on a <line>: {tag}");
        }
    }
}

#[test]
fn a_scraping_keeps_enough_of_its_mark_that_no_warning_is_raised() {
    // The knife's bands are at most a third of the short side wide, so no mark
    // is scraped to nothing: the floor (5% of the box kept as paint and
    // residue, `process::residue_is_small`) is a net under that cap, and its
    // warning is tested where it is decided, in the module's own tests.
    let shapes = [
        json!({"primitive": "square", "position": [0.3, 0.3], "size": [0.03, 0.03], "filled": true}),
        json!({"primitive": "square", "position": [0.1, 0.5], "size": [0.8, 0.01], "filled": true}),
        json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.005, "filled": true}),
        json!({"primitive": "line", "from": [0.05, 0.5], "to": [0.95, 0.5]}),
    ];
    for mut shape in shapes {
        shape["process"] = json!("scraped");
        let value = score(vec![shape]);
        for profile in PROFILES {
            let output = render(request(&value, profile, 7)).unwrap();
            assert!(output.metadata.render_warnings.is_empty(), "{profile:?}");
            assert!(output.svg.contains("process-scrape-0-0"));
        }
    }
}

#[test]
fn a_restated_mark_is_three_takes_with_ids_of_their_own_and_one_place() {
    for profile in PROFILES {
        let plain = score(vec![json!({"primitive": "cloudform", "center": [0.5, 0.5],
            "size": [0.4, 0.3], "filled": true, "color": "blue", "weight": "gouache"})]);
        let mut restated = plain.clone();
        restated["instructions"][0]["process"] = json!("restated");
        let drawn = svg(&restated, profile);
        no_duplicate_ids(&drawn);
        assert_eq!(drawn.matches("opacity=\"0.42\"").count(), 3, "{profile:?}");
        assert_eq!(
            drawn
                .matches("<g opacity=\"0.42\"><g transform=\"translate(")
                .count(),
            2,
            "{profile:?}"
        );
        assert!(ids(&drawn).iter().any(|id| id.ends_with("-t1")) || !profile_defines_ids(&drawn));
        // The first take is the mark without the word, so the form and the
        // place are the form and place it had.
        let before = svg(&plain, profile);
        let first = take_zero(&drawn);
        let first_plain = take_zero_of_plain(&before, profile);
        assert_eq!(first, first_plain, "{profile:?}");
        assert!(drawn.len() > before.len());
        // The same work drawn twice is the same.
        assert_eq!(drawn, svg(&restated, profile));
    }
}

fn profile_defines_ids(svg: &str) -> bool {
    ids(svg).len() > 1
}

/// The inside of the first `opacity="0.42"` layer of a restated mark.
fn take_zero(svg: &str) -> String {
    let layer = element(svg, "<g opacity=\"0.42\"");
    layer["<g opacity=\"0.42\">".len()..layer.len() - "</g>".len()].to_owned()
}

/// The mark itself: for Editable and Live, the text of the group's mark, with
/// the id the mark carries stripped for the comparison.
fn take_zero_of_plain(svg: &str, profile: SvgProfile) -> String {
    let mark = match profile {
        SvgProfile::Display => {
            // The mark is the content layer's child; the layer's own tag is `<g`.
            let layer = element(svg, "<g id=\"layer_10_content\"");
            let inner = &layer[layer.find('>').unwrap() + 1..layer.len() - "</g>".len()];
            return strip_mark_id(inner);
        }
        _ => element(svg, "<g id=\"instruction_000"),
    };
    strip_mark_id(&mark[mark.find('>').unwrap() + 1..mark.len() - "</g>".len()])
}

fn strip_mark_id(text: &str) -> String {
    let mut text = text.to_owned();
    while let Some(at) = text.find(" id=\"mark_") {
        let end = text[at + 5..].find('"').unwrap() + at + 5;
        text.replace_range(at..=end, "");
    }
    text
}

#[test]
fn an_arc_of_a_closed_pair_drops_its_word_and_the_pair_is_drawn_as_it_was() {
    let pair = |process: Option<&str>| {
        let mut second = json!({"primitive": "arc", "center": [0.5, 0.53], "radius": 0.0833,
            "angle_start": 143.13, "angle_end": 36.87, "color": "green", "filled": true,
            "relation": {"type": "touching", "target_instruction_index": 0,
                "position_authority": "named_movable",
                "touching_constraints": {"dimensions_fixed": true, "direction_fixed": false}}});
        if let Some(process) = process {
            second["process"] = json!(process);
        }
        score(vec![
            json!({"primitive": "arc", "center": [0.5, 0.47], "radius": 0.0833,
                "angle_start": -143.13, "angle_end": -36.87, "color": "green"}),
            second,
        ])
    };
    for word in ["scraped", "reserved", "restated"] {
        for profile in PROFILES {
            assert_eq!(
                svg(&pair(Some(word)), profile),
                svg(&pair(None), profile),
                "{word} {profile:?}"
            );
        }
        assert_eq!(
            warnings(&pair(Some(word)), SvgProfile::Editable),
            vec![RenderWarning::ProcessDroppedOnArcPair {
                instruction_index: 1
            }],
            "{word}"
        );
    }
}

#[test]
fn a_reserved_mark_leaves_the_scans_of_the_whole_work() {
    // The reserve's colour is not in the colours the media mix, and its weight
    // adds no texture filter: the work draws as if the reserve were not there.
    let mut instructions = plain_pair();
    instructions.push(with(
        json!({"primitive": "square", "position": [0.9, 0.9], "size": [0.05, 0.05],
               "color": "white", "weight": "drypoint"}),
        "reserved",
    ));
    let plain = score(plain_pair());
    for profile in PROFILES {
        assert_eq!(
            svg(&score(instructions.clone()), profile),
            svg(&plain, profile),
            "{profile:?}"
        );
    }
}

#[test]
fn a_reserve_leaves_the_ground_and_the_background_as_they_were() {
    let grounded = |reserve: bool| {
        let mut instructions = plain_pair();
        if reserve {
            instructions.push(near_reserve());
        }
        let mut value = score(instructions);
        value["canvas"] = json!({"aspect": "square", "ground": {"material": "canvas"}});
        value
    };
    for profile in [SvgProfile::Editable, SvgProfile::Live] {
        let with_reserve = svg(&grounded(true), profile);
        let without = svg(&grounded(false), profile);
        assert_eq!(
            element(&with_reserve, "<g id=\"layer_01_canvas_ground\""),
            element(&without, "<g id=\"layer_01_canvas_ground\""),
            "{profile:?}"
        );
        assert_eq!(
            element(&with_reserve, "<g id=\"layer_00_background\""),
            element(&without, "<g id=\"layer_00_background\""),
            "{profile:?}"
        );
        // The mask is on marks only, never on the ground's layer.
        let ground = element(&with_reserve, "<g id=\"layer_01_canvas_ground\"");
        assert!(!ground.contains("process-reserve"));
    }
}
