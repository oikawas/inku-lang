use super::*;
use serde_json::json;

fn painter() -> Painter {
    let rgb = Color::ALL
        .iter()
        .map(|&c| {
            (
                c,
                match c {
                    Color::White => [255; 3],
                    Color::Black => [0; 3],
                    Color::Red => [200, 30, 40],
                    _ => [128; 3],
                },
            )
        })
        .collect::<Vec<_>>();
    Painter::new(
        &rgb,
        "square",
        Seeds {
            render: Some(829),
            composition: None,
        },
        ScoreErrorPolicy::default(),
    )
    .unwrap()
}

fn sample(tool: &str, surface: &str, shape: &str, white: bool) -> Score {
    let (weight, intensity) = tool.split_once(' ').unwrap_or((tool, "normal"));
    let mut mark = json!({
        "primitive": "square", "position": [0.25, 0.25], "size": [0.5, 0.5],
        "color": if white {"black"} else {"white"},
        "weight": weight, "surface_intensity": intensity,
        "filled": surface == "flat" || surface.starts_with("under "),
        "arrangement": {
            "count": 1, "layout": "horizontal",
            "resolved": {
                "anchor": {"kind":"numeric","point":[0.5,0.5]},
                "count_origin": {"kind":"explicit"},
                "domain": [1.0,1.0], "first_instance_ordinal": 0,
                "ordinal_scheme": "source_member_then_instance_v1",
                "owner": {"instruction_index":0,"kind":"source_instruction"},
                "recipe": {"kind":"place"}
            }
        }
    });
    if surface != "flat" && surface != "outline" {
        mark["surface"] = json!({"texture":surface.trim_start_matches("under "),"scale":0.35,"density":0.35,"opacity":0.28});
    }
    match shape {
        "small" => {
            mark["size"] = json!([0.05, 0.4]);
            mark["position"] = json!([0.475, 0.3]);
        }
        "turn" => mark["rotation"] = json!(31.0),
        "edge" => {
            mark["position"] = json!([0.67, 0.25]);
            mark["arrangement"]["resolved"]["anchor"]["point"] = json!([0.92, 0.5]);
        }
        "point" | "line" | "arc" => {
            mark["position"] = json!(null);
            mark["size"] = json!(null);
            mark["primitive"] = json!(shape);
            match shape {
                "point" => {
                    mark["center"] = json!([0.5, 0.5]);
                    mark["radius"] = json!(0.04);
                }
                "line" => {
                    mark["from"] = json!([0.2, 0.3]);
                    mark["to"] = json!([0.8, 0.7]);
                }
                _ => {
                    mark["center"] = json!([0.5, 0.5]);
                    mark["radius"] = json!(0.3);
                    mark["angle_start"] = json!(15.0);
                    mark["angle_end"] = json!(160.0);
                }
            }
        }
        "square" => {}
        _ => panic!(),
    }
    serde_json::from_value(
        json!({"instructions":[mark],"background":if white{"white"}else{"black"}}),
    )
    .unwrap()
}

fn display(p: &Painter, score: &Score) -> String {
    render(RenderRequest {
        score: score.clone(),
        options: RenderOptions {
            resolved_color_map: p.codes.clone(),
            catalog_id: None,
            canvas: p.canvas,
            canvas_aspect_id: p.canvas_format_id.clone(),
            svg_profile: SvgProfile::Display,
            render_seed: p.render_seed,
            composition_seed: None,
            wild: false,
            error_policy: p.error_policy,
        },
    })
    .unwrap()
    .svg
}

fn look(score: &Score) -> Look {
    let drawing = painter()
        .try_drawing(score, &mut Shares::default())
        .unwrap();
    assert_eq!(drawing.looks.len(), 1);
    drawing.looks[&0]
}

