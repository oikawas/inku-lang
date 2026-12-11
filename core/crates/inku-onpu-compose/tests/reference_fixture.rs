//! The reference material frozen before S2a (tests/fixtures/reference/).
//!
//! `work.json` is the saved-work input of 「黒いペンの円を三つ並べる。」;
//! `material.canonical.json` is its material, derived by hand from the
//! PLAN §4 rules before the composer existed; `expected.json` holds its
//! digest. S2a's first test compares the composer's material with these
//! files. This test only checks that the frozen files agree with each other.
//!
//! A mark's colour name is defined by the drawing's colour assignment
//! (`work_color_assignment`, read back from the drawn hex), as the composer
//! reads it (the parent's ruling, 2026-12-11). The S1 derivation looked the
//! hex up among the colour map's nine names instead; for this work both give
//! `black`, so the frozen values stand unchanged.
//!
//! The one change since S1 (2026-12-11, S2d, the author's ruling A on the
//! chunks): a DDL without a title line is no longer compiled for its chunks,
//! so the material's `chunk_source` is `no_title` instead of `ddl`. This
//! work's DDL has no title, so that field, the length (1070 → 1075 bytes)
//! and the digest changed; nothing else did.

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

    // PLAN §10.1 (read as onpu): the first 8 bytes, big endian, of
    // SHA-256("inku.onpu.seed.v1" 0 score_digest 0 render_seed 0 composition_seed).
    let options = &work["request"]["options"];
    let mut hasher = Sha256::new();
    hasher.update(b"inku.onpu.seed.v1");
    hasher.update([0]);
    hasher.update(score_digest.as_bytes());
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
    assert_eq!(material["render_engine_version"], "108");
}
