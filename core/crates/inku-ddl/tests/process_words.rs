//! Process words (こうてい: 削り跡・塗り残し・重ね描き, scraped・reserved・restated;
//! the aspect tool, DDL 32). One word says how a mark's making shows, and the
//! lowerer carries it to the Score's `process` (Score 0.25.0). 削り跡 and
//! 重ね描き go on any mark; 塗り残し goes on a closed shape only. Elsewhere only
//! the word is left out, with its own reason, and the rest of the sentence
//! lowers as it does without it. Two words on one mark conflict, and both are
//! left out. A score with no process word is written as before.

use inku_ddl::{
    MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage, ScoreErrorPolicy,
    ScoreFieldGap, ScoreLoweringContext, ScoreLoweringOutcome, compile_ddl_to_score_with_resources,
};
use inku_score::{
    Color, HardResourcePolicy, Instruction, OperationalResourceBudget, Primitive, Process,
    ResourceBudget, ResourceDemand, Score, ScoreEdition,
};

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 8,
    max_depth: 8,
    max_evaluation_steps: 64,
    max_nodes_per_invocation: 32,
    max_total_nodes: 64,
};

const JA: ResolvedInstructionLanguage = ResolvedInstructionLanguage::Ja;
const EN: ResolvedInstructionLanguage = ResolvedInstructionLanguage::En;

fn hard_policy() -> HardResourcePolicy {
    HardResourcePolicy {
        identity: "process-words-test.v1".into(),
        budget: ResourceBudget {
            maximum: ResourceDemand {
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
            },
        },
    }
}

struct Compiled {
    outcome: ScoreLoweringOutcome,
    score: Option<Score>,
    gaps: Vec<ScoreFieldGap>,
    upstream: usize,
}

fn compile(source: &str, language: ResolvedInstructionLanguage) -> Compiled {
    let hard = hard_policy();
    let result = compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        &[],
        Some(1),
        LIMITS,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        hard.clone(),
        OperationalResourceBudget(hard.budget),
    );
    Compiled {
        outcome: result.outcome(),
        score: result.score().cloned(),
        gaps: result
            .downstream_diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.reason.clone())
            .collect(),
        upstream: result.upstream_diagnostics().len(),
    }
}

fn only_instruction<'a>(compiled: &'a Compiled, source: &str) -> &'a Instruction {
    let score = compiled.score.as_ref().expect(source);
    let [instruction] = score.instructions.as_slice() else {
        panic!("{source}: {} instructions", score.instructions.len());
    };
    instruction
}

fn instructions<'a>(compiled: &'a Compiled, source: &str) -> &'a [Instruction] {
    &compiled.score.as_ref().expect(source).instructions
}

/// The three words of the three samples the plan names, in both languages: the
/// Score carries the word as `process`, edition 0.25.0, with nothing left out.
#[test]
fn each_word_reaches_the_score_in_both_languages() {
    for (source, language, primitive, process) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、幅0.4、高さ0.1の削り跡の赤のガッシュの塗りの四角を1個置く。",
            JA,
            Primitive::Square,
            Process::Scraped,
        ),
        (
            "Place one scraped red gouache solid square width 0.4, height 0.1 in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
            Primitive::Square,
            Process::Scraped,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、幅0.09、高さ0.05の塗り残しの楕円を1個置く。",
            JA,
            Primitive::Ellipse,
            Process::Reserved,
        ),
        (
            "Place one reserved ellipse width 0.09, height 0.05 in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
            Primitive::Ellipse,
            Process::Reserved,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、直径0.1の重ね描きの白のガッシュの塗りの円を1個置く。",
            JA,
            Primitive::Circle,
            Process::Restated,
        ),
        (
            "Place one restated white gouache solid circle diameter 0.1 in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
            Primitive::Circle,
            Process::Restated,
        ),
    ] {
        let compiled = compile(source, language);
        assert_eq!(
            compiled.outcome,
            ScoreLoweringOutcome::Complete,
            "{source}: {:?} upstream {}",
            compiled.gaps,
            compiled.upstream
        );
        assert_eq!(compiled.upstream, 0, "{source}");
        assert!(compiled.gaps.is_empty(), "{source}: {:?}", compiled.gaps);
        let instruction = only_instruction(&compiled, source);
        assert_eq!(instruction.primitive, primitive, "{source}");
        assert_eq!(instruction.process, Some(process), "{source}");
        assert_eq!(
            compiled.score.as_ref().unwrap().version,
            ScoreEdition::V0_25.as_str(),
            "{source}"
        );
    }
}

