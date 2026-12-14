use ResolvedInstructionLanguage::{En, Ja};
use inku_ddl::*;
use inku_score::{
    Color, HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand,
};
fn policy(per_row: u64) -> HardResourcePolicy {
    HardResourcePolicy {
        identity: "placement-phrase-test.v1".into(),
        budget: ResourceBudget {
            maximum: ResourceDemand {
                logical_objects: 400,
                primitive_marks: 400,
                object_templates: 64,
                maximum_per_template_primitive_marks: per_row,
                maximum_resolved_count: 2000,
                template_nodes: 512,
                anchor_instances: 400,
                transform_instances: 400,
                placement_instances: 400,
                fill_instances: 400,
            },
        },
    }
}

fn compile(s: &str) -> CompilerResourceExecutionResult {
    with_macros(s, vec![], &[])
}
fn with_macros(
    s: &str,
    locks: Vec<MacroLock>,
    defs: &[MacroDefinition],
) -> CompilerResourceExecutionResult {
    let lang = resolve_instruction_language(s, Some("auto"), "ja").unwrap();
    let hard = policy(240);
    compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(s, lang, locks).unwrap(),
        defs,
        Some(19),
        MacroExpansionLimits {
            max_invocations: 8,
            max_depth: 8,
            max_evaluation_steps: 128,
            max_nodes_per_invocation: 32,
            max_total_nodes: 64,
        },
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        hard.clone(),
        OperationalResourceBudget(hard.budget),
    )
}
fn same(a: &str, b: &str) {
    let x = compile(a);
    let y = compile(b);
    for (s, r) in [(a, &x), (b, &y)] {
        assert!(
            r.score().is_some(),
            "{s}: {:?} {:?} {:?}",
            r.upstream_diagnostics(),
            r.downstream_diagnostics(),
            r.compilation().holes
        );
        assert!(r.compilation().holes.is_empty(), "{s}");
        let empty = s.contains("（）") || s.contains("()");
        assert_eq!(
            r.upstream_diagnostics()
                .iter()
                .map(|d| d.reason.as_str())
                .collect::<Vec<_>>(),
            if empty {
                vec!["placement_unplaced"]
            } else {
                vec![]
            },
            "{s}"
        );
    }
    let digest = |r: &CompilerResourceExecutionResult| {
        r.compilation()
            .compiler_lock
            .as_ref()
            .unwrap()
            .canonical_pre_expansion_digest
            .clone()
            .unwrap()
    };
    assert_eq!(digest(&x), digest(&y), "{a}");
    assert_eq!(
        serde_json::to_vec(x.score().unwrap()).unwrap(),
        serde_json::to_vec(y.score().unwrap()).unwrap(),
        "{a}"
    );
}
#[test]
fn quoted_forms() {
    let cases: Vec<[String; 2]> =
        serde_json::from_str(include_str!("fixtures/placement-phrase-v1.json")).unwrap();
    for [a, b] in cases {
        same(&a, &b);
    }
}
#[test]
fn exact_measures() {
    for s in ["0.5", "1/2", "０．５", "１／２"] {
        assert_eq!(
            numeric_range::measure(s, Ja),
            numeric_range::measure("0.5", En)
        );
        for form in [
            "「鳥」（横X、縦0.5）に、半径0.03の青の円を1個置く。",
            "「鳥」（横0〜X、縦0〜1）に、半径0.03の青の円を1個置く。",
            "「鳥」（横0、縦Xから横1、縦0.5まで）に、半径0.03の青の円を5個並べる。",
            "一辺0.1の回転X度の赤い四角を1個置く。",
        ] {
            same(&form.replace('X', s), &form.replace('X', "0.5"));
        }
    }
    assert_ne!(
        numeric_range::measure("1/3", Ja),
        numeric_range::measure("0.333333", Ja)
    );
    for s in [
        "1/0",
        "0.1234567",
        "+1",
        "-1",
        "1000001/1",
        "1/1000001",
        ".5",
    ] {
        assert!(numeric_range::measure(s, Ja).is_none());
    }
    assert!(numeric_range::measure("０．５", En).is_none());
}
#[test]
fn invalid_points() {
    for (value, reason) in [
        ("1/3", "unsupported_numeric_position"),
        ("1/0", "invalid_numeric_position"),
        ("-1", "invalid_numeric_position"),
    ] {
        let r = compile(&format!(
            "「月」（横{value}、縦0.5）に、半径0.03の青の円を1個置く。"
        ));
        assert!(
            r.compilation()
                .blocking_diagnostics
                .iter()
                .any(|d| d.kind == reason),
            "{:?}",
            r.compilation().blocking_diagnostics
        );
        assert!(r.score().is_none());
    }
}
#[test]
fn missing_close_keeps_the_next_sentence() {
    use numeric_range::placement_phrase::phrases;
    for (lang, source) in [
        (
            En,
            r#"place one red circle at "moon" (horizontal 0.5, vertical 0.5. place one blue square side length 0.1 at center)."#,
        ),
        (
            Ja,
            "「月」（横0.5、縦0.5。中心に一辺0.1の青い四角を1個置く）。",
        ),
    ] {
        assert_eq!(phrases(source, lang).count(), 0);
        let result = compile(source);
        let score = result.score().expect("the next sentence is still drawn");
        assert!(
            serde_json::to_string(score).unwrap().contains("blue"),
            "{source}"
        );
    }
}
#[test]
fn boundaries_and_titles() {
    use numeric_range::placement_phrase::*;
    for s in [
        "前「月」（横0、縦0）に",
        "「月」（横0、縦0）",
        "「月」（別名）に",
        "「月」（横0、縦0。次の文。",
    ] {
        assert_eq!(phrases(s, Ja).count(), 0);
    }
    for s in [
        "at \"broken. next line.",
        "at \"line\nnext\" (horizontal 0, vertical 0)",
    ] {
        assert_eq!(phrases(s, En).count(), 0);
    }
    for n in [200, 201] {
        assert_eq!(
            phrases(
                &format!("at \"{}\" (horizontal 0, vertical 0)", "月".repeat(n)),
                En
            )
            .count(),
            usize::from(n == 200)
        );
    }
    let s = "「月」\nplace one red circle at \"月. aspect ratio 2:1. red\" (horizontal 0.5, vertical 0.5).";
    assert_eq!(
        resolve_instruction_language(s, Some("auto"), "ja").unwrap(),
        En
    );
    assert_eq!(ddl_title_lines(s).len(), 1);
    assert_eq!(without_canvas_ratio(s, En), s);
    let s = "「題。画面比2:1。」\n「遠く。画面比2:1。月」（）に、赤い円を1個置く。";
    assert_eq!(without_canvas_ratio(s, Ja), s);
}
#[test]
fn writing() {
    for (value, text) in [
        (1.0, "1"),
        (0.5, "0.5"),
        (-0.0, "0"),
        (0.0000005, "0"),
        (0.12345678, "0.123457"),
        (0.0078125, "0.007812"),
        (0.0234375, "0.023438"),
    ] {
        assert_eq!(numeric_range::number_text(value), text);
    }
}
#[test]
fn actions_keep_the_same_score_and_rejections() {
    for action in [
        "赤い円を1個置く",
        "赤い弧を1個引く",
        "黒い線を1本引く",
        "黒い自由線を1本引く",
        "黒い線を2本引く",
        "赤い円を5個並べる",
        "赤い円を8個散らす",
        "赤い円を敷き詰める",
        "赤い円を埋める",
        "直径0.5の円を三つの赤い点で埋める",
        "赤と青を交互にして、円を五つ埋める",
        "赤い円と青い四角を1個置く",
    ] {
        for (body, bare) in [
            ("横0.5、縦0.5", "画面の横0.5、縦0.5の位置に"),
            ("横0〜1、縦0〜1", "画面の横0〜1、縦0〜1の範囲に"),
            (
                "横0.1、縦0.1から横0.9、縦0.9まで",
                "横0.1、縦0.1から横0.9、縦0.9まで",
            ),
        ] {
            let a = compile(&format!("「場所」（{body}）に、{action}。"));
            let b = compile(&format!("{bare}、{action}。"));
            parity(&a, &b, action);
        }
    }
}

