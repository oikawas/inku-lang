use inku_ddl::ResolvedInstructionLanguage;
use inku_ddl::work_plan::{WorkPlan, WorkPlanLayer};
use inku_score::Color;
use serde_json::json;

use super::{ColorsContext, ColorsInput, LawsHandoff, PrintedPlan, painted};

fn context() -> ColorsContext {
    let config = crate::focused_flow::config();
    context_with(crate::laws::ScoreLimits::of(&config.compiler))
}

fn context_with(limits: crate::laws::ScoreLimits) -> ColorsContext {
    let config = crate::focused_flow::config();
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../tests/data/laws-port-v1.json")).unwrap();
    let palette: crate::core_boundary::ResolvedPaletteDto =
        serde_json::from_value(fixture["cases"][0]["compiler"]["host"]["palette"].clone()).unwrap();
    let document = inku_ddl::NormalizedDdlDocument::new(
        r#"ink wash ground. place one red circle at "left" (horizontal 0 to 1/3, vertical 0 to 1). place one blue square at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3). place one green triangle at "right" (horizontal 2/3 to 1, vertical 0 to 1). place one yellow circle at "top" (horizontal 0 to 1, vertical 0 to 1/3)."#,
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    let score = crate::core_boundary::compile_committed(document, &[], &config.compiler)
        .unwrap()
        .score
        .unwrap();
    let layers = crate::laws::layers(&score).len();
    let printed = PrintedPlan {
        plan: WorkPlan {
            layers: vec![WorkPlanLayer::default(); layers],
            ..WorkPlan::default()
        },
        ranges: vec![None; layers],
        joints: vec![None; layers],
        numeric: vec![None; layers],
    };
    ColorsContext::build_for_test(ColorsInput {
        score: &score,
        printed: &printed,
        handoff: &LawsHandoff::default(),
        palette: &palette,
        canvas_format_id: config.compiler.host.canvas_format_id(),
        seeds: crate::appearance::Seeds::default(),
        error_policy: config.compiler.error_policy,
        description: "a quiet scene",
        plugins: &[],
        limits,
    })
    .expect("a colors context")
}

#[test]
fn d5_choices_and_visibility_by_ground() {
    let context = context();
    use Color::*;
    // Ground, D5's four resulting colors (no choice on blue or purple),
    // and the colors invisible on each of this picture's four layers.
    let mid = &[Blue, Red, Green, Gray, Purple][..];
    type GroundCase = (Color, Option<[Color; 4]>, &'static [Color]);
    let table: &[GroundCase] = &[
        (White, Some([Blue, Purple, Gray, Gray]), &[White]),
        (
            Black,
            // The last two nearly tie: the curved rounds of this picture
            // cover a little more than their polygons did and decide it.
            Some([Green, Red, White, Yellow]),
            &[Black, Blue, Purple],
        ),
        (Blue, None, &[Black, Blue, Red, Green, Gray, Purple]),
        (Red, Some([Orange, White, White, White]), mid),
        (Green, Some([Orange, White, Yellow, White]), mid),
        (Gray, Some([Orange, Yellow, Yellow, Yellow]), mid),
        (Purple, None, &[Black, Blue, Red, Green, Gray, Purple]),
        (
            Yellow,
            Some([Green, White, White, White]),
            &[Yellow, Orange],
        ),
        (Orange, Some([Green, Red, White, White]), &[Yellow, Orange]),
    ];
    for &(ground, expected, unseen) in table {
        let source = context.regrounded(ground).unwrap();
        for summary in &source.summaries {
            let seen = source.seen_colors(summary.layer);
            for color in Color::ALL {
                assert_eq!(
                    seen.contains(&color.as_str()),
                    !unseen.contains(color),
                    "{ground:?}, layer {}, {color:?}",
                    summary.layer
                );
            }
        }
        let choice = source
            .hue_layers
            .iter()
            .find(|((law, _), layers)| *law == "D5" && !layers.is_empty());
        let colors = choice.map(|((_, hue), layers)| {
            let answer = json!({
                "ground": ground.as_str(), "main_law": "D5",
                "laws": {"D5": {"hue": hue, "layer": layers[0]}}, "reason": "a ground",
            });
            let (_, chosen, _) = painted(&answer, &context).unwrap();
            chosen
                .score
                .instructions
                .iter()
                .map(|i| i.color)
                .collect::<Vec<_>>()
        });
        assert_eq!(
            colors.as_deref(),
            expected.as_ref().map(|c| c.as_slice()),
            "{ground:?}"
        );
    }
}

/// The stage checks the Score it leaves against the run's limits, the ones the
/// read-and-draw requests tell the model (the host's `max_instructions` and
/// marks; the author's decision of 2026-12-08, before the constants 60 and
/// 380): an answer the run's limits take is refused, with the run's numbers,
/// when they hold fewer.
#[test]
fn the_colors_check_the_runs_limits() {
    let config = crate::focused_flow::config();
    let run = crate::laws::ScoreLimits::of(&config.compiler);
    assert_eq!(
        run,
        crate::laws::ScoreLimits {
            max_instructions: 64,
            max_marks: 400
        }
    );
    let wide = context();
    assert_eq!(wide.limits, run);
    let ((_, hue), layers) = wide
        .hue_layers
        .iter()
        .find(|((law, _), layers)| *law == "D5" && !layers.is_empty())
        .expect("a hue D5 can take");
    let answer = json!({
        "main_law": "D5",
        "laws": {"D5": {"hue": hue, "layer": layers[0]}},
        "reason": "a hue",
    });
    let (_, out, _) = painted(&answer, &wide).expect("the run's limits take the answer");
    let instructions = out.score.instructions.len();
    let marks: u64 = out
        .score
        .instructions
        .iter()
        .map(|instruction| u64::from(crate::laws::count_of(instruction)))
        .sum();
    // Built with fewer instructions, the context's own trials already keep
    // D5 from the request: none of its values leaves the Score within them.
    let built = context_with(crate::laws::ScoreLimits {
        max_instructions: instructions - 1,
        max_marks: run.max_marks,
    });
    assert!(
        built
            .hue_layers
            .iter()
            .all(|((law, _), layers)| *law != "D5" || layers.is_empty())
    );
    // The answer sent all the same is refused by the check, with the numbers.
    let mut fewer_instructions = wide.clone();
    fewer_instructions.limits.max_instructions = instructions - 1;
    let refusal = painted(&answer, &fewer_instructions).expect_err("one instruction too many");
    assert_eq!(refusal.code, "too_many_instructions", "{refusal:?}");
    assert_eq!(
        refusal.ja,
        format!(
            "指示が {instructions} になり上限 {} を超える。重ねる層を減らす",
            instructions - 1
        )
    );
    let mut fewer_marks = wide.clone();
    fewer_marks.limits.max_marks = marks - 1;
    let refusal = painted(&answer, &fewer_marks).expect_err("one mark too many");
    assert_eq!(refusal.code, "too_many_marks", "{refusal:?}");
    assert_eq!(
        refusal.en,
        format!(
            "the colors leave {marks} marks, over the limit of {}; layer fewer layers",
            marks - 1
        )
    );
}
