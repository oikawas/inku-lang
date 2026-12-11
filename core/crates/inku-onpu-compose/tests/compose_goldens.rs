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
//!
//! All twelve changed again on 2026-12-11 (S2c): the weights of the three
//! techniques now choose rules that add layers (PLAN §7). The main technique
//! of w01, w03, w05, w06, w08, w10 and w12 is the sequenced scales
//! (`tech.sequenced_scales`; w10 also `tech.pedal_chords` for its squares,
//! w12 also `tech.step_modulation` for its vertical canvas, the only key
//! change of the twelve), of w02, w04 and w09 the phase loops
//! (`tech.phase_loops`; w02 also `tech.slow_envelopes`), and of w07 and w11
//! the build (`tech.ostinato_build`, three layers stacked; w03, w08 and w11
//! also take the central rule of their second technique, which weighs a
//! third or more). The added layers count towards `form.min_layers`, which
//! then adds fewer copies, and every window moves with the number of parts.
//!
//! All twelve changed again on 2026-12-11 (S2d, the author's ruling A on the
//! chunks): a DDL without a title line is no longer compiled for its chunks,
//! so the frozen materials of the eleven works without titles (all but w10)
//! now say `chunk_source: "no_title"` (w09 and w11 said `ddl_mismatch`, the
//! others `ddl`). Their music is the same; their material digests, and so
//! the Onpu's provenance, changed. w10's two title lines now give its two
//! chunks their own windows (`form.chunks`): the parts of each chunk share
//! one window instead of each part having its own. None of the twelve has a
//! relation or a mirror, so the S2d relations change none of them.

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "6aaf1b9c34645b5771e1731bdf0fb62d6492747d841cc55a5337c7f35d4e26c0",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "2f96485d6045498b855051c4568393e8c322fe8b76ede9fb06cd3b1ad3d490eb",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "4ddb67ad6a6ab0c1150bf1b30d78787536772e2cd127b5b2013f82ccd1b9fd22",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "d993c4d242ebf33d023e9896d45f8837d08b5d4bffaed0944ca74834323b3b91",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "db92be2dd98c8403f56332c381c2484fd93ab24d9bab2e35317dc0935d2a2e7b",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "9af52ffeb42c22803b3d5039977114e972d4f6d88cd858f117169240cd7563b6",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "044171591c7584534c706116eeac63f1b74e07e2e22133bfc9c630ac3738001a",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "60690783f11416951627afef6e767700aecdd62363c786185e7d245558e9b425",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "7d19db569613a706cc38a7d8f182eec0832cd0fc97ade8020639d4f1d652d7f9",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "6d8b77a3a5bf18514c19e76eb75d97ca0d0e5d837cfb6eb132e8f8f6b70155e0",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "160ddbe7aa6a722c3afcb44797b5efbd9ca9b14690d2fdd6b6a698fbf4739596",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "c36efb72ceff278e3658649b1cfa1763eb5ba82d5610d434bb843d1d2ea574b8",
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
