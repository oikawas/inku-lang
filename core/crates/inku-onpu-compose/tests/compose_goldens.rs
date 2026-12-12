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

use inku_onpu_compose::digest::onpu_digest;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

// 2026-12-12: engine version 0 -> 1; composition and sound are unchanged.
const GOLDEN: [(&str, &str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/materials/w01.json"),
        "1de342144eaa74145373b7ab2198d5878ab4234c44227408ec35b33c02d93db4",
    ),
    (
        "w02",
        include_str!("fixtures/materials/w02.json"),
        "2c5bd3c6a5dc2c354482ab2bb33402023142ef896a1ffd87a47b71baf5c63f03",
    ),
    (
        "w03",
        include_str!("fixtures/materials/w03.json"),
        "dab8639e04511f47c213648d905241aa12ca5c4c876f8497f3cc17ce6ad318cb",
    ),
    (
        "w04",
        include_str!("fixtures/materials/w04.json"),
        "ce712f2ea4d3f9d64edb118c427fb666f153f6d4d853f44fc5e32d9630dd2fbf",
    ),
    (
        "w05",
        include_str!("fixtures/materials/w05.json"),
        "1008e8d838eb6e21de347ea17fccdfe0f84dbc1ac9b808e72f362f75a15046e5",
    ),
    (
        "w06",
        include_str!("fixtures/materials/w06.json"),
        "855699e0b6a734367b98eeed43945ff98b2b100c3fbeb752712c37bf232072ec",
    ),
    (
        "w07",
        include_str!("fixtures/materials/w07.json"),
        "925ab4572a9f52f2adff724933f2e94703674de293bdbb157b039efa74d4f972",
    ),
    (
        "w08",
        include_str!("fixtures/materials/w08.json"),
        "ac8043c8828b875560fca3bd74909cf5c00e0d4b0a5320b2b36e716bf674ccc5",
    ),
    (
        "w09",
        include_str!("fixtures/materials/w09.json"),
        "8e2135d635a5fcd2dbf74a3fefe42f3718488f9736cdc4505986fe75f7ed24fa",
    ),
    (
        "w10",
        include_str!("fixtures/materials/w10.json"),
        "67dff7122cddc5387753021afc01646c57519ef5271366a5781ada6572a9e28b",
    ),
    (
        "w11",
        include_str!("fixtures/materials/w11.json"),
        "668c01b444255e9c9bf9837c1c44aa02ae395b1864481a158f08bde6533a4753",
    ),
    (
        "w12",
        include_str!("fixtures/materials/w12.json"),
        "f7f145433cec43f71894957d1e52724feb1e19da5d1d083c3ac4da16e753a890",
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
