//! The Onpu (`inku.onpu.v1`) value types.
//!
//! Every field is an integer (or a string): times are samples at 48 kHz,
//! positions are inside one loop (`0 <= at < length_samples`), pitches are
//! 1/100 cents from the tonic, strengths are 1/1000 and gains 1/100 dB. A
//! number written by a browser and by Rust then has one spelling, and the
//! digest of an Onpu does not depend on who wrote it.
//!
//! The synthesizer reads `cycle`, `tuning`, `tonic_shifts`, `space`, `layers`
//! and `swell`. `form`, `provenance` and `diagnostics` are a record only.

use serde::{Deserialize, Serialize};

use crate::DecimalSeed;

pub const ONPU_SCHEMA: &str = "inku.onpu.v1";
/// The version of the sound engine (the composer and the synthesizer), as
/// SPEC §2.1 rules for the drawing and DDL engines: raised when the same
/// input sounds otherwise or the engine can play more. 0 while music-core
/// is being built: the sound may change without a raise, and it becomes 1
/// when the last stage (S9) is done.
pub const ONPU_ENGINE_VERSION: u32 = 18;
/// The rule (`LayerOrigin::rule`) of the layers of a song written around one
/// melody. An Onpu that has one is a song, and plays with the voices tuned
/// for it ([`crate::song_voices`]).
pub const SONG_RULE: &str = "song.melody.v1";
pub const SAMPLE_RATE: u32 = 48_000;

/// Upper bounds of one Onpu; the composer drops whole trailing layers past
/// them and records a diagnostic.
pub const MAX_LAYERS: usize = 64;
pub const MAX_EVENTS: usize = 16_384;
pub const MAX_ONPU_JSON_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Onpu {
    pub schema: String,
    pub engine_version: u32,
    pub seed: DecimalSeed,
    pub cycle: Cycle,
    pub tuning: Tuning,
    /// Key changes; empty for none.
    pub tonic_shifts: Vec<TonicShift>,
    pub space: Space,
    pub layers: Vec<Layer>,
    /// The loudness arc over the loop.
    pub swell: Vec<SwellPoint>,
    pub form: FormRecord,
    pub provenance: Provenance,
    pub diagnostics: Vec<OnpuDiagnostic>,
}

/// One turn of the loop (length L).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cycle {
    /// Always [`SAMPLE_RATE`].
    pub sample_rate: u32,
    pub beat_samples: u32,
    pub beats_per_bar: u8,
    pub bars: u16,
    /// `beat_samples * beats_per_bar * bars`.
    pub length_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// An id of the scales table (`onpu-scales-v1.json`).
    pub scale_id: String,
    pub tradition: String,
    pub tonic_millihz: u32,
    /// From 0, ascending, each below 120000.
    pub degrees_cents_x100: Vec<i32>,
    /// Not 0 only for a paired tuning (the beating of Balinese gamelan pairs).
    pub pair_beat_millihz: u32,
}

/// From loop position `at`, move the tonic by `cents_x100`, gliding over
/// `ramp_samples`. Ascending `at`; the last shift is always back to 0.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TonicShift {
    pub at: u64,
    pub cents_x100: i32,
    pub ramp_samples: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    pub ground: String,
    pub absorb_milli: u32,
    pub tooth_milli: u32,
    pub reverb_lowpass_milli: u16,
    pub reverb_send_milli: u16,
    /// The paper-grain noise level, 1/100 dB.
    pub tooth_noise_cdb: i16,
    pub delay: Option<TapeDelay>,
}

