//! A word is a member alongside a shape. The sequence and the word own
//! separate quantities, even when the word accepts an integer parameter.
mod common;

use inku_ddl::{
    CompilerResourceExecutionResult, MacroDefinition, MacroExpansionLimits, MacroLock,
    NormalizedDdlDocument,
    ResolvedInstructionLanguage::{En, Ja},
    ScoreErrorPolicy, ScoreLoweringContext, bind_macro_parameters,
};
use inku_score::{Color, Primitive, Score};
use serde_json::Value;

fn compile(source: &str) -> (CompilerResourceExecutionResult, Vec<String>) {
    let package: Value = serde_json::from_str(include_str!(
        "../../../../docs/plugins/akikusa-nihonga/package.json"
    ))
    .unwrap();
    let definitions: Vec<_> = package["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| MacroDefinition::from_json(&word["definition"].to_string()).unwrap())
        .collect();
    let locks = definitions
        .iter()
        .map(|word| {
            let id = word.identity().unwrap();
            MacroLock::new(
                id.qualified_name(),
                id.version(),
                format!("sha256:{}", id.full_digest_hex()),
            )
            .unwrap()
            .with_aliases(word.alias_qualified_names())
            .unwrap()
        })
        .collect();
    let doc = NormalizedDdlDocument::new(source, if source.is_ascii() { En } else { Ja }, locks)
        .unwrap()
        .with_definition_names(&definitions);
    let arguments = bind_macro_parameters(&doc, &definitions)
        .unwrap()
        .complete
        .into_iter()
        .flat_map(|word| word.parameters)
        .map(|arg| arg.source_surface)
        .collect();
    let result = common::compile_ddl_to_score(
        doc,
        &definitions,
        Some(37),
        MacroExpansionLimits {
            max_invocations: 64,
            max_depth: 16,
            max_evaluation_steps: 8192,
            max_nodes_per_invocation: 512,
            max_total_nodes: 1024,
        },
        ScoreLoweringContext::resolve_with_palette(
            "square",
            Color::White,
            inku_score::ResolvedPaletteContext::new(
                inku_score::ResolvedPaletteColor::new(Color::White, [255; 3], 1.),
                inku_score::ResolvedPaletteColor::new(Color::Black, [0; 3], 0.),
                inku_score::ResolvedPaletteColor::new(Color::White, [255; 3], 1.),
            ),
        )
        .unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
    );
    (result, arguments)
}

fn cycle(score: &Score) {
    assert_eq!(score.placement_groups.len(), 1);
    let group = &score.placement_groups[0];
    assert_eq!(group.members.len(), 2);
    assert_eq!(group.cycle_members.as_ref().unwrap().occurrence_count, 8);
}

#[test]
fn a_color_on_either_side_of_a_word_belongs_to_its_member() {
    for (line, circle) in [
        (
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、｛葦｝と赤い円を交互に8個並べる。",
            1,
        ),
        (
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、赤い円と｛葦｝を交互に8個並べる。",
            0,
        ),
        (
            "From horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, line up 8, alternating a {reeds} with a red circle.",
            1,
        ),
        (
            "From horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, line up 8, alternating a red circle with a {reeds}.",
            0,
        ),
        (
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、幅0.05、高さ0.2の｛葦｝・直径0.05の赤い円の順に繰り返して、8個並べる。",
            1,
        ),
    ] {
        let (r, _) = compile(line);
        assert!(
            r.upstream_diagnostics().is_empty(),
            "{line}: {:?}",
            r.upstream_diagnostics()
        );
        let score = r.score().unwrap();
        cycle(score);
        assert_eq!(score.instructions.len(), 2);
        assert_eq!(score.instructions[circle].primitive, Primitive::Circle);
        assert_eq!(score.instructions[circle].color, Color::Red);
        assert_eq!(score.instructions[1 - circle].color, Color::Black);
    }
}

#[test]
fn a_braced_right_member_needs_no_separator() {
    for name in ["｛葦｝", "{葦}"] {
        let (r, _) = compile(&format!(
            "画面の横0.5、縦0.5の位置に、円と{name}の組を置く。"
        ));
        let score = r.score().unwrap();
        assert_eq!(
            score.instructions.len(),
            2,
            "{name} {:?} {:?}",
            r.upstream_diagnostics(),
            r.downstream_diagnostics()
        );
        assert_eq!(score.placement_groups[0].members.len(), 2);
        assert!(score.placement_groups[0].cycle_members.is_none());
    }
}

#[test]
fn the_repetition_count_is_not_a_scene_argument() {
    for (phrase, expected) in [
        ("｛すすき｝と円", None),
        ("｛すすき｝と赤い円", None),
        ("｛葦｝と｛すすき｝", None),
        ("5本の｛すすき｝と円", Some("5")),
    ] {
        let (r, args) = compile(&format!(
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、{phrase}を交互に8個並べる。"
        ));
        assert_eq!(args, expected.into_iter().collect::<Vec<_>>(), "{phrase}");
        assert!(
            r.score().is_some(),
            "{phrase} {:?} {:?}",
            r.upstream_diagnostics(),
            r.downstream_diagnostics()
        );
        cycle(r.score().unwrap());
    }
    let (r, args) = compile(
        "From horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, line up 8, alternating a {susuki} with a red circle.",
    );
    assert!(args.is_empty());
    cycle(r.score().unwrap());
    assert_eq!(compile("｛すすき｝を8本置く。").1, ["8"]);
}

#[test]
fn a_color_cycle_still_requires_one_primitive() {
    let (word, _) =
        compile("画面の横0.1、縦0.5から横0.9、縦0.5まで、赤と青を交互にして、｛葦｝を8本並べる。");
    assert!(word.score().is_none());
    assert!(!word.upstream_diagnostics().is_empty());
    let (shape, _) = compile(
        "画面の横0.1、縦0.5から横0.9、縦0.5まで、赤と青を交互にして、直径0.05の円を8個並べる。",
    );
    let row = shape.score().unwrap().instructions[0]
        .arrangement
        .as_ref()
        .unwrap();
    assert_eq!(row.count, 8);
    assert_eq!(row.color_cycle, [Color::Red, Color::Blue]);
}

#[test]
fn unrelated_words_and_unknown_names_do_not_join_other_sentences() {
    for name in ["｛葦｝", "｛知らない名｝"] {
        let (r, _) = compile(&format!("赤い円と青い四角の組を置く。{name}を置く。"));
        let score = r.score().unwrap();
        assert_eq!(score.placement_groups[0].members.len(), 2);
        assert_eq!(score.instructions[0].color, Color::Red);
        assert_eq!(score.instructions[1].color, Color::Blue);
    }
    let (unknown, _) = compile("画面の横0.5、縦0.5の位置に、円と｛知らない名｝の組を置く。");
    assert!(unknown.score().is_none());
    assert!(!unknown.upstream_diagnostics().is_empty());
}

#[test]
fn the_row_count_can_precede_or_follow_the_alternating_marker() {
    for (phrase, count, expected) in [
        ("｛すすき｝と円を7個交互に", 7, None),
        ("円と｛すすき｝を6個、交互に", 6, None),
        ("円と5本の｛すすき｝を6個交互に", 6, Some("5")),
        ("｛すすき｝と円を交互に7個", 7, None),
        ("｛葦｝と赤い円を6個交互に", 6, None),
    ] {
        let (r, args) = compile(&format!(
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、{phrase}並べる。"
        ));
        let score = r.score().unwrap();
        let group = &score.placement_groups[0];
        assert_eq!(group.members.len(), 2, "{phrase}");
        assert_eq!(
            group.cycle_members.as_ref().unwrap().occurrence_count,
            count,
            "{phrase}"
        );
        assert_eq!(args, expected.into_iter().collect::<Vec<_>>(), "{phrase}");
        assert!(r.upstream_diagnostics().is_empty(), "{phrase}");
    }
}
#[test]
fn a_counted_group_reserves_the_count_even_for_a_scene_word() {
    for word in ["｛すすき｝", "｛葦｝"] {
        let mut scores = Vec::new();
        for repeat in ["", "順に繰り返して、"] {
            let line = format!("{word}と円の組を{repeat}20個散らす。");
            let (result, args) = compile(&line);
            assert!(args.is_empty());
            assert!(result.upstream_diagnostics().is_empty());
            assert!(result.downstream_diagnostics().is_empty());
            let score = result.score().unwrap();
            let group = &score.placement_groups[0];
            assert_eq!(group.members.len(), 1);
            assert_eq!(group.cycle_members.as_ref().unwrap().occurrence_count, 20);
            scores.push(serde_json::to_vec(score).unwrap());
        }
        assert_eq!(scores[0], scores[1], "{word}");
    }
}

#[test]
fn the_plural_group_count_precedes_an_english_word() {
    for name in ["susuki", "reeds"] {
        let line = format!("Scatter 3 groups of a {{{name}}} and a red circle.");
        let (r, args) = compile(&line);
        assert!(args.is_empty());
        assert!(r.upstream_diagnostics().is_empty());
        let group = &r.score().unwrap().placement_groups[0];
        assert_eq!(group.members.len(), 1);
        assert_eq!(group.cycle_members.as_ref().unwrap().occurrence_count, 3);
    }
}
