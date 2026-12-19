use inku_score::Score;
use serde_json::{Value, json};

#[test]
fn legacy_object_replay_counts_only_outer_instruction_but_all_marks() {
    let body = json!({"version":"0.9.0", "instructions":vec![json!({"primitive":"line"});64]});
    let score: Score = serde_json::from_value(json!({"version":"0.23.0", "instructions":[{"primitive":"square"}], "object_templates":[{"instruction_index":0,"aspect":[1,1],"body":body}]})).unwrap();
    let demand = inku_score::legacy_resource_demand(&score).unwrap();
    assert_eq!(demand.object_templates, 1);
    assert_eq!(demand.primitive_marks, 64);
}

#[test]
fn templates_require_the_new_edition_and_a_unique_square_owner() {
    let body = json!({"version":"0.9.0", "instructions":[]});
    let wire = json!({"version":"0.23.0", "instructions":[{"primitive":"square"}],
        "object_templates":[{"instruction_index":0,"aspect":[2,1],"body":body}]});
    let score: Score = serde_json::from_value(wire.clone()).unwrap();
    assert!(score.validate_schema_edition().is_ok());
    let round_trip: Value = serde_json::to_value(&score).unwrap();
    assert_eq!(round_trip["object_templates"][0]["aspect"], json!([2, 1]));
    let mut old = wire.clone();
    old["version"] = json!("0.22.0");
    let old: Score = serde_json::from_value(old).unwrap();
    assert!(old.validate_schema_edition().is_err());
    let mut duplicate = wire.clone();
    duplicate["object_templates"] =
        json!([wire["object_templates"][0], wire["object_templates"][0]]);
    let duplicate: Score = serde_json::from_value(duplicate).unwrap();
    assert!(duplicate.validate_schema_edition().is_err());
    let mut wrong = wire;
    wrong["instructions"][0]["primitive"] = json!("circle");
    let wrong: Score = serde_json::from_value(wrong).unwrap();
    assert!(wrong.validate_schema_edition().is_err());
    let legacy: Score =
        serde_json::from_value(json!({"version":"0.22.0", "instructions":[]})).unwrap();
    assert!(legacy.validate_schema_edition().is_ok());
    assert!(
        serde_json::to_value(legacy)
            .unwrap()
            .get("object_templates")
            .is_none()
    );
}

/// R-3 (2026-12-19). A body's `process` is read by the main route only: the body's
/// route draws a reserve as paint and a restated mark once. A Score whose body names
/// a process is refused, as the body's placement groups are, whatever the body's own
/// version says.
#[test]
fn a_body_cannot_name_a_process() {
    let wire = |body_version: &str, process: Option<&str>| {
        let mut mark = json!({"primitive":"circle", "center":[0.5,0.5], "radius":0.2});
        if let Some(process) = process {
            mark["process"] = json!(process);
        }
        json!({"version":"0.25.0", "instructions":[{"primitive":"square"}],
            "object_templates":[{"instruction_index":0, "aspect":[1,1],
                "body":{"version":body_version, "instructions":[mark]}}]})
    };
    let check = |wire: Value| {
        serde_json::from_value::<Score>(wire)
            .unwrap()
            .validate_schema_edition()
    };
    assert!(check(wire("0.25.0", None)).is_ok());
    for process in ["scraped", "reserved", "restated"] {
        assert_eq!(
            check(wire("0.25.0", Some(process))),
            Err("object template body cannot contain process"),
            "{process} in a body"
        );
        // A body of an older edition is refused for its edition first.
        assert_eq!(
            check(wire("0.9.0", Some(process))),
            Err("process requires Score version 0.25.0"),
            "{process} in a body of 0.9.0"
        );
    }
    // The outer Score may name one.
    let outer = json!({"version":"0.25.0",
        "instructions":[{"primitive":"circle", "center":[0.5,0.5], "radius":0.2,
                         "process":"restated"}]});
    assert!(check(outer).is_ok());
}
