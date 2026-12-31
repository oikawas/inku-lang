//! The work on another ground, and an answer that chooses the ground, come out
//! as they did before the trials shared their starting point (PIPE-C5). The
//! v5 fixture uses quoted regions. Its digests were measured on the v4 reader
//! with the same regions and numbers before the vocabulary change.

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
        .replace(", process: None", "")
        .replace(", boards: {}", "")
        .replace(", shared_lines: {}", "")
        .replace(", resting: {}", "")
        .replace(", flat: {}", "")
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
    "a2d1228afe571eb8f8cc2303dba3ce04b47749155a085587d686328c3e687248",
    "6ecd074c32d86ffb3936ee2cc80479af80af8c0573dcad28e0534f26242e1f3e",
    "1d4250a0c980d84ab596b35e4f43e4a3d98afc992cd72a4dbce65b8ee04ec133",
    "4eab69d3e5f9a683a21a122c33368eb22001c62fcb9cfa47c4fe1e003d49a28d",
    "94677ce2c53bb7a03530140ea5715e0eb4d7271b2d1fbb0d2f6db17e4ad8bbd7",
    "65f18ba18973219ca2b7e2f0f8a9018118857186499441fa1120d5f89f621386",
    "7b02b4bb948aeba3d64003553ec16f698c45ebf92cef69b81db0d57949661661",
    "4add5094862ce9e677443ec76f14bf26b11a2a3eb74f6ea2740dcabfccb23656",
    "c56236c3f8eff9578a87863d2394c850f399ccd0c6a5c2a667719719a4cefddc",
    "80e9dd10745524b7c384dc3c5a80ce804ae2599b8b0b5ccf3a4aeba949beb2c7",
    "76ff397629abd8adc57cd8ebdecbe20f56a5dc88bacd55e61544846f30f97639",
    "3c2fa3b2d74e8758b4745c4fbb37ddd21e3ff02d5ca36346cc02e0b3219d82b5",
    "386288d8ad2ca08f05f4a57b43e9636c53a22404e0168d86bad39f9af87b2d76",
    "3444ee2e7ed3ca63976986c5f08da2a1a9f90877c37da917cbef6ba6b8bc09b5",
    "21b03f8da8b78745a824ca7b2c85710f1186452f1c93c0e8a868dff994fc64ae",
    "fe2247d894c84dbbc1f844abff5f56885ae81dcfae58313434dab44819f0fbb1",
    "d7fe2fe9e1f5ef467d6491375c593fb1f0f74b1a9b80116b304b9bbf5230c969",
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
