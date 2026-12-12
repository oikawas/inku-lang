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

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "ebc8064dc72ab9f7c102cf87944c8fb153e1e85d07f346535da576f4bcc8f44a",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "845d5385bf7e7690ea059a9a1951824e19ca3eaae79c24aa793513ec229acdf3",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "c917f3c4057b1f0c6f4bf448fec212e80823bf5795c1c5d21a1c56bb9528e95c",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "7323293cb8f89c950ac0f027cfb2c491606fdd63cd161f07cd3d1ca3537d2191",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "f6d20f6809b14ade825b21a097c1d70487afbeeff2bdee0d1c77e831e4ac053d",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "04c7ee19057bdab5bfef26666508e3615e4899b52c9e534c924772d1b59878e1",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "dd8e5c617e5f70e510aa1be5383787d9218589267d0b08fb0398afce166840c0",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "8a6739dc9848f1c05b1a8239d29c05dd29f479d8c93123574ce9d842d6dc7649",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "5b4fc478636771ed037e8248ec0d3b62e413060d29bb2adcd9a8eda990c283e2",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "66d1f340a6932ecca5cb77888cb8bb82b10718867730536a7820bd8c137f9b8b",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "c1aeabdfc7f798e938044d166c841c68efc941c8e39d27b9e133fbf19b4a921d",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "d4d43daf755b7d3fc27e0fa80646c8e88ea0a04eee54f9e7b1523d933b06abd3",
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
