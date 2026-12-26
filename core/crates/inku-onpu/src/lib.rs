//! Onpu (音譜): the sound score inku makes from a drawn work, and the tables
//! its synthesizer reads.
//!
//! An Onpu is integer-only JSON (`inku.onpu.v1`): times in samples inside one
//! loop, pitches in 1/100 cents, strengths in 1/1000, gains in 1/100 dB. The
//! same core builds the same Onpu and the same samples on every host. This
//! crate has the value types, the decimal seed, the host-independent f32
//! functions, the noise generator and the synthesizer (`Synth`: an Onpu →
//! stereo samples); the work → material → Onpu steps live in
//! `inku-onpu-compose`.

#![forbid(unsafe_code)]

pub mod chamber;
pub mod det_float;
pub mod dsp;
pub mod loudness;
pub mod museum;
pub mod nature;
pub mod rng;
pub mod seed;
pub mod synth;
pub mod types;
pub mod voice;
pub mod voices;
pub mod wav;

pub use det_float::DetFloat32;
pub use rng::SplitMix64;
pub use seed::DecimalSeed;
pub use synth::{Loudness, Synth, SynthError, SynthStats, render_steady_cycle};
pub use types::*;
pub use voices::{
    VOICES_ASSET_BYTES, VOICES_ASSET_SHA256, VOICES_SCHEMA, VoiceAlgorithm, VoiceEnvelope,
    VoicePatch, VoicesAsset, song_voices, voices_asset,
};