/// 削り跡 and 重ね描き go on a line, an arc and a free line as well; 塗り残し
/// goes on every closed shape: a point, a cloud form and a crescent too.
#[test]
fn the_words_go_where_the_table_says() {
    for (source, language, process) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、削り跡の赤の線を1本引く。",
            JA,
            Process::Scraped,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、重ね描きの赤の弧を1本引く。",
            JA,
            Process::Restated,
        ),
        (
            "Place one scraped red gouache arc in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
            Process::Scraped,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、削り跡の赤の自由線を1本引く。",
            JA,
            Process::Scraped,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの点を1個置く。",
            JA,
            Process::Reserved,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの雲形を1個置く。",
            JA,
            Process::Reserved,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの三日月の赤の弧を1個置く。",
            JA,
            Process::Reserved,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの赤の三角を1個置く。",
            JA,
            Process::Reserved,
        ),
    ] {
        let compiled = compile(source, language);
        assert_eq!(
            compiled.outcome,
            ScoreLoweringOutcome::Complete,
            "{source}: {:?} upstream {}",
            compiled.gaps,
            compiled.upstream
        );
        assert!(compiled.gaps.is_empty(), "{source}: {:?}", compiled.gaps);
        assert_eq!(compiled.upstream, 0, "{source}");
        assert_eq!(
            only_instruction(&compiled, source).process,
            Some(process),
            "{source}"
        );
    }
}

/// 塗り残し on a line, an arc or a free line is turned away: only the word is
/// left out, with its own reason, and the mark is the one the sentence writes
/// without it.
#[test]
fn a_reserved_word_on_a_line_is_left_out_with_its_reason() {
    for (source, without, language) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの赤の線を1本引く。",
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤の線を1本引く。",
            JA,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの赤の弧を1本引く。",
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤の弧を1本引く。",
            JA,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの赤の自由線を1本引く。",
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤の自由線を1本引く。",
            JA,
        ),
        (
            "Place one reserved red gouache line in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            "Place one red gouache line in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
    ] {
        let compiled = compile(source, language);
        let reference = compile(without, language);
        assert_eq!(
            compiled.outcome,
            ScoreLoweringOutcome::CompleteWithOmissions,
            "{source}"
        );
        assert_eq!(
            compiled.gaps,
            vec![ScoreFieldGap::UnsupportedProcess {
                category: "process".into(),
                id: "reserved".into(),
            }],
            "{source}"
        );
        assert_eq!(compiled.upstream, 0, "{source}");
        assert_eq!(
            only_instruction(&compiled, source).process,
            None,
            "{source}"
        );
        assert_eq!(
            instructions(&compiled, source),
            instructions(&reference, without),
            "{source}"
        );
        assert_eq!(
            compiled.score.as_ref().unwrap().version,
            reference.score.as_ref().unwrap().version,
            "{source}"
        );
    }
}

/// One mark takes one process word: two conflict, and both are left out as two
/// words of one class are in きめ. One diagnostic, and the mark is the one the
/// sentence writes without either.
#[test]
fn two_process_words_conflict_and_both_are_left_out() {
    for (source, without, language) in [
        (
            "中心に、削り跡の重ね描きの赤のガッシュの円を1個置く。",
            "中心に、赤のガッシュの円を1個置く。",
            JA,
        ),
        (
            "中心に、削り跡の削り跡の赤のガッシュの円を1個置く。",
            "中心に、赤のガッシュの円を1個置く。",
            JA,
        ),
        (
            "中心に、塗り残しの重ね描きの削り跡の赤のガッシュの円を1個置く。",
            "中心に、赤のガッシュの円を1個置く。",
            JA,
        ),
        (
            "Place one scraped reserved red gouache circle at the center.",
            "Place one red gouache circle at the center.",
            EN,
        ),
    ] {
        let compiled = compile(source, language);
        let reference = compile(without, language);
        assert_eq!(
            compiled.outcome,
            ScoreLoweringOutcome::CompleteWithOmissions,
            "{source}"
        );
        assert_eq!(compiled.upstream, 1, "{source}");
        assert!(compiled.gaps.is_empty(), "{source}: {:?}", compiled.gaps);
        assert_eq!(
            instructions(&compiled, source),
            instructions(&reference, without),
            "{source}"
        );
        assert_eq!(
            compiled.score.as_ref().unwrap().version,
            reference.score.as_ref().unwrap().version,
            "{source}"
        );
    }
}

