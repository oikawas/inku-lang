//! Shared helpers of the synthesizer tests.
#![allow(dead_code)]

use std::path::PathBuf;

use inku_onpu::{Onpu, Synth};
use sha2::{Digest, Sha256};

/// The layered performances of the twelve S2a works (`onpu_from_material`; layer C of PLAN §10.4: frozen here,
/// kept by hand from now on).
pub const WORKS: [&str; 12] = [
    "layers_w01",
    "layers_w02",
    "layers_w03",
    "layers_w04",
    "layers_w05",
    "layers_w06",
    "layers_w07",
    "layers_w08",
    "layers_w09",
    "layers_w10",
    "layers_w11",
    "layers_w12",
];
/// The songs of the same twelve works (`onpu_from_work`).
pub const SONGS: [&str; 12] = [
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
    let score: Onpu = serde_json::from_slice(&std::fs::read(fixture_path(name)).unwrap()).unwrap();
    assert_eq!(score.engine_version, inku_onpu::ONPU_ENGINE_VERSION);
    score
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

/// S6h: the resonator piano `keys.soft` was until S6g (the table's piano
/// is an FM piano since): the modal method's piano tools stay, tested on
/// this patch.
pub fn modal_piano() -> inku_onpu::VoicePatch {
    serde_json::from_str(
        r#"{ "id": "keys.soft", "algorithm": "modal", "level_cdb": -1561, "reverb_milli": 1500,
      "params": { "modes": [[1000, 800, 1500], [1001, 500, 9000], [999, 250, 7000], [2000, 380, 1000], [2002, 180, 6000], [3000, 200, 800], [3003, 90, 4500], [4000, 120, 600], [5000, 75, 450], [6000, 50, 360], [7000, 32, 300]],
        "hammer_milli": 300, "stretch_ppm": 400, "hardness_milli": 700,
        "board": [[95, 120, 300], [150, 90, 500], [230, 70, 1500], [360, 50, 250], [580, 35, 120]],
        "mallet_milli": 100 },
      "envelope": { "attack_ms": 0, "release_ms": 800 }, "register_cents": [-1200, 2400],
      "note": "Piano (S6f, S6g)" }"#,
    )
    .unwrap()
}

/// The voices table with [`modal_piano`] in place of `keys.soft`.
pub fn with_modal_piano() -> inku_onpu::VoicesAsset {
    let mut table = inku_onpu::voices_asset().clone();
    for patch in &mut table.voices {
        if patch.id == "keys.soft" {
            *patch = modal_piano();
        }
    }
    table
}
