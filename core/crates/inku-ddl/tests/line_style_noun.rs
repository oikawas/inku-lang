//! 点線, 破線 and 実線 written as the thing drawn (DDL 42): in a sentence that
//! names no shape, 「点線を引く」 is read as 「点線の線を引く」.

use inku_ddl::{
    ClauseAtom, MacroExpansionLimits, NeutralTokenKind, NormalizedDdlDocument,
    ResolvedInstructionLanguage, ScoreErrorPolicy, ScoreLoweringContext,
    compile_ddl_to_score_with_resources, parse_clause_stream, parse_neutral_lexemes,
};
use inku_score::{
    Color, HardResourcePolicy, OperationalResourceBudget, ResolvedPaletteColor,
    ResolvedPaletteContext, ResourceBudget, ResourceDemand,
};
use serde_json::Value;

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 8,
    max_depth: 8,
    max_evaluation_steps: 128,
    max_nodes_per_invocation: 32,
    max_total_nodes: 64,
};

fn document(source: &str) -> NormalizedDdlDocument {
    NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new()).unwrap()
}

/// The instructions of a source and whether it was read without a diagnostic.
fn drawn(source: &str) -> (Vec<Value>, bool) {
    let budget = ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: 400,
            primitive_marks: 400,
            object_templates: 64,
            maximum_per_template_primitive_marks: 240,
            maximum_resolved_count: 2000,
            template_nodes: 512,
            anchor_instances: 400,
            transform_instances: 400,
            placement_instances: 400,
            fill_instances: 400,
        },
    };
    let result = compile_ddl_to_score_with_resources(
        document(source),
        &[],
        Some(19),
        LIMITS,
        ScoreLoweringContext::resolve_with_palette(
            "square",
            Color::White,
            ResolvedPaletteContext::new(
                ResolvedPaletteColor::new(Color::White, [255; 3], 1.0),
                ResolvedPaletteColor::new(Color::Black, [0; 3], 0.0),
                ResolvedPaletteColor::new(Color::White, [255; 3], 1.0),
            ),
        )
        .unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        HardResourcePolicy {
            identity: "line-style-noun-test.v1".into(),
            budget,
        },
        OperationalResourceBudget(budget),
    );
    let score = result
        .score()
        .map(|score| serde_json::to_value(&score.instructions).unwrap());
    (
        score.map_or_else(Vec::new, |value| value.as_array().unwrap().clone()),
        result.upstream_diagnostics().is_empty() && result.downstream_diagnostics().is_empty(),
    )
}

#[test]
fn a_line_style_alone_is_the_line_it_names() {
    for (noun, written_out) in [
        ("点線を引く。", "点線の線を引く。"),
        ("破線を引く。", "破線の線を引く。"),
        ("実線を1本引く。", "実線の線を1本引く。"),
        ("点線を三本引く。", "点線の線を三本引く。"),
        ("点線を引く", "点線の線を引く"),
        ("赤い太い点線を3本引く。", "赤い太い点線の線を3本引く。"),
        ("鉛筆で点線を引く。", "鉛筆で点線の線を引く。"),
        ("製図ペンの破線を引く。", "製図ペンの破線の線を引く。"),
        (
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、黒の点線を1本引く。",
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、黒の点線の線を1本引く。",
        ),
        (
            "「点線の道」（横0〜1、縦0.4〜0.6）に、長さ0.2の点線を9本散らす。",
            "「点線の道」（横0〜1、縦0.4〜0.6）に、長さ0.2の点線の線を9本散らす。",
        ),
        (
            "点線と破線を交互に6本並べる。",
            "点線の線と破線の線を交互に6本並べる。",
        ),
    ] {
        let (instructions, clean) = drawn(noun);
        assert!(
            clean && !instructions.is_empty(),
            "{noun}: {instructions:?}"
        );
        assert_eq!(drawn(written_out), (instructions, true), "{noun}");
    }
}

#[test]
fn the_word_stays_whole_and_only_its_sentence_gains_a_line() {
    // One word for the lexer, and so for the words a screen colors.
    let source = "点線を引く。";
    let words = parse_neutral_lexemes(&document(source)).tokens;
    assert_eq!(words[0].surface, "点線");
    assert!(matches!(
        &words[0].kind,
        NeutralTokenKind::SaijikiWord { category_key, .. } if category_key == "tsuranari"
    ));

    let shapes = |source: &str| {
        parse_clause_stream(&document(source))
            .unwrap()
            .clauses
            .iter()
            .flat_map(|clause| &clause.atoms)
            .filter_map(|atom| match atom {
                ClauseAtom::CoreRole(term) if term.category_key == "katachi" => {
                    Some(source[term.span.start_byte..term.span.end_byte].to_owned())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(shapes(source), ["線"]);
    // A sentence that names a shape, or writes the style as anything but a
    // noun, keeps its reading.
    for (source, named) in [
        ("点線の線を引く。", vec!["線"]),
        ("点線で線を引く。", vec!["線"]),
        ("点線と円を並べる。", vec!["円"]),
        ("実線と破線を交互にして、線を五本並べる。", vec!["線"]),
        (
            "「点線の道」（横0〜1、縦0.4〜0.6）に、黒の円を3個散らす。",
            vec!["円"],
        ),
        ("点線の上に置く。", vec![]),
        ("点線で引く。", vec![]),
        ("赤を引く。", vec![]),
    ] {
        assert_eq!(shapes(source), named, "{source}");
    }
    // Another sentence's shape does not take the line away.
    assert_eq!(shapes("円を置く。\n点線を引く。"), ["円", "線"]);
}
