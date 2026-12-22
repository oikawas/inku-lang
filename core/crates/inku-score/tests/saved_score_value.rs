//! `read_saved_score_value` reads a saved Score as far as it can be read; the
//! JSON reader stays strict.
use inku_score::{ScoreEdition, ScoreVersionClass, read_saved_score_json, read_saved_score_value};
use serde_json::{Value, json};

fn circle() -> Value {
    json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.2})
}

#[test]
fn a_version_string_is_a_known_edition_a_newer_one_or_neither() {
    for edition in ScoreEdition::ALL {
        assert_eq!(
            ScoreEdition::classify(edition.as_str()),
            ScoreVersionClass::Known(edition)
        );
    }
    for newer in ["0.28.0", "0.27.1", "0.100.0", "1.0.0", "1.2.3"] {
        assert_eq!(
            ScoreEdition::classify(newer),
            ScoreVersionClass::Newer,
            "{newer}"
        );
    }
    for other in [
        "",
        "x",
        "0.9.5",
        "0.27",
        "0.28.0.1",
        "0.28.0-beta",
        "-1.0.0",
        "0.+27.0",
        " 0.28.0",
    ] {
        assert_eq!(
            ScoreEdition::classify(other),
            ScoreVersionClass::Unsupported,
            "{other:?}"
        );
    }
}

#[test]
fn a_newer_score_is_read_by_the_latest_edition() {
    let read =
        read_saved_score_value(json!({"version": "0.28.0", "instructions": [circle()]})).unwrap();
    assert_eq!(read.score.version, "0.28.0");
    assert_eq!(read.score.edition(), Some(ScoreEdition::LATEST));
    assert!(read.score.edition_at_least(ScoreEdition::V0_20));
    // A version no edition has enables no field.
    let odd = read_saved_score_value(json!({"version": "0.9.5", "instructions": []})).unwrap();
    assert_eq!(odd.score.edition(), None);
}

#[test]
fn a_score_with_no_version_is_read_as_0_1_0() {
    let read = read_saved_score_value(json!({"instructions": [circle()]})).unwrap();
    assert_eq!(read.score.version, "0.1.0");
    assert!(read.ignored_fields.is_empty() && read.omitted_instructions.is_empty());
}

#[test]
fn fields_not_read_are_named_only_for_a_score_that_is_not_of_a_known_edition() {
    let mut newer = json!({"version": "0.28.0", "instructions": [circle()], "render_seed": 1,
        "wild": false, "fill_clusters": [1], "empty_new": [], "null_new": null});
    newer["instructions"][0]["glow"] = json!({"amount": 2});
    newer["instructions"][0]["surface_intensity"] = json!("normal");
    let read = read_saved_score_value(newer.clone()).unwrap();
    assert_eq!(read.ignored_fields, ["fill_clusters", "instructions.glow"]);
    newer["version"] = json!("0.26.0");
    assert!(
        read_saved_score_value(newer)
            .unwrap()
            .ignored_fields
            .is_empty()
    );
}

#[test]
fn a_newer_score_loses_only_the_instruction_with_an_unknown_value_and_keeps_its_place() {
    let mut unknown = circle();
    unknown["weight"] = json!("hologram");
    let read = read_saved_score_value(
        json!({"version": "0.28.0", "instructions": [circle(), unknown, circle()]}),
    )
    .unwrap();
    assert_eq!(read.score.instructions.len(), 3);
    assert_eq!(read.omitted_instructions.len(), 1);
    assert_eq!(read.omitted_instructions[0].index, 1);
    assert!(read.omitted_instructions[0].reason.contains("hologram"));
    assert!(read.omitted_instructions[0].reason.chars().count() <= 200);
}

#[test]
fn an_unknown_value_in_a_score_not_newer_is_refused() {
    let mut unknown = circle();
    unknown["weight"] = json!("hologram");
    for version in ["0.26.0", "0.9.5", "x"] {
        let score = json!({"version": version, "instructions": [circle(), unknown.clone()]});
        assert!(read_saved_score_value(score).is_err(), "{version}");
    }
    // The same outside the instructions of a newer one.
    assert!(
        read_saved_score_value(json!({"version": "0.28.0", "background": 7, "instructions": []}))
            .is_err()
    );
}

#[test]
fn the_json_reader_still_refuses_what_is_not_of_a_known_edition() {
    for version in ["0.28.0", "0.9.5", "x"] {
        let score = json!({"version": version, "instructions": [circle()]});
        assert!(
            read_saved_score_json(&serde_json::to_vec(&score).unwrap()).is_err(),
            "{version}"
        );
    }
    let no_version = json!({"anchors": [], "instructions": [circle()]});
    assert!(read_saved_score_json(&serde_json::to_vec(&no_version).unwrap()).is_ok());
    let non_string = json!({"version": 3, "instructions": []});
    assert!(read_saved_score_value(non_string).is_err());
}

#[test]
fn the_compatibility_changes_apply_to_the_value_reader() {
    let read = read_saved_score_value(json!({"canvas": null, "instructions": [
        {"primitive": "line", "from": [0.1, 0.1], "to": [0.8, 0.8], "weight": "hair"}]}))
    .unwrap();
    assert_eq!(read.score.instructions[0].weight.as_str(), "silverpoint");
}
