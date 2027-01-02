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
    compile_with_count(s, locks, defs, 240)
}
fn compile_with_count(
    s: &str,
    locks: Vec<MacroLock>,
    defs: &[MacroDefinition],
    limit: u64,
) -> CompilerResourceExecutionResult {
    compile_on(s, locks, defs, limit, "square")
}
fn compile_on(
    s: &str,
    locks: Vec<MacroLock>,
    defs: &[MacroDefinition],
    limit: u64,
    canvas: &str,
) -> CompilerResourceExecutionResult {
    let lang = resolve_instruction_language(s, Some("auto"), "ja").unwrap();
    let hard = policy(limit);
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
        ScoreLoweringContext::resolve(canvas, Color::White).unwrap(),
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
fn bare_measures_and_points_are_exact() {
    for template in [
        "画面の横X、縦0.5の位置に、半径0.03の赤い円を1個置く。",
        "「月」（横X、縦0.5）に、半径0.03の赤い円を1個置く。",
        "半径Xの赤い円を1個置く。",
    ] {
        let text = |v: &str| template.replace('X', v);
        for (a, b) in [
            ("0.5", "1/2"),
            ("０．５", "0.5"),
            ("１／３", "2/6"),
            ("1/3", "2/6"),
        ] {
            same(&text(a), &text(b));
        }
        let digest = |v: &str| {
            compile(&text(v))
                .compilation()
                .compiler_lock
                .as_ref()
                .unwrap()
                .canonical_pre_expansion_digest
                .clone()
                .unwrap()
        };
        assert_ne!(digest("1/3"), digest("0.333333"));
    }
    same(
        "place one red point at horizontal 1/3 vertical 0.50.",
        "place one red point at horizontal 2/6 vertical 0.5.",
    );
    for sep in ["-", "－"] {
        for template in [
            "画面の横0〜1、縦0〜1の範囲に、赤い円を1個置く。",
            "「空」（横0〜1、縦0〜1）に、赤い円を1個置く。",
        ] {
            same(template, &template.replace('〜', sep));
        }
    }
}
#[test]
fn invalid_points() {
    for (value, reason) in [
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
        "黒い線を3本引く",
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
        let lang = resolve_instruction_language(src, Some("auto"), "ja").unwrap();
        assert!(
            !numeric_range::placement_phrase::phrases(src, lang).any(|p| p.angle),
            "{src}"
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
            0
        );
    }
}

#[test]
fn orientations_only_migrate() {
    fn same_after_migration(src: &str, expected: &str) {
        let lang = if src.starts_with("Place") { En } else { Ja };
        let doc = NormalizedDdlDocument::new(src, lang, vec![]).unwrap();
        let migrated = migrate_document_from_saijiki_v4(
            &doc,
            &[],
            Some(19),
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        );
        same(&migrated.source, expected);
    }
    same_after_migration(
        "画面の横0.5、縦0.5の位置に、一辺0.1の「右へ傾けて」（回転45/2度）の赤い四角を1個置く。",
        "画面の横0.5、縦0.5の位置に、一辺0.1の回転22.5度の赤い四角を1個置く。",
    );
    same_after_migration(
        "Place one red square side length 0.1 WITH\torientation “月. rotated 5 degrees” (rotated 45/2 degrees) at horizontal 0.5, vertical 0.5.",
        "Place one red square side length 0.1 rotated 22.5 degrees at horizontal 0.5, vertical 0.5.",
    );
    same_after_migration(
        "一辺0.1の「右」（）の赤い四角を1個置く。",
        "一辺0.1の赤い四角を1個置く。",
    );
    same_after_migration(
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
            assert!(!r.compilation().holes.is_empty());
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
    for body in ["横4/3、縦0", "横0〜0、縦0〜1", "横0、縦0から横0、縦0まで"] {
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
            "color":{"expr":"semantic_ref","category":"color","id":"black"},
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
            if kind == "scene" && bare.starts_with("in the range") {
                let r = run("at \"sky\" (horizontal 0 to 1, vertical 0 to 1/3)");
                let score = r.score().unwrap_or_else(|| {
                    panic!(
                        "{:?} {:?} {:?}",
                        r.upstream_diagnostics(),
                        r.downstream_diagnostics(),
                        r.compilation().holes
                    )
                });
                assert_eq!(
                    score.placement_groups.len(),
                    1,
                    "{:?}",
                    r.downstream_diagnostics()
                );
                score.validate_placement_groups().unwrap();
                assert!(r.downstream_diagnostics().is_empty());
                let bytes = inku_score::canonical_json_bytes(score).unwrap();
                let saved: inku_score::Score = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(&saved, score);
                let upper = scene_centers(saved);
                let lower = run("at \"shore\" (horizontal 0 to 1, vertical 2/3 to 1)");
                assert_eq!(upper.len(), 1);
                assert!(upper[0][1] < scene_centers(lower.score().unwrap().clone())[0][1]);
                for verb in ["place", "tile"] {
                    let many = with_macros(
                        &format!(
                            "{verb} 3 ｛boat｝ in the range horizontal 0 to 1/3, vertical 0 to 1."
                        ),
                        vec![lock.clone()],
                        std::slice::from_ref(&def),
                    );
                    assert!(
                        many.downstream_diagnostics().is_empty(),
                        "{verb} {:?}",
                        many.downstream_diagnostics()
                    );
                    let marks = scene_centers(many.score().expect(verb).clone());
                    assert_eq!(marks.len(), 3, "{verb} {marks:?}");
                }
                // Full-span ranges keep the previous positions.
                // Narrower ranges also use all three cells of the canvas chord.
                for (bounds, along, center) in [
                    ("horizontal 0 to 1, vertical 0 to 1/3", 0, 1.0 / 6.0),
                    ("horizontal 0 to 1, vertical 2/3 to 1", 0, 5.0 / 6.0),
                    ("horizontal 0 to 1, vertical 0 to 0.1", 0, 0.05),
                    ("horizontal 0 to 1, vertical 0.9 to 1", 0, 0.95),
                    ("horizontal 0 to 0.1, vertical 0 to 1", 1, 0.05),
                    ("horizontal 0.9 to 1, vertical 0 to 1", 1, 0.95),
                    ("horizontal 1/3 to 2/3, vertical 1/3 to 2/3", 0, 0.5),
                    ("horizontal 0.2 to 0.4, vertical 0.1 to 0.3", 0, 0.2),
                    ("horizontal 0.1 to 0.3, vertical 0.2 to 0.6", 1, 0.2),
                ] {
                    let scene = with_macros(
                        &format!("line up 3 ｛boat｝ in the range {bounds}."),
                        vec![lock.clone()],
                        std::slice::from_ref(&def),
                    );
                    let circles = compile(&format!("line up 3 red circles in the range {bounds}."));
                    let centers = scene_centers(scene.score().unwrap().clone());
                    let reference = scene_centers(circles.score().unwrap().clone());
                    assert!(scene.downstream_diagnostics().is_empty(), "{bounds}");
                    assert_eq!(centers.len(), 3, "{bounds}");
                    assert_eq!(reference.len(), 3, "{bounds}");
                    for (i, (point, circle)) in centers.iter().zip(reference).enumerate() {
                        let cell = (i as f64 + 0.5) / 3.0;
                        assert!((point[along] - cell).abs() < 1e-12, "{bounds}: {point:?}");
                        assert!(
                            (point[1 - along] - center).abs() < 1e-12,
                            "{bounds}: {point:?}"
                        );
                        for axis in 0..2 {
                            assert!(
                                (point[axis] - circle[axis]).abs() < 1e-12,
                                "{bounds}: {point:?} vs {circle:?}"
                            );
                        }
                    }
                }
                assert_eq!(
                    score.placement_groups[0].at.region,
                    [1. / 6., 1. / 18., 5. / 6., 5. / 18.]
                );
            }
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

#[test]
fn only_long_unturned_horizontal_line_rows_stand_up() {
    for (text, angle) in [
        ("長さ0.15の黒い線を10本並べる。", 0.0),
        ("長さ0.151の黒い線を10本並べる。", 90.0),
        ("回転0度の長さ0.2の黒い線を10本並べる。", 0.0),
        ("回転30度の長さ0.2の黒い線を10本並べる。", 30.0),
        (
            "横0.1、縦0.1から横0.5、縦0.5まで、長さ0.2の黒い線を10本並べる。",
            0.0,
        ),
    ] {
        let result = compile(text);
        assert_eq!(
            result
                .score()
                .unwrap_or_else(|| panic!(
                    "{text} {:?} {:?}",
                    result.upstream_diagnostics(),
                    result.downstream_diagnostics()
                ))
                .instructions[0]
                .rotation
                .unwrap_or_default(),
            angle,
            "{text}"
        );
    }
}

#[test]
fn unread_coordinates_omit_only_the_affected_sentence() {
    let result =
        compile("赤い円を置く。画面の横0.5、縦0.0から1.0まで、黒の点を8個散らす。青い円を置く。");
    assert_eq!(result.score().unwrap().instructions.len(), 2);
    assert!(result.upstream_diagnostics().iter().any(|issue| matches!(
        &issue.disposition,
        CompilerExecutionDisposition::Omitted {
            unit: CompilerExecutionOmissionUnit::SourceInstructions { instruction_indices }
        } if instruction_indices == &[1]
    )));
    assert_eq!(
        compile("黒の点を8個散らす。")
            .score()
            .unwrap()
            .instructions
            .len(),
        1
    );
}

#[test]
fn path_phrases() {
    let en = compile(
        r#"Line up 5 blue thin pen empty circles radius 0.03 on "bend" (from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5)."#,
    );
    assert_eq!(en.score().expect("English path").version, "0.26.0");
    for source in [
        "「池のまわり」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、白い点を8つ並べる。",
        "「角」（横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで）に、白い点を4つ並べる。",
    ] {
        let result = compile(source);
        let score = result.score().unwrap_or_else(|| panic!("{result:?}"));
        assert_eq!(score.version, "0.26.0");
        assert_eq!(score.instructions.len(), 1);
    }
}

const POND: &str = "「池のまわり」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、白い点を8つ並べる。";

#[test]
fn manual_path_examples() {
    for text in [
        r#"「池のまわり」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、黒い点を8つ並べる。"#,
        r#"Line up 8 black points on "around the pond" (from horizontal 0.3, vertical 0.3 to horizontal 0.7, vertical 0.3 to horizontal 0.7, vertical 0.7 to horizontal 0.3, vertical 0.7 to horizontal 0.3, vertical 0.3)."#,
    ] {
        let result = compile(text);
        assert!(result.upstream_diagnostics().is_empty(), "{text}");
        assert!(result.downstream_diagnostics().is_empty(), "{text}");
        assert_eq!(result.score().unwrap().version, "0.26.0");
        assert_eq!(path_marks(text, "square", 240).len(), 8);
    }
}

fn path_marks(text: &str, canvas: &str, count: u64) -> Vec<([f64; 2], String)> {
    use inku_render::{
        geometry_export::{GeometryShape, export_geometry_marks},
        types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile},
    };

    let result = compile_on(text, vec![], &[], count, canvas);
    let score = result.score().unwrap().clone();
    assert_eq!(score.instructions.len(), 1);
    let mut older = score.clone();
    older.version = "0.25.0".into();
    assert!(older.validate_schema_edition().is_err());
    let hard = policy(count);
    let req = RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000., if canvas == "oban" { 1500. } else { 1000. }),
            canvas_aspect_id: canvas.into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(19),
            composition_seed: Some(19),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let scene =
        export_geometry_marks(&req, &hard, OperationalResourceBudget(hard.budget), 10).unwrap();
    scene
        .marks
        .iter()
        .map(|m| match m.shape {
            GeometryShape::Round { center, .. } => (center, m.color.clone()),
            _ => panic!("expected dot"),
        })
        .collect()
}

#[test]
fn oban_path_uses_short_side_distances() {
    let source = "「角」（横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで）に、半径0.01の黒い点を4つ並べる。";
    for (count, expected) in [
        (240, vec![[0.2, 0.2], [0.5, 0.2], [0.8, 0.2], [0.8, 0.4]]),
        (2, vec![[0.2, 0.2], [0.8, 0.4]]),
        (1, vec![[0.65, 0.2]]),
    ] {
        let marks = path_marks(source, "oban", count);
        assert_eq!(marks.len(), expected.len());
        for (([x, y], _), [u, v]) in marks.into_iter().zip(expected) {
            // Exported centers use short-side units. Convert the expected paper fractions.
            assert!((x - u).abs() < 1e-12 && (y - 1.5 * v).abs() < 1e-12);
        }
    }
}

#[test]
fn reversed_path_keeps_colors_at_their_positions() {
    for colors in ["赤と青を交互にして、", "黄・橙・赤の順に段々に移して、"]
    {
        let path = "「戻り道」（横0.8、縦0.2から横0.5、縦0.5から横0.2、縦0.2まで）に、半径0.02の点を4つ並べる。";
        let normal = path_marks(&format!("{colors}{path}"), "square", 240);
        let reversed = path_marks(
            &format!("{colors}左から右へ薄れさせて、{path}"),
            "square",
            240,
        );
        assert_eq!(normal.len(), 4);
        assert_eq!(reversed.len(), 4);
        assert_ne!(normal[0].1, normal[3].1);
        for (([x, y], c), ([u, v], d)) in normal.into_iter().rev().zip(reversed) {
            assert!((x - u).abs() < 1e-12 && (y - v).abs() < 1e-12);
            assert_eq!(c, d);
        }
    }
}

#[test]
fn pond_performance() {
    for count in [8, 2, 1] {
        let positions: Vec<_> = path_marks(POND, "square", count)
            .into_iter()
            .map(|m| m.0)
            .collect();
        let expected = match count {
            8 => vec![
                [0.3, 0.3],
                [0.5, 0.3],
                [0.7, 0.3],
                [0.7, 0.5],
                [0.7, 0.7],
                [0.5, 0.7],
                [0.3, 0.7],
                [0.3, 0.5],
            ],
            2 => vec![[0.3, 0.3], [0.7, 0.7]],
            _ => vec![[0.7, 0.7]],
        };
        assert_eq!(positions, expected);
    }
}
#[test]
fn path_limits_and_fade() {
    let over = POND.replacen(
        "まで",
        &format!("{}まで", "から横0.5、縦0.5から横0.3、縦0.3".repeat(6)),
        1,
    );
    let sixteen = over.replacen("から横0.3、縦0.3まで", "まで", 1);
    assert_eq!(compile(&sixteen).score().unwrap().version, "0.26.0");
    let rejected = compile(&over);
    assert!(rejected.score().is_none());
    assert!(
        rejected
            .downstream_diagnostics()
            .iter()
            .any(|d| d.reason == ScoreFieldGap::UnsupportedNumericSegment)
    );
    for action in [
        "白い点を1つ並べる",
        "白い点を8つ散らす",
        "白い点を敷き詰める",
        "黒い線を3本引く",
        "白い点を1個置く",
    ] {
        let rejected = compile(&POND.replace("白い点を8つ並べる", action));
        assert!(rejected.score().is_none());
        assert!(
            rejected
                .downstream_diagnostics()
                .iter()
                .any(|d| d.reason == ScoreFieldGap::UnsupportedNumericSegment),
            "{action}"
        );
    }
    assert_eq!(
        numeric_range::placement_phrase::clear_overlong_paths(&over, Ja).unwrap(),
        "「池のまわり」（）に、白い点を8つ並べる。"
    );
    assert!(
        compile(&POND.replacen("横0.7", "横0.3", 1))
            .score()
            .is_none()
    );
    assert!(
        compile(&POND.replace("白い", "左から右へ薄れさせて、白い"))
            .score()
            .is_none()
    );
    assert!(
        compile(&POND.replace("白い", "中心から外へ薄れさせて、白い"))
            .score()
            .is_some()
    );
}

#[test]
fn unquoted_paths_use_the_same_polyline_recipe() {
    for via in ["", "から横0.8、縦0.4"] {
        let body = format!("（横0.2、縦0.2から横0.8、縦0.2{via}まで）に、白い点を4つ並べる。");
        let named = compile(&format!("右の内側{body}"));
        let quoted = compile(&format!("「右の内側」{body}"));
        assert_eq!(
            named.score().unwrap().instructions,
            quoted.score().unwrap().instructions
        );
    }
    for text in [
        "画面の横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで、白い点を4つ並べる。",
        "Line up 5 blue thin pen empty circles radius 0.03 from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5.",
    ] {
        assert_eq!(compile(text).score().unwrap().version, "0.26.0", "{text}");
    }
}

fn scene_centers(score: inku_score::Score) -> Vec<[f64; 2]> {
    use inku_render::{
        geometry_export::{GeometryShape, export_geometry_marks},
        types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile},
    };
    let hard = policy(240);
    let req = RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000., 1000.),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(19),
            composition_seed: Some(19),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let scene =
        export_geometry_marks(&req, &hard, OperationalResourceBudget(hard.budget), 10).unwrap();

    scene
        .marks
        .iter()
        .map(|m| {
            let GeometryShape::Round { center: [x, y], .. } = m.shape else {
                panic!("circle")
            };
            let [a, b, c, d, e, f] = m.transform;
            [a * x + c * y + e, b * x + d * y + f]
        })
        .collect()
}

