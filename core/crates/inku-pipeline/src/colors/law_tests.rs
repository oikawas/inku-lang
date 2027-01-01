//! The color laws painted on a written DDL and printed back into its sentences,
//! as a drawing from a description takes them.

use inku_ddl::ResolvedInstructionLanguage::{self, En, Ja};
use serde_json::{Value, json};

use super::{ColorsContext, ColorsInput, LawsHandoff, apply_colors};
use crate::description_colors::{
    DescribedPlan, apply_colors_with_definitions, drawn_layers, plan_of,
};

const JA_HEAD: &str = "画面比1:1。\n背景を白で埋める。\n";
const EN_HEAD: &str = "Aspect ratio 1:1.\nFill the background with white.\n";

fn compiled(source: &str, language: ResolvedInstructionLanguage) -> inku_score::Score {
    let config = crate::focused_flow::config();
    let document = inku_ddl::NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
    crate::core_boundary::compile_committed(document, &[], &config.compiler)
        .unwrap()
        .score
        .unwrap()
}

/// The colors' context of a written DDL, and its plan.
fn context(source: &str, language: ResolvedInstructionLanguage) -> (ColorsContext, DescribedPlan) {
    context_with_palette(source, language, &crate::laws::board_test_palette(false))
}

fn context_with_palette(
    source: &str,
    language: ResolvedInstructionLanguage,
    palette: &crate::core_boundary::ResolvedPaletteDto,
) -> (ColorsContext, DescribedPlan) {
    described_context(source, language, palette, "a quiet scene")
}

pub(super) fn described_context(
    source: &str,
    language: ResolvedInstructionLanguage,
    palette: &crate::core_boundary::ResolvedPaletteDto,
    description: &str,
) -> (ColorsContext, DescribedPlan) {
    let config = crate::focused_flow::config();
    let (score, drawn) = drawn_layers(&compiled(source, language));
    let plan = plan_of(source, language)
        .and_then(|plan| plan.drawn(&drawn))
        .unwrap();
    let context = ColorsContext::build_for_test(ColorsInput {
        score: &score,
        printed: &plan.printed,
        handoff: &LawsHandoff::default(),
        palette,
        canvas_format_id: config.compiler.host.canvas_format_id(),
        seeds: crate::appearance::Seeds::default(),
        error_policy: config.compiler.error_policy,
        description,
        plugins: &[],
        limits: crate::laws::ScoreLimits::of(&config.compiler),
    })
    .unwrap();
    (context.with_shared_lines(&plan.word_only()), plan)
}

/// The source the colors print for an answer, or the refusal's code.
fn answered(
    source: &str,
    language: ResolvedInstructionLanguage,
    answer: &Value,
) -> Result<String, String> {
    let (context, plan) = context(source, language);
    let chosen = apply_colors(answer, &context).map_err(|refusal| refusal.code.to_owned())?;
    let (after, _) = apply_colors_with_definitions(source, &plan, &chosen, language, &[]);
    assert!(
        chosen.compiled_as_chosen(&drawn_layers(&compiled(&after, language)).0),
        "{after}"
    );
    Ok(after)
}

/// The same for an answer of one law.
fn painted_source(
    source: &str,
    language: ResolvedInstructionLanguage,
    law: &str,
    value: &Value,
) -> Result<String, String> {
    let answer = json!({"main_law": law, "laws": {law: value}, "reason": ""});
    answered(source, language, &answer)
}

#[test]
fn a_painted_path_keeps_its_points_and_surface_through_color_and_aerial_perspective() {
    use crate::laws::{self, ComposedPlan, LawsContext, ScoreLimits};
    let text = format!(
        "{JA_HEAD}「月」（横0.1、縦0.1から横0.9、縦0.1から横0.9、縦0.5から横0.1、縦0.5から横0.1、縦0.1まで）に、青のガッシュの塗りの線を1本引く。\n画面の横0.5、縦0.8の位置に、直径0.2の緑の塗りの円を1個置く。"
    );
    let (ctx, plan) = context(&text, Ja);
    let first = &ctx.score.instructions[0];
    assert!(first.is_outline_face());
    assert!(ctx.c9_layers().contains_key(&0));
    assert!(ctx.now.looks[&0].read);
    assert!((super::kasane_area(first, ctx.units) - 0.32).abs() < 1e-8);
    let mut bare = first.clone();
    bare.filled = false;
    super::lay_flat(&mut bare);
    assert!(!bare.filled);
    let after = answered(&text, Ja, &c9_answer("red", "30-50", "keep")).unwrap();
    let painted = compiled(&after, Ja);
    assert_eq!(painted.instructions[0].path, first.path);
    assert!(painted.instructions[0].is_outline_face());
    let config = crate::focused_flow::config();
    let composed = ComposedPlan {
        plan: plan.printed.plan,
        ranges: plan.printed.ranges,
        joints: plan.printed.joints,
    };
    let laws = LawsContext::new(
        ctx.score.clone(),
        &composed,
        &laws::board_test_palette(false),
        "square",
        ScoreLimits::of(&config.compiler),
    )
    .unwrap();
    let aerial = json!({"main_law":"B15","laws":{"B15":{"layers":[0]}},"description_counts":[],"reason":"月"});
    let chosen = laws::apply_laws_without_count_rule(&aerial, &laws, &composed).unwrap();
    assert!(
        chosen.print.numeric[0]
            .as_ref()
            .is_none_or(|n| n.size.is_none())
    );
}

