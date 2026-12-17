//! The engine 11 reference material must match the work byte for byte.

use inku_onpu_compose::digest::{canonical_json_bytes, material_digest};
use inku_onpu_compose::{onpu_material_from_work, read_input};
use serde_json::Value;

const WORK: &[u8] = include_bytes!("fixtures/reference/work.json");
const MATERIAL: &[u8] = include_bytes!("fixtures/reference/material.canonical.json");
const EXPECTED: &str = include_str!("fixtures/reference/expected.json");

#[test]
fn the_composer_makes_the_frozen_reference_material() {
    let input = read_input(WORK).unwrap();
    let material = onpu_material_from_work(&input).unwrap();
    assert_eq!(material.render_engine_version, "110");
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
