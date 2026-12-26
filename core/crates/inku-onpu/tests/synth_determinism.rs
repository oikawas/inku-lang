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
    assert_eq!(goldens.len(), 16);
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
