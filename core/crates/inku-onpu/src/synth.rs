//! The synthesizer: an Onpu → interleaved stereo f32 at 48 kHz, the same bits
//! on every host and for every call length.
//!
//! - **Blocks.** The synthesizer works in blocks that end at every loop
//!   position divisible by 128 and at the loop's end, whatever length
//!   `render` is called with; `render` copies from the current block. Control
//!   values (window, swell, motions, the chorus drift, the key glide, the
//!   tape delay's wobble) are computed by their position formula at each
//!   block's ends and drawn straight between them.
//! - **Oscillators.** Every oscillator (additive partials, subtractive and
//!   formant saws, FM operators, Shepard partials) runs a whole number of
//!   cycles per loop (its frequency is rounded to a multiple of 1/L Hz: at
//!   most 0.3 cents off at 20 Hz in a three-minute loop). Its phase at a
//!   block's start is then an exact formula of the loop position: the integer
//!   part `k·p mod L`, plus the phase modulations of the pitch motion, the
//!   chorus drift and the key glide, each a function of the position alone.
//!   Inside the block a recursive oscillator (`y[n] = 2cos(ω)·y[n−1] −
//!   y[n−2]`) or a phase ramp runs from it. A note held over the seam keeps
//!   its phase, and the loop's second turn equals its third.
//! - **Key changes.** Every sounding note follows the tonic's glide (a held
//!   drone too, so no note is left a whole tone away from the new key). The
//!   glide is a phase modulation: the integral of the frequency ratio over
//!   the loop is rounded to whole cycles per oscillator, so the phase closes
//!   at the seam. String, resonator and membrane models take the ratio as a
//!   delay length or a resonance frequency each block.
//! - **Notes.** A note starts at its loop position and sounds on in absolute
//!   time, across the seam, until its end and release. A note that ends where
//!   the same pitch of the same layer starts again is tied: the voice goes on
//!   without a new attack (a ground drone over the whole loop never restarts).
//!   Noise starts from the layer, the note and the loop position, never the
//!   clock. Grain layers are expanded into short notes when the Onpu is read,
//!   each drawn from the layer, its salt and its number.
//! - **Output.** Dry mix + tape delay (ping-pong, from the instrument layers)
//!   → FDN reverb → master gain (from the loudness estimate, `loudness.rs`:
//!   every Onpu to the same RMS) → 20 Hz DC blocker → a presence dip (−6.9
//!   dB at 3.8 kHz) and a soft master low-pass (13 kHz) →
//!   soft limiter → fades.
//! - **Seeking.** `seek` goes forward without rendering all of the way: what
//!   depends on the loop position alone is right at once, and the last
//!   seconds before the target ([`SEEK_WARM_SAMPLES`]) are rendered, from the
//!   first note that still sounds in them, so the notes and the tails are
//!   there. The samples after it are not the bits of a render through, but
//!   within −110 dB of them.
//! - `render` and `seek` allocate nothing; `new` allocates every buffer.

use std::f64::consts::TAU;

use crate::dsp::{
    BandBank, Choir, ColorFilter, DcBlocker, Fdn, HALL_TIME_S, MASTER_LOWPASS_HZ, MASTER_LOWPASS_Q,
    NoiseColor, PRESENCE_DIP_CUT, PRESENCE_DIP_HZ, PRESENCE_DIP_Q, SAMPLE_RATE_HZ, Svf,
    SvfCoefficients, TapeDelayLine, flush, reverb_time_s, sin_cycles, soft_limit,
};
use crate::loudness::{
    APART_GAIN, NoteSpan, PEAK_CEILING, SONG_SHARE, master_gain, note_energy, peak_bound,
};
use crate::rng::SplitMix64;
use crate::types::{
    Layer, MAX_EVENTS, MAX_LAYERS, MotionShape, MotionTarget, ONPU_ENGINE_VERSION, ONPU_SCHEMA,
    Onpu, Procedural, SAMPLE_RATE, SONG_RULE, Space,
};
use crate::voice::EnvelopeCurve;
pub use crate::voice::KARPLUS_LINE;
use crate::voice::{
    BREATH_HIGH_SHARE, BREATH_PULSE_MOST, Bubbles, CHEST_HZ, CLOSED_SHARE, CLOSED_VOWEL, CRASH_CAP,
    CRASH_HIT_DECAY, CRASH_SMOOTH_POLE, Churn, Engine, Envelope, EnvelopeSamples, FmPiano,
    HORN_EDGE, Lead, MAX_PARTIALS, MAX_SHEPARD_HARMONICS, Piano, PreparedVoice, SWARM_BANDS,
    SYMPATHETIC_HZ, SYMPATHETIC_LINE, SYMPATHETIC_LOSS, Stage, Swarm, SwarmState, Swells, TRACK_HZ,
    VOICE_CEILING_HZ, colored_band_l1, colored_band_typical, decay_factor, formant_bands,
    formants_between, halves_power, karplus_period, karplus_smoothing, mallet_samples,
    oscillator_groups, raise_formants, singer_band, sympathetic_match, valve, vowel_weight,
};
use crate::voices::{VOICES_ASSET_SHA256, VoicesAsset, song_voices, voices_asset};

/// Control values are drawn straight between block ends this far apart.
pub const BLOCK: usize = 128;
/// Notes that sound at once; a further note steals the quietest (PLAN §9.3
/// said the oldest; that cut a ground held since the start).
pub const MAX_VOICES: usize = 48;
/// Voice slots: the sounding notes and the stolen ones fading out.
pub const VOICE_SLOTS: usize = 64;
/// A stolen voice fades out over 10 ms.
pub const STEAL_FADE_SAMPLES: u32 = 480;
/// [`Synth::seek`] renders at least this much before its target (6 s; after
/// 2 s the samples were still −59 dB off a render through), or for as long as
/// what rang before takes to fall by [`SEEK_FALL_DB`].
pub const SEEK_WARM_SAMPLES: u64 = 6 * SAMPLE_RATE as u64;
const SEEK_FALL_DB: f64 = 110.0;
/// Partials above this fraction of the sample rate are left out (no aliasing).
const PARTIAL_CEILING_RATIO: f64 = 0.45;
/// The chorus drift: partial (or oscillator) `i` swings this many times a
/// loop (pairwise coprime, about 0.04–0.4 Hz in a three-minute loop).
const CHORUS_CYCLES: [u64; MAX_PARTIALS] = [
    7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67,
];
/// Each drift starts at its own phase (fractions of a turn).
const CHORUS_PHASES: [f64; MAX_PARTIALS] = [
    0.0, 0.37, 0.71, 0.13, 0.52, 0.89, 0.26, 0.64, 0.05, 0.43, 0.81, 0.19, 0.57, 0.95, 0.31, 0.68,
];
/// The tape delay: the share of the instrument layers sent to it and of its
/// echoes mixed back.
pub const DELAY_SEND: f32 = 0.5;
pub const DELAY_RETURN: f32 = 0.35;
/// The longest delay time and the largest feedback a tape delay may ask for.
const DELAY_MAX_SAMPLES: u32 = 4 * SAMPLE_RATE;
const DELAY_FEEDBACK_MAX_MILLI: u16 = 900;
/// A reversed attack stops over 60 ms.
pub const REVERSE_RELEASE_SAMPLES: u32 = 2880;
/// Grains a grain layer may expand into, and the grain lengths allowed.
pub const MAX_GRAINS: u64 = 4096;
const GRAIN_SAMPLES: (u32, u32) = (96, SAMPLE_RATE);
/// Notches a layer may carry, and the half-width of each (cents).
pub const MAX_NOTCHES: usize = 8;
const NOTCH_HALF_WIDTH_CENTS: f64 = 100.0;
/// A procedural Shepard glide sounds at 0.15 (−16.5 dB) of a layer's level:
/// it sounds everywhere in its window and stays a background (S6b: the
/// author found the background sounds ruled the whole; 0.5 before, then
/// 0.3; S6e: the reed of 0e639200, which the author found at one with the
/// rest, small, for every work; S6f: halved again under the shō's chords,
/// which now carry the fall).
pub const SHEPARD_LEVEL: f64 = 0.075;
/// The sawari bridge: the string strikes it while it swings below this.
const SAWARI_BARRIER: f32 = 0.1;
/// S6g: the softest strength the barrier counts (a softer note barely
/// reaches it either way).
const SAWARI_SOFTEST: f32 = 0.1;
/// An FM voice's index falls for notes above this (Hz) as `(f0/f)^(1/4)`,
/// to at most 0.6 of itself: high bells stay round (S6b: from `sqrt(f0/f)`
/// down to 0.35, which thinned the highs).
const FM_INDEX_KEY_HZ: f64 = 400.0;
const FM_INDEX_KEY_FLOOR: f64 = 0.6;
/// An FM voice's index dies away towards this share of itself, not to 0:
/// a held FM note keeps its overtones instead of thinning to a sine (S5;
/// S6b: 0.4 → 0.6).
const FM_INDEX_FLOOR: f32 = 0.6;
/// S6h: an FM piano's body index dies towards this share of itself (its
/// aftersound clear, nearly a sine with a few overtones).
const FM_PIANO_INDEX_FLOOR: f32 = 0.25;
/// A plucked string's scrape is at its full level when the pitch moves this
/// fast (cents a second), and grows as the square of the speed below it.
const SLIDE_FULL_CENTS_PER_S: f64 = 600.0;
/// Each layer's vowel move starts this far (a share of a turn) after the
/// previous layer's (the golden ratio's fraction).
const VOWEL_PHASE_STEP: f64 = 0.618_033_988_749_894_9;
/// S6d: the vibrato of oscillator (or singer) `i`, Hz, and a slower second
/// swing at 0.45 of its depth that makes it irregular. Each is rounded to
/// whole cycles a loop, so the phase closes at the seam.
const VIBRATO_HZ: [f64; MAX_PARTIALS] = [
    5.1, 5.6, 4.8, 5.9, 5.3, 4.6, 5.7, 5.0, 5.4, 4.9, 5.8, 5.2, 4.7, 5.5, 6.0, 4.5,
];
const VIBRATO_SLOW_HZ: [f64; MAX_PARTIALS] = [
    1.3, 0.9, 1.7, 1.1, 1.5, 0.8, 1.9, 1.2, 1.6, 1.0, 1.4, 0.7, 1.8, 1.25, 0.95, 1.55,
];
const VIBRATO_SLOW_SHARE: f64 = 0.45;
/// A horn at the end of a line: the time constant (samples) of its fall and
/// how far the filter closes (octaves).
const HORN_FALL: f64 = 0.06 * SAMPLE_RATE_HZ;
const HORN_CLOSE: f64 = 1.6;
/// How open a horn's filter still is where one note slides into the next
/// (a share of its hold), and the Q of its bell and of its edge.
const HORN_SLID: f64 = 0.7;
const HORN_BELL_Q: f64 = 1.0;
const HORN_EDGE_Q: f64 = 2.2;
/// A formant voice's vibrato sets in over this long after the onset.
const FORMANT_VIBRATO_S: f64 = 0.3;
/// Where each singer stands in the spread (a share of ±`spread_cents`):
/// irregular, the first at the pitch (S6d; evenly spread before).
const SINGER_PLACES: [f64; MAX_PARTIALS] = [
    0.0, -0.83, 0.61, -0.37, 0.97, -0.58, 0.29, -1.0, 0.76, -0.14, 0.45, -0.69, 0.88, -0.27, 0.13,
    -0.92,
];
/// When each singer enters, a share of the voice's stagger, and how long
/// each takes to come in (samples).
const SINGER_ENTRIES: [f64; MAX_PARTIALS] = [
    0.0, 0.55, 0.25, 0.85, 0.4, 1.0, 0.15, 0.7, 0.5, 0.9, 0.3, 0.65, 0.1, 0.8, 0.45, 0.95,
];
const SINGER_RAMP_SAMPLES: f64 = 2400.0;
/// Each singer's level sinks slowly by up to this share.
const SINGER_SWAY: f32 = 0.2;
/// A loose choir ([`crate::voice::Lead::loose`]): how far the singers'
/// vibratos differ in depth, how far below a new phrase's pitch each
/// starts (at least, and up to that much more) and how soon it is there.
const SINGER_DEPTH: f64 = 0.6;
const SINGER_SCOOP_CENTS: [f64; 2] = [10.0, 55.0];
const SINGER_SCOOP_S: f64 = 0.06;
/// Its pitch's two walks: a value this often (samples), this far (cents,
/// about the deviation), and a walk's usual speed against its step.
const WANDER_SAMPLES: [f64; 2] = [16_800.0, 4200.0];
const WANDER_CENTS: [f64; 2] = [9.0, 7.0];
const WANDER_SPEED: f64 = 0.55;
/// The vibrato's phase moves by this share of a turn with the slow walk.
const VIBRATO_WAVER: f64 = 0.45;
/// The voice's uneven periods: a phase this far off at 400 Hz, anew
/// this often.
const JITTER_CYCLES: f64 = 0.016;
const JITTER_SAMPLES: f64 = 128.0;
/// A smooth slide's time against the usual one's: it starts more slowly.
const SLIDE_PACE: f64 = 0.6;
/// A singer's level wanders by up to this share, and by this from one
/// period to the next.
const SINGER_SWELL: f64 = 0.35;
const SINGER_SHIMMER: f64 = 0.12;
/// How far a mouth's first two formants move by themselves, and how often.
const STIR: [f64; 2] = [0.10, 0.12];
const STIR_SAMPLES: f64 = 13_000.0;
/// A choir's usual level a singer (the breath's pulses follow it).
const PULSE_USUAL: f32 = 0.45;
/// The low pass of a loose voice opens over this long.
const TILT_OPEN_S: f64 = 0.15;
/// The breath at a formant voice's onset dies away with this time constant.
const ONSET_BREATH_S: f64 = 0.12;
/// An additive overtone `i` swells this many times a loop (S6d).
const SHIMMER_CYCLES: [u64; MAX_PARTIALS] =
    [3, 5, 7, 4, 9, 11, 6, 13, 8, 15, 10, 17, 12, 19, 14, 21];
/// A grain of a struck voice (S6d) rings at most this many times its
/// length after its note ends.
const GRAIN_RING: u64 = 4;
/// S6e: a note of a sliding voice slides in from the layer's note that
/// ended at most this long before it (samples, 0.3 s).
const PORTAMENTO_GAP_SAMPLES: u64 = 14_400;
/// S6e: the fizz of a noise voice: a one-pole (about 60 Hz) of white
/// noise, rectified and raised so it often reaches 1.
const FIZZ_POLE: f32 = 0.008;
const FIZZ_GAIN: f32 = 12.0;
/// S6f: how far a sung note's tone sinks under its breath as its release
/// ends.
const RELEASE_TONE_SINK: f32 = 0.75;
/// S6e: a ducking layer sinks fully once this many other layers' windows
/// are open (half as far for one).
const DUCK_FULL_LAYERS: f64 = 2.0;

/// Why an Onpu cannot be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SynthError {
    /// `schema`, `engine_version`, `voices_asset` or `invalid`.
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for SynthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SynthError {}

fn invalid(message: impl Into<String>) -> SynthError {
    SynthError {
        code: "invalid",
        message: message.into(),
    }
}

/// The loudness bound, the loudness estimate and the master gain made from
/// the estimate (`loudness.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// The largest mix before the reverb (the dry voices and the tape
    /// delay's echoes) the Onpu can reach, before the master gain.
    pub dry_bound: f64,
    /// The RMS over the loop the score is reckoned to give, before the
    /// master gain (the voices' measured levels included).
    pub estimated_rms: f64,
    /// The peak reckoned from the bound summed as power (`√` of the largest
    /// sum of the squared note bounds), before the master gain.
    pub estimated_peak: f64,
    pub master_gain: f32,
}

/// What the synthesizer measured while it ran.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SynthStats {
    /// Samples the soft limiter bent.
    pub limited_samples: u64,
    /// The largest absolute mix before the reverb (before the master gain).
    pub peak_dry: f32,
    /// The largest absolute output.
    pub peak_output: f32,
    /// Notes that stole a voice.
    pub steals: u64,
}

#[derive(Clone, Copy, Debug)]
struct ShapeMotion {
    target: MotionTarget,
    shape: MotionShape,
    depth: f64,
    cycles: u64,
    phase: f64,
}

/// A procedural Shepard layer: octave-spaced sines whose octave position
/// `x = k + u` rises (or falls) by `cycles` octaves a loop, weighted by a
/// bell that is 0 at both ends of the span.
#[derive(Clone, Copy, Debug)]
struct ShepardLayer {
    octaves: u32,
    rising: bool,
    cycles: u64,
    base_hz: f64,
    center: f64,
    width: f64,
    /// `base · L / (fs · cycles · ln 2)`: the phase at octave position `x`
    /// is `±amplitude · 2^x`.
    phase_scale: f64,
    /// Each component's harmonics `(multiple, strength)` (S6b).
    harmonics: [(f64, f64); MAX_SHEPARD_HARMONICS],
    harmonic_count: usize,
    /// 1 / the largest sum of the weights.
    norm: f64,
    /// S6d: the vowel weighting the partials, each component's pitch
    /// drift (cents) and level swell.
    vowel: Option<[f64; 3]>,
    drift_cents: f64,
    tremble: f64,
}

#[derive(Clone, Debug)]
struct PreparedLayer {
    id: u16,
    voice: usize,
    gain: f64,
    pan: f64,
    max_velocity: f32,
    window_enter: u64,
    /// 0 for a layer that always sounds.
    window_length: u64,
    window_fade: u64,
    motion: Option<ShapeMotion>,
    /// A procedural noise layer's colour, band, largest output and band
    /// edges (Hz; a brightness motion moves them, S6d).
    noise: Option<(NoiseColor, SvfCoefficients, f64, [f64; 2], f64)>,
    shepard: Option<ShepardLayer>,
    reverse: bool,
    /// (the pitch in cents above 1 Hz, any octave of it; the share cut at its centre).
    notches: Vec<(f64, f64)>,
    /// The layer feeds the tape delay (the instrument layers, not the ground).
    delayed: bool,
    /// S6e: a ground layer (`ground.*`), the layer's share of its voice's
    /// reverb send, and how far it sinks while the other layers sound.
    ground: bool,
    send: f32,
    duck: f64,
}

#[derive(Clone, Copy, Debug)]
struct Scheduled {
    at: u64,
    dur: u64,
    layer: u16,
    frequency: f64,
    velocity: f32,
    /// The note this one continues without a new attack.
    tied_from: Option<u32>,
    /// A grain of a grain layer: windowed over its length, never tied.
    grain: bool,
    /// S6e: the cents from the note before to this one's pitch, for a
    /// voice that slides (0 for none).
    glide_cents: f32,
    /// The layer's next note follows at once: this one's release is the
    /// voice's legato.
    linked: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    active: bool,
    event: u32,
    layer: u16,
    voice: u16,
    start: u64,
    end: u64,
    /// The first sample inside the current block (only the start block).
    offset: usize,
    velocity: f32,
    /// The note's velocity relative to the strongest note in this layer.
    touch: f32,
    envelope: Envelope,
    /// 1 until stolen, then down to 0 over the steal fade.
    steal_gain: f32,
    stolen: bool,
    /// A reversed attack: the engine does not die away while the note swells.
    sustained: bool,
    /// The note's frequency (before glide and motion).
    frequency: f64,
    // Oscillators (additive partials, saws, FM operators) or modes.
    count: usize,
    cycles: [u64; MAX_PARTIALS],
    amplitude: [f32; MAX_PARTIALS],
    partial_decay: [f32; MAX_PARTIALS],
    /// Phase-modulation depths, in cycles: the pitch motion, the chorus drift
    /// and the key glide (Hz × whole-cycle correction; × E(p) / fs).
    motion_depth: [f64; MAX_PARTIALS],
    chorus_depth: [f64; MAX_PARTIALS],
    glide_hz: [f64; MAX_PARTIALS],
    /// Each mode's frequency (Hz) before glide, motion and sweep.
    mode_hz: [f64; MAX_PARTIALS],
    pitch_drop: f64,
    re: [f32; MAX_PARTIALS],
    im: [f32; MAX_PARTIALS],
    norm: f32,
    /// The first stored partial is the table's first (brightness leaves it alone).
    has_fundamental: bool,
    // FM: the index above its floor, dying away, and the floor.
    index: f32,
    index_floor: f32,
    index_decay: f32,
    // Subtractive and formant filters.
    lowpass: SvfCoefficients,
    filters: [Svf; 3],
    // Modal strike.
    mallet: u32,
    struck: u32,
    mallet_norm: f32,
    // Strike or hit noise.
    rng: SplitMix64,
    color: ColorFilter,
    noise_filter: Svf,
    noise_level: f32,
    noise_decay: f32,
    // Karplus–Strong.
    delay_int: usize,
    delay_frac: f32,
    karplus_smoothing: f32,
    write: usize,
    last: f32,
    // A plucked string's scrape (its noise, colour, band and the level at
    // the block's start).
    slide_rng: SplitMix64,
    slide_color: ColorFilter,
    slide_filter: Svf,
    slide_level: f32,
    /// A modal voice's stick: its burst's decay (it plays through the
    /// scrape's colour and band).
    tap_decay: f32,
    tap_open: f32,
    /// A formant voice's place in its vowel's move (a share of a turn).
    vowel_phase: f64,
    /// S6d: each oscillator's vibrato (its two swings' cycles a loop and
    /// depths in cycles), when it sets in and over how long (samples).
    vibrato_cycles: [[u64; 2]; MAX_PARTIALS],
    vibrato_depth: [[f64; 2]; MAX_PARTIALS],
    vibrato_delay: f64,
    vibrato_ramp: f64,
    /// How freely a choir's singers go, and how uneven their periods are.
    loose: f64,
    jitter: f64,
    /// Where the last block left each singer ([`Synth::singer_at`]).
    sung: [[f64; 2]; MAX_PARTIALS],
    sung_to: u64,
    /// The voice's low pass (sum and difference) and the singers' bands.
    tilt: [f32; 2],
    singer_filters: [Svf; 2],
    /// The phase (cycles) each oscillator's scoop leaves behind, and its
    /// time constant (samples).
    scoop_cycles: [f64; MAX_PARTIALS],
    scoop_tau: f64,
    /// A subtractive voice's square an octave below: its slot and level.
    sub_slot: usize,
    sub_level: f32,
    /// A formant voice's singers' entries (samples after the onset).
    entry: [f64; MAX_PARTIALS],
    /// The first two formants of a wide voice's difference, and each
    /// part's share in the left-leaning group (the rest leans right).
    side_filters: [Svf; 2],
    glottal: [f32; 2],
    lean: [f32; MAX_PARTIALS],
    /// S6f: a noise voice's rumble colour and its bubbles.
    low_color: ColorFilter,
    bubble_rng: SplitMix64,
    bubbles: Bubbles,
    /// S6g: a wide noise voice's second rumble (colour, band), and a
    /// sawari string's sympathetic strings (their write place, delays,
    /// last samples).
    low_color_side: ColorFilter,
    low_filter_side: Svf,
    sympathetic_write: usize,
    sympathetic_delay: [(usize, f32); 2],
    sympathetic_last: [f32; 2],
    /// S6h: an FM piano's bell index (dying with the body's), and a
    /// breaking wave's hits (their smoothed sums left/right and their draws).
    bell_index: f32,
    crash: f32,
    crash_smooth: f32,
    crash_side: f32,
    crash_side_smooth: f32,
    crash_rng: SplitMix64,
    /// The note's release is a legato; it slid from the note before.
    linked: bool,
    slid: bool,
    /// A horn's fall at the end of a line (octaves).
    fall: f64,
    /// A tracking cutoff's factor, and the least first formant (Hz) of a
    /// leading voice at this pitch.
    cutoff_scale: f64,
    formant_floor: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Fade {
    gain: f32,
    step: f32,
    remaining: u32,
}

/// Values of one layer at a block's two ends.
#[derive(Clone, Copy, Debug, Default)]
struct LayerBlock {
    gain: [[f32; 2]; 2],
    bright: [f32; 2],
    shape: [f64; 2],
}

/// Values shared by every voice at a block's two ends: the key glide's
/// phase integral E (samples), its frequency ratio, and the chorus drifts.
#[derive(Clone, Copy, Debug, Default)]
struct Controls {
    glide: [f64; 2],
    ratio: [f64; 2],
    chorus: [[f64; 2]; MAX_PARTIALS],
}

/// The key glide over the loop: knots `(position, cents)` between which the
/// tonic moves straight in cents, and the phase integral at each knot.
#[derive(Clone, Debug, Default)]
struct Glide {
    knots: Vec<(u64, f64, f64)>,
}

impl Glide {
    fn new(onpu: &Onpu) -> Result<Self, SynthError> {
        let shifts = &onpu.tonic_shifts;
        let length = onpu.cycle.length_samples;
        if shifts.is_empty() {
            return Ok(Self::default());
        }
        // Each ramp ends before the next shift; the last back at 0 by L.
        let mut points: Vec<(u64, f64)> = vec![(0, 0.0)];
        let mut level = 0.0;
        for (index, shift) in shifts.iter().enumerate() {
            let next = shifts.get(index + 1).map_or(length, |next| next.at);
            let ramp_end = shift.at + u64::from(shift.ramp_samples);
            if ramp_end > next {
                return Err(invalid("tonic shifts"));
            }
            points.push((shift.at, level));
            level = f64::from(shift.cents_x100) / 100.0;
            points.push((ramp_end, level));
        }
        points.push((length, 0.0));
        let mut knots = Vec::with_capacity(points.len());
        let mut integral = 0.0;
        for (index, &(at, cents)) in points.iter().enumerate() {
            if index > 0 {
                let (from, from_cents) = points[index - 1];
                integral += segment_integral(from_cents, cents, (at - from) as f64);
            }
            knots.push((at, cents, integral));
        }
        Ok(Self { knots })
    }

