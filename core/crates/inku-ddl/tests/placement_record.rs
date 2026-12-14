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
            PlacementRecord::resolve(&doc, Some(&r), None).settle().0,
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
        let (record, legacy) = resolved.settle();
        let record = record.unwrap();
        let first = &record["placements"][0];
        assert_eq!(first["kind"], "range");
        assert_eq!(first["by"], "completion");
        assert_eq!(first["numbers"], json!(["0", "1/2", "1/3", "1"]));
        assert!(first.get("reader").is_none());
        assert_eq!(legacy.as_ref().unwrap().ranges[0].words, name);
        let (again, old_again) = PlacementRecord::resolve(&d, Some(&record), None).settle();
        assert_eq!(old_again, legacy);
        assert_eq!(
            PlacementRecord::resolve(&d, None, old_again.as_ref())
                .settle()
                .0,
            again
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
    assert_eq!(resolved.settle(), (None, None));
}