#[test]
fn reprinting_polygons_keeps_each_side_count() {
    for (ja, en, sides) in [
        ("五角形", "pentagon", 5),
        ("六角形", "hexagon", 6),
        ("七角形", "heptagon", 7),
        ("八角形", "octagon", 8),
    ] {
        for (language, source) in [
            (
                Ja,
                format!(
                    "{JA_HEAD}画面の横0.1、縦0.3から横0.9、縦0.3まで、半径0.05の青の塗りの{ja}を6個並べる。\n画面の横0.5、縦0.8の位置に、直径0.2の赤の塗りの円を1個置く。"
                ),
            ),
            (
                En,
                format!(
                    "{EN_HEAD}Line up 6 blue flat {en} radius 0.05 from horizontal 0.1, vertical 0.3 to horizontal 0.9, vertical 0.3.\nPlace one red flat circle diameter 0.2 at horizontal 0.5, vertical 0.8."
                ),
            ),
        ] {
            for (law, value) in [
                ("B14", json!({"layers":[0]})),
                ("C7", kasane("none", "small")),
                (
                    "D4",
                    json!({"color":"blue","layers":[{"layer":0,"handling":"dense"},{"layer":1,"handling":"faint"}]}),
                ),
                (
                    "B11",
                    json!({"targets":[{"layer":0,"colors":["black","red"]}]}),
                ),
            ] {
                let after = painted_source(&source, language, law, &value)
                    .unwrap_or_else(|e| panic!("{law} {e}: {source}"));
                let score = compiled(&after, language);
                assert_eq!(
                    score.instructions.len(),
                    if law == "C7" { 3 } else { 2 },
                    "{after}"
                );
                for mark in &score.instructions[..score.instructions.len() - 1] {
                    assert_eq!(mark.sides, Some(sides), "{law}: {after}");
                }
            }
        }
    }
}

#[test]
fn reprinting_a_fade_preserves_the_color_sequence() {
    for (sequence, shift) in [
        ("黄と赤を交互にして", false),
        ("黄・橙・赤の順に段々に移して", true),
    ] {
        let source = format!(
            "{JA_HEAD}画面の横0.1、縦0.3から横0.9、縦0.3まで、{sequence}、直径0.06の塗りの円を8個並べる。"
        );
        let after = painted_source(&source, Ja, "B14", &json!({"layers":[0]})).unwrap();
        let read = |text| {
            plan_of(text, Ja)
                .unwrap()
                .printed
                .numeric
                .remove(0)
                .unwrap()
        };
        let before = read(&source);
        let printed = read(&after);
        assert!(before.cycle.is_some());
        assert_eq!(printed.cycle, before.cycle, "{after}");
        assert_eq!(printed.shift, shift);
        assert!(printed.fade.is_some(), "{after}");
    }
}

#[test]
fn word_only_recoloring_never_substitutes_the_neighbor() {
    let anchor = "画面の横0.5、縦0.5の位置に、直径0.7の青の塗りの円を1個置く。";
    for line in [
        "画面の横0.5、縦0.4の位置に、一辺0.1の赤の塗りの正形の三角を1個置く。",
        "画面の横0.5、縦0.4の位置に、直径0.1の重ね描きの赤のガッシュの塗りの円を1個置く。",
        "画面の横0.7、縦0.4の位置に、前の形と鏡写しの直径0.1の赤の塗りの円を1個置く。",
        "画面の横0.1、縦0.3から横0.5、縦0.4から横0.9、縦0.3まで、直径0.06の赤の塗りの円を8個並べる。",
    ] {
        let source = format!(
            "{JA_HEAD}{anchor}\n{line}\n画面の横0.1、縦0.9から横0.9、縦0.9まで、直径0.03の黒の塗りの円を8個並べる。"
        );
        let (ctx, plan) = context(&source, Ja);
        assert_eq!(plan.word_only(), [false, true, false], "{line}");
        assert!(ctx.colorable.contains(&1), "{line}");
        for list in [
            &ctx.multi,
            &ctx.graded,
            &ctx.deterministic,
            &ctx.scatter_small,
            &ctx.handling_layers(),
            &ctx.kasane_layers(),
        ] {
            assert!(!list.contains(&1), "{line}");
        }
        // Isolate the print path from whole-picture color-law constraints.
        let value = json!({"main_law":"B14","laws":{"B14":{"layers":[2]}},"reason":""});
        let (answer, _) = super::check(&value, &ctx, &ctx).unwrap();
        let mut painting = super::Painting::new(&ctx, &answer, false);
        painting.set_layer_color(1, super::Color::Green);
        let chosen =
            super::ColorsChosen::for_print_test(super::print_colors(&ctx, &painting.out).unwrap());
        let (after, _) = apply_colors_with_definitions(&source, &plan, &chosen, Ja, &[]);
        assert_eq!(after.lines().nth(3).unwrap(), line.replace('赤', "緑"));
    }
}