    /// (E(p), ratio(p)): ∫₀ᵖ (2^(c/1200) − 1) and 2^(c(p)/1200).
    fn at(&self, position: u64) -> (f64, f64) {
        if self.knots.is_empty() {
            return (0.0, 1.0);
        }
        let index = self
            .knots
            .partition_point(|knot| knot.0 <= position)
            .clamp(1, self.knots.len() - 1);
        let (from, from_cents, integral) = self.knots[index - 1];
        let (to, to_cents, _) = self.knots[index];
        let span = (to - from) as f64;
        let into = (position.min(to) - from) as f64;
        let cents = if span > 0.0 {
            from_cents + (to_cents - from_cents) * into / span
        } else {
            to_cents
        };
        (
            integral + segment_integral(from_cents, cents, into),
            libm::exp2(cents / 1200.0),
        )
    }

    fn total(&self) -> f64 {
        self.knots.last().map_or(0.0, |knot| knot.2)
    }
}

/// ∫ (2^(c(t)/1200) − 1) dt over `samples`, c moving straight from `from`
/// to `to` cents.
fn segment_integral(from: f64, to: f64, samples: f64) -> f64 {
    if samples <= 0.0 {
        return 0.0;
    }
    let slope = (to - from) / 1200.0;
    if slope.abs() < 1e-12 {
        return (libm::exp2(from / 1200.0) - 1.0) * samples;
    }
    let ln2 = std::f64::consts::LN_2;
    libm::exp2(from / 1200.0) * (libm::exp2(slope) - 1.0) * samples / (slope * ln2) - samples
}

#[derive(Clone, Debug)]
struct Delay {
    line: TapeDelayLine,
    time: f64,
    wobble: f64,
    cycles: u64,
    /// The delay at the block's two ends.
    span: [f64; 2],
}

pub struct Synth {
    length: u64,
    voices_table: Vec<PreparedVoice>,
    layers: Vec<PreparedLayer>,
    layer_block: Vec<LayerBlock>,
    noise_filters: Vec<(ColorFilter, Svf)>,
    events: Vec<Scheduled>,
    cursor: usize,
    swell: Vec<(f64, f64)>,
    glide: Glide,
    controls: Controls,
    voices: Vec<Voice>,
    karplus: Vec<f32>,
    /// S6g: the sympathetic strings' lines (two a slot, only when a voice
    /// has them) and their pitches (Hz, 0 for none: the tonic's and the
    /// scale's fifth's in [`SYMPATHETIC_HZ`]).
    sympathetic: Vec<f32>,
    sympathetic_hz: [f64; 2],
    fdn: Fdn,
    reverb_send: f32,
    /// The leading choirs' hall and doubling, and what is sent to each (left
    /// and right), when a voice asks for them.
    choir: Option<Box<Choir>>,
    choir_bus: [Vec<[f32; 2]>; 2],
    delay: Option<Delay>,
    dc: [DcBlocker; 2],
    lowpass: SvfCoefficients,
    master_lowpass: [Svf; 2],
    presence: SvfCoefficients,
    presence_dip: [Svf; 2],
    loudness: Loudness,
    stats: SynthStats,
    /// The loop position of the next block, and its absolute frame.
    position: u64,
    absolute: u64,
    block: Vec<f32>,
    block_frames: usize,
    block_read: usize,
    dry: [Vec<f32>; 2],
    /// What each voice sends to the reverb (S6d: a share per voice).
    wet: [Vec<f32>; 2],
    delay_input: Vec<f32>,
    buffer: Vec<f32>,
    overtones: Vec<f32>,
    /// S6e: a wide voice's difference, and an additive voice's odd overtones.
    side: Vec<f32>,
    overtones_odd: Vec<f32>,
    /// S6e: a wide noise layer's second stream (its colour and band).
    noise_filters_side: Vec<(ColorFilter, Svf)>,
    /// S6f: a noise layer's rumble (its colour and low-pass) and bubbles.
    noise_low: Vec<(ColorFilter, Svf)>,
    bubbles: Vec<Bubbles>,
    /// The notes' swarms, one a slot (only when a voice has one).
    swarms: Vec<SwarmState>,
    /// S6g: a wide noise layer's second rumble.
    noise_low_side: Vec<(ColorFilter, Svf)>,
    fade: Fade,
    faded_out: bool,
    /// How much a seek renders before its target ([`seek_warm`]).
    warm: u64,
}

/// Is this Onpu a song: does a layer have [`SONG_RULE`]?
fn is_song(onpu: &Onpu) -> bool {
    onpu.layers
        .iter()
        .any(|layer| layer.origin.rule == SONG_RULE)
}

impl Synth {
    /// Read an Onpu. Refuses another schema, another engine version or another
    /// voices table (an old Web cache), and an Onpu outside its limits. A song
    /// ([`SONG_RULE`]) plays with [`song_voices`].
    pub fn new(onpu: &Onpu) -> Result<Self, SynthError> {
        if onpu.schema != ONPU_SCHEMA {
            return Err(SynthError {
                code: "schema",
                message: format!("{} is not {ONPU_SCHEMA}", onpu.schema),
            });
        }
        if onpu.engine_version != ONPU_ENGINE_VERSION {
            return Err(SynthError {
                code: "engine_version",
                message: format!(
                    "engine {} is not {ONPU_ENGINE_VERSION}",
                    onpu.engine_version
                ),
            });
        }
        if onpu.provenance.voices_asset_sha256 != VOICES_ASSET_SHA256 {
            return Err(SynthError {
                code: "voices_asset",
                message: "the Onpu was made with another voices table".into(),
            });
        }
        let table = if is_song(onpu) {
            song_voices()
        } else {
            voices_asset()
        };
        Self::with_voices(onpu, table)
    }

    /// Read an Onpu against a given voices table (no version check): the
    /// worst-case measurements use a table of their own.
    pub fn with_voices(onpu: &Onpu, table: &VoicesAsset) -> Result<Self, SynthError> {
        let cycle = &onpu.cycle;
        let length = cycle.length_samples;
        if cycle.sample_rate != SAMPLE_RATE
            || length == 0
            || length > u64::from(SAMPLE_RATE) * 600
            || length
                != u64::from(cycle.beat_samples)
                    * u64::from(cycle.beats_per_bar)
                    * u64::from(cycle.bars)
        {
            return Err(invalid("cycle"));
        }
        let tuning = &onpu.tuning;
        let degrees = &tuning.degrees_cents_x100;
        if degrees.first() != Some(&0)
            || degrees.windows(2).any(|pair| pair[0] >= pair[1])
            || degrees.last().is_some_and(|last| *last >= 120_000)
            || !(1000..=20_000_000).contains(&tuning.tonic_millihz)
        {
            return Err(invalid("tuning"));
        }
        if onpu.layers.len() > MAX_LAYERS
            || onpu
                .layers
                .iter()
                .map(|layer| layer.events.len())
                .sum::<usize>()
                > MAX_EVENTS
        {
            return Err(invalid("too many layers or events"));
        }
        let shifts = &onpu.tonic_shifts;
        if shifts.windows(2).any(|pair| pair[0].at >= pair[1].at)
            || shifts.iter().any(|shift| shift.at >= length)
            || shifts.last().is_some_and(|last| last.cents_x100 != 0)
        {
            return Err(invalid("tonic shifts"));
        }
        let glide = Glide::new(onpu)?;
        let swell = prepare_swell(onpu)?;
        let swell_max = swell.iter().map(|point| point.1).fold(0.0, f64::max);
        let tonic_hz = f64::from(tuning.tonic_millihz) / 1000.0;
        let steps = degrees.len() as i64;
        let degree_cents = |degree: i64| -> i64 {
            i64::from(degrees[degree.rem_euclid(steps) as usize])
                + 120_000 * degree.div_euclid(steps)
        };

        let mut voices_table = Vec::new();
        let mut layers = Vec::with_capacity(onpu.layers.len());
        for layer in &onpu.layers {
            let voice = match voices_table
                .iter()
                .position(|voice: &PreparedVoice| voice.id == layer.voice_id)
            {
                Some(index) => index,
                None => {
                    let patch = table
                        .voices
                        .iter()
                        .find(|patch| patch.id == layer.voice_id)
                        .ok_or_else(|| invalid(format!("no voice {}", layer.voice_id)))?;
                    voices_table.push(PreparedVoice::from_patch(patch).map_err(invalid)?);
                    voices_table.len() - 1
                }
            };
            layers.push(prepare_layer(
                layer,
                voice,
                &voices_table[voice],
                length,
                tonic_hz,
                &degree_cents,
            )?);
        }

        // Every note, in loop order, at its pitch without the key glide
        // (every sounding note follows the glide).
        let mut events = Vec::new();
        for (layer_index, layer) in onpu.layers.iter().enumerate() {
            let voice = &voices_table[layers[layer_index].voice];
            for event in &layer.events {
                if event.at >= length || event.dur == 0 || event.velocity_milli > 1000 {
                    return Err(invalid(format!("event of layer {}", layer.id)));
                }
                let cents_x100 =
                    degree_cents(i64::from(event.degree)) + i64::from(event.detune_cents_x100);
                events.push(Scheduled {
                    at: event.at,
                    dur: event.dur,
                    layer: layer_index as u16,
                    frequency: note_frequency(tonic_hz, cents_x100, voice),
                    velocity: f32::from(event.velocity_milli) / 1000.0,
                    tied_from: None,
                    grain: false,
                    glide_cents: 0.0,
                    linked: false,
                });
            }
            if let Some(Procedural::Grain {
                grains_per_beat_milli,
                grain_samples,
                degree_low,
                degree_high,
                salt,
            }) = &layer.procedural
            {
                if !(GRAIN_SAMPLES.0..=GRAIN_SAMPLES.1).contains(grain_samples)
                    || degree_low > degree_high
                {
                    return Err(invalid(format!("grains of layer {}", layer.id)));
                }
                let count = ((u128::from(length) * u128::from(*grains_per_beat_milli))
                    / (u128::from(cycle.beat_samples) * 1000))
                    .min(u128::from(MAX_GRAINS)) as u64;
                let span = i64::from(*degree_high) - i64::from(*degree_low) + 1;
                // S6d: each grain falls anywhere in the loop on its own (in
                // clusters and gaps, not one to each equal share), lasts half
                // to twice the grain length, and is mostly soft (the author
                // heard 4651dec8's even cloud as an accordion).
                for grain in 0..count {
                    let mut draw =
                        SplitMix64::from_parts(&[u64::from(layer.id), u64::from(*salt), grain]);
                    let place = f64::from(draw.next_unit_f32());
                    let at = ((place * length as f64) as u64).min(length - 1);
                    let degree = i64::from(*degree_low) + (draw.next_u64() % span as u64) as i64;
                    let stretch = libm::exp2(2.0 * f64::from(draw.next_unit_f32()) - 1.0);
                    let soft = draw.next_unit_f32();
                    events.push(Scheduled {
                        at,
                        dur: (f64::from(grain_samples / 2) * stretch) as u64 + 1,
                        layer: layer_index as u16,
                        frequency: note_frequency(tonic_hz, degree_cents(degree), voice),
                        velocity: 0.15 + 0.6 * soft * soft,
                        tied_from: None,
                        grain: true,
                        glide_cents: 0.0,
                        linked: false,
                    });
                }
            }
        }
        for event in &events {
            let maximum = &mut layers[usize::from(event.layer)].max_velocity;
            *maximum = maximum.max(event.velocity);
        }
        events.sort_by_key(|event| (event.at, event.layer));
        tie_notes(&mut events, &layers, length);
        slide_notes(&mut events, &layers, &voices_table, length);
        link_notes(
            &mut events,
            &layers,
            &voices_table,
            length,
            cycle.beat_samples,
        );

        // The loudness bound and the loudness estimate (`loudness.rs`), in
        // one pass over the notes: each note's decay steps are found once
        // (S6a's parent's ruling 4: twice cost 7.5 ms on 11276002), and
        // once for every note of the same voice, pitch and attack.
        let tied_into: Vec<bool> = {
            let mut tied = vec![false; events.len()];
            for event in &events {
                if let Some(from) = event.tied_from {
                    tied[from as usize] = true;
                }
            }
            tied
        };
        let mut spans = Vec::with_capacity(events.len());
        // The same spans at the voices' usual peaks, for the estimated peak.
        let mut usual = Vec::with_capacity(events.len());
        let mut everywhere = [0.0_f64; 2];
        let mut everywhere_squared = [0.0_f64; 2];
        // The energy of each channel over the loop, apart for the layers
        // that feed the tape delay; the procedural layers first.
        let mut energy = [[0.0_f64; 2]; 2];
        for layer in &layers {
            let Some(level) = procedural_level(layer) else {
                continue;
            };
            let pan = pan_bound(layer);
            // A noise layer counts at its usual peak in the estimated peak.
            let usual = layer.noise.map_or(level, |noise| noise.4);
            for channel in 0..2 {
                let bound = layer.gain * swell_max * level * pan[channel];
                everywhere[channel] += bound;
                let usual = layer.gain * swell_max * usual * pan[channel];
                everywhere_squared[channel] += usual * usual;
            }
            let (enter, span) = if layer.window_length == 0 {
                (0, length)
            } else {
                (layer.window_enter, layer.window_length)
            };
            // The mean square of the swell over the window, from 64 points.
            let swell_square = (0..64_u64)
                .map(|point| {
                    let position = (enter + span * point / 64) % length;
                    let gain = swell_at(&swell, position, length)
                        * (1.0 - layer.duck * activity(&layers, position, length));
                    gain * gain
                })
                .sum::<f64>()
                / 64.0;
            let power = layer.gain * layer.gain * level * level * swell_square;
            if voices_table[layer.voice].apart {
                continue;
            }
            let measured = voices_table[layer.voice].level * span as f64;
            for channel in 0..2 {
                energy[usize::from(layer.delayed)][channel] +=
                    power * pan[channel] * pan[channel] * measured;
            }
        }
        // In a point field, overlapping FM keys and additive tones can
        // add in phase. Keep only the sounding tails of that key.
        let mut unison_ends = std::collections::BTreeMap::new();
        let mut known_steps: std::collections::BTreeMap<(usize, u64, bool), Vec<(u64, f64)>> =
            std::collections::BTreeMap::new();
        for (index, event) in events.iter().enumerate() {
            let layer = &layers[event.layer as usize];
            if !in_window(layer, event.at, length) {
                continue;
            }
            let voice = &voices_table[layer.voice];
            let steps = known_steps
                .entry((layer.voice, event.frequency.to_bits(), layer.reverse))
                .or_insert_with(|| voice.decay_steps(event.frequency, layer.reverse));
            let grain = event.grain.then(|| grain_envelope(voice, event.dur));
            let release = event_release(event, layer, voice);
            let tail = if tied_into[index] {
                u64::from(STEAL_FADE_SAMPLES)
            } else {
                release + u64::from(STEAL_FADE_SAMPLES)
            };
            let scale = layer.gain * f64::from(event.velocity) * voice.peak() * swell_max;
            let usual_scale =
                layer.gain * f64::from(event.velocity) * voice.typical_peak() * swell_max;
            let pan = pan_bound(layer);
            let life = event.dur + tail;
            // Notes resumed together at the window head (e.g. a field of
            // points) attack under the fade. Bound each decay step by the
            // fade at its end for the estimate only, never the dry bound.
            let fade_peak = |end: u64| {
                if event.at == layer.window_enter
                    && layer.window_fade > 0
                    && onpu.layers[event.layer as usize].origin.rule == "motif.points"
                {
                    end.min(layer.window_fade) as f64 / layer.window_fade as f64
                } else {
                    1.0
                }
            };
            for (step, &(from, factor)) in steps.iter().enumerate() {
                if from >= life {
                    break;
                }
                let until = steps.get(step + 1).map_or(life, |next| next.0.min(life));
                let bound = scale * voice.bound_factor(factor);
                spans.push(NoteSpan {
                    start: event.at + from,
                    length: until - from,
                    bound: [bound * pan[0], bound * pan[1]],
                });
                let usual_bound = usual_scale * factor * fade_peak(until);
                usual.push(NoteSpan {
                    start: event.at + from,
                    length: until - from,
                    bound: [
                        usual_bound * usual_bound * pan[0] * pan[0],
                        usual_bound * usual_bound * pan[1] * pan[1],
                    ],
                });
            }
            if let Some((burst, samples)) = voice.pick_burst() {
                let usual_bound = layer.gain
                    * f64::from(event.velocity)
                    * burst
                    * swell_max
                    * fade_peak(samples.min(life));
                usual.push(NoteSpan {
                    start: event.at,
                    length: samples.min(life),
                    bound: [
                        usual_bound * usual_bound * pan[0] * pan[0],
                        usual_bound * usual_bound * pan[1] * pan[1],
                    ],
                });
            }
            if voice.apart {
                continue;
            }
            let duration = event.dur as f64;
            let shape = if layer.reverse {
                // t² over the note (∫ t⁴ = 1/5), then the stop.
                duration / 5.0 + f64::from(REVERSE_RELEASE_SAMPLES) / 3.0
            } else {
                let attack = if let Some(grain) = grain {
                    f64::from(grain.attack)
                } else if event.tied_from.is_some() {
                    0.0
                } else {
                    f64::from(voice.envelope.attack)
                };
                let release = if let Some(grain) = grain {
                    f64::from(grain.release)
                } else if tied_into[index] {
                    0.0
                } else {
                    f64::from(note_release(voice, event.linked))
                };
                let curve = EnvelopeCurve::for_note(voice, layer.reverse, event.grain);
                note_energy(steps, duration, attack, release, curve)
            };
            let mut swell_gain = swell_at(&swell, event.at, length);
            if layer.duck > 0.0 {
                swell_gain *= 1.0 - layer.duck * activity(&layers, event.at, length);
            }
            let scale = layer.gain * f64::from(event.velocity) * voice.peak() * swell_gain;
            // The independent-note estimate omits the two cross terms
            // for each unison pair. Weight them by the shared duration.
            let unison_power = if matches!(
                voice.engine,
                Engine::Fm { piano: Some(_), .. } | Engine::Additive { .. }
            ) && onpu.layers[event.layer as usize].origin.rule
                == "motif.points"
            {
                let ends: &mut Vec<u64> = unison_ends
                    .entry((event.layer, event.frequency.to_bits()))
                    .or_default();
                ends.retain(|&end| end > event.at);
                if ends.len() == VOICE_SLOTS {
                    ends.remove(0);
                }
                let overlap = ends
                    .iter()
                    .map(|&end| (end - event.at).min(event.dur))
                    .sum::<u64>();
                ends.push(event.at + event.dur);
                1.0 + 2.0 * overlap as f64 / duration.max(1.0)
            } else {
                1.0
            };
            // Sustains and overlapping unisons with boosted room send carry energy
            // beyond the ordinary voice calibration (notably soft keys).
            let return_power = if (onpu.layers[event.layer as usize].origin.rule == "motif.sustain"
                || unison_power > 1.0)
                && layer.send > 1.0
            {
                let room = f64::from(onpu.space.reverb_send_milli.min(1000)) / 1000.0;
                let send = f64::from(layer.send);
                1.0 + room * room * (send * send - 1.0)
            } else {
                1.0
            };
            for channel in 0..2 {
                let amplitude = scale * pan[channel];
                energy[usize::from(layer.delayed)][channel] +=
                    amplitude * amplitude * shape * voice.level * return_power * unison_power;
            }
        }
        let mut dry_bound = peak_bound(length, &spans, everywhere, VOICE_SLOTS);
        let mut estimated_peak = peak_bound(length, &usual, everywhere_squared, VOICE_SLOTS).sqrt();

        let space = &onpu.space;
        let mut echo_power = 0.0_f64;
        let delay = match &space.delay {
            Some(tape) => {
                if !(2..=DELAY_MAX_SAMPLES).contains(&tape.time_samples)
                    || tape.feedback_milli > DELAY_FEEDBACK_MAX_MILLI
                    || tape.wobble_cycles_per_loop == 0
                    || tape.lowpass_milli > 1000
                {
                    return Err(invalid("tape delay"));
                }
                let feedback = f32::from(tape.feedback_milli) / 1000.0;
                let time = f64::from(tape.time_samples);
                let cycles = u64::from(tape.wobble_cycles_per_loop);
                let omega = TAU * cycles as f64 / length as f64;
                let wobble = ((libm::exp2(f64::from(tape.wobble_cents_x100) / 120_000.0) - 1.0)
                    / omega)
                    .min(0.5 * (time - 2.0).max(0.0));
                // Ping-pong: each line's echoes are at most 1/(1 − fb²) of the input.
                let echoes = f64::from(DELAY_RETURN) * f64::from(DELAY_SEND)
                    / (1.0 - f64::from(feedback) * f64::from(feedback));
                dry_bound *= 1.0 + echoes;
                estimated_peak *= (1.0 + echoes).sqrt();
                echo_power = f64::from(DELAY_RETURN)
                    * f64::from(DELAY_RETURN)
                    * f64::from(DELAY_SEND)
                    * f64::from(DELAY_SEND)
                    / (1.0 - f64::from(feedback) * f64::from(feedback));
                Some(Delay {
                    line: TapeDelayLine::new(
                        (time + wobble) as usize + 4,
                        feedback,
                        f32::from(tape.lowpass_milli) / 1000.0,
                    ),
                    time,
                    wobble,
                    cycles,
                    span: [time; 2],
                })
            }
            None => None,
        };
        let mean_power = (0..2)
            .map(|channel| energy[0][channel] + energy[1][channel] * (1.0 + echo_power))
            .sum::<f64>()
            / (2.0 * length as f64);
        let estimated_rms = mean_power.sqrt();
        if !dry_bound.is_finite() || !estimated_rms.is_finite() || !estimated_peak.is_finite() {
            return Err(invalid("loudness bound"));
        }
        let gain = if estimated_rms == 0.0 && voices_table.iter().any(|voice| voice.apart) {
            APART_GAIN.min(PEAK_CEILING / estimated_peak.max(1e-9))
        } else {
            master_gain(estimated_rms, estimated_peak)
        };
        let share = if is_song(onpu) { SONG_SHARE } else { 1.0 };
        let loudness = Loudness {
            dry_bound,
            estimated_rms,
            estimated_peak,
            master_gain: (gain * share) as f32,
        };

        let choir_used = layers.iter().zip(&onpu.layers).any(|(layer, of)| {
            !of.events.is_empty() && choir_sends(&voices_table[layer.voice].engine) != [0.0; 2]
        });
        let sympathetic_used = voices_table.iter().any(|voice| {
            matches!(voice.engine, Engine::Karplus { sympathetic, .. } if sympathetic > 0.0)
        });
        Ok(Self {
            length,
            noise_filters: vec![(ColorFilter::default(), Svf::default()); layers.len()],
            noise_filters_side: vec![(ColorFilter::default(), Svf::default()); layers.len()],
            noise_low: vec![(ColorFilter::default(), Svf::default()); layers.len()],
            bubbles: vec![Bubbles::default(); layers.len()],
            swarms: if voices_table
                .iter()
                .any(|voice| matches!(&voice.engine, Engine::Noise { swarm: Some(_), .. }))
            {
                vec![SwarmState::default(); VOICE_SLOTS]
            } else {
                Vec::new()
            },
            noise_low_side: vec![(ColorFilter::default(), Svf::default()); layers.len()],
            layer_block: vec![LayerBlock::default(); layers.len()],
            voices_table,
            layers,
            events,
            cursor: 0,
            swell,
            glide,
            controls: Controls::default(),
            voices: vec![Voice::default(); VOICE_SLOTS],
            karplus: vec![0.0; VOICE_SLOTS * KARPLUS_LINE],
            sympathetic: if sympathetic_used {
                vec![0.0; VOICE_SLOTS * 2 * SYMPATHETIC_LINE]
            } else {
                Vec::new()
            },
            sympathetic_hz: sympathetic_pitches(tonic_hz, degrees),
            fdn: Fdn::new(
                reverb_time_s(space.absorb_milli),
                space.reverb_lowpass_milli,
            ),
            reverb_send: f32::from(space.reverb_send_milli.min(1000)) / 1000.0,
            choir: choir_used.then(|| Box::new(Choir::new(length))),
            choir_bus: std::array::from_fn(|_| vec![[0.0; 2]; if choir_used { BLOCK } else { 0 }]),
            delay,
            dc: [DcBlocker::default(); 2],
            lowpass: SvfCoefficients::new(MASTER_LOWPASS_HZ, MASTER_LOWPASS_Q),
            master_lowpass: [Svf::default(); 2],
            presence: SvfCoefficients::new(PRESENCE_DIP_HZ, PRESENCE_DIP_Q),
            presence_dip: [Svf::default(); 2],
            loudness,
            stats: SynthStats::default(),
            position: 0,
            absolute: 0,
            block: vec![0.0; 2 * BLOCK],
            block_frames: 0,
            block_read: 0,
            dry: [vec![0.0; BLOCK], vec![0.0; BLOCK]],
            wet: [vec![0.0; BLOCK], vec![0.0; BLOCK]],
            delay_input: vec![0.0; BLOCK],
            buffer: vec![0.0; BLOCK],
            overtones: vec![0.0; BLOCK],
            side: vec![0.0; BLOCK],
            overtones_odd: vec![0.0; BLOCK],
            fade: Fade {
                gain: 1.0,
                step: 0.0,
                remaining: 0,
            },
            faded_out: false,
            warm: seek_warm(space, choir_used),
        })
    }