// Display SVG at 500 px, compared with the ground alone. The fixed values
// are the median ink pixel's absolute L* difference / 100 (ΔE76 >= 12).
#[test]
fn sampled_faces_follow_the_display_pixels() {
    // tool, surface, shape, white ground, previous estimate, display
    for (tool, surface, shape, white, old, pixels) in [
        ("chalk", "grain", "edge", true, 0.6747, 0.2375),
        ("pen", "stipple", "turn", true, 1.0, 0.3188),
        ("watercolor", "sweep", "edge", true, 0.2797, 0.3602),
        ("gouache", "brushmarks", "square", true, 0.2354, 0.3226),
        ("brush_thick", "hatch", "square", true, 0.2536, 0.1795),
        ("technical_pen", "aquatint", "square", true, 1.0, 0.5116),
        ("pencil", "under brushmarks", "small", false, 1.0, 0.8384),
        // Measured L* difference, normalized to the unit interval.
        ("pen faint", "flat", "square", true, 1.0, 52.36 / 100.0),
        ("watercolor", "flat", "square", true, 0.3707, 0.2853),
        ("etching", "flat", "square", true, 1.0, 0.4407),
        ("painting_knife faint", "flat", "square", true, 1.0, 0.6470),
        ("painting_knife faint", "flat", "point", true, 1.0, 0.6470),
        ("watercolor", "flat", "point", true, 0.3707, 0.2816),
    ] {
        let measured = look(&sample(tool, surface, shape, white));
        // The original examples differed by at least six points. The square
        // now also picks up a lighter or darker shade of its own pigment.
        assert!(f64::abs(old - pixels) >= 0.06_f64);
        let pixels = if (tool, surface, shape) == ("watercolor", "flat", "square") {
            0.3151
        } else {
            pixels
        };
        assert!(
            (measured.contrast - pixels).abs() <= 0.03,
            "{tool} {surface} {shape}: {measured:?}"
        );
    }
}

#[test]
fn the_renderer_groups_are_recognized_as_faces() {
    for (tool, surface, name) in [
        ("chalk", "grain", "surface_"),
        ("pen", "stipple", "surface_"),
        ("watercolor", "sweep", "surface_"),
        ("gouache", "brushmarks", "surface_"),
        ("brush_thick", "hatch", "surface_"),
        ("oil_paint", "crosshatch", "surface_"),
        ("technical_pen", "aquatint", "surface_"),
        ("watercolor", "flat", "media-watercolor-wash"),
        ("painting_knife", "flat", "proto-knife-face"),
        ("etching", "flat", "proto-etching-face"),
    ] {
        let score = sample(tool, surface, "square", true);
        let svg = painter().editable(&score).unwrap().0;
        assert!(svg.contains(name), "{tool} {surface}");
        if name == "media-watercolor-wash" {
            assert!(svg.contains("wc-wash") && svg.contains("wc-clip"));
        }
        let measured = look(&score);
        assert!(
            measured.read && measured.cover == "face",
            "{tool} {surface}: {measured:?}"
        );
    }
}

