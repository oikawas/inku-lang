//! The shared PNG capture-date bytes (`fixtures/png-capture-date.json`): the core writes
//! exactly what the Web's pngMetadata.ts wrote for each case, and stamping again replaces
//! only the pair it wrote right after IHDR.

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

fn stamp(png: &[u8], epoch_ms: i64, offset: i64) -> Vec<u8> {
    let answer = call(&json!({"action":"png_stamp_capture_date",
        "png_base64":STANDARD.encode(png),"epoch_ms":epoch_ms,"utc_offset_minutes":offset}));
    assert_eq!(answer["stamped"], true);
    STANDARD
        .decode(answer["png_base64"].as_str().unwrap())
        .unwrap()
}

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

/// The chunk kinds of a PNG, in order.
fn kinds(png: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 8;
    while at + 12 <= png.len() {
        let length = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
        out.push(String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned());
        at += 12 + length;
    }
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn stamping_again_replaces_the_pair_the_core_wrote() {
    let fixture = fixture();
    let cases = fixture["restamp_cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for case in cases {
        let answer = call(&json!({"action":"png_stamp_capture_date",
            "png_base64":case["input_png_base64"],
            "epoch_ms":case["epoch_ms"],"utc_offset_minutes":case["utc_offset_minutes"]}));
        assert_eq!(answer["stamped"], true, "{}", case["name"]);
        assert_eq!(
            answer["png_base64"], case["expected_png_base64"],
            "{}",
            case["name"]
        );
    }
    // The same instant gives the input back; another gives what one stamp would.
    assert_eq!(
        cases[0]["expected_png_base64"],
        cases[0]["input_png_base64"]
    );
    let original = decode(&fixture["input_png_base64"]);
    for case in &cases[1..3] {
        let once = stamp(
            &original,
            case["epoch_ms"].as_i64().unwrap(),
            case["utc_offset_minutes"].as_i64().unwrap(),
        );
        assert_eq!(STANDARD.encode(once), case["expected_png_base64"]);
        assert_eq!(
            kinds(&decode(&case["expected_png_base64"])),
            ["IHDR", "eXIf", "tEXt", "IDAT", "IEND"]
        );
    }
}

#[test]
fn a_watermarked_png_only_gains_a_pair() {
    // Apple, Android and the Web stamp the date first and the watermark after it. The
    // watermark puts its iTXt (and tEXt Software) right after IHDR, so the date pair is no
    // longer there and a later stamp inserts a new pair, as before this change.
    let fixture = fixture();
    let case = &fixture["restamp_cases"][3];
    assert_eq!(case["name"], "a watermarked PNG only gains a pair");
    let watermarked = call(&json!({"action":"watermark_png",
        "png_base64":fixture["cases"][0]["expected_png_base64"],
        "context":{"render_hash":"rh3:0123456789abcdef"}}));
    assert_eq!(watermarked["applied"], true);
    assert_eq!(watermarked["png_base64"], case["input_png_base64"]);
    let input = decode(&case["input_png_base64"]);
    assert_eq!(
        kinds(&input),
        ["IHDR", "iTXt", "tEXt", "eXIf", "tEXt", "IDAT", "IEND"]
    );
    let restamped = decode(&case["expected_png_base64"]);
    assert_eq!(
        kinds(&restamped),
        [
            "IHDR", "eXIf", "tEXt", "iTXt", "tEXt", "eXIf", "tEXt", "IDAT", "IEND"
        ]
    );
    // Only inserted: the input's chunks follow the new pair untouched.
    assert_eq!(
        &restamped[restamped.len() - (input.len() - 33)..],
        &input[33..]
    );
    let read = call(&json!({"action":"watermark_read","png_base64":case["expected_png_base64"]}));
    assert_eq!(read["found"], true);
    assert_eq!(read["valid"], true);
}

#[test]
fn the_pair_is_known_by_its_shape_not_its_date() {
    let fixture = fixture();
    let stamped = decode(&fixture["cases"][1]["expected_png_base64"]);
    let original = decode(&fixture["input_png_base64"]);
    let exif_data = 33 + 8;
    let date_at = exif_data + 116;
    // A different date value with its CRC made good is still the core's pair: replaced.
    let mut other_date = stamped.clone();
    other_date[date_at] = b'1';
    let crc_at = exif_data + 143;
    let crc = crc32(&other_date[33 + 4..crc_at]);
    other_date[crc_at..crc_at + 4].copy_from_slice(&crc.to_be_bytes());
    assert_eq!(stamp(&other_date, 1_796_259_723_000, 0), stamped);
    // A broken CRC, a changed fixed byte, or a pair without its tEXt is not: inserted.
    let mut broken = stamped.clone();
    broken[date_at] = b'1';
    let mut fixed_byte = other_date.clone();
    fixed_byte[exif_data] = b'M';
    let crc = crc32(&fixed_byte[33 + 4..crc_at]);
    fixed_byte[crc_at..crc_at + 4].copy_from_slice(&crc.to_be_bytes());
    let mut exif_only = stamped[..crc_at + 4].to_vec();
    exif_only.extend_from_slice(&original[33..]);
    for (name, png) in [
        ("broken CRC", broken),
        ("fixed byte", fixed_byte),
        ("eXIf only", exif_only),
    ] {
        let out = stamp(&png, 1_796_259_723_000, 0);
        assert_eq!(out.len(), png.len() + 212, "{name}");
        assert_eq!(&out[33 + 212..], &png[33..], "{name}");
    }
}
