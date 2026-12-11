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

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "94919b6fd2585517bdad553facf9617670139c4eabb97d6d203dc376e730bc2d",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "1204af47f97e730105ff37bfdfd4ccf884afdbff019524b503757ee80ab2af34",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "e2f845937a712dda5fa1c0aaef925db96f2619f411ff5273a773ff4cf022b1e3",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "455cb822e1ee72383cf0881c48c43a750e53756eb3534da305c776bc5a38967b",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "142f70ce9bb8bef169642555498940d201dc8c728cfdbaac05e51f9ed2c5feba",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "5e7495813faf6ea5783c72f3fe152a3845e14569a739af8dd76b2222e9ec9081",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "42cb221a96a8b10fb3451df2d2948199aa098e710b01852e250a40f34e5bc3da",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "b979f9ce1b0a9a1cfced20a900c926b88b75210336391b37f964b92577e16b36",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "23ab30e3678ea2e75ebf6e0140ac373a3406c07eca119120f5248b2d77188d46",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "5a35d5ee760742b20329aa01e6afae02fb865395b2a0744d5af2f2f104c590dd",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "cff45df6b60c2d92dea369e60e7b73e89bfa2181ab8f2d9ecb388aa0fbc8e185",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "dd78705097036eac496832d088d0ee85f76d0029f7122072a50adbd5a494128b",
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
