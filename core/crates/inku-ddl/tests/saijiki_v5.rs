mod common;

use inku_ddl::*;
fn migrate(source: &str, language: ResolvedInstructionLanguage) -> saijiki_v5::PlacementMigration {
    let doc = NormalizedDdlDocument::new(source, language, vec![]).unwrap();
    migrate_document_from_saijiki_v4(
        &doc,
        &[],
        Some(23),
        ScoreLoweringContext::resolve("square", inku_score::Color::White).unwrap(),
    )
}
#[test]
fn named_regions_keep_their_words_and_use_exact_thirds() {
    let m = migrate(
        "中心に、赤い小さな円を1個置く。",
        ResolvedInstructionLanguage::Ja,
    );
    assert_eq!(m.class, "N");
    assert_eq!(
        m.source,
        "「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤い直径0.12の円を1個置く。"
    );
    assert_eq!(
        migrate(&m.source, ResolvedInstructionLanguage::Ja).source,
        m.source
    );
}
#[test]
fn unspecified_corner_has_one_target_and_no_number() {
    let m = migrate("隅に、青い円を1個置く。", ResolvedInstructionLanguage::Ja);
    assert_eq!(m.class, "U");
    let [span] = m.targets[..] else {
        panic!("{m:?}")
    };
    assert_eq!(&m.source[span.start_byte..span.end_byte], "「隅」（）");
}
#[test]
fn orientation_only_survives_as_degrees() {
    let m = migrate(
        "「傾けて」（回転20度）の四角を1個置く。",
        ResolvedInstructionLanguage::Ja,
    );
    assert_eq!(m.source, "回転20度の四角を1個置く。");
    let en = migrate(
        r#"Place one red square with orientation "tilted" (rotated 45 degrees)."#,
        ResolvedInstructionLanguage::En,
    );
    assert_eq!(en.source, "Place one red square rotated 45 degrees.");
}
#[test]
fn a_row_keeps_the_angle_of_each_line() {
    let m = migrate(
        "下端に緑の縦線を横に十本並べる。",
        ResolvedInstructionLanguage::Ja,
    );
    assert_eq!(m.class, "N");
    assert!(
        m.source
            .starts_with("「下端」（横0〜1、縦0.9〜1）に回転90度の緑の線"),
        "{m:?}"
    );
}
#[test]
fn macro_names_do_not_restore_the_retired_lexicon() {
    assert_eq!(SAIJIKI_ASSET_ID, "inku.saijiki.v5");
    assert!(project_macro_semantic_ref("katamuki", "斜め").is_none());
    assert!(project_macro_semantic_ref("basho", "中心").is_none());
}

#[test]
fn a_rotated_dimension_pair_and_a_compound_place_stay_whole() {
    let m = migrate(
        "右上に、幅0.330184、高さ0.165092の黒の斜めの四角を1個置く。",
        ResolvedInstructionLanguage::Ja,
    );
    assert!(
        m.source.starts_with("「右上」（横0〜1、縦0〜1/3）に、回転"),
        "{m:?}"
    );
    assert!(m.source.contains("幅0.330184、高さ0.165092の"));
}

#[test]
fn a_composed_line_keeps_its_named_range_and_an_explicit_length() {
    let m = migrate(
        "右上の四半分（横1/2〜1、縦0〜1/2）に、白の細いチョークの薄い刷きの斜めのごく大きな線を1個引く。",
        ResolvedInstructionLanguage::Ja,
    );
    assert!(
        m.source
            .starts_with("右上の四半分（横1/2〜1、縦0〜1/2）に、回転"),
        "{m:?}"
    );
    assert!(m.source.contains("長さ0.42の線"));
}

#[test]
fn rows_follow_the_long_axis_only_when_it_matches_the_words() {
    let vertical = migrate(
        "右半分（横1/2〜1、縦0〜1）に、長さ0.786151の白のごく細いペンの水平の線を垂直に4個並べる。",
        ResolvedInstructionLanguage::Ja,
    );
    assert!(
        vertical
            .source
            .starts_with("右半分（横1/2〜1、縦0〜1）に、回転0度の"),
        "{vertical:?}"
    );
    assert!(vertical.source.ends_with("線を4個並べる。"));
    let horizontal = migrate(
        "右端に、赤い円を水平に4個並べる。",
        ResolvedInstructionLanguage::Ja,
    );
    assert!(
        horizontal
            .source
            .contains("横0.125、縦0.5から横0.875、縦0.5まで"),
        "{horizontal:?}"
    );
}

#[test]
fn crescent_width_preserves_the_size_and_a_neighbour() {
    let m = migrate(
        "黒の大きな三日月の弧を1個引く。\n中心に、赤い小さな円を1個置く。",
        ResolvedInstructionLanguage::Ja,
    );
    assert_eq!(m.reason, None, "{m:?}");
    assert!(
        m.source
            .starts_with("黒の幅0.36の三日月の弧を1個引く。\n「中心」")
    );
    assert!(m.source.ends_with("直径0.12の円を1個置く。"));
}

#[test]
fn crescent_width_is_a_dimension_in_both_languages() {
    let limits = MacroExpansionLimits {
        max_invocations: 16,
        max_depth: 16,
        max_evaluation_steps: 1000,
        max_nodes_per_invocation: 100,
        max_total_nodes: 500,
    };
    for (lang, s) in [
        (
            ResolvedInstructionLanguage::Ja,
            "幅0.36の赤い三日月の弧を1個置く。",
        ),
        (
            ResolvedInstructionLanguage::En,
            "Place one red crescent arc width 0.36.",
        ),
    ] {
        let doc = NormalizedDdlDocument::new(s, lang, vec![]).unwrap();
        let result = common::compile_ddl_to_score(
            doc,
            &[],
            Some(23),
            limits,
            ScoreLoweringContext::resolve("square", inku_score::Color::White).unwrap(),
            ScoreErrorPolicy::OmitAndContinue,
        );
        let size = result.score().unwrap().instructions[0].size.unwrap();
        assert_eq!(size.x, 0.36);
        assert!((size.y - 0.36 / inku_score::crescent_reference_aspect_ratio()).abs() < 1e-12);
    }
}

