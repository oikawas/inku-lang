//! Independent digest checks for the reference work, rebuilt for engine 11.
//! The Score remains provenance. The seed signs only the musical inputs.

use serde_json::Value;
use sha2::{Digest, Sha256};

const WORK: &str = include_str!("fixtures/reference/work.json");
const MATERIAL: &[u8] = include_bytes!("fixtures/reference/material.canonical.json");
const EXPECTED: &str = include_str!("fixtures/reference/expected.json");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn decimal_or_none(value: &Value) -> String {
    match value {
        Value::Null => "none".into(),
        Value::Number(number) => number.as_u64().expect("u64 seed").to_string(),
        Value::String(text) => text.clone(),
        other => panic!("seed {other}"),
    }
}

#[test]
fn reference_material_is_canonical_and_matches_its_digest_score_and_seed() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    // Canonical: compact, keys in lexical order at every depth.
    let mut material: Value = serde_json::from_slice(MATERIAL).unwrap();
    material.sort_all_objects();
    assert_eq!(serde_json::to_vec(&material).unwrap(), MATERIAL);
    assert_eq!(
        MATERIAL.len() as u64,
        expected["material_bytes"].as_u64().unwrap()
    );
    // Domain-separated as `canonical_score_digest`: the ASCII domain, one NUL
    // byte, the canonical length as a big-endian u64, then the bytes.
    let mut material_hasher = Sha256::new();
    material_hasher.update(b"inku.onpu.material.v1");
    material_hasher.update([0]);
    material_hasher.update((MATERIAL.len() as u64).to_be_bytes());
    material_hasher.update(MATERIAL);
    assert_eq!(
        hex(&material_hasher.finalize()),
        expected["material_digest"]
    );

    // The material names the work's Score.
    let work: Value = serde_json::from_str(WORK).unwrap();
    let score_bytes = serde_json::to_vec(&work["request"]["score"]).unwrap();
    let score = inku_score::read_saved_score_json(&score_bytes).unwrap();
    let score_digest = inku_score::canonical_score_digest(&score).unwrap();
    assert_eq!(material["score_digest"], score_digest.as_str());
    assert_eq!(expected["score_digest"], score_digest.as_str());

    let mut source = material.clone();
    source.as_object_mut().unwrap().retain(|key, _| {
        matches!(
            key.as_str(),
            "instructions" | "background" | "ground" | "canvas_ratio" | "presence" | "mirrors"
        )
    });
    for instruction in source["instructions"].as_array_mut().unwrap() {
        for key in ["marks", "geometry", "chunk"] {
            instruction.as_object_mut().unwrap().remove(key);
        }
    }
    let bytes = serde_json::to_vec(&source).unwrap();
    let mut source_hash = Sha256::new();
    source_hash.update(b"inku.onpu.seed-source.v2\0");
    source_hash.update((bytes.len() as u64).to_be_bytes());
    source_hash.update(bytes);
    let source_digest = hex(&source_hash.finalize());
    let options = &work["request"]["options"];
    let mut hasher = Sha256::new();
    hasher.update(b"inku.onpu.seed.v2");
    hasher.update([0]);
    hasher.update(source_digest.as_bytes());
    hasher.update([0]);
    hasher.update(decimal_or_none(&options["render_seed"]).as_bytes());
    hasher.update([0]);
    hasher.update(decimal_or_none(&options["composition_seed"]).as_bytes());
    let digest = hasher.finalize();
    let seed = u64::from_be_bytes(digest[..8].try_into().unwrap());
    assert_eq!(material["seed"], seed.to_string().as_str());
    assert_eq!(expected["seed"], seed.to_string().as_str());

    assert_eq!(material["schema"], "inku.onpu.material.v1");
    // The drawing engine the marks were taken from. A later engine may move
    // the marks; S2a then reports which side differs and does not re-freeze
    // these files (PLAN §10.4, layer A).
    assert_eq!(material["render_engine_version"], "112");
}
