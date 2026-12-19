//! The parser's worst-case input shapes for Saijiki v5, through the production resource path
//! (`compile_ddl_to_score_with_resources`). v5 reads no relative-size words, so the run of
//! `大きな` that guards the v4 reader in the parser's own tests says nothing about it; these
//! runs use v5's own constructs: thickness words, numeric dimensions, and quoted placements.
//!
//! The core has no input-size limit of its own, and the Server accepts a direct DDL of up to
//! 100,000 bytes, so `a_direct_ddl_of_one_hundred_thousand_bytes_compiles_in_time` (ignored by
//! default) measures that size.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use inku_ddl::{
    MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage, ScoreErrorPolicy,
    ScoreLoweringContext, compile_ddl_to_score_with_resources,
};
use inku_score::{
    Color, HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand,
};

/// The stack of a host's background thread.
const SMALL_STACK: usize = 512 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(10);
/// The bound of the 100,000-byte measure, in a debug build; see that test.
const MEASURE_LIMIT: Duration = Duration::from_secs(120);

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 16,
    max_depth: 16,
    max_evaluation_steps: 1_000,
    max_nodes_per_invocation: 100,
    max_total_nodes: 500,
};

/// Compile as the Server does: with the hard policy and the operational budget.
fn compile(source: &str, language: ResolvedInstructionLanguage) -> usize {
    let budget = ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: 4096,
            primitive_marks: 20_000,
            object_templates: 64,
            maximum_per_template_primitive_marks: 2_000,
            maximum_resolved_count: 20_000,
            template_nodes: 2_048,
            anchor_instances: 20_000,
            transform_instances: 20_000,
            placement_instances: 20_000,
            fill_instances: 20_000,
        },
    };
    let hard = HardResourcePolicy {
        identity: "parser-worst-case.v1".into(),
        budget,
    };
    let document = NormalizedDdlDocument::new(source, language, vec![]).unwrap();
    let execution = compile_ddl_to_score_with_resources(
        document,
        &[],
        Some(1),
        LIMITS,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        hard,
        OperationalResourceBudget(budget),
    );
    execution
        .score()
        .map_or(0, |score| score.instructions.len())
}

/// Every case on a 512 KiB thread, within the time limit; a failure names the case.
fn compile_all_on_a_small_stack(cases: Vec<(String, String, ResolvedInstructionLanguage)>) {
    let (done, wait) = mpsc::channel();
    thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            for (name, source, language) in cases {
                let start = Instant::now();
                compile(&source, language);
                let _ = done.send((name, start.elapsed()));
            }
        })
        .unwrap();
    // A stack overflow aborts the process; a panic drops the sender; a hang times out.
    let mut finished = Vec::new();
    loop {
        match wait.recv_timeout(TIME_LIMIT) {
            Ok((name, elapsed)) => {
                assert!(elapsed < TIME_LIMIT, "{name} took {elapsed:?}");
                finished.push((name, elapsed));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                panic!("a case took more than {TIME_LIMIT:?} after {finished:?}")
            }
        }
    }
    assert!(!finished.is_empty());
    eprintln!("{finished:?}");
}

#[test]
fn v5_worst_case_runs_compile_on_a_small_stack_within_the_time_limit() {
    use ResolvedInstructionLanguage::{En, Ja};
    let center_ja = "「中心」（横1/3〜2/3、縦1/3〜2/3）に";
    let center_en = r#"at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3) "#;
    let cases = vec![
        (
            "ja thin x5000",
            format!("{}円を置く。", "細い".repeat(5000)),
            Ja,
        ),
        (
            "ja diameter x3000",
            format!("{}円を置く。", "直径0.1の".repeat(3000)),
            Ja,
        ),
        (
            "ja quoted placement x300",
            format!("{}円を置く。", center_ja.repeat(300)),
            Ja,
        ),
        (
            "en thin x5000",
            format!("place one {}circle.", "thin ".repeat(5000)),
            En,
        ),
        (
            "en diameter x3000",
            format!("place one circle {}.", "diameter 0.1 ".repeat(3000)),
            En,
        ),
        (
            "en quoted placement x300",
            format!("place one circle {}.", center_en.repeat(300)),
            En,
        ),
    ]
    .into_iter()
    .map(|(name, source, language)| (name.to_owned(), source, language))
    .collect();
    compile_all_on_a_small_stack(cases);
}

