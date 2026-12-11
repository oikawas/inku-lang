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

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "87b5030595dd52fb7150ee74d75a2927e037abd5bfb2e41953da36891fb5bd7e",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "d750019c20eeb363129b238175aa78179d16b862bc86005a75c96191f72d283c",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "325cebaff44e621cea58ad502c0fba30b6ca0d6937c863933016d027e8f32f4a",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "987def956afaa0cda33469f170573f69408c7d916128dbfec464d008f9466985",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "f9d05057b4140000e2526ba092049a9cc9c38c44022b430b3e65b8368a57976b",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "21ae7b0091053443e7c04ae39a9f649c9a623e94ee32e74b030fe8011af3fc9b",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "6c72c51fa42d01dc73a4b2d3c3d0d456ce71ec6b85f818ac4a8c53186cca1fa8",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "9763033f16be7705f04c69113c7af52ff1efce10dcd7aa3b590ede3ab89e51a7",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "ddee017078c6b74d252769be4068bda396a4b7b5a08048decca2ef373ea56188",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "6e908152d49e70b70d930fe6f2c10da35d94e334ae1e0bf05c75bbaca14f3ed9",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "dd5217467c9d0f1a88d7ad4966ab63cbe1b053b2aca66c2954923101b701b5e7",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "445020bf1f26073318651d98e31bee573d29bdf75329a8f3a30457101d2c0ccb",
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