    #[must_use]
    pub fn loudness(&self) -> Loudness {
        self.loudness
    }

    #[must_use]
    pub fn stats(&self) -> SynthStats {
        self.stats
    }

    /// How many notes sound now, their releases included.
    #[must_use]
    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|voice| voice.active).count()
    }

    /// The loop length L, samples.
    #[must_use]
    pub fn cycle_length(&self) -> u64 {
        self.length
    }

    /// The loop position of the next frame `render` writes (0..L).
    #[must_use]
    pub fn cycle_position(&self) -> u64 {
        self.absolute_frames() % self.length
    }

    /// Frames written since the start.
    #[must_use]
    pub fn absolute_frames(&self) -> u64 {
        self.absolute - self.block_frames as u64 + self.block_read as u64
    }

    /// The ids of the voices of the table this Onpu plays.
    #[must_use]
    pub fn voices(&self) -> Vec<&str> {
        self.voices_table
            .iter()
            .map(|voice| voice.id.as_str())
            .collect()
    }

    /// Ramp the output from silence to full over `frames`.
    pub fn fade_in(&mut self, frames: u32) {
        self.faded_out = false;
        self.fade.gain = 0.0;
        self.set_fade(1.0, frames);
    }

    /// Ramp the output down to silence over `frames`; silence after that.
    pub fn fade_out(&mut self, frames: u32) {
        self.set_fade(0.0, frames);
        self.faded_out = true;
    }

    fn set_fade(&mut self, target: f32, frames: u32) {
        if frames == 0 {
            self.fade = Fade {
                gain: target,
                step: 0.0,
                remaining: 0,
            };
        } else {
            self.fade.step = (target - self.fade.gain) / frames as f32;
            self.fade.remaining = frames;
        }
    }

    /// The fade-out has finished: everything written from now on is silence.
    #[must_use]
    pub fn is_silent_after_fade(&self) -> bool {
        self.faded_out && self.fade.remaining == 0
    }

    /// Write interleaved stereo (L, R, L, R…) for `out.len() / 2` frames.
    /// Call it as often as needed; the samples do not depend on the lengths.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut written = 0;
        let frames = out.len() / 2;
        while written < frames {
            if self.block_read == self.block_frames {
                self.next_block();
            }
            let count = (self.block_frames - self.block_read).min(frames - written);
            for frame in 0..count {
                let gain = self.fade.gain;
                if self.fade.remaining > 0 {
                    self.fade.remaining -= 1;
                    self.fade.gain = if self.fade.remaining == 0 {
                        if self.faded_out { 0.0 } else { 1.0 }
                    } else {
                        self.fade.gain + self.fade.step
                    };
                }
                let source = 2 * (self.block_read + frame);
                let target = 2 * (written + frame);
                out[target] = self.block[source] * gain;
                out[target + 1] = self.block[source + 1] * gain;
            }
            self.block_read += count;
            written += count;
        }
    }

    /// Go forward to where the loop next comes to `target` (0..L), as if
    /// `render` had been called up to there, without rendering all of the way
    /// ([`SEEK_WARM_SAMPLES`]). A fade goes on from where it is; the statistics
    /// leave out what was passed over.
    pub fn seek(&mut self, target: u64) {
        let here = self.absolute_frames();
        let ahead = (target % self.length + self.length - self.cycle_position()) % self.length;
        let goal = here + ahead;
        if let Some(from) = self.warm_start(here, goal) {
            self.restart(from);
        }
        loop {
            let left = goal - self.absolute_frames();
            let ready = self.block_frames - self.block_read;
            if left <= ready as u64 {
                self.block_read += left as usize;
                return;
            }
            self.block_read = self.block_frames;
            self.next_block();
        }
    }

    /// The absolute frame to start from, in silence, for the samples from
    /// `goal` on: `self.warm` before it, or the first start of the notes that
    /// still sound there. None when that is not after `here`.
    fn warm_start(&self, here: u64, goal: u64) -> Option<u64> {
        let since = goal.saturating_sub(self.warm);
        let mut from = since;
        for event in self.events.iter().take_while(|event| event.at < goal) {
            let layer = &self.layers[event.layer as usize];
            if !in_window(layer, event.at, self.length) {
                continue;
            }
            let release = event_release(event, layer, &self.voices_table[layer.voice]);
            let life = event.dur + release + u64::from(STEAL_FADE_SAMPLES);
            // Its last start before the goal, and the earlier turns' while
            // they still sound.
            let mut at = goal - 1 - (goal - 1 - event.at) % self.length;
            if at + life <= since {
                continue;
            }
            while at >= self.length && at - self.length + life > since {
                at -= self.length;
            }
            // A tied note sounds on from the first note of its chain.
            let mut first = event;
            while at > here
                && let Some(previous) = first.tied_from
                && at >= self.events[previous as usize].dur
            {
                first = &self.events[previous as usize];
                at -= first.dur;
            }
            from = from.min(at);
        }
        // On the grid of blocks, which starts anew with each turn.
        from -= from % self.length % BLOCK as u64;
        (from > here).then_some(from)
    }

    /// Silence everything and stand at absolute frame `frame`, the start of
    /// a block. A note's start fills the lines of its own slot.
    fn restart(&mut self, frame: u64) {
        let position = frame % self.length;
        self.voices.fill(Voice::default());
        for filters in [
            &mut self.noise_filters,
            &mut self.noise_filters_side,
            &mut self.noise_low,
            &mut self.noise_low_side,
        ] {
            filters.fill(Default::default());
        }
        self.bubbles.fill(Bubbles::default());
        self.fdn.clear();
        if let Some(choir) = &mut self.choir {
            choir.restart(frame, position as f64 / self.length as f64);
        }
        if let Some(delay) = &mut self.delay {
            delay.line.clear();
        }
        self.dc = Default::default();
        self.master_lowpass = Default::default();
        self.presence_dip = Default::default();
        self.cursor = self.events.partition_point(|event| event.at < position);
        self.position = position;
        self.absolute = frame;
        self.block_frames = 0;
        self.block_read = 0;
    }

    fn next_block(&mut self) {
        let start = self.position;
        let to_grid = BLOCK as u64 - start % BLOCK as u64;
        let frames = to_grid.min(self.length - start) as usize;
        let end = start + frames as u64;
        let block_absolute = self.absolute;

        self.prepare_controls(start, end);
        self.prepare_layers(start, end);
        self.start_notes(start, end, block_absolute);

        self.dry[0][..frames].fill(0.0);
        self.dry[1][..frames].fill(0.0);
        self.wet[0][..frames].fill(0.0);
        self.wet[1][..frames].fill(0.0);
        self.delay_input[..frames].fill(0.0);
        if self.choir.is_some() {
            for bus in &mut self.choir_bus {
                bus[..frames].fill([0.0; 2]);
            }
        }
        for slot in 0..VOICE_SLOTS {
            if self.voices[slot].active {
                self.render_voice(slot, start, frames, block_absolute);
            }
        }
        self.render_noise_layers(start, frames);
        self.render_shepard_layers(start, frames);

        // Output stages.
        let master = self.loudness.master_gain;
        let mut peak_dry = self.stats.peak_dry;
        let mut peak_output = self.stats.peak_output;
        let inverse = 1.0 / frames as f32;
        let delay_span = self.delay.as_ref().map_or([0.0; 2], |delay| {
            [delay.span[0] as f32, delay.span[1] as f32]
        });
        for frame in 0..frames {
            let mut dry_left = self.dry[0][frame];
            let mut dry_right = self.dry[1][frame];
            let mut send_left = self.wet[0][frame];
            let mut send_right = self.wet[1][frame];
            if let Some(delay) = &mut self.delay {
                let time = delay_span[0] + (delay_span[1] - delay_span[0]) * frame as f32 * inverse;
                let (left, right) = delay.line.tick(self.delay_input[frame] * DELAY_SEND, time);
                dry_left += left * DELAY_RETURN;
                dry_right += right * DELAY_RETURN;
                send_left += left * DELAY_RETURN;
                send_right += right * DELAY_RETURN;
            }
            peak_dry = peak_dry.max(dry_left.abs()).max(dry_right.abs());
            let (wet_left, wet_right) = self
                .fdn
                .tick(send_left * self.reverb_send, send_right * self.reverb_send);
            let (mut wet_left, mut wet_right) = (wet_left, wet_right);
            if let Some(choir) = &mut self.choir {
                let place = start + frame as u64;
                let [left, right] = choir.tick(
                    self.choir_bus[0][frame],
                    self.choir_bus[1][frame],
                    place as f64 / self.length as f64,
                );
                wet_left += left;
                wet_right += right;
            }
            for (channel, (dry, wet)) in [(dry_left, wet_left), (dry_right, wet_right)]
                .into_iter()
                .enumerate()
            {
                let blocked = self.dc[channel].tick((dry + wet) * master);
                let dipped = blocked
                    - PRESENCE_DIP_CUT * self.presence_dip[channel].band(&self.presence, blocked);
                let rounded = self.master_lowpass[channel].low(&self.lowpass, dipped);
                let (sample, limited) = soft_limit(rounded);
                if limited {
                    self.stats.limited_samples += 1;
                }
                peak_output = peak_output.max(sample.abs());
                self.block[2 * frame + channel] = sample;
            }
        }
        self.stats.peak_dry = peak_dry;
        self.stats.peak_output = peak_output;

        self.block_frames = frames;
        self.block_read = 0;
        self.absolute += frames as u64;
        self.position = if end == self.length { 0 } else { end };
    }

    fn prepare_controls(&mut self, start: u64, end: u64) {
        let length = self.length;
        let mut controls = Controls::default();
        for (side, position) in [start, end].into_iter().enumerate() {
            let (glide, ratio) = self.glide.at(position);
            controls.glide[side] = glide;
            controls.ratio[side] = ratio;
            for (index, drift) in controls.chorus.iter_mut().enumerate() {
                drift[side] = libm::sin(
                    TAU * (cycle_fraction(CHORUS_CYCLES[index], position, length)
                        + CHORUS_PHASES[index]),
                );
            }
        }
        self.controls = controls;
        if let Some(delay) = &mut self.delay {
            for (side, position) in [start, end].into_iter().enumerate() {
                delay.span[side] = delay.time
                    + delay.wobble
                        * libm::sin(TAU * cycle_fraction(delay.cycles, position, length));
            }
        }
    }

    fn prepare_layers(&mut self, start: u64, end: u64) {
        let length = self.length;
        let swell = [
            swell_at(&self.swell, start, length),
            swell_at(&self.swell, end, length),
        ];
        for (index, layer) in self.layers.iter().enumerate() {
            let mut values = LayerBlock::default();
            for (side, position) in [start, end].into_iter().enumerate() {
                let window = window_gain(layer, position, length);
                let mut gain = layer.gain * window * swell[side];
                if layer.duck > 0.0 {
                    gain *= 1.0 - layer.duck * activity(&self.layers, position, length);
                }
                let mut pan = layer.pan;
                let mut bright = 1.0;
                if let Some(motion) = layer.motion {
                    let shape = shape_at(&motion, position, length);
                    values.shape[side] = shape;
                    match motion.target {
                        MotionTarget::Gain => {
                            gain *= (1.0 + motion.depth * shape) / (1.0 + motion.depth);
                        }
                        MotionTarget::Pan => pan = (pan + motion.depth * shape).clamp(-1.0, 1.0),
                        MotionTarget::Brightness => bright = 1.0 + motion.depth * shape,
                        MotionTarget::Pitch => {}
                    }
                }
                let [left, right] = equal_power(pan);
                values.gain[side] = [(gain * left) as f32, (gain * right) as f32];
                values.bright[side] = bright.max(0.0) as f32;
            }
            self.layer_block[index] = values;
        }
    }

    fn start_notes(&mut self, start: u64, end: u64, block_absolute: u64) {
        if start == 0 {
            self.cursor = 0;
        }
        while self.cursor < self.events.len() && self.events[self.cursor].at < end {
            let index = self.cursor;
            self.cursor += 1;
            let event = self.events[index];
            let layer = &self.layers[event.layer as usize];
            if !in_window(layer, event.at, self.length) {
                continue;
            }
            let note_start = block_absolute + (event.at - start);
            // A tie continues the voice of the note it follows.
            if let Some(from) = event.tied_from
                && let Some(voice) = self.voices.iter_mut().find(|voice| {
                    voice.active
                        && !voice.stolen
                        && voice.event == from
                        && voice.end == note_start
                        && !matches!(voice.envelope.stage, Stage::Release | Stage::Done)
                })
            {
                voice.event = index as u32;
                voice.end = note_start + event.dur;
                let prepared = &self.voices_table[voice.voice as usize];
                if prepared.legato.is_some() && !voice.sustained {
                    voice.linked = event.linked;
                    voice
                        .envelope
                        .set_release(note_release(prepared, event.linked));
                }
                continue;
            }
            let slot = self.free_slot(note_start);
            self.start_voice(slot, index as u32, note_start, (event.at - start) as usize);
        }
    }

    fn free_slot(&mut self, now: u64) -> usize {
        let sounding = self
            .voices
            .iter()
            .filter(|voice| voice.active && !voice.stolen)
            .count();
        if sounding >= MAX_VOICES {
            // Steal the quietest sounding voice (the oldest of equals), so a
            // held ground is not cut for a decayed pluck.
            let levels: [f32; VOICE_SLOTS] =
                std::array::from_fn(|slot| self.level_estimate(slot, now));
            if let Some(quietest) = (0..VOICE_SLOTS)
                .filter(|&slot| self.voices[slot].active && !self.voices[slot].stolen)
                .min_by(|&a, &b| {
                    levels[a]
                        .total_cmp(&levels[b])
                        .then(self.voices[a].start.cmp(&self.voices[b].start))
                        .then(a.cmp(&b))
                })
            {
                self.voices[quietest].stolen = true;
                self.stats.steals += 1;
            }
        }
        if let Some(free) = (0..VOICE_SLOTS).find(|&slot| !self.voices[slot].active) {
            return free;
        }
        // Every slot is busy: the quietest fading voice gives way at once.
        (0..VOICE_SLOTS)
            .filter(|&slot| self.voices[slot].stolen)
            .min_by(|&a, &b| {
                self.voices[a]
                    .steal_gain
                    .total_cmp(&self.voices[b].steal_gain)
                    .then(a.cmp(&b))
            })
            .unwrap_or(0)
    }

    /// A voice's level now: envelope × velocity, and for a plucked string the
    /// loop gain over the passes since its start (its own decay); for a
    /// struck mode its slowest mode's decay.
    fn level_estimate(&self, slot: usize, now: u64) -> f32 {
        let voice = &self.voices[slot];
        let mut level = voice.envelope.output() * voice.velocity;
        match self.voices_table[voice.voice as usize].engine {
            Engine::Karplus { damping, .. } if !voice.sustained => {
                let passes = now.saturating_sub(voice.start) as f32 / (voice.delay_int + 2) as f32;
                level *= libm::powf(damping, passes);
            }
            Engine::Fm { piano: Some(_), .. } => {
                let slowest = voice.partial_decay[0].max(voice.partial_decay[1]);
                level *= libm::powf(slowest, now.saturating_sub(voice.start) as f32);
            }
            Engine::Modal { .. } => {
                let slowest = voice.partial_decay[..voice.count]
                    .iter()
                    .fold(0.0_f32, |slowest, decay| slowest.max(*decay));
                level *= libm::powf(slowest, now.saturating_sub(voice.start) as f32);
            }
            _ => {}
        }
        level
    }

    fn start_voice(&mut self, slot: usize, index: u32, note_start: u64, offset: usize) {
        let event = self.events[index as usize];
        let layer = &self.layers[event.layer as usize];
        let prepared = &self.voices_table[layer.voice];
        let mut envelope = if event.grain {
            Envelope::start(&grain_envelope(prepared, event.dur))
        } else if layer.reverse {
            Envelope::reversed(
                u32::try_from(event.dur).unwrap_or(u32::MAX),
                REVERSE_RELEASE_SAMPLES,
            )
        } else {
            Envelope::start(&prepared.envelope)
        };
        envelope.set_curves(EnvelopeCurve::for_note(
            prepared,
            layer.reverse,
            event.grain,
        ));
        if event.linked {
            envelope.set_release(note_release(prepared, true));
        }
        let mut voice = Voice {
            linked: event.linked,
            slid: event.glide_cents != 0.0,
            cutoff_scale: 1.0,
            active: true,
            event: index,
            layer: event.layer,
            voice: layer.voice as u16,
            start: note_start,
            end: note_start + event.dur,
            offset,
            velocity: event.velocity,
            touch: if layer.max_velocity > 0.0 {
                event.velocity / layer.max_velocity
            } else {
                1.0
            },
            envelope,
            steal_gain: 1.0,
            sustained: layer.reverse && !event.grain,
            frequency: event.frequency,
            ..Voice::default()
        };
        let frequency = event.frequency;
        let length = self.length;
        let glide_total = self.glide.total();
        let motion = layer.motion;
        let pitch_depth = match motion {
            Some(motion) if motion.target == MotionTarget::Pitch => {
                pitch_cycles(motion, frequency, length)
            }
            _ => 0.0,
        };
        let noise_seed = SplitMix64::from_parts(&[u64::from(layer.id), u64::from(index), event.at]);
        // One oscillator at `hz`: its whole cycles per loop and its phase
        // modulations. False above the ceiling or below one cycle a loop.
        let oscillator = |voice: &mut Voice, slot_index: usize, hz: f64, chorus_cents: f64| {
            let cycles = libm::round(hz * length as f64 / SAMPLE_RATE_HZ);
            if cycles < 1.0 || hz > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ {
                return false;
            }
            voice.cycles[slot_index] = cycles as u64;
            voice.motion_depth[slot_index] = pitch_depth * hz / frequency;
            voice.chorus_depth[slot_index] =
                drift_cycles(chorus_cents, hz, CHORUS_CYCLES[slot_index], length);
            voice.glide_hz[slot_index] = whole_glide(hz, glide_total);
            true
        };
        match &prepared.engine {
            Engine::Additive {
                partials,
                chorus_cents,
                ..
            } => {
                let bright_depth = match motion {
                    Some(motion) if motion.target == MotionTarget::Brightness => motion.depth,
                    _ => 0.0,
                };
                let mut count = 0;
                let mut fundamental = 0.0;
                let mut overtones = 0.0;
                for (rank, partial) in partials.iter().enumerate() {
                    let hz = frequency * partial.ratio + partial.offset_hz;
                    if !oscillator(&mut voice, count, hz, *chorus_cents) {
                        continue;
                    }
                    if partial.strength <= 0.0 {
                        continue;
                    }
                    // The voice is normalized by its table strengths; the
                    // ceiling and the notches then lower partials for real.
                    if rank == 0 {
                        fundamental += partial.strength;
                    } else {
                        overtones += partial.strength;
                    }
                    voice.amplitude[count] =
                        (partial.strength * ceiling_rolloff(hz) * notch_factor(layer, hz)) as f32;
                    voice.partial_decay[count] = decay_factor(partial.decay_s);
                    voice.lean[count] = match rank {
                        0 => 0.5,
                        rank if rank.is_multiple_of(2) => 1.0,
                        _ => 0.0,
                    };
                    count += 1;
                }
                voice.count = count;
                let norm = fundamental + overtones * (1.0 + bright_depth);
                voice.norm = if norm > 0.0 { (1.0 / norm) as f32 } else { 0.0 };
                voice.has_fundamental = fundamental > 0.0;
            }
            Engine::Subtractive {
                oscillators,
                detune_cents,
                cutoff_hz,
                q,
                drift_cents,
                vibrato_cents,
                vibrato_delay_s,
                noise,
                rosin_boost,
                sub,
                scoop_cents,
                scoop_s,
                track,
                portamento_s,
                sides,
                horn,
                ..
            } => {
                let mut count = 0;
                let mut weight = 0.0_f32;
                for oscillator_index in 0..*oscillators {
                    let cents = if *rosin_boost > 1.0 {
                        bow_spread(*detune_cents, oscillator_index, *oscillators)
                    } else {
                        spread(*detune_cents, oscillator_index, *oscillators)
                    };
                    let hz = frequency * libm::exp2(cents / 1200.0);
                    if oscillator(&mut voice, count, hz, *drift_cents) {
                        voice.lean[count] = oscillator_groups(oscillator_index, *oscillators)[0];
                        let level = if 2 * oscillator_index + 1 == *oscillators {
                            1.0
                        } else {
                            *sides
                        };
                        voice.amplitude[count] = level;
                        weight += level;
                        count += 1;
                    }
                }
                voice.count = count;
                // The square an octave below takes the next slot.
                if *sub > 0.0
                    && count > 0
                    && oscillator(&mut voice, count, frequency / 2.0, *drift_cents)
                {
                    voice.sub_slot = count;
                    voice.sub_level = *sub;
                    voice.lean[count] = 0.5;
                    weight += *sub;
                }
                voice.norm = if weight > 0.0 { 1.0 / weight } else { 0.0 };
                if *track > 0.0 {
                    voice.cutoff_scale = libm::pow(frequency / TRACK_HZ, *track);
                }
                voice.lowpass = SvfCoefficients::new(
                    *cutoff_hz * touch_cutoff(voice.touch) * voice.cutoff_scale,
                    *q,
                );
                let slots = count + usize::from(voice.sub_level > 0.0);
                set_vibrato(&mut voice, slots, *vibrato_cents, length);
                voice.vibrato_delay = vibrato_delay_s * SAMPLE_RATE_HZ;
                voice.vibrato_ramp = vibrato_delay_s.max(0.2) * SAMPLE_RATE_HZ;
                if *scoop_cents > 0.0 && *scoop_s > 0.0 {
                    voice.scoop_tau = scoop_s * SAMPLE_RATE_HZ;
                    for slot_index in 0..slots {
                        let hz = voice.cycles[slot_index] as f64 * SAMPLE_RATE_HZ / length as f64;
                        voice.scoop_cycles[slot_index] =
                            hz * scoop_cents * std::f64::consts::LN_2 / 1200.0 * scoop_s;
                    }
                }
                if *portamento_s > 0.0 && event.glide_cents != 0.0 {
                    set_slide(&mut voice, slots, event.glide_cents, *portamento_s, length);
                }
                voice.fall = horn.map_or(0.0, |horn| horn.fall_cents / 1200.0);
                if *noise > 0.0 {
                    voice.rng = noise_seed;
                    voice.noise_level = noise * (0.5 + 0.5 * voice.touch);
                }
            }
            Engine::Formant {
                voices,
                spread_cents,
                vibrato_cents,
                drift_cents,
                stagger,
                portamento_s,
                lead,
                ..
            } => {
                let mut count = 0;
                for singer in 0..(*voices).min(MAX_PARTIALS) {
                    // S6d: the singers stand irregularly in the spread and
                    // enter one after another.
                    let cents = if *voices > 1 {
                        spread_cents * SINGER_PLACES[singer]
                    } else {
                        0.0
                    };
                    let hz = frequency * libm::exp2(cents / 1200.0);
                    if oscillator(&mut voice, count, hz, *drift_cents) {
                        voice.amplitude[count] = 1.0;
                        voice.entry[count] = f64::from(*stagger) * SINGER_ENTRIES[singer];
                        // S6e: the first singer stands in the middle.
                        voice.lean[count] = match singer {
                            0 => 0.5,
                            singer if singer.is_multiple_of(2) => 1.0,
                            _ => 0.0,
                        };
                        count += 1;
                    }
                }
                // The men an octave below, among the singers.
                let mut weight = count as f32;
                for man in 0..lead.men.min(MAX_PARTIALS - count) {
                    let place = MAX_PARTIALS - 1 - man;
                    let cents = spread_cents * SINGER_PLACES[place] - 1200.0;
                    let hz = frequency * libm::exp2(cents / 1200.0);
                    if oscillator(&mut voice, count, hz, *drift_cents) {
                        voice.amplitude[count] = lead.men_level;
                        voice.entry[count] = f64::from(*stagger) * SINGER_ENTRIES[place];
                        voice.lean[count] = [0.7, 0.3][man % 2];
                        weight += lead.men_level;
                        count += 1;
                    }
                }
                // The breath of a new phrase comes before the tone.
                if event.glide_cents == 0.0 {
                    for entry in &mut voice.entry[..count] {
                        *entry += lead.aspirate;
                    }
                }
                voice.formant_floor = lead.floor * frequency;
                voice.count = count;
                set_vibrato(&mut voice, count, *vibrato_cents, length);
                voice.loose = lead.loose;
                voice.jitter = lead.jitter;
                voice.tilt = [0.0; 2];
                if lead.loose > 0.0 {
                    voice.slide_rng = SplitMix64::from_parts(&[
                        u64::from(layer.id),
                        u64::from(index),
                        event.at,
                        7,
                    ]);
                    for depth in &mut voice.vibrato_depth[..count] {
                        let own = 1.0
                            + SINGER_DEPTH
                                * lead.loose
                                * f64::from(voice.slide_rng.next_signed_f32());
                        *depth = depth.map(|depth| depth * own);
                    }
                    // Each singer finds a new phrase's pitch from below.
                    voice.scoop_tau = SINGER_SCOOP_S * SAMPLE_RATE_HZ;
                    for slot in 0..count {
                        let hz = voice.cycles[slot] as f64 * SAMPLE_RATE_HZ / length as f64;
                        let cents = lead.loose
                            * (SINGER_SCOOP_CENTS[0]
                                + SINGER_SCOOP_CENTS[1]
                                    * f64::from(voice.slide_rng.next_unit_f32()));
                        voice.scoop_cycles[slot] =
                            hz * (1.0 - libm::exp2(-cents / 1200.0)) * SINGER_SCOOP_S;
                    }
                }
                // S6e: the slide from the note before, as a scoop whose
                // depth is that note's pitch (exact at the onset).
                if *portamento_s > 0.0 && event.glide_cents != 0.0 {
                    set_slide(&mut voice, count, event.glide_cents, *portamento_s, length);
                }
                voice.vibrato_delay = 0.5 * FORMANT_VIBRATO_S * SAMPLE_RATE_HZ;
                voice.vibrato_ramp = FORMANT_VIBRATO_S * SAMPLE_RATE_HZ;
                if lead.late > 0.0 {
                    voice.vibrato_delay = lead.late;
                    voice.vibrato_ramp = lead.late;
                }
                voice.norm = if count > 0 { 1.0 / weight } else { 0.0 };
                voice.rng = noise_seed;
                // Voices in a chord share the layer's vowel motion with a
                // small note-specific offset. The fourth part separates it
                // from the noise seed.
                let phase_offset =
                    SplitMix64::from_parts(&[u64::from(layer.id), u64::from(index), event.at, 6])
                        .next_signed_f32();
                voice.vowel_phase = (f64::from(layer.id) * VOWEL_PHASE_STEP).fract()
                    + (0.05 + 0.5 * lead.words) * f64::from(phase_offset);
            }
            Engine::Fm {
                ratio,
                index: fm_index,
                index_rate,
                strike,
                piano,
            } => {
                let carrier = oscillator(&mut voice, 0, frequency, 0.0);
                let modulator = oscillator(&mut voice, 1, frequency * ratio, 0.0);
                voice.count = usize::from(carrier);
                let key = libm::sqrt(libm::sqrt(FM_INDEX_KEY_HZ / frequency))
                    .clamp(FM_INDEX_KEY_FLOOR, 1.0);
                let index = if carrier && modulator {
                    (fm_index * key / TAU) as f32
                } else {
                    0.0
                };
                voice.index_floor = index * FM_INDEX_FLOOR;
                voice.index = index - voice.index_floor;
                voice.index_decay = decay_factor(6.9 / index_rate.max(1e-3));
                // S6h: an FM piano: the touch deepens the indexes and the
                // bell; body and bell die away at the note's pitch.
                if let Some(piano) = piano {
                    let touch = piano.touched(f64::from(event.velocity));
                    let index = index * touch as f32;
                    voice.index_floor = index * FM_PIANO_INDEX_FLOOR;
                    voice.index = index - voice.index_floor;
                    let bell = oscillator(&mut voice, 2, frequency * piano.bell_ratio, 0.0);
                    voice.bell_index = if carrier && bell {
                        (piano.bell_index * key * touch / TAU) as f32
                    } else {
                        0.0
                    };
                    let share = piano.bell * touch;
                    voice.amplitude[0] = (1.0 - share) as f32;
                    voice.amplitude[1] = share as f32;
                    let longer = FmPiano::sustain(frequency);
                    voice.partial_decay[0] = decay_factor(piano.decay_s * longer);
                    voice.partial_decay[1] = decay_factor(piano.bell_decay_s * longer);
                } else {
                    voice.index *= 0.55 + 0.45 * voice.touch;
                }
                if let Some(strike) = strike {
                    voice.rng = noise_seed;
                    voice.noise_level = strike.level;
                    voice.noise_decay = decay_factor(strike.decay_s);
                }
            }
            Engine::Modal {
                modes,
                strike,
                piano,
                contact,
                sweep,
                tap,
                ..
            } => {
                if let Some(tap) = tap {
                    voice.slide_rng = SplitMix64::from_parts(&[
                        u64::from(layer.id),
                        u64::from(index),
                        event.at,
                        1,
                    ]);
                    // A soft stroke has less of the stick.
                    voice.slide_level = tap.level * (0.4 + 0.6 * voice.touch);
                    voice.tap_decay = decay_factor(tap.decay_s);
                }
                if let Some(sweep) = sweep {
                    voice.pitch_drop = sweep.depth * (0.6 + 0.4 * f64::from(voice.touch));
                }
                let mut count = 0;
                let mut total = 0.0;
                for mode in modes {
                    let mut hz = frequency * mode.ratio + mode.offset_hz;
                    let (mut strength, mut decay) = (mode.strength, mode.decay_s);
                    // S6f: a piano's partials stretch with its strings'
                    // stiffness, soften with a soft touch and ring longer low
                    // (the soundboard's modes, ratio 0, keep theirs).
                    match piano {
                        Some(piano) if mode.ratio > 0.0 => {
                            let n = libm::round(mode.ratio).max(1.0);
                            hz *= piano.stretch_of(frequency, n);
                            strength *= piano.felt(f64::from(event.velocity), n);
                            decay *= Piano::sustain(frequency);
                        }
                        None if mode.ratio > 1.2 => {
                            strength *= 0.5 + 0.5 * f64::from(voice.touch);
                        }
                        _ => {}
                    }
                    if hz > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ || mode.strength <= 0.0 {
                        continue;
                    }
                    voice.mode_hz[count] = hz;
                    voice.amplitude[count] = strength as f32;
                    voice.partial_decay[count] = decay_factor(decay);
                    total += mode.strength;
                    count += 1;
                }
                voice.count = count;
                voice.norm = if total > 0.0 {
                    (1.0 / total) as f32
                } else {
                    0.0
                };
                voice.mallet = mallet_samples(frequency, *contact);
                // The half-sine pulse sums to 1 / sin(π / 2W): scale it to 1.
                voice.mallet_norm =
                    libm::sin(std::f64::consts::PI / (2.0 * f64::from(voice.mallet))) as f32;
                if let Some(strike) = strike {
                    voice.rng = noise_seed;
                    voice.noise_level = strike.level;
                    voice.noise_decay = decay_factor(strike.decay_s);
                }
            }
            Engine::Karplus {
                smoothing,
                excitation,
                pick_milli,
                pick,
                slide,
                sympathetic,
                ..
            } => {
                if let Some(pick) = pick {
                    voice.rng = noise_seed;
                    voice.noise_level = pick.level * (0.4 + 0.6 * voice.touch);
                    voice.noise_decay = decay_factor(pick.decay_s);
                }
                if slide.is_some() {
                    voice.slide_rng = SplitMix64::from_parts(&[
                        u64::from(layer.id),
                        u64::from(index),
                        event.at,
                        1,
                    ]);
                }
                voice.karplus_smoothing = karplus_smoothing(frequency, *smoothing);
                let (whole, fraction) = karplus_period(frequency, voice.karplus_smoothing);
                voice.delay_int = whole;
                voice.delay_frac = fraction;
                let line = &mut self.karplus[slot * KARPLUS_LINE..(slot + 1) * KARPLUS_LINE];
                line.fill(0.0);
                let mut noise = noise_seed;
                let mut smooth = 0.0_f32;
                let count = voice.delay_int + 1;
                let excitation = excitation * (0.45 + 0.55 * voice.touch);
                for sample in line.iter_mut().take(count) {
                    smooth += excitation * (noise.next_signed_f32() - smooth);
                    *sample = smooth;
                }
                // The pick position: a comb that removes the harmonics with a
                // node at the pick.
                let pick = ((count as u64 * u64::from(*pick_milli)) / 1000).max(1) as usize;
                for position in (pick..count).rev() {
                    line[position] = 0.5 * (line[position] - line[position - pick]);
                }
                for sample in line.iter_mut().take(pick.min(count)) {
                    *sample *= 0.5;
                }
                voice.write = count;
                voice.last = 0.0;
                // S6g: a sympathetic string whose partials the note meets
                // is set ringing (a noise burst of its period, as strong as
                // they meet); the others stay at rest.
                if *sympathetic > 0.0 {
                    let lines = &mut self.sympathetic
                        [slot * 2 * SYMPATHETIC_LINE..(slot + 1) * 2 * SYMPATHETIC_LINE];
                    lines.fill(0.0);
                    voice.sympathetic_write = 0;
                    voice.sympathetic_last = [0.0; 2];
                    let glide = 0.5 * (self.controls.ratio[0] + self.controls.ratio[1]);
                    let mut burst = SplitMix64::from_parts(&[
                        u64::from(layer.id),
                        u64::from(index),
                        event.at,
                        4,
                    ]);
                    for (string, hz) in self.sympathetic_hz.iter().enumerate() {
                        let strength = sympathetic_match(frequency, hz * glide);
                        if strength <= 0.0 {
                            voice.sympathetic_delay[string] = (0, 0.0);
                            continue;
                        }
                        let (whole, fraction) = sympathetic_period(hz * glide);
                        voice.sympathetic_delay[string] = (whole, fraction);
                        let line =
                            &mut lines[string * SYMPATHETIC_LINE..(string + 1) * SYMPATHETIC_LINE];
                        // The period before the write place (0), where the
                        // loop first reads.
                        let mut smooth = 0.0_f32;
                        for sample in &mut line[SYMPATHETIC_LINE - whole - 1..] {
                            smooth += 0.5 * (burst.next_signed_f32() - smooth);
                            *sample = strength * smooth;
                        }
                    }
                }
            }
            Engine::Noise { decay_s, swarm, .. } => {
                if let Some(swarm) = swarm {
                    self.swarms[slot] =
                        SwarmState::start(swarm, [u64::from(layer.id), u64::from(index), event.at]);
                }
                voice.crash_rng =
                    SplitMix64::from_parts(&[u64::from(layer.id), u64::from(index), event.at, 5]);
                voice.rng = noise_seed;
                voice.noise_decay = decay_factor(*decay_s);
                voice.noise_level = 1.0;
                // S6e: a wide noise's second stream, and its fizz's.
                voice.slide_rng =
                    SplitMix64::from_parts(&[u64::from(layer.id), u64::from(index), event.at, 2]);
                voice.bubble_rng =
                    SplitMix64::from_parts(&[u64::from(layer.id), u64::from(index), event.at, 3]);
            }
        }
        if voice.sustained {
            voice.partial_decay = [1.0; MAX_PARTIALS];
            voice.index_decay = 1.0;
            voice.noise_decay = 1.0;
        }
        self.voices[slot] = voice;
    }

    /// An oscillator's phase (cycles) at the first sample the voice plays in
    /// the block, and its advance to the block's end.
    fn phase_span(
        &self,
        voice: &Voice,
        oscillator: usize,
        first: u64,
        fraction: f64,
        span: f64,
        shape: [f64; 2],
    ) -> (f64, f64) {
        let lerp = |pair: [f64; 2]| pair[0] + (pair[1] - pair[0]) * fraction;
        let controls = &self.controls;
        let shape_first = lerp(shape);
        let chorus = controls.chorus[oscillator];
        let chorus_first = lerp(chorus);
        let glide_first = lerp(controls.glide);
        let motion = voice.motion_depth[oscillator];
        let drift = voice.chorus_depth[oscillator];
        let glide = voice.glide_hz[oscillator] / SAMPLE_RATE_HZ;
        let cycles = voice.cycles[oscillator];
        let phase = cycle_fraction(cycles, first, self.length)
            + motion * shape_first
            + drift * chorus_first
            + glide * glide_first;
        let advance = cycles as f64 * span / self.length as f64
            + motion * (shape[1] - shape_first)
            + drift * (chorus[1] - chorus_first)
            + glide * (controls.glide[1] - glide_first);
        (phase, advance)
    }

    /// The frequency ratio of the glide and the pitch motion over the block.
    fn pitch_ratio(&self, voice: &Voice, values: &LayerBlock) -> f64 {
        let glide = 0.5 * (self.controls.ratio[0] + self.controls.ratio[1]);
        let motion = match self.layers[voice.layer as usize].motion {
            Some(motion) if motion.target == MotionTarget::Pitch => {
                libm::exp2(motion.depth * 0.5 * (values.shape[0] + values.shape[1]) / 1200.0)
            }
            _ => 1.0,
        };
        glide * motion
    }

    /// The phase (cycles) a voice's vibrato and scoop add to an oscillator
    /// at the first sample it plays in the block and at the block's end
    /// (loop positions `first`, `end`; `t0`, `t1` samples after the onset).
    fn extra_phase(
        &self,
        voice: &Voice,
        slot: usize,
        [first, end]: [u64; 2],
        [t0, t1]: [f64; 2],
    ) -> (f64, f64) {
        let mut phase = (0.0, 0.0);
        let depth = voice.vibrato_depth[slot];
        if depth[0] != 0.0 {
            let length = self.length;
            let cycles = voice.vibrato_cycles[slot];
            let swing = |position: u64| {
                depth[0]
                    * libm::sin(
                        TAU * (cycle_fraction(cycles[0], position, length) + CHORUS_PHASES[slot]),
                    )
                    + depth[1]
                        * libm::sin(
                            TAU * (cycle_fraction(cycles[1], position, length)
                                + CHORUS_PHASES[(slot + 7) % MAX_PARTIALS]),
                        )
            };
            let set_in = |t: f64| ((t - voice.vibrato_delay) / voice.vibrato_ramp).clamp(0.0, 1.0);
            phase.0 += set_in(t0) * swing(first);
            phase.1 += set_in(t1) * swing(end);
        }
        let scoop = voice.scoop_cycles[slot];
        if scoop != 0.0 {
            phase.0 -= scoop * (1.0 - libm::exp(-t0 / voice.scoop_tau));
            phase.1 -= scoop * (1.0 - libm::exp(-t1 / voice.scoop_tau));
        }
        if voice.fall > 0.0 && !voice.linked {
            let cycles = voice.cycles[slot] as f64 / self.length as f64;
            let held = voice.end.saturating_sub(voice.start) as f64;
            let fallen = |t: f64| {
                let since = (t - held).max(0.0);
                let late = HORN_FALL * (1.0 - libm::exp(-since / HORN_FALL));
                cycles * voice.fall * std::f64::consts::LN_2 * (since - late)
            };
            phase.0 -= fallen(t0);
            phase.1 -= fallen(t1);
        }
        phase
    }

    /// A singer of [`crate::voice::Lead::loose`] at a loop position, `t`
    /// samples after the onset: the extra phase and the level. The pitch
    /// wanders by chance, the vibrato's pace wavers and comes at the
    /// singer's own time, each period is a little off, and a slide starts
    /// and ends smoothly, sooner or later than the others'.
    fn singer_at(&self, voice: &Voice, slot: usize, position: u64, t: f64) -> [f64; 2] {
        let length = self.length;
        let own = u64::from(voice.layer) * 64 + slot as u64 * 4;
        let hz = voice.cycles[slot] as f64 * SAMPLE_RATE_HZ / length as f64;
        let cent = hz * std::f64::consts::LN_2 / 1200.0;
        let loose = voice.loose;
        let place = SINGER_PLACES[(slot + 3) % MAX_PARTIALS];
        let late = voice.vibrato_delay * (1.0 + 0.6 * loose.min(1.0) * place);
        // A slide's own pace.
        let pace = 1.0 + 0.35 * loose.min(1.0) * SINGER_PLACES[(slot + 9) % MAX_PARTIALS];
        let (depth, cycles) = (voice.vibrato_depth[slot], voice.vibrato_cycles[slot]);
        let slow = wander(own, WANDER_SAMPLES[0], position, length);
        let quick = wander(own + 1, WANDER_SAMPLES[1], position, length);
        let mut phase = loose
            * cent
            * (WANDER_CENTS[0] * slow * WANDER_SAMPLES[0] / WANDER_SPEED
                + WANDER_CENTS[1] * quick * WANDER_SAMPLES[1] / WANDER_SPEED)
            / SAMPLE_RATE_HZ;
        let mut level = 1.0
            - SINGER_SWELL
                * loose.min(1.0)
                * (0.5 + 0.5 * wander(own + 3, WANDER_SAMPLES[0], position, length));
        if voice.jitter > 0.0 {
            let off = wander(own + 2, JITTER_SAMPLES, position, length);
            phase += voice.jitter * (JITTER_CYCLES * hz / 400.0) * off;
            level -= SINGER_SHIMMER * voice.jitter.min(2.0) * (0.5 + 0.5 * off);
        }
        if depth[0] != 0.0 {
            let swing = depth[0]
                * libm::sin(
                    TAU * (cycle_fraction(cycles[0], position, length)
                        + CHORUS_PHASES[slot]
                        + loose * VIBRATO_WAVER * slow),
                )
                + depth[1]
                    * libm::sin(
                        TAU * (cycle_fraction(cycles[1], position, length)
                            + CHORUS_PHASES[(slot + 7) % MAX_PARTIALS]),
                    );
            phase += ((t - late) / voice.vibrato_ramp).clamp(0.0, 1.0) * swing;
        }
        let scoop = voice.scoop_cycles[slot];
        if scoop != 0.0 {
            let u = t / (SLIDE_PACE * pace * voice.scoop_tau);
            phase -= SLIDE_PACE * pace * scoop * (2.0 - (2.0 + u) * libm::exp(-u));
        }
        [phase, level]
    }

    // The modal and oscillator loops index several per-mode arrays together.
    #[allow(clippy::too_many_lines, clippy::needless_range_loop)]
    fn render_voice(&mut self, slot: usize, start: u64, frames: usize, block_absolute: u64) {
        let mut voice = self.voices[slot];
        let values = self.layer_block[voice.layer as usize];
        let offset = voice.offset.min(frames);
        voice.offset = 0;
        let first = start + offset as u64;
        let fraction = offset as f64 / frames as f64;
        let span = (frames - offset) as f64;
        let prepared_voice = voice.voice as usize;
        // The block's first played sample and its end: loop positions and
        // samples after the note's onset (S6d's vibrato, scoop and entries).
        let ends = [first, start + frames as u64];
        let times = [
            (block_absolute + offset as u64).saturating_sub(voice.start) as f64,
            (block_absolute + frames as u64).saturating_sub(voice.start) as f64,
        ];
        let mut buffer = std::mem::take(&mut self.buffer);
        buffer[..frames].fill(0.0);
        // S6e: a wide voice's difference between its two groups.
        let wide = self.voices_table[prepared_voice].width > 0.0;
        let mut side = std::mem::take(&mut self.side);
        if wide {
            side[..frames].fill(0.0);
        }
        match &self.voices_table[prepared_voice].engine {
            Engine::Additive { shimmer, .. } => {
                let shimmer = *shimmer;
                let mut overtones = std::mem::take(&mut self.overtones);
                let mut odd = std::mem::take(&mut self.overtones_odd);
                overtones[..frames].fill(0.0);
                if wide {
                    odd[..frames].fill(0.0);
                }
                for partial in 0..voice.count {
                    let (phase, advance) =
                        self.phase_span(&voice, partial, first, fraction, span, values.shape);
                    let omega = TAU * advance / span;
                    let mut y1 = libm::sin(TAU * phase) as f32;
                    let mut y0 = libm::sin(TAU * phase - omega) as f32;
                    let coefficient = (2.0 * libm::cos(omega)) as f32;
                    let mut amplitude = voice.amplitude[partial];
                    let decay = voice.partial_decay[partial];
                    let target = if partial == 0 && voice.has_fundamental {
                        &mut buffer[..frames]
                    } else if wide && voice.lean[partial] < 0.5 {
                        &mut odd[..frames]
                    } else {
                        &mut overtones[..frames]
                    };
                    if decay < 1.0 {
                        for sample in &mut target[offset..] {
                            *sample += amplitude * y1;
                            let next = coefficient * y1 - y0;
                            y0 = y1;
                            y1 = next;
                            amplitude *= decay;
                        }
                        voice.amplitude[partial] = flush(amplitude);
                    } else if shimmer > 0.0 && !(partial == 0 && voice.has_fundamental) {
                        // S6d: the overtone swells and sinks slowly.
                        let (cycles, phase) = (
                            SHIMMER_CYCLES[partial],
                            CHORUS_PHASES[(partial + 3) % MAX_PARTIALS],
                        );
                        let level = |position: u64| {
                            (1.0 - shimmer
                                * (0.5
                                    + 0.5
                                        * libm::sin(
                                            TAU * (cycle_fraction(cycles, position, self.length)
                                                + phase),
                                        ))) as f32
                        };
                        let (from, to) = (level(ends[0]), level(ends[1]));
                        let step = amplitude * (to - from) / (frames - offset) as f32;
                        let mut swelled = amplitude * from;
                        for sample in &mut target[offset..] {
                            *sample += swelled * y1;
                            swelled += step;
                            let next = coefficient * y1 - y0;
                            y0 = y1;
                            y1 = next;
                        }
                    } else {
                        for sample in &mut target[offset..] {
                            *sample += amplitude * y1;
                            let next = coefficient * y1 - y0;
                            y0 = y1;
                            y1 = next;
                        }
                    }
                }
                let step = (values.bright[1] - values.bright[0]) / frames as f32;
                if wide {
                    for frame in offset..frames {
                        let bright = (values.bright[0] + step * frame as f32) * voice.norm;
                        let (even, odd) = (overtones[frame], odd[frame]);
                        buffer[frame] = buffer[frame] * voice.norm + bright * (even + odd);
                        side[frame] = bright * (even - odd);
                    }
                } else {
                    for (frame, (sample, overtone)) in buffer[..frames]
                        .iter_mut()
                        .zip(overtones[..frames].iter())
                        .enumerate()
                        .skip(offset)
                    {
                        let bright = values.bright[0] + step * frame as f32;
                        *sample = (*sample + bright * overtone) * voice.norm;
                    }
                }
                self.overtones = overtones;
                self.overtones_odd = odd;
            }
            Engine::Subtractive {
                square,
                drive,
                cutoff_hz,
                q,
                sweep_octaves,
                sweep_s,
                rosin_boost,
                centre_hz,
                horn,
                ..
            } => {
                let mut phases = [0.0_f32; MAX_PARTIALS];
                let mut increments = [0.0_f32; MAX_PARTIALS];
                let slots = voice.count + usize::from(voice.sub_level > 0.0);
                for oscillator in 0..slots {
                    let (mut phase, mut advance) =
                        self.phase_span(&voice, oscillator, first, fraction, span, values.shape);
                    let (from, to) = self.extra_phase(&voice, oscillator, ends, times);
                    phase += from;
                    advance += to - from;
                    phases[oscillator] = (phase - libm::floor(phase)) as f32;
                    increments[oscillator] = (advance / span) as f32;
                }
                let (sub_slot, sub_level) = (voice.sub_slot, voice.sub_level);
                let mut noise = voice.noise_level;
                if *rosin_boost > 1.0 && noise > 0.0 {
                    let attack = f64::from(self.voices_table[prepared_voice].envelope.attack);
                    let tau = (0.35 * attack).max(0.080 * SAMPLE_RATE_HZ);
                    let since = 0.5 * (times[0] + times[1]);
                    noise *= 1.0 + (rosin_boost - 1.0) * libm::exp(-since / tau) as f32;
                }
                let cutoff_hz = cutoff_hz * touch_cutoff(voice.touch) * voice.cutoff_scale;
                let bright = 0.5 * f64::from(values.bright[0] + values.bright[1]);
                let mut edge = None;
                let bell = horn
                    .filter(|horn| horn.bell > 0.0)
                    .map(|horn| (SvfCoefficients::new(horn.bell_hz, HORN_BELL_Q), horn.bell));
                if let Some(horn) = horn {
                    let middle = 0.5 * (times[0] + times[1]);
                    // A note slid into is not blown anew from closed lips.
                    let from = if voice.slid {
                        HORN_SLID * horn.hold
                    } else {
                        0.0
                    };
                    let u = (middle / (horn.blow_s * SAMPLE_RATE_HZ)).min(1.0);
                    let mut open = from + (1.0 - from) * u * u * (3.0 - 2.0 * u);
                    let since = middle - horn.blow_s * SAMPLE_RATE_HZ;
                    if since > 0.0 {
                        let left = libm::exp(-since / (sweep_s.max(1e-3) * SAMPLE_RATE_HZ));
                        open = horn.hold + (1.0 - horn.hold) * left;
                    }
                    // It closes before the tone is gone.
                    let gone = middle - voice.end.saturating_sub(voice.start) as f64;
                    let mut octaves = sweep_octaves * open
                        - horn.touch_octaves * (1.0 - f64::from(voice.touch).min(1.0));
                    if gone > 0.0 && !voice.linked {
                        octaves -= HORN_CLOSE * (1.0 - libm::exp(-gone / HORN_FALL));
                    }
                    voice.lowpass = SvfCoefficients::new(
                        cutoff_hz * bright.max(0.05) * libm::exp2(octaves),
                        *q,
                    );
                    let fall = |t: f64| libm::exp(-t / (horn.edge_s * SAMPLE_RATE_HZ));
                    if horn.edge > 0.0 && fall(times[0]) > 1e-3 {
                        let force = voice.touch * if voice.slid { HORN_SLID as f32 } else { 1.0 };
                        edge = Some((
                            SvfCoefficients::new(horn.edge_hz, HORN_EDGE_Q),
                            times.map(|t| horn.edge * force * fall(t) as f32),
                        ));
                    }
                } else if *sweep_octaves > 0.0 {
                    // The cutoff opens over the attack and closes again
                    // (the middle of the block, from the note's start).
                    let attack = f64::from(self.voices_table[prepared_voice].envelope.attack);
                    let since = (block_absolute + (offset + frames) as u64 / 2)
                        .saturating_sub(voice.start) as f64;
                    let open = if since < attack {
                        since / attack
                    } else {
                        libm::exp(-(since - attack) / (sweep_s.max(1e-3) * SAMPLE_RATE_HZ))
                    };
                    voice.lowpass = SvfCoefficients::new(
                        cutoff_hz * bright.max(0.05) * libm::exp2(sweep_octaves * open),
                        *q,
                    );
                } else if values.bright[0] != 1.0 || values.bright[1] != 1.0 {
                    voice.lowpass = SvfCoefficients::new(cutoff_hz * bright.max(0.05), *q);
                }
                let core = if *centre_hz > 0.0 {
                    (1.0 - libm::exp(-TAU * centre_hz / SAMPLE_RATE_HZ)) as f32
                } else {
                    0.0
                };
                let drive = *drive;
                let drive_norm = if drive > 1.0 {
                    1.0 / libm::tanhf(drive)
                } else {
                    1.0
                };
                let count = voice.count;
                let level = voice.amplitude;
                if wide {
                    // S6e: the two groups apart, each through its own filter.
                    let lean = voice.lean;
                    for frame in offset..frames {
                        let (mut left, mut right) = (0.0_f32, 0.0_f32);
                        let mut middle = 0.0_f32;
                        for oscillator in 0..count {
                            let phase = phases[oscillator];
                            let increment = increments[oscillator];
                            let wave = if *square {
                                square_wave(phase, increment)
                            } else {
                                saw(phase, increment)
                            };
                            let wave = level[oscillator] * wave;
                            left += lean[oscillator] * wave;
                            right += (1.0 - lean[oscillator]) * wave;
                            if core > 0.0 && lean[oscillator] == 0.5 {
                                middle += 0.5 * wave;
                            }
                            let next = phase + increment;
                            phases[oscillator] = if next >= 1.0 { next - 1.0 } else { next };
                        }
                        if core > 0.0 {
                            // The oscillators beside the middle one lose
                            // their lows: the core neither moves nor beats.
                            for (sum, low) in
                                [&mut left, &mut right].into_iter().zip(&mut voice.glottal)
                            {
                                *low = flush(*low + core * (*sum - middle - *low));
                                *sum -= *low;
                            }
                        }
                        if sub_level > 0.0 {
                            let (phase, increment) = (phases[sub_slot], increments[sub_slot]);
                            let wave = 0.5 * sub_level * square_wave(phase, increment);
                            left += wave;
                            right += wave;
                            let next = phase + increment;
                            phases[sub_slot] = if next >= 1.0 { next - 1.0 } else { next };
                        }
                        let (mut a, mut b) = (left * voice.norm, right * voice.norm);
                        if noise > 0.0 {
                            let hiss = 0.5
                                * noise
                                * voice
                                    .color
                                    .tick(NoiseColor::Pink, voice.rng.next_signed_f32());
                            a += hiss;
                            b += hiss;
                        }
                        let bare = [a, b];
                        let mut a = voice.filters[0].low(&voice.lowpass, a);
                        let mut b = voice.filters[1].low(&voice.lowpass, b);
                        if let Some((band, level)) = &bell {
                            a += level * voice.singer_filters[0].band(band, a);
                            b += level * voice.singer_filters[1].band(band, b);
                        }
                        if let Some(horn) = horn {
                            let half = 0.5 / horn.push;
                            a = half * valve(2.0 * horn.push * a);
                            b = half * valve(2.0 * horn.push * b);
                        }
                        if let Some((band, level)) = &edge {
                            let t = (frame - offset) as f32 / (frames - offset) as f32;
                            let level = (level[0] + (level[1] - level[0]) * t) / HORN_EDGE;
                            let half = 0.5 * HORN_EDGE;
                            let [c, d] = bare;
                            let c = voice.side_filters[0].band(band, c);
                            let d = voice.side_filters[1].band(band, d);
                            a += half * valve(2.0 * level * c);
                            b += half * valve(2.0 * level * d);
                        }
                        buffer[frame] = a + b;
                        side[frame] = a - b;
                    }
                } else {
                    for sample in &mut buffer[offset..frames] {
                        let mut sum = 0.0;
                        for oscillator in 0..count {
                            let phase = phases[oscillator];
                            let increment = increments[oscillator];
                            let wave = if *square {
                                square_wave(phase, increment)
                            } else {
                                saw(phase, increment)
                            };
                            sum += level[oscillator] * wave;
                            let next = phase + increment;
                            phases[oscillator] = if next >= 1.0 { next - 1.0 } else { next };
                        }
                        if sub_level > 0.0 {
                            let (phase, increment) = (phases[sub_slot], increments[sub_slot]);
                            sum += sub_level * square_wave(phase, increment);
                            let next = phase + increment;
                            phases[sub_slot] = if next >= 1.0 { next - 1.0 } else { next };
                        }
                        let mut x = sum * voice.norm;
                        if noise > 0.0 {
                            x += noise
                                * voice
                                    .color
                                    .tick(NoiseColor::Pink, voice.rng.next_signed_f32());
                        }
                        if drive > 1.0 {
                            x = libm::tanhf(drive * x) * drive_norm;
                        }
                        *sample = voice.filters[0].low(&voice.lowpass, x);
                    }
                }
            }
            engine @ Engine::Formant { .. } => {
                let block = if values.bright[0] + values.bright[1] < 2.0 {
                    Self::formant_block::<true>
                } else {
                    Self::formant_block::<false>
                };
                block(
                    self,
                    &mut voice,
                    engine,
                    start,
                    frames,
                    offset,
                    first,
                    fraction,
                    span,
                    ends,
                    times,
                    &values,
                    &mut buffer,
                    &mut side,
                    wide,
                );
            }
            Engine::Fm {
                strike,
                piano: Some(_),
                ..
            } => {
                if voice.count > 0 {
                    self.fm_piano_block(
                        &mut voice,
                        first,
                        [fraction, span],
                        &values,
                        &mut buffer[offset..frames],
                        &mut side[offset..frames],
                        wide,
                    );
                }
                if let Some(strike) = strike {
                    strike_noise(&mut voice, strike, &mut buffer[offset..frames]);
                }
            }
            Engine::Fm { strike, .. } => {
                if voice.count > 0 {
                    let (carrier, carrier_advance) =
                        self.phase_span(&voice, 0, first, fraction, span, values.shape);
                    let (modulator, modulator_advance) =
                        self.phase_span(&voice, 1, first, fraction, span, values.shape);
                    let mut carrier_phase = (carrier - libm::floor(carrier)) as f32;
                    let mut modulator_phase = (modulator - libm::floor(modulator)) as f32;
                    let carrier_step = (carrier_advance / span) as f32;
                    let modulator_step = (modulator_advance / span) as f32;
                    let bright = 0.5 * (values.bright[0] + values.bright[1]);
                    let mut index = voice.index;
                    let floor = voice.index_floor;
                    for sample in &mut buffer[offset..frames] {
                        *sample = sin_cycles(
                            carrier_phase + (floor + index) * bright * sin_cycles(modulator_phase),
                        );
                        carrier_phase += carrier_step;
                        if carrier_phase >= 1.0 {
                            carrier_phase -= 1.0;
                        }
                        modulator_phase += modulator_step;
                        if modulator_phase >= 1.0 {
                            modulator_phase -= 1.0;
                        }
                        index *= voice.index_decay;
                    }
                    voice.index = flush(index);
                }
                if let Some(strike) = strike {
                    strike_noise(&mut voice, strike, &mut buffer[offset..frames]);
                }
            }
            Engine::Modal {
                sweep,
                strike,
                opens,
                tap,
                ..
            } => {
                let base_ratio = self.pitch_ratio(&voice, &values);
                let elapsed = |start: usize, end: usize| {
                    (block_absolute + (start + end) as u64 / 2).saturating_sub(voice.start) as f64
                        / SAMPLE_RATE_HZ
                };
                let block_middle = elapsed(offset, frames);
                let chunk_size = if sweep.is_some_and(|sweep| block_middle < 8.0 * sweep.tau_s) {
                    32
                } else {
                    (frames - offset).max(1)
                };
                let mallet = voice.mallet;
                for (chunk, samples) in buffer[offset..frames].chunks_mut(chunk_size).enumerate() {
                    let start = offset + chunk * chunk_size;
                    let mut ratio = base_ratio;
                    if let Some(sweep) = sweep {
                        let middle = elapsed(start, start + samples.len());
                        ratio *=
                            1.0 + voice.pitch_drop * libm::exp(-middle / sweep.tau_s.max(1e-4));
                    }
                    let mut rotation = [(0.0_f32, 0.0_f32); MAX_PARTIALS];
                    for mode in 0..voice.count {
                        let omega = TAU
                            * (voice.mode_hz[mode] * ratio / SAMPLE_RATE_HZ)
                                .min(PARTIAL_CEILING_RATIO);
                        let decay = f64::from(voice.partial_decay[mode]);
                        rotation[mode] = (
                            (decay * libm::cos(omega)) as f32,
                            (decay * libm::sin(omega)) as f32,
                        );
                    }
                    // How far each mode has opened, over the chunk.
                    let mut gate = [1.0_f32; MAX_PARTIALS];
                    let mut gate_step = [0.0_f32; MAX_PARTIALS];
                    if !opens.is_empty() {
                        let from = (block_absolute + start as u64).saturating_sub(voice.start);
                        let ends = [from, from + samples.len() as u64];
                        for (mode, tau) in opens.iter().enumerate().take(voice.count) {
                            if *tau > 0.0 {
                                let [a, b] = ends
                                    .map(|t| 1.0 - libm::exp(-(t as f64) / (tau * SAMPLE_RATE_HZ)));
                                gate[mode] = a as f32;
                                gate_step[mode] = ((b - a) / samples.len() as f64) as f32;
                            }
                        }
                    }
                    let gated = !opens.is_empty();
                    for sample in samples {
                        let hit = if voice.struck < mallet {
                            let x = sin_cycles((voice.struck as f32 + 0.5) / (2 * mallet) as f32)
                                * voice.mallet_norm;
                            voice.struck += 1;
                            x
                        } else {
                            0.0
                        };
                        let mut out = 0.0;
                        for mode in 0..voice.count {
                            let (c, s) = rotation[mode];
                            let re = voice.re[mode];
                            let im = voice.im[mode];
                            voice.re[mode] = c * re - s * im + voice.amplitude[mode] * hit;
                            voice.im[mode] = s * re + c * im;
                            if gated {
                                out += gate[mode] * voice.im[mode];
                                gate[mode] += gate_step[mode];
                            } else {
                                out += voice.im[mode];
                            }
                        }
                        *sample = out * voice.norm;
                    }
                }
                for mode in 0..voice.count {
                    voice.re[mode] = flush(voice.re[mode]);
                    voice.im[mode] = flush(voice.im[mode]);
                }
                if let Some(strike) = strike {
                    strike_noise(&mut voice, strike, &mut buffer[offset..frames]);
                }
                if let Some(tap) = tap {
                    tap_noise(&mut voice, tap, &mut buffer[offset..frames]);
                }
            }
            Engine::Karplus {
                damping,
                buzz,
                pick,
                slide,
                sympathetic,
                ..
            } => {
                let damping = if voice.sustained { 1.0 } else { *damping };
                let (smoothing, buzz, sympathetic) = (voice.karplus_smoothing, *buzz, *sympathetic);
                // S6g: the string swings as wide as it is struck (the
                // strength), so a strong note strikes the barrier and a soft
                // one barely; as it dies it leaves the barrier.
                let barrier = SAWARI_BARRIER / voice.velocity.max(SAWARI_SOFTEST);
                let (pick, slide) = (*pick, *slide);
                let ratio = self.pitch_ratio(&voice, &values);
                if ratio != 1.0 {
                    let (whole, fraction) = karplus_period(voice.frequency * ratio, smoothing);
                    voice.delay_int = whole;
                    voice.delay_frac = fraction;
                }
                let line = &mut self.karplus[slot * KARPLUS_LINE..(slot + 1) * KARPLUS_LINE];
                for sample in &mut buffer[offset..frames] {
                    let read = (voice.write + 2 * KARPLUS_LINE - voice.delay_int) % KARPLUS_LINE;
                    let before = (read + KARPLUS_LINE - 1) % KARPLUS_LINE;
                    let delayed = line[read] + voice.delay_frac * (line[before] - line[read]);
                    let filtered = (1.0 - smoothing) * delayed + smoothing * voice.last;
                    voice.last = delayed;
                    let mut next = damping * filtered;
                    if buzz > 0.0 && next < -barrier {
                        next = -barrier + (next + barrier) * (1.0 - buzz);
                    }
                    line[voice.write % KARPLUS_LINE] = flush(next);
                    voice.write = (voice.write + 1) % KARPLUS_LINE;
                    *sample = delayed;
                }
                if sympathetic > 0.0 {
                    self.ring_sympathetic(
                        &mut voice,
                        slot,
                        sympathetic,
                        &mut buffer[offset..frames],
                    );
                }
                if let Some(pick) = &pick {
                    strike_noise(&mut voice, pick, &mut buffer[offset..frames]);
                }
                if let Some(slide) = &slide {
                    // The scrape follows how fast the pitch moves (the
                    // motion and the key glide), drawn straight over the block.
                    let motion = match self.layers[voice.layer as usize].motion {
                        Some(motion) if motion.target == MotionTarget::Pitch => {
                            motion.depth * (values.shape[1] - values.shape[0])
                        }
                        _ => 0.0,
                    };
                    let glide =
                        1200.0 * libm::log2(self.controls.ratio[1] / self.controls.ratio[0]);
                    let speed = (motion + glide).abs() * SAMPLE_RATE_HZ / frames as f64;
                    // Squared: a slow vibrato barely scrapes, a slide does.
                    let share = (speed / SLIDE_FULL_CENTS_PER_S).min(1.0);
                    let target = slide.level * (share * share) as f32;
                    if target > 0.0 || voice.slide_level > 0.0 {
                        let step = (target - voice.slide_level) / (frames - offset) as f32;
                        let mut level = voice.slide_level;
                        for sample in &mut buffer[offset..frames] {
                            let coloured = voice
                                .slide_color
                                .tick(NoiseColor::Pink, voice.slide_rng.next_signed_f32());
                            level += step;
                            *sample += voice.slide_filter.band(&slide.filter, coloured) * level;
                        }
                    }
                    voice.slide_level = target;
                }
            }
            Engine::Noise {
                color,
                filter,
                fizz,
                band,
                low,
                fall,
                bubbles,
                rise,
                churn,
                crash,
                swarm,
                speed,
                ..
            } => {
                let (color, mut filter, fizz) = (*color, *filter, *fizz);
                // S6h: the hits' chance and scale at the block's middle.
                let hits =
                    crash.map(|crash| crash.at(0.5 * (times[0] + times[1]) / SAMPLE_RATE_HZ));
                let (low, bubbles, churn) = (*low, *bubbles, *churn);
                // S6f: the band falls after the onset (a wave drawing back),
                // its place at the block's middle; S6g: or opens with the
                // envelope (a wave rising), its level at the block's start.
                if fall.is_some() || rise.is_some() || *speed > 0.0 {
                    let mut down = 1.0;
                    if let Some((octaves, tau)) = *fall {
                        let since = 0.5 * (times[0] + times[1]) / SAMPLE_RATE_HZ;
                        down *= libm::exp2(-octaves * (1.0 - libm::exp(-since / tau)));
                    }
                    if let Some(octaves) = *rise {
                        let open = f64::from(voice.envelope.output().clamp(0.0, 1.0));
                        down *= libm::exp2(-octaves * (1.0 - open));
                    }
                    if *speed > 0.0 {
                        let strength = f64::from(voice.velocity).max(SPEED_LEAST);
                        down *= libm::pow(strength, *speed);
                    }
                    filter = SvfCoefficients::band(band[0] * down, band[1] * down);
                }
                // S6g: the level's churn over the block (from the layer and
                // the loop position).
                let churned = churn.map(|churn| {
                    let id = self.layers[voice.layer as usize].id;
                    [
                        churn_at(&churn, id, ends[0], self.length),
                        churn_at(&churn, id, ends[1], self.length),
                    ]
                });
                if let Some(spec) = &bubbles {
                    voice.bubbles.plan(spec, &mut voice.bubble_rng, frames);
                }
                let churn_step = churned.map_or(0.0, |[from, to]| (to - from) / span as f32);
                let block = NoiseBlock {
                    color,
                    filter,
                    fizz,
                    low,
                    bubbles,
                    churn: churned.map_or(1.0, |[from, _]| from),
                    churn_step,
                    hits,
                };
                // A swarm's bands now: each falling in its time, the high
                // ones less in a soft note and while the note is quiet.
                let swarm = swarm.as_ref().map(|swarm| {
                    let since = 0.5 * (times[0] + times[1]) / SAMPLE_RATE_HZ;
                    let open = f64::from(voice.envelope.output().clamp(0.02, 1.0));
                    let thin = swarm.touch * libm::log(f64::from(voice.velocity).max(0.01))
                        + rise.unwrap_or(0.0) * libm::log(open);
                    let last = (swarm.count - 1).max(1) as f64;
                    let gain = std::array::from_fn(|band| {
                        let fall = swarm.fall_s[band];
                        let fallen = if fall > 0.0 {
                            -3.0 * std::f64::consts::LN_10 * since / fall
                        } else {
                            0.0
                        };
                        swarm.weight[band] * libm::exp(fallen + thin * band as f64 / last) as f32
                    });
                    // The big bubbles and the rumble go with the lowest band.
                    let lump = if swarm.weight[0] > 0.0 && swarm.fall_s[0] > 0.0 {
                        gain[0] / swarm.weight[0]
                    } else {
                        1.0
                    };
                    (&**swarm, &mut self.swarms[slot], gain, lump)
                });
                noise_voice(
                    &mut voice,
                    &block,
                    swarm,
                    &mut buffer,
                    &mut side,
                    offset..frames,
                    wide,
                );
            }
        }

        // Envelope, velocity, steal fade, layer gain and pan; the delay send.
        let release_at = voice.end.saturating_sub(block_absolute);
        let inverse = 1.0 / frames as f32;
        let [[mut left0, mut right0], [mut left1, mut right1]] = values.gain;
        if let Some(sway) = self.voices_table[prepared_voice].sway {
            let [from, to] = [start, ends[1]].map(|position| sway_at(sway, position, self.length));
            left0 *= from[0];
            right0 *= from[1];
            left1 *= to[0];
            right1 *= to[1];
        }
        let steal_step = 1.0 / STEAL_FADE_SAMPLES as f32;
        let delayed = self.layers[voice.layer as usize].delayed;
        let send = self.layers[voice.layer as usize].send;
        let [hall, crowd] = choir_sends(&self.voices_table[prepared_voice].engine);
        let [middle, lean] = self.voices_table[prepared_voice].width_gains;
        let [dry_left, dry_right] = &mut self.dry;
        let [wet_left, wet_right] = &mut self.wet;
        for frame in offset..frames {
            if frame as u64 == release_at {
                voice.envelope.release();
            }
            let mut level = voice.envelope.step() * voice.velocity;
            if voice.stolen {
                level *= voice.steal_gain;
                voice.steal_gain = (voice.steal_gain - steal_step).max(0.0);
            }
            let t = frame as f32 * inverse;
            let sample = buffer[frame] * level;
            let (left, right) = if wide {
                let (sum, difference) = (middle * sample, lean * side[frame] * level);
                (sum + difference, sum - difference)
            } else {
                (sample, sample)
            };
            let left = left * (left0 + (left1 - left0) * t);
            let right = right * (right0 + (right1 - right0) * t);
            dry_left[frame] += left;
            dry_right[frame] += right;
            wet_left[frame] += left * send;
            wet_right[frame] += right * send;
            if delayed {
                self.delay_input[frame] += 0.5 * (left + right);
            }
            if hall + crowd > 0.0 {
                let [hall_bus, crowd_bus] = &mut self.choir_bus;
                hall_bus[frame][0] += left * hall;
                hall_bus[frame][1] += right * hall;
                crowd_bus[frame][0] += left * crowd;
                crowd_bus[frame][1] += right * crowd;
            }
        }
        self.buffer = buffer;
        self.side = side;
        if voice.envelope.stage == Stage::Done || (voice.stolen && voice.steal_gain <= 0.0) {
            voice.active = false;
        }
        self.voices[slot] = voice;
    }

    /// Draw one formant block separately to keep the other render paths small.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn formant_block<const DARK: bool>(
        &self,
        voice: &mut Voice,
        engine: &Engine,
        start: u64,
        frames: usize,
        offset: usize,
        first: u64,
        fraction: f64,
        span: f64,
        ends: [u64; 2],
        times: [f64; 2],
        values: &LayerBlock,
        buffer: &mut [f32],
        side: &mut [f32],
        wide: bool,
    ) {
        let Engine::Formant {
            bands,
            gains,
            from,
            to,
            vowel_cycles,
            breath,
            breath_band,
            onset_breath,
            chest,
            release_breath,
            lead,
            ..
        } = engine
        else {
            unreachable!("formant block requires a formant voice");
        };
        let onset_breath = *onset_breath;
        let chest = *chest;
        // S6f: as a note dies the tone gives way to breath (the
        // breath grows to `1 + release_breath` times, the tone sinks
        // to a quarter, as the release ends).
        let fading =
            if voice.envelope.stage == Stage::Release && *release_breath > 0.0 && !voice.linked {
                (1.0 - voice.envelope.output()).clamp(0.0, 1.0)
            } else {
                0.0
            };
        let dying = fading * *release_breath;
        let scale = voice.norm * (1.0 - RELEASE_TONE_SINK * fading);
        let chest_pole = (1.0 - libm::exp(-TAU * CHEST_HZ / SAMPLE_RATE_HZ)) as f32;
        // The vowel's place at the block's middle: a raised cosine
        // over the loop position, so it closes at the seam.
        // A leading voice's level evened for where its formants are now.
        let mut even = 1.0_f32;
        let mut other = None;
        let wide_bands = lead.band_width();
        let stir = |half: u64, formants: [f64; 3]| {
            if lead.stir <= 0.0 {
                return formants;
            }
            let middle = start + (offset + frames) as u64 / 2;
            let own = (1 << 16) + u64::from(voice.layer) * 8 + half * 2;
            let [a, b] = [0, 1].map(|band| {
                1.0 + lead.stir
                    * STIR[band]
                    * wander(own + band as u64, STIR_SAMPLES, middle, self.length)
            });
            [formants[0] * a, formants[1] * b, formants[2]]
        };
        let bands = if *vowel_cycles > 0 && from != to {
            let middle = start + (offset + frames) as u64 / 2;
            let turn = cycle_fraction(*vowel_cycles, middle, self.length) + voice.vowel_phase;
            let formants = formants_between(*from, *to, 0.5 - 0.5 * libm::cos(TAU * turn));
            if *lead == Lead::default() {
                formant_bands(formants, 1.0)
            } else {
                // The mouth opens, and the jaw follows the pitch.
                let closed = if lead.open_s > 0.0 && !voice.slid {
                    let since = 0.5 * (times[0] + times[1]) / SAMPLE_RATE_HZ;
                    CLOSED_SHARE * libm::exp(-since / lead.open_s)
                } else {
                    0.0
                };
                let formants = raise_formants(
                    formants_between(formants, CLOSED_VOWEL, closed),
                    voice.formant_floor,
                );
                if lead.even > 0.0 {
                    let pitch = voice.formant_floor / lead.floor;
                    let power = halves_power(
                        formants,
                        [lead.tract, wide_bands],
                        voice.formant_floor,
                        f64::from(chest),
                        pitch,
                    );
                    even = libm::pow((lead.least / power).min(1.0), 0.5 * lead.even) as f32;
                }
                if lead.tract > 0.0 {
                    let bands = raise_formants(
                        stir(1, formants.map(|hz| hz * lead.tract)),
                        voice.formant_floor,
                    );
                    other = Some(formant_bands(bands, wide_bands));
                }
                formant_bands(
                    raise_formants(stir(0, formants), voice.formant_floor),
                    wide_bands,
                )
            }
        } else {
            *bands
        };
        // S6d: more breath at the onset, dying away.
        let since = 0.5 * (times[0] + times[1]);
        let touch = 0.75 + 0.25 * voice.touch;
        let gains = [gains[0], gains[1] * touch, gains[2] * touch];
        let breath = (*breath * touch)
            * (1.0
                + (onset_breath * libm::exp(-since / (ONSET_BREATH_S * SAMPLE_RATE_HZ)) as f32)
                    .max(dying));
        let breath_band = *breath_band;
        let mut phases = [0.0_f32; MAX_PARTIALS];
        let mut increments = [0.0_f32; MAX_PARTIALS];
        let mut singer_gain = [0.0_f32; MAX_PARTIALS];
        let mut singer_step = [0.0_f32; MAX_PARTIALS];
        let played = (frames - offset) as f32;
        // A brightness motion can darken the glottal source. Blend in a
        // one-pole low pass continuously as brightness falls, with the
        // neutral path compiled without the filter and its state updates.
        let bright = (0.5 * f64::from(values.bright[0] + values.bright[1])).clamp(0.25, 1.0);
        let darkness = (1.0 - bright) as f32;
        let glottal_pole = if DARK {
            (1.0 - libm::exp(-TAU * 750.0 * bright / SAMPLE_RATE_HZ)) as f32
        } else {
            0.0
        };
        for oscillator in 0..voice.count {
            let (mut phase, mut advance) =
                self.phase_span(voice, oscillator, first, fraction, span, values.shape);
            let mut own = [1.0_f64; 2];
            let (from, to) = if lead.loose > 0.0 {
                // The block before ended where this one starts.
                let from = if voice.sung_to == ends[0] && times[0] > 0.0 {
                    voice.sung[oscillator]
                } else {
                    self.singer_at(voice, oscillator, ends[0], times[0])
                };
                let to = self.singer_at(voice, oscillator, ends[1], times[1]);
                voice.sung[oscillator] = to;
                own = [from[1], to[1]];
                (from[0], to[0])
            } else {
                self.extra_phase(voice, oscillator, ends, times)
            };
            phase += from;
            advance += to - from;
            phases[oscillator] = (phase - libm::floor(phase)) as f32;
            increments[oscillator] = (advance / span) as f32;
            // Each singer comes in after its entry and sways slowly.
            let sway = self.controls.chorus[(oscillator + 5) % MAX_PARTIALS];
            let gain = |side: usize| {
                let entered = ((times[side] - voice.entry[oscillator]) / SINGER_RAMP_SAMPLES)
                    .clamp(0.0, 1.0) as f32;
                let place = if side == 0 {
                    sway[0] + (sway[1] - sway[0]) * fraction
                } else {
                    sway[1]
                };
                let own = own[side] as f32 * (1.0 - SINGER_SWAY * (0.5 + 0.5 * place as f32));
                even * voice.amplitude[oscillator] * (entered * own)
            };
            singer_gain[oscillator] = gain(0);
            singer_step[oscillator] = (gain(1) - singer_gain[oscillator]) / played;
        }
        voice.sung_to = ends[1];
        let groups: [usize; MAX_PARTIALS / 4] =
            std::array::from_fn(|i| voice.count.saturating_sub(i * 4).min(4));
        let phase_groups = phases.as_chunks_mut::<4>().0;
        let increment_groups = increments.as_chunks::<4>().0;
        let gain_groups = singer_gain.as_chunks_mut::<4>().0;
        let step_groups = singer_step.as_chunks::<4>().0;
        let signs = voice.lean.map(|lean| 2.0 * lean - 1.0);
        let sign_groups = signs.as_chunks::<4>().0;
        // The voice's low pass: a strong note opens it, and it opens after
        // the onset and closes before the note is gone.
        let tilt_pole = if lead.tilt_hz > 0.0 {
            let opened = 1.0 - 0.6 * libm::exp(-since.max(0.0) / (TILT_OPEN_S * SAMPLE_RATE_HZ));
            let touch = f64::from(voice.touch);
            let hz = lead.tilt_hz
                * (0.25 + 0.75 * touch * touch)
                * opened
                * f64::from(1.0 - 0.7 * fading);
            Some((1.0 - libm::exp(-TAU * hz / SAMPLE_RATE_HZ)) as f32)
        } else {
            None
        };
        let mut second = other.map(|other| {
            let sizes = [1.0, lead.tract].map(|size| lead.scale * size);
            let [one, two] = sizes.map(singer_band);
            (
                BandBank::new(
                    [bands[0], bands[1], bands[2], one],
                    [
                        voice.filters[0],
                        voice.filters[1],
                        voice.filters[2],
                        voice.singer_filters[0],
                    ],
                ),
                BandBank::new(
                    [other[0], other[1], other[2], two],
                    [
                        voice.side_filters[0],
                        voice.side_filters[1],
                        voice.slide_filter,
                        voice.singer_filters[1],
                    ],
                ),
            )
        });
        let sung = [gains[0], gains[1], gains[2], lead.singer];
        let pulse = lead.pulse;
        let pulse_scale = pulse / (PULSE_USUAL * libm::sqrtf(voice.count.max(1) as f32));
        let [f0, f1, f2] = voice.filters;
        let [side_f1, mut side_f2] = voice.side_filters;
        let mut band_bank = BandBank::new(
            [bands[0], bands[1], bands[2], bands[0]],
            [f0, f1, f2, side_f1],
        );
        let side_f2_gain = 0.5 * gains[1];
        for frame in offset..frames {
            let mut sum = 0.0;
            let mut difference = 0.0;
            for group in 0..voice.count.div_ceil(4) {
                let phase = &mut phase_groups[group];
                let step = &increment_groups[group];
                let gain = &mut gain_groups[group];
                let gains_step = &step_groups[group];
                let sign = &sign_groups[group];
                let wave = formant_saws(*phase, *step);
                let wave: [f32; 4] = std::array::from_fn(|i| gain[i] * wave[i]);
                // Keep the original left-to-right floating-point sums.
                for i in 0..groups[group] {
                    sum += wave[i];
                    difference += sign[i] * wave[i];
                }
                *gain = std::array::from_fn(|i| gain[i] + gains_step[i]);
                *phase = std::array::from_fn(|i| {
                    let next = phase[i] + step[i];
                    if next >= 1.0 { next - 1.0 } else { next }
                });
            }
            let mut x = sum * scale;
            let mut leaning = difference * voice.norm;
            if DARK {
                for (memory, sample) in voice.glottal.iter_mut().zip([&mut x, &mut leaning]) {
                    *memory = flush(*memory + glottal_pole * (*sample - *memory));
                    *sample += darkness * (*memory - *sample);
                }
            }
            if let Some(pole) = tilt_pole {
                for (memory, sample) in voice.tilt.iter_mut().zip([&mut x, &mut leaning]) {
                    *memory = flush(*memory + pole * (*sample - *memory));
                    *sample = *memory;
                }
            }
            // The larger mouths' chests ring with the voice, not the breath.
            let tone = x;
            let mut out = 0.0;
            if pulse > 0.0 {
                // The breath comes as the throats open, on each side its own.
                let breath = breath
                    * (1.0 - pulse + (pulse_scale * sum.abs()).min(pulse * BREATH_PULSE_MOST));
                let one = voice
                    .color
                    .tick(NoiseColor::Pink, voice.rng.next_signed_f32());
                let two = voice
                    .slide_color
                    .tick(NoiseColor::Pink, voice.slide_rng.next_signed_f32());
                x += breath * 0.5 * (one + two);
                leaning += breath * 0.5 * (one - two);
                out += BREATH_HIGH_SHARE * breath * voice.noise_filter.band(&breath_band, one);
            } else if breath > 0.0 {
                let noise = voice
                    .color
                    .tick(NoiseColor::Pink, voice.rng.next_signed_f32());
                x += breath * noise;
                out += BREATH_HIGH_SHARE * breath * voice.noise_filter.band(&breath_band, noise);
            }
            if let Some((left, right)) = &mut second {
                // Each half of the choir through its own mouths.
                let (one, two) = (
                    left.band([0.5 * (x + leaning); 4]),
                    right.band([0.5 * (x - leaning); 4]),
                );
                let mouths = |bands: [f32; 4]| {
                    sung[0] * bands[0]
                        + sung[1] * bands[1]
                        + sung[2] * bands[2]
                        + sung[3] * bands[3]
                };
                let (one, two) = (mouths(one), mouths(two));
                side[frame] = one - two;
                out += one + two;
            } else {
                let filtered = band_bank.band([x, x, x, leaning]);
                if wide {
                    side[frame] =
                        gains[0] * filtered[3] + side_f2_gain * side_f2.band(&bands[1], leaning);
                }
                out += gains[0] * filtered[0];
                out += gains[1] * filtered[1];
                out += gains[2] * filtered[2];
            }
            if chest > 0.0 {
                let sung = if other.is_some() { tone } else { x };
                voice.last = flush(voice.last + chest_pole * (sung - voice.last));
                out += chest * voice.last;
            }
            buffer[frame] = out;
        }
        if let Some((left, right)) = second {
            let ([a, b, c, one], [d, e, f, two]) = (left.states(), right.states());
            voice.filters = [a, b, c];
            voice.side_filters = [d, e];
            voice.slide_filter = f;
            voice.singer_filters = [one, two];
            return;
        }
        let [f0, f1, f2, side_filter] = band_bank.states();
        voice.filters = [f0, f1, f2];
        if wide {
            voice.side_filters = [side_filter, side_f2];
        }
    }

    /// S6h: an FM piano's block (its oscillators' phases, then
    /// [`fm_piano`]), out of [`Self::render_voice`]: `first` is the first
    /// played sample, `place` its share of the block and the samples played.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn fm_piano_block(
        &self,
        voice: &mut Voice,
        first: u64,
        place: [f64; 2],
        values: &LayerBlock,
        out: &mut [f32],
        side: &mut [f32],
        wide: bool,
    ) {
        let [fraction, span] = place;
        let spans = [0, 1, 2].map(|oscillator| {
            self.phase_span(voice, oscillator, first, fraction, span, values.shape)
        });
        let bright = 0.5 * (values.bright[0] + values.bright[1]);
        fm_piano(voice, &spans, span, bright, out, side, wide);
    }

    /// S6g: a sawari string's sympathetic strings (Karplus loops at the
    /// tonic and the fifth, [`SYMPATHETIC_HZ`]) that the note set ringing;
    /// `share` of them joins it (`out`).
    #[inline(never)]
    fn ring_sympathetic(&mut self, voice: &mut Voice, slot: usize, share: f32, out: &mut [f32]) {
        let lines =
            &mut self.sympathetic[slot * 2 * SYMPATHETIC_LINE..(slot + 1) * 2 * SYMPATHETIC_LINE];
        for sample in out {
            let write = voice.sympathetic_write;
            let mut ring = 0.0;
            for string in 0..2 {
                let (whole, fraction) = voice.sympathetic_delay[string];
                if whole == 0 {
                    continue;
                }
                let line = &mut lines[string * SYMPATHETIC_LINE..(string + 1) * SYMPATHETIC_LINE];
                let read = (write + 2 * SYMPATHETIC_LINE - whole) % SYMPATHETIC_LINE;
                let before = (read + SYMPATHETIC_LINE - 1) % SYMPATHETIC_LINE;
                let delayed = line[read] + fraction * (line[before] - line[read]);
                let filtered = 0.5 * (delayed + voice.sympathetic_last[string]);
                voice.sympathetic_last[string] = delayed;
                line[write] = flush(SYMPATHETIC_LOSS * filtered);
                ring += delayed;
            }
            voice.sympathetic_write = (write + 1) % SYMPATHETIC_LINE;
            *sample += share * ring;
        }
    }

    fn render_noise_layers(&mut self, start: u64, frames: usize) {
        let inverse = 1.0 / frames as f32;
        for (index, layer) in self.layers.iter().enumerate() {
            let Some((color, mut coefficients, _, [low, high], _)) = layer.noise else {
                continue;
            };
            let values = self.layer_block[index];
            // A brightness motion moves the band (S6d: wind).
            if values.bright != [1.0; 2] {
                let bright = f64::from(0.5 * (values.bright[0] + values.bright[1])).max(0.05);
                coefficients = SvfCoefficients::band(low * bright, high * bright);
            }
            let send = layer.send;
            let [[left0, right0], [left1, right1]] = values.gain;
            let mut noise = SplitMix64::from_parts(&[u64::from(layer.id), start]);
            let (colour, filter) = &mut self.noise_filters[index];
            // S6e: a wide noise layer has a second stream (its two groups
            // are the streams at 1/√2 each).
            let voice = &self.voices_table[layer.voice];
            let wide = voice.width > 0.0;
            let [middle, lean] = voice.width_gains;
            let half = std::f32::consts::FRAC_1_SQRT_2;
            let mut other = SplitMix64::from_parts(&[u64::from(layer.id), start, 1]);
            let (other_colour, other_filter) = &mut self.noise_filters_side[index];
            // S6f: the voice's rumble and bubbles (born from the position).
            let (low, bubbles, churn, swells) = match &voice.engine {
                Engine::Noise {
                    low,
                    bubbles,
                    churn,
                    swells,
                    ..
                } => (*low, *bubbles, *churn, *swells),
                _ => (None, None, None, None),
            };
            // S6h: each stream's swells over the block (the sea's ground).
            let swelled = swells.map(|swells| {
                [0, 1].map(|side| {
                    let from = swells_at(&swells, layer.id, side, start, self.length);
                    let to = swells_at(&swells, layer.id, side, start + frames as u64, self.length);
                    (from, (to - from) * inverse)
                })
            });
            let [(mut swell, swell_step), (mut swell_side, swell_side_step)] =
                swelled.unwrap_or([(1.0, 0.0); 2]);
            let (low_colour, low_filter) = &mut self.noise_low[index];
            let (low_colour_side, low_filter_side) = &mut self.noise_low_side[index];
            // S6g: the level's churn over the block.
            let churned = churn.map(|churn| {
                [
                    churn_at(&churn, layer.id, start, self.length),
                    churn_at(&churn, layer.id, start + frames as u64, self.length),
                ]
            });
            let churn_step = churned.map_or(0.0, |[from, to]| (to - from) * inverse);
            let mut churn_level = churned.map_or(1.0, |[from, _]| from);
            let pool = &mut self.bubbles[index];
            if let Some(spec) = &bubbles {
                let mut draw = SplitMix64::from_parts(&[u64::from(layer.id), start, 3]);
                pool.plan(spec, &mut draw, frames);
            }
            for frame in 0..frames {
                let white = noise.next_signed_f32();
                let coloured = colour.tick(color, white);
                let sample = filter.band(&coefficients, coloured) * swell;
                let mut centre = 0.0;
                let mut leaning = 0.0;
                let mut low_first = 0.0;
                if let Some(low) = &low {
                    let brown = low_colour.tick(NoiseColor::Brown, white);
                    low_first = low.level * low_filter.band(&low.filter, brown) * swell;
                    if !wide {
                        centre += low_first;
                    }
                }
                if let Some(spec) = &bubbles {
                    let (sum, lean) = pool.tick(frame);
                    centre += spec.level * sum;
                    leaning += spec.level * lean;
                }
                let (sample_left, sample_right) = if wide {
                    let other_white = other.next_signed_f32();
                    let second = other_filter
                        .band(&coefficients, other_colour.tick(color, other_white))
                        * swell_side;
                    // S6g: the rumble differs left and right too.
                    if let Some(low) = &low {
                        let brown = low_colour_side.tick(NoiseColor::Brown, other_white);
                        let low_second =
                            low.level * low_filter_side.band(&low.filter, brown) * swell_side;
                        centre += half * (low_first + low_second);
                        leaning += half * (low_first - low_second);
                    }
                    let (sum, difference) = (
                        middle * (half * (sample + second) + centre),
                        lean * (half * (sample - second) + leaning),
                    );
                    (sum + difference, sum - difference)
                } else {
                    (sample + centre, sample + centre)
                };
                let t = frame as f32 * inverse;
                let (sample_left, sample_right) =
                    (sample_left * churn_level, sample_right * churn_level);
                churn_level += churn_step;
                swell += swell_step;
                swell_side += swell_side_step;
                let left = sample_left * (left0 + (left1 - left0) * t);
                let right = sample_right * (right0 + (right1 - right0) * t);
                self.dry[0][frame] += left;
                self.dry[1][frame] += right;
                self.wet[0][frame] += left * send;
                self.wet[1][frame] += right * send;
            }
        }
    }

    fn render_shepard_layers(&mut self, start: u64, frames: usize) {
        const PAN_DEPTH: f64 = 0.35;
        let length = self.length;
        let inverse = 1.0 / frames as f32;
        for (index, layer) in self.layers.iter().enumerate() {
            let Some(shepard) = layer.shepard else {
                continue;
            };
            let values = self.layer_block[index];
            if values.gain == [[0.0; 2]; 2] {
                continue;
            }
            let buffer = &mut self.buffer[..frames];
            buffer.fill(0.0);
            let side = &mut self.side[..frames];
            side.fill(0.0);
            let norm = shepard.norm / (1.0 + PAN_DEPTH);
            let travel = shepard.cycles as f64 * frames as f64 / length as f64;
            let u = cycle_fraction(shepard.cycles, start, length);
            let end = start + frames as u64;
            // S6d: each component's slow swell and drift, at the block's ends.
            let swing = |cycles: u64, phase: f64, position: u64| {
                libm::sin(TAU * (cycle_fraction(cycles, position, length) + phase))
            };
            for (component, harmonic) in (0..shepard.octaves)
                .flat_map(|component| (0..shepard.harmonic_count).map(move |h| (component, h)))
            {
                let (multiple, strength) = shepard.harmonics[harmonic];
                let (x0, x1) = if shepard.rising {
                    let x0 = f64::from(component) + u;
                    (x0, x0 + travel)
                } else {
                    let x0 = f64::from(component) + 1.0 - u;
                    (x0, x0 - travel)
                };
                let mut w0 = strength * shepard_weight(&shepard, x0, multiple);
                let mut w1 = strength * shepard_weight(&shepard, x1, multiple);
                if w0 <= 0.0 && w1 <= 0.0 {
                    continue;
                }
                let hz0 = multiple * shepard.base_hz * libm::exp2(x0);
                let hz1 = multiple * shepard.base_hz * libm::exp2(x1);
                if let Some(vowel) = &shepard.vowel {
                    w0 *= vowel_weight(vowel, hz0);
                    w1 *= vowel_weight(vowel, hz1);
                }
                let slot = component as usize % MAX_PARTIALS;
                if shepard.tremble > 0.0 {
                    let (cycles, phase) = (
                        CHORUS_CYCLES[(slot + 3) % MAX_PARTIALS],
                        CHORUS_PHASES[(slot + 3) % MAX_PARTIALS],
                    );
                    w0 *= 1.0 - shepard.tremble * (0.5 + 0.5 * swing(cycles, phase, start));
                    w1 *= 1.0 - shepard.tremble * (0.5 + 0.5 * swing(cycles, phase, end));
                }
                let sign = if shepard.rising { multiple } else { -multiple };
                let mut phase0 = sign * shepard.phase_scale * libm::exp2(x0);
                let mut phase1 = sign * shepard.phase_scale * libm::exp2(x1);
                if shepard.drift_cents > 0.0 {
                    let (cycles, phase) = (
                        CHORUS_CYCLES[(slot + 9) % MAX_PARTIALS],
                        CHORUS_PHASES[(slot + 9) % MAX_PARTIALS],
                    );
                    phase0 += drift_cycles(shepard.drift_cents, hz0, cycles, length)
                        * swing(cycles, phase, start);
                    phase1 += drift_cycles(shepard.drift_cents, hz1, cycles, length)
                        * swing(cycles, phase, end);
                }
                let phase = phase0 - libm::floor(phase0);
                let omega = TAU * (phase1 - phase0) / frames as f64;
                let mut y1 = libm::sin(TAU * phase) as f32;
                let mut y0 = libm::sin(TAU * phase - omega) as f32;
                let coefficient = (2.0 * libm::cos(omega)) as f32;
                let [pan0, pan1] = [x0, x1].map(|x| PAN_DEPTH * libm::cos(0.5 * TAU * x));
                let a0 = (w0 * norm) as f32;
                let step = ((w1 - w0) * norm) as f32 * inverse;
                let side0 = (w0 * pan0 * norm) as f32;
                let side_step = ((w1 * pan1 - w0 * pan0) * norm) as f32 * inverse;
                // Interpolate the weighted pan, so each channel stays
                // within the unpanned amplitude bound at both endpoints.
                for (frame, (sample, lean)) in buffer.iter_mut().zip(side.iter_mut()).enumerate() {
                    let frame = frame as f32;
                    *sample += (a0 + step * frame) * y1;
                    *lean += (side0 + side_step * frame) * y1;
                    let next = coefficient * y1 - y0;
                    y0 = y1;
                    y1 = next;
                }
            }
            let [[left0, right0], [left1, right1]] = values.gain;
            let send = layer.send;
            for (frame, (&sample, &lean)) in buffer.iter().zip(side.iter()).enumerate() {
                let t = frame as f32 * inverse;
                let left = (sample - lean) * (left0 + (left1 - left0) * t);
                let right = (sample + lean) * (right0 + (right1 - right0) * t);
                self.dry[0][frame] += left;
                self.dry[1][frame] += right;
                self.wet[0][frame] += left * send;
                self.wet[1][frame] += right * send;
            }
        }
    }
}

