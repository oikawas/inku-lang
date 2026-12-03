//! The shared image provenance cases (`fixtures/image-provenance-cases.json`): the core
//! reads the shooting facts and makes the note parts the Web's exif.ts and provenance.ts do.

use serde_json::{Value, json};

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/image-provenance-cases.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn call(request: &Value) -> Value {
    serde_json::from_slice(&inku_app_logic::saved_work_bytes(
        &serde_json::to_vec(request).unwrap(),
    ))
    .unwrap()
}

#[test]
fn the_core_reads_the_shared_facts() {
    let fixture = fixture();
    assert_eq!(fixture["schema"], "inku.image-provenance-cases.v1");
    let cases = fixture["facts_cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let answer =
            call(&json!({"action":"image_exif_facts","image_base64":case["image_base64"]}));
        assert_eq!(answer["outcome"], "ok", "{}", case["name"]);
        assert_eq!(answer["facts"], case["facts"], "{}", case["name"]);
    }
}

#[test]
fn the_location_never_reaches_the_facts() {
    let fixture = fixture();
    let with_gps: Vec<_> = fixture["facts_cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["name"].as_str().unwrap().contains("gps"))
        .collect();
    assert_eq!(with_gps.len(), 2);
    for case in with_gps {
        let answer =
            call(&json!({"action":"image_exif_facts","image_base64":case["image_base64"]}));
        let keys: Vec<_> = answer["facts"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert!(
            keys.iter().all(|k| !k.to_lowercase().contains("gps")),
            "{keys:?}"
        );
    }
}

#[test]
fn the_core_makes_the_shared_note_parts() {
    let fixture = fixture();
    let cases = fixture["line_cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    for case in cases {
        let answer = call(&json!({"action":"image_provenance_lines","facts":case["facts"]}));
        assert_eq!(answer["outcome"], "ok", "{}", case["name"]);
        assert_eq!(answer["first"], case["first"], "{}", case["name"]);
        assert_eq!(answer["second"], case["second"], "{}", case["name"]);
    }
}

#[test]
fn a_bad_request_is_refused() {
    assert_eq!(
        call(&json!({"action":"image_exif_facts","image_base64":"!!"}))["outcome"],
        "refused"
    );
    assert_eq!(
        call(&json!({"action":"image_provenance_lines","facts":"x"}))["outcome"],
        "refused"
    );
}
