use inku_ddl::{placement_record::*, *};
use serde_json::{Value, json};
fn doc(s: &str) -> NormalizedDdlDocument {
    NormalizedDdlDocument::new(
        s,
        resolve_instruction_language(s, Some("auto"), "ja").unwrap(),
        vec![],
    )
    .unwrap()
}
fn state(s: &str, r: &Value) -> &'static str {
    PlacementRecord::resolve(&doc(s), Some(r), None).matches[0].state
}
fn bound(s: &str) -> Value {
    PlacementRecord::resolve(&doc(s), None, None)
        .bind(0)
        .unwrap()
}
#[test]
fn four_passes_on_all_kinds() {
    for body in [
        "横0.5、縦1",
        "横0〜0.5、縦0〜1",
        "横0.5、縦0から横1、縦1まで",
    ] {
        let s = format!("「月」（{body}）に、赤い円を1個置く。");
        let r = bound(&s);
        for (words, numbers, shape, want) in [
            ("月", "1/2", "青", "placed"),
            ("星", "0.5", "赤", "words_changed"),
            ("星", "0.4", "赤", "numbers_changed"),
            ("星", "0.5", "青", "words_changed"),
            ("月", "0.4", "青", "numbers_changed"),
            ("星", "0.4", "青", "unrecorded"),
        ] {
            let source = s
                .replace('月', words)
                .replace("0.5", numbers)
                .replace('赤', shape);
            assert_eq!(state(&source, &r), want, "{source}");
        }
    }
}
#[test]
fn unknown_values_survive_and_ties_prefer_the_same_sentence() {
    let a = "「月」（横0、縦1）に、赤い円を1個置く。";
    let b = a.replace('赤', "青");
    let mut r = bound(a);
    let second = bound(&b);
    r["placements"]
        .as_array_mut()
        .unwrap()
        .push(second["placements"][0].clone());
    let doc = doc(&format!("{b}{a}"));
    let resolved = PlacementRecord::resolve(&doc, Some(&r), None);
    assert_eq!(resolved.matches[0].index, Some(1));
    assert_eq!(resolved.matches[1].index, Some(0));
    for k in ["kind", "by", "stage"] {
        let mut r = bound(a);
        r["placements"][0][k] = json!("future");
        r["extension"] = json!({"extra":1});
        assert_eq!(state(a, &r), "unrecorded");
        assert_eq!(
            PlacementRecord::resolve(&doc, Some(&r), None).settle(),
            Some(r)
        );
    }
}
#[test]
fn old_new_old_new_uses_only_one_pair_and_keeps_axes() {
    for (name, source) in [
        (
            "「月『海』」",
            "「月『海』」（横0〜1/2、縦1/3〜1）に、赤い円を1個置く。",
        ),
        (
            "\"moon\"",
            "place one red circle in \"moon\" (horizontal 0 to 0.5, vertical 1/3 to 1).",
        ),
        (
            "“moon”",
            "place one red circle in “moon” (horizontal 0 to 0.5, vertical 1/3 to 1).",
        ),
        ("右下", "右下（横0〜1/2、縦1/3〜1）に、赤い円を1個置く。"),
    ] {
        let d = doc(source);
        let old:CompletionRangeRecord=serde_json::from_value(json!({"schema":"inku.completion-ranges.v1","ranges":[{"words":name,"horizontal":["0","1/2"],"vertical":["1/3","1"],"sentence":"old"}]})).unwrap();
        let resolved = PlacementRecord::resolve(&d, None, Some(&old));
        assert_eq!(resolved.matches[0].state, "placed");
        let record = resolved.settle().unwrap();
        let first = &record["placements"][0];
        assert_eq!(first["kind"], "range");
        assert_eq!(first["by"], "completion");
        assert_eq!(first["numbers"], json!(["0", "1/2", "1/3", "1"]));
        assert!(first.get("reader").is_none());
        assert_eq!(
            PlacementRecord::resolve(&d, Some(&record), None).settle(),
            Some(record.clone())
        );
        assert_eq!(state(source, &record), "placed");
    }
}
#[test]
fn empty_numeric_and_unmatched_entries() {
    let s = "「空」（）に、赤い円を1個置く。画面の横0.5、縦0.5の位置に、青い円を1個置く。";
    let resolved = PlacementRecord::resolve(
        &doc(s),
        Some(&bound("「空」（横0、縦1）に、赤い円を1個置く。")),
        None,
    );
    assert_eq!(resolved.matches.len(), 1);
    assert_eq!(resolved.matches[0].state, "unplaced");
    assert_eq!(resolved.settle(), None);
}

#[test]
fn readable_edits_keep_the_previous_coordinates() {
    for (before, after) in [
        ("横0、縦1", "横1/3、縦1"),
        ("横0、縦0から横1、縦1まで", "横0、縦0から横0、縦0まで"),
        ("横0〜1、縦0〜1", "横1〜0、縦0〜1"),
    ] {
        let source = format!("「月」（{before}）に、赤い円を1個置く。");
        let record = bound(&source);
        let edited = source.replace(before, after);
        let result = PlacementRecord::resolve(&doc(&edited), Some(&record), None);
        assert_eq!(result.matches[0].state, "numbers_changed");
        assert_eq!(result.settle(), Some(record));
    }
}