/// The slide from the note `cents` away, as a scoop whose depth is that
/// note's pitch (exact at the onset).
fn set_slide(voice: &mut Voice, slots: usize, cents: f32, portamento_s: f64, length: u64) {
    voice.scoop_tau = portamento_s * SAMPLE_RATE_HZ;
    let ratio = libm::exp2(f64::from(cents) / 1200.0);
    for slot in 0..slots {
        let hz = voice.cycles[slot] as f64 * SAMPLE_RATE_HZ / length as f64;
        voice.scoop_cycles[slot] = hz * (1.0 - ratio) * portamento_s;
    }
}

/// A note's release: its voice's, or its legato.
fn note_release(voice: &PreparedVoice, linked: bool) -> u32 {
    match voice.legato {
        Some(legato) if linked => legato,
        _ => voice.envelope.release,
    }
}

/// How much a seek renders before its target (samples): until the room, the
/// choir's hall and the tape's echoes have fallen by [`SEEK_FALL_DB`], at
/// least [`SEEK_WARM_SAMPLES`].
fn seek_warm(space: &Space, choir: bool) -> u64 {
    let hall = if choir { HALL_TIME_S } else { 0.0 };
    let rooms = reverb_time_s(space.absorb_milli).max(hall) * SEEK_FALL_DB / 60.0;
    let echoes = space.delay.as_ref().map_or(0.0, |tape| {
        let fall = -20.0 * libm::log10(f64::from(tape.feedback_milli.max(1)) / 1000.0);
        f64::from(tape.time_samples) / SAMPLE_RATE_HZ * (1.0 + SEEK_FALL_DB / fall)
    });
    SEEK_WARM_SAMPLES.max((rooms.max(echoes) * SAMPLE_RATE_HZ) as u64)
}

