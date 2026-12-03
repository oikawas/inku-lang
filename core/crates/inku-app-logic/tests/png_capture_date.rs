//! The shared PNG capture-date bytes (`fixtures/png-capture-date.json`): the core writes
//! exactly what the Web's pngMetadata.ts wrote for each case.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/png-capture-date.json"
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
fn the_core_writes_the_shared_bytes() {
    let fixture = fixture();
    assert_eq!(fixture["schema"], "inku.png-capture-date-cases.v1");
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 6);
    for case in cases {
        let answer = call(&json!({"action":"png_stamp_capture_date",
            "png_base64":fixture["input_png_base64"],
            "epoch_ms":case["epoch_ms"],"utc_offset_minutes":case["utc_offset_minutes"]}));
        assert_eq!(answer["outcome"], "ok", "{}", case["name"]);
        assert_eq!(answer["stamped"], true);
        assert_eq!(
            answer["png_base64"], case["expected_png_base64"],
            "{}",
            case["name"]
        );
    }
}

#[test]
fn a_file_that_is_not_a_png_comes_back_as_it_was() {
    let text =
        STANDARD.encode(b"not a png at all, only text that is long enough to pass a size check");
    let answer = call(&json!({"action":"png_stamp_capture_date","png_base64":text,
        "epoch_ms":0,"utc_offset_minutes":0}));
    assert_eq!(answer["stamped"], false);
    assert_eq!(answer["png_base64"], text);
    let refused = call(&json!({"action":"png_stamp_capture_date","png_base64":text,
        "epoch_ms":0,"utc_offset_minutes":99999}));
    assert_eq!(refused["outcome"], "refused");
}