#[test]
fn orientation_boundaries() {
    for src in [
        "一辺0.1の「右」（回転360度）の赤い四角を1個置く。",
        "長さ0.5の「右」（回転30度）の黒い線を1本引く。",
        "「右」（）の黒い自由線を1本引く。",
        "Place one red square with orientation \"right\" (rotated -1 degree).",
    ] {
        let r = compile(src);
        assert!(
            r.compilation()
                .blocking_diagnostics
                .iter()
                .any(|d| d.kind == "invalid_numeric_angle"),
            "{src}: {:?}",
            r.compilation().blocking_diagnostics
        );
    }
    for bad in [
        "within orientation \"x\" ()",
        "with orientation\"x\" ()",
        "with orientation \"x ()",
        "with orientation \"x\" (rotated 1 degree.",
    ] {
        let src = format!("{bad}\nPlace one square with orientation \"right\" (rotated 1 degree).");
        assert_eq!(
            numeric_range::placement_phrase::phrases(&src, En).count(),
            1
        );
    }
}

#[test]
fn orientations() {
    same(
        "画面の横0.5、縦0.5の位置に、一辺0.1の「右へ傾けて」（回転45/2度）の赤い四角を1個置く。",
        "画面の横0.5、縦0.5の位置に、一辺0.1の回転22.5度の赤い四角を1個置く。",
    );
    same(
        "Place one red square side length 0.1 WITH\torientation “月. rotated 5 degrees” (rotated 45/2 degrees) at horizontal 0.5, vertical 0.5.",
        "Place one red square side length 0.1 rotated 22.5 degrees at horizontal 0.5, vertical 0.5.",
    );
    same(
        "一辺0.1の「右」（）の赤い四角を1個置く。",
        "一辺0.1の赤い四角を1個置く。",
    );
    same(
        "Place one red square with orientation \"right\" ().",
        "Place one red square.",
    );
}
fn parity(a: &CompilerResourceExecutionResult, b: &CompilerResourceExecutionResult, label: &str) {
    assert_eq!(a.score(), b.score(), "{label}");
    let reasons = |r: &CompilerResourceExecutionResult| {
        (
            r.upstream_diagnostics()
                .iter()
                .map(|d| d.reason.clone())
                .collect::<Vec<_>>(),
            r.downstream_diagnostics()
                .iter()
                .map(|d| d.reason.clone())
                .collect::<Vec<_>>(),
        )
    };
    // Stable diagnostic IDs include spans, so compare reason multisets.
    let mut left = reasons(a);
    let mut right = reasons(b);
    left.0.sort();
    right.0.sort();
    assert_eq!(left, right, "{label}");
}
#[test]
fn quoted_positions_keep_conflicts() {
    for other in [
        "中心に",
        "画面の横0.5、縦0.5の位置に",
        "「空」（横0.5、縦0.5）に",
    ] {
        let r = compile(&format!(
            "「月」（横0.1、縦0.2）に、{other}赤い円を1個置く。"
        ));
        let bare = compile(&format!(
            "画面の横0.1、縦0.2の位置に、{other}赤い円を1個置く。"
        ));
        parity(&r, &bare, other);
        if other == "中心に" {
            assert!(!r.downstream_diagnostics().is_empty());
        } else {
            assert!(
                r.compilation()
                    .conflicts
                    .iter()
                    .any(|c| c.kind == "conflicting_numeric_positions")
            );
        }
    }
}
#[test]
fn invalid_does_not_move_to_default() {
    for body in ["横1/3、縦0", "横0〜0、縦0〜1", "横0、縦0から横0、縦0まで"] {
        let r = compile(&format!(
            "「月」（{body}）に、半径0.03の赤い円を1個置く。青い円を1個置く。"
        ));
        assert_eq!(r.score().unwrap().instructions.len(), 1);
    }
}
#[test]
fn macro_positions() {
    for kind in ["scene", "object"] {
        let mut json = serde_json::json!({"schema":"inku.macro-definition.v2","namespace":"Trial","id":"Boat","names":{"ja":["舟"],"en":["boat"]},"kind":kind,"version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{
            "shape":{"expr":"semantic_ref","category":"shape","id":"circle"},
            "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
            "place":{"expr":"semantic_ref","category":"place","id":"center"},
            "count":{"expr":"integer","value":1}}}]});
        if kind == "object" {
            json["aspect"] = "2:1".into();
            json["counter"] = "general".into();
        }
        let def = MacroDefinition::from_json(&json.to_string()).unwrap();
        let id = def.identity().unwrap();
        let lock = MacroLock::new(
            id.qualified_name(),
            id.version(),
            format!("sha256:{}", id.full_digest_hex()),
        )
        .unwrap();
        for (body, bare) in [
            (
                "horizontal 0.5, vertical 0.5",
                "at horizontal 0.5, vertical 0.5",
            ),
            (
                "horizontal 0 to 1, vertical 0 to 1",
                "in the range horizontal 0 to 1, vertical 0 to 1",
            ),
            (
                "from horizontal 0, vertical 0 to horizontal 1, vertical 1",
                "from horizontal 0, vertical 0 to horizontal 1, vertical 1",
            ),
        ] {
            let run = |tail: &str| {
                with_macros(
                    &format!("place one ｛boat｝ {tail}."),
                    vec![lock.clone()],
                    std::slice::from_ref(&def),
                )
            };
            let q = run(&format!("at \"sea\" ({body})"));
            let b = run(bare);
            parity(&q, &b, kind);
            assert!(
                q.compilation()
                    .semantic_document
                    .as_ref()
                    .unwrap()
                    .ast
                    .instructions
                    .iter()
                    .any(|i| matches!(i.entity.head, SemanticHead::MacroInvocation(_))),
                "{kind} {:?}",
                q.upstream_diagnostics()
            );
        }
    }
}