#[test]
fn rejected_bare_measurements_block_instead_of_using_defaults() {
    for v in [
        "+0.5",
        "-0",
        "＋0",
        "－0",
        "−0",
        "0.1234567",
        "0.5000000",
        "０．１２３４５６７",
        "＋０．５",
        "1/0",
        "1000001/2",
        "1/1000001",
        "１０００００１",
        "１００００００００００００００００００００．５",
    ] {
        for source in [
            format!("画面の横{v}、縦0.5の位置に、赤い点を1個置く。"),
            format!("画面の横0.5、縦{v}の位置に、赤い点を1個置く。"),
            format!("半径{v}の赤い円を1個置く。"),
        ] {
            let expected = if source.starts_with("半径") {
                "invalid_exact_decimal"
            } else {
                "invalid_numeric_position"
            };
            let result = compile(&source);
            assert!(
                result
                    .compilation()
                    .blocking_diagnostics
                    .iter()
                    .any(|d| d.kind == expected),
                "{source}: {:?}",
                result.compilation().blocking_diagnostics
            );
            assert!(result.compilation().holes.is_empty(), "{source}");
            assert!(
                !visible_ddl_patch_available(result.compilation()),
                "{source}"
            );
            assert!(result.score().is_none(), "{source}");
        }
    }
    // Omit the invalid sentence, but retain unrelated instructions.
    let partial = compile("画面の横+0.5、縦0.5の位置に、赤い点を1個置く。青い円を1個置く。");
    assert_eq!(partial.score().unwrap().instructions.len(), 1);
    for v in ["-1", "0.0000000000000000000000000000000000000001"] {
        let source = format!(
            "place one red pen solid empty circle with radius {v} at horizontal 0.5, vertical 0.5."
        );
        let result = compile(&source);
        assert!(
            result
                .compilation()
                .blocking_diagnostics
                .iter()
                .any(|d| d.kind == "invalid_exact_decimal")
        );
        assert!(result.score().is_none());
    }
}

