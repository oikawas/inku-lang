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
//!
//! All twelve changed again on 2026-12-12 (S6b, the author's second
//! listening on the timbres): the voices table and the mapping table
//! changed (brighter voices, the plucks' pick and scrape noises, the braam's
//! sweep, eight ground drones, four Shepard voices, seven vowel voices that
//! move and breathe); the ground drone of each work now takes its voice from
//! its background's family, its register, a second detuned note and its
//! motion by the seed, 7 dB softer; and a layer whose first onset comes more
//! than a bar after its window's head enters there with the notes sounding
//! across it (`form.window_head`).
//!
//! All twelve changed again on 2026-12-12 (S6c, the author's ruling H3 on
//! harmony): the scales table gained 49 scales (variants of the first
//! eighteen; seventeen scales carry `chords`), the mapping table its
//! `harmony` block and the voices table `fm.metallophone.tuned`. Each work's
//! strength toward harmony now puts w01, w02, w04 to w09 and w12 on the
//! harmony side (a chord-bearing scale, an equal-tempered tonic, their
//! notes laid over a progression, w12's key change switched) and leaves
//! w03, w10 and w11 with their modes; every free line's walk is a question
//! and an answer, and every arch ends on a stable degree or the tonic.

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "66e37f9a19bc5cc83a2029b28b16403ee288dec7c14a62876b8c53d22ce1c4d5",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "93412a69a79831716d39fa6deab77ec4ca1892f065bc5f571f9652362a13f43e",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "29b90ff8829a352e23ea3cc91a7b1864a64c6633763e723e70fa4c84f372b913",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "88113469d120e56d36b0a23ae6e1d5ef59370888403621615c80745c78276c60",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "e2ddc33a64a47cc4087c87e76a1d55db9d860263e3be32ed3fac1335ad2dff77",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "e05e003d5b99dbd0bd592e93849787175b0db3b113dd0cc6c17a95d079e254aa",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "146f07e2ff8544fa104e7c8d3f411e2b5491f457eb94deaf93a9c4e5ab5650f3",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "e69443ab0e2c3dcba8b26f4ab0b93f2cbc19c057ca7402563ad76854cc40068f",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "7c01ade62804fe2ebb40bb904e99f9712d6ce30501477716a6fc7438de5811fb",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "ad7d69086e31eb8cabc9756d83a9414244175872ebb7245656e768939b1b7470",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "949c896b6a7afd5dcf02801dc4aa2a260510cd7bb722c984c90d9ff59d2d010f",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "c388872440c97828c74875247a7f5a79e8a1340a0c0c236006b15a70d6113ed2",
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