/// How long a note of the schedule sounds on after its end.
fn event_release(event: &Scheduled, layer: &PreparedLayer, voice: &PreparedVoice) -> u64 {
    u64::from(if event.grain {
        grain_envelope(voice, event.dur).release
    } else if layer.reverse {
        REVERSE_RELEASE_SAMPLES
    } else {
        note_release(voice, event.linked)
    })
}

/// A voice's sway at a loop position: the factors of its two channels.
fn sway_at([depth, rate]: [f64; 2], position: u64, length: u64) -> [f32; 2] {
    let cycles = (libm::round(rate * length as f64 / SAMPLE_RATE_HZ) as u64).max(1);
    let lean = depth * libm::sin(TAU * cycle_fraction(cycles, position, length));
    [libm::sqrt(1.0 + lean) as f32, libm::sqrt(1.0 - lean) as f32]
}

/// A smooth walk by chance in [-1, 1], periodic in the loop: a value every
/// `spacing` samples or so, joined by a quadratic spline.
fn wander(stream: u64, spacing: f64, position: u64, length: u64) -> f64 {
    let count = (libm::round(length as f64 / spacing) as u64).max(3);
    // At most length² (a loop is far under 2³² samples).
    let place = count * position;
    let (knot, t) = (place / length, (place % length) as f64 / length as f64);
    let value = |after: u64| {
        let knot = (knot + after) % count;
        f64::from(SplitMix64::new((stream << 40) ^ knot).next_signed_f32())
    };
    0.5 * (1.0 - t) * (1.0 - t) * value(0) + (0.5 + t - t * t) * value(1) + 0.5 * t * t * value(2)
}

