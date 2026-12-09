use inku_ddl::{
    ResolvedInstructionLanguage, SaijikiProjectionError, saijiki_asset, saijiki_derived_projection,
    saijiki_derived_projection_from_asset, saijiki_marker_class_table,
    saijiki_relation_literal_table, saijiki_score_wire_maps, saijiki_word_meanings,
};

#[test]
fn generation_vocabulary_separates_default_annotations_from_surface_forms() {
    for (language, annotation, surface) in [
        (ResolvedInstructionLanguage::Ja, "(既定)", "ペン"),
        (ResolvedInstructionLanguage::En, " (default)", "pen"),
    ] {
        let projection = saijiki_derived_projection(language).unwrap();
        assert!(!projection.prompt_block.contains(annotation));
        assert!(projection.prompt_block.contains(surface));
        assert!(
            projection
                .reference_categories
                .iter()
                .any(|category| { category.words.contains(&format!("{surface}{annotation}")) })
        );
    }
}

#[test]
fn full_language_projections_preserve_python_prompt_and_marker_behavior() {
    let ja = saijiki_derived_projection(ResolvedInstructionLanguage::Ja).unwrap();
    let en = saijiki_derived_projection(ResolvedInstructionLanguage::En).unwrap();
    assert!(!en.prompt_block.contains("vertically"));
    assert!(!en.prompt_block.contains("horizontally"));
    assert!(!en.prompt_block.contains("diagonally"));
    for word in ["rectangle", "equilateral triangle", "hexagon"] {
        assert!(!en.prompt_block.contains(word));
        assert!(!en.shape_markers.iter().any(|marker| marker == word));
    }
    for word in ["細長い", "縦に長い", "正三角形", "六角形"] {
        assert!(!ja.prompt_block.contains(word));
        assert!(!ja.shape_markers.iter().any(|marker| marker == word));
    }

    assert!(ja.prompt_block.starts_with("かたち: 円、楕円、三角"));
    assert!(
        en.prompt_block
            .starts_with("forms: circle, ellipse, triangle")
    );
    assert!(!ja.prompt_block.ends_with('\n'));
    assert!(!en.prompt_block.ends_with('\n'));
    assert_eq!(ja.texture_material_enumeration.split('・').count(), 11);
    assert!(en.texture_material_enumeration.ends_with(", or digital"));
    assert_eq!(
        ja.shape_markers,
        [
            "線",
            "円",
            "楕円",
            "三角",
            "四角",
            "多角形",
            "弧",
            "自由線",
            "点",
            "雲形",
            "半円",
            "三日月"
        ]
    );
    assert_eq!(
        en.core_grammar_markers,
        [
            "line",
            "circle",
            "ellipse",
            "triangle",
            "square",
            "polygon",
            "arc",
            "free line",
            "point",
            "cloudform",
            "semicircle",
            "crescent",
            "place",
            "draw",
            "arrange",
            "scatter",
            "tile",
            "fill",
            "touching",
            "connected",
            "along",
            "crossing",
            "cutting",
            "not touching",
            "between",
            "resting on",
            "inside",
            "overlaps",
            "mirrored",
        ]
    );
    assert!(
        !ja.core_grammar_markers
            .iter()
            .any(|marker| marker == "anchor" || marker == "領域")
    );
    assert!(
        !en.core_grammar_markers
            .iter()
            .any(|marker| marker == "anchor" || marker == "region")
    );
    assert!(
        !en.core_grammar_markers
            .iter()
            .any(|marker| marker == "line-up")
    );
}