fn kasane(naka: &str, offset: &str) -> Value {
    json!({"targets": [0], "omote": "black", "ura": "red", "naka": naka,
           "kasane_name": "x", "offset": offset})
}

/// Each case's sentences after C7, without the head's two.
fn layered(source: &str, language: ResolvedInstructionLanguage, value: &Value) -> Vec<String> {
    painted_source(source, language, "C7", value)
        .unwrap()
        .lines()
        .skip(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn kasane_checks_stroke_width_even_on_arcs_and_swept_bands() {
    for (description, eligible) in [("line", false), ("free line", false)] {
        let source = format!(
            "{EN_HEAD}Draw one black pen thin {description} from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5."
        );
        let ctx = context(&source, En).0;
        assert_eq!(ctx.kasane_layers().contains(&0), eligible, "{source}");
    }
    for (tool, eligible) in [
        ("pen thin", false),
        ("gouache very thick", true),
        ("oil paint sweep", true),
    ] {
        let source = format!(
            "{EN_HEAD}Draw one black {tool} arc chord 0.3, sagitta 0.08 rotated 180 degrees at horizontal 0.5, vertical 0.6."
        );
        assert_eq!(
            context(&source, En).0.kasane_layers().contains(&0),
            eligible,
            "{source}"
        );
    }
}

#[test]
fn kasane_requires_every_mark_in_the_layer_to_cover_its_copy() {
    let large = format!(
        "{EN_HEAD}Place one black flat circle diameter 0.25 at horizontal 0.5, vertical 0.5."
    );
    let small = format!(
        "{EN_HEAD}Place one black flat circle diameter 0.02 at horizontal 0.5, vertical 0.5."
    );
    let mut ctx = context(&large, En).0;
    ctx.score
        .instructions
        .push(ctx.score.instructions[0].clone());
    assert_eq!(ctx.kasane_layers(), [0]);
    ctx.score.instructions[1] = compiled(&small, En).instructions[0].clone();
    assert!(ctx.kasane_layers().is_empty());
}

#[test]
fn kasane_checks_the_overlap_of_small_and_slender_shapes() {
    for (shape, eligible) in [
        ("circle diameter 0.02", false),
        ("ellipse width 0.02, height 0.025", false),
        ("square side length 0.02", false),
        ("triangle width 0.02, height 0.02", false),
        ("circle diameter 0.25", true),
        ("square width 0.82, height 0.019", true),
        (
            "ellipse width 0.338, height 0.031 rotated 315 degrees",
            true,
        ),
    ] {
        let source =
            format!("{EN_HEAD}Place one black flat {shape} at horizontal 0.5, vertical 0.5.");
        let ctx = context(&source, En).0;
        assert_eq!(ctx.kasane_layers().contains(&0), eligible, "{shape}");
    }
}

#[test]
fn kasane_uses_the_inward_shift_on_a_rotated_rectangle() {
    for (x, eligible) in [("0.5", true), ("1", false)] {
        let source = format!(
            "{EN_HEAD}Place one black flat square width 0.4, height 0.018 rotated 45 degrees at horizontal {x}, vertical 0.5."
        );
        assert_eq!(
            context(&source, En).0.kasane_layers().contains(&0),
            eligible
        );
    }
}

#[test]
fn kasane_measures_on_the_short_side_and_excludes_exactly_half() {
    let source = format!(
        "{EN_HEAD}Place one black flat square width 0.032, height 0.024 at horizontal 0.5, vertical 0.5."
    );
    let mut ctx = context(&source, En).0;
    ctx.units.x = 1.0;
    ctx.units.y = 1.0;
    assert_eq!(
        super::kasane_shows(&ctx.score.instructions[0], ctx.units, super::KASANE_SMALL),
        0.5
    );
    assert!(ctx.kasane_layers().is_empty());
    for (diameter, eligible) in [(0.04, false), (0.05, true)] {
        let source = format!(
            "{EN_HEAD}Place one black flat circle diameter {diameter} at horizontal 0.5, vertical 0.5."
        );
        let mut ctx = context(&source, En).0;
        for (x, y) in [(1.0, 2.0), (2.0, 1.0)] {
            ctx.units.x = x;
            ctx.units.y = y;
            assert_eq!(ctx.kasane_layers().contains(&0), eligible);
        }
    }
}

#[test]
fn kasane_reduces_both_offsets_only_when_medium_exposes_too_much() {
    for (diameter, bottom, middle) in [
        ("0.04", "横0.308、縦0.708", "横0.304、縦0.704"),
        ("0.25", "横0.316、縦0.716", "横0.308、縦0.708"),
    ] {
        let source =
            format!("{JA_HEAD}画面の横0.3、縦0.7の位置に、直径{diameter}の黒の塗りの円を1個置く。");
        let lines = layered(&source, Ja, &kasane("yellow", "medium"));
        assert!(
            lines[0].contains(bottom) && lines[1].contains(middle),
            "{lines:?}"
        );
    }
}

#[test]
fn a_kasane_under_a_numeric_point_is_shifted_from_that_point() {
    let circle = format!("{JA_HEAD}画面の横0.3、縦0.7の位置に、直径0.25の黒の塗りの円を1個置く。");
    let lines = layered(&circle, Ja, &kasane("none", "medium"));
    assert_eq!(lines.len(), 2);
    assert!(
        lines[0].contains("横0.316、縦0.716") && lines[0].contains('赤'),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("横0.3、縦0.7") && lines[1].contains('黒'),
        "{lines:?}"
    );

    let square = format!(
        "{EN_HEAD}Place one black flat square side length 0.2 at horizontal 0.7, vertical 0.25."
    );
    let lines = layered(&square, En, &kasane("yellow", "medium"));
    assert_eq!(lines.len(), 3);
    assert!(
        lines[0].contains("horizontal 0.716, vertical 0.266"),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("horizontal 0.708, vertical 0.258"),
        "{lines:?}"
    );
    assert!(
        lines[2].contains("horizontal 0.7, vertical 0.25"),
        "{lines:?}"
    );
}

#[test]
fn a_kasane_at_the_papers_edge_is_shifted_inward() {
    let corner = format!("{JA_HEAD}画面の横1、縦1の位置に、直径0.4の黒の塗りの円を1個置く。");
    let lines = layered(&corner, Ja, &kasane("yellow", "medium"));
    assert!(lines[0].contains("横0.984、縦0.984"), "{lines:?}");
    // The middle color lies on the same side as the lowest.
    assert!(lines[1].contains("横0.992、縦0.992"), "{lines:?}");

    // Only the side with no room turns: right of 0.99, and down of 0.5.
    let edge = format!("{JA_HEAD}画面の横0.99、縦0.5の位置に、直径0.3の黒の塗りの円を1個置く。");
    let lines = layered(&edge, Ja, &kasane("none", "medium"));
    assert!(lines[0].contains("横0.974、縦0.516"), "{lines:?}");

    // A line along the whole lower edge moves up and keeps its ends.
    let line = format!("{JA_HEAD}画面の横0、縦1から横1、縦1まで、黒の油彩のごく太い線を1本引く。");
    let lines = layered(&line, Ja, &kasane("none", "medium"));
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("縦0.984"), "{lines:?}");
}

fn strong(area: &str) -> Value {
    json!({"color": "red", "layer": 0, "area": area, "others": "keep"})
}

#[test]
fn a_strong_color_takes_only_a_layer_already_large_enough() {
    // A sky as wide as the paper covers half of it: it may take either range,
    // past the upper end of both, and keeps its size and place.
    let sky = format!(
        "{EN_HEAD}Place one blue flat square width 1.0, height 0.5 at horizontal 0.5, vertical 0.25."
    );
    for area in ["15-30", "30-50"] {
        let after = painted_source(&sky, En, "C9", &strong(area)).unwrap();
        let line = after.lines().nth(2).unwrap();
        assert_eq!(
            line,
            "Place one red flat square width 1.0, height 0.5 at horizontal 0.5, vertical 0.25."
        );
    }
    // A side of 0.45 covers 0.2: it reaches the smaller range only.
    let square = format!(
        "{EN_HEAD}Place one blue flat square side length 0.45 at horizontal 0.5, vertical 0.5."
    );
    let kept = painted_source(&square, En, "C9", &strong("15-30")).unwrap();
    assert!(
        kept.ends_with(
            "Place one red flat square side length 0.45 at horizontal 0.5, vertical 0.5."
        )
    );
    assert!(painted_source(&square, En, "C9", &strong("30-50")).is_err());

    // Beside a small circle, the sky alone is offered, with what it reaches.
    let circle = "Place one blue flat circle diameter 0.2 at horizontal 0.5, vertical 0.8.";
    let (both, _) = context(&format!("{sky}\n{circle}"), En);
    assert_eq!(
        both.c9_layers(),
        std::collections::BTreeMap::from([(0, vec!["15-30", "30-50"])])
    );
    let (one, _) = context(&format!("{sky}\n{}", square.lines().last().unwrap()), En);
    let areas = json!({"color": "red", "layer": 1, "area": "30-50", "others": "keep"});
    let refused = apply_colors(
        &json!({"main_law": "C9", "laws": {"C9": areas}, "reason": ""}),
        &one,
    )
    .unwrap_err();
    assert_eq!(refused.code, "c9_area");
    assert!(refused.en.contains("make area 15-30,"), "{}", refused.en);

    // A picture of small things only, or of a thin band, cannot take C9.
    for small in [
        circle,
        "Place one blue flat square width 1.0, height 0.1 at horizontal 0.5, vertical 0.5.",
    ] {
        let source = format!("{EN_HEAD}{small}");
        let (context, _) = context(&source, En);
        assert!(!context.offered().contains(&"C9"));
        assert!(
            context
                .message("a quiet scene", En)
                .contains("- C9: none (this work cannot take it)\n")
        );
        assert!(painted_source(&source, En, "C9", &strong("15-30")).is_err());
    }
}

#[test]
fn a_board_with_one_color_in_the_ground_keeps_its_alternation() {
    let tiles = "Tile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical 0 to 0.125, alternating black and white.";
    let circle = "Place one blue flat circle diameter 0.3 at horizontal 0.3, vertical 0.6.";
    let source = format!("{EN_HEAD}{circle}\n{tiles}");
    let after = painted_source(&source, En, "C7", &kasane("none", "small")).unwrap();
    assert_eq!(after.lines().last(), Some(tiles), "{after}");
}

#[test]
fn the_rows_of_a_board_keep_their_colors() {
    let row = |y: &str, colors: &str| {
        format!(
            "Tile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical {y}, alternating {colors}."
        )
    };
    let rows = [
        row("0 to 0.125", "black and white"),
        row("0.125 to 0.25", "white and black"),
        row("0.25 to 0.375", "black and white"),
    ];
    let circle = "Place one blue flat circle diameter 0.5 at horizontal 0.3, vertical 0.7.";
    let square = "Place one green flat square side length 0.2 at horizontal 0.7, vertical 0.7.";
    let source = format!("{EN_HEAD}{}\n{circle}\n{square}", rows.join("\n"));
    let (context, _) = context(&source, En);
    assert_eq!(
        context.boards.iter().copied().collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(context.colorable, [3, 4]);

    // A color given to a row is refused; the colors the tool chooses for the
    // other layers leave the rows as they are, on their ground and on black.
    let one_row = json!({"main_law": "C9", "laws": {"C9": {"color": "red", "layer": 1,
        "area": "15-30", "others": "keep"}}, "reason": ""});
    assert!(answered(&source, En, &one_row).is_err());
    for ground in ["white", "black"] {
        let strong = json!({"main_law": "C9", "ground": ground, "laws": {"C9": {"color": "red",
            "layer": 3, "area": "15-30", "others": "neutral"}}, "reason": ""});
        let after = answered(&source, En, &strong).unwrap();
        for row in &rows {
            assert!(after.contains(row.as_str()), "{after}");
        }
    }

    // Rows of tiles that do not meet, or that begin alike, are no board.
    let apart = format!(
        "{EN_HEAD}{}\n{}\n{}",
        row("0 to 0.125", "black and red"),
        row("0.5 to 0.625", "red and black"),
        row("0.625 to 0.75", "red and black")
    );
    assert!(super::board_rows(&compiled(&apart, En)).is_empty());
}

#[test]
fn one_row_keeps_two_inks_of_similar_lightness() {
    let palette = crate::laws::board_test_palette(true);
    let tiles = "Tile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical 0 to 0.125, alternating blue and green.";
    let circle = "Place one red flat circle diameter 0.3 at horizontal 0.3, vertical 0.6.";
    let source = format!("Aspect ratio 1:1.\nFill the background with blue.\n{circle}\n{tiles}");
    let (context, plan) = context_with_palette(&source, En, &palette);
    assert!(context.boards.is_empty());
    assert!(context.colorable.contains(&1));
    let answer = json!({"main_law":"C7","laws":{"C7":kasane("none","small")},"reason":""});
    let chosen = apply_colors(&answer, &context).unwrap();
    let (after, _) = apply_colors_with_definitions(&source, &plan, &chosen, En, &[]);
    assert_eq!(
        after.lines().last(),
        Some(tiles),
        "{after} {:?}",
        chosen.notes
    );
}

#[test]
fn board_visibility_does_not_inflate_main_contrast_or_prompt_lightness() {
    let palette = crate::laws::board_test_palette(true);
    let source = "Aspect ratio 1:1.\nFill the background with blue.\nTile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical 0 to 0.125, alternating blue and green.\nTile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical 0.125 to 0.25, alternating green and blue.\nPlace one red flat circle diameter 0.3 at horizontal 0.3, vertical 0.6.";
    let (context, _) = context_with_palette(source, En, &palette);
    for ground in [inku_score::Color::Blue, inku_score::Color::Green] {
        let on = context.regrounded(ground).unwrap();
        for layer in [0, 1] {
            assert!(on.boards.contains(&layer));
            assert!(on.now.looks[&layer].contrast < super::VISIBLE);
            for drawing in &on.by_color {
                assert_eq!(drawing.looks[&layer].contrast, super::VISIBLE);
            }
        }
        assert!(!on.boards.contains(&2));
        assert!(on.look(2, ground).unwrap().contrast < super::VISIBLE);
    }
}

#[test]
fn handling_requires_two_separate_sentences() {
    let group = "画面の横0.1、縦0.5から横0.9、縦0.5まで、直径0.08の黒の塗りの円と一辺0.08の緑の塗りの四角を交互に8個並べる。";
    let a = "画面の横0.3、縦0.2の位置に、直径0.2の青の塗りの円を1個置く。";
    let b = "画面の横0.7、縦0.8の位置に、直径0.2の赤の塗りの円を1個置く。";
    let (few, _) = context(&format!("{JA_HEAD}{group}\n{a}"), Ja);
    assert!(!few.offered().contains(&"D4"));
    let (ctx, _) = context(&format!("{JA_HEAD}{group}\n{a}\n{b}"), Ja);
    let schema = super::colors_response_schema(&ctx);
    assert_eq!(
        schema["properties"]["laws"]["properties"]["D4"]["properties"]["layers"]["items"]["properties"]
            ["layer"]["enum"],
        json!([2, 3])
    );
    assert!(
        ctx.choice_lines(1)
            .iter()
            .any(|l| l.contains("layers' layer (two or more): 2, 3"))
    );
    let answer = |layer| json!({"main_law":"D4","laws":{"D4":{"color":"blue","layers":[{"layer":layer,"handling":"dense"},{"layer":3,"handling":"faint"}]}},"reason":""});
    assert!(apply_colors(&answer(0), &ctx).is_err());
    apply_colors(&answer(2), &ctx).unwrap();
}

#[test]
fn ground_and_both_members_match_the_chosen_score() {
    let line = "画面の横0.1、縦0.5から横0.9、縦0.5まで、直径0.08の黒の塗りの円と一辺0.08の緑の塗りの四角を交互に8個並べる。";
    let source =
        format!("{JA_HEAD}{line}\n画面の横0.5、縦0.8の位置に、直径0.2の紫の塗りの円を1個置く。");
    let (ctx, plan) = context_with_palette(&source, Ja, &crate::image_ddl::tests::palette());
    let answer = json!({"main_law":"D5","laws":{"D5":{"hue":"yellow","layer":0}},"ground":"black","reason":""});
    let mut chosen = apply_colors(&answer, &ctx).unwrap();
    let (after, changes) = apply_colors_with_definitions(&source, &plan, &chosen, Ja, &[]);
    assert!(after.contains(&line.replace('黒', "黄").replace('緑', "白")));
    assert!(after.contains("背景を黒で埋める。"));
    assert_eq!(changes.iter().filter(|c| c.line == Some(2)).count(), 1);
    assert!(chosen.compiled_as_chosen(&drawn_layers(&compiled(&after, Ja)).0));
    // A handling change to either member prevents rewriting the whole group.
    chosen.print.printed.plan.layers[1]
        .attributes
        .insert(inku_ddl::work_plan::WorkPlanSlot::Handling, "dense".into());
    let (after, _) = apply_colors_with_definitions(&source, &plan, &chosen, Ja, &[]);
    assert!(after.contains(line));
}

#[test]
fn grain_and_outline_contrast_on_light_and_dark_paper() {
    use crate::appearance::{Painter, Seeds, Shares};
    let palette = crate::laws::board_test_palette(false);
    let rgb: Vec<_> = palette
        .observations
        .unwrap()
        .iter()
        .map(|p| (p.abstract_color, p.concrete_rgb))
        .collect();
    let painter = Painter::new(&rgb, "square", Seeds::default(), Default::default()).unwrap();
    let contrast = |source: &str| {
        let score = compiled(source, En);
        let drawing = painter.try_drawing(&score, &mut Shares::default()).unwrap();
        assert!(drawing.looks[&0].read);
        drawing.looks[&0].contrast
    };
    for (ground, mark, expected) in [
        ("white", "red chalk flat square side length 0.7", 0.519),
        (
            "white",
            "red pencil faint flat square side length 0.7",
            0.132,
        ),
        ("white", "red pencil faint flat circle diameter 0.02", 0.150),
        (
            "white",
            "red silverpoint flat ellipse width 0.001, height 0.5",
            0.127,
        ),
        ("black", "white chalk flat square side length 0.7", 0.732),
        (
            "black",
            "white pencil faint flat square side length 0.7",
            0.190,
        ),
    ] {
        let actual = contrast(&format!(
            "Aspect ratio 1:1.\nFill the background with {ground}.\nPlace one {mark} at horizontal 0.5, vertical 0.5."
        ));
        assert!((actual - expected).abs() <= 0.01, "{mark}: {actual}");
    }
    // A stroke without a face retains its pre-change estimate.
    let line = contrast(&format!(
        "{EN_HEAD}Draw one black silverpoint thin line from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5."
    ));
    assert!((line - 0.137_271_367_104_497).abs() < 1e-12, "{line}");
}

#[test]
fn a_flat_chalk_layer_accepts_a_named_color_in_both_languages() {
    let a = json!({"main_law":"B14","laws":{"B14":{"layers":[1]},"B17":{"accent":"black"}},"colors":{"layers":[{"layer":0,"color":"yellow"}]},"reason":""});
    for (lang, source) in [
        (
            Ja,
            format!(
                "{JA_HEAD}画面の横0.5、縦0.5の位置に、一辺0.55の灰のチョークの塗りの四角を1個置く。\n画面の横0.1、縦0.9から横0.8、縦0.9まで、直径0.02の黒の塗りの円を4個並べる。"
            ),
        ),
        (
            En,
            format!(
                "{EN_HEAD}Place one gray chalk flat square side length 0.55 at horizontal 0.5, vertical 0.5.\nArrange 4 black flat circles diameter 0.02 from horizontal 0.1, vertical 0.9 to horizontal 0.8, vertical 0.9."
            ),
        ),
    ] {
        let ctx = context(&source, lang).0;
        let rows = ctx.layer_lines(lang);
        let index = rows[0].split(" | ").position(|s| s == "unseen").unwrap();
        let hidden = rows[1].split(" | ").nth(index).unwrap();
        assert!(!hidden.split(',').any(|s| s == "yellow"), "{rows:?}");
        let score = super::paint_colors(&a, &ctx).unwrap().0;
        assert_eq!(score.instructions[0].color, inku_score::Color::Yellow);
    }
}

fn textured_square(surface: &str) -> String {
    format!(
        "{EN_HEAD}Place one gray {surface} square side length 0.55 at horizontal 0.5, vertical 0.5.\nPlace one black flat circle diameter 0.05 at horizontal 0.9, vertical 0.9."
    )
}

fn c9_answer(color: &str, area: &str, others: &str) -> Value {
    json!({"main_law":"C9","laws":{"C9":{"layer":0,"color":color,"area":area,"others":others}},"reason":""})
}

#[test]
fn c9_measures_the_surface_that_the_printed_sentence_draws() {
    for surface in [
        "chalk grain",
        "watercolor sweep",
        "pen stipple",
        "pen underpainted stipple",
    ] {
        let source = textured_square(surface);
        let (ctx, plan) = context(&source, En);
        let before = &ctx.score.instructions[0];
        assert!(before.surface.is_some(), "{surface}");
        assert_eq!(before.filled, surface.contains("underpainted"));
        let a = c9_answer("red", "15-30", "keep");
        let measured = super::paint_colors(&a, &ctx).unwrap().0;
        let chosen = apply_colors(&a, &ctx).unwrap();
        let (printed, _) = apply_colors_with_definitions(&source, &plan, &chosen, En, &[]);
        let drawn = compiled(&printed, En);
        let mark = &measured.instructions[0];
        assert!(mark.filled && drawn.instructions[0].filled, "{printed}");
        assert_eq!(mark.surface, drawn.instructions[0].surface, "{printed}");
        assert_eq!(mark.surface.is_some(), before.filled, "{surface}");
    }
}

fn c9_line(ctx: &ColorsContext) -> String {
    ctx.choice_lines(1)
        .into_iter()
        .find(|s| s.starts_with("- C9:"))
        .unwrap()
}

#[test]
fn c9_offers_only_colors_seen_after_flattening() {
    use inku_score::Color;
    let mut applied = 0;
    for surface in [
        "chalk grain",
        "watercolor faint mezzotint",
        "watercolor sweep",
        "pen stipple",
        "pen underpainted stipple",
    ] {
        let mut palette = crate::laws::board_test_palette(false);
        // Keep all three strong colors below the flat-fill threshold,
        // with red still visible through the mezzotint.
        if surface == "watercolor faint mezzotint" {
            for paint in palette.observations.as_mut().unwrap() {
                paint.concrete_rgb = match paint.abstract_color {
                    Color::Red => [190, 35, 35],
                    Color::Orange => [240, 120, 40],
                    Color::Yellow => [235, 210, 50],
                    _ => continue,
                };
            }
        }
        let ctx = context_with_palette(&textured_square(surface), En, &palette).0;
        let line = c9_line(&ctx);
        if surface == "watercolor faint mezzotint" {
            assert!(ctx.seen(0, Color::Red) >= super::VISIBLE);
            assert!(ctx.seen_flat(0, Color::Red) < super::VISIBLE);
            assert!(!line.contains("→"), "{line}");
            assert_eq!(
                super::paint_colors(&c9_answer("red", "15-30", "keep"), &ctx)
                    .unwrap_err()
                    .code,
                "invisible_color"
            );
            continue;
        }
        if surface == "chalk grain" {
            assert!(ctx.seen(0, Color::Yellow) < super::VISIBLE);
            assert!(ctx.seen_flat(0, Color::Yellow) >= super::VISIBLE);
            assert!(line.contains("yellow"), "{line}");
        }
        let (layer, colors) = line.split_once(" → ").unwrap_or_else(|| panic!("{line}"));
        assert!(layer.ends_with("0 (15-30, 30-50)"), "{line}");
        for color in colors.split(", ") {
            for area in ["15-30", "30-50"] {
                for others in ["keep", "neutral"] {
                    let a = c9_answer(color, area, others);
                    super::paint_colors(&a, &ctx)
                        .unwrap_or_else(|e| panic!("{surface} {a}: {e:?}"));
                    applied += 1;
                }
            }
        }
    }
    assert!(applied >= 40, "{applied}");
}

#[test]
fn c9_refuses_the_ground_paint_even_on_an_unreadable_digital_fill() {
    use inku_score::Color;
    let mut palette = crate::laws::board_test_palette(false);
    // Make blue one of the three strong colors.
    let blue = palette
        .observations
        .as_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p.abstract_color == Color::Blue)
        .unwrap();
    blue.concrete_rgb = [0, 0, 255];
    palette.background = *blue;
    let source = textured_square("digital flat").replace("with white", "with blue");
    let ctx = context_with_palette(&source, En, &palette).0;
    assert!(ctx.vivid.contains(&Color::Blue));
    assert!(!ctx.look(0, Color::Blue).unwrap().read);
    let line = c9_line(&ctx);
    assert!(line.contains("→") && !line.contains("blue"), "{line}");
    assert_eq!(
        super::paint_colors(&c9_answer("blue", "15-30", "keep"), &ctx)
            .unwrap_err()
            .code,
        "invisible_color"
    );
}

#[test]
fn kasane_keeps_every_point_and_width_of_the_band() {
    let source = format!(
        "{JA_HEAD}「川」（横0.1、縦0.3から横0.4、縦0.8から横0.9、縦0.2まで）に、幅0.06から0.1の青のペンの線を1本引く。"
    );
    let lines = layered(&source, Ja, &kasane("none", "small"));
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        let score = compiled(&format!("{JA_HEAD}{line}"), Ja);
        assert_eq!(score.instructions[0].path.as_ref().unwrap().len(), 3);
        assert_eq!(score.instructions[0].stroke_width, Some([0.06, 0.1]));
    }
}