/// A reserved mark is not drawn, so the sentence needs no color or tool: it
/// compiles whole with neither (no palette is read for it), and with both.
#[test]
fn a_reserved_sentence_needs_no_color_and_takes_one_when_written() {
    for (source, language) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの楕円を1個置く。",
            JA,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、幅0.09、高さ0.05の塗り残しの楕円を1個置く。",
            JA,
        ),
        (
            "Place one reserved ellipse in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの赤のガッシュの楕円を1個置く。",
            JA,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残しの赤のガッシュの塗りの四角を1個置く。",
            JA,
        ),
        (
            "Place one reserved red gouache solid square in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
    ] {
        let compiled = compile(source, language);
        assert_eq!(
            compiled.outcome,
            ScoreLoweringOutcome::Complete,
            "{source}: {:?} upstream {}",
            compiled.gaps,
            compiled.upstream
        );
        assert!(compiled.gaps.is_empty(), "{source}: {:?}", compiled.gaps);
        assert_eq!(compiled.upstream, 0, "{source}");
        assert_eq!(
            only_instruction(&compiled, source).process,
            Some(Process::Reserved),
            "{source}"
        );
    }
    // The other two words still need the color the sentence leaves out.
    for source in [
        "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、削り跡の楕円を1個置く。",
        "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、重ね描きの楕円を1個置く。",
    ] {
        let compiled = compile(source, JA);
        assert_eq!(compiled.outcome, ScoreLoweringOutcome::Stopped, "{source}");
        assert!(
            compiled
                .gaps
                .contains(&ScoreFieldGap::MissingResolvedPaletteContext),
            "{source}"
        );
    }
}

/// A word that sits next to another word is read by its own border: 重ね描き
/// is not 重ねて (the layout of a group) or 重なる (a relation), and the words
/// next to 削り跡 and 塗り残し are not eaten by them.
#[test]
fn the_words_keep_their_borders() {
    // 重ねて still lays a group over itself, with no process.
    let source = "赤い円と青い四角を重ねて置く。";
    let compiled = compile(source, JA);
    assert_eq!(
        compiled.outcome,
        ScoreLoweringOutcome::Complete,
        "{source}: {:?} upstream {}",
        compiled.gaps,
        compiled.upstream
    );
    assert!(
        compiled.gaps.is_empty() && compiled.upstream == 0,
        "{source}"
    );
    assert!(
        instructions(&compiled, source)
            .iter()
            .all(|instruction| instruction.process.is_none()),
        "{source}"
    );
    assert_ne!(
        compiled.score.as_ref().unwrap().version,
        ScoreEdition::V0_25.as_str(),
        "{source}"
    );
    // With 重なる retired, 重ね描き does not imply a relation. The word
    // is the second mark's.
    let source = "赤の円を置く。重ね描きの青の四角を置く。";
    let compiled = compile(source, JA);
    assert_eq!(
        compiled.outcome,
        ScoreLoweringOutcome::Complete,
        "{source}: {:?} upstream {}",
        compiled.gaps,
        compiled.upstream
    );
    assert!(
        compiled.gaps.is_empty() && compiled.upstream == 0,
        "{source}"
    );
    let marks = instructions(&compiled, source);
    assert_eq!(marks.len(), 2, "{source}");
    assert_eq!(marks[0].process, None, "{source}");
    assert_eq!(marks[1].process, Some(Process::Restated), "{source}");
    assert!(marks[1].relation.is_none(), "{source}");
    let source = "赤の円を置く。青の四角を置く。";
    let compiled = compile(source, JA);
    assert!(
        instructions(&compiled, source)
            .iter()
            .all(|instruction| instruction.process.is_none()),
        "{source}"
    );
    // The word reads whole or not at all: a longer or shorter form is not it.
    for (source, language) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、削り跡の跡の赤の円を1個置く。",
            JA,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、塗り残された赤の円を1個置く。",
            JA,
        ),
        (
            "Place one rescraped red gouache circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
        (
            "Place one unreserved red gouache circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
        (
            "Place one restatedcircle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
    ] {
        let compiled = compile(source, language);
        assert!(
            compiled.score.as_ref().is_none_or(|score| score
                .instructions
                .iter()
                .all(|instruction| instruction.process.is_none())),
            "{source}"
        );
        assert_ne!(compiled.outcome, ScoreLoweringOutcome::Complete, "{source}");
    }
    // A comma after the word does not bind it to another word.
    for (source, language) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、削り跡、赤の円を1個置く。",
            JA,
        ),
        (
            "Place one scraped, red gouache circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
    ] {
        let compiled = compile(source, language);
        assert_eq!(
            only_instruction(&compiled, source).process,
            Some(Process::Scraped),
            "{source}"
        );
    }
}