/// Each oscillator's vibrato (S6d): two swings of whole cycles a loop, the
/// second slower and smaller, whose phase depths give `cents` of pitch.
fn set_vibrato(voice: &mut Voice, slots: usize, cents: f64, length: u64) {
    if cents <= 0.0 {
        return;
    }
    for slot in 0..slots.min(MAX_PARTIALS) {
        let hz = voice.cycles[slot] as f64 * SAMPLE_RATE_HZ / length as f64;
        let whole = |rate: f64| (libm::round(rate * length as f64 / SAMPLE_RATE_HZ) as u64).max(1);
        let cycles = [whole(VIBRATO_HZ[slot]), whole(VIBRATO_SLOW_HZ[slot])];
        voice.vibrato_cycles[slot] = cycles;
        voice.vibrato_depth[slot] = [
            drift_cycles(cents, hz, cycles[0], length),
            VIBRATO_SLOW_SHARE * drift_cycles(cents, hz, cycles[1], length),
        ];
    }
}

/// A grain's envelope (S6d): a struck or plucked voice keeps its own
/// attack and decay and rings for at most [`GRAIN_RING`] times the grain
/// after it (no swell, which made a cloud of plucks sound like an
/// accordion); a held voice swells over the grain and fades as long.
fn grain_envelope(voice: &PreparedVoice, dur: u64) -> EnvelopeSamples {
    let half = u32::try_from(dur.max(1)).unwrap_or(u32::MAX);
    if voice.sustains() {
        EnvelopeSamples {
            attack: half,
            decay: None,
            sustain_milli: 1000,
            release: half,
        }
    } else {
        EnvelopeSamples {
            release: voice
                .envelope
                .release
                .min(u32::try_from(GRAIN_RING * dur.max(1)).unwrap_or(u32::MAX)),
            ..voice.envelope
        }
    }
}

