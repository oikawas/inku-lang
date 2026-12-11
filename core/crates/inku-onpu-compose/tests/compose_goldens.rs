//! T-DET-2 (layer B): the materials frozen at the end of S2a
//! (`tests/fixtures/materials/`, written from the twelve works and kept by
//! hand from now on, even when the drawing engine moves the marks) compose to
//! these Onpu digests. A rule change that changes the music changes this
//! table on purpose, with the reason in the changelog.
//!
//! w06 and w12 changed on 2026-12-11 (S2a, the parent's ruling): their
//! polymeter now closes by the tempo instead of an unaligned bar count.

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "6b23fa84bf3fc1a3f52da197d8231cff17b53a99b387465bc266863b7ea69556",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "e2c6aec7df79455b38bf71ec2b4b1f7aeab21ba04d7243125abffb4e637b015a",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "3a3233e5a192948c1232c885c18ecc649e76f46f8f66e7b7431e3c6957bef31e",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "b946dd2e06e1d87b27bf962d466b870b6bdaf169459d08d9938e82343e8eb581",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "6cf14dc4ab19d68c844e081a42581228676a9ff7878da0ffde06b9594ed266d9",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "60ff0dba27994c0e97c198147a9b1ae275eb593986e0d5c007308a103190bf77",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "e0d86721d148d471eb4057bc37c1dfef67263ad93e8986a1cdaef66e7a30d1ec",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "e4899d4b08655f883eeaf5580dbde71510400171f37655d735dbe5977cc9e56d",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "4b98307926902892dae1db057fc13cb732a5cf7fbeb15fac330a609e0f69f3ea",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "cf553f4d2ded81e0c916bb7e7aad7e901e9f183bc19b1ccfb0a3491d9b47f418",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "2fcbd80c213b972f137e71fefc2e972f123b93f1be9231fd444112d9952ec6ae",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "e75542b3f1ea7164a560c0e83ca94118ee07761a0596fea2e7c9b8f6b7c9851a",
    ),
];

#[test]
fn t_det_2_frozen_materials_compose_to_the_golden_onpu_digests() {
    let actual: Vec<(&str, String)> = GOLDEN
        .iter()
        .map(|(key, text, _)| {
            let material: OnpuMaterial = serde_json::from_str(text).unwrap();
            (
                *key,
                onpu_digest(&onpu_from_material(&material).unwrap()).unwrap(),
            )
        })
        .collect();
    let expected: Vec<(&str, String)> = GOLDEN
        .iter()
        .map(|(key, _, digest)| (*key, (*digest).to_owned()))
        .collect();
    assert_eq!(actual, expected);
}
