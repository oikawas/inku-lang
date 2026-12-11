//! T-TYPE-1 and the decimal seed.

use inku_onpu::{DecimalSeed, ONPU_SCHEMA, Onpu, voices_asset};
use serde_json::Value;

const EXAMPLE: &str = include_str!("fixtures/onpu/example.json");

/// T-TYPE-1: the PLAN §5.3 example reads as an Onpu, writes back to the same
/// JSON value, and writing what was read again gives the same bytes.
#[test]
fn t_type_1_example_reads_and_writes_back_to_the_same_bytes() {
    let original: Value = serde_json::from_str(EXAMPLE).unwrap();
    let onpu: Onpu = serde_json::from_str(EXAMPLE).unwrap();
    assert_eq!(onpu.schema, ONPU_SCHEMA);
    assert_eq!(onpu.seed, DecimalSeed(9_264_011_820_739_041_537));
    assert_eq!(serde_json::to_value(&onpu).unwrap(), original);

    let written = serde_json::to_vec(&onpu).unwrap();
    let again: Onpu = serde_json::from_slice(&written).unwrap();
    assert_eq!(again, onpu);
    assert_eq!(serde_json::to_vec(&again).unwrap(), written);

    // Every voice the example names is in the voices table.
    let voices = voices_asset();
    for layer in &onpu.layers {
        assert!(
            voices.voices.iter().any(|voice| voice.id == layer.voice_id),
            "{}",
            layer.voice_id
        );
    }
}

/// An unknown field anywhere is refused, so a newer Onpu never half-reads.
#[test]
fn unknown_fields_are_refused() {
    let mut value: Value = serde_json::from_str(EXAMPLE).unwrap();
    value["layers"][0]["loudness"] = Value::from(1);
    assert!(serde_json::from_value::<Onpu>(value).is_err());
    let mut value: Value = serde_json::from_str(EXAMPLE).unwrap();
    value["layers"][2]["procedural"]["Shepard"]["speed"] = Value::from(1);
    assert!(serde_json::from_value::<Onpu>(value).is_err());
}

#[test]
fn decimal_seed_has_one_spelling() {
    for (text, value) in [
        ("0", 0_u64),
        ("9007199254740993", 9_007_199_254_740_993),
        ("18446744073709551615", u64::MAX),
    ] {
        let seed: DecimalSeed = serde_json::from_str(&format!("\"{text}\"")).unwrap();
        assert_eq!(seed, DecimalSeed(value));
        assert_eq!(serde_json::to_string(&seed).unwrap(), format!("\"{text}\""));
    }
    for refused in [
        "\"\"",
        "\"01\"",
        "\"+1\"",
        "\"-1\"",
        "\"1.0\"",
        "\" 1\"",
        "\"18446744073709551616\"",
        "1",
        "null",
    ] {
        assert!(
            serde_json::from_str::<DecimalSeed>(refused).is_err(),
            "{refused}"
        );
    }
}