/// A burst of pink band noise at the strike, dying away.
fn strike_noise(voice: &mut Voice, strike: &crate::voice::Strike, out: &mut [f32]) {
    if voice.noise_level <= 0.0 {
        return;
    }
    for sample in out {
        let coloured = voice
            .color
            .tick(NoiseColor::Pink, voice.rng.next_signed_f32());
        *sample += voice.noise_filter.band(&strike.filter, coloured) * voice.noise_level;
        voice.noise_level = flush(voice.noise_level * voice.noise_decay);
    }
}

/// How fast a stick's burst stands up (a share a sample: about 1.5 ms).
const TAP_RISE: f32 = 0.014;

/// A stick's short burst ([`crate::voice::Engine::Modal`]'s `tap`).
fn tap_noise(voice: &mut Voice, tap: &crate::voice::Strike, out: &mut [f32]) {
    if voice.slide_level <= 0.0 {
        return;
    }
    for sample in out {
        let coloured = voice
            .slide_color
            .tick(NoiseColor::Pink, voice.slide_rng.next_signed_f32());
        // The stick gives a little: no click at the first sample.
        voice.tap_open += TAP_RISE * (1.0 - voice.tap_open);
        *sample +=
            voice.slide_filter.band(&tap.filter, coloured) * (voice.slide_level * voice.tap_open);
        voice.slide_level = flush(voice.slide_level * voice.tap_decay);
    }
}

/// The PolyBLEP correction near a wrap of the phase `t` (cycles), step `dt`.
#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// A band-limited saw at phase `t`.
#[inline]
fn saw(t: f32, dt: f32) -> f32 {
    2.0 * t - 1.0 - blep(t, dt)
}

/// Evaluate four independent formant oscillators. The divisions are needed
/// only when a phase is near a wrap. Each corrected lane uses the same
/// arithmetic as `blep`.
#[inline]
fn formant_saws(phase: [f32; 4], step: [f32; 4]) -> [f32; 4] {
    let naive = phase.map(|p| 2.0 * p - 1.0);
    let lower: [bool; 4] = std::array::from_fn(|i| phase[i] < step[i]);
    let upper: [bool; 4] = std::array::from_fn(|i| phase[i] > 1.0 - step[i]);
    if lower.into_iter().zip(upper).all(|(l, u)| !(l | u)) {
        return naive;
    }
    let x: [f32; 4] = std::array::from_fn(|i| {
        let numerator = if lower[i] { phase[i] } else { phase[i] - 1.0 };
        numerator / step[i]
    });
    std::array::from_fn(|i| {
        let x = x[i];
        let correction = if lower[i] {
            x + x - x * x - 1.0
        } else if upper[i] {
            x * x + x + x + 1.0
        } else {
            0.0
        };
        naive[i] - correction
    })
}

/// A band-limited square at phase `t`.
#[inline]
fn square_wave(t: f32, dt: f32) -> f32 {
    let naive = if t < 0.5 { 1.0 } else { -1.0 };
    let half = if t >= 0.5 { t - 0.5 } else { t + 0.5 };
    naive + blep(t, dt) - blep(half, dt)
}

/// Detunes spread evenly over ±`cents` across `count` oscillators.
fn spread(cents: f64, index: usize, count: usize) -> f64 {
    if count < 2 {
        return 0.0;
    }
    cents * (2.0 * index as f64 / (count - 1) as f64 - 1.0)
}

/// Keep the centre pitch of a section while spacing its bows unevenly.
fn bow_spread(cents: f64, index: usize, count: usize) -> f64 {
    let offsets: &[f64] = match count {
        1 => &[0.0],
        2 => &[-1.0, 1.0],
        3 => &[-1.0, 0.12, 0.88],
        4 => &[-1.0, -0.29, 0.29, 1.0],
        5 => &[-1.0, -0.45, -0.03, 0.48, 1.0],
        6 => &[-1.0, -0.61, -0.18, 0.18, 0.61, 1.0],
        7 => &[-1.0, -0.68, -0.29, 0.0, 0.29, 0.68, 1.0],
        8 => &[-1.0, -0.76, -0.39, -0.11, 0.11, 0.39, 0.76, 1.0],
        _ => unreachable!("subtractive oscillator count must be in 1..=8"),
    };
    cents * offsets[index]
}

/// 12 dB an octave above [`VOICE_CEILING_HZ`].
fn ceiling_rolloff(hz: f64) -> f64 {
    let ratio = hz / VOICE_CEILING_HZ;
    1.0 / libm::sqrt(1.0 + ratio * ratio * ratio * ratio)
}

/// The share of a partial at `hz` the layer's notches leave.
fn notch_factor(layer: &PreparedLayer, hz: f64) -> f64 {
    if layer.notches.is_empty() {
        return 1.0;
    }
    let mut factor = 1.0;
    let cents = 1200.0 * libm::log2(hz);
    for &(class, cut) in &layer.notches {
        let difference = (cents - class).rem_euclid(1200.0);
        let distance = difference.min(1200.0 - difference);
        if distance < NOTCH_HALF_WIDTH_CENTS {
            let bell =
                0.5 * (1.0 + libm::cos(std::f64::consts::PI * distance / NOTCH_HALF_WIDTH_CENTS));
            factor *= 1.0 - cut * bell;
        }
    }
    factor
}

/// The Shepard weight of a component's harmonic `multiple` at octave
/// position `x`: a bell around the centre, times sin² over the span (0 at
/// both ends, so a component enters and leaves at silence), rolled off
/// above the voice ceiling.
fn shepard_weight(shepard: &ShepardLayer, x: f64, multiple: f64) -> f64 {
    let octaves = f64::from(shepard.octaves);
    if x <= 0.0 || x >= octaves {
        return 0.0;
    }
    let hz = multiple * shepard.base_hz * libm::exp2(x);
    if hz > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ {
        return 0.0;
    }
    let edge = libm::sin(std::f64::consts::PI * x / octaves);
    let distance = (x - shepard.center) / shepard.width.max(0.1);
    edge * edge * libm::exp(-0.5 * distance * distance) * ceiling_rolloff(hz)
}

/// The sum over a component's harmonics of [`shepard_weight`] × strength
/// (the bell found once for them all).
fn shepard_component_weight(shepard: &ShepardLayer, x: f64) -> f64 {
    let octaves = f64::from(shepard.octaves);
    if x <= 0.0 || x >= octaves {
        return 0.0;
    }
    let edge = libm::sin(std::f64::consts::PI * x / octaves);
    let distance = (x - shepard.center) / shepard.width.max(0.1);
    let bell = edge * edge * libm::exp(-0.5 * distance * distance);
    let fundamental = shepard.base_hz * libm::exp2(x);
    shepard.harmonics[..shepard.harmonic_count]
        .iter()
        .map(|&(multiple, strength)| {
            let hz = multiple * fundamental;
            if hz > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ {
                0.0
            } else {
                strength * (bell * ceiling_rolloff(hz))
            }
        })
        .sum()
}

/// The phase depth (cycles) of a slow drift of `cents` at `cycles` a loop.
fn drift_cycles(cents: f64, hz: f64, cycles: u64, length: u64) -> f64 {
    if cents <= 0.0 {
        return 0.0;
    }
    let swing = hz * (libm::exp2(cents / 1200.0) - 1.0);
    let rate = cycles as f64 * SAMPLE_RATE_HZ / length as f64;
    swing / (TAU * rate)
}

/// The glide's Hz for an oscillator: `hz` adjusted so the glide adds a whole
/// number of cycles over the loop (`hz · E(L) / fs` rounded), so the phase
/// closes at the seam.
fn whole_glide(hz: f64, total: f64) -> f64 {
    let cycles = hz * total / SAMPLE_RATE_HZ;
    if cycles.abs() < 1e-9 {
        return 0.0;
    }
    hz * libm::round(cycles) / cycles
}

/// The steady turn of the loop (for files): the first turn is discarded, so
/// the tails of the loop's end are heard at its head and the result loops
/// without a seam.
pub fn render_steady_cycle(onpu: &Onpu) -> Result<Vec<f32>, SynthError> {
    let mut synth = Synth::new(onpu)?;
    let frames = synth.cycle_length() as usize;
    let mut out = vec![0.0; 2 * frames];
    synth.render(&mut out);
    synth.render(&mut out);
    Ok(out)
}

fn prepare_swell(onpu: &Onpu) -> Result<Vec<(f64, f64)>, SynthError> {
    let length = onpu.cycle.length_samples as f64;
    let swell = &onpu.swell;
    if swell.is_empty() {
        return Ok(vec![(0.0, 1.0), (length, 1.0)]);
    }
    let first = &swell[0];
    let last = &swell[swell.len() - 1];
    if first.at_milli != 0
        || last.at_milli != 1000
        || first.gain_milli != last.gain_milli
        || swell
            .windows(2)
            .any(|pair| pair[0].at_milli > pair[1].at_milli)
        || swell.iter().any(|point| point.gain_milli > 1000)
    {
        return Err(invalid("swell"));
    }
    Ok(swell
        .iter()
        .map(|point| {
            (
                length * f64::from(point.at_milli) / 1000.0,
                f64::from(point.gain_milli) / 1000.0,
            )
        })
        .collect())
}

fn swell_at(points: &[(f64, f64)], position: u64, length: u64) -> f64 {
    let position = position.min(length) as f64;
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if position <= to.0 {
            if to.0 <= from.0 {
                return to.1;
            }
            return from.1 + (to.1 - from.1) * (position - from.0) / (to.0 - from.0);
        }
    }
    points.last().map_or(1.0, |point| point.1)
}

fn prepare_layer(
    layer: &Layer,
    voice_index: usize,
    voice: &PreparedVoice,
    length: u64,
    tonic_hz: f64,
    degree_cents: &dyn Fn(i64) -> i64,
) -> Result<PreparedLayer, SynthError> {
    let [enter, leave] = layer.window;
    if enter > length || leave > length || layer.cycles_per_loop == 0 {
        return Err(invalid(format!("window of layer {}", layer.id)));
    }
    if !(-12_000..=0).contains(&layer.gain_cdb) || !(-1000..=1000).contains(&layer.pan_milli) {
        return Err(invalid(format!("gain or pan of layer {}", layer.id)));
    }
    if layer.notches.len() > MAX_NOTCHES
        || layer
            .notches
            .iter()
            .any(|notch| !(-6000..=0).contains(&notch.depth_cdb))
    {
        return Err(invalid(format!("notches of layer {}", layer.id)));
    }
    let motion = match &layer.motion {
        Some(motion) => {
            if motion.cycles_per_loop == 0 || motion.depth_milli > 1000 {
                return Err(invalid(format!("motion of layer {}", layer.id)));
            }
            Some(ShapeMotion {
                target: motion.target,
                shape: motion.shape,
                depth: if motion.target == MotionTarget::Pitch {
                    f64::from(motion.depth_cents_x100) / 100.0
                } else {
                    f64::from(motion.depth_milli) / 1000.0
                },
                cycles: u64::from(motion.cycles_per_loop),
                phase: f64::from(motion.phase_milli % 1000) / 1000.0,
            })
        }
        None => None,
    };
    let mut noise = None;
    let mut shepard = None;
    match &layer.procedural {
        Some(Procedural::Noise {
            band_low_hz,
            band_high_hz,
        }) => {
            let color = match voice.engine {
                Engine::Noise { color, .. } => color,
                _ => NoiseColor::Pink,
            };
            let (low, high) = (f64::from(*band_low_hz), f64::from(*band_high_hz));
            let filter = SvfCoefficients::band(low, high);
            // The largest output over the band's move (S6d), from five
            // places of a brightness motion.
            let reach = match motion {
                Some(motion) if motion.target == MotionTarget::Brightness => motion.depth,
                _ => 0.0,
            };
            let l1 = (0..5)
                .map(|step| {
                    let bright = (1.0 + reach * (f64::from(step) / 2.0 - 1.0)).max(0.05);
                    if step == 2 {
                        colored_band_l1(color, &filter)
                    } else if reach > 0.0 {
                        colored_band_l1(color, &SvfCoefficients::band(low * bright, high * bright))
                    } else {
                        0.0
                    }
                })
                .fold(0.0, f64::max);
            // Its usual peak, for the estimated peak (S6d); both with the
            // width's lean (S6e).
            let mut typical = colored_band_typical(color, |band, x| band.band(&filter, x));
            // S6f: the voice's rumble and bubbles sound with the band.
            let mut l1 = l1;
            if let Engine::Noise { low, bubbles, .. } = &voice.engine {
                let low_typical = low.map_or(0.0, |low| f64::from(low.level) * low.typical);
                let bubbles_typical = bubbles.map_or(0.0, |bubbles| bubbles.typical);
                typical = libm::sqrt(
                    typical * typical
                        + low_typical * low_typical
                        + bubbles_typical * bubbles_typical,
                );
                l1 += low.map_or(0.0, |low| f64::from(low.level) * low.l1)
                    + bubbles.map_or(0.0, |bubbles| {
                        f64::from(bubbles.level) * crate::voice::BUBBLE_POOL as f64
                    });
            }
            noise = Some((
                color,
                filter,
                l1 * voice.width_bound,
                [low, high],
                typical * voice.width_bound,
            ));
        }
        Some(Procedural::Shepard {
            rising,
            octaves,
            cycles_per_loop,
            center_octave_x100,
            base_millihz,
        }) => {
            if *cycles_per_loop == 0 || !(1..=10).contains(octaves) || *base_millihz < 1000 {
                return Err(invalid(format!("Shepard layer {}", layer.id)));
            }
            let cycles = u64::from(*cycles_per_loop);
            let base_hz = f64::from(*base_millihz) / 1000.0;
            let mut harmonics = [(0.0, 0.0); MAX_SHEPARD_HARMONICS];
            harmonics[0] = (1.0, 1.0);
            let (harmonics, harmonic_count) = voice.shepard.map_or((harmonics, 1), |shepard| {
                (shepard.harmonics, shepard.harmonic_count)
            });
            let (vowel, drift_cents, tremble) = voice.shepard.map_or((None, 0.0, 0.0), |shepard| {
                (shepard.vowel, shepard.drift_cents, shepard.tremble)
            });
            let mut glide = ShepardLayer {
                octaves: u32::from(*octaves),
                rising: *rising,
                cycles,
                base_hz,
                center: f64::from(*center_octave_x100) / 100.0,
                width: voice.shepard.map_or(2.0, |shepard| shepard.width),
                phase_scale: base_hz * length as f64
                    / (SAMPLE_RATE_HZ * cycles as f64 * std::f64::consts::LN_2),
                harmonics,
                harmonic_count,
                norm: 1.0,
                vowel,
                drift_cents,
                tremble,
            };
            // The largest sum of the weights over a turn of u.
            let largest = (0..1024)
                .map(|step| {
                    let u = f64::from(step) / 1024.0;
                    (0..glide.octaves)
                        .map(|k| shepard_component_weight(&glide, f64::from(k) + u))
                        .sum::<f64>()
                })
                .fold(0.0, f64::max);
            glide.norm = if largest > 0.0 {
                0.99 * SHEPARD_LEVEL / largest
            } else {
                0.0
            };
            shepard = Some(glide);
        }
        // Grain layers are expanded into notes; see `Synth::with_voices`.
        Some(Procedural::Grain { .. }) | None => {}
    }
    let notches = layer
        .notches
        .iter()
        .map(|notch| {
            (
                1200.0 * libm::log2(tonic_hz)
                    + degree_cents(i64::from(notch.degree)) as f64 / 100.0,
                1.0 - libm::exp(f64::from(notch.depth_cdb) / 2000.0 * libm::log(10.0)),
            )
        })
        .collect();
    let ground = layer.origin.rule.starts_with("ground.");
    if layer.send_milli > 1000 || layer.duck_milli > 1000 {
        return Err(invalid(format!("send or duck of layer {}", layer.id)));
    }
    Ok(PreparedLayer {
        id: layer.id,
        voice: voice_index,
        gain: libm::exp(f64::from(layer.gain_cdb) / 2000.0 * libm::log(10.0)) * voice.trim,
        pan: f64::from(layer.pan_milli) / 1000.0,
        max_velocity: 0.0,
        window_enter: enter,
        window_length: (leave + length - enter) % length,
        window_fade: u64::from(layer.window_fade_samples),
        motion,
        delayed: !ground && noise.is_none() && shepard.is_none(),
        ground,
        send: voice.reverb * f32::from(layer.send_milli) / 1000.0,
        duck: f64::from(layer.duck_milli) / 1000.0,
        noise,
        shepard,
        reverse: layer.reverse_attack,
        notches,
    })
}

/// A voice's shares of the choir's hall and doubling.
fn choir_sends(engine: &Engine) -> [f32; 2] {
    match engine {
        Engine::Formant { lead, .. } => [lead.hall, lead.crowd],
        _ => [0.0; 2],
    }
}