/// A sentence with no process word is lowered as it was: the Score is not
/// written as 0.25.0, and the instruction has no `process` in its JSON.
#[test]
fn a_sentence_without_a_process_word_is_written_as_before() {
    for (source, language) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤のペンの円を1個置く。",
            JA,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤の太いガッシュの点描の四角を1個置く。",
            JA,
        ),
        (
            "Place one red pen circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            EN,
        ),
    ] {
        let compiled = compile(source, language);
        let score = compiled.score.as_ref().expect(source);
        assert_ne!(score.version, ScoreEdition::V0_25.as_str(), "{source}");
        assert!(score.instructions.iter().all(|i| i.process.is_none()));
        let json = serde_json::to_value(&score.instructions).unwrap();
        assert!(!json.to_string().contains("process"), "{source}: {json}");
    }
}

/// A process word on a mark never changes which edition a Score with another
/// newer field needs beyond 0.25.0: it is the newest, and the rest still holds.
#[test]
fn a_score_with_a_process_word_validates_as_0_25() {
    let compiled = compile(
        "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、削り跡の赤の円を1個置く。",
        JA,
    );
    let score = compiled.score.as_ref().unwrap();
    assert!(score.uses_process());
    score
        .validate_schema_edition()
        .expect("a 0.25.0 score holds a process");
}

/// The invisible box of an object type takes no process, and neither does a
/// plugin body: the caller's word is turned away as unbound, and the box is
/// the one the sentence writes without it.
#[test]
fn an_object_type_takes_no_process_word() {
    use inku_ddl::{
        MacroDefinition, MacroLock, compile_ddl_to_score, migrate_macro_definition_from_saijiki_v1,
    };
    use serde_json::{Value, json};

    let package: Value =
        serde_json::from_str(include_str!("fixtures/nature-leaves-2.1-v1.json")).unwrap();
    let mut raw = migrate_macro_definition_from_saijiki_v1(&package["entries"][0]["definition"])
        .unwrap()
        .definition;
    let id = raw["heading"].clone();
    raw.as_object_mut().unwrap().remove("heading");
    raw.as_object_mut().unwrap().remove("aliases");
    raw["schema"] = json!("inku.macro-definition.v2");
    raw["id"] = id;
    raw["names"] = json!({"ja":["若葉"],"en":["young leaves"]});
    raw["kind"] = json!("object");
    raw["aspect"] = json!("1:1");
    raw["parameters"] = json!({});
    raw["body"] = json!([]);
    let object = MacroDefinition::from_json(&raw.to_string()).unwrap();
    let identity = object.identity().unwrap();
    let lock = MacroLock::new(
        identity.qualified_name(),
        identity.version(),
        format!("sha256:{}", identity.full_digest_hex()),
    )
    .unwrap();
    let run = |source: &str| {
        compile_ddl_to_score(
            NormalizedDdlDocument::new(source, JA, vec![lock.clone()]).unwrap(),
            std::slice::from_ref(&object),
            Some(37),
            LIMITS,
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
            ScoreErrorPolicy::OmitAndContinue,
        )
    };
    let written = run("削り跡の｛若葉｝を置く。");
    let plain = run("｛若葉｝を置く。");
    let score = written.score().expect("the box is lowered");
    assert!(!score.uses_process());
    assert_eq!(score.object_templates.len(), 1);
    assert_eq!(
        written.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions
    );
    assert!(
        written
            .downstream_diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.reason == ScoreFieldGap::UnboundMacroCallerMeaning),
        "{:?}",
        written.downstream_diagnostics()
    );
    assert_eq!(score.instructions, plain.score().unwrap().instructions);
    assert_eq!(score.version, plain.score().unwrap().version);
}

/// A restated mark is drawn in several takes, and each take is a mark: the
/// resource count of a saved Score counts them, so the limits on marks hold for
/// what is drawn (P4a). The count of the DDL's plan is the source's own.
#[test]
fn a_restated_mark_counts_as_its_takes_in_the_resource_demand_of_a_saved_score() {
    let demand = |source: &str| {
        let compiled = compile(source, JA);
        let score = compiled.score.expect(source);
        let hard = hard_policy();
        inku_score::finalize_saved_score(&score, &hard, OperationalResourceBudget(hard.budget))
            .unwrap()
            .demand
            .primitive_marks
    };
    let plain = demand("直径0.1の白のガッシュの塗りの円を1個置く。");
    assert_eq!(plain, 1);
    assert_eq!(
        demand("直径0.1の重ね描きの白のガッシュの塗りの円を1個置く。"),
        u64::from(inku_score::RESTATED_TAKES)
    );
    assert_eq!(
        demand("直径0.1の削り跡の白のガッシュの塗りの円を1個置く。"),
        plain
    );
}
