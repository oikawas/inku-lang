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