#[test]
fn a_cycle_keeps_both_member_sizes_and_the_next_sentence() {
    let group = "黒い小さな四角と白い小さな四角を交互に三十二個並べる。";
    let m = migrate(
        &format!("{group}\n赤い大きな円を1個置く。"),
        ResolvedInstructionLanguage::Ja,
    );
    assert_eq!(m.class, "N", "{m:?}");
    assert_eq!(
        m.source,
        "黒い一辺0.12の四角と白い一辺0.12の四角を交互に三十二個並べる。\n赤い直径0.36の円を1個置く。"
    );
}

#[test]
fn retired_words_are_not_direct_ddl_in_either_language() {
    let limits = MacroExpansionLimits {
        max_invocations: 16,
        max_depth: 16,
        max_evaluation_steps: 1000,
        max_nodes_per_invocation: 100,
        max_total_nodes: 500,
    };
    for (ja, en) in [
        ("中心に円を置く。", "Place a circle at center."),
        ("斜めの線を引く。", "Draw a diagonal line."),
        ("小さな円を置く。", "Place a small circle."),
        ("全幅の線を引く。", "Draw a full-width line."),
        (
            "円を置く。前の円に接する円を置く。",
            "Place a circle. Place a circle touching the previous circle.",
        ),
    ] {
        for (text, lang) in [
            (ja, ResolvedInstructionLanguage::Ja),
            (en, ResolvedInstructionLanguage::En),
        ] {
            let doc = NormalizedDdlDocument::new(text, lang, vec![]).unwrap();
            let result = compile_typed_ddl(doc, &[], Some(23), limits);
            assert!(
                !result.holes.is_empty() || !result.blocking_diagnostics.is_empty(),
                "{text}"
            );
            assert!(stage15_transformation_input(&result).is_err(), "{text}");
        }
    }
}

#[test]
fn a_swaying_row_without_jitter_can_change_domain() {
    let row = "上半分（横0〜1、縦0〜1/2）に、小さくゆるやかに波打つ灰の太いガッシュの薄い刷きの水平の横長の大きな四角を斜めに7個並べる。";
    let m = migrate(row, ResolvedInstructionLanguage::Ja);
    assert_eq!(m.class, "N", "{m:?}");
    assert!(m.source.contains("から横"), "{m:?}");
}

#[test]
fn english_compound_place_keeps_the_reference_inside_the_quote() {
    let m = migrate(
        "Draw one tall thick gouache vertical black line at lower left. Place one small purple chalk circle at the top of the previous line.",
        ResolvedInstructionLanguage::En,
    );
    assert!(
        m.source.contains(r#"at "top of the previous line" ("#),
        "{m:?}"
    );
    assert!(!m.source.contains(" ."));
}

#[test]
fn a_parsed_location_does_not_prove_the_scene_used_it() {
    let definition = MacroDefinition::from_json(
        &serde_json::json!({
            "schema":"inku.macro-definition.v1","namespace":"Scene","heading":"枯草",
            "version":"1.0.0","parameters":{},"components":{},
            "body":[{"op":"emit","binding":null,"fields":{
                "shape":{"expr":"semantic_ref","category":"shape","id":"circle"},
                "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                "color":{"expr":"semantic_ref","category":"color","id":"red"},
                "position_x":{"expr":"exact_decimal","value":"0.5"},
                "position_y":{"expr":"exact_decimal","value":"0.5"},
                "radius":{"expr":"exact_decimal","value":"0.1"}
            }}]
        })
        .to_string(),
    )
    .unwrap();
    let id = definition.identity().unwrap();
    let lock = MacroLock::new(
        id.qualified_name(),
        id.version(),
        format!("sha256:{}", id.full_digest_hex()),
    )
    .unwrap();
    for source in ["下端に｛枯草｝を2個置く。", "下端に｛枯草｝を置く。"] {
        let doc =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, vec![lock.clone()])
                .unwrap();
        let m = migrate_document_from_saijiki_v4(
            &doc,
            std::slice::from_ref(&definition),
            Some(23),
            ScoreLoweringContext::resolve("square", inku_score::Color::White).unwrap(),
        );
        assert_eq!(m.class, "R", "{m:?}");
        assert_eq!(m.reason, Some("score_mismatch"));
        assert_eq!(m.source, source);
    }
}

#[test]
fn a_reference_before_scatter_keeps_the_source_owner() {
    let m = migrate(
        "Draw one thin black pen line from the previous ellipse toward the left edge. Scatter forty-five gray cloudforms across the whole canvas.",
        ResolvedInstructionLanguage::En,
    );
    assert!(
        m.source
            .contains("from the previous ellipse toward. Scatter"),
        "{m:?}"
    );
}

#[test]
fn a_prefixed_placement_preserves_target_boundaries_and_lowercases_the_verb() {
    let m = migrate(
        "Fill background with gray. Draw one thick gouache green line vertically.",
        ResolvedInstructionLanguage::En,
    );
    assert_eq!(m.class, "U", "{m:?}");
    assert_eq!(m.targets.len(), 1);
    let target = &m.targets[0];
    assert_eq!(
        &m.source[target.start_byte..target.end_byte],
        r#""vertically" ()"#
    );
    assert!(
        m.source.ends_with("(), draw one thick gouache green line."),
        "{m:?}"
    );
}
