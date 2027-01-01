//! The work on another ground, and an answer that chooses the ground, come out
//! as they did before the trials shared their starting point (PIPE-C5). The
//! v5 fixture uses quoted regions. The digests include the sampled
//! appearance of each layer and the D5 colors chosen on each ground.

use inku_ddl::ResolvedInstructionLanguage;
use inku_ddl::work_plan::{WorkPlan, WorkPlanLayer};
use inku_score::Color;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{ColorsContext, ColorsInput, LawsHandoff, PrintedPlan, painted};

fn hex(text: &str) -> String {
    // The aspect tool's `process` field (Score 0.25.0) is absent from every
    // instruction here; drop its Debug text so the digests stay the ones taken
    // before the field existed. The same for the context's limits (2026-12-08),
    // which none of these answers reaches. And the plan layer's free-line
    // direction (2026-12-19), which is never set here. A regrounded context
    // does not offer C9 choices, so its flat-fill cache is empty.
    let text = text
        .replace("path: None, stroke_width: None, ", "")
        .replace("follow_path: None, ", "")
        .replace("via: [], stroke_width: None, follow_path: false, ", "")
        .replace(", fade_within: None", "")
        .replace(", process: None", "")
        .replace(", boards: {}", "")
        .replace(", shared_lines: {}", "")
        .replace(", resting: {}", "")
        .replace(", held: {}", "")
        .replace(", flat: {}", "")
        .replace(", small_overlays: {}", "")
        .replace(", free_line_direction: None", "")
        .replace(
            ", limits: ScoreLimits { max_instructions: 64, max_marks: 400 }",
            "",
        );
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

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
fn a_regrounded_work_and_a_ground_answer_come_out_as_before() {
    let context = context();
    let mut observed = vec![hex(
        &format!("{context:?}").replace("place: None, turn: None, size: None, card: None, ", "")
    )];
    for ground in Color::ALL {
        observed.push(hex(&format!("{:?}", context.regrounded(*ground))
            .replace("place: None, turn: None, size: None, card: None, ", "")));
    }
    // Each ground chosen by a D5 answer: on the work's own ground, and on each
    // other with a hue and layer that ground can take.
    let mut painted_on_a_ground = 0;
    for ground in Color::ALL {
        let on = context.regrounded(*ground);
        let source = on.as_ref().unwrap_or(&context);
        let Some(((_, hue), layers)) = source
            .hue_layers
            .iter()
            .find(|((law, _), layers)| *law == "D5" && !layers.is_empty())
        else {
            continue;
        };
        let answer = json!({
            "ground": ground.as_str(), "main_law": "D5",
            "laws": {"D5": {"hue": hue, "layer": layers[0]}}, "reason": "a ground",
        });
        let chosen = painted(&answer, &context);
        painted_on_a_ground += usize::from(
            chosen
                .as_ref()
                .is_ok_and(|(_, _, regrounded)| regrounded.is_some()),
        );
        observed.push(hex(
            &format!("{chosen:?}").replace("place: None, turn: None, size: None, card: None, ", "")
        ));
    }
    assert!(painted_on_a_ground > 0);
    assert_eq!(observed, EXPECTED);
}

const EXPECTED: [&str; 17] = [
    "6929f7b33a666f34e27b57f9d000c71e70a4d10303df362753dd5dbddf3ed22b",
    "9f0e5389aa8c635ec30bd15c05fa7b3102310d82db4bdde22d43d4946e1ea611",
    "e74ffdf7750c4ada42552e635013ad918cb1d01b480ad962d043ababe0c11288",
    "a553f18cac7f011fa99af8078fec2182a2a43f6774344e112e8116009e6fe4d6",
    "957353b6bbd7baa23d18c00e49ba572e5eca426e2f57dc143e56ef5b9b27ada0",
    "664417b772010bd44fb46b5d12c0551e1d9f35b4e24235d3592328376f67fb83",
    "70cfbd2d7ef4fcea686d9d29b14764e9499118dc7733d2ea8bfb951301ec27bd",
    "3cf7a30be6bf3ae956bc41c2bcacd5cfc88745da8d4d4ab27f21cff0c9b6b927",
    "6e4daf752615273fab718edcd2f6e28fec2386b7962c3da72f941e28d8f3c96f",
    "c842b30c9ab0015b986701e3a76ab22fa47fa2cf5331e66218122c9e0f052c34",
    "76ff397629abd8adc57cd8ebdecbe20f56a5dc88bacd55e61544846f30f97639",
    "15f17d6b8ee601f89ba82eace83793e4f662343de0b7b61895d9945badd47d2f",
    "b82f45031d0dbf98fdb2ac6d40947d2a6789eed9a948616df4d178a30d88e6a6",
    "9c3a6ae465fdf5ef2c0e2f571c2c2ce8ea1cf70befd5eba9df0a99958d8287e6",
    "0ca1c29bef6d8897de75f39c7afbaf9070a838d1516482c79e3fc46178b46bea",
    "dddc8823511c44cc927b6b0a2dd3becc68f234f6142346c08aba58cb460952d7",
    "f263122bb89e03fe008d30940fc2eca911bbf5f84e24f277bc5a96faaa55e3ae",
];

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
