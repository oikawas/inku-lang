//! The color laws painted on a written DDL and printed back into its sentences,
//! as a drawing from a description takes them.

use inku_ddl::ResolvedInstructionLanguage::{self, En, Ja};
use serde_json::{Value, json};

use super::{ColorsContext, ColorsInput, LawsHandoff, apply_colors};
use crate::description_colors::{apply_colors_with_definitions, drawn_layers, plan_of};

const JA_HEAD: &str = "画面比1:1。\n背景を白で埋める。\n";
const EN_HEAD: &str = "Aspect ratio 1:1.\nFill the background with white.\n";

fn compiled(source: &str, language: ResolvedInstructionLanguage) -> inku_score::Score {
    let config = crate::focused_flow::config();
    let document = inku_ddl::NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
    crate::core_boundary::compile_committed(document, &[], &config.compiler)
        .unwrap()
        .score
        .unwrap()
}

/// The source the colors print for one law's answer, or the refusal's code.
fn painted_source(
    source: &str,
    language: ResolvedInstructionLanguage,
    law: &str,
    value: &Value,
) -> Result<String, String> {
    let config = crate::focused_flow::config();
    let fixture: Value =
        serde_json::from_str(include_str!("../../tests/data/laws-port-v1.json")).unwrap();
    let palette: crate::core_boundary::ResolvedPaletteDto =
        serde_json::from_value(fixture["cases"][0]["compiler"]["host"]["palette"].clone()).unwrap();
    let (score, drawn) = drawn_layers(&compiled(source, language));
    let plan = plan_of(source, language)
        .and_then(|plan| plan.drawn(&drawn))
        .unwrap();
    let context = ColorsContext::build_for_test(ColorsInput {
        score: &score,
        printed: &plan.printed,
        handoff: &LawsHandoff::default(),
        palette: &palette,
        canvas_format_id: config.compiler.host.canvas_format_id(),
        seeds: crate::appearance::Seeds::default(),
        error_policy: config.compiler.error_policy,
        description: "a quiet scene",
        plugins: &[],
        limits: crate::laws::ScoreLimits::of(&config.compiler),
    })
    .unwrap();
    let answer = json!({"main_law": law, "laws": {law: value}, "reason": ""});
    let chosen = apply_colors(&answer, &context).map_err(|refusal| refusal.code.to_owned())?;
    let (after, _) = apply_colors_with_definitions(source, &plan, &chosen, language, &[]);
    assert!(
        chosen.compiled_as_chosen(&drawn_layers(&compiled(&after, language)).0),
        "{after}"
    );
    Ok(after)
}

fn kasane(naka: &str, offset: &str) -> Value {
    json!({"targets": [0], "omote": "black", "ura": "red", "naka": naka,
           "kasane_name": "x", "offset": offset})
}

/// Each case's sentences after C7, without the head's two.
fn layered(source: &str, language: ResolvedInstructionLanguage, value: &Value) -> Vec<String> {
    painted_source(source, language, "C7", value)
        .unwrap()
        .lines()
        .skip(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_kasane_under_a_numeric_point_is_shifted_from_that_point() {
    let circle = format!("{JA_HEAD}画面の横0.3、縦0.7の位置に、直径0.25の黒の塗りの円を1個置く。");
    let lines = layered(&circle, Ja, &kasane("none", "medium"));
    assert_eq!(lines.len(), 2);
    assert!(
        lines[0].contains("横0.316、縦0.716") && lines[0].contains('赤'),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("横0.3、縦0.7") && lines[1].contains('黒'),
        "{lines:?}"
    );

    let square = format!(
        "{EN_HEAD}Place one black flat square side length 0.2 at horizontal 0.7, vertical 0.25."
    );
    let lines = layered(&square, En, &kasane("yellow", "medium"));
    assert_eq!(lines.len(), 3);
    assert!(
        lines[0].contains("horizontal 0.716, vertical 0.266"),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("horizontal 0.708, vertical 0.258"),
        "{lines:?}"
    );
    assert!(
        lines[2].contains("horizontal 0.7, vertical 0.25"),
        "{lines:?}"
    );
}

#[test]
fn a_kasane_at_the_papers_edge_is_shifted_inward() {
    let corner = format!("{JA_HEAD}画面の横1、縦1の位置に、直径0.4の黒の塗りの円を1個置く。");
    let lines = layered(&corner, Ja, &kasane("yellow", "medium"));
    assert!(lines[0].contains("横0.984、縦0.984"), "{lines:?}");
    // The middle color lies on the same side as the lowest.
    assert!(lines[1].contains("横0.992、縦0.992"), "{lines:?}");

    // Only the side with no room turns: right of 0.99, and down of 0.5.
    let edge = format!("{JA_HEAD}画面の横0.99、縦0.5の位置に、直径0.3の黒の塗りの円を1個置く。");
    let lines = layered(&edge, Ja, &kasane("none", "medium"));
    assert!(lines[0].contains("横0.974、縦0.516"), "{lines:?}");

    // A line along the whole lower edge moves up and keeps its ends.
    let line = format!("{JA_HEAD}画面の横0、縦1から横1、縦1まで、黒のペンの太い線を1本引く。");
    let lines = layered(&line, Ja, &kasane("none", "medium"));
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("縦0.984"), "{lines:?}");
}
