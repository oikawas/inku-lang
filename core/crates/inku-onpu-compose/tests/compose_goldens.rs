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
//!
//! All twelve changed again on 2026-12-12 (S3b, every voice and the
//! listening fixes): the voices table changed (its digest is in every
//! Onpu's provenance), and so did the mapping table (`quick_voice`, the
//! paper grain's level, silverpoint → `pluck.harp`, gouache →
//! `keys.soft`). The held pads of `form.min_layers` (w01, w05, w06, w08,
//! w09) are now soft bowed strings (`strings.soft`); the figures of a
//! slow pad voice take the soft keys (`keys.soft`: w02's watercolor
//! back-and-forth, w08's gouache); the paper grain is brown noise in
//! 250–2500 Hz, 6 dB quieter.
//!
//! w08 changed again on 2026-12-12 (S3b, the parent's ruling 3): its held
//! pad (`form.min_layers.sustain`) had notes at 0 and L/2 and a window
//! between them, so it never sounded; the note held over the window's head
//! now enters there (`form.window_entered`).
//!
//! All twelve changed again on 2026-12-12 (S6a, the author's second
//! listening): every Onpu now says `engine_version` 0 (the sound engine is
//! in development until music-core is done), the voices table changed (the
//! ground drones rise in 1.5 s, not 4 s, and every voice has its measured
//! `level_cdb`), and the seam margins are 3% of the loop instead of 10%, so
//! every window moves outward (a single window now spans the margins).

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "7ca9897a1cfabd4b7a5798f7fa1fe8e707e803f5d018331ef2a65024b13abe29",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "4bdaf7142f7326487d4273c884da87eacdcdec14361e24cbf59b7113a3cd2999",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "8a897b4db05e28503f2bf00e6811da62da587e6249bd7b6a97ba0466437a5f4c",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "80cb48e16b0cad5f85d0f89e630715cd3f4c484785c90ff9853f86bd35823f2d",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "aa387fbe17eec23addee986e091fbd34cb0fb7c087b5aea9bb4eeb0200d8522a",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "33fb413ac5f03d1248612f475daa0b507aba2389afaf7b6ccdef3a39163b06af",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "867112ef8441c4388489c55caf22137846a4d36369d52ef13127ab7416a5bccd",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "609129aa18404898cf47354207382757e56a676c0adda559f4189df3a42b11b7",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "76842ca1c8d924987de60e2c986debe59d1ae5aa0e1fb07004929c6076ef4f11",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "37e862e93a752e4b01b882ea863c22ddaa0010b65817da3ba5b5212029663c6b",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "bb309db448bd664bbaea908c83e920302bae1305f51f55db18565a07e9d251f3",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "68926d04536f06faec8c731146ff3ffffa3331a74619f22ca729b2384cc8c71f",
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
