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
//!
//! All twelve changed again on 2026-12-12 (S6e, the author's fourth
//! listening: the theme blurred, everything sounding too much): each work
//! takes a main melody by rule (`focus::main_melody`), 5 dB above the other
//! layers, in the middle, drier, raised to the strength of the layers
//! around it; no more than four melodic and three held layers sound at once
//! (`focus::cap` ends or takes out the lowest-ranked); the others spread
//! from left to right by their marks' places; the clouds of grains are
//! notes of soft keys on the chords' tones; a choir sings four parts; the
//! nature layer is wind, a stream or waves written as notes (no rain), and
//! sinks while the others sound; every Shepard glide falls; and a buzzing
//! string buzzes on leaps of 250 cents or more.
//!
//! All twelve changed again on 2026-12-12 (S6f, the author's fifth
//! listening: thinned a little too far; real waves, a real stream, a real
//! piano; gagaku rather than an organ; low voices; the strings' join): up
//! to six melodic and four held layers sound at once, the ones the earlier
//! caps took out set 7 dB back; the waves come every 10 to 20 s with a
//! backwash and far waves under them (four nature layers); the Shepard
//! instruction adds a shō's falling clusters; men sing under a choir or a
//! solo voice; the pedal chords are held from chord to chord over low
//! strings, their period doubled; the stacked ostinato moves over four bars
//! over low strings; and a buzzing string buzzes on its accents (a
//! phrase's head, the figure's turn, a long note, a downbeat). The voices
//! table's digest changed with it.
//!
//! All twelve changed again on 2026-12-12 (S6g, the author's sixth
//! listening: the waves sounded like a PSG's noise; a great river apart;
//! the sawari as the main melody's own): the low strings stand 6.8 dB
//! higher; the shō is a little stronger; a plucked main melody in a
//! tradition of buzzing bridges takes its string's sawari voice, 1.5 dB
//! higher, and no other layer buzzes; a broad or deep work's stream is a
//! great river. The voices table's digest changed with it.
//!
//! All twelve changed again on 2026-12-12 (S6h, the author's seventh
//! listening: no breaking crest, noise in the waves that was not the sea,
//! no sea underneath; an FM piano rather than a classical one): the voices
//! table's digest changed (the FM piano, the breaking wave's hits, the
//! sea's swells). Under the waves (w01, w03, w05, w06, w08) the paper grain
//! is silent, the break 1 dB higher and 0.8 s longer, and the far waves 12
//! dB louder with a tide of two to four turns a loop.
//!
//! All twelve changed again on 2026-12-12 (wave-refinement, 80s FM piano,
//! mild Shepard & shō): the voices table and mapping table digests changed;
//! `noise.foam` uses smoothed 8 ms band-limited stereo water splashes, heavy
//! low-end impact, gentle bubbles, and a 1.5-octave downward spectral fall;
//! `noise.waves` sits deeper (50–480 Hz, full sub-rumble below 130 Hz) and
//! ~5.5 dB stronger; near waves arrive every ~8–16 s (mean 12 s) in macro
//! waxing-and-waning sets synchronized with `far`'s tide; `keys.soft` takes
//! an 80s DX7-style FM attack (1 ms, 7x glassy tine, brisk index decay),
//! curved damper release (650 ms), subtle stereo width (450), and richer
//! hall/plate reverb send (2200); and `shepard.*` and `sho` roll off harsh
//! upper harmonics/formants (warm vowel o/u formants, softer shō breath
//! and stereo width with chest resonance, milder shō strength).

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "8f33245006ba18ce4f82b7a20f3876a14676019d447bfc2fbc0052f2ae247908",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "70167d34b2a71cba5a6bf35c388fb7b96901b2367a4a131c8cbdd04e21b24d6d",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "46aab45377a8a6ead3b4a2b3be09b5e2579289c4023b0327eb4e1a7e32f50b76",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "0b4bd9e888aa28d0d1c2013aa51c46464f6189998f26fa3e86a1d6a73ff079ae",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "56ddb6fba978a436ca8605e86c3567dc5c1007701d27127ef5cb3b2958bbc789",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "bf52406bb40a3f82ca2412c8086fb04771e3b2c5306b66bfaf634ff9f4db6922",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "88c83c8cbef4d727a9a45b5ea6dea3a95eff985b6dab41831d8f1930ba0bead1",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "99d2b66a6047d5845f8838c79c2467ed59cb373be34eb78222bd1102d365d4f5",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "8b718ea174387c6311fb1d634eff6988cd1193315ff7058477c0eaee7e7396d3",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "953cf1a661c0f45187e11b7e6a802bf8ec97142947d271f7624f855061f99db5",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "42300452d8a15a62f6bec904af6fc7cde7b2736dd134e3d34e610daf16ac2f89",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "ae3624de96844cbdddbd96af6103a790bc20175951c36c8f51f687a773c4928e",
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