/// A fixed delay time (constant in time, so it needs no L/k period); only the
/// wobble of the feedback path has a period, L / `wobble_cycles_per_loop`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapeDelay {
    pub time_samples: u32,
    pub feedback_milli: u16,
    pub lowpass_milli: u16,
    pub wobble_cents_x100: u16,
    pub wobble_cycles_per_loop: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub id: u16,
    pub origin: LayerOrigin,
    pub role: LayerRole,
    /// An id of the voices table (`onpu-voices-v1.json`).
    pub voice_id: String,
    /// The layer's period is L / `cycles_per_loop`; at least 1.
    pub cycles_per_loop: u32,
    /// `[enter, leave]`; enter > leave wraps over the seam; `[0, L]` always sounds.
    pub window: [u64; 2],
    pub window_fade_samples: u32,
    /// 1/100 dB; -1800 is -18 dB.
    pub gain_cdb: i16,
    /// -1000..=1000.
    pub pan_milli: i16,
    /// Empty for a procedural layer.
    pub events: Vec<Event>,
    pub motion: Option<Motion>,
    pub procedural: Option<Procedural>,
    /// Every note swells to its end and stops (a reversed attack,
    /// `process.scraped`). Left out of the JSON when false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reverse_attack: bool,
    /// Bands cut out of this layer's additive partials (`carve.*`, put on the
    /// ground drone). Left out of the JSON when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notches: Vec<Notch>,
    /// S6e: this layer's share (1/1000) of its voice's reverb send; the
    /// main melody stays drier and nearer. Left out of the JSON at 1000.
    #[serde(default = "full_send", skip_serializing_if = "is_full_send")]
    pub send_milli: u16,
    /// S6e: the layer sinks by up to this share (1/1000) while the other
    /// layers' windows are open, so it is heard where they fall silent (the
    /// nature layer). Left out of the JSON at 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub duck_milli: u16,
}

/// A layer's reverb send when the JSON leaves it out.
pub const FULL_SEND_MILLI: u16 = 1000;

fn full_send() -> u16 {
    FULL_SEND_MILLI
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_full_send(value: &u16) -> bool {
    *value == FULL_SEND_MILLI
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u16) -> bool {
    *value == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// A notch: the partials of a scale degree's pitch class (in every octave,
/// within a semitone) are lowered by up to `depth_cdb` (1/100 dB, ≤ 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notch {
    pub degree: i16,
    pub depth_cdb: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerOrigin {
    /// `None` for a ground layer.
    pub instruction_index: Option<u32>,
    pub chunk: Option<u16>,
    /// The id of the rule that made the layer (`motif.ostinato.closed`…).
    pub rule: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerRole {
    Drone,
    Ostinato,
    Melody,
    Texture,
    Pulse,
    Vocal,
    Shepard,
    Grain,
    Noise,
    Rest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    /// Position inside the loop.
    pub at: u64,
    pub dur: u64,
    /// Scale degree, counted across octaves.
    pub degree: i16,
    pub detune_cents_x100: i32,
    pub velocity_milli: u16,
}

/// A slow movement with period L / `cycles_per_loop`; its phase is computed
/// from the loop position, never accumulated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub target: MotionTarget,
    pub shape: MotionShape,
    pub depth_milli: u16,
    /// The depth of a `Pitch` motion, 1/100 cents.
    pub depth_cents_x100: u16,
    pub cycles_per_loop: u32,
    pub phase_milli: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionTarget {
    Pitch,
    Gain,
    Pan,
    Brightness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionShape {
    Sine,
    Smooth,
    Pink,
    Jitter,
}

/// Layers made by a procedure rather than written out as events.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Procedural {
    /// Octave-spaced sines whose sum seems to rise (or fall) without end.
    Shepard {
        rising: bool,
        octaves: u8,
        cycles_per_loop: u32,
        center_octave_x100: i16,
        base_millihz: u32,
    },
    /// A cloud of short grains, each drawn from the position and the layer
    /// number (never written out).
    Grain {
        grains_per_beat_milli: u32,
        grain_samples: u32,
        degree_low: i16,
        degree_high: i16,
        salt: u32,
    },
    /// Band-limited noise (the paper grain, a ticking ground).
    Noise { band_low_hz: u16, band_high_hz: u16 },
}

/// `at_milli` is 1/1000 of L; the first and last points have the same gain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwellPoint {
    pub at_milli: u16,
    pub gain_milli: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormRecord {
    /// `"circle"` or `"jo_ha_kyu"`.
    pub kind: String,
    pub bpm_x100: u32,
    pub polymeter: Option<[u8; 2]>,
    /// The weights of the three techniques (phase loops, build, sequenced scales).
    pub technique_weights_milli: [u16; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    /// The material digest: SHA-256 of the domain `inku.onpu.material.v1`, one
    /// NUL byte, the canonical JSON length (big-endian u64) and the canonical
    /// JSON, the same form as `inku_score::canonical_score_digest`.
    pub material_digest: String,
    pub score_digest: String,
    /// The drawing engine version that made the material.
    pub render_engine_version: String,
    pub mapping_asset_sha256: String,
    pub scales_asset_sha256: String,
    pub rhythms_asset_sha256: String,
    pub voices_asset_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnpuDiagnostic {
    pub code: String,
    pub layer: Option<u16>,
    pub detail: String,
}
