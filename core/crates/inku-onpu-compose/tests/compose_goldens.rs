//! T-DET-2 (layer B): the materials frozen at the end of S2a
//! (`tests/fixtures/materials/`, written from the twelve works and kept by
//! hand from now on, even when the drawing engine moves the marks) compose to
//! these Onpu digests. A rule change that changes the music changes this
//! table on purpose, with the reason in the changelog.
//!
//! w06 and w12 changed on 2026-12-11 (S2a, the parent's ruling): their
//! polymeter now closes by the tempo instead of an unaligned bar count.
//!
//! All twelve changed on 2026-12-11 (S2b): each shape now plays its own
//! figure (`motif.ostinato.closed` for w01, w02, w05, w06, w09 and w03's and
//! w08's circles, `motif.group.n` for w10's squares and w11's triangles,
//! `motif.sustain` for the lines of w04, w07 and w10, `motif.arch` for w12)
//! instead of S2a's `motif.points` for every shape; w08's reserve became a
//! rest layer with its hocket; `form.min_layers` copies the figures one or
//! two octaves lower (faster where the notes stay 0.25 s apart, else as a
//! canon a quarter period later) and no longer adds the variation copy (the
//! variation is the figure's motion); and the materials of w04, w07, w10 and w12 gained the ends of
//! their lines and arcs (`ends_q`), which changes their material digests.

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "0ed64828bc2ece391b11ec7f9fdd51698487ced8f3b2d5cdd2af233d35aea99d",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "0b8fa2f54d261c8fde515c991bd45d4defea865089844766fe98e591aa569e1b",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "5b47a67dcd509bdaa97ae01801ff9690be484e55fbcf18b5d55ecbcdcc4f2621",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "a655a8fec1b5ffc05fe822da2a267347b255739960ed45286774fbdfa318f2c4",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "88589f64ff2e13ff28a6adf408d59f744ba2325389a8f6851ed68fed71078841",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "a59daeff117c0532a673b839e05fdc02fa8297b89cb6cba00718414cd937bf53",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "2e67d00ad8ff02c3b56bd9779beec4ebab52de76944d9065a91fc1c78b01bd12",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "6be779d89251942f8d42e0a8fc22253ff3b1e91624e38ce6caf7d7d5769e216e",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "f23f5993c16c76c6388a8f5bc9839bb9e84ae3dfe6622b277e36f7b0f95e0763",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "c453f3fd2ea57312ad8a8168b815c7bfc86b8a41b7bc36b46ffa77d5b46e6440",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "7267fd7f00617dd80c899ecd515534a294ebc8948ae386bfa41866601bee145b",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "fc903efa38ddbda9435fbde956f3adfaf16c39c84913fdae1483bdcd04a36c0f",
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
