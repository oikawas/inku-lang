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
    "0ed7aa954a858f225556a6f000040724430038b7a88c66523860e6fcf320e049",
    "5360d3584ecdd41560d333a72dc38c1ee15ac8ff402f309e77062fe7c031ce97",
    "1a3da40b91eab9cc56262499b5da898bebefe0b0aa6b636e1fdd92a8d0bb678d",
    "45319ed5690345abfadf3451165e0adb8414111eab4c7a9b9f86f6fff5ffa3b8",
    "3005b7f2749b41edbe5c92bf01466f3cd9af9219ce8eb9ad94a5782305a5eda4",
    "e00ecd8c85874890177bd46645aa46b941c07d0de1c958b778c19da6ff761c78",
    "f5414fbd39d336e902ebbf20d13162f9d2f044db760956f317b9505840834622",
    "89a304e1844c90f8d30ad0dbd176250464845667861d0317b1838f1f895c35ec",
    "18dd77c77ad51ffbab326309032cc8d8ee995acb5aec748601db2bbd17979159",
    "bcbcf85de83f1c6d8269a1f15a3f66471f88b49ebaca6a11d85a4e645ce3f4b3",
    "76ff397629abd8adc57cd8ebdecbe20f56a5dc88bacd55e61544846f30f97639",
    "1b0a754e2ee8ca2a1c9e7c0aa260dd522ee868a86f51aa3829818395678e2fd0",
    "004ce34503d8f1fc7dd5d9d8b2e46996f00b375f70bf14d78b13c60481773d64",
    "d3fb96a451ede95fbb94dd790038b8b67396dc248a62408619e0a14162ab69c2",
    "0a8a5044d2654cf991c140936975f204770c5a70691bae983960bf80bf135de3",
    "c415901bd458c7551459b08dea59bbc78c3c6f567805bca96f8628ef4a807534",
    "fb4d5a83bd0ac8bae86034e4a5951579b024fcd4ea87337950a8516e398f3f78",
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
