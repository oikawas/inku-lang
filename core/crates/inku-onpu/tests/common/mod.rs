//! Shared helpers of the synthesizer tests.
#![allow(dead_code)]

use std::path::PathBuf;

use inku_onpu::{Onpu, Synth};
use sha2::{Digest, Sha256};

/// The Onpu of the twelve S2a works (layer C of PLAN §10.4: frozen here,
/// kept by hand from now on).
pub const WORKS: [&str; 12] = [
    "w01", "w02", "w03", "w04", "w05", "w06", "w07", "w08", "w09", "w10", "w11", "w12",
];
/// The hand-made 12-second loops: notes held over the seam; hits with a
/// key change; every voice of the table with a notch, a reversed attack, a
/// pitch motion on a plucked string, grains, a Shepard glide, a tape delay
/// and a key change the held drone follows (S3b; S6b: the drone's second
/// note, the reedy glide, the buzzing string's motion).
pub const SEAMS: [&str; 3] = ["seam_sustain", "seam_hits", "all_voices"];
/// 48 notes held at once, with the reverb, the tape delay and a Shepard
/// glide; `worst_methods.json` names the voice of each method it is played
/// with for T-RT-2.
pub const WORST: &str = "worst_48";

pub fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/onpu/{name}.json"))
}

pub fn onpu(name: &str) -> Onpu {
    serde_json::from_slice(&std::fs::read(fixture_path(name)).unwrap()).unwrap()
}

pub fn synth(name: &str) -> Synth {
    Synth::new(&onpu(name)).unwrap()
}

/// `frames` frames, asked for `chunk` frames at a time.
pub fn render(synth: &mut Synth, frames: usize, chunk: usize) -> Vec<f32> {
    let mut out = vec![0.0; 2 * frames];
    for piece in out.chunks_mut(2 * chunk) {
        synth.render(piece);
    }
    out
}

/// The SHA-256 of the samples as little-endian f32 bytes.
pub fn pcm_sha256(samples: &[f32]) -> String {
    let mut hasher = Sha256::new();
    for sample in samples {
        hasher.update(sample.to_le_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