#[test]
fn ordered_marker_relation_reference_and_display_projections_match_asset_semantics() {
    let marker_classes = saijiki_marker_class_table(ResolvedInstructionLanguage::En).unwrap();
    assert_eq!(
        marker_classes
            .iter()
            .map(|row| row.marker_class.as_str())
            .collect::<Vec<_>>(),
        ["material", "color", "variation", "angle", "ratio", "place"]
    );
    assert_eq!(marker_classes[0].markers[0], "silverpoint");
    let angles = marker_classes
        .iter()
        .find(|row| row.marker_class == "angle")
        .unwrap();
    assert!(angles.markers.iter().any(|marker| marker == "left-rising"));
    assert!(angles.markers.iter().any(|marker| marker == "left-falling"));

    let relations = saijiki_relation_literal_table();
    assert_eq!(
        relations
            .iter()
            .map(|row| row.relation_type.as_str())
            .collect::<Vec<_>>(),
        [
            "along",
            "not_touching",
            "touching",
            "cutting",
            "between",
            "connected",
            "resting_on",
            "inside",
            "overlapping",
            "crossing",
            "mirrored"
        ]
    );
    assert_eq!(relations[2].literals[0], "前の線に触れる");
    assert_eq!(relations[2].literals[2], "touching the previous line");

    let ja = saijiki_derived_projection(ResolvedInstructionLanguage::Ja).unwrap();
    let en = saijiki_derived_projection(ResolvedInstructionLanguage::En).unwrap();
    // Saijiki v4 (D9 B): the four direction words are shown and handed to the reader.
    assert!(en.prompt_block.contains("left-rising"));
    assert!(en.prompt_block.contains("left-falling"));
    let angle_display = en
        .display_categories
        .iter()
        .find(|category| category.key == "katamuki")
        .unwrap();
    assert!(angle_display.words.iter().any(|word| word == "left-rising"));
    assert!(
        angle_display
            .words
            .iter()
            .any(|word| word == "left-falling")
    );
    assert!(
        !ja.reference_categories[9]
            .words
            .iter()
            .any(|word| word == "描く")
    );
    // Saijiki v4 (D10 A): the polygon is shown.
    assert!(
        en.display_categories[0]
            .words
            .iter()
            .any(|word| word == "polygon")
    );
    let aida = en.display_categories.last().unwrap();
    assert_eq!(aida.key, "aida");
    assert_eq!(aida.name_en, "relations");
    assert_eq!(
        aida.words,
        [
            "along",
            "not touching",
            "cutting",
            "between",
            "touching",
            "connected",
            "resting on",
            "inside",
            "overlaps",
            "crossing",
            "mirrored"
        ]
    );
    // The canvas ratio declaration (DDL 26) is shown last in じ, and only in
    // the display list: no category of its own, no prompt line.
    for (projection, head) in [(&ja, "画面比"), (&en, "aspect ratio")] {
        let ground = projection
            .display_categories
            .iter()
            .find(|category| category.key == "ji")
            .unwrap();
        assert_eq!(ground.words.last().map(String::as_str), Some(head));
        // Saijiki v4: 17 categories (ふとさ・おおきさ・こうてい added, したじ gone) and あいだ.
        assert_eq!(projection.display_categories.len(), 18);
        assert!(!projection.prompt_block.contains(head));
    }
}

#[test]
fn score_wire_maps_keep_order_and_explicit_surface_exclusion() {
    let maps = saijiki_score_wire_maps().unwrap();
    assert_eq!(maps.weight[0].surface, "銀筆");
    assert_eq!(maps.weight[0].score_value, "silverpoint");
    assert!(
        maps.weight
            .iter()
            .any(|pair| pair.surface == "oil paint" && pair.score_value == "oil_paint")
    );
    assert_eq!(maps.color[0].surface, "白");
    assert_eq!(maps.surface_texture[0].surface, "空");
    assert!(
        !maps
            .surface_texture
            .iter()
            .any(|pair| pair.surface == "濃い" || pair.surface == "薄い")
    );
    assert!(
        !maps
            .surface_texture
            .iter()
            .any(|pair| pair.surface == "dense" || pair.surface == "faint")
    );
}

#[test]
fn malformed_asset_returns_stable_typed_errors_without_fallback() {
    let mut value: serde_json::Value =
        serde_json::from_slice(inku_ddl::SAIJIKI_ASSET_BYTES).unwrap();
    value["categories"]
        .as_array_mut()
        .unwrap()
        .retain(|category| category["key"] != "tezawari");
    let missing_category = serde_json::from_value(value).unwrap();
    assert_eq!(
        saijiki_derived_projection_from_asset(&missing_category, ResolvedInstructionLanguage::Ja)
            .unwrap_err()
            .kind(),
        "missing_category"
    );

    let mut value: serde_json::Value =
        serde_json::from_slice(inku_ddl::SAIJIKI_ASSET_BYTES).unwrap();
    value["categories"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|category| category["key"] == "katachi")
        .unwrap()["marker_order_en"] = serde_json::json!(["line"]);
    let mismatched_order = serde_json::from_value(value).unwrap();
    assert!(matches!(
        saijiki_derived_projection_from_asset(&mismatched_order, ResolvedInstructionLanguage::En),
        Err(SaijikiProjectionError::MarkerOrderMismatch { .. })
    ));

    let mut value: serde_json::Value =
        serde_json::from_slice(inku_ddl::SAIJIKI_ASSET_BYTES).unwrap();
    value["categories"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|category| category["key"] == "katachi")
        .unwrap()["marker_order_en"] = serde_json::json!([
        "line",
        "line",
        "circle",
        "ellipse",
        "triangle",
        "square",
        "polygon",
        "arc",
        "cloudform"
    ]);
    let duplicate_order = serde_json::from_value(value).unwrap();
    assert_eq!(
        saijiki_derived_projection_from_asset(&duplicate_order, ResolvedInstructionLanguage::En)
            .unwrap_err()
            .kind(),
        "duplicate_marker_member"
    );
}