/// One Japanese sentence of quoted placements grew about 7 times for twice the size (111 s at
/// 28,800 bytes in a debug build, 2026-12-19) because the relation/reference evidence of one
/// clause was built with a cost that grew with the cube of its atoms. At this size it must
/// finish well inside the limit, as must one sentence of numeric dimensions.
#[test]
fn one_japanese_sentence_of_twenty_nine_thousand_bytes_compiles_within_the_time_limit() {
    use ResolvedInstructionLanguage::Ja;
    fn fill(unit: &str, tail: &str, bytes: usize) -> String {
        let mut source = String::new();
        while source.len() + tail.len() + unit.len() <= bytes {
            source.push_str(unit);
        }
        source.push_str(tail);
        source
    }
    let center_ja = "「中心」（横1/3〜2/3、縦1/3〜2/3）に";
    let cases = vec![
        (
            "ja quoted placements, 28,800 bytes".to_owned(),
            fill(center_ja, "円を置く。", 28_800),
            Ja,
        ),
        (
            "ja diameters, 28,800 bytes".to_owned(),
            fill("直径0.1の", "円を置く。", 28_800),
            Ja,
        ),
    ];
    compile_all_on_a_small_stack(cases);
}

/// The measured cost of the shapes at 100,000 bytes, on a debug build (`--ignored`, 2026-12-19,
/// after the evidence of one clause stopped holding a list per marker): many sentences under 1 s;
/// one sentence of `細い` or `thin ` under 0.5 s; one English sentence of diameters about 1 s; one
/// Japanese sentence of quoted placements about 3 s; one Japanese sentence of `直径0.1の` about
/// 9 s (about 4 times for twice the size: the relation/reference evidence still checks each
/// marker against its whole clause). Before the fix the sentence of quoted placements did not
/// finish in minutes and used gigabytes.
#[test]
#[ignore = "measures a 100,000-byte DDL; run with --ignored"]
fn a_direct_ddl_of_one_hundred_thousand_bytes_compiles_in_time() {
    // The size the Server accepts for a direct DDL (`api_core/routers/render.py`).
    const BYTES: usize = 100_000;
    fn fill(unit: &str, tail: &str, bytes: usize) -> String {
        let mut source = String::new();
        while source.len() + tail.len() + unit.len() <= bytes {
            source.push_str(unit);
        }
        source.push_str(tail);
        source
    }
    use ResolvedInstructionLanguage::{En, Ja};
    let sentence_ja = "画面の横0.3〜0.7、縦0.3〜0.7の範囲に、直径0.1の細い赤い円を1個置く。\n";
    let sentence_en = "Place one thin red circle diameter 0.1 in the range horizontal 0.3 to 0.7, vertical 0.3 to 0.7.\n";
    let center_ja = "「中心」（横1/3〜2/3、縦1/3〜2/3）に";
    let center_en = r#"at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3) "#;
    let cases = [
        ("ja many sentences", fill(sentence_ja, "", BYTES), Ja),
        ("en many sentences", fill(sentence_en, "", BYTES), En),
        (
            "ja one sentence of thin words",
            fill("細い", "円を置く。", BYTES),
            Ja,
        ),
        (
            "ja one sentence of diameters",
            fill("直径0.1の", "円を置く。", BYTES),
            Ja,
        ),
        (
            "en one sentence of thin words",
            fill("thin ", "circle.", BYTES),
            En,
        ),
        (
            "en one sentence of diameters",
            fill("diameter 0.1 ", "circle.", BYTES),
            En,
        ),
        (
            "en one sentence of quoted placements",
            fill(center_en, "circle.", BYTES),
            En,
        ),
        (
            "ja one sentence of quoted placements",
            fill(center_ja, "円を置く。", BYTES),
            Ja,
        ),
    ];
    let mut measured = Vec::new();
    for (name, source, language) in cases {
        assert!(source.len() <= BYTES, "{name}");
        let (done, wait) = mpsc::channel();
        let start = Instant::now();
        thread::Builder::new()
            .stack_size(SMALL_STACK)
            .spawn(move || {
                let marks = compile(&source, language);
                let _ = done.send(marks);
            })
            .unwrap();
        let Ok(marks) = wait.recv_timeout(MEASURE_LIMIT) else {
            panic!("{name} took more than {MEASURE_LIMIT:?} (after {measured:?})");
        };
        let elapsed = start.elapsed();
        eprintln!("{name}: {elapsed:?} ({marks} instructions)");
        measured.push((name, elapsed));
    }
}
