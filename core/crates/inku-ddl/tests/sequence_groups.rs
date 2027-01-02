//! How an ordered sequence that names groups is split into its entries.
mod common;

use inku_ddl::{
    CompilerResourceExecutionResult, MacroExpansionLimits, NormalizedDdlDocument,
    ResolvedInstructionLanguage::{En, Ja},
    ScoreErrorPolicy, ScoreLoweringContext,
};
use inku_score::{Color, Instruction, Primitive, Score};

fn compile(source: &str) -> CompilerResourceExecutionResult {
    let language = if source.is_ascii() { En } else { Ja };
    common::compile_ddl_to_score(
        NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        &[],
        Some(19),
        MacroExpansionLimits {
            max_invocations: 16,
            max_depth: 16,
            max_evaluation_steps: 1_000,
            max_nodes_per_invocation: 100,
            max_total_nodes: 500,
        },
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
    )
}

fn letter(instruction: &Instruction) -> char {
    match (instruction.primitive, instruction.color) {
        (Primitive::Square, Color::Green) => 'A',
        (Primitive::Circle, Color::Red) => 'B',
        (Primitive::Square, Color::Blue) => 'C',
        (Primitive::Circle, Color::Yellow) => 'D',
        (Primitive::Square, Color::Black) => 'E',
        other => panic!("unexpected shape {other:?}"),
    }
}

/// `A|BC` for a cycle of A and then the group of B and C, with its count.
fn entries(score: &Score) -> (String, usize) {
    assert_eq!(score.placement_groups.len(), 1);
    let group = &score.placement_groups[0];
    let entries = group
        .members
        .iter()
        .map(|member| {
            score.instructions[member.start..member.end]
                .iter()
                .map(letter)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("|");
    let count = group.cycle_members.as_ref().unwrap().occurrence_count;
    (entries, count as usize)
}

fn japanese(list: &str) -> String {
    let list = list
        .replace('A', "一辺0.1の緑の四角")
        .replace('B', "直径0.1の赤い円")
        .replace('C', "一辺0.1の青の四角")
        .replace('D', "直径0.1の黄の円")
        .replace('E', "一辺0.1の黒の四角");
    format!("画面の横0〜1、縦0〜1の範囲に、{list}")
}

fn english(list: &str) -> String {
    let list = list
        .replace('A', "a green square")
        .replace('B', "a red circle")
        .replace('C', "a blue square")
        .replace('D', "a yellow circle")
        .replace('E', "a black square");
    format!("In the range horizontal 0 to 1, vertical 0 to 1, tile 12, repeating {list} in order.")
}

fn assert_entries(source: &str, expected: &str, count: usize) {
    let result = compile(source);
    assert!(
        result.upstream_diagnostics().is_empty(),
        "{source}: {:?}",
        result.upstream_diagnostics()
    );
    assert_eq!(
        entries(result.score().expect(source)),
        (expected.to_owned(), count),
        "{source}"
    );
}

fn assert_unreadable(source: &str) {
    let result = compile(source);
    assert!(
        result
            .upstream_diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.reason == "invalid_sequence_unit_syntax"),
        "{source}: {:?}",
        result.upstream_diagnostics()
    );
    assert!(
        result.score().is_none_or(|score| score
            .placement_groups
            .iter()
            .all(|group| group.cycle_members.is_none())),
        "{source}"
    );
}

#[test]
fn japanese_entries_are_split_at_every_group() {
    for (list, expected) in [
        ("A・BとCの組・DとEの組", "A|BC|DE"),
        ("AとBの組・CとDの組", "AB|CD"),
        ("AとBの組と、CとDの組", "AB|CD"),
        ("AとBの組、CとDの組", "AB|CD"),
        ("AとBの組とCとDの組", "AB|CD"),
        ("A・BとCの組", "A|BC"),
        ("A・B・CとDの組", "A|B|CD"),
        ("AとBの組とC", "AB|C"),
        ("AとBの組・C・D", "AB|C|D"),
        ("A・Bの組・C", "AB|C"),
        ("A・B・Cの組", "ABC"),
        ("AとBと Cの組・D", "ABC|D"),
        ("AとBの組", "AB"),
        ("A・BとC", "A|B|C"),
    ] {
        let source = japanese(&format!("{list}の順に繰り返して、12個敷き詰める。"));
        assert_entries(&source, expected, 12);
    }
}

#[test]
fn english_entries_are_split_at_every_group() {
    for (list, expected) in [
        ("A, B, and a group of C and D", "A|B|CD"),
        ("A and a group of B and C", "A|BC"),
        ("A, a group of B and C, and a group of D and E", "A|BC|DE"),
        ("a group of A and B, and a group of C and D", "AB|CD"),
        ("a group of A and B and a group of C and D", "AB|CD"),
        ("a group of A and B, and C", "AB|C"),
        ("a group of A and B, C", "AB|C"),
        ("a group of A and B and C, and D", "ABC|D"),
        ("a group of A and B and C", "ABC"),
        ("a group of A, B, and C", "ABC"),
        ("a group of A and B", "AB"),
        ("A, B, and C", "A|B|C"),
        ("a group of A and B with C", "AB|C"),
        ("a group of A and B with a group of C and D", "AB|CD"),
        ("a group of A, B, and C with D", "ABC|D"),
        ("a group of A and B with C and D", "AB|CD"),
    ] {
        assert_entries(&english(list), expected, 12);
    }
}

#[test]
fn a_dot_inside_the_words_of_a_shape_does_not_split() {
    // The color words hold a `・`; the entries are still the two groups.
    let result = compile(&japanese(
        "赤・青の四角とBの組・CとDの組の順に繰り返して、12個敷き詰める。",
    ));
    assert!(
        result
            .upstream_diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.reason != "invalid_sequence_unit_syntax"),
        "{:?}",
        result.upstream_diagnostics()
    );
}