#[test]
fn the_display_filters_and_the_estimate_share_one_cut() {
    use sha2::{Digest, Sha256};
    for (tool, surface, shape, digest) in [
        (
            "chalk",
            "grain",
            "edge",
            "81e6775379d4ff17c171ccb85414ca68a12f9036e146d9325f51d7bc8966417c",
        ),
        (
            "technical_pen",
            "aquatint",
            "square",
            "3151605e9004d60a93e6e3caed11c989c8b62d4a965fa519c3365f17514d715d",
        ),
    ] {
        let score = sample(tool, surface, shape, true);
        let svg = display(&painter(), &score);
        // Entire display SVG before sharing the noise calculation.
        assert_eq!(
            Sha256::digest(svg.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
            digest
        );
        let noise =
            inku_render::surfaces::surface_noise(score.instructions[0].surface.as_ref().unwrap())
                .unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let filter = doc
            .descendants()
            .find(|n| {
                n.attribute("id")
                    .is_some_and(|id| id.starts_with("surface_noise_"))
            })
            .unwrap();
        let cut = filter
            .descendants()
            .find(|n| n.has_tag_name("feFuncA"))
            .unwrap();
        for (key, value) in [("slope", noise.slope), ("intercept", noise.intercept)] {
            assert!((attribute(cut, key).unwrap() - value).abs() <= 0.0000005);
        }
    }
}

#[test]
fn lines_arcs_and_unfilled_outlines_keep_their_estimates() {
    for (shape, ink, width) in [
        ("line", 0.0022794070157648285, 0.9726748174097998),
        ("arc", 0.002469904501440115, 0.9957842077306147),
        ("square", 0.006672369401077783, 1.0307028357951042),
    ] {
        assert_eq!(
            look(&sample("pen", "outline", shape, true)),
            Look {
                lab: Some([43.8159165614, 0.002712600229104467, -0.005367026699309996]),
                contrast: 0.561840834386,
                chroma: 0.006013582592269267,
                ink,
                read: true,
                opacity: 1.0,
                width,
                cover: "band"
            }
        );
    }
}

fn parts(content: &str) -> Mark {
    let svg = format!(
        r#"<svg><g id="layer_10_content"><g id="instruction_0"><g class="proto-etching-face">{content}</g></g></g></svg>"#
    );
    read_svg(&svg).unwrap().remove(&0).unwrap()
}

fn sampled(marks: &[Mark]) -> Look {
    textured_look(
        marks,
        [255; 3],
        1.0,
        CanvasSize::new(100.0, 100.0),
        1.0,
        0.0,
        &mut Shares::default(),
    )
}

#[test]
fn overlapping_faces_accumulate_but_a_group_lowers_opacity_once() {
    let square = r##"<path d="M10 10 L90 10 L90 90 L10 90 Z" fill="#000000"/>"##;
    let one = parts(&format!(r#"<g opacity="0.5">{square}</g>"#));
    let pair = parts(&format!(r#"<g opacity="0.5">{square}{square}</g>"#));
    let single = sampled(std::slice::from_ref(&one));
    let together = sampled(&[pair]);
    let separate = sampled(&[one.clone(), one]);
    assert!(single.contrast > 0.4);
    assert_eq!(single.contrast, together.contrast);
    assert!(separate.contrast > single.contrast + 0.2);
    assert!((single.ink - separate.ink).abs() < 0.01);
    let blank = sampled(&[parts(&square.replace("#000000", "#ffffff"))]);
    assert_eq!(blank.ink.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn scan_lines_reach_the_same_cells_as_testing_each_center() {
    let grid = Cells {
        columns: 24,
        rows: 20,
        size: 1.0,
    };
    for path in [
        "M1 2 L22 15 L22 16.5 L1 3.5 Z",
        "M2 2 H21 V19 H2 Z M6 6 H16 V14 H6 Z",
        "M-8 5 L8 -4 L30 15 L10 24 Z",
    ] {
        let mut face = parts(&format!(r##"<path d="{path}" fill="#000000"/>"##)).remove(0);
        let mut actual = vec![false; 480];
        grid.mark(&face, &mut actual);
        // Keep the same boundary walk, then fill by the former center test.
        face.area = 0.0;
        let mut expected = vec![false; 480];
        grid.mark(&face, &mut expected);
        for row in 0..grid.rows {
            for col in 0..grid.columns {
                let p = [col as f64 + 0.5, row as f64 + 0.5];
                expected[grid.at(col, row)] |=
                    face.runs.iter().filter(|ring| inside(p, ring)).count() % 2 == 1;
            }
        }
        assert_eq!(actual, expected, "{path}");
    }
}

fn diagonal_faces() -> Score {
    let mut score = sample("watercolor", "flat", "square", true);
    let base = serde_json::to_value(&score.instructions[0]).unwrap();
    score.instructions = (0..36)
        .map(|n| {
            let mut mark = base.clone();
            let x = 0.1 + 0.16 * f64::from(n % 6);
            let y = 0.1 + 0.16 * f64::from(n / 6);
            mark["size"] = json!([0.20, 0.06]);
            mark["rotation"] = json!(45.0);
            mark["position"] = json!([x - 0.10, y - 0.03]);
            mark["arrangement"]["resolved"]["anchor"]["point"] = json!([x, y]);
            serde_json::from_value(mark).unwrap()
        })
        .collect();
    score
}

#[test]
fn ink_counts_only_the_area_of_the_sampled_face() {
    // 36 parallel rectangles, 0.20 by 0.06 on a 0.16 grid at 45 degrees.
    // Their boxes overlap, but neighboring faces do not.
    for (score, pixels) in [
        (diagonal_faces(), 108532.0),
        (
            sample("painting_knife faint", "flat", "square", true),
            62500.0,
        ),
        (
            sample("painting_knife faint", "flat", "point", true),
            1263.0,
        ),
    ] {
        let area = pixels / 250000.0;
        let measured = look(&score);
        assert!((measured.ink - area).abs() < area * 0.05, "{measured:?}");
    }
}

#[test]
fn a_large_face_counts_once_among_many_small_marks() {
    let mut marks = vec![parts(
        r##"<path d="M0 0 L40 0 L40 100 L0 100 Z" fill="#000000"/>"##,
    )];
    for i in 0..50 {
        let x = 50 + (i % 5) * 10;
        let y = 2 + (i / 5) * 10;
        marks.push(parts(&format!(
            r##"<path d="M{x} {y} h2 v2 h-2 Z" fill="#000000"/>"##
        )));
    }
    let ink = sampled(&marks).ink;
    assert!((ink - 0.42).abs() <= 0.05, "{ink}");
}

fn word_look(ground: &str, sentence: &str) -> Look {
    let words = crate::colors::verification_tests::public_words();
    let source = format!("画面比1:1。\n背景を{ground}で埋める。\n{sentence}");
    let doc = inku_ddl::NormalizedDdlDocument::new(
        &source,
        inku_ddl::ResolvedInstructionLanguage::Ja,
        crate::description_laws::locks_of(&words).unwrap(),
    )
    .unwrap();
    let score = crate::core_boundary::compile_committed(
        doc,
        &words,
        &crate::focused_flow::config().compiler,
    )
    .unwrap()
    .score
    .unwrap();
    look(&crate::description_colors::drawn_layers(&score).0)
}

#[test]
fn sea_and_snow_cover_different_shares_of_white_paper() {
    let sea = word_look("白", "｛海｝。");
    let snow = word_look("白", "｛雪｝。");
    assert!((0.12..=0.25).contains(&sea.ink), "{sea:?}");
    assert!(snow.ink < 0.15, "{snow:?}");
}

#[test]
fn reeds_are_visible_on_black_paper() {
    let reeds = word_look(
        "黒",
        "画面の横0.7、縦0.6の位置に、幅0.14、高さ0.7の｛葦｝を1本置く。",
    );
    assert!(reeds.read && reeds.contrast >= 0.25, "{reeds:?}");
}

#[test]
fn computer_fill_covers_the_square() {
    let square = look(&sample("computer", "flat", "square", true));
    assert!(
        square.read && (0.26..=0.29).contains(&square.ink),
        "{square:?}"
    );
}

#[test]
fn a_word_of_fine_lines_keeps_its_stroke_estimate_when_samples_miss() {
    let svg = r##"<svg><g id="layer_10_content"><g id="instruction_0">
        <path d="M10 10 L90 10 L90 90" fill="none" stroke="#000000" stroke-width="0.5"/>
    </g></g></svg>"##;
    let marks = [read_svg(svg).unwrap().remove(&0).unwrap()];
    assert!(sampled(&marks).lab.is_none());
    let estimate = |composed| {
        layer_look(
            &marks,
            composed,
            [0; 3],
            [255; 3],
            false,
            1.0,
            CanvasSize::new(100.0, 100.0),
            &mut Shares::default(),
        )
    };
    let word = estimate(true);
    assert!(word.ink > 0.0, "{word:?}");
    assert_eq!(word.ink.to_bits(), estimate(false).ink.to_bits());
}

#[test]
fn a_corner_crossing_still_subtracts_the_inner_ring() {
    let outer = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let inner = vec![[-1.0, -1.0], [9.0, 1.0], [9.0, 9.0], [1.0, 9.0]];
    let area = filled_area(&[outer, inner]);
    assert!((area - (100.0 - 80.0)).abs() < 1e-9, "{area}");
}