/// Shared sentences are said once only where that is shorter (BIII ②-1, 2026-12-09): the
/// English swaying and undulating share only "Not on points.", which a line naming both words
/// would make longer, so each keeps it on its own line.
#[test]
fn word_meanings_say_a_shared_sentence_once_only_where_that_is_shorter() {
    let meanings = saijiki_word_meanings(ResolvedInstructionLanguage::En).unwrap();
    for word in ["swaying: ", "undulating: "] {
        let line = meanings
            .lines()
            .find(|line| line.starts_with(word))
            .unwrap();
        assert!(line.ends_with(" Not on points."), "{line}");
    }
    assert!(!meanings.contains("swaying, undulating: "), "{meanings}");
    let meanings = saijiki_word_meanings(ResolvedInstructionLanguage::Ja).unwrap();
    assert!(
        meanings
            .lines()
            .any(|line| line == "揺れる・波打つ: 線と弧の端は動かさない。点には効かない。"),
        "{meanings}"
    );
}

#[test]
fn word_meanings_give_the_writer_each_surface_handling_grain_and_sway_word_without_the_figure() {
    for (language, words, figure) in [
        (
            ResolvedInstructionLanguage::Ja,
            ["刷毛目: ", "薄い: ", "密な: ", "小刻みに: "],
            ["図は"].as_slice(),
        ),
        (
            ResolvedInstructionLanguage::En,
            ["brushmarks: ", "faint: ", "packed: ", "tightly: "],
            ["Left: ", "Both halves show"].as_slice(),
        ),
    ] {
        let meanings = saijiki_word_meanings(language).unwrap();
        // Every prompt-visible word of the four categories has exactly one line of its own
        // (24 words); since BIII ②-1 (2026-12-09) the sentences several words share follow
        // on lines that name those words, so the count of lines is not fixed.
        let surfaces = saijiki_asset()
            .categories
            .iter()
            .filter(|category| {
                ["omote", "sabaki", "kime", "yuragi"].contains(&category.key.as_str())
            })
            .flat_map(|category| &category.words)
            .filter(|word| word.prompt && word.description.is_some())
            .filter_map(|word| match language {
                ResolvedInstructionLanguage::Ja => Some(word.surface_ja.as_str()),
                ResolvedInstructionLanguage::En => word.surface_en.as_deref(),
            })
            .collect::<Vec<_>>();
        assert_eq!(surfaces.len(), 24);
        for surface in &surfaces {
            let own = format!("{surface}: ");
            assert_eq!(
                meanings
                    .lines()
                    .filter(|line| line.starts_with(&own))
                    .count(),
                1,
                "{surface}: {meanings}"
            );
        }
        // No sentence is said twice, but where a line naming the words would be longer (the
        // English "Not on points." of swaying and undulating).
        let (end, gap, repeated) = match language {
            ResolvedInstructionLanguage::Ja => ("。", "", [].as_slice()),
            ResolvedInstructionLanguage::En => (".", " ", ["Not on points."].as_slice()),
        };
        let mut sentences = Vec::new();
        for line in meanings.lines() {
            let (_, text) = line.split_once(": ").unwrap();
            let mut rest = text;
            while let Some(at) = rest.find(&format!("{end}{gap}")) {
                sentences.push(&rest[..at + end.len()]);
                rest = &rest[at + end.len() + gap.len()..];
            }
            if !rest.is_empty() {
                sentences.push(rest);
            }
        }
        for sentence in &sentences {
            let count = sentences.iter().filter(|other| *other == sentence).count();
            if repeated.contains(sentence) {
                assert_eq!(count, 2, "{sentence}: {meanings}");
            } else {
                assert_eq!(count, 1, "{sentence}: {meanings}");
            }
        }
        let closed_face = match language {
            ResolvedInstructionLanguage::Ja => "閉じた形の面に効く。",
            ResolvedInstructionLanguage::En => "On the face of a closed shape.",
        };
        assert_eq!(meanings.matches(closed_face).count(), 1, "{meanings}");
        for word in words {
            assert!(
                meanings.lines().any(|line| line.starts_with(word)),
                "{word}: {meanings}"
            );
        }
        for note in figure {
            assert!(!meanings.contains(note), "{note}: {meanings}");
        }
    }
}
