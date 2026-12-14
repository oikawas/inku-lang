//! S2a's first test: the composer's material of the reference work equals the
//! material frozen in S1 before the composer was written
//! (`tests/fixtures/reference/`), byte for byte, with the same digest.
//! Its `chunk_source` became `no_title` in S2d (see `reference_fixture.rs`).

use inku_onpu_compose::digest::{canonical_json_bytes, material_digest};
use inku_onpu_compose::{onpu_material_from_work, read_input};
use serde_json::Value;

const WORK: &[u8] = include_bytes!("fixtures/reference/work.json");
const MATERIAL: &[u8] = include_bytes!("fixtures/reference/material.canonical.json");
const EXPECTED: &str = include_str!("fixtures/reference/expected.json");

#[test]
fn the_composer_makes_the_frozen_reference_material() {
    let input = read_input(WORK).unwrap();
    let mut material = onpu_material_from_work(&input).unwrap();
    // Compare the frozen edition independently of the renderer provenance.
    assert_eq!(material.render_engine_version, "109");
    material.render_engine_version = "108".into();
    let bytes = canonical_json_bytes(&material).unwrap();
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        String::from_utf8(MATERIAL.to_vec()).unwrap()
    );
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    assert_eq!(
        material_digest(&material).unwrap(),
        expected["material_digest"]
    );
}
