//! T-DET-3: the same Onpu gives the same bits on every host. The SHA-256 of
//! the little-endian f32 samples is frozen in `fixtures/onpu/pcm_sha256.json`
//! (layer C of PLAN §10.4); this test checks it on the host that runs it
//! (macOS arm64 by hand, Linux x86_64 in CI) and
//! `inku-onpu-wasm/tests/node/run.mjs` checks it on wasm32.
//!
//! The twelve works (their layered performances and their songs) are hashed
//! over their first two seconds (PLAN §14), the
//! seam fixtures over two whole turns (both sides of the seam, the key
//! change, the ticks and the tied drone) and the worst case over two seconds.

mod common;

use common::{pcm_sha256, render, synth};
use inku_onpu::{SAMPLE_RATE, Synth};
use serde::Deserialize;

#[derive(Deserialize)]
struct Golden {
    name: String,
    frames: usize,
    sha256: String,
}

#[test]
fn t_det_3_the_pcm_matches_the_frozen_digests() {
    let path = common::fixture_path("pcm_sha256");
    let goldens: Vec<Golden> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(goldens.len(), 28);
    let actual: Vec<(String, String)> = goldens
        .iter()
        .map(|golden| {
            let pcm = render(&mut synth(&golden.name), golden.frames, 4800);
            (golden.name.clone(), pcm_sha256(&pcm))
        })
        .collect();
    let expected: Vec<(String, String)> = goldens
        .iter()
        .map(|golden| (golden.name.clone(), golden.sha256.clone()))
        .collect();
    assert_eq!(actual, expected);
}

/// A seek gives the sound of a render from the first frame, not its bits:
/// within −110 dB of it in the middle of a note longer than a seek renders,
/// just after the seam and near the loop's end.
#[test]
fn a_seek_sounds_as_a_render_from_the_start() {
    let second = u64::from(SAMPLE_RATE);
    let mut score = common::onpu("w10");
    let length = score.cycle.length_samples;
    let strings = score
        .layers
        .iter_mut()
        .find(|layer| layer.voice_id == "strings.ensemble")
        .unwrap();
    strings.events[40].dur = 20 * second;
    let held = strings.events[40].at + 15 * second + 123;

    let through = render(
        &mut Synth::new(&score).unwrap(),
        (length + 5 * second) as usize,
        4800,
    );
    for (way, frame) in [
        (None, held),
        (Some(length / 2), length + 4801),
        (None, length - 2 * second),
    ] {
        let mut synth = Synth::new(&score).unwrap();
        // As the Web does: its first half second, then the seek.
        render(&mut synth, 24_000, 24_000);
        for target in way.into_iter().chain([frame % length]) {
            synth.seek(target);
            assert_eq!(synth.cycle_position(), target);
        }
        assert_eq!(synth.absolute_frames(), frame);
        let frames = 4 * second as usize;
        let heard = render(&mut synth, frames, 4800);
        let expected = &through[2 * frame as usize..][..2 * frames];
        let (mut off, mut sound) = (0.0, 0.0);
        for (a, b) in heard.iter().zip(expected) {
            off += f64::from(a - b) * f64::from(a - b);
            sound += f64::from(*b) * f64::from(*b);
        }
        assert!(off < 1e-11 * sound, "at {frame}: {off:e} of {sound:e}");
    }
}
