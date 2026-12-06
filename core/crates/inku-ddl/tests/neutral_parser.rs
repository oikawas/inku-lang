use std::collections::HashSet;

use inku_ddl::{
    CanonicalPreviousReference, CanonicalRelationForm, MarkerId, NEUTRAL_LEXEME_PARSER_SCHEMA_ID,
    NeutralDiagnosticKind, NeutralTokenKind, NormalizedDdlDocument, ResolvedInstructionLanguage,
    parse_neutral_lexemes, project_macro_semantic_ref, saijiki_asset,
};
use serde::Deserialize;

const FIXTURE: &str = include_str!("fixtures/neutral-parser-v5.json");

#[test]
fn direction_surfaces_are_recognized_without_rewriting_source() {
    for (language, source) in [
        (
            ResolvedInstructionLanguage::Ja,
            "中心に、横線を縦に三本並べる。",
        ),
        (
            ResolvedInstructionLanguage::En,
            "arrange three horizontal lines vertically at center.",
        ),
    ] {
        let document = NormalizedDdlDocument::new(source, language, vec![]).unwrap();
        let parsed = parse_neutral_lexemes(&document);
        assert!(
            parsed.diagnostics.is_empty(),
            "{source}: {:?}",
            parsed.diagnostics
        );
        assert_eq!(document.source(), source);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    schema: String,
    version: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    language: String,
    source: String,
    expected_tokens: Vec<ExpectedToken>,
    expected_diagnostics: Vec<ExpectedDiagnostic>,
    recognized_delivery_count: usize,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct ExpectedToken {
    kind: String,
    surface: String,
    start_byte: usize,
    end_byte: usize,
    #[serde(default)]
    asset_id: Option<String>,
    #[serde(default)]
    category_key: Option<String>,
    #[serde(default)]
    canonical_surface_ja: Option<String>,
    #[serde(default)]
    relation_type: Option<String>,
    #[serde(default)]
    canonical_relation_kind: Option<String>,
    #[serde(default)]
    relation_form: Option<String>,
    #[serde(default)]
    previous_reference: Option<String>,
    #[serde(default)]
    modifier_dimension: Option<String>,
    #[serde(default)]
    modifier_value: Option<String>,
    #[serde(default)]
    value: Option<u64>,
    #[serde(default)]
    geometry_keyword: Option<String>,
    #[serde(default)]
    decimal_coefficient: Option<i128>,
    #[serde(default)]
    decimal_scale: Option<u32>,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct ExpectedDiagnostic {
    kind: String,
    surface: String,
    start_byte: usize,
    end_byte: usize,
    recognized: bool,
}

#[test]
fn fixture_known_answers_are_source_preserving_and_meaning_neutral() {
    let fixture = load_fixture();
    for case in fixture.cases {
        let document = NormalizedDdlDocument::new(
            case.source.clone(),
            parse_language(&case.language, &case.id),
            Vec::new(),
        )
        .unwrap_or_else(|error| panic!("{}: unexpected document diagnostic: {error}", case.id));
        let before = document.source().as_bytes().to_vec();

        let result = parse_neutral_lexemes(&document);

        assert_eq!(document.source().as_bytes(), before, "{}", case.id);
        assert_eq!(
            result.tokens.iter().map(project_token).collect::<Vec<_>>(),
            case.expected_tokens,
            "{}",
            case.id
        );
        assert_eq!(
            result
                .diagnostics
                .iter()
                .map(project_diagnostic)
                .collect::<Vec<_>>(),
            case.expected_diagnostics,
            "{}",
            case.id
        );
        assert_eq!(
            result.recognized_delivery_count, case.recognized_delivery_count,
            "{}",
            case.id
        );
    }
}

#[test]
fn every_delivery_has_an_exact_non_overlapping_utf8_source_span() {
    let fixture = load_fixture();
    for case in fixture.cases {
        let document = NormalizedDdlDocument::new(
            case.source,
            parse_language(&case.language, &case.id),
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        let source = document.source();
        let mut deliveries = result
            .tokens
            .iter()
            .map(|token| {
                (
                    token.span.start_byte,
                    token.span.end_byte,
                    token.surface.as_str(),
                )
            })
            .chain(result.diagnostics.iter().map(|diagnostic| {
                (
                    diagnostic.span.start_byte,
                    diagnostic.span.end_byte,
                    diagnostic.surface.as_str(),
                )
            }))
            .collect::<Vec<_>>();
        deliveries.sort_by_key(|(start, end, _)| (*start, *end));

        for (start, end, surface) in &deliveries {
            assert!(source.is_char_boundary(*start), "{}", case.id);
            assert!(source.is_char_boundary(*end), "{}", case.id);
            assert_eq!(&source[*start..*end], *surface, "{}", case.id);
        }
        assert!(
            deliveries.windows(2).all(|pair| pair[0].1 <= pair[1].0),
            "{}",
            case.id
        );
        assert!(
            result
                .tokens
                .windows(2)
                .all(|pair| pair[0].span.end_byte <= pair[1].span.start_byte),
            "{}",
            case.id
        );
        assert!(
            result
                .diagnostics
                .windows(2)
                .all(|pair| pair[0].span.end_byte <= pair[1].span.start_byte),
            "{}",
            case.id
        );
    }
}

#[test]
fn bilingual_surfaces_share_the_same_canonical_asset_row() {
    let fixture = load_fixture();
    let canonical_row = |case_id: &str, surface: &str| {
        let case = fixture
            .cases
            .iter()
            .find(|case| case.id == case_id)
            .unwrap();
        let document = NormalizedDdlDocument::new(
            case.source.clone(),
            parse_language(&case.language, case_id),
            Vec::new(),
        )
        .unwrap();
        parse_neutral_lexemes(&document)
            .tokens
            .into_iter()
            .find_map(|token| match token.kind {
                NeutralTokenKind::SaijikiWord {
                    asset_id,
                    category_key,
                    canonical_surface_ja,
                } if token.surface == surface => {
                    Some((asset_id, category_key, canonical_surface_ja))
                }
                _ => None,
            })
            .unwrap()
    };

    assert_eq!(
        canonical_row("ja-longest-source-and-hole", "画用紙"),
        canonical_row("en-case-longest-source-and-hole", "Drawing Paper")
    );
}

#[test]
fn typed_english_grammar_preserves_source_and_canonical_row_identity() {
    let parse = |source: &str| {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        parse_neutral_lexemes(&document)
    };

    for (source, expected_surfaces) in [
        ("swaying narrowly", ["swaying", "narrowly"]),
        ("sways narrowly", ["sways", "narrowly"]),
        ("SWAYS NARROWLY", ["SWAYS", "NARROWLY"]),
    ] {
        let result = parse(source);
        assert!(result.diagnostics.is_empty(), "{source}");
        assert_eq!(result.recognized_delivery_count, 2, "{source}");
        let words = result
            .tokens
            .iter()
            .filter_map(|token| match &token.kind {
                NeutralTokenKind::SaijikiWord {
                    category_key,
                    canonical_surface_ja,
                    ..
                } => Some((
                    token.surface.as_str(),
                    category_key.as_str(),
                    canonical_surface_ja.as_str(),
                    &source[token.span.start_byte..token.span.end_byte],
                )),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            words,
            [
                (
                    expected_surfaces[0],
                    "yuragi",
                    "揺れる",
                    expected_surfaces[0]
                ),
                (
                    expected_surfaces[1],
                    "yuragi",
                    "小さく",
                    expected_surfaces[1]
                ),
            ],
            "{source}"
        );
    }

    for (canonical, derived, expected_surface_ja) in [
        ("undulating", "undulates", "波打つ"),
        ("swaying", "sways", "揺れる"),
    ] {
        let mut identities = Vec::new();
        for source in [canonical, derived] {
            let result = parse(source);
            assert!(result.diagnostics.is_empty(), "{source}");
            assert_eq!(result.recognized_delivery_count, 1, "{source}");
            let token = result.tokens.first().unwrap();
            assert_eq!(token.surface, source);
            assert_eq!(&source[token.span.start_byte..token.span.end_byte], source);
            let NeutralTokenKind::SaijikiWord {
                category_key,
                canonical_surface_ja,
                ..
            } = &token.kind
            else {
                panic!("{source}: expected one Saijiki word");
            };
            assert_eq!(category_key, "yuragi");
            assert_eq!(canonical_surface_ja, expected_surface_ja);
            identities.push((category_key.clone(), canonical_surface_ja.clone()));
        }
        assert_eq!(identities[0], identities[1]);
    }

    let semantic_values = |source: &str| {
        let mut values = parse(source)
            .tokens
            .into_iter()
            .filter_map(|token| match token.kind {
                NeutralTokenKind::SaijikiWord {
                    category_key,
                    canonical_surface_ja,
                    ..
                } => Some((category_key, canonical_surface_ja)),
                _ => None,
            })
            .collect::<Vec<_>>();
        values.sort();
        values
    };
    assert_eq!(
        semantic_values("the circle sways narrowly"),
        semantic_values("the circle narrowly sways")
    );

    for source in [
        "swayed",
        "swung",
        "undulated",
        "trembled",
        "finer",
        "finest",
        "xswaysy",
        "finelyish",
        // The retired amplitude forms and the adjectives of the current adverbs.
        "fine",
        "finely",
        "largely",
        "narrow",
        "broad",
        // The retired aliases, rewritten to their words by the v2 migration.
        "trembling",
        "trembles",
        "blurring",
        "middle",
    ] {
        let result = parse(source);
        assert!(
            result
                .tokens
                .iter()
                .all(|token| !matches!(token.kind, NeutralTokenKind::SaijikiWord { .. }))
        );
        assert_eq!(result.diagnostics.len(), 1, "{source}");
        assert_eq!(result.diagnostics[0].kind, NeutralDiagnosticKind::Unknown);
        assert_eq!(result.diagnostics[0].surface, source);
        assert_eq!(result.diagnostics[0].span.start_byte, 0);
        assert_eq!(result.diagnostics[0].span.end_byte, source.len());
    }
}

#[test]
fn the_center_row_is_read_by_its_own_words_and_not_by_the_retired_aliases() {
    // 中央 and middle were accepted spellings of the center row in v1; the v2
    // migration rewrote them to 中心 and center, and v2 does not read them.
    for (language, source) in [
        (ResolvedInstructionLanguage::Ja, "中央"),
        (ResolvedInstructionLanguage::Ja, "震える"),
        (ResolvedInstructionLanguage::Ja, "滲む"),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.tokens.is_empty(), "{source}");
        assert_eq!(result.diagnostics.len(), 1, "{source}");
        assert_eq!(result.diagnostics[0].kind, NeutralDiagnosticKind::Unknown);
        assert_eq!(result.diagnostics[0].surface, source);
    }
    for (language, source, canonical_surface_ja) in [
        (ResolvedInstructionLanguage::Ja, "中心", "中心"),
        (ResolvedInstructionLanguage::En, "center", "中心"),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = parse_neutral_lexemes(&document);

        assert!(result.diagnostics.is_empty(), "{source}");
        assert_eq!(result.tokens.len(), 1, "{source}");
        assert_eq!(result.recognized_delivery_count, 1, "{source}");
        let token = &result.tokens[0];
        assert_eq!(token.surface, source);
        assert_eq!(
            &document.source()[token.span.start_byte..token.span.end_byte],
            source
        );
        let NeutralTokenKind::SaijikiWord {
            category_key,
            canonical_surface_ja: actual_surface_ja,
            ..
        } = &token.kind
        else {
            panic!("{source}: expected one Saijiki word");
        };
        assert_eq!(category_key, "basho");
        assert_eq!(actual_surface_ja, canonical_surface_ja);
        assert_eq!(
            project_macro_semantic_ref(category_key, actual_surface_ja)
                .unwrap()
                .canonical_id,
            "center"
        );
    }
}

#[test]
fn closed_cardinal_grammar_maps_standard_forms_to_one_exact_number() {
    let cases = [
        (ResolvedInstructionLanguage::Ja, "ひとつ", 1),
        (ResolvedInstructionLanguage::Ja, "ふたつ", 2),
        (ResolvedInstructionLanguage::Ja, "みっつ", 3),
        (ResolvedInstructionLanguage::Ja, "よっつ", 4),
        (ResolvedInstructionLanguage::Ja, "いつつ", 5),
        (ResolvedInstructionLanguage::Ja, "むっつ", 6),
        (ResolvedInstructionLanguage::Ja, "ななつ", 7),
        (ResolvedInstructionLanguage::Ja, "やっつ", 8),
        (ResolvedInstructionLanguage::Ja, "ここのつ", 9),
        (ResolvedInstructionLanguage::Ja, "とお", 10),
        (ResolvedInstructionLanguage::Ja, "一億二万三", 100_020_003),
        (ResolvedInstructionLanguage::En, "nineteen", 19),
        (ResolvedInstructionLanguage::En, "NINETY-NINE", 99),
        (
            ResolvedInstructionLanguage::En,
            "nine hundred and ninety-nine",
            999,
        ),
    ];

    for (language, source, value) in cases {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.diagnostics.is_empty(), "{source}");
        assert_eq!(result.tokens.len(), 1, "{source}");
        assert_eq!(result.tokens[0].span.start_byte, 0, "{source}");
        assert_eq!(result.tokens[0].span.end_byte, source.len(), "{source}");
        assert!(matches!(
            result.tokens[0].kind,
            NeutralTokenKind::ExactNumber { value: actual } if actual == value
        ));
    }
}

#[test]
fn asset_flags_drive_candidate_eligibility_without_losing_semantic_identity() {
    let asset = saijiki_asset();
    let mut active = 0;
    let mut marker_only = 0;
    let mut disabled = 0;

    // futosa and ookisa are core-modifier categories: the lexer carries them as
    // syntax modifiers, so they are not Saijiki words with a Macro semantic ref.
    for category in asset
        .categories
        .iter()
        .filter(|category| category.core_modifier.is_none())
    {
        for word in &category.words {
            let enabled = word.prompt || word.display || word.marker == Some(true);
            if enabled {
                active += 1;
                assert!(
                    project_macro_semantic_ref(&category.key, &word.surface_ja).is_some(),
                    "eligible asset row must have one canonical semantic identity: {} {}",
                    category.key,
                    word.surface_ja
                );
                if !word.prompt && !word.display {
                    marker_only += 1;
                }
            } else {
                disabled += 1;
            }
        }
    }

    // v4 offers every remaining word to the list and the reader except ばしょ's
    // 始点・終点・途中 (start, end, partway): they are read as in v3 but shown only inside
    // the relation phrases, so they stay marker-only. No row is disabled, and the two
    // core-modifier categories (futosa, ookisa) are out of the Saijiki word count. The
    // three process words (こうてい: 削り跡・塗り残し・重ね描き) are read and shown, not offered
    // to the reader (prompt false), so they count as active.
    assert_eq!((active, marker_only, disabled), (100, 3, 0));
}

#[test]
fn japanese_point_is_only_the_point_shape_and_stipple_is_its_own_word() {
    // v1 also read 点 as stipple, told apart by the words after it. v2 reads each word by
    // itself (SPEC §3.3); the v2 migration rewrote those stipple readings to 点描.
    let parse = |source: &str| {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        parse_neutral_lexemes(&document)
    };
    for source in ["点", "点の円", "点の点", "面: 点"] {
        let result = parse(source);
        let points = result
            .tokens
            .iter()
            .filter(|token| token.surface == "点")
            .collect::<Vec<_>>();
        assert_eq!(points.len(), source.matches('点').count(), "{source}");
        assert!(
            points.iter().all(|token| matches!(
                &token.kind,
                NeutralTokenKind::SaijikiWord { category_key, canonical_surface_ja, .. }
                    if category_key == "katachi" && canonical_surface_ja == "点"
            )),
            "{source}"
        );
    }

    let stipple = parse("点描の円");
    assert!(matches!(
        &stipple.tokens[0].kind,
        NeutralTokenKind::SaijikiWord { category_key, canonical_surface_ja, .. }
            if category_key == "omote" && canonical_surface_ja == "点描"
    ));
    assert!(matches!(
        &stipple.tokens[2].kind,
        NeutralTokenKind::SaijikiWord { category_key, canonical_surface_ja, .. }
            if category_key == "katachi" && canonical_surface_ja == "円"
    ));
}

#[test]
fn disabled_row_is_unknown_while_active_rows_remain_source_preserving() {
    let asset = saijiki_asset();
    // v4 keeps no disabled tombstone and no marker-only row. A word retired in
    // v4 is absent from the asset and is read as an unknown word the same way.
    let retired = "上弦".to_owned();
    assert!(
        asset
            .categories
            .iter()
            .flat_map(|category| &category.words)
            .all(|word| word.surface_ja != retired),
        "{retired} is retired in v4"
    );
    let jiyusen = asset
        .categories
        .iter()
        .flat_map(|category| {
            category
                .words
                .iter()
                .map(move |word| (category.key.as_str(), word))
        })
        .find(|(_, word)| word.surface_ja == "自由線")
        .expect("自由線 is an ordinary active row in v4");
    let normal = asset
        .categories
        .iter()
        .flat_map(|category| {
            category
                .words
                .iter()
                .map(move |word| (category.key.as_str(), word))
        })
        .find(|(_, word)| (word.prompt || word.display) && word.surface_en.is_some())
        .expect("accepted asset has a bilingual normal active row");

    let disabled_document =
        NormalizedDdlDocument::new(retired.clone(), ResolvedInstructionLanguage::Ja, Vec::new())
            .unwrap();
    let disabled_result = parse_neutral_lexemes(&disabled_document);
    assert!(disabled_result.tokens.is_empty());
    assert_eq!(disabled_result.diagnostics.len(), 1);
    assert_eq!(
        disabled_result.diagnostics[0].kind,
        NeutralDiagnosticKind::Unknown
    );
    assert_eq!(disabled_result.diagnostics[0].surface, retired);
    assert!(!disabled_result.diagnostics[0].recognized);

    for (category_key, word) in [jiyusen, normal] {
        for (language, surface) in [
            (
                ResolvedInstructionLanguage::Ja,
                Some(word.surface_ja.as_str()),
            ),
            (ResolvedInstructionLanguage::En, word.surface_en.as_deref()),
        ] {
            let Some(surface) = surface else {
                continue;
            };
            let document = NormalizedDdlDocument::new(surface, language, Vec::new()).unwrap();
            let result = parse_neutral_lexemes(&document);
            assert!(result.diagnostics.is_empty(), "{category_key}/{surface}");
            assert!(result.tokens.iter().any(|token| {
                token.span.start_byte == 0
                    && token.span.end_byte == surface.len()
                    && matches!(
                        &token.kind,
                        NeutralTokenKind::SaijikiWord {
                            category_key: actual_category,
                            canonical_surface_ja,
                            ..
                        } if actual_category == category_key
                            && canonical_surface_ja == &word.surface_ja
                    )
            }));
        }
    }

    let source = format!("{} {}", retired, normal.1.surface_ja);
    let document =
        NormalizedDdlDocument::new(source.clone(), ResolvedInstructionLanguage::Ja, Vec::new())
            .unwrap();
    let result = parse_neutral_lexemes(&document);
    assert!(result.tokens.iter().any(|token| {
        token.surface == normal.1.surface_ja
            && matches!(
                &token.kind,
                NeutralTokenKind::SaijikiWord { category_key, .. }
                    if category_key == normal.0
            )
    }));
    assert!(result.diagnostics.iter().any(|diagnostic| {
        diagnostic.kind == NeutralDiagnosticKind::Unknown
            && diagnostic.surface == retired
            && source[diagnostic.span.start_byte..diagnostic.span.end_byte] == diagnostic.surface
    }));
    for token in &result.tokens {
        assert_eq!(
            &source[token.span.start_byte..token.span.end_byte],
            token.surface
        );
    }
    let mut spans = result
        .tokens
        .iter()
        .map(|token| token.span)
        .chain(result.diagnostics.iter().map(|diagnostic| diagnostic.span))
        .collect::<Vec<_>>();
    spans.sort_by_key(|span| (span.start_byte, span.end_byte));
    assert!(
        spans
            .windows(2)
            .all(|pair| pair[0].end_byte <= pair[1].start_byte)
    );
}

#[test]
fn false_positive_and_macro_cases_never_emit_saijiki_tokens() {
    let fixture = load_fixture();
    for case_id in [
        "en-substring-false-positives",
        "ja-substring-and-qualified-macro-unknown",
    ] {
        let case = fixture
            .cases
            .iter()
            .find(|case| case.id == case_id)
            .unwrap();
        let document = NormalizedDdlDocument::new(
            case.source.clone(),
            parse_language(&case.language, case_id),
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.tokens.iter().all(|token| !matches!(
            token.kind,
            NeutralTokenKind::SaijikiWord { .. } | NeutralTokenKind::SaijikiRelation { .. }
        )));
    }
}

#[test]
fn fixture_schema_case_count_ids_and_required_cases_are_guarded() {
    let fixture = load_fixture();
    assert_eq!(
        NEUTRAL_LEXEME_PARSER_SCHEMA_ID,
        "inku.neutral-lexeme-parser.v16"
    );
    assert_eq!(fixture.schema, "inku.neutral-lexeme-parser-fixture.v7");
    assert_eq!(fixture.version, 7);
    assert_eq!(fixture.cases.len(), 32);
    assert_eq!(FIXTURE.as_bytes().last(), Some(&b'\n'));

    let ids = fixture
        .cases
        .iter()
        .map(|case| case.id.as_str())
        .collect::<HashSet<_>>();
    assert_eq!(ids.len(), fixture.cases.len());
    for required in [
        "ja-longest-source-and-hole",
        "en-case-longest-source-and-hole",
        "ja-relation-longest",
        "en-relation-longest",
        "ja-exact-number-equivalence",
        "en-exact-number-equivalence",
        "ja-qualitative-quantities-remain-holes",
        "en-qualitative-quantities-remain-holes",
        "en-substring-false-positives",
        "ja-substring-and-qualified-macro-unknown",
        "separator-only-source",
        "ja-full-relation-literal",
        "en-full-relation-literal-case",
        "ja-unknown-resync-known-suffix",
        "ja-general-exact-cardinals",
        "en-general-exact-cardinals",
        "numeric-negative-forms",
        "en-explicit-geometry-decimals",
        "ja-explicit-geometry-decimals",
        "ja-supported-counter-and-unsupported-ordinal",
        "ja-core-thinness",
        "en-core-thinness-case-insensitive",
        "ja-color-i-inflection-known",
        "ja-color-nominal-localized",
        "ja-number-counter",
        "ja-particle-known-term",
        "ja-particle-unknown-remainder",
        "ja-consecutive-known-terms",
        "ja-invalid-derived-suffix-counter",
        "ja-agglutinative-punctuation-newline",
        "ja-core-relative-scale-small",
        "en-core-relative-scale-small-case-insensitive",
    ] {
        assert!(
            ids.contains(required),
            "missing required fixture case: {required}"
        );
    }
}

#[test]
fn accepted_full_relation_literals_are_single_source_preserving_lexemes() {
    for relation in &saijiki_asset().relations {
        for (language, short_surface) in [
            (
                ResolvedInstructionLanguage::Ja,
                relation.surface_ja.as_str(),
            ),
            (
                ResolvedInstructionLanguage::En,
                relation.surface_en.as_str(),
            ),
        ] {
            let source = format!("{short_surface}.");
            let document = NormalizedDdlDocument::new(source, language, Vec::new())
                .expect("accepted short relation forms a document");
            let result = parse_neutral_lexemes(&document);
            assert!(result.diagnostics.is_empty(), "{short_surface}");
            assert_eq!(result.tokens.len(), 1, "{short_surface}");
            let NeutralTokenKind::SaijikiRelation {
                relation_type,
                canonical_identity,
                ..
            } = &result.tokens[0].kind
            else {
                panic!("{short_surface}: expected relation token");
            };
            assert_eq!(relation_type, &relation.relation_type, "{short_surface}");
            assert_eq!(
                canonical_identity.kind.as_str(),
                relation.relation_type,
                "{short_surface}"
            );
            assert_eq!(
                canonical_identity.form,
                CanonicalRelationForm::Short,
                "{short_surface}"
            );
            assert_eq!(
                canonical_identity.previous_reference, None,
                "{short_surface}"
            );
        }

        for (language, literals) in [
            (ResolvedInstructionLanguage::Ja, &relation.literals_ja),
            (ResolvedInstructionLanguage::En, &relation.literals_en),
        ] {
            for literal in literals {
                let source = format!("{literal}.");
                let document = NormalizedDdlDocument::new(source.clone(), language, Vec::new())
                    .expect("accepted relation literal forms a document");
                let result = parse_neutral_lexemes(&document);
                assert!(result.diagnostics.is_empty(), "{literal}");
                assert_eq!(result.tokens.len(), 1, "{literal}");
                let token = &result.tokens[0];
                assert_eq!(token.surface, *literal, "{literal}");
                assert_eq!(token.span.start_byte, 0, "{literal}");
                assert_eq!(token.span.end_byte, literal.len(), "{literal}");
                let NeutralTokenKind::SaijikiRelation {
                    relation_type,
                    canonical_identity,
                    ..
                } = &token.kind
                else {
                    panic!("{literal}: expected relation token");
                };
                assert_eq!(relation_type, &relation.relation_type, "{literal}");
                assert_eq!(
                    canonical_identity.kind.as_str(),
                    relation.relation_type,
                    "{literal}"
                );
                assert_eq!(
                    canonical_identity.form,
                    CanonicalRelationForm::FullLiteral,
                    "{literal}"
                );
                assert_eq!(
                    canonical_identity.previous_reference,
                    Some(if relation.relation_type == "between" {
                        CanonicalPreviousReference::PreviousTwo
                    } else {
                        CanonicalPreviousReference::PreviousOne
                    }),
                    "{literal}"
                );
            }
        }

        for literal in &relation.literals_en {
            let upper = literal.to_ascii_uppercase();
            let source = format!("{upper}.");
            let document =
                NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                    .expect("ASCII case variant forms a document");
            let result = parse_neutral_lexemes(&document);
            assert!(result.diagnostics.is_empty(), "{upper}");
            assert_eq!(result.tokens.len(), 1, "{upper}");
            assert_eq!(result.tokens[0].surface, upper);

            let embedded = format!("x{literal}y");
            let document =
                NormalizedDdlDocument::new(embedded, ResolvedInstructionLanguage::En, Vec::new())
                    .expect("embedded ASCII surface forms a document");
            assert!(
                parse_neutral_lexemes(&document)
                    .tokens
                    .iter()
                    .all(|token| !token.surface.eq_ignore_ascii_case(literal)),
                "{literal}: ASCII word boundary"
            );
        }
    }
}

#[test]
fn spec_core_thinness_is_recognized_without_swallowing_the_genitive_marker() {
    let document = NormalizedDdlDocument::new(
        "鉛筆の細い線".to_owned(),
        ResolvedInstructionLanguage::Ja,
        Vec::new(),
    )
    .expect("SPEC phrase forms a document");
    let result = parse_neutral_lexemes(&document);

    assert!(result.diagnostics.is_empty());
    assert_eq!(
        result
            .tokens
            .iter()
            .map(|token| token.surface.as_str())
            .collect::<Vec<_>>(),
        ["鉛筆", "の", "細い", "線"]
    );
    let thinness = result
        .tokens
        .iter()
        .find_map(|token| match token.kind {
            NeutralTokenKind::CoreModifier(identity) => Some((token.span, identity)),
            _ => None,
        })
        .expect("SPEC phrase has one typed core modifier");
    assert_eq!(
        &document.source()[thinness.0.start_byte..thinness.0.end_byte],
        "細い"
    );
    assert_eq!(thinness.1.dimension.as_str(), "thinness");
    assert_eq!(thinness.1.value.as_str(), "fine");
}

#[test]
fn core_thinness_has_two_closed_bilingual_source_preserving_identities() {
    for (source, language, expected_surface, expected_value) in [
        ("細い線", ResolvedInstructionLanguage::Ja, "細い", "fine"),
        (
            "ごく細い線",
            ResolvedInstructionLanguage::Ja,
            "ごく細い",
            "extra_fine",
        ),
        ("thin line", ResolvedInstructionLanguage::En, "thin", "fine"),
        (
            "VERY THIN line",
            ResolvedInstructionLanguage::En,
            "VERY THIN",
            "extra_fine",
        ),
    ] {
        let document = NormalizedDdlDocument::new(source.to_owned(), language, Vec::new()).unwrap();
        let result = parse_neutral_lexemes(&document);
        let modifiers = result
            .tokens
            .iter()
            .filter_map(|token| match token.kind {
                NeutralTokenKind::CoreModifier(identity) => Some((token, identity)),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert!(
            result.diagnostics.is_empty(),
            "{source}: {:?}",
            result.diagnostics
        );
        assert_eq!(modifiers.len(), 1, "{source}");
        assert_eq!(modifiers[0].0.surface, expected_surface, "{source}");
        assert_eq!(modifiers[0].1.dimension.as_str(), "thinness", "{source}");
        assert_eq!(modifiers[0].1.value.as_str(), expected_value, "{source}");
        assert_eq!(
            &document.source()[modifiers[0].0.span.start_byte..modifiers[0].0.span.end_byte],
            expected_surface,
            "{source}"
        );
    }
}

#[test]
fn core_thinness_respects_ja_and_en_word_boundaries() {
    for (source, language) in [
        ("極細い", ResolvedInstructionLanguage::Ja),
        ("xthiny", ResolvedInstructionLanguage::En),
        ("thinner", ResolvedInstructionLanguage::En),
        ("xvery thiny", ResolvedInstructionLanguage::En),
        ("very thinner", ResolvedInstructionLanguage::En),
    ] {
        let document = NormalizedDdlDocument::new(source.to_owned(), language, Vec::new())
            .expect("negative boundary source forms a document");
        let result = parse_neutral_lexemes(&document);
        assert!(
            result
                .tokens
                .iter()
                .all(|token| !matches!(token.kind, NeutralTokenKind::CoreModifier(_))),
            "{source}"
        );
    }
}

#[test]
fn core_relative_scale_uses_closed_bilingual_boundaries_and_ja_head_context() {
    for (source, language, expected_surface, expected_value) in [
        (
            "小さな円",
            ResolvedInstructionLanguage::Ja,
            "小さな",
            "small",
        ),
        (
            "小さい円",
            ResolvedInstructionLanguage::Ja,
            "小さい",
            "small",
        ),
        (
            "ごく小さな円",
            ResolvedInstructionLanguage::Ja,
            "ごく小さな",
            "very_small",
        ),
        (
            "ごく小さい円",
            ResolvedInstructionLanguage::Ja,
            "ごく小さい",
            "very_small",
        ),
        (
            "普通の大きさの円",
            ResolvedInstructionLanguage::Ja,
            "普通の大きさ",
            "normal",
        ),
        (
            "大きな円",
            ResolvedInstructionLanguage::Ja,
            "大きな",
            "large",
        ),
        (
            "大きい円",
            ResolvedInstructionLanguage::Ja,
            "大きい",
            "large",
        ),
        (
            "ごく大きな円",
            ResolvedInstructionLanguage::Ja,
            "ごく大きな",
            "very_large",
        ),
        (
            "ごく大きい円",
            ResolvedInstructionLanguage::Ja,
            "ごく大きい",
            "very_large",
        ),
        (
            "SMALL circle",
            ResolvedInstructionLanguage::En,
            "SMALL",
            "small",
        ),
        (
            "very small circle",
            ResolvedInstructionLanguage::En,
            "very small",
            "very_small",
        ),
        (
            "normal-sized circle",
            ResolvedInstructionLanguage::En,
            "normal-sized",
            "normal",
        ),
        (
            "large circle",
            ResolvedInstructionLanguage::En,
            "large",
            "large",
        ),
        (
            "very large circle",
            ResolvedInstructionLanguage::En,
            "very large",
            "very_large",
        ),
        (
            "小さな赤いペンの円",
            ResolvedInstructionLanguage::Ja,
            "小さな",
            "small",
        ),
        (
            "large red pen circle",
            ResolvedInstructionLanguage::En,
            "large",
            "large",
        ),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = parse_neutral_lexemes(&document);
        let modifiers = result
            .tokens
            .iter()
            .filter_map(|token| match &token.kind {
                NeutralTokenKind::CoreModifier(identity)
                    if identity.dimension.as_str() == "relative_scale" =>
                {
                    Some((token.surface.as_str(), identity.value.as_str()))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(modifiers, [(expected_surface, expected_value)], "{source}");
    }

    for (source, language) in [
        ("大小さな円", ResolvedInstructionLanguage::Ja),
        ("未知小さな円", ResolvedInstructionLanguage::Ja),
        ("未知 小さな円", ResolvedInstructionLanguage::Ja),
        (" 小さな円", ResolvedInstructionLanguage::Ja),
        ("小さな", ResolvedInstructionLanguage::Ja),
        ("小さな紙", ResolvedInstructionLanguage::Ja),
        ("smallish circle", ResolvedInstructionLanguage::En),
        ("larger circle", ResolvedInstructionLanguage::En),
        ("Nature.small circle", ResolvedInstructionLanguage::En),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(
            result.tokens.iter().all(|token| !matches!(
                &token.kind,
                NeutralTokenKind::CoreModifier(identity)
                    if identity.dimension.as_str() == "relative_scale"
            )),
            "{source}: relative scale must fail closed"
        );
    }
}

#[test]
fn japanese_color_inflection_classes_keep_canonical_identity_and_exact_surface() {
    for (source, canonical_surface_ja) in [
        ("白い", "白"),
        ("黒い円", "黒"),
        ("青い", "青"),
        ("赤い", "赤"),
        ("灰色", "灰"),
        ("紫色", "紫"),
    ] {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        let color = result
            .tokens
            .iter()
            .find(|token| {
                matches!(
                    &token.kind,
                    NeutralTokenKind::SaijikiWord { category_key, .. } if category_key == "iro"
                )
            })
            .unwrap_or_else(|| panic!("{source}: expected color"));
        let NeutralTokenKind::SaijikiWord {
            canonical_surface_ja: actual,
            ..
        } = &color.kind
        else {
            unreachable!();
        };
        assert_eq!(actual, canonical_surface_ja, "{source}");
        assert_eq!(
            &document.source()[color.span.start_byte..color.span.end_byte],
            color.surface,
            "{source}"
        );
    }

    for source in ["緑い", "灰い", "極黒い"] {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        assert!(
            parse_neutral_lexemes(&document)
                .tokens
                .iter()
                .all(|token| !matches!(
                    &token.kind,
                    NeutralTokenKind::SaijikiWord { category_key, .. } if category_key == "iro"
                )),
            "{source}"
        );
    }
}

#[test]
fn japanese_counters_are_syntax_only_after_exact_numbers() {
    for (source, number_surface, counter_surface, value) in [
        ("一本", "一", "本", 1),
        ("十二枚", "十二", "枚", 12),
        ("3個", "3", "個", 3),
    ] {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.diagnostics.is_empty(), "{source}");
        assert_eq!(result.tokens.len(), 2, "{source}");
        assert_eq!(result.tokens[0].surface, number_surface, "{source}");
        assert!(matches!(
            result.tokens[0].kind,
            NeutralTokenKind::ExactNumber { value: actual } if actual == value
        ));
        assert_eq!(result.tokens[1].surface, counter_surface, "{source}");
        assert!(matches!(
            result.tokens[1].kind,
            NeutralTokenKind::FunctionWord
        ));
    }

    for source in ["本", "一羽", "ひとつ目"] {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.tokens.is_empty(), "{source}");
        assert_eq!(result.diagnostics.len(), 1, "{source}");
        assert_eq!(result.diagnostics[0].surface, source, "{source}");
    }
}

#[test]
fn grammar_markers_preserve_typed_boundaries_multiword_case_and_unknowns() {
    let document = NormalizedDdlDocument::new(
        "円を未知".to_owned(),
        ResolvedInstructionLanguage::Ja,
        Vec::new(),
    )
    .unwrap();
    let result = parse_neutral_lexemes(&document);
    assert_eq!(
        result
            .tokens
            .iter()
            .map(|token| token.surface.as_str())
            .collect::<Vec<_>>(),
        ["円", "を"]
    );
    assert_eq!(result.diagnostics[0].surface, "未知");
    assert!(matches!(
        result.tokens[1].kind,
        NeutralTokenKind::GrammarMarker(MarkerId::JaWo)
    ));

    let spaced = NormalizedDdlDocument::new(
        "円 を 未知".to_owned(),
        ResolvedInstructionLanguage::Ja,
        Vec::new(),
    )
    .unwrap();
    let spaced = parse_neutral_lexemes(&spaced);
    assert_eq!(
        spaced
            .tokens
            .iter()
            .map(|token| token.surface.as_str())
            .collect::<Vec<_>>(),
        ["円", "を"]
    );
    assert_eq!(spaced.diagnostics[0].surface, "未知");

    for source in ["もの", "のり", "未知の小さな"] {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.tokens.iter().all(|token| !matches!(
            token.kind,
            NeutralTokenKind::GrammarMarker(_) | NeutralTokenKind::FunctionWord
        )));
        assert_eq!(result.diagnostics.len(), 1, "{source}");
        assert_eq!(result.diagnostics[0].surface, source, "{source}");
    }

    for source in ["未知 を 円", " を 円"] {
        let document = NormalizedDdlDocument::new(
            source.to_owned(),
            ResolvedInstructionLanguage::Ja,
            Vec::new(),
        )
        .unwrap();
        let result = parse_neutral_lexemes(&document);
        assert!(result.tokens.iter().all(|token| !matches!(
            token.kind,
            NeutralTokenKind::GrammarMarker(_) | NeutralTokenKind::FunctionWord
        )));
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.surface == "を")
        );
    }

    let source = "GROUP OF-circle qzx";
    let document = NormalizedDdlDocument::new(
        source.to_owned(),
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    let result = parse_neutral_lexemes(&document);
    let marker = result
        .tokens
        .iter()
        .find(|token| {
            matches!(
                token.kind,
                NeutralTokenKind::GrammarMarker(MarkerId::EnGroupOf)
            )
        })
        .expect("the existing fixed-space multiword marker remains case-insensitive");
    assert_eq!(marker.surface, "GROUP OF");
    assert_eq!(
        &source[marker.span.start_byte..marker.span.end_byte],
        "GROUP OF"
    );
    assert!(
        result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.surface == "qzx")
    );

    let embedded = NormalizedDdlDocument::new(
        "xgroup ofy".to_owned(),
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    assert!(parse_neutral_lexemes(&embedded).tokens.iter().all(|token| {
        !matches!(
            token.kind,
            NeutralTokenKind::GrammarMarker(MarkerId::EnGroupOf)
        )
    }));
}

fn load_fixture() -> Fixture {
    serde_json::from_str(FIXTURE).expect("fixture must be valid JSON")
}

fn parse_language(value: &str, case_id: &str) -> ResolvedInstructionLanguage {
    match value {
        "ja" => ResolvedInstructionLanguage::Ja,
        "en" => ResolvedInstructionLanguage::En,
        _ => panic!("{case_id}: invalid fixture language"),
    }
}

fn project_token(token: &inku_ddl::NeutralToken) -> ExpectedToken {
    let mut projected = ExpectedToken {
        kind: String::new(),
        surface: token.surface.clone(),
        start_byte: token.span.start_byte,
        end_byte: token.span.end_byte,
        asset_id: None,
        category_key: None,
        canonical_surface_ja: None,
        relation_type: None,
        canonical_relation_kind: None,
        relation_form: None,
        previous_reference: None,
        modifier_dimension: None,
        modifier_value: None,
        value: None,
        geometry_keyword: None,
        decimal_coefficient: None,
        decimal_scale: None,
    };
    match &token.kind {
        NeutralTokenKind::ConstrainedShape {
            canonical_surface_ja,
            constraint,
        } => {
            projected.kind = "constrained_shape".to_owned();
            projected.canonical_surface_ja = Some(canonical_surface_ja.clone());
            projected.modifier_value = Some(format!("{constraint:?}"));
        }
        NeutralTokenKind::CoreModifier(identity) => {
            projected.kind = "core_modifier".to_owned();
            projected.modifier_dimension = Some(identity.dimension.as_str().to_owned());
            projected.modifier_value = Some(identity.value.as_str().to_owned());
        }
        NeutralTokenKind::SaijikiWord {
            asset_id,
            category_key,
            canonical_surface_ja,
        } => {
            projected.kind = "saijiki_word".to_owned();
            projected.asset_id = Some(asset_id.clone());
            projected.category_key = Some(category_key.clone());
            projected.canonical_surface_ja = Some(canonical_surface_ja.clone());
        }
        NeutralTokenKind::SaijikiRelation {
            asset_id,
            relation_type,
            canonical_identity,
        } => {
            projected.kind = "saijiki_relation".to_owned();
            projected.asset_id = Some(asset_id.clone());
            projected.relation_type = Some(relation_type.clone());
            projected.canonical_relation_kind = Some(canonical_identity.kind.as_str().to_owned());
            projected.relation_form = Some(canonical_identity.form.as_str().to_owned());
            projected.previous_reference = canonical_identity
                .previous_reference
                .map(|reference| reference.as_str().to_owned());
        }
        NeutralTokenKind::GrammarMarker(_) | NeutralTokenKind::FunctionWord => {
            projected.kind = "function_word".to_owned();
        }
        NeutralTokenKind::GeometryKeyword { keyword } => {
            projected.kind = "geometry_keyword".to_owned();
            projected.geometry_keyword = Some(keyword.as_str().to_owned());
        }
        NeutralTokenKind::ExactDecimal { value } => {
            projected.kind = "exact_decimal".to_owned();
            projected.decimal_coefficient = Some(value.coefficient());
            projected.decimal_scale = Some(value.scale());
        }
        NeutralTokenKind::ExactNumber { value } => {
            projected.kind = "exact_number".to_owned();
            projected.value = Some(*value);
        }
    }
    projected
}

fn project_diagnostic(diagnostic: &inku_ddl::NeutralDiagnostic) -> ExpectedDiagnostic {
    ExpectedDiagnostic {
        kind: match diagnostic.kind {
            NeutralDiagnosticKind::Hole => "hole",
            NeutralDiagnosticKind::Conflict => "conflict",
            NeutralDiagnosticKind::Unknown => "unknown",
        }
        .to_owned(),
        surface: diagnostic.surface.clone(),
        start_byte: diagnostic.span.start_byte,
        end_byte: diagnostic.span.end_byte,
        recognized: diagnostic.recognized,
    }
}