#[test]
fn a_split_that_is_not_certain_is_unreadable() {
    for list in [
        "AとB・Cの組",
        "A・Bの組・Cの組",
        "AとB・CとDの組・Eの組",
        "AとBの組C",
    ] {
        assert_unreadable(&japanese(&format!(
            "{list}の順に繰り返して、12個敷き詰める。"
        )));
    }
    assert_unreadable(&english("a group of A, and a group of B and C"));
}

#[test]
fn a_count_on_one_entry_is_not_the_count_of_the_sequence() {
    for list in [
        "AとBの組を3個・Cの順に繰り返して",
        "C・AとBの組を3個の順に繰り返して",
        "Bを3個・Cの順に繰り返して",
        "C・Bを3個の順に繰り返して",
        "C・3個のBの順に繰り返して",
        "3個のB・Cの順に繰り返して",
    ] {
        assert_unreadable(&japanese(&format!("{list}敷き詰める。")));
    }
    for list in [
        "3 red circles and C",
        "C and 3 red circles",
        "3 groups of A and B, and C",
        "3 groups of A and B with C",
    ] {
        assert_unreadable(&english(list).replace("tile 12,", "tile,"));
    }
    // A count for the whole sequence, or for its only group, still reads.
    assert_entries(&japanese("B・Cを12個順に繰り返して敷き詰める。"), "B|C", 12);
    assert_entries(
        &japanese("AとBの組を3個の順に繰り返して敷き詰める。"),
        "AB",
        3,
    );
    assert_entries(
        &english("3 groups of A and B").replace("tile 12,", "tile,"),
        "AB",
        3,
    );
}

#[test]
fn a_counted_group_and_alternation_read_as_before() {
    assert_entries(&japanese("AとBの組を8個散らす。"), "AB", 8);
    assert_entries(
        "In the range horizontal 0 to 1, vertical 0 to 1, line up 12, alternating a group of a green square and a red circle with a group of a blue square and a yellow circle.",
        "AB|CD",
        12,
    );
}

#[test]
fn a_group_on_each_side_of_the_dot_keeps_its_own_colors() {
    let black = "幅0.147、高さ0.147の黒の水彩の薄い塗りの四角";
    let source = format!(
        "「左上の格子」（横0.0〜0.76、縦0.0〜0.76）に、幅0.147、高さ0.147の緑のガッシュの塗りの四角・幅0.147、高さ0.147の緑のガッシュの濃い塗りの四角と{black}の組・幅0.147、高さ0.147の青のガッシュの塗りの四角と{black}の組の順に繰り返して、25個敷き詰める。"
    );
    let result = compile(&source);
    let score = result.score().unwrap();
    let group = &score.placement_groups[0];
    let colors = group
        .members
        .iter()
        .map(|member| {
            score.instructions[member.start..member.end]
                .iter()
                .map(|instruction| instruction.color)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        colors,
        [
            vec![Color::Green],
            vec![Color::Green, Color::Black],
            vec![Color::Blue, Color::Black]
        ]
    );
}
