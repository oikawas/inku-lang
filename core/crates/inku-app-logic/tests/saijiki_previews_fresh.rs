#[allow(dead_code)]
#[path = "../examples/gen_saijiki_previews.rs"]
mod generator;

use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn previews_match_current_hand_drawn_assets() {
    let expected = include_str!("../data/saijiki-previews.generated.json");
    assert_eq!(
        generator::generate(),
        expected,
        "Preview assets are stale; run: cargo run --release -p inku-app-logic --example gen_saijiki_previews"
    );
}

fn missing_drawings(dictionary: &Value, source: &Value) -> Vec<String> {
    let entries = source["entries"].as_object().unwrap();
    let fallback: BTreeSet<&str> = source["fallback_words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let mut words = Vec::new();
    for category in dictionary["categories"].as_array().unwrap() {
        if category["key"] == "ji" {
            continue;
        }
        for word in category["words"].as_array().unwrap() {
            if word["display"] == true {
                words.push(word["surface_ja"].as_str().unwrap());
            }
        }
    }
    for relation in dictionary["relations"].as_array().unwrap() {
        words.push(relation["surface_ja"].as_str().unwrap());
    }
    words
        .into_iter()
        .filter(|word| !entries.contains_key(*word) && !fallback.contains(word))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_displayed_word_has_a_drawing_or_explicit_fallback() {
    let dictionary: Value =
        serde_json::from_str(include_str!("../../inku-ddl/assets/saijiki-v4.json")).unwrap();
    let source: Value =
        serde_json::from_str(include_str!("../data/saijiki-previews.json")).unwrap();
    let missing = missing_drawings(&dictionary, &source);
    assert!(
        missing.is_empty(),
        "words missing drawings or explicit fallback: {missing:?}"
    );
}

#[test]
fn an_added_word_is_detected_as_missing() {
    let mut dictionary: Value =
        serde_json::from_str(include_str!("../../inku-ddl/assets/saijiki-v4.json")).unwrap();
    let source: Value =
        serde_json::from_str(include_str!("../data/saijiki-previews.json")).unwrap();
    dictionary["categories"][0]["words"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"surface_ja":"新しい試験用語","display":true}));
    assert!(missing_drawings(&dictionary, &source).contains(&"新しい試験用語".to_string()));
}