#[test]
fn m7_empty_words_bind_by_sentence_then_unique_coordinates_and_survive_completion() {
    let source = "Place one red circle at horizontal 0.5, vertical 0.5.";
    let p = &written_with_numbers(&doc(source))[0];
    let old:CompletionRangeRecord=serde_json::from_value(json!({"schema":"inku.completion-ranges.v1","ranges":[{"words":"bottom","horizontal":["0","1"],"vertical":["2/3","1"],"sentence":"other"}]})).unwrap();
    for by in ["law", "composition"] {
        let row = json!({"by":by,"words":"","kind":p.kind,"sentence":p.sentence,"numbers":p.numbers,"refs":[{"sentence":"partner","numbers":["0","1"]}]});
        let r = json!({"schema":SCHEMA,"placements":[row]});
        assert_eq!(state(source, &r), "placed");
        assert_eq!(state(&source.replace("0.5", "0.4"), &r), "numbers_changed");
        let other = source.replace("red", "blue");
        assert_eq!(state(&other, &r), "placed");
        assert_eq!(state(&format!("{other}\n{other}"), &r), "unrecorded");
        let duplicate = json!({"schema":SCHEMA,"placements":[row,row]});
        assert_eq!(state(&other, &duplicate), "unrecorded");
        let mut saved = Some(r.clone());
        for ranges in [&old, &CompletionRangeRecord::default()] {
            append_completions(&mut saved, ranges, None);
            assert_eq!(saved.as_ref().unwrap()["placements"][0], row);
            assert_eq!(state(source, saved.as_ref().unwrap()), "placed");
        }
    }
}

#[test]

fn wordless_records_neither_match_nor_expire() {
    let source = "「月」（横0、縦1）に、赤い円を1個置く。";
    for by in ["law", "composition"] {
        let mut record = bound(source);
        let row = &mut record["placements"][0];
        row["words"] = json!("");
        row["by"] = json!(by);
        row["refs"] = json!(["a"]);
        let result = PlacementRecord::resolve(&doc(source), Some(&record), None);
        assert_eq!(result.matches[0].state, "unrecorded");
        assert_eq!(result.settle(), Some(record));
    }
}

#[test]
fn binding_does_not_settle_other_phrases() {
    let a = "「月」（横0、縦1）に、赤い円を1個置く。";
    let b = "「星」（横1、縦0）に、青い円を1個置く。";
    let mut record = bound(b);
    for name in ["月", "空"] {
        let source = a.replace('月', name);
        let edited = PlacementRecord::resolve(&doc(&source), Some(&record), None)
            .bind(0)
            .unwrap();
        assert_eq!(edited["placements"][0], record["placements"][0]);
        assert_eq!(edited["placements"][1]["words"], name);
        assert_eq!(edited["placements"].as_array().unwrap().len(), 2);
        record = edited;
    }
}

#[test]
fn moves_use_the_shared_printer_and_check_the_printed_shape() {
    let source = doc("「月」（横0〜1、縦0〜1）に、赤い円を1個置く。");
    let phrase = &written(&source)[0];
    let moved = |nums: [&str; 4]| phrase.moved(&source, &nums.map(String::from));
    assert_eq!(
        moved(["１／４", "2/3", "1/7", "０．８"]).unwrap(),
        "「月」（横0.25〜2/3、縦0.142857〜0.8）に、赤い円を1個置く。"
    );
    assert_eq!(
        moved(["1/3", "2/3", "0.333333", "1"]).unwrap(),
        "「月」（横1/3〜2/3、縦0.333333〜1）に、赤い円を1個置く。"
    );
    assert_eq!(moved(["1/999999", "1/999998", "0", "1"]), None);
}

#[test]
fn a_third_binds_and_moves_without_decimal_rounding() {
    let text = "「月」（横1/3、縦0.5）に、赤い円を1個置く。";
    let record = bound(text);
    assert_eq!(state(&text.replace("1/3", "２／６"), &record), "placed");
    let source = doc(text);
    let moved = written(&source)[0]
        .moved(&source, &["2/3".into(), "0.5".into()])
        .unwrap();
    assert_eq!(moved, text.replace("1/3", "2/3"));
    assert_eq!(state(&moved, &record), "numbers_changed");
}

/// `record` is public, so a caller can break its shape after `resolve`. A
/// settle of such a record answers nothing instead of panicking.
#[test]
fn settle_of_a_record_whose_shape_was_broken_answers_nothing() {
    let source = "「月」（横0.5、縦1）に、赤い円を1個置く。";
    for broken in [json!(null), json!({"schema": "x"}), json!([1, 2])] {
        let mut record = PlacementRecord::resolve(&doc(source), None, None);
        record.record = broken.clone();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| record.settle()))
            .unwrap_or_else(|_| panic!("settle panicked on {broken}"));
        assert_eq!(outcome, None, "{broken}");
    }
}

#[test]
fn paths_move_without_a_quoted_name_or_a_record() {
    for source in [
        "右の内側（横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで）に、白い点を4つ並べる。",
        "横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで、白い点を4つ並べる。",
        "Line up 4 white points on bend (from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2 to horizontal 0.8, vertical 0.4).",
    ] {
        let doc = doc(source);
        let record = PlacementRecord::resolve(&doc, None, None);
        let path = &record.phrases[0];
        assert_eq!(path.kind, "path");
        let moved = path
            .moved(
                &doc,
                &["0.3", "0.3", "0.9", "0.3", "0.9", "0.5"].map(String::from),
            )
            .unwrap();
        assert_eq!(
            moved,
            source
                .replace("0.2", "0.3")
                .replace("0.8", "0.9")
                .replace("0.4", "0.5")
        );
    }
}