#[test]
fn band_area_follows_curve_length_and_mean_width() {
    let source = format!(
        "{JA_HEAD}「川」（横0.1、縦0.3から横0.4、縦0.8から横0.9、縦0.2まで）に、幅0.06から0.1の青のペンの線を1本引く。"
    );
    let (ctx, _) = context(&source, Ja);
    let area = super::marks_area(&ctx.score, &[0], ctx.units);
    assert!((0.10..0.13).contains(&area), "{area}");
}

#[test]
fn color_laws_keep_a_band_in_the_written_scene() {
    let source = format!(
        "{JA_HEAD}「川」（横0.1、縦0.3から横0.4、縦0.8から横0.9、縦0.2まで）に、幅0.06から0.1の青のペンの線を1本引く。\n画面の横0.1、縦0.9から横0.9、縦0.9まで、直径0.03の黒の塗りの円を8個並べる。"
    );
    let (ctx, plan) = context(&source, Ja);
    let mut applied = Vec::new();
    for law in super::COLOR_LAWS {
        let rule = match law {
            "B11" | "B16" | "D6" => json!({"targets":[{"layer":1,"colors":["blue","red"]}]}),
            "B13" => json!({"targets":[{"layer":1,"direction":"left_to_right"}]}),
            "B14" => json!({"layers":[1]}),
            "B17" => json!({"accent":"red"}),
            "B18" => json!({"use":true}),
            "B19" => json!({"layers":[0]}),
            "B20" => json!({"accent_layer":1,"layer":0}),
            "C7" => kasane("none", "small"),
            "C8" => {
                json!({"chord":"complement","assignments":[{"layer":0,"color":"blue"},{"layer":1,"color":"orange"}]})
            }
            "C9" => json!({"color":"red","layer":0,"area":"15-30","others":"keep"}),
            "D1" | "D5" => json!({"hue":"red","layer":0}),
            "D2" => json!({"vivid":"red","layer":0}),
            "D3" => json!({"pair":[0,1],"partner_color":"orange"}),
            "D4" => {
                json!({"color":"blue","layers":[{"layer":0,"handling":"dense"},{"layer":1,"handling":"faint"}]})
            }
            "D7" => json!({"level":2}),
            _ => unreachable!(),
        };
        let mut answer = json!({"main_law":law,"laws":{(law):rule},"reason":""});
        if super::SOURCE_LAWS.contains(&law) {
            answer["colors"] =
                json!({"layers":[{"layer":0,"color":"blue"},{"layer":1,"color":"red"}]});
        }
        // Laws requiring other kinds of layers can decline this scene.
        if let Ok(chosen) = apply_colors(&answer, &ctx) {
            applied.push(law);
            let (text, _) = apply_colors_with_definitions(&source, &plan, &chosen, Ja, &[]);
            let score = compiled(&text, Ja);
            assert!(
                score
                    .instructions
                    .iter()
                    .any(|i| i.path.as_ref().is_some_and(|p| p.len() == 3)
                        && i.stroke_width == Some([0.06, 0.1])),
                "{law}: {text}"
            );
        }
    }
    assert!(
        applied.contains(&"C7") && applied.contains(&"D5"),
        "{applied:?}"
    );
}
