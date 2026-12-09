use serde_json::{Value, json};

#[test]
fn shared_cards_match_the_server_svg_bytes() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../fixtures/card-svg-cases.json")).unwrap();
    assert_eq!(fixture["schema"], "inku.card-svg-cases.v1");
    for case in fixture["cases"].as_array().unwrap() {
        let answer: Value = serde_json::from_slice(&inku_app_logic::saved_work_bytes(
            &serde_json::to_vec(&case["request"]).unwrap(),
        ))
        .unwrap();
        assert_eq!(
            answer,
            json!({"outcome":"ok", "svg":case["svg"], "width":case["width"], "height":case["height"]}),
            "{}",
            case["id"]
        );
    }
}

#[test]
fn card_svg_supports_optional_title_date_model_and_logo_seal() {
    let request = json!({
        "action": "card_svg",
        "work_svg": "<svg viewBox=\"0 0 1000 1000\"><circle r=\"4\"/></svg>",
        "headnote": "春の野にすみれ摘みにと来し我ぞ",
        "seal": true,
        "title": "春の野",
        "date": "2026.12.09",
        "model": "claude-sonnet-4"
    });
    let answer: Value = serde_json::from_slice(&inku_app_logic::saved_work_bytes(
        &serde_json::to_vec(&request).unwrap(),
    ))
    .unwrap();
    assert_eq!(answer["outcome"], "ok");
    let svg = answer["svg"].as_str().unwrap();
    assert!(svg.contains("id=\"inku_card_plate\""));
    assert!(svg.contains("id=\"inku_card_title\""));
    assert!(svg.contains("春の野"));
    assert!(svg.contains("id=\"inku_card_headnote\""));
    assert!(svg.contains("id=\"inku_card_meta\""));
    assert!(svg.contains("2026.12.09  ·  claude-sonnet-4"));
    assert!(svg.contains("id=\"inku_card_seal\""));
    // Official 5x5 inku mosaic logo has 15 tiles with signature colors.
    let seal_start = svg.find("id=\"inku_card_seal\"").unwrap();
    let seal_slice = &svg[seal_start..];
    assert_eq!(seal_slice.matches("<rect ").count(), 15);
    assert!(seal_slice.contains("#a2342a"));
    assert!(seal_slice.contains("#2f6b3a"));
    assert!(seal_slice.contains("#2c3e91"));
    assert!(seal_slice.contains(">inku</text>"));
}

#[test]
fn card_svg_rejects_non_string_optional_metadata() {
    for key in ["title", "date", "model"] {
        let mut request = json!({
            "action": "card_svg",
            "work_svg": "<svg viewBox=\"0 0 1000 1000\"><circle r=\"4\"/></svg>",
            "headnote": "test",
            "seal": true
        });
        request[key] = json!(123);
        let answer: Value = serde_json::from_slice(&inku_app_logic::saved_work_bytes(
            &serde_json::to_vec(&request).unwrap(),
        ))
        .unwrap();
        assert_eq!(answer["outcome"], "refused", "{key}");
    }
}

#[test]
fn card_svg_strips_xml_control_chars_and_truncates_long_meta() {
    let long_model = "a".repeat(200);
    let request = json!({
        "action": "card_svg",
        "work_svg": "<!-- comment --><!DOCTYPE svg><svg viewBox=\"0 0 10000 1\"><circle r=\"4\"/></svg>",
        "headnote": "a\u{001f}b\u{0000}c",
        "seal": true,
        "title": "題\u{000b}名",
        "date": "2026.12.09",
        "model": long_model
    });
    let answer: Value = serde_json::from_slice(&inku_app_logic::saved_work_bytes(
        &serde_json::to_vec(&request).unwrap(),
    ))
    .unwrap();
    assert_eq!(answer["outcome"], "ok");
    let svg = answer["svg"].as_str().unwrap();
    assert!(!svg.contains('\u{001f}'));
    assert!(!svg.contains('\u{0000}'));
    assert!(!svg.contains('\u{000b}'));
    assert!(svg.contains(">abc</text>"));
    assert!(svg.contains(">題名</text>"));
    // Extreme wide aspect (10000:1) is clamped to 4:1 (1016 / 4 = 254.00)
    assert!(svg.contains("height=\"254.00\""));
    // Long meta is truncated with ellipsis before reaching the seal
    let meta_start = svg.find("id=\"inku_card_meta\"").unwrap();
    let meta_end = svg[meta_start..].find("</text>").unwrap() + meta_start;
    let meta_elem = &svg[meta_start..meta_end];
    assert!(meta_elem.ends_with('…'));
    assert!(meta_elem.len() < 260);
}
