//! Legacy query and placement parity for edits of saved A3 ranges.

use inku_ddl::{
    CompletionRangeRecord, CompletionRangeState, MacroExpansionLimits, NormalizedDdlDocument,
    RecordedRange, ResolvedInstructionLanguage, compile_typed_ddl, match_completion_ranges,
    settle_completion_record, written_ranges,
};

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 16,
    max_depth: 16,
    max_evaluation_steps: 1_000,
    max_nodes_per_invocation: 100,
    max_total_nodes: 500,
};

/// Instructions as an approved completion left them: the first sentence is the
/// author's, the second a range the completion wrote.
const COMPLETED: &str =
    "白い四角を置く。右下（横2/3〜1、縦2/3〜1）に橙色の直径0.12の円を十個散らす。";

fn compiled(source: &str, language: ResolvedInstructionLanguage) -> inku_ddl::TypedDdlCompilation {
    compile_typed_ddl(
        NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        &[],
        None,
        LIMITS,
    )
}

/// The record a completion leaves: every range with words it wrote.
fn record_of(source: &str, language: ResolvedInstructionLanguage) -> CompletionRangeRecord {
    CompletionRangeRecord {
        ranges: written_ranges(&compiled(source, language))
            .iter()
            .map(RecordedRange::from)
            .collect(),
    }
}

fn states(
    source: &str,
    language: ResolvedInstructionLanguage,
    record: &CompletionRangeRecord,
) -> Vec<(String, CompletionRangeState)> {
    match_completion_ranges(&written_ranges(&compiled(source, language)), record)
        .into_iter()
        .map(|found| (found.range.words, found.state))
        .collect()
}

fn assert_placement_parity(
    source: &str,
    lang: ResolvedInstructionLanguage,
    record: &CompletionRangeRecord,
) {
    let compilation = compiled(source, lang);
    let old = match_completion_ranges(&written_ranges(&compilation), record);
    let new = inku_ddl::placement_record::PlacementRecord::resolve(
        &compilation.document,
        None,
        Some(record),
    );
    let expected = old
        .iter()
        .map(|m| match m.state {
            CompletionRangeState::Completed => "placed",
            state => state.as_str(),
        })
        .collect::<Vec<_>>();
    let actual = new
        .matches
        .iter()
        .filter(|m| m.index.is_some())
        .map(|m| m.state)
        .collect::<Vec<_>>();
    assert_eq!(actual, expected, "{source}");
    assert_eq!(
        new.settle()
            .unwrap_or_else(|| inku_ddl::placement_record::from_legacy(
                &CompletionRangeRecord::default()
            )),
        inku_ddl::placement_record::from_legacy(&settle_completion_record(&compilation, record)),
        "{source}"
    );
}

/// T1: each edit of a recorded range stands as the author made it, including a
/// range the hosts renamed after its numbers were retyped.
#[test]
fn each_edited_range_stands_against_the_record() {
    use CompletionRangeState::{Completed, NumbersChanged, WordsChanged};
    let ja = ResolvedInstructionLanguage::Ja;
    let record = record_of(COMPLETED, ja);
    assert_eq!(record.ranges.len(), 1, "{record:?}");
    assert_eq!(record.ranges[0].words, "右下");
    assert!(record.ranges[0].sentence.contains('\u{FFFC}'));
    assert!(
        record.ranges[0]
            .sentence
            .contains("橙色の直径0.12の円を十個散らす")
    );
    let mut mismatches = Vec::new();
    for (edited, expected) in [
        (COMPLETED.to_owned(), vec![("右下", Completed)]),
        (
            COMPLETED.replace("横2/3〜1", "横1〜2/3"),
            vec![("右下", NumbersChanged)],
        ),
        (
            COMPLETED.replace("横2/3〜1", "横2/3〜2/3"),
            vec![("右下", NumbersChanged)],
        ),
        (
            COMPLETED.replace("横2/3〜1", "横2/3〜1.5"),
            vec![("右下", NumbersChanged)],
        ),
        (
            COMPLETED.replace("右下", "左上"),
            vec![("左上", WordsChanged)],
        ),
        (
            COMPLETED.replace("横2/3〜1", "横1/2〜1"),
            vec![("右下", NumbersChanged)],
        ),
        // The hosts rename a range whose numbers the author retyped.
        (
            COMPLETED.replace("右下（横2/3〜1", "指定の範囲（横1/2〜1"),
            vec![("指定の範囲", NumbersChanged)],
        ),
        // Another word of the sentence changed too.
        (
            COMPLETED.replace("右下", "左上").replace("十個", "五個"),
            vec![("左上", WordsChanged)],
        ),
        (
            COMPLETED
                .replace("横2/3〜1", "横1/2〜1")
                .replace("十個", "五個"),
            vec![("右下", NumbersChanged)],
        ),
        // Words, numbers and the sentence all changed: the author's own range.
        (
            COMPLETED
                .replace("右下（横2/3〜1、縦2/3〜1）", "左上（横0〜1/3、縦0〜1/3）")
                .replace("十個", "五個"),
            vec![],
        ),
        (
            COMPLETED.replace("右下（横2/3〜1、縦2/3〜1）に", "下に"),
            vec![],
        ),
    ] {
        assert_placement_parity(&edited, ja, &record);
        let actual = states(&edited, ja, &record);
        let expected = expected
            .into_iter()
            .map(|(words, state)| (words.to_owned(), state))
            .collect::<Vec<_>>();
        if actual != expected {
            mismatches.push(format!("{edited}: {actual:?} != {expected:?}"));
        }
    }
    let en = ResolvedInstructionLanguage::En;
    let english = "scatter ten small orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).";
    let english_record = record_of(english, en);
    assert_placement_parity(
        &english.replace("the bottom right", "the top left"),
        en,
        &english_record,
    );
    let actual = states(
        &english.replace("the bottom right", "the top left"),
        en,
        &english_record,
    );
    if actual != vec![("the top left".to_owned(), WordsChanged)] {
        mismatches.push(format!("{english}: {actual:?}"));
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

/// T1: a commit keeps only the recorded ranges the instructions still have, each
/// with the sentence it is in now and the words and numbers it was written with.
#[test]
fn a_commit_keeps_the_recorded_ranges_still_written() {
    let ja = ResolvedInstructionLanguage::Ja;
    let record = record_of(COMPLETED, ja);
    let edited = COMPLETED.replace("右下", "左上").replace("十個", "五個");
    let settled = settle_completion_record(&compiled(&edited, ja), &record);
    assert_eq!(settled.ranges.len(), 1);
    assert_eq!(settled.ranges[0].words, "右下");
    assert_eq!(settled.ranges[0].horizontal, record.ranges[0].horizontal);
    assert!(settled.ranges[0].sentence.contains("五個"));
    let removed = COMPLETED.replace("右下（横2/3〜1、縦2/3〜1）に", "下に");
    assert!(settle_completion_record(&compiled(&removed, ja), &record).is_empty());
}
