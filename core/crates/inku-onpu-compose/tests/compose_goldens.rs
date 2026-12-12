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
//!
//! All twelve changed again on 2026-12-12 (S6d, the author's third
//! listening on the timbres): every work has a nature layer under its ground
//! (`ground.nature`: wind, a stream, rain, leaves or far waves, with its own
//! voices in the voices table and its kinds in the mapping table); every
//! Shepard glide moves an octave a loop, falls in two works of three, sits
//! at 400–566 Hz and sounds with its instruction's own part; the braam
//! comes every 12 bars at 0.6 of the intensity; the strings play at 0.75 of
//! their strength; a struck melody's strengths follow its phrases and its
//! notes off the beat come up to 10 ms late; and a buzzing string buzzes
//! only on its leaps, split into a layer of its own.

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "79ff95f7499ae51bbdffba0992ee51f10248c45644171f874f0742ace299c519",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "b2f73eed11d700365a0e7d4fbfe450b9fd1fe879ac39295ab5b16db5d78ab249",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "1323844ba9c96d8a8f4cdb9ef6d604834f8ecb15878cbbe0e54b3c1475e8431c",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "96ae7b2046dd6658bcba8667754e8ffa19b4c7f78458a4e54725fbbaa6a292c9",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "334bf8a90521b48110783c8178e7af042e3ccba48fdbe5a0cbfeaa3c1419404c",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "e2f143e52425dba3b43978681c591c31e4cd56de40e4422ea6ce9d35110e9c59",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "fa25f991527874b533d71d41431a9fe382e9e54ed327a8df15cbae5059f33d49",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "442c8c0c230cac54bc23da1d31e11cc2e77ff05dc2719c00bb0921b56122ff83",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "51b8f35344665a0d92a9b838595ade373a3cdeca0c72a94458dc85249dc61e68",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "297b1168265a9d42cd8fd496bbb0af04d11874f013f77b6b7ec7b50598cdb57a",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "3639ca29d406ed7f578c3481a468a88999b6a66eaed9602954aa2d26b76ee014",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "630c728da51152adf759449a789d66348beeb4005ae8dd9a852a60a423312b4f",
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