#[test]
fn only_measurements_share_the_fraction_reader() {
    for (lang, words) in [
        (
            Ja,
            [
                "横", "縦", "幅", "高さ", "半径", "直径", "一辺", "長さ", "弦長", "矢高",
            ],
        ),
        (
            En,
            [
                "horizontal",
                "vertical",
                "width",
                "height",
                "radius",
                "diameter",
                "side length",
                "length",
                "chord",
                "sagitta",
            ],
        ),
    ] {
        for word in words {
            let read = |text: &str| {
                let doc =
                    NormalizedDdlDocument::new(format!("{word} {text}."), lang, vec![]).unwrap();
                parse_neutral_lexemes(&doc)
                    .tokens
                    .into_iter()
                    .find_map(|token| {
                        if let NeutralTokenKind::ExactDecimal { value } = token.kind {
                            Some(value.canonical_spelling())
                        } else {
                            None
                        }
                    })
            };
            for (s, v) in [
                ("2/6", "1/3"),
                ("1/128", "0.0078125"),
                ("1.0", "1"),
                ("0.123456", "0.123456"),
                ("1000001.5", "1000001.5"),
            ] {
                assert_eq!(read(s).as_deref(), Some(v), "{word} {s}");
            }
            if lang == Ja {
                assert_eq!(read("１０００００１．５"), read("1000001.5"), "{word}");
            }
            for s in ["1/0", "1000001/2", "1/1000001"] {
                assert_eq!(read(s), None, "{word} {s}");
            }
            let expected = match word {
                "横" | "縦" | "horizontal" | "vertical" => {
                    NeutralDiagnosticKind::InvalidNumericPosition
                }
                _ => NeutralDiagnosticKind::InvalidExactDecimal,
            };
            for s in ["+0.5", "-0", "＋1", "－0", "−0", "0.1234567", "-1/2"] {
                let doc = NormalizedDdlDocument::new(format!("{word} {s}."), lang, vec![]).unwrap();
                let parsed = parse_neutral_lexemes(&doc);
                assert!(
                    parsed
                        .diagnostics
                        .iter()
                        .any(|d| d.kind == expected && d.surface == s),
                    "{word} {s}: {:?}",
                    parsed.diagnostics
                );
                assert_eq!(read(s), None, "{word} {s}");
            }
            assert_eq!(
                read("２／６").as_deref(),
                (lang == Ja).then_some("1/3"),
                "{word}"
            );
        }
    }
}