fn touch_cutoff(touch: f32) -> f64 {
    0.65 + 0.35 * f64::from(touch)
}

/// Equal-power pan; −1 is left.
fn equal_power(pan: f64) -> [f64; 2] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f64::consts::FRAC_PI_4;
    [libm::cos(angle), libm::sin(angle)]
}

/// The largest output of a procedural layer (noise, Shepard) before its
/// gain, or `None` for a layer of notes.
fn procedural_level(layer: &PreparedLayer) -> Option<f64> {
    match (&layer.noise, &layer.shepard) {
        (Some((_, _, l1, _, _)), _) => Some(*l1),
        (None, Some(_)) => Some(SHEPARD_LEVEL),
        (None, None) => None,
    }
}

fn pan_bound(layer: &PreparedLayer) -> [f64; 2] {
    match layer.motion {
        Some(motion) if motion.target == MotionTarget::Pan => [1.0, 1.0],
        _ => equal_power(layer.pan),
    }
}

fn window_distance(layer: &PreparedLayer, position: u64, length: u64) -> u64 {
    (position % length + length - layer.window_enter) % length
}

fn in_window(layer: &PreparedLayer, position: u64, length: u64) -> bool {
    layer.window_length == 0 || window_distance(layer, position, length) < layer.window_length
}

fn window_gain(layer: &PreparedLayer, position: u64, length: u64) -> f64 {
    if layer.window_length == 0 {
        return 1.0;
    }
    let distance = window_distance(layer, position, length);
    if distance >= layer.window_length {
        return 0.0;
    }
    if layer.window_fade == 0 {
        return 1.0;
    }
    let fade = layer.window_fade as f64;
    (distance as f64 / fade)
        .min((layer.window_length - distance) as f64 / fade)
        .min(1.0)
}

/// `(cycles · position mod L) / L`, exactly.
fn cycle_fraction(cycles: u64, position: u64, length: u64) -> f64 {
    ((u128::from(cycles) * u128::from(position)) % u128::from(length)) as f64 / length as f64
}

/// A motion's shape at a position, in [-1, 1], periodic in L.
fn shape_at(motion: &ShapeMotion, position: u64, length: u64) -> f64 {
    let angle = |multiple: u64, shift: f64| {
        libm::sin(
            TAU * (cycle_fraction(motion.cycles * multiple, position, length)
                + motion.phase
                + shift),
        )
    };
    match motion.shape {
        MotionShape::Sine => angle(1, 0.0),
        MotionShape::Smooth => 0.7 * angle(1, 0.0) + 0.3 * angle(2, 0.21),
        MotionShape::Pink => (angle(1, 0.0) + 0.5 * angle(2, 0.11) + 0.25 * angle(4, 0.3)) / 1.75,
        MotionShape::Jitter => {
            (angle(1, 0.0) + angle(3, 0.07) + angle(7, 0.35) + angle(13, 0.66)) / 4.0
        }
    }
}

/// The phase-modulation depth (cycles) that swings the pitch by the motion's
/// cents at its rate (phase modulation keeps the loop's phase exact).
fn pitch_cycles(motion: ShapeMotion, frequency: f64, length: u64) -> f64 {
    let swing = frequency * (libm::exp2(motion.depth / 1200.0) - 1.0);
    let rate = motion.cycles as f64 * SAMPLE_RATE_HZ / length as f64;
    (swing.min(0.5 * frequency)) / (TAU * rate)
}

/// A note's frequency, folded by octaves into the voice's register and the
/// range it can play.
/// S6g: a noise voice's block's settings (its band at the block, its
/// churn at the block's start and its step a sample).
struct NoiseBlock {
    color: NoiseColor,
    filter: SvfCoefficients,
    fizz: f32,
    low: Option<crate::voice::LowBand>,
    bubbles: Option<crate::voice::BubbleSpec>,
    churn: f32,
    churn_step: f32,
    /// S6h: a breaking wave's hits (their chance a sample, the level's scale).
    hits: Option<(f32, f32)>,
}

/// A noise voice's samples over `frames` of the block (S6g: out of
/// [`Synth::render_voice`], which it slowed for the other methods).
#[inline(never)]
#[allow(clippy::type_complexity)]
fn noise_voice(
    voice: &mut Voice,
    block: &NoiseBlock,
    mut swarm: Option<(&Swarm, &mut SwarmState, [f32; SWARM_BANDS], f32)>,
    buffer: &mut [f32],
    side: &mut [f32],
    frames: std::ops::Range<usize>,
    wide: bool,
) {
    let NoiseBlock {
        color,
        filter,
        fizz,
        low,
        bubbles,
        churn: mut churn_level,
        ..
    } = *block;
    let half = std::f32::consts::FRAC_1_SQRT_2;
    for frame in frames {
        let white = voice.rng.next_signed_f32();
        let coloured = voice.color.tick(color, white);
        let mut level = voice.noise_level * churn_level;
        churn_level += block.churn_step;
        if fizz > 0.0 {
            // S6e: a fine, irregular flicker (a one-pole of
            // noise at about 60 Hz, rectified).
            voice.last += FIZZ_POLE * (voice.slide_rng.next_signed_f32() - voice.last);
            level *= 1.0 - fizz + fizz * (FIZZ_GAIN * voice.last.abs()).min(1.0);
        }
        // S6h / wave-refinement: the water's hits (smoothed and applied before
        // the band filter so transients stay liquid and band-limited, with
        // independent left/right splashes for wide voices).
        let first = if let Some((swarm, state, gain, _)) = &mut swarm {
            state.tick(swarm, 0, gain) * level
        } else if let Some((chance, scale)) = block.hits {
            if voice.crash_rng.next_unit_f32() < chance {
                voice.crash += voice.crash_rng.next_unit_f32();
            }
            voice.crash = flush(voice.crash * CRASH_HIT_DECAY);
            voice.crash_smooth =
                flush(voice.crash_smooth + CRASH_SMOOTH_POLE * (voice.crash - voice.crash_smooth));
            let hit = (voice.crash_smooth * scale).min(CRASH_CAP);
            voice.noise_filter.band(&filter, coloured * hit) * level
        } else {
            voice.noise_filter.band(&filter, coloured) * level
        };
        // S6f: the rumble and the bubbles, in the middle (a
        // bubble leaning a little to a side).
        let mut middle = 0.0;
        let mut leaning = 0.0;
        let mut low_first = 0.0;
        if let Some(low) = &low {
            let brown = voice.low_color.tick(NoiseColor::Brown, white);
            low_first = low.level * voice.filters[0].band(&low.filter, brown);
            if !wide {
                middle += low_first;
            }
        }
        if let Some(spec) = &bubbles {
            let (sum, lean) = voice.bubbles.tick(frame);
            middle += spec.level * sum;
            leaning += spec.level * lean;
        }
        if let Some((_, _, _, lump)) = &swarm {
            middle *= lump;
            leaning *= lump;
            low_first *= lump;
        }
        if wide {
            let other_white = voice.slide_rng.next_signed_f32();
            let other = voice.slide_color.tick(color, other_white);
            let second = if let Some((swarm, state, gain, _)) = &mut swarm {
                state.tick(swarm, 1, gain) * level
            } else if let Some((chance, scale)) = block.hits {
                if voice.crash_rng.next_unit_f32() < chance {
                    voice.crash_side += voice.crash_rng.next_unit_f32();
                }
                voice.crash_side = flush(voice.crash_side * CRASH_HIT_DECAY);
                voice.crash_side_smooth = flush(
                    voice.crash_side_smooth
                        + CRASH_SMOOTH_POLE * (voice.crash_side - voice.crash_side_smooth),
                );
                let hit = (voice.crash_side_smooth * scale).min(CRASH_CAP);
                voice.slide_filter.band(&filter, other * hit) * level
            } else {
                voice.slide_filter.band(&filter, other) * level
            };
            // S6g: the rumble differs left and right too (from
            // the second stream's noise).
            if let Some(low) = &low {
                let brown = voice.low_color_side.tick(NoiseColor::Brown, other_white);
                let mut low_second = low.level * voice.low_filter_side.band(&low.filter, brown);
                if let Some((_, _, _, lump)) = &swarm {
                    low_second *= lump;
                }
                middle += half * (low_first + low_second);
                leaning += half * (low_first - low_second);
            }
            buffer[frame] = half * (first + second) + middle * level;
            side[frame] = half * (first - second) + leaning * level;
        } else {
            buffer[frame] = first + middle * level;
        }
        voice.noise_level = flush(voice.noise_level * voice.noise_decay);
    }
}

/// S6h: an FM piano's samples over the block (out of
/// [`Synth::render_voice`], so the other methods keep their speed): the
/// body pair (oscillators 0 and 1) and the bell pair (the same carrier,
/// oscillator 2), each dying at its own rate; `spans` are the oscillators'
/// phases and advances over the block's `span` samples.
#[inline(never)]
fn fm_piano(
    voice: &mut Voice,
    spans: &[(f64, f64); 3],
    span: f64,
    bright: f32,
    out: &mut [f32],
    side: &mut [f32],
    wide: bool,
) {
    let phase = |(phase, _): (f64, f64)| (phase - libm::floor(phase)) as f32;
    let step = |(_, advance): (f64, f64)| (advance / span) as f32;
    let (mut carrier, mut modulator, mut bell_modulator) =
        (phase(spans[0]), phase(spans[1]), phase(spans[2]));
    let (carrier_step, modulator_step, bell_step) =
        (step(spans[0]), step(spans[1]), step(spans[2]));
    let (mut body, mut ring) = (voice.amplitude[0], voice.amplitude[1]);
    let (body_decay, ring_decay) = (voice.partial_decay[0], voice.partial_decay[1]);
    let (mut index, mut bell) = (voice.index, voice.bell_index);
    let (floor, index_decay) = (voice.index_floor, voice.index_decay);
    for (sample, diff) in out.iter_mut().zip(side.iter_mut()) {
        let body_out =
            body * sin_cycles(carrier + (floor + index) * bright * sin_cycles(modulator));
        let ring_out = ring * sin_cycles(carrier + bell * bright * sin_cycles(bell_modulator));
        *sample = body_out + ring_out;
        if wide {
            *diff = body_out - ring_out;
        }
        carrier += carrier_step;
        if carrier >= 1.0 {
            carrier -= 1.0;
        }
        modulator += modulator_step;
        if modulator >= 1.0 {
            modulator -= 1.0;
        }
        bell_modulator += bell_step;
        if bell_modulator >= 1.0 {
            bell_modulator -= 1.0;
        }
        index *= index_decay;
        bell *= index_decay;
        body *= body_decay;
        ring *= ring_decay;
    }
    voice.index = flush(index);
    voice.bell_index = flush(bell);
    voice.amplitude[0] = flush(body);
    voice.amplitude[1] = flush(ring);
}

/// The least strength a noise's `speed` follows.
const SPEED_LEAST: f64 = 0.05;

/// S6h: a procedural noise's swells at a loop position, for one of its two
/// streams ([`Swells`]): the mean of the far waves' raised cosines cubed,
/// the level `1 − depth + depth·mean`.
#[inline(never)]
fn swells_at(swells: &Swells, layer: u16, side: u64, position: u64, length: u64) -> f32 {
    let mut sum = 0.0;
    for wave in 0..swells.count {
        let mut draw = SplitMix64::from_parts(&[SWELL_SALT, u64::from(layer), side, wave]);
        let period = swells.samples * (0.6 + 0.8 * f64::from(draw.next_unit_f32()));
        let cycles = libm::round(length as f64 / period).max(1.0);
        let phase = f64::from(draw.next_unit_f32());
        let turn = cycles * (position % length) as f64 / length as f64 + phase;
        let x = 0.5 - 0.5 * libm::cos(TAU * turn);
        sum += x * x * x;
    }
    let depth = f64::from(swells.depth);
    (1.0 - depth + depth * sum / swells.count.max(1) as f64) as f32
}

/// S6h: the swells' draws apart from the noises' and the churn's.
const SWELL_SALT: u64 = 0x0073_7765_6c6c;

/// S6g: a noise's churn at a loop position ([`Churn`]): a value a knot
/// (whole knots a loop) from the layer and the knot, joined by a smooth
/// step; the level `1 − depth + depth·value`.
#[inline(never)]
fn churn_at(churn: &Churn, layer: u16, position: u64, length: u64) -> f32 {
    let knots = libm::round(length as f64 / churn.knot_samples as f64).max(1.0) as u64;
    let x = (position % length) as f64 * knots as f64 / length as f64;
    let knot = libm::floor(x);
    let t = x - knot;
    let value = |knot: u64| {
        f64::from(
            SplitMix64::from_parts(&[CHURN_SALT, u64::from(layer), knot % knots]).next_unit_f32(),
        )
    };
    let (a, b) = (value(knot as u64), value(knot as u64 + 1));
    let smooth = t * t * (3.0 - 2.0 * t);
    let depth = f64::from(churn.depth);
    (1.0 - depth + depth * (a + (b - a) * smooth)) as f32
}

/// S6g: the churn's draws apart from the noises'.
const CHURN_SALT: u64 = 0x0063_6875_726e;

/// S6g: a sympathetic string's delay (whole samples and the fraction; its
/// loop filter adds half a sample).
fn sympathetic_period(hz: f64) -> (usize, f32) {
    let period = (SAMPLE_RATE_HZ / hz - 0.5).clamp(2.0, (SYMPATHETIC_LINE - 2) as f64);
    let whole = libm::floor(period);
    (whole as usize, (period - whole) as f32)
}

/// S6g: the sympathetic strings' pitches: the tonic, and the scale's step
/// nearest a fifth (within 60 cents; else none), each in the octave
/// [`SYMPATHETIC_HZ`].
fn sympathetic_pitches(tonic_hz: f64, degrees: &[i32]) -> [f64; 2] {
    let place = |mut hz: f64| {
        if !(hz.is_finite() && hz > 0.0) {
            return 0.0;
        }
        while hz >= SYMPATHETIC_HZ.1 {
            hz *= 0.5;
        }
        while hz < SYMPATHETIC_HZ.0 {
            hz *= 2.0;
        }
        hz
    };
    let fifth = degrees
        .iter()
        .min_by_key(|cents| (i64::from(**cents) - 70_000).abs())
        .filter(|cents| (i64::from(**cents) - 70_000).abs() <= 6_000)
        .map_or(0.0, |cents| {
            place(tonic_hz * libm::exp2(f64::from(*cents) / 120_000.0))
        });
    [place(tonic_hz), fifth]
}

/// A pitch folded into a range by octaves, and by a fourth down when the
/// octaves step over it (a drum's range is a fifth or so).
fn fold_into(mut hz: f64, [low, high]: [f64; 2]) -> f64 {
    while hz > high * 1.0001 {
        hz *= 0.5;
    }
    while hz < low * 0.9999 {
        hz *= 2.0;
    }
    if hz > high * 1.0001 { 0.75 * hz } else { hz }
}

fn note_frequency(tonic_hz: f64, cents_x100: i64, voice: &PreparedVoice) -> f64 {
    if let Some(range) = voice.register_hz {
        return fold_into(tonic_hz * libm::exp2(cents_x100 as f64 / 120_000.0), range);
    }
    let mut cents = cents_x100;
    if let Some([low, high]) = voice.register_cents {
        let (low, high) = (i64::from(low) * 100, i64::from(high) * 100);
        while cents < low {
            cents += 120_000;
        }
        while cents > high && cents - 120_000 >= low {
            cents -= 120_000;
        }
    }
    let mut frequency = tonic_hz * libm::exp2(cents as f64 / 120_000.0);
    let lowest = match voice.engine {
        // Room for a key glide down a whole tone and a pitch motion.
        Engine::Karplus { .. } => SAMPLE_RATE_HZ / (KARPLUS_LINE - 4) as f64 * 1.25,
        _ => 20.0,
    };
    while frequency < lowest {
        frequency *= 2.0;
    }
    while frequency > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ {
        frequency /= 2.0;
    }
    frequency
}

/// S6e: a note of a voice that slides (`portamento_ms`) starts from the
/// pitch of its layer's note that ended at most [`PORTAMENTO_GAP_SAMPLES`]
/// before it (over the seam too), the nearest in pitch of those (then the
/// latest, then the first in order); a tied note and a note at the same
/// pitch do not slide.
fn slide_notes(
    events: &mut [Scheduled],
    layers: &[PreparedLayer],
    voices: &[PreparedVoice],
    length: u64,
) {
    let slides = |layer: u16| {
        matches!(
            voices[layers[layer as usize].voice].engine,
            Engine::Formant { portamento_s, .. } | Engine::Subtractive { portamento_s, .. }
                if portamento_s > 0.0
        )
    };
    let mut by_layer: std::collections::BTreeMap<u16, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (index, event) in events.iter().enumerate() {
        if !event.grain && slides(event.layer) {
            by_layer.entry(event.layer).or_default().push(index);
        }
    }
    for indices in by_layer.values() {
        for &index in indices {
            let next = events[index];
            if next.tied_from.is_some() {
                continue;
            }
            let from = indices
                .iter()
                .filter(|&&other| other != index)
                .filter_map(|&other| {
                    let previous = events[other];
                    let end = (previous.at + previous.dur) % length;
                    let gap = (next.at + length - end) % length;
                    let started = (next.at + length - previous.at) % length;
                    (gap <= PORTAMENTO_GAP_SAMPLES
                        && started > gap
                        && previous.frequency != next.frequency)
                        .then(|| {
                            let cents = 1200.0 * libm::log2(previous.frequency / next.frequency);
                            (cents.abs(), gap, other, cents)
                        })
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
            if let Some((_, _, _, cents)) = from {
                events[index].glide_cents = cents as f32;
            }
        }
    }
}

/// A note is linked when another note of its layer starts near its end (a
/// quarter of a beat before it to a tenth after): the line goes on, so its
/// release is the voice's legato and it does not blur the next note.
fn link_notes(
    events: &mut [Scheduled],
    layers: &[PreparedLayer],
    voices: &[PreparedVoice],
    length: u64,
    beat: u32,
) {
    let mut starts: Vec<(u16, u64)> = events
        .iter()
        .filter(|event| {
            let layer = &layers[event.layer as usize];
            voices[layer.voice].legato.is_some()
                && !event.grain
                && !layer.reverse
                && in_window(layer, event.at, length)
        })
        .map(|event| (event.layer, event.at))
        .collect();
    if starts.is_empty() {
        return;
    }
    starts.sort_unstable();
    starts.dedup();
    let (before, after) = (u64::from(beat / 4), u64::from(beat / 10));
    for event in events.iter_mut() {
        let layer = &layers[event.layer as usize];
        if voices[layer.voice].legato.is_none() || event.grain || layer.reverse {
            continue;
        }
        // From the end back to a quarter beat, but after the note's start.
        let back = before.min(event.dur.saturating_sub(1));
        let from = event.at + event.dur - back;
        let from = from % length;
        // The first start from there on, or over the seam the layer's first.
        event.linked = [(from, 0), (0, length)].iter().any(|&(place, turn)| {
            let first = starts.partition_point(|start| *start < (event.layer, place));
            starts.get(first).is_some_and(|&(owner, at)| {
                owner == event.layer && at + turn - from <= back + after
            })
        });
    }
}

/// S6e: how many of the other layers (not the ground) sound at a
/// position, as a share of [`DUCK_FULL_LAYERS`] (at most 1): each counts
/// its window's gain (its fades included).
fn activity(layers: &[PreparedLayer], position: u64, length: u64) -> f64 {
    let open: f64 = layers
        .iter()
        .filter(|layer| !layer.ground)
        .map(|layer| window_gain(layer, position, length))
        .sum();
    (open / DUCK_FULL_LAYERS).min(1.0)
}

/// Tie each note to the note of its layer that ends where it starts with the
/// same pitch and strength (over the seam too). Grains are never tied.
fn tie_notes(events: &mut [Scheduled], layers: &[PreparedLayer], length: u64) {
    // (layer, end position, index) of every note that may be followed.
    let mut ends: Vec<(u16, u64, usize)> = events
        .iter()
        .enumerate()
        .filter(|(_, event)| {
            !event.grain && in_window(&layers[event.layer as usize], event.at, length)
        })
        .map(|(index, event)| (event.layer, (event.at + event.dur) % length, index))
        .collect();
    ends.sort_unstable();
    for index in 0..events.len() {
        let next = events[index];
        if next.grain || !in_window(&layers[next.layer as usize], next.at, length) {
            continue;
        }
        let first = ends.partition_point(|&(layer, end, _)| (layer, end) < (next.layer, next.at));
        events[index].tied_from = ends[first..]
            .iter()
            .take_while(|&&(layer, end, _)| (layer, end) == (next.layer, next.at))
            .map(|&(_, _, other)| other)
            .find(|&other| {
                let previous = events[other];
                (other != index || previous.dur == length)
                    && previous.frequency == next.frequency
                    && previous.velocity == next.velocity
            })
            .map(|other| other as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The glide's phase integral is the sum of its pieces and closes on whole cycles.
    #[test]
    fn the_key_glide_integrates_its_ramps_and_closes_on_whole_cycles() {
        // Up a whole tone over 1000 samples from 2000, back over 1000 from 6000.
        let integral = segment_integral(0.0, 200.0, 1000.0)
            + segment_integral(200.0, 200.0, 3000.0)
            + segment_integral(200.0, 0.0, 1000.0);
        let hold = (libm::exp2(200.0 / 1200.0) - 1.0) * 3000.0;
        // Each ramp adds about half of a held tone's excess over its length.
        let ramp = (libm::exp2(200.0 / 1200.0) - 1.0) * 1000.0;
        assert!((integral - hold - ramp).abs() < 0.03 * ramp, "{integral}");
        let hz = 110.0;
        let adjusted = whole_glide(hz, integral);
        let cycles = adjusted * integral / SAMPLE_RATE_HZ;
        assert!((cycles - libm::round(cycles)).abs() < 1e-9);
        assert!((adjusted / hz - 1.0).abs() < 0.2);
    }

    /// The cheap sine is within 4e-6 of the libm sine over several turns.
    #[test]
    fn the_polynomial_sine_follows_the_sine() {
        let mut worst = 0.0_f64;
        for step in -4000..4000 {
            let x = step as f32 / 997.0;
            let exact = libm::sin(TAU * f64::from(x));
            worst = worst.max((f64::from(sin_cycles(x)) - exact).abs());
        }
        assert!(worst < 4e-6, "{worst}");
    }

    /// S6d: a struck voice's grain keeps its own attack and rings at most
    /// four times the grain; a held voice's grain swells over it.
    #[test]
    fn a_struck_grain_rings_without_a_swell() {
        let table = voices_asset();
        let voice = |id: &str| {
            PreparedVoice::from_patch(table.voices.iter().find(|patch| patch.id == id).unwrap())
                .unwrap()
        };
        let pluck = grain_envelope(&voice("pluck.bright"), 1440);
        assert_eq!(pluck.attack, 0);
        assert_eq!(pluck.release, 4 * 1440);
        let pad = grain_envelope(&voice("pad.slow"), 1440);
        assert_eq!((pad.attack, pad.release), (1440, 1440));
    }

    /// The Shepard weights vanish at both ends of the span, so a component
    /// enters and leaves in silence, and their sum is normalized below 1.
    #[test]
    fn the_shepard_weights_close_at_the_ends() {
        let shepard = ShepardLayer {
            octaves: 6,
            rising: true,
            cycles: 1,
            base_hz: 55.0,
            center: 2.0,
            width: 2.0,
            phase_scale: 1.0,
            harmonics: [(1.0, 1.0); MAX_SHEPARD_HARMONICS],
            harmonic_count: 1,
            norm: 1.0,
            vowel: None,
            drift_cents: 0.0,
            tremble: 0.0,
        };
        assert_eq!(shepard_weight(&shepard, 0.0, 1.0), 0.0);
        assert_eq!(shepard_weight(&shepard, 6.0, 1.0), 0.0);
        assert!(shepard_weight(&shepard, 1e-4, 1.0) < 1e-6);
        assert!(shepard_weight(&shepard, 6.0 - 1e-4, 3.0) < 1e-6);
        assert!(shepard_weight(&shepard, 2.0, 1.0) > 0.5);
    }
}
