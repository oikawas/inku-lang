//! The work on another ground, and an answer that chooses the ground, come out
//! as they did before the trials shared their starting point (PIPE-C5). The
//! expected digests were taken from the commit before the change.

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
    // which none of these answers reaches.
    let text = text.replace(", process: None", "").replace(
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
        "ink wash ground. place one red circle at the left. place one blue square at the center. place one green triangle at the right. place one yellow circle at the top.",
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
    "1388552c90b6ead811157f558717202eafcb69e3ae9a10e69986504e85af4bef",
    "a3b2822e3d71e6c99879c146071bf2f50cea9b15320facfad3d6a839b00740d7",
    "c743c960ed0d9b0cd498a6e58098973a5e3336060bb619ff2dc6fcd5e057823f",
    "cac6c306552f175c6d825aba038c505b457b7e6abc4cacddf963007952e53d80",
    "34974880e2b974d2ca1714dcd9c65cb60c47f29ccc393fbf662350e86b372831",
    "8de74a9ba1f1c34cc2661eeb75ba2eb8be4db368ff7949c9d7e0d0a180497356",
    "5cc9046d657557bb5072a2e40a4ede76270f70a0e4d68522d5ca0f5e807ff27b",
    "5153685d42590878e3ed04ca8edc069541b13392353f43e0bfb7f4e08b870d86",
    "bf5d59b4bb2e5c4bee20c1512ba15cb0aca0e817455b814883c11f57b374b241",
    "620314b83f4f51d28f43b0f1295de37622962b61de4550137d791cc6a61412b6",
    "180b317008d62289f01cda742eeb488e2ac326ed6a1961762c622a784d1368ce",
    "f8fd60bdfd65bc422f995afab03b387e096ba7d16f539e879a4d0e75bb6e5de1",
    "22c38dc3f964086eb996d9b992968c4b0ff3554b1997a138a4ed24bdf68dda5d",
    "112ff34ed7fe7b7ca356f08830ace5d72949f83c28c7dd1c947b1a5ed95d6c83",
    "922b140b33e709c8263471d3695d6758ee757b6501762f5faa002b23865f90fd",
    "f8cb0c8efc09eb58118a0f856c248a45ae05dc0df4dfd1ea77b037421933d9d3",
    "4122e05bc495614290c224f0b6aa7d09f613d5d068def53fde963b03351d89d0",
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