#[test]
fn a_scene_with_a_bound_count_moves_as_one_body() {
    let package: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/nature-leaves-2.1-v1.json")).unwrap();
    let defs = package["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            MacroDefinition::from_json(
                &migrate_macro_definition_from_saijiki_v1(&item["definition"])
                    .unwrap()
                    .definition
                    .to_string(),
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    let locks = defs
        .iter()
        .map(|d| {
            let id = d.identity().unwrap();
            MacroLock::new(
                id.qualified_name(),
                id.version(),
                format!("sha256:{}", id.full_digest_hex()),
            )
            .unwrap()
            .with_aliases(d.alias_qualified_names())
            .unwrap()
        })
        .collect::<Vec<_>>();
    for (source, kind) in [
        (
            "画面の横+0.5、縦0.5の位置に、｛若葉｝を1枚置く。",
            "invalid_numeric_position",
        ),
        (
            "幅0.1234567、高さ0.2の｛若葉｝を1枚置く。",
            "invalid_exact_decimal",
        ),
    ] {
        let result = with_macros(source, locks.clone(), &defs);
        assert!(
            result
                .compilation()
                .blocking_diagnostics
                .iter()
                .any(|d| d.kind == kind),
            "{source}"
        );
        assert!(result.score().is_none());
    }
    for source in [
        "「空」（横0〜1、縦0〜1/3）に、｛若葉｝を2枚置く。",
        "Place 2 {young leaves} in the range horizontal 0 to 1, vertical 0 to 1/3.",
    ] {
        let result = compile_ddl_to_score_with_resources(
            NormalizedDdlDocument::new(
                source,
                resolve_instruction_language(source, Some("auto"), "ja").unwrap(),
                locks.clone(),
            )
            .unwrap(),
            &defs,
            Some(37),
            MacroExpansionLimits {
                max_invocations: 128,
                max_depth: 12,
                max_evaluation_steps: 10000,
                max_nodes_per_invocation: 1024,
                max_total_nodes: 4096,
            },
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
            ScoreErrorPolicy::OmitAndContinue,
            policy(240),
            OperationalResourceBudget(policy(240).budget),
        );
        let score = result.score().unwrap_or_else(|| {
            panic!(
                "{source} {:?} {:?}",
                result.upstream_diagnostics(),
                result.downstream_diagnostics()
            )
        });
        assert_eq!(score.instructions.len(), 4);
        assert_eq!(score.placement_groups.len(), 1);
        assert_eq!(
            score.placement_groups[0].members[0]
                .symbolic
                .as_ref()
                .unwrap()
                .instance_count,
            1
        );
        assert!(
            result.downstream_diagnostics().is_empty(),
            "{:?}",
            result.downstream_diagnostics()
        );
    }
}

#[test]
fn a_row_of_one_sentence_counts_as_one_at_the_instruction_limit() {
    let row = |count| {
        format!(
            "画面の横0.1〜0.9、縦0.4〜0.6の範囲に、赤い円と黒い点と青い四角を順に繰り返して{count}個散らす。"
        )
    };
    let single = "画面の横0.5、縦0.2の位置に、黒い円を1個置く。";
    let limited = |source: &str, limit: u64| {
        let mut hard = policy(240);
        hard.budget.maximum.object_templates = limit;
        compile_ddl_to_score_with_resources(
            NormalizedDdlDocument::new(
                source,
                resolve_instruction_language(source, Some("auto"), "ja").unwrap(),
                vec![],
            )
            .unwrap(),
            &[],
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
    };
    // Two of three kinds perform; the row and the single mark are two
    // drawing instructions beside the one kind that never performs.
    let source = format!("{}\n{single}", row(2));
    let open = limited(&source, 64).score().unwrap().clone();
    let tight = limited(&source, 3);
    assert!(tight.resource_omissions().is_empty());
    let tight = tight.score().unwrap().clone();
    assert_eq!(tight.version, "0.32.0");
    assert_ne!(open.version, "0.32.0");
    assert_eq!(
        serde_json::to_value(&tight.instructions).unwrap(),
        serde_json::to_value(&open.instructions).unwrap()
    );
    // The same row cannot pass a smaller limit by holding more kinds, and
    // what is left out is named by its line and sentence.
    let full = limited(&format!("{}\n{single}", row(2)), 2);
    let omitted = serde_json::to_value(full.resource_omissions()).unwrap();
    assert_eq!(omitted[0]["label"]["line"], 2);
    assert_eq!(
        omitted[0]["label"]["name"],
        "画面の横0.5、縦0.2の位置に、黒い円を1個置…"
    );
}

#[test]
fn counted_groups_share_the_ordered_score() {
    for (jp, en) in [
        ("", ""),
        (
            "画面の横0.1〜0.9、縦0.4〜0.6の範囲に、",
            "In the range horizontal 0.1 to 0.9, vertical 0.4 to 0.6, ",
        ),
        (
            "画面の横0.3、縦0.7の位置に、",
            "At horizontal 0.3, vertical 0.7, ",
        ),
        (
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、",
            "From horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, ",
        ),
        (
            "「帯」（横0.1〜0.9、縦0.4〜0.6）に、",
            r#"On "band" (horizontal 0.1 to 0.9, vertical 0.4 to 0.6), "#,
        ),
    ] {
        for (verb, action) in [
            ("散らす", "scatter"),
            ("並べる", "line up"),
            ("置く", "place"),
            ("敷き詰める", "tile"),
        ] {
            for (n, count) in [
                (1, "one group"),
                (2, "2 groups"),
                (3, "three groups"),
                (73, "73 groups"),
            ] {
                let (j, e) = if n == 3 {
                    (
                        "赤い円と黒い点と青い四角",
                        "a red circle and a black point and a blue square",
                    )
                } else {
                    ("赤い円と黒い点", "a red circle and a black point")
                };
                let reference = format!("{jp}{j}の組を順に繰り返して、{n}個{verb}。");
                let score = |line: &str| {
                    let result = compile(line);
                    // Two endpoints are a row path. Other actions retain the
                    // ordered form's rejection of that path.
                    if jp.contains("から") && (action != "line up" || n == 1) {
                        assert!(result.score().is_none(), "{line}");
                        return Vec::new();
                    }
                    let score = result
                        .score()
                        .unwrap_or_else(|| panic!("{line} {:?}", result.upstream_diagnostics()));
                    assert_eq!(
                        score.placement_groups[0]
                            .cycle_members
                            .as_ref()
                            .unwrap()
                            .occurrence_count,
                        n,
                        "{line}"
                    );
                    serde_json::to_vec(score).unwrap()
                };
                let expected = score(&reference);
                for line in [
                    format!("{jp}{j}の組を{n}個{verb}。"),
                    format!("{en}{action} {count} of {e}."),
                    format!("{en}{action} {n}, repeating a group of {e} in order."),
                ] {
                    assert!(score(&line) == expected, "{line} vs {reference}");
                }
            }
        }
    }
}

#[test]
fn unrecognized_group_counts_preserve_the_original_omissions() {
    for (line, downstream) in [
        (
            "scatter groups of a red circle and a blue square.",
            vec!["UnsupportedCoordinatedGroup"],
        ),
        (
            "scatter 73 groups of a red circle.",
            vec!["MissingPlaceAction"],
        ),
        (
            "scatter 20 groups of three red circles and a blue square.",
            vec!["UnsupportedCoordinatedGroup"],
        ),
        (
            "scatter 3 groups of a red circle and a blue square alternating with a black point.",
            vec!["MissingPlaceAction"; 3],
        ),
        (
            "scatter 20 pairs of a red circle and a blue square.",
            vec!["UnsupportedCoordinatedGroup"],
        ),
        (
            "scatter 20 sets of a red circle and a blue square.",
            vec!["UnsupportedCoordinatedGroup"],
        ),
    ] {
        let result = compile(line);
        assert!(
            result.score().is_none_or(|s| s.instructions.is_empty()),
            "{line}"
        );
        assert_eq!(
            result
                .upstream_diagnostics()
                .iter()
                .map(|d| d.reason.as_str())
                .collect::<Vec<_>>(),
            ["unresolved_clause"],
            "{line}"
        );
        assert_eq!(
            result
                .downstream_diagnostics()
                .iter()
                .map(|d| format!("{:?}", d.reason))
                .collect::<Vec<_>>(),
            downstream,
            "{line}"
        );
    }
}

#[test]
fn stroke_path_and_rotation() {
    for (text, width, follow) in [
        (
            "「川」（横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで）に、幅0.1から0.3の青の水彩の線を1本引く。",
            Some([0.1, 0.3]),
            false,
        ),
        (
            r#"Draw one width 0.1 to 0.3 blue watercolor line on "bend" (from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5)."#,
            Some([0.1, 0.3]),
            false,
        ),
        (
            "「川」（横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで）に、回転を道に合わせて、長さ0.03の黒のペンの線を60本並べる。",
            None,
            true,
        ),
        (
            r#"Line up 5 blue thin pen empty circles radius 0.03 rotated with the path on "bend" (from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5)."#,
            None,
            true,
        ),
    ] {
        let c = compile(text);
        assert_eq!(
            c.outcome(),
            inku_ddl::ScoreLoweringOutcome::Complete,
            "{text} {:?} {:?}",
            c.upstream_diagnostics(),
            c.downstream_diagnostics()
        );
        let score = c.score().unwrap();
        let i = &score.instructions[0];
        // Lines laid out with a stated length need Score 0.31.0.
        let fixed = i
            .arrangement
            .as_ref()
            .is_some_and(|a| a.fixed_length == Some(true));
        assert_eq!(
            score.version,
            if fixed { "0.31.0" } else { "0.28.0" },
            "{text}"
        );
        assert_eq!(i.stroke_width, width);
        assert_eq!(i.path.is_some(), !follow);
        assert_eq!(
            i.arrangement.as_ref().unwrap().follow_path.unwrap_or(false),
            follow
        );
    }
}

#[test]
fn stroke_limits() {
    for (text, width) in [
        (
            "横0.1、縦0.1から横0.9、縦0.9まで、幅1の黒い線を1本引く。",
            1.,
        ),
        (
            "横0.1、縦0.1から横0.9、縦0.9まで、幅1/8の黒い自由線を1本引く。",
            0.125,
        ),
        (
            "横0.1、縦0.1から横0.9、縦0.9まで、幅0.02の黒い線を8本並べる。",
            0.02,
        ),
        (
            "Draw one width 1/8 black free line from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9.",
            0.125,
        ),
    ] {
        let c = compile(text);
        assert_eq!(
            c.outcome(),
            inku_ddl::ScoreLoweringOutcome::Complete,
            "{text} {:?} {:?}",
            c.upstream_diagnostics(),
            c.downstream_diagnostics()
        );
        assert_eq!(
            c.score().unwrap().instructions[0].stroke_width,
            Some([width; 2])
        );
    }
    for w in ["0", "1.1", "1/0"] {
        let c = compile(&format!(
            "横0.1、縦0.1から横0.9、縦0.9まで、幅{w}の黒い線を1本引く。"
        ));
        assert!(
            c.upstream_diagnostics()
                .iter()
                .any(|d| d.reason.as_str() == "invalid_numeric_segment")
        );
    }
    for n in [3, 16, 17, 48, 49] {
        let pts = (0..n)
            .map(|i| format!("横{}/50、縦0.5", i))
            .collect::<Vec<_>>()
            .join("から");
        for (body, limit) in [("黒い線を1本引く", 48), ("白い点を8つ並べる", 16)] {
            let text = format!("「道」（{pts}まで）に、{body}。");
            let c = compile(&text);
            assert_eq!(
                c.score().is_some(),
                n <= limit,
                "{text} {:?} {:?}",
                c.upstream_diagnostics(),
                c.downstream_diagnostics()
            );
        }
    }
    for action in ["黒い線を1本引く", "黒い自由線を1本引く"] {
        let c = compile(&POND.replace("白い点を8つ並べる", action));
        let i = &c.score().unwrap().instructions[0];
        assert_ne!(i.from_, i.to);
        assert_eq!(i.path.as_ref().unwrap().len(), 5);
    }
}

#[test]
fn two_point_rotation_and_conflict() {
    for (text, version) in [
        (
            "横0.1、縦0.1から横0.9、縦0.9まで、回転を道に合わせて、長さ0.03の黒い線を8本並べる。",
            "0.31.0",
        ),
        (
            "Line up 5 black points rotated with the path from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9.",
            "0.28.0",
        ),
    ] {
        let c = compile(text);
        assert_eq!(
            c.outcome(),
            inku_ddl::ScoreLoweringOutcome::Complete,
            "{text} {:?} {:?}",
            c.upstream_diagnostics(),
            c.downstream_diagnostics()
        );
        assert_eq!(c.score().unwrap().version, version, "{text}");
    }
    let c = compile(
        "横0.1、縦0.1から横0.9、縦0.9まで、回転を道に合わせて、回転30度の長さ0.03の黒い線を8本並べる。",
    );
    assert_ne!(c.outcome(), inku_ddl::ScoreLoweringOutcome::Complete);
}

#[test]
fn english_line_and_row_boundaries() {
    for n in [3, 16, 17, 48, 49] {
        let points = (0..n)
            .map(|i| format!("horizontal {i}/50, vertical 0.5"))
            .collect::<Vec<_>>()
            .join(" to ");
        for (action, limit) in [
            ("Draw one black line", 48),
            ("Draw one black free line", 48),
            ("Line up 8 white points", 16),
        ] {
            let text = format!(r#"{action} on "road" (from {points})."#);
            let c = compile(&text);
            assert_eq!(
                c.score().is_some(),
                n <= limit,
                "{text} {:?}",
                c.upstream_diagnostics()
            );
        }
    }
    for w in ["0", "1.1", "1/0"] {
        let c = compile(&format!(
            "Draw one width {w} black line from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9."
        ));
        assert!(
            c.upstream_diagnostics()
                .iter()
                .any(|d| d.reason.as_str() == "invalid_numeric_segment"),
            "{w}"
        );
    }
}

/// An arc's one width, and an empty round's, is its ring's (I-875, `ring_width.rs`).
#[test]
fn only_a_line_or_ring_head_owns_stroke_width() {
    for text in [
        "画面の横0.1、縦0.2の位置に、幅0.1、高さ0.05の黒のペンの太い実線の自由線を1本引く。",
        "画面の横0.5、縦0.618の位置に、幅0.1146、高さ0.0955の赤い水彩の薄い揺れる塗りの自由線を1本置く。",
        "画面の横0.1、縦0.2から横0.9、縦0.2まで、幅0.05、高さ0.05の黒のペンの太い実線の自由線を6本引く。",
        "横0.1、縦0.2から横0.9、縦0.2まで、幅0.1、高さ0.05の黒い線を1本引く。",
        "横0.1、縦0.2から横0.9、縦0.2まで、高さ0.05、幅0.1の黒い線を1本引く。",
        "横0.1、縦0.2から横0.9、縦0.2まで、幅0.1、高さ0.05の黒い自由線を1本引く。",
        "横0.1、縦0.2から横0.9、縦0.2まで、高さ0.05、幅0.1の黒い自由線を1本引く。",
        "Draw one black line width 0.1, height 0.05 from horizontal 0.1, vertical 0.2 to horizontal 0.9, vertical 0.2.",
        "Draw one black line height 0.05, width 0.1 from horizontal 0.1, vertical 0.2 to horizontal 0.9, vertical 0.2.",
        "Draw one black free line width 0.1, height 0.05 from horizontal 0.1, vertical 0.2 to horizontal 0.9, vertical 0.2.",
        "Draw one black free line height 0.05, width 0.1 from horizontal 0.1, vertical 0.2 to horizontal 0.9, vertical 0.2.",
        "Line up 4 red squares width 0.1 from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5.",
        "line up 5 red squares height 0.2, width 0.1 from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5.",
        "高さ0.2、幅0.1の赤の線影の四角を1個置く。",
        "高さ0.2、幅0.1の赤の点線の四角を1個置く。",
        "高さ0.2、幅0.1の赤の破線の四角を1個置く。",
        "長さ0.1の線と幅0.1の円の組を2個散らす。",
        "幅0.1の円と長さ0.1の線の組を2個散らす。",
        "Scatter 2 groups of a line and a circle width 0.1.",
        "Scatter 2 groups of a circle width 0.1 and a line.",
    ] {
        let lang = resolve_instruction_language(text, Some("auto"), "ja").unwrap();
        let d = NormalizedDdlDocument::new(text, lang, vec![]).unwrap();
        let tokens = parse_neutral_lexemes(&d).tokens;
        assert!(
            tokens.iter().any(|t| matches!(
                t.kind,
                NeutralTokenKind::GeometryKeyword {
                    keyword: GeometryKeyword::Width
                }
            )),
            "{text}"
        );
        assert!(
            !tokens.iter().any(|t| matches!(
                t.kind,
                NeutralTokenKind::GeometryKeyword {
                    keyword: GeometryKeyword::StrokeWidth
                }
            )),
            "{text}"
        );
    }
}

#[test]
fn a_height_on_a_neighbor_does_not_cancel_a_stroke_width() {
    for (lang, text) in [
        (Ja, "幅0.1、高さ0.2の四角と幅0.03の線の組を2個散らす。"),
        (
            En,
            "Scatter 2 groups of a free line width 0.03 and a square width 0.1, height 0.2.",
        ),
    ] {
        let doc = NormalizedDdlDocument::new(text, lang, vec![]).unwrap();
        let tokens = parse_neutral_lexemes(&doc).tokens;
        let widths: Vec<_> = tokens
            .iter()
            .filter(|token| {
                matches!(
                    token.kind,
                    NeutralTokenKind::GeometryKeyword {
                        keyword: GeometryKeyword::StrokeWidth
                    }
                )
            })
            .collect();
        assert_eq!(widths.len(), 1, "{text}");
        assert!(widths[0].surface.ends_with("0.03"));
    }
}

#[test]
fn repeated_width_names_both_ends_and_extra_widths_are_reported() {
    for (short, long) in [
        (
            "横0.1、縦0.1から横0.9、縦0.9まで、幅0.1から0.3の黒い線を1本引く。",
            "横0.1、縦0.1から横0.9、縦0.9まで、幅0.1から幅0.3の黒い線を1本引く。",
        ),
        (
            "Draw one width 0.1 to 0.3 black free line from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9.",
            "Draw one width 0.1 to width 0.3 black free line from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9.",
        ),
    ] {
        let parsed = compile(long);
        assert_eq!(
            parsed.score().unwrap().instructions[0].stroke_width,
            Some([0.1, 0.3])
        );
        assert_eq!(parsed.score(), compile(short).score());
    }
    for w in [
        "0.1 width 0.3",
        "0.1 to width 0",
        "0.1 to width",
        "0.1 to width 0.2 to width 0.3",
    ] {
        let c = compile(&format!(
            "Draw one width {w} black line from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9."
        ));
        assert!(!c.upstream_diagnostics().is_empty(), "{w}");
    }
}

#[test]
fn only_a_row_or_a_scatter_of_lines_with_a_stated_length_keeps_it() {
    // Whether the first statement's arrangement says its length is the author's.
    let keeps = |text: &str| {
        let result = compile(text);
        let score = result.score().unwrap_or_else(|| {
            panic!(
                "{text}: {:?} {:?}",
                result.upstream_diagnostics(),
                result.downstream_diagnostics()
            )
        });
        let mark = &score.instructions[0];
        let arrangement = serde_json::to_value(mark.arrangement.as_ref().unwrap()).unwrap();
        // Absent, not false or null: a Score without it is written as before.
        match arrangement.get("fixed_length") {
            None => false,
            Some(value) => {
                assert_eq!(value, true, "{text}");
                true
            }
        }
    };
    for text in [
        "長さ0.23の黒のペンの線を7本並べる。",
        "長さ0.23の黒のペンの自由線を13本散らす。",
        "長さ0.23の黒のガッシュの太い線を7本並べる。",
        "（横0.2、縦0.1から横0.2、縦0.9まで）に、長さ0.23の回転0度の黒のペンの線を7本並べる。",
        "Line up 7 black pen lines length 0.23.",
        "Scatter 13 black pen free lines length 0.23.",
    ] {
        assert!(keeps(text), "{text}");
    }
    for text in [
        "黒のペンの線を7本並べる。",
        "大きい黒のペンの線を7本散らす。",
        "長さ0.23の黒のペンの線を1本引く。",
        "（横0.2、縦0.1から横0.8、縦0.9まで）に、黒のペンの線を7本並べる。",
        "直径0.23の黒のペンの円を7個並べる。",
        "Line up 7 black pen lines.",
    ] {
        assert!(!keeps(text), "{text}");
    }
}
