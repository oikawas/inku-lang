//! A voice of the table made ready to play: its synthesis engine and its
//! envelope in samples.
//!
//! Each of the ten methods plays as itself (S3b). Membrane hits are a modal
//! engine whose modes fall in pitch after the strike; a Shepard voice played
//! as notes is octave-spaced partials under a bell (the endless glide is the
//! procedural Shepard layer, `synth.rs`).

use std::sync::OnceLock;

use serde_json::Value;

use crate::dsp::{ColorFilter, NoiseColor, SAMPLE_RATE_HZ, Svf, SvfCoefficients, flush};
use crate::rng::SplitMix64;
use crate::voices::{VoiceAlgorithm, VoiceEnvelope, VoicePatch};

/// Partials (or oscillators, or modes) a voice may have.
pub const MAX_PARTIALS: usize = 16;
/// Every note is cut this long after its end at the latest (PLAN §6.4).
pub const MAX_RELEASE_SAMPLES: u32 = 12 * 48_000;
/// The shortest release (5 ms), so no note stops with a click.
const MIN_RELEASE_SAMPLES: u32 = 240;
/// The shortest attack of a sustained voice (additive without a decay,
/// subtractive, formant): 30 ms, so a held tone never starts with a hard
/// edge (S5: the author found the hard sine onsets tiring).
pub const SOFT_ATTACK_SAMPLES: u32 = 1440;
/// The shortest attack of an FM voice (2 ms) and of a noise hit (1 ms).
const FM_ATTACK_SAMPLES: u32 = 96;
const NOISE_ATTACK_SAMPLES: u32 = 48;
/// Additive and Shepard partials roll off above this, 12 dB an octave
/// (S5: rounding the highs; S6b: raised from 5 kHz, the author found the
/// sound low-fi with few overtones).
pub const VOICE_CEILING_HZ: f64 = 7000.0;
/// The formants of the five vowels (PLAN_gemini §1.5), Hz, with the
/// bandwidths and gains used here (the third formant kept low: it sits in
/// the band the ear finds sharpest).
pub const VOWELS: [(&str, [f64; 3]); 5] = [
    ("a", [730.0, 1090.0, 2440.0]),
    ("e", [530.0, 1840.0, 2480.0]),
    ("i", [270.0, 2290.0, 3010.0]),
    ("o", [570.0, 840.0, 2410.0]),
    ("u", [300.0, 870.0, 2240.0]),
];
const FORMANT_BANDWIDTH_HZ: [f64; 3] = [90.0, 110.0, 160.0];
const FORMANT_GAIN: [f64; 3] = [1.0, 0.5, 0.2];
/// The circular membrane's first modes (ratios to the fundamental), their
/// strengths and how much faster than the fundamental they die away.
const MEMBRANE_MODES: [(f64, f64, f64); 3] =
    [(1.0, 1.0, 1.0), (1.593, 0.45, 0.6), (2.136, 0.2, 0.4)];
/// The beater's noise on a membrane, and the strike noise of a noisy FM
/// bell: pink noise in a soft band, dying in 20 or 30 ms.
const MEMBRANE_STRIKE: (f32, f64, f64, f64) = (0.12, 150.0, 1500.0, 0.02);
const FM_STRIKE_BAND: (f64, f64, f64) = (800.0, 4000.0, 0.03);
/// A plucked string's pick noise (band Hz, seconds to fall 60 dB) and the
/// finger's scrape while its pitch moves (band Hz), S6b.
const PICK_NOISE_BAND: (f64, f64, f64) = (2500.0, 9000.0, 0.012);
/// A piano hammer's thump (S6e): pink noise in a soft band, dying in 20 ms.
const HAMMER_BAND: (f64, f64, f64) = (300.0, 3000.0, 0.02);
const SLIDE_NOISE_BAND: (f64, f64) = (1200.0, 5000.0);
/// A formant voice's breath: the share of it sent above the formants, as
/// aspiration in a high band (Hz).
pub const BREATH_HIGH_SHARE: f32 = 0.25;
const BREATH_HIGH_BAND: (f64, f64) = (4000.0, 9000.0);

/// One partial: frequency `ratio · f + offset_hz`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartialSpec {
    pub ratio: f64,
    pub offset_hz: f64,
    pub strength: f64,
    /// Seconds to fall 60 dB; 0 holds the level.
    pub decay_s: f64,
}

/// A modal voice whose modes fall in pitch after the strike (a membrane):
/// the frequency is `f · (1 + depth · e^(−t/τ))`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub depth: f64,
    pub tau_s: f64,
}

/// A burst of band noise at the strike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub level: f32,
    pub filter: SvfCoefficients,
    /// The largest output of the pink noise through the band.
    pub l1: f64,
    /// The noise's usual peak through the band (four times its RMS):
    /// what the loudness estimate counts, where the bound counts `l1`.
    pub typical: f64,
    pub decay_s: f64,
}

/// S6f: a piano's strings on a resonator voice: the stiffness `B` at
/// 262 Hz (moving with the pitch, [`Piano::stiffness`]) and how much a soft
/// note loses its upper partials.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piano {
    pub stretch: f64,
    pub hardness: f64,
}

/// The pitch (Hz) the piano's stiffness is given at, and how it grows
/// above and below it (a power of the pitch: short treble strings are
/// stiffer, the wound bass strings less so).
const PIANO_STIFFNESS_HZ: f64 = 262.0;
const PIANO_STIFFNESS_UP: f64 = 1.4;
const PIANO_STIFFNESS_DOWN: f64 = 0.5;
/// A piano note's modes last longer low and shorter high: × `(f/330)^-½`
/// within these.
pub const PIANO_DECAY_RANGE: (f64, f64) = (0.75, 1.4);
const PIANO_DECAY_HZ: f64 = 330.0;

impl Piano {
    /// The strings' stiffness at a pitch.
    #[must_use]
    pub fn stiffness(&self, frequency: f64) -> f64 {
        let place = frequency / PIANO_STIFFNESS_HZ;
        let power = if place > 1.0 {
            PIANO_STIFFNESS_UP
        } else {
            PIANO_STIFFNESS_DOWN
        };
        (self.stretch * libm::pow(place, power)).clamp(0.0, 0.02)
    }

    /// Partial `n`'s frequency over `n` times the note's: the stiff string's
    /// stretch, its first partial at the note.
    #[must_use]
    pub fn stretch_of(&self, frequency: f64, n: f64) -> f64 {
        let b = self.stiffness(frequency);
        libm::sqrt((1.0 + b * n * n) / (1.0 + b))
    }

    /// A partial's strength at a velocity: `(0.3 + 0.7v)^(hardness·log2 n)`.
    #[must_use]
    pub fn felt(&self, velocity: f64, n: f64) -> f64 {
        libm::pow(
            0.3 + 0.7 * velocity.clamp(0.0, 1.0),
            self.hardness * libm::log2(n.max(1.0)),
        )
    }

    /// How much longer a note's modes ring at a pitch.
    #[must_use]
    pub fn sustain(frequency: f64) -> f64 {
        libm::pow(frequency / PIANO_DECAY_HZ, -0.5).clamp(PIANO_DECAY_RANGE.0, PIANO_DECAY_RANGE.1)
    }
}

/// S6f: a noise voice's rumble: brown noise through a band from a third
/// of `low_hz` to `low_hz` (below 100 Hz for a wave's swell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LowBand {
    pub level: f32,
    pub filter: SvfCoefficients,
    /// Its largest output and its usual peak (four times its RMS).
    pub l1: f64,
    pub typical: f64,
}

/// S6f: a stream's bubbles (a resonating bubble's sine rises in pitch as it
/// nears the surface and dies in a few dozen cycles): `rate` a second
/// between `low` and `high` Hz, at `level`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleSpec {
    pub rate: f64,
    pub low_hz: f64,
    pub high_hz: f64,
    pub level: f32,
    /// The bubbles' usual peak (four times their RMS) at `level`.
    pub typical: f64,
}

/// Bubbles sounding at once, and born in one block at most.
pub const BUBBLE_POOL: usize = 8;
const BUBBLE_BIRTHS: usize = 4;
/// A bubble's lean to one side at most (so a wide voice's channels stay
/// within its bound: `1 + w·lean ≤ √2` for every width).
const BUBBLE_LEAN: f32 = 0.4;
/// A bubble below this (squared magnitude) is gone.
const BUBBLE_GONE: f32 = 1e-8;

/// The bubbles sounding and the ones to be born in the block. Each is a
/// damped phasor turned once a sample (its rotation set at each block's
/// middle pitch, so its rise is drawn in steps of a block).
#[derive(Clone, Copy, Debug, Default)]
pub struct Bubbles {
    re: [f32; BUBBLE_POOL],
    im: [f32; BUBBLE_POOL],
    cos: [f32; BUBBLE_POOL],
    sin: [f32; BUBBLE_POOL],
    /// Cycles a sample at the block's start, its rise a sample, the decay
    /// a sample.
    step: [f64; BUBBLE_POOL],
    rise: [f64; BUBBLE_POOL],
    decay: [f64; BUBBLE_POOL],
    lean: [f32; BUBBLE_POOL],
    count: usize,
    /// (frame, step, rise, amplitude, decay, lean) of the coming births.
    births: [(usize, [f64; 5]); BUBBLE_BIRTHS],
    born: usize,
    planned: usize,
    frames: usize,
}

impl Bubbles {
    /// Turns the bubbles sounding to a block of `frames` (their pitch rises,
    /// the gone ones leave) and draws the bubbles born in it: about
    /// `rate·frames/fs` (dithered), each at a drawn frame, size (pitch, the
    /// larger lower and louder), life (30 to 70 cycles) and rise (15 to 50%
    /// in its life).
    pub fn plan(&mut self, spec: &BubbleSpec, draw: &mut SplitMix64, frames: usize) {
        let mut index = 0;
        while index < self.count {
            let magnitude = self.re[index] * self.re[index] + self.im[index] * self.im[index];
            if magnitude < BUBBLE_GONE {
                self.count -= 1;
                self.move_to(index, self.count);
                continue;
            }
            // The pitch the block before ended at, then this block's middle.
            self.step[index] *= libm::pow(self.rise[index], self.frames as f64);
            self.turn(index, frames);
            index += 1;
        }
        self.frames = frames;
        self.born = 0;
        self.planned = 0;
        let expected = spec.rate * frames as f64 / SAMPLE_RATE_HZ;
        let count =
            (libm::floor(expected + f64::from(draw.next_unit_f32())) as usize).min(BUBBLE_BIRTHS);
        for _ in 0..count {
            let frame = ((draw.next_unit_f32() * frames as f32) as usize).min(frames - 1);
            let size = f64::from(draw.next_unit_f32());
            let hz = spec.low_hz * libm::pow(spec.high_hz / spec.low_hz, size);
            let amplitude =
                f64::from(0.35 + 0.65 * draw.next_unit_f32()) * libm::pow(spec.low_hz / hz, 0.3);
            let life = (30.0 + 40.0 * f64::from(draw.next_unit_f32())) / hz;
            let rise = 1.15 + 0.35 * f64::from(draw.next_unit_f32());
            let lean = f64::from(BUBBLE_LEAN * (2.0 * draw.next_unit_f32() - 1.0));
            let samples = life * SAMPLE_RATE_HZ;
            let birth = [
                hz / SAMPLE_RATE_HZ,
                libm::exp(libm::log(rise) / samples),
                amplitude,
                f64::from(decay_factor(life)),
                lean,
            ];
            // In frame order (a few at most).
            let mut at = self.planned;
            while at > 0 && self.births[at - 1].0 > frame {
                self.births[at] = self.births[at - 1];
                at -= 1;
            }
            self.births[at] = (frame, birth);
            self.planned += 1;
        }
    }

    fn move_to(&mut self, to: usize, from: usize) {
        self.re[to] = self.re[from];
        self.im[to] = self.im[from];
        self.cos[to] = self.cos[from];
        self.sin[to] = self.sin[from];
        self.step[to] = self.step[from];
        self.rise[to] = self.rise[from];
        self.decay[to] = self.decay[from];
        self.lean[to] = self.lean[from];
    }

    /// Bubble `index`'s rotation over `frames` from its step now: its pitch
    /// at their middle, its decay.
    fn turn(&mut self, index: usize, frames: usize) {
        let step = (self.step[index] * libm::pow(self.rise[index], 0.5 * frames as f64)).min(0.45);
        let angle = std::f64::consts::TAU * step;
        self.cos[index] = (self.decay[index] * libm::cos(angle)) as f32;
        self.sin[index] = (self.decay[index] * libm::sin(angle)) as f32;
    }

    /// One sample at `frame` of the block: (the sum, the side).
    #[inline]
    pub fn tick(&mut self, frame: usize) -> (f32, f32) {
        while self.born < self.planned && self.births[self.born].0 <= frame {
            let [step, rise, amplitude, decay, lean] = self.births[self.born].1;
            self.born += 1;
            let slot = if self.count < BUBBLE_POOL {
                self.count += 1;
                self.count - 1
            } else {
                // The quietest gives way.
                (0..BUBBLE_POOL)
                    .min_by(|&a, &b| {
                        let size = |slot: usize| {
                            self.re[slot] * self.re[slot] + self.im[slot] * self.im[slot]
                        };
                        size(a).total_cmp(&size(b))
                    })
                    .unwrap_or(0)
            };
            self.re[slot] = amplitude as f32;
            self.im[slot] = 0.0;
            self.step[slot] = step;
            self.rise[slot] = rise;
            self.decay[slot] = decay;
            self.lean[slot] = lean as f32;
            // Its rest of the block; its pitch counts from the block's start.
            self.turn(slot, self.frames.saturating_sub(frame));
            self.step[slot] = step / libm::pow(rise, frame as f64);
        }
        let (mut sum, mut side) = (0.0, 0.0);
        for index in 0..self.count {
            let (re, im) = (self.re[index], self.im[index]);
            self.re[index] = self.cos[index] * re - self.sin[index] * im;
            self.im[index] = self.sin[index] * re + self.cos[index] * im;
            sum += self.im[index];
            side += self.lean[index] * self.im[index];
        }
        (sum, side)
    }
}

/// The usual peak (four times the RMS) of bubbles at level 1: a second of
/// them from a fixed draw.
fn bubbles_typical(spec: &BubbleSpec) -> f64 {
    let mut bubbles = Bubbles::default();
    let mut square = 0.0_f64;
    let mut frames = 0_u64;
    for block in 0..375_u64 {
        let mut draw = SplitMix64::from_parts(&[0x6275_6262, block]);
        bubbles.plan(spec, &mut draw, 128);
        for frame in 0..128 {
            let (value, _) = bubbles.tick(frame);
            square += f64::from(value) * f64::from(value);
            frames += 1;
        }
    }
    4.0 * libm::sqrt(square / frames as f64)
}

/// S6f: the chest's low-pass (Hz).
pub const CHEST_HZ: f64 = 320.0;

/// How a formant voice sings a tune: its mouth opens over `open_s` (time
/// constant) from [`CLOSED_VOWEL`], its first formant stays at or above
/// `floor` times the pitch (a singer opens the jaw as she rises; else the
/// tone falls between the formants), its level is evened over its register
/// by `even` towards `least` (the power of its weakest pitch), and `men`
/// sing an octave below at the level `men_level`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lead {
    pub open_s: f64,
    pub floor: f64,
    pub even: f64,
    pub least: f64,
    pub men: usize,
    pub men_level: f32,
    /// The other half's formants, a share of the first's (0 for the same).
    pub tract: f64,
    /// How long the breath leads the tone (samples), how far the vowel
    /// moves from note to note (turns), and the vibrato's delay (samples; 0
    /// for the usual).
    pub aspirate: f64,
    pub words: f64,
    pub late: f64,
    /// The shares sent to the choir's hall and to its doubling.
    pub hall: f32,
    pub crowd: f32,
    /// How freely each singer goes, how uneven the voice's periods are, the
    /// voice's low pass (Hz, 0 for none), how far the mouths move, the
    /// bands' width (0 for the usual), the singers' band and the share of
    /// the breath that comes in pulses.
    pub loose: f64,
    pub jitter: f64,
    pub tilt_hz: f64,
    pub stir: f64,
    pub band: f64,
    pub singer: f32,
    pub pulse: f32,
    /// The mouths' size against the usual.
    pub scale: f64,
}

impl Lead {
    /// The formant bands' width against the usual.
    #[must_use]
    pub fn band_width(&self) -> f64 {
        if self.band > 0.0 { self.band } else { 1.0 }
    }
}

/// Where a choir rings above its vowel: the band's centre at the usual
/// formants' third (Hz) and its width.
const SINGER_BAND: [f64; 2] = [2900.0, 420.0];
/// The pulsed breath reaches at most this much of its usual level.
pub const BREATH_PULSE_MOST: f32 = 3.0;

/// The singers' band of a mouth of this size.
#[must_use]
pub fn singer_band(size: f64) -> SvfCoefficients {
    let hz = SINGER_BAND[0] * size;
    SvfCoefficients::new(hz, hz / SINGER_BAND[1])
}

/// The vowel a mouth opens from, and how much of the way it is closed at
/// the onset.
pub const CLOSED_VOWEL: [f64; 3] = [320.0, 760.0, 2200.0];
pub const CLOSED_SHARE: f64 = 0.6;

/// The power two halves of a choir sing at a pitch, the second's formants at
/// `tract` of the first's (0 for one choir).
#[must_use]
pub fn halves_power(
    formants: [f64; 3],
    [tract, wide]: [f64; 2],
    floor_hz: f64,
    chest: f64,
    hz: f64,
) -> f64 {
    let one = sung_power(raise_formants(formants, floor_hz), wide, chest, hz);
    if tract > 0.0 {
        let two = raise_formants(formants.map(|hz| hz * tract), floor_hz);
        0.5 * (one + sung_power(two, wide, chest, hz))
    } else {
        one
    }
}

/// The formants with the first at or above `floor_hz` (0 for none) and the
/// others above it.
#[must_use]
pub fn raise_formants(mut formants: [f64; 3], floor_hz: f64) -> [f64; 3] {
    if floor_hz > formants[0] {
        formants[0] = floor_hz;
        formants[1] = formants[1].max(1.25 * floor_hz);
        formants[2] = formants[2].max(1.25 * formants[1]);
    }
    formants
}

/// The power a saw at `frequency` leaves through the formants (their bands
/// `wide` times the usual, and the chest), as the ear counts it (the lows a little less).
#[must_use]
pub fn sung_power(formants: [f64; 3], wide: f64, chest: f64, frequency: f64) -> f64 {
    let mut power = 0.0;
    let mut n = 1.0;
    while n * frequency < 6000.0 {
        let hz = n * frequency;
        let mut gain = chest * chest / (1.0 + (hz / CHEST_HZ) * (hz / CHEST_HZ));
        for band in 0..3 {
            let q = formants[band] / (wide * FORMANT_BANDWIDTH_HZ[band]);
            let off = q * (hz / formants[band] - formants[band] / hz);
            gain += FORMANT_GAIN[band] * FORMANT_GAIN[band] / (1.0 + off * off);
        }
        power += gain / (n * n) * (hz * hz / (hz * hz + 158.0 * 158.0));
        n += 1.0;
    }
    power
}

/// The usual peak of a drum's modes against their bound.
const DRUM_PEAK: f64 = 0.55;
const APART_PEAK: f64 = 0.8;
/// How much of a noise's usual peak a drum's slap and its stick reach: they
/// open over a millisecond or two and are gone in some tens.
const SLAP_SHARE: f64 = 0.6;
const TAP_SHARE: f64 = 0.3;

/// The pitch a tracking cutoff is given at.
pub const TRACK_HZ: f64 = 110.0;

/// How a horn is blown ([`Engine::Subtractive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Horn {
    /// The cutoff opens over this long (seconds), later than the tone, and
    /// keeps this share of its way.
    pub blow_s: f64,
    pub hold: f64,
    /// How much less far it opens for the softest note.
    pub touch_octaves: f64,
    /// The push into the valve after the filter.
    pub push: f32,
    /// The band the bell gives back most: its level and place.
    pub bell: f32,
    pub bell_hz: f64,
    /// The metal at the start: its level, place and time constant.
    pub edge: f32,
    pub edge_hz: f64,
    pub edge_s: f64,
    /// How far the pitch falls where the line ends.
    pub fall_cents: f64,
}

/// A horn's usual peak against the most its valve lets through.
const HORN_PEAK: f64 = 0.8;
/// The most of a horn's edge.
pub const HORN_EDGE: f32 = 0.6;

fn horn_edge(horn: &Horn) -> f64 {
    if horn.edge > 0.0 {
        f64::from(HORN_EDGE)
    } else {
        0.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    /// Sines from recursive oscillators; each partial's pitch drifts by up to
    /// `chorus_cents` (a slow chorus, phase-modulated from the loop position).
    Additive {
        partials: Vec<PartialSpec>,
        chorus_cents: f64,
        /// Each overtone's level sinks slowly by up to this share (S6d).
        shimmer: f64,
    },
    /// Band-limited (PolyBLEP) saws or squares, detuned, through a soft
    /// saturation and a state-variable low-pass.
    Subtractive {
        square: bool,
        oscillators: usize,
        detune_cents: f64,
        cutoff_hz: f64,
        q: f64,
        /// The saturation's gain (1 for none).
        drive: f32,
        /// The cutoff opens by this many octaves over the attack and closes
        /// again with the time constant `sweep_s` (0 for none).
        sweep_octaves: f64,
        sweep_s: f64,
        /// S6d: each oscillator's slow drift (cents), a vibrato (cents)
        /// setting in after `vibrato_delay_s`, pink noise mixed in before
        /// the drive, a square an octave below and a scoop into the pitch
        /// (cents below, time constant).
        drift_cents: f64,
        vibrato_cents: f64,
        vibrato_delay_s: f64,
        noise: f32,
        rosin_boost: f32,
        sub: f32,
        scoop_cents: f64,
        scoop_s: f64,
        /// How far the cutoff follows the pitch from [`TRACK_HZ`], and the
        /// slide's time constant (seconds, 0 for none).
        track: f64,
        portamento_s: f64,
        /// The level of the oscillators beside the middle one: low in a
        /// bass, so that their beating never takes its fundamental away.
        sides: f32,
        /// The frequency a wide voice's sides stay above (0 for all).
        centre_hz: f64,
        /// A horn (none for the other voices).
        horn: Option<Horn>,
        /// The low-pass's largest output for an input in [-1, 1], at any
        /// cutoff of its sweep.
        l1: f64,
    },
    /// Two operators: a sine moving the phase of another, the index dying
    /// away (`index_rate` per second); a noise burst at the strike.
    Fm {
        ratio: f64,
        index: f64,
        index_rate: f64,
        strike: Option<Strike>,
        /// S6h: an FM piano (none for the other FM voices).
        piano: Option<FmPiano>,
    },
    /// Karplus–Strong; `buzz` > 0 is a sawari bridge: a one-sided barrier in
    /// the loop that the string strikes while it swings wide.
    Karplus {
        /// The loop gain per pass, ≤ 1.
        damping: f32,
        /// The averaging weight of the loop filter, 0 (bright) to 0.5 (dark).
        smoothing: f32,
        /// The one-pole coefficient of the excitation noise.
        excitation: f32,
        pick_milli: u32,
        buzz: f32,
        /// The pick's noise at the strike, and the finger's scrape while
        /// the pitch moves (its level is the most it reaches).
        pick: Option<Strike>,
        slide: Option<Strike>,
        /// S6g: the sympathetic strings' share (0 for none).
        sympathetic: f32,
    },
    /// Resonators (one per mode) struck by a soft mallet; a membrane adds a
    /// falling pitch and a beater noise.
    Modal {
        modes: Vec<PartialSpec>,
        sweep: Option<Sweep>,
        strike: Option<Strike>,
        /// The stick's own short, higher burst.
        tap: Option<Strike>,
        /// S6f: a piano's strings (none for the other resonators).
        piano: Option<Piano>,
        /// S6g: the mallet's contact, a share of the period
        /// ([`mallet_samples`]).
        contact: f64,
        /// Each mode opens with this time constant (seconds; empty for
        /// modes that sound at once).
        opens: Vec<f64>,
    },
    /// Detuned saws and breath noise through three band-passes at a
    /// vowel's formants; the formants move to another vowel and back
    /// `vowel_cycles` times a loop.
    Formant {
        bands: [SvfCoefficients; 3],
        gains: [f32; 3],
        voices: usize,
        spread_cents: f64,
        /// The formants (Hz) of the two vowels.
        from: [f64; 3],
        to: [f64; 3],
        vowel_cycles: u64,
        /// The breath noise's share, and the high band of its aspiration.
        breath: f32,
        breath_band: SvfCoefficients,
        /// The pink noise's largest output through the high band.
        breath_l1: f64,
        /// The breath's usual peak through the formants and through the
        /// high band (the loudness estimate's, see [`Strike::typical`]).
        breath_typical: f64,
        /// S6d: the vibrato and the slow drift (cents), the singers'
        /// entries spread over `stagger` samples, and the breath's extra
        /// share at the onset.
        vibrato_cents: f64,
        drift_cents: f64,
        stagger: u32,
        onset_breath: f32,
        /// S6e: the time constant (seconds) of the slide from the note
        /// before (0 for none).
        portamento_s: f64,
        /// The three bands' largest summed output for an input in [-1, 1],
        /// at any point of the vowel's move.
        l1: f64,
        /// The first band's alone (the width's difference passes it only).
        side_l1: f64,
        /// S6f: the chest's share (the source through a one-pole low-pass
        /// at [`CHEST_HZ`]) and the breath's extra share at a note's end.
        chest: f32,
        release_breath: f32,
        /// A leading voice's extras (all 0 for the others).
        lead: Lead,
    },
    /// Coloured noise through a band, dying away.
    Noise {
        color: NoiseColor,
        filter: SvfCoefficients,
        /// The colour filter and the band's largest output for white noise in [-1, 1].
        l1: f64,
        /// The noise's usual peak through the band (S6d: the loudness
        /// estimate's, see [`Strike::typical`]; rain made of noise grains
        /// counted at their bound left the works 7 dB quiet).
        typical: f64,
        /// Seconds to fall 60 dB.
        decay_s: f64,
        /// S6e: the share by which the level flickers (foam's fizz).
        fizz: f32,
        /// S6f: the band's edges (Hz), the brown rumble below it, the
        /// band's fall after the onset (octaves, time constant in
        /// seconds) and the bubbles.
        band: [f64; 2],
        low: Option<LowBand>,
        fall: Option<(f64, f64)>,
        bubbles: Option<BubbleSpec>,
        /// S6g: the band this many octaves below while the note is quiet,
        /// opening with its envelope (a wave brightening as it rises,
        /// darkening as it draws back), and the level's irregular churn.
        rise: Option<f64>,
        churn: Option<Churn>,
        /// The band's place goes with the note's strength to this power.
        speed: f64,
        /// S6h: a breaking wave's water hitting (the band's level), and a
        /// procedural layer's swells (the sea's ground).
        crash: Option<Crash>,
        swells: Option<Swells>,
        /// The band as a swarm of small bursts in place of one filtered
        /// noise.
        swarm: Option<Box<Swarm>>,
    },
}

/// A swarm's bands at most, the cap of a band's level and the RMS of the
/// whole.
pub const SWARM_BANDS: usize = 8;
pub const SWARM_CAP: f32 = 3.5;
const SWARM_RMS: f64 = 0.2;

/// Breaking water (and wind in the open) is not one noise: it is thousands
/// of bubbles and drops, each a short burst whose length goes with its
/// size. Each band is a noise times a sum of random bursts (a strength
/// `3·u²`), about `overlap` sounding at once, each dying in `cycles` of the
/// band's centre: the lows come in slow lumps, the highs in a fine hiss,
/// and no two bands or sides move together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swarm {
    pub count: usize,
    /// Each band's filter, by coefficient.
    a1: [f32; SWARM_BANDS],
    a2: [f32; SWARM_BANDS],
    a3: [f32; SWARM_BANDS],
    k: [f32; SWARM_BANDS],
    pub weight: [f32; SWARM_BANDS],
    /// The mean samples between bursts, a burst's decay a step and the pole
    /// that rounds its onset.
    pub gap: [f64; SWARM_BANDS],
    pub decay: [f32; SWARM_BANDS],
    pub pole: [f32; SWARM_BANDS],
    /// 1 / the RMS of the bursts' sum, and its mean (where a note starts).
    pub scale: f32,
    pub mean: f32,
    /// Seconds each band takes to fall 60 dB (0 holds).
    pub fall_s: [f64; SWARM_BANDS],
    pub touch: f64,
    pub l1: f64,
    pub typical: f64,
}

impl Swarm {
    fn new(
        count: usize,
        [low, high]: [f64; 2],
        tilt_db: f64,
        overlap: f64,
        cycles: f64,
        falls: [f64; 2],
        touch: f64,
    ) -> Self {
        let step = libm::pow(high / low, 1.0 / count as f64);
        let mut swarm = Self {
            count,
            a1: [0.0; SWARM_BANDS],
            a2: [0.0; SWARM_BANDS],
            a3: [0.0; SWARM_BANDS],
            k: [0.0; SWARM_BANDS],
            weight: [0.0; SWARM_BANDS],
            gap: [0.0; SWARM_BANDS],
            decay: [0.0; SWARM_BANDS],
            pole: [0.0; SWARM_BANDS],
            // Bursts of mean 1 and mean square 9/5 as a shot noise: the
            // mean `N`, the variance `0.9·N`.
            scale: (1.0 / libm::sqrt(overlap * overlap + 0.9 * overlap)) as f32,
            mean: overlap as f32,
            fall_s: [0.0; SWARM_BANDS],
            touch,
            l1: 0.0,
            typical: 4.0 * SWARM_RMS,
        };
        let mut levels = [0.0; SWARM_BANDS];
        let mut power = 0.0;
        for (band, level) in levels.iter_mut().enumerate().take(count) {
            let edge = low * libm::pow(step, band as f64);
            let centre = edge * libm::sqrt(step);
            let octaves = libm::log2(centre / libm::sqrt(low * high));
            *level = libm::pow(10.0, tilt_db * octaves / 20.0);
            power += *level * *level;
            let tau = cycles * SAMPLE_RATE_HZ / centre;
            let turn = f64::from(SWARM_STEP) / tau;
            swarm.gap[band] = tau / overlap;
            swarm.decay[band] = libm::exp(-turn) as f32;
            swarm.pole[band] = (1.0 - libm::exp(-6.0 * turn)) as f32;
            let place = band as f64 / (count - 1).max(1) as f64;
            swarm.fall_s[band] = if falls[0] > 0.0 && falls[1] > 0.0 {
                falls[0] * libm::pow(falls[1] / falls[0], place)
            } else {
                0.0
            };
        }
        for (band, level) in levels.iter().enumerate().take(count) {
            let edge = low * libm::pow(step, band as f64);
            let coefficients = SvfCoefficients::band(edge, edge * step);
            [
                swarm.a1[band],
                swarm.a2[band],
                swarm.a3[band],
                swarm.k[band],
            ] = coefficients.parts();
            let mut filter = Svf::default();
            let (mut square, mut sum) = (0.0, 0.0);
            for n in 0..16_384 {
                let input = if n == 0 { 1.0 } else { 0.0 };
                let y = f64::from(filter.band(&coefficients, input));
                square += y * y;
                sum += y.abs();
            }
            // Equal power an octave (pink) before the tilt; white in
            // [-1, 1] has the mean square 1/3.
            let weight = SWARM_RMS * level / libm::sqrt(power * square / 3.0);
            swarm.weight[band] = weight as f32;
            swarm.l1 += weight * sum * f64::from(SWARM_CAP) * 1.01;
        }
        swarm
    }
}

/// How many samples the bursts are drawn for at a time (their levels move
/// in a line between; the shortest burst is far longer).
const SWARM_STEP: u32 = 8;

/// A sounding swarm on one side, laid out by operation so that the compiler
/// can take the bands together.
#[derive(Clone, Copy, Debug, Default)]
struct SwarmSide {
    wait: [f32; SWARM_BANDS],
    sum: [f32; SWARM_BANDS],
    smooth: [f32; SWARM_BANDS],
    level: [f32; SWARM_BANDS],
    slope: [f32; SWARM_BANDS],
    ic1: [f32; SWARM_BANDS],
    ic2: [f32; SWARM_BANDS],
    left: u32,
    noise: SplitMix64,
    draws: SplitMix64,
}

/// A sounding swarm: both sides, each with its own draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct SwarmState {
    sides: [SwarmSide; 2],
}

impl SwarmState {
    /// A swarm already busy, drawn from the note's parts.
    #[must_use]
    pub fn start(swarm: &Swarm, parts: [u64; 3]) -> Self {
        let stream =
            |salt: u64| SplitMix64::from_parts(&[parts[0], parts[1], parts[2], 0x7377, salt]);
        let mut state = Self::default();
        for (place, side) in state.sides.iter_mut().enumerate() {
            side.noise = stream(place as u64);
            side.draws = stream(2 + place as u64);
            for band in 0..swarm.count {
                side.wait[band] = (f64::from(side.draws.next_unit_f32()) * swarm.gap[band]) as f32;
                side.sum[band] = swarm.mean;
                side.smooth[band] = swarm.mean;
            }
        }
        state
    }

    /// One side's sample; `gain` is each band's weight now.
    #[inline]
    #[allow(clippy::needless_range_loop)]
    pub fn tick(&mut self, swarm: &Swarm, side: usize, gain: &[f32; SWARM_BANDS]) -> f32 {
        let side = &mut self.sides[side];
        if side.left == 0 {
            side.step(swarm, gain);
        }
        side.left -= 1;
        let white = side.noise.next_signed_f32();
        // [`Svf::band`] on every band.
        let mut out = [0.0_f32; SWARM_BANDS];
        for band in 0..SWARM_BANDS {
            let input = white * side.level[band];
            side.level[band] += side.slope[band];
            let v3 = input - side.ic2[band];
            let v1 = swarm.a1[band] * side.ic1[band] + swarm.a2[band] * v3;
            let v2 = side.ic2[band] + swarm.a2[band] * side.ic1[band] + swarm.a3[band] * v3;
            side.ic1[band] = 2.0 * v1 - side.ic1[band];
            side.ic2[band] = 2.0 * v2 - side.ic2[band];
            out[band] = swarm.k[band] * v1;
        }
        (out[0] + out[1] + out[2] + out[3]) + (out[4] + out[5] + out[6] + out[7])
    }
}

impl SwarmSide {
    /// Draw the bursts of the next [`SWARM_STEP`] samples.
    #[allow(clippy::needless_range_loop)]
    fn step(&mut self, swarm: &Swarm, gain: &[f32; SWARM_BANDS]) {
        let first = self.level == [0.0; SWARM_BANDS];
        self.left = SWARM_STEP;
        for band in 0..swarm.count {
            self.wait[band] -= SWARM_STEP as f32;
            while self.wait[band] <= 0.0 {
                let strength = self.draws.next_unit_f32();
                self.sum[band] += 3.0 * strength * strength;
                let rest = 1.0 - f64::from(self.draws.next_unit_f32());
                self.wait[band] += (-libm::log(rest) * swarm.gap[band]) as f32;
            }
            self.sum[band] = flush(self.sum[band] * swarm.decay[band]);
            self.smooth[band] =
                flush(self.smooth[band] + swarm.pole[band] * (self.sum[band] - self.smooth[band]));
            let level = gain[band] * (self.smooth[band] * swarm.scale).min(SWARM_CAP);
            if first {
                self.level[band] = level;
            }
            self.slope[band] = (level - self.level[band]) / SWARM_STEP as f32;
            self.ic1[band] = flush(self.ic1[band]);
            self.ic2[band] = flush(self.ic2[band]);
        }
    }
}

/// S6h: an FM piano (the author: "not a classical piano, an FM piano"):
/// the voice's pair (carrier at the note, modulator at `ratio`) is its
/// body, and a bell pair on the same carrier (its modulator at
/// `bell_ratio`, a ratio off the harmonics) rings briefly at the strike.
/// The engine dies away itself, low notes longer ([`FmPiano::sustain`]);
/// the touch deepens both indexes and the bell's share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmPiano {
    /// Seconds the body and the bell take to fall 60 dB at
    /// [`FM_PIANO_HZ`].
    pub decay_s: f64,
    pub bell_decay_s: f64,
    pub bell_ratio: f64,
    /// The bell's index (radians) and its share of the note at full touch.
    pub bell_index: f64,
    pub bell: f64,
    /// How far the indexes and the bell follow the strength: × `1 − touch
    /// + touch·v`.
    pub touch: f64,
}

/// S6h: an FM piano's decays are given at this pitch and scale as
/// `(f/262)^-0.6` within [`FM_PIANO_SUSTAIN_RANGE`].
pub const FM_PIANO_HZ: f64 = 262.0;
const FM_PIANO_KEY: f64 = 0.6;
pub const FM_PIANO_SUSTAIN_RANGE: (f64, f64) = (0.4, 2.2);

impl FmPiano {
    /// How much longer a note rings at a pitch.
    #[must_use]
    pub fn sustain(frequency: f64) -> f64 {
        libm::pow(frequency / FM_PIANO_HZ, -FM_PIANO_KEY)
            .clamp(FM_PIANO_SUSTAIN_RANGE.0, FM_PIANO_SUSTAIN_RANGE.1)
    }

    /// The touch's share at a strength.
    #[must_use]
    pub fn touched(&self, velocity: f64) -> f64 {
        1.0 - self.touch + self.touch * velocity.clamp(0.0, 1.0)
    }

    /// Seconds the slower of the two parts takes to fall 60 dB at a pitch.
    #[must_use]
    pub fn decay_at(&self, frequency: f64) -> f64 {
        self.decay_s.max(self.bell_decay_s) * Self::sustain(frequency)
    }
}

/// S6h: a breaking wave (the author: "the wave crest's breaking texture"):
/// many small hits of water, each a share drawn at random that dies with
/// the time constant [`CRASH_HIT_S`], their sum the band's level. They
/// come `peak` a second at the break, thinning with the time constant
/// `tau_s` to `floor` a second (the foam). The level is the sum over `√(m·m₀)` (`m` its mean
/// now, `m₀` at the break), so the dense crash sounds at about 1 and the
/// foam falls as the square root of its density; at most [`CRASH_CAP`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crash {
    pub peak: f64,
    pub tau_s: f64,
    pub floor: f64,
}

/// S6h / wave-refinement: a water-splash hit dies with the time constant 8 ms
/// (`e^(−1/384)` a sample), smoothed by a ~115 Hz one-pole so it has a soft
/// liquid onset instead of a sharp step click, and the crash's level is held
/// under [`CRASH_CAP`].
pub const CRASH_HIT_S: f64 = 0.008;
pub const CRASH_HIT_DECAY: f32 = 0.997_399_2;
pub const CRASH_SMOOTH_POLE: f32 = 0.015;
pub const CRASH_CAP: f32 = 3.0;

impl Crash {
    /// The hits' chance a sample and the level's scale `t` seconds after
    /// the break.
    #[must_use]
    #[inline(never)]
    pub fn at(&self, since_s: f64) -> (f32, f32) {
        let density =
            self.floor + (self.peak - self.floor) * libm::exp(-since_s / self.tau_s.max(1e-3));
        let mean = |density: f64| (0.5 * density * CRASH_HIT_S).max(1e-9);
        (
            (density / SAMPLE_RATE_HZ) as f32,
            (1.0 / libm::sqrt(mean(density) * mean(self.peak))) as f32,
        )
    }
}

/// S6h: the sea's ground (the author: "the whole sea moving underneath"):
/// each of a wide procedural noise's two streams swells with `count` far
/// waves, each a raised cosine cubed at whole cycles a loop (its period
/// drawn about `samples`, its phase drawn, from the layer and the side),
/// so the streams move apart and never fall below `1 − depth`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swells {
    pub count: u64,
    pub samples: f64,
    pub depth: f32,
}

/// S6g: a noise's level churning irregularly (the author heard a wave
/// swelling smoothly as a PSG's noise): a value drawn from the layer and the
/// loop position every `knot` samples (whole knots a loop, so the seam
/// closes), joined smoothly; the level is `1 − depth + depth·value`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Churn {
    pub depth: f32,
    pub knot_samples: u64,
}

/// A Shepard voice: its octaves, its bell's width (octaves) and the
/// harmonics `(multiple, strength)` of each component (S6b).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShepardVoice {
    pub octaves: u32,
    pub width: f64,
    pub harmonics: [(f64, f64); MAX_SHEPARD_HARMONICS],
    pub harmonic_count: usize,
    /// S6d: the formants that weight the partials (none for `None`), each
    /// component's pitch drift (cents) and level swell (a share).
    pub vowel: Option<[f64; 3]>,
    pub drift_cents: f64,
    pub tremble: f64,
}

/// The share of a partial at `hz` that a vowel's formants leave: a
/// resonance around each formant (the widths below, the formant gains),
/// at least [`VOWEL_FLOOR`], at most 1.
#[must_use]
pub fn vowel_weight(formants: &[f64; 3], hz: f64) -> f64 {
    let mut sum = 0.0;
    for band in 0..3 {
        let distance = (hz - formants[band]) / VOWEL_WIDTH_HZ[band];
        sum += FORMANT_GAIN[band] / (1.0 + distance * distance);
    }
    VOWEL_FLOOR + (1.0 - VOWEL_FLOOR) * sum.min(1.0)
}

/// The widths (Hz) of the resonances of [`vowel_weight`] and its floor.
const VOWEL_WIDTH_HZ: [f64; 3] = [220.0, 260.0, 360.0];
pub const VOWEL_FLOOR: f64 = 0.12;

/// Harmonics a Shepard component may have.
pub const MAX_SHEPARD_HARMONICS: usize = 6;

/// The formant band-passes for formants `hz`.
#[must_use]
pub fn formant_bands(hz: [f64; 3], wide: f64) -> [SvfCoefficients; 3] {
    std::array::from_fn(|band| {
        SvfCoefficients::new(hz[band], hz[band] / (wide * FORMANT_BANDWIDTH_HZ[band]))
    })
}

/// The formants a share `m` (0 to 1) of the way from one vowel to another.
#[must_use]
pub fn formants_between(from: [f64; 3], to: [f64; 3], m: f64) -> [f64; 3] {
    std::array::from_fn(|band| from[band] + (to[band] - from[band]) * m)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvelopeSamples {
    pub attack: u32,
    /// `None` holds the attack's peak until the release.
    pub decay: Option<u32>,
    pub sustain_milli: u32,
    pub release: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedVoice {
    pub id: String,
    pub engine: Engine,
    pub envelope: EnvelopeSamples,
    pub register_cents: Option<[i32; 2]>,
    pub register_hz: Option<[f64; 2]>,
    /// The voice's own gain (a factor), its sway (depth, Hz), its release
    /// in a line (samples) and whether the loudness leaves it out.
    pub trim: f64,
    pub sway: Option<[f64; 2]>,
    pub legato: Option<u32>,
    pub apart: bool,
    /// A Shepard voice's octaves, bell width (octaves) and each
    /// component's harmonics, for the procedural glide; `None` for the
    /// other methods.
    pub shepard: Option<ShepardVoice>,
    /// The measured level as a power factor (`10^(level_cdb / 1000)`).
    pub level: f64,
    /// The share sent to the reverb (S6d).
    pub reverb: f32,
    /// S6e: the width `w` (0 for a voice that sounds from one place) and
    /// the two factors of its channels, `c = 1/√(1+w²)` and `c·w`:
    /// left = c·(sum + w·difference), right = c·(sum − w·difference).
    pub width: f32,
    pub width_gains: [f32; 2],
    /// The largest share of [`Self::peak`] either channel reaches with
    /// the width (1 without).
    pub width_bound: f64,
}

/// S6e: whether a method can sound wide (its parts fall in two groups).
#[must_use]
pub fn widens(engine: &Engine) -> bool {
    match engine {
        Engine::Additive { .. }
        | Engine::Formant { .. }
        | Engine::Noise { .. }
        | Engine::Fm { piano: Some(_), .. } => true,
        Engine::Subtractive { drive, .. } => *drive <= 1.0,
        _ => false,
    }
}

/// The largest absolute value of a linear filter's response to an input in
/// [-1, 1]: the sum of its absolute impulse response over `samples`, with a
/// margin for the rest.
#[must_use]
pub fn impulse_l1(samples: usize, mut filter: impl FnMut(f32) -> f32) -> f64 {
    let mut sum = 0.0_f64;
    for n in 0..samples {
        let input = if n == 0 { 1.0 } else { 0.0 };
        sum += f64::from(filter(input).abs());
    }
    sum * 1.01
}

/// PolyBLEP saws and squares stay within this of ±1.
pub const BLEP_PEAK: f64 = 1.05;

impl PreparedVoice {
    /// The largest absolute output of the engine before the envelope, in
    /// either channel (S6e: with the width's lean).
    #[must_use]
    pub fn peak(&self) -> f64 {
        self.mono_peak() * self.width_bound
    }

    fn mono_peak(&self) -> f64 {
        match &self.engine {
            Engine::Additive { .. } | Engine::Modal { strike: None, .. } => 1.0,
            Engine::Karplus {
                pick,
                slide,
                sympathetic,
                ..
            } => {
                // S6g: each sympathetic string starts within [-1, 1] and
                // only loses.
                1.0 + 2.0 * f64::from(*sympathetic)
                    + [pick, slide]
                        .into_iter()
                        .flatten()
                        .map(|noise| f64::from(noise.level) * noise.l1)
                        .sum::<f64>()
            }
            Engine::Modal {
                strike: Some(strike),
                tap,
                ..
            } => {
                let tap = tap.map_or(0.0, |tap| f64::from(tap.level) * tap.l1);
                1.0 + f64::from(strike.level) * strike.l1 + tap
            }
            Engine::Fm {
                strike: Some(strike),
                ..
            } => 1.0 + f64::from(strike.level) * strike.l1,
            Engine::Fm { strike: None, .. } => 1.0,
            // The valve holds each channel.
            Engine::Subtractive {
                horn: Some(horn), ..
            } => 1.0 / f64::from(horn.push) + horn_edge(horn),
            Engine::Subtractive {
                l1,
                drive,
                noise,
                rosin_boost,
                ..
            } => {
                // The drive's tanh holds its input within 1/tanh(drive).
                let input = if *drive > 1.0 {
                    BLEP_PEAK.max(1.0 / libm::tanh(f64::from(*drive)))
                } else {
                    BLEP_PEAK + f64::from(noise * rosin_boost) * pink_l1()
                };
                input * l1
            }
            Engine::Formant {
                l1,
                breath,
                breath_l1,
                onset_breath,
                release_breath,
                chest,
                ..
            } => formant_peak(
                *l1,
                *chest,
                *breath,
                onset_breath.max(*release_breath),
                *breath_l1,
            ),
            Engine::Noise {
                l1,
                low,
                bubbles,
                crash,
                ..
            } => {
                // S6h: the hits hold the band under their cap.
                let hits = if crash.is_some() {
                    f64::from(CRASH_CAP)
                } else {
                    1.0
                };
                l1 * hits
                    + low.map_or(0.0, |low| f64::from(low.level) * low.l1)
                    + bubbles.map_or(0.0, |bubbles| f64::from(bubbles.level) * BUBBLE_POOL as f64)
            }
        }
    }

    /// The voice's usual peak for the loudness estimate: [`Self::peak`] with
    /// its noises (a plucked string's pick, a formant voice's breath)
    /// counted at their usual peak rather than their bound, which noise
    /// never reaches.
    #[must_use]
    pub fn typical_peak(&self) -> f64 {
        // A drum's or a wave's top lasts an instant and stays this far under
        // its usual peak measured alone.
        let short = if self.apart { APART_PEAK } else { 1.0 };
        short * self.mono_typical_peak() * self.width_bound
    }

    fn mono_typical_peak(&self) -> f64 {
        match &self.engine {
            // The pick is apart ([`Self::pick_burst`]); the scrape sounds
            // only while the pitch moves.
            Engine::Karplus { .. } => 1.0,
            Engine::Subtractive {
                horn: Some(horn), ..
            } => {
                // The edge is gone in some tens of milliseconds.
                HORN_PEAK * (1.0 / f64::from(horn.push)).min(1.0) + 0.3 * horn_edge(horn)
            }
            Engine::Subtractive {
                l1,
                drive,
                noise,
                rosin_boost,
                ..
            } if *drive <= 1.0 => {
                (BLEP_PEAK + f64::from(noise * rosin_boost) * pink_typical()) * l1
            }
            Engine::Formant {
                l1,
                breath,
                breath_typical,
                chest,
                voices,
                lead,
                ..
            } => {
                // Many singers add as power, and an evened level is far
                // under its bound; the shared table's songs keep the bound
                // of singers in step.
                let crowd = 1.0 / libm::sqrt((*voices + lead.men).max(1) as f64);
                let crowd = if *lead != Lead::default() {
                    0.5 * crowd
                } else if self.trim != 1.0 {
                    crowd
                } else {
                    1.0
                };
                crowd * BLEP_PEAK * (l1 + f64::from(*chest)) + f64::from(*breath) * breath_typical
            }
            // A drum's modes never meet at their tops, and the slap is noise.
            Engine::Modal { strike, tap, .. } if self.apart => {
                let [slap, tap] =
                    [strike, tap].map(|x| x.map_or(0.0, |x| f64::from(x.level) * x.typical));
                let (slap, tap) = (SLAP_SHARE * slap, TAP_SHARE * tap);
                libm::sqrt(DRUM_PEAK * DRUM_PEAK + slap * slap + tap * tap)
            }
            Engine::Noise {
                typical,
                low,
                bubbles,
                ..
            } => {
                let low = low.map_or(0.0, |low| f64::from(low.level) * low.typical);
                let bubbles = bubbles.map_or(0.0, |bubbles| bubbles.typical);
                libm::sqrt(typical * typical + low * low + bubbles * bubbles)
            }
            _ => self.mono_peak(),
        }
    }

    /// A plucked string's pick noise for the loudness estimate: its usual
    /// peak and how long it lasts (until it has fallen 60 dB, samples). The
    /// estimate counts it apart from the string, as a short burst at the
    /// note's start.
    #[must_use]
    pub fn pick_burst(&self) -> Option<(f64, u64)> {
        match &self.engine {
            Engine::Karplus {
                pick: Some(pick), ..
            } => Some((
                f64::from(pick.level) * pick.typical,
                libm::ceil(pick.decay_s * SAMPLE_RATE_HZ) as u64,
            )),
            _ => None,
        }
    }

    /// A step of [`Self::decay_steps`] as a share of [`Self::peak`] for the
    /// loudness bound: a plucked string's scrape does not die with the
    /// string, so the bound keeps it (`((1 + pick)·f + slide) / peak`).
    #[must_use]
    pub fn bound_factor(&self, factor: f64) -> f64 {
        match &self.engine {
            Engine::Karplus { pick, slide, .. } if pick.is_some() || slide.is_some() => {
                let part = |noise: &Option<Strike>| {
                    noise.map_or(0.0, |noise| f64::from(noise.level) * noise.l1)
                };
                ((1.0 + part(pick)) * factor + part(slide)) / self.peak()
            }
            _ => factor,
        }
    }

    /// Whether the voice is held (no fixed decay of its own).
    #[must_use]
    pub fn sustains(&self) -> bool {
        match self.engine {
            Engine::Additive { .. } | Engine::Subtractive { .. } | Engine::Formant { .. } => {
                self.envelope.decay.is_none() || self.envelope.sustain_milli > 0
            }
            _ => false,
        }
    }

    /// Seconds in which the engine itself falls 60 dB (the slowest mode of a
    /// modal voice, a noise hit), whatever the envelope does.
    fn engine_decay_s(&self, frequency: f64) -> Option<f64> {
        match &self.engine {
            // S6h: an FM piano's slower part at the note's pitch.
            Engine::Fm {
                piano: Some(piano), ..
            } => Some(piano.decay_at(frequency)),
            Engine::Modal {
                modes,
                strike,
                piano,
                ..
            } => {
                // A piano's low notes ring up to this much longer.
                let longer = if piano.is_some() {
                    PIANO_DECAY_RANGE.1
                } else {
                    1.0
                };
                let modes = modes.iter().map(|mode| mode.decay_s).fold(0.0, f64::max) * longer;
                let strike = strike.map_or(0.0, |strike| strike.decay_s);
                (modes > 0.0).then_some(modes.max(strike))
            }
            Engine::Noise { decay_s, .. } => (*decay_s > 0.0).then_some(*decay_s),
            _ => None,
        }
    }

    /// Steps `(from, factor)` of an upper bound of the voice's level over a
    /// note's life (engine × envelope, before velocity), from `(0, 1)` down by
    /// halves to 1/4096 (none for a reversed attack, which holds its engine
    /// while it swells): the envelope's decay towards its sustain, the Karplus–Strong loop,
    /// whose largest value falls by the loop gain every pass, and a modal or
    /// noise engine's own decay. A note's release only ramps down from where
    /// it is.
    #[must_use]
    pub fn decay_steps(&self, frequency: f64, reverse: bool) -> Vec<(u64, f64)> {
        let mut steps = vec![(0_u64, 1.0_f64)];
        // A reversed attack holds the engine (no decay) while the note swells.
        if reverse {
            return steps;
        }
        let envelope = &self.envelope;
        let sustain = f64::from(envelope.sustain_milli) / 1000.0;
        let envelope_decay = envelope
            .decay
            .map(|decay| f64::from(decay_factor(f64::from(decay) / SAMPLE_RATE_HZ)));
        let karplus = match self.engine {
            Engine::Karplus {
                damping, smoothing, ..
            } if damping < 1.0 => {
                let (whole, _) = karplus_period(frequency, karplus_smoothing(frequency, smoothing));
                Some((f64::from(damping), whole as u64 + 2))
            }
            _ => None,
        };
        let engine_decay = self
            .engine_decay_s(frequency)
            .map(|seconds| f64::from(decay_factor(seconds)));
        // S6f: a resonator's modes each die at their own rate (a piano's
        // aftersound is a small share of its strike), so its bound falls as
        // the sum of its modes': `Σ aₘ·dₘ^t / Σ aₘ`.
        let modes: Vec<(f64, f64)> = match &self.engine {
            Engine::Modal { modes, piano, .. } => modes
                .iter()
                .map(|mode| {
                    let longer = if piano.is_some() && mode.ratio > 0.0 {
                        Piano::sustain(frequency)
                    } else {
                        1.0
                    };
                    let decay = mode.decay_s * longer;
                    (
                        mode.strength,
                        if decay > 0.0 {
                            libm::log(f64::from(decay_factor(decay)))
                        } else {
                            0.0
                        },
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let total: f64 = modes.iter().map(|mode| mode.0).sum();
        let modal_level = |samples: f64| {
            modes
                .iter()
                .map(|&(strength, rate)| strength * libm::exp(rate * samples))
                .sum::<f64>()
                / total
        };
        for halving in 1..=12 {
            let level = libm::ldexp(1.0, -halving);
            let by_envelope = match envelope_decay {
                Some(factor) if level > sustain && factor < 1.0 && factor > 0.0 => {
                    let samples = libm::ceil(
                        libm::log((level - sustain) / (1.0 - sustain)) / libm::log(factor),
                    );
                    Some(u64::from(envelope.attack) + samples.max(0.0) as u64 + 1)
                }
                _ => None,
            };
            let by_loop = karplus.and_then(|(damping, pass)| {
                (damping > 0.0).then(|| {
                    pass * libm::ceil(libm::log(level) / libm::log(damping)).max(0.0) as u64
                })
            });
            // The strike (≤ a few ms) is over before the engine starts falling.
            let by_engine = if total > 0.0 && modes.iter().all(|mode| mode.1 < 0.0) {
                // The first sample (a power of two apart, then halved
                // down) where the modes' sum is below the level.
                let mut high = 1.0_f64;
                while modal_level(high) > level && high < 1e9 {
                    high *= 2.0;
                }
                let mut low = 0.0_f64;
                while high - low > 1.0 {
                    let middle = libm::floor(0.5 * (low + high));
                    if modal_level(middle) > level {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                Some(STRIKE_SAMPLES_MAX + high as u64)
            } else {
                engine_decay.and_then(|factor| {
                    (factor > 0.0 && factor < 1.0).then(|| {
                        STRIKE_SAMPLES_MAX + libm::ceil(libm::log(level) / libm::log(factor)) as u64
                    })
                })
            };
            let at = [by_envelope, by_loop, by_engine]
                .into_iter()
                .flatten()
                .min();
            match at {
                Some(at) => steps.push((at, level)),
                None => break,
            }
        }
        steps
    }

    pub fn from_patch(patch: &VoicePatch) -> Result<Self, String> {
        patch.validate()?;
        let int = |name: &str| -> i64 {
            patch
                .params
                .get(name)
                .and_then(Value::as_i64)
                .unwrap_or_default()
        };
        let name = |key: &str| -> &str {
            patch
                .params
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let rows = |key: &str| -> Vec<[i64; 3]> {
            patch
                .params
                .get(key)
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| {
                            let row = row.as_array()?;
                            Some([
                                row.first()?.as_i64()?,
                                row.get(1)?.as_i64()?,
                                row.get(2)?.as_i64()?,
                            ])
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut shepard = None;
        let engine = match patch.algorithm {
            VoiceAlgorithm::Additive => Engine::Additive {
                partials: rows("partials")
                    .into_iter()
                    .map(|[ratio, strength, offset]| PartialSpec {
                        ratio: ratio as f64 / 1000.0,
                        offset_hz: offset as f64 / 1000.0,
                        strength: strength as f64 / 1000.0,
                        decay_s: 0.0,
                    })
                    .collect(),
                chorus_cents: int("chorus_cents_x100") as f64 / 100.0,
                shimmer: int("shimmer_milli") as f64 / 1000.0,
            },
            VoiceAlgorithm::Subtractive => {
                let q = 0.6 + 0.6 * int("resonance_milli") as f64 / 1000.0;
                let cutoff_hz = int("cutoff_hz") as f64;
                let sweep_octaves = int("sweep_cents_x100") as f64 / 120_000.0;
                // Include the darkest touch and the open sweep, sampling
                // between them in quarter-octave steps.
                let quarters = libm::ceil(4.0 * sweep_octaves) as i32;
                let l1 = (0..=quarters)
                    .map(|quarter| {
                        let hz = cutoff_hz * libm::exp2(f64::from(quarter) / 4.0);
                        let coefficients = SvfCoefficients::new(hz, q);
                        let mut filter = Svf::default();
                        let samples = if quarter == 0 { 16_384 } else { 4096 };
                        impulse_l1(samples, |x| filter.low(&coefficients, x))
                    })
                    .chain([0.65, libm::exp2(-0.5), libm::exp2(-0.25)].map(|touch| {
                        let coefficients = SvfCoefficients::new(cutoff_hz * touch, q);
                        let mut filter = Svf::default();
                        impulse_l1(16_384, |x| filter.low(&coefficients, x))
                    }))
                    .fold(0.0, f64::max);
                Engine::Subtractive {
                    square: name("waveform") == "square",
                    oscillators: int("oscillators").clamp(1, 8) as usize,
                    detune_cents: int("detune_cents_x100") as f64 / 100.0,
                    cutoff_hz,
                    q,
                    drive: 1.0 + int("drive_milli") as f32 / 1000.0,
                    sweep_octaves,
                    sweep_s: int("sweep_ms") as f64 / 1000.0,
                    drift_cents: int("drift_cents_x100") as f64 / 100.0,
                    vibrato_cents: int("vibrato_cents_x100") as f64 / 100.0,
                    vibrato_delay_s: int("vibrato_delay_ms") as f64 / 1000.0,
                    noise: int("noise_milli") as f32 / 1000.0,
                    rosin_boost: if patch.id.starts_with("strings.") {
                        3.2
                    } else {
                        1.0
                    },
                    sub: int("sub_milli") as f32 / 1000.0,
                    scoop_cents: int("scoop_cents_x100") as f64 / 100.0,
                    scoop_s: int("scoop_ms") as f64 / 1000.0,
                    track: int("track_milli") as f64 / 1000.0,
                    portamento_s: int("portamento_ms") as f64 / 3000.0,
                    sides: match int("sides_milli") {
                        0 => 1.0,
                        milli => milli as f32 / 1000.0,
                    },
                    centre_hz: int("centre_hz") as f64,
                    horn: (int("blow_ms") > 0).then(|| Horn {
                        blow_s: int("blow_ms") as f64 / 1000.0,
                        hold: int("hold_milli") as f64 / 1000.0,
                        touch_octaves: int("touch_cents_x100") as f64 / 120_000.0,
                        push: (int("push_milli") as f32 / 1000.0).max(0.1),
                        bell: int("bell_milli") as f32 / 1000.0,
                        bell_hz: int("bell_hz") as f64,
                        edge: int("edge_milli") as f32 / 1000.0,
                        edge_hz: int("edge_hz") as f64,
                        edge_s: int("edge_ms") as f64 / 1000.0,
                        fall_cents: int("fall_cents_x100") as f64 / 100.0,
                    }),
                    l1,
                }
            }
            VoiceAlgorithm::Fm2 => {
                let noise = int("noise_milli") as f32 / 1000.0;
                Engine::Fm {
                    ratio: int("ratio_milli") as f64 / 1000.0,
                    index: int("index_milli") as f64 / 1000.0,
                    index_rate: int("index_decay_milli") as f64 / 1000.0,
                    strike: (noise > 0.0).then(|| {
                        strike(noise, FM_STRIKE_BAND.0, FM_STRIKE_BAND.1, FM_STRIKE_BAND.2)
                    }),
                    piano: (int("body_decay_ms") > 0).then(|| FmPiano {
                        decay_s: int("body_decay_ms") as f64 / 1000.0,
                        bell_decay_s: int("bell_decay_ms") as f64 / 1000.0,
                        bell_ratio: int("bell_ratio_milli") as f64 / 1000.0,
                        bell_index: int("bell_index_milli") as f64 / 1000.0,
                        bell: int("bell_milli") as f64 / 1000.0,
                        touch: int("touch_milli") as f64 / 1000.0,
                    }),
                }
            }
            VoiceAlgorithm::KarplusStrong | VoiceAlgorithm::Sawari => {
                let brightness = int("brightness_milli") as f32 / 1000.0;
                let pick = int("pick_noise_milli") as f32 / 1000.0;
                let slide = int("slide_noise_milli") as f32 / 1000.0;
                Engine::Karplus {
                    damping: int("damping_milli") as f32 / 1000.0,
                    smoothing: 0.5 * (1.0 - brightness),
                    excitation: 0.1 + 0.9 * brightness,
                    pick_milli: int("pick_position_milli") as u32,
                    buzz: int("buzz_milli") as f32 / 1000.0,
                    pick: (pick > 0.0).then(|| {
                        strike(
                            pick,
                            PICK_NOISE_BAND.0,
                            PICK_NOISE_BAND.1,
                            PICK_NOISE_BAND.2,
                        )
                    }),
                    slide: (slide > 0.0)
                        .then(|| strike(slide, SLIDE_NOISE_BAND.0, SLIDE_NOISE_BAND.1, 0.0)),
                    sympathetic: if patch.algorithm == VoiceAlgorithm::Sawari {
                        int("sympathetic_milli") as f32 / 1000.0
                    } else {
                        0.0
                    },
                }
            }
            VoiceAlgorithm::Modal => {
                let hammer = int("hammer_milli") as f32 / 1000.0;
                let stretch = int("stretch_ppm") as f64 / 1_000_000.0;
                Engine::Modal {
                    // S6f: the soundboard's modes after the strings', at a
                    // pitch of their own (ratio 0).
                    modes: rows("modes")
                        .into_iter()
                        .map(|[ratio, strength, decay_ms]| PartialSpec {
                            ratio: ratio as f64 / 1000.0,
                            offset_hz: 0.0,
                            strength: strength as f64 / 1000.0,
                            decay_s: decay_ms as f64 / 1000.0,
                        })
                        .chain(rows("board").into_iter().map(|[hz, strength, decay_ms]| {
                            PartialSpec {
                                ratio: 0.0,
                                offset_hz: hz as f64,
                                strength: strength as f64 / 1000.0,
                                decay_s: decay_ms as f64 / 1000.0,
                            }
                        }))
                        .collect(),
                    piano: (stretch > 0.0).then_some(Piano {
                        stretch,
                        hardness: int("hardness_milli") as f64 / 1000.0,
                    }),
                    sweep: (int("pitch_drop_cents_x100") > 0 && int("drop_ms") > 0).then(|| {
                        Sweep {
                            depth: libm::exp2(int("pitch_drop_cents_x100") as f64 / 120_000.0)
                                - 1.0,
                            tau_s: int("drop_ms") as f64 / 3000.0,
                        }
                    }),
                    strike: (hammer > 0.0).then(|| {
                        let or = |value: i64, usual: f64| {
                            if value > 0 { value as f64 } else { usual }
                        };
                        let decay_s = match int("strike_ms") {
                            0 => HAMMER_BAND.2,
                            ms => ms as f64 / 1000.0,
                        };
                        strike(
                            hammer,
                            or(int("strike_low_hz"), HAMMER_BAND.0),
                            or(int("strike_high_hz"), HAMMER_BAND.1),
                            decay_s,
                        )
                    }),
                    tap: (int("tap_milli") > 0).then(|| {
                        strike(
                            int("tap_milli") as f32 / 1000.0,
                            int("tap_low_hz") as f64,
                            int("tap_high_hz") as f64,
                            int("tap_ms") as f64 / 1000.0,
                        )
                    }),
                    contact: int("mallet_milli") as f64 / 1000.0,
                    opens: patch
                        .params
                        .get("opens_ms")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|row| {
                            row.get(0).and_then(Value::as_i64).unwrap_or_default() as f64 / 1000.0
                        })
                        .collect(),
                }
            }
            VoiceAlgorithm::Membrane => {
                let decay = int("decay_ms") as f64 / 1000.0;
                Engine::Modal {
                    modes: MEMBRANE_MODES
                        .iter()
                        .map(|&(ratio, strength, decay_scale)| PartialSpec {
                            ratio,
                            offset_hz: 0.0,
                            strength,
                            decay_s: decay * decay_scale,
                        })
                        .collect(),
                    tap: None,
                    piano: None,
                    contact: MALLET_CONTACT,
                    opens: Vec::new(),
                    sweep: Some(Sweep {
                        depth: libm::exp2(int("pitch_drop_cents_x100") as f64 / 120_000.0) - 1.0,
                        tau_s: int("drop_ms") as f64 / 3000.0,
                    }),
                    strike: Some(strike(
                        MEMBRANE_STRIKE.0,
                        MEMBRANE_STRIKE.1,
                        MEMBRANE_STRIKE.2,
                        MEMBRANE_STRIKE.3,
                    )),
                }
            }
            VoiceAlgorithm::Formant => {
                let vowel = |key: &str| {
                    VOWELS
                        .iter()
                        .find(|(id, _)| *id == name(key))
                        .map_or(VOWELS[0].1, |(_, formants)| *formants)
                };
                // S6f: a man's formants lie lower.
                let scale = int("formant_scale_milli") as f64 / 1000.0;
                let (from, to) = (
                    vowel("vowel").map(|hz| hz * scale),
                    vowel("vowel_to").map(|hz| hz * scale),
                );
                let vowel_cycles = int("vowel_cycles") as u64;
                let gains = FORMANT_GAIN.map(|gain| gain as f32);
                // The largest response at nine points of the move (it is
                // slow: a few turns a loop).
                let points = if vowel_cycles > 0 && from != to { 8 } else { 0 };
                // The L1 norm is convex in the gains of F2 and F3, so
                // its maximum over the touch range is at one of the ends.
                let tract = int("tract_milli") as f64 / 1000.0;
                let wide = match int("band_milli") {
                    0 => 1.0,
                    milli => milli as f64 / 1000.0,
                };
                let l1 = (0..=points)
                    .flat_map(|point| [(point, 1.0), (point, tract)])
                    .filter(|&(_, size)| size > 0.0)
                    .flat_map(|(point, size)| {
                        let formants = formants_between(from, to, f64::from(point) / 8.0);
                        let bands = formant_bands(formants.map(|hz| hz * size), wide);
                        [0.75, 1.0].map(|touch| {
                            let gains = [gains[0], gains[1] * touch, gains[2] * touch];
                            let mut filters = [Svf::default(); 3];
                            impulse_l1(16_384, |x| {
                                (0..3)
                                    .map(|band| gains[band] * filters[band].band(&bands[band], x))
                                    .sum()
                            })
                        })
                    })
                    .fold(0.0, f64::max)
                    * 1.05;
                let side_l1 = (0..=points)
                    .flat_map(|point| {
                        let bands =
                            formant_bands(formants_between(from, to, f64::from(point) / 8.0), wide);
                        // As for the mid filter, the absolute response is
                        // convex in the touch-dependent F2 gain.
                        [0.75, 1.0].map(|touch| {
                            let [mut first, mut second] = [Svf::default(); 2];
                            impulse_l1(16_384, |x| {
                                gains[0] * first.band(&bands[0], x)
                                    + (0.5 * (gains[1] * touch)) * second.band(&bands[1], x)
                            })
                        })
                    })
                    .fold(0.0, f64::max)
                    * 1.05;
                let breath_band = SvfCoefficients::band(BREATH_HIGH_BAND.0, BREATH_HIGH_BAND.1);
                let start = formant_bands(from, wide);
                let mut formants = [Svf::default(); 3];
                let through_formants = colored_band_typical(NoiseColor::Pink, |_, x| {
                    (0..3)
                        .map(|band| gains[band] * formants[band].band(&start[band], x))
                        .sum()
                });
                let high =
                    colored_band_typical(NoiseColor::Pink, |band, x| band.band(&breath_band, x));
                let chest = int("chest_milli") as f64 / 1000.0;
                let floor = int("floor_milli") as f64 / 1000.0;
                let lead = Lead {
                    open_s: int("open_ms") as f64 / 1000.0,
                    floor,
                    even: int("even_milli") as f64 / 1000.0,
                    // The weakest of 25 pitches over the register.
                    least: patch.register_hz.map_or(0.0, |[low, high]| {
                        let span = f64::from(high) / f64::from(low);
                        (0..=24)
                            .map(|step| {
                                let hz = f64::from(low) * libm::pow(span, f64::from(step) / 24.0);
                                [from, to]
                                    .map(|vowel| {
                                        halves_power(vowel, [tract, wide], floor * hz, chest, hz)
                                    })
                                    .into_iter()
                                    .fold(f64::INFINITY, f64::min)
                            })
                            .fold(f64::INFINITY, f64::min)
                    }),
                    men: int("men").clamp(0, 8) as usize,
                    men_level: int("men_milli") as f32 / 1000.0,
                    tract: int("tract_milli") as f64 / 1000.0,
                    aspirate: int("aspirate_ms") as f64 * SAMPLE_RATE_HZ / 1000.0,
                    words: int("words_milli") as f64 / 1000.0,
                    late: int("vibrato_late_ms") as f64 * SAMPLE_RATE_HZ / 1000.0,
                    hall: int("hall_milli") as f32 / 1000.0,
                    crowd: int("crowd_milli") as f32 / 1000.0,
                    loose: int("loose_milli") as f64 / 1000.0,
                    jitter: int("jitter_milli") as f64 / 1000.0,
                    tilt_hz: int("tilt_hz") as f64,
                    stir: int("stir_milli") as f64 / 1000.0,
                    band: int("band_milli") as f64 / 1000.0,
                    singer: int("singer_milli") as f32 / 1000.0,
                    pulse: int("pulse_milli") as f32 / 1000.0,
                    scale: if int("singer_milli") > 0 { scale } else { 0.0 },
                };
                let singers = if lead.singer > 0.0 {
                    let band = singer_band(scale);
                    let mut filter = Svf::default();
                    f64::from(lead.singer) * impulse_l1(4096, |x| filter.band(&band, x))
                } else {
                    0.0
                };
                // An opening mouth and raised formants pass places the nine
                // points above do not.
                let l1 = if lead == Lead::default() {
                    l1
                } else {
                    1.1 * l1 + singers
                };
                // Two halves apart: their difference is as large as their sum.
                let side_l1 = if tract > 0.0 { l1 } else { side_l1 };
                Engine::Formant {
                    lead,
                    bands: formant_bands(from, wide),
                    gains,
                    voices: int("voices").clamp(1, 16) as usize,
                    spread_cents: int("spread_cents_x100") as f64 / 100.0,
                    from,
                    to,
                    vowel_cycles,
                    breath: int("breath_milli") as f32 / 1000.0,
                    breath_l1: colored_band_l1(NoiseColor::Pink, &breath_band)
                        * f64::from(1.0 + lead.pulse * (BREATH_PULSE_MOST - 1.0)),
                    breath_typical: through_formants + f64::from(BREATH_HIGH_SHARE) * high,
                    breath_band,
                    vibrato_cents: int("vibrato_cents_x100") as f64 / 100.0,
                    drift_cents: int("drift_cents_x100") as f64 / 100.0,
                    stagger: ms_to_samples(int("stagger_ms") as u32),
                    onset_breath: int("onset_breath_milli") as f32 / 1000.0,
                    portamento_s: int("portamento_ms") as f64 / 3000.0,
                    l1,
                    side_l1,
                    chest: int("chest_milli") as f32 / 1000.0,
                    release_breath: int("release_breath_milli") as f32 / 1000.0,
                }
            }
            VoiceAlgorithm::Noise => {
                let color = if name("color") == "brown" {
                    NoiseColor::Brown
                } else {
                    NoiseColor::Pink
                };
                let band = [int("band_low_hz") as f64, int("band_high_hz") as f64];
                let filter = SvfCoefficients::band(band[0], band[1]);
                let fall_octaves = int("fall_cents_x100") as f64 / 120_000.0;
                let fall = (fall_octaves > 0.0 && int("fall_ms") > 0)
                    .then(|| (fall_octaves, int("fall_ms") as f64 / 1000.0));
                let rise_octaves = int("rise_cents_x100") as f64 / 120_000.0;
                let rise = (rise_octaves > 0.0).then_some(rise_octaves);
                let churn_depth = int("churn_milli") as f32 / 1000.0;
                let churn = (churn_depth > 0.0 && int("churn_ms") > 0).then(|| Churn {
                    depth: churn_depth,
                    knot_samples: ((int("churn_ms") as f64 * SAMPLE_RATE_HZ / 1000.0) as u64)
                        .max(1),
                });
                // The largest output over the band's fall and rise (both
                // below the band), a quarter octave apart.
                let slow = 2.0 * int("speed_milli") as f64 / 1000.0;
                let quarters = libm::ceil(4.0 * (fall_octaves + rise_octaves + slow)) as i32;
                let l1 = (0..=quarters)
                    .map(|quarter| {
                        let down = libm::exp2(-f64::from(quarter) / 4.0);
                        if quarter == 0 {
                            colored_band_l1(color, &filter)
                        } else {
                            colored_band_l1(
                                color,
                                &SvfCoefficients::band(band[0] * down, band[1] * down),
                            )
                        }
                    })
                    .fold(0.0, f64::max);
                let low_level = int("low_milli") as f32 / 1000.0;
                let low = (low_level > 0.0).then(|| {
                    let top = int("low_hz") as f64;
                    let filter = SvfCoefficients::band(top / 3.0, top);
                    LowBand {
                        level: low_level,
                        filter,
                        l1: colored_band_l1(NoiseColor::Brown, &filter),
                        typical: colored_band_typical(NoiseColor::Brown, |band, x| {
                            band.band(&filter, x)
                        }),
                    }
                });
                let bubble_level = int("bubble_milli") as f32 / 1000.0;
                let bubbles = (bubble_level > 0.0 && int("bubbles_per_s") > 0).then(|| {
                    let mut spec = BubbleSpec {
                        rate: int("bubbles_per_s") as f64,
                        low_hz: int("bubble_low_hz") as f64,
                        high_hz: (int("bubble_high_hz") as f64).max(int("bubble_low_hz") as f64),
                        level: bubble_level,
                        typical: 0.0,
                    };
                    spec.typical = f64::from(bubble_level) * bubbles_typical(&spec);
                    spec
                });
                let swarm = (int("swarm_bands") > 0).then(|| {
                    Box::new(Swarm::new(
                        int("swarm_bands") as usize,
                        band,
                        int("swarm_tilt_cdb") as f64 / 100.0,
                        (int("swarm_overlap_milli") as f64 / 1000.0).max(0.5),
                        (int("swarm_cycles") as f64).max(1.0),
                        [int("swarm_low_ms"), int("swarm_high_ms")].map(|ms| ms as f64 / 1000.0),
                        int("swarm_touch_milli") as f64 / 1000.0,
                    ))
                });
                let (l1, typical) = match &swarm {
                    Some(swarm) => (swarm.l1, swarm.typical),
                    None => (
                        l1,
                        colored_band_typical(color, |band, x| band.band(&filter, x)),
                    ),
                };
                Engine::Noise {
                    color,
                    l1,
                    typical,
                    swarm,
                    filter,
                    decay_s: int("decay_ms") as f64 / 1000.0,
                    fizz: int("fizz_milli") as f32 / 1000.0,
                    band,
                    low,
                    fall,
                    bubbles,
                    rise,
                    churn,
                    speed: int("speed_milli") as f64 / 1000.0,
                    crash: (int("hits_per_s") > 0).then(|| Crash {
                        peak: int("hits_per_s") as f64,
                        tau_s: int("hits_ms") as f64 / 1000.0,
                        floor: (int("foam_per_s") as f64).min(int("hits_per_s") as f64),
                    }),
                    swells: (int("swells") > 0 && int("swell_ms") > 0).then(|| Swells {
                        count: int("swells") as u64,
                        samples: int("swell_ms") as f64 * SAMPLE_RATE_HZ / 1000.0,
                        depth: int("swell_milli") as f32 / 1000.0,
                    }),
                }
            }
            VoiceAlgorithm::Shepard => {
                let octaves = int("octaves").clamp(1, 10) as u32;
                let width = int("weight_width_octave_x100") as f64 / 100.0;
                let mut harmonics = [(0.0, 0.0); MAX_SHEPARD_HARMONICS];
                let mut harmonic_count = 0;
                for row in patch
                    .params
                    .get("harmonics")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(MAX_SHEPARD_HARMONICS)
                {
                    let cell = |index: usize| {
                        row.get(index).and_then(Value::as_i64).unwrap_or_default() as f64
                    };
                    harmonics[harmonic_count] = (cell(0), cell(1) / 1000.0);
                    harmonic_count += 1;
                }
                shepard = Some(ShepardVoice {
                    octaves,
                    width,
                    harmonics,
                    harmonic_count,
                    vowel: VOWELS
                        .iter()
                        .find(|(id, _)| *id == name("vowel"))
                        .map(|(_, formants)| *formants),
                    drift_cents: int("drift_cents_x100") as f64 / 100.0,
                    tremble: int("tremble_milli") as f64 / 1000.0,
                });
                // As notes: the octaves around the note under the bell.
                let low = -(i64::from(octaves) / 2);
                Engine::Additive {
                    partials: (low..low + i64::from(octaves))
                        .map(|octave| {
                            let x = octave as f64 + 0.5;
                            PartialSpec {
                                ratio: libm::ldexp(1.0, octave as i32),
                                offset_hz: 0.0,
                                strength: libm::exp(-0.5 * (x / width) * (x / width)),
                                decay_s: 0.0,
                            }
                        })
                        .filter(|partial| partial.ratio >= 0.001)
                        .collect(),
                    chorus_cents: 0.0,
                    shimmer: 0.0,
                }
            }
        };
        let count = match &engine {
            Engine::Additive { partials, .. } => partials.len(),
            Engine::Modal { modes, .. } => modes.len(),
            _ => 1,
        };
        if count == 0 || count > MAX_PARTIALS {
            return Err(format!("{}: {count} partials", patch.id));
        }
        let mut voice = Self {
            id: patch.id.clone(),
            envelope: EnvelopeSamples {
                attack: 0,
                decay: None,
                sustain_milli: 1000,
                release: MIN_RELEASE_SAMPLES,
            },
            engine,
            register_cents: patch.register_cents,
            register_hz: patch.register_hz.map(|range| range.map(f64::from)),
            trim: match patch.gain_cdb.unwrap_or(0) {
                0 => 1.0,
                gain => libm::pow(10.0, f64::from(gain) / 2000.0),
            },
            sway: patch
                .sway
                .map(|[depth, rate]| [f64::from(depth) / 1000.0, f64::from(rate) / 100.0]),
            legato: patch
                .envelope
                .legato_ms
                .map(|ms| ms_to_samples(ms).clamp(MIN_RELEASE_SAMPLES, MAX_RELEASE_SAMPLES)),
            apart: patch.apart,
            shepard,
            level: libm::pow(10.0, f64::from(patch.level_cdb) / 1000.0),
            reverb: patch.reverb_milli.unwrap_or(1000) as f32 / 1000.0,
            width: 0.0,
            width_gains: [1.0, 0.0],
            width_bound: 1.0,
        };
        voice.envelope = envelope_samples(&patch.envelope, &voice);
        // A synth bass speaks at once; the usual floor is a held tone's.
        if let (Engine::Subtractive { .. }, onset @ 1..) = (&voice.engine, int("onset_ms")) {
            voice.envelope.attack =
                ms_to_samples(patch.envelope.attack_ms).max(ms_to_samples(onset as u32));
        }
        let width = f64::from(patch.width_milli.unwrap_or(0)) / 1000.0;
        if width > 0.0 && widens(&voice.engine) {
            let norm = 1.0 / libm::sqrt(1.0 + width * width);
            voice.width = width as f32;
            voice.width_gains = [norm as f32, (norm * width) as f32];
            voice.width_bound = norm * width_reach(&voice.engine, width);
        }
        if let Some([depth, _]) = voice.sway {
            voice.width_bound *= libm::sqrt(1.0 + depth);
        }
        Ok(voice)
    }
}

/// The valve after a horn's filter: straight for a small input, at most 1 (a
/// quotient close to `tanh`, and cheap).
#[inline]
#[must_use]
pub fn valve(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// The largest |sum ± w·difference| of a wide voice as a share of its peak
/// without the width (S6e). The two groups split the parts evenly (the
/// middle part half to each), so `|sum ± w·difference| ≤ (1+w)|A| +
/// (1−w)|B|` and each group is at most its share: the partials' strengths
/// (the fundamental halved), the oscillators' count, the singers' count.
/// A formant voice's difference is its first band alone; a noise voice's
/// groups are two streams at 1/√2 each.
fn width_reach(engine: &Engine, width: f64) -> f64 {
    let split = |shares: [f64; 2]| {
        let total = shares[0] + shares[1];
        if total <= 0.0 {
            return 1.0 + width;
        }
        let (big, small) = (
            shares[0].max(shares[1]) / total,
            shares[0].min(shares[1]) / total,
        );
        (1.0 + width) * big + (1.0 - width) * small
    };
    match engine {
        Engine::Additive { partials, .. } => {
            // With the overtones' brightness at its least and at its most.
            let mut with_fundamental = [0.0_f64; 2];
            let mut overtones = [0.0_f64; 2];
            for (rank, partial) in partials.iter().enumerate() {
                if rank == 0 {
                    with_fundamental[0] += 0.5 * partial.strength;
                    with_fundamental[1] += 0.5 * partial.strength;
                } else {
                    with_fundamental[rank % 2] += partial.strength;
                    overtones[rank % 2] += partial.strength;
                }
            }
            split(with_fundamental).max(split(overtones))
        }
        Engine::Fm { piano: Some(_), .. } => 1.0 + width,
        Engine::Subtractive { oscillators, .. } => {
            let mut counts = [0.0_f64; 2];
            for index in 0..*oscillators {
                for (group, share) in oscillator_groups(index, *oscillators).iter().enumerate() {
                    counts[group] += f64::from(*share);
                }
            }
            split(counts)
        }
        Engine::Formant {
            l1,
            side_l1,
            breath,
            breath_l1,
            onset_breath,
            release_breath,
            chest,
            ..
        } => {
            let peak = formant_peak(
                *l1,
                *chest,
                *breath,
                onset_breath.max(*release_breath),
                *breath_l1,
            );
            (peak + width * BLEP_PEAK * side_l1) / peak
        }
        Engine::Noise { .. } => 2.0 / std::f64::consts::SQRT_2,
        _ => 1.0,
    }
}

/// S6e: the two groups' shares of part `index` of `count` (oscillators,
/// singers): the even ones lean left, the odd ones right, the middle one of
/// an odd count half each.
#[must_use]
pub fn oscillator_groups(index: usize, count: usize) -> [f32; 2] {
    if !count.is_multiple_of(2) && index == count / 2 {
        [0.5, 0.5]
    } else if index.is_multiple_of(2) {
        [1.0, 0.0]
    } else {
        [0.0, 1.0]
    }
}

/// A formant voice's bound: its source (the saws and the breath at its
/// most) through the formants and the chest, and the breath's high band.
fn formant_peak(l1: f64, chest: f32, breath: f32, extra: f32, breath_l1: f64) -> f64 {
    let breath = f64::from(breath * (1.0 + extra));
    (BLEP_PEAK + breath) * (l1 + f64::from(chest))
        + f64::from(BREATH_HIGH_SHARE) * breath * breath_l1
}

/// The longest strike of a modal voice's mallet (samples).
pub const STRIKE_SAMPLES_MAX: u64 = 96;

/// The mallet's width for a fundamental: `contact` of its period (a
/// quarter for a soft mallet: the upper modes sound, but muted), at most
/// 2 ms and at least `48·contact` samples (0.25 ms for a quarter). S6g: a
/// piano's hammer touches for a tenth.
#[must_use]
pub fn mallet_samples(frequency: f64, contact: f64) -> u32 {
    let floor = libm::round(48.0 * contact).max(1.0);
    libm::round(contact * SAMPLE_RATE_HZ / frequency).clamp(floor, STRIKE_SAMPLES_MAX as f64) as u32
}

/// The usual contact of a modal voice's mallet (a quarter of the period).
pub const MALLET_CONTACT: f64 = 0.25;

fn strike(level: f32, low_hz: f64, high_hz: f64, decay_s: f64) -> Strike {
    let filter = SvfCoefficients::band(low_hz, high_hz);
    Strike {
        level,
        l1: colored_band_l1(NoiseColor::Pink, &filter),
        typical: colored_band_typical(NoiseColor::Pink, |band, x| band.band(&filter, x)),
        filter,
        decay_s,
    }
}

/// The usual peak of coloured noise (white in [-1, 1], RMS 1/√3) through a
/// filter: four times its RMS, from the filter's impulse response.
#[must_use]
pub fn colored_band_typical(
    color: NoiseColor,
    mut filter: impl FnMut(&mut Svf, f32) -> f32,
) -> f64 {
    let mut colour = ColorFilter::default();
    let mut band = Svf::default();
    let mut square = 0.0_f64;
    for n in 0..32_768 {
        let input = if n == 0 { 1.0 } else { 0.0 };
        let y = f64::from(filter(&mut band, colour.tick(color, input)));
        square += y * y;
    }
    4.0 * libm::sqrt(square / 3.0)
}

/// The largest output of pink noise (white in [-1, 1] through the colour
/// filter alone), and its usual peak (four times its RMS). Both are
/// constants that every note of a bowed voice asks for: reckoned once.
#[must_use]
pub fn pink_l1() -> f64 {
    static ONCE: OnceLock<f64> = OnceLock::new();
    *ONCE.get_or_init(|| {
        let mut colour = ColorFilter::default();
        impulse_l1(65_536, |x| colour.tick(NoiseColor::Pink, x))
    })
}

#[must_use]
pub fn pink_typical() -> f64 {
    static ONCE: OnceLock<f64> = OnceLock::new();
    *ONCE.get_or_init(|| colored_band_typical(NoiseColor::Pink, |_, x| x))
}

/// The largest output of coloured noise through a band, for white noise in [-1, 1].
#[must_use]
pub fn colored_band_l1(color: NoiseColor, filter: &SvfCoefficients) -> f64 {
    let mut colour = ColorFilter::default();
    let mut band = Svf::default();
    impulse_l1(32_768, |x| band.band(filter, colour.tick(color, x)))
}

/// S6g: a sympathetic string's loss a pass (it rings long after the note).
pub const SYMPATHETIC_LOSS: f32 = 0.998;
/// Its delay line (samples; its pitch is at least [`SYMPATHETIC_HZ`]'s low end).
pub const SYMPATHETIC_LINE: usize = 512;
/// The sympathetic strings sit in this octave (Hz): the tonic's and the
/// fifth's.
pub const SYMPATHETIC_HZ: (f64, f64) = (130.0, 260.0);
/// A played note sets a sympathetic string ringing when it is within this
/// many cents of one of these multiples of the string's pitch (or the
/// string of the note's): the partials they share (the octaves and the
/// fifths), each the weaker the higher.
pub const SYMPATHETIC_CENTS: f64 = 35.0;
pub const SYMPATHETIC_MULTIPLES: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0];

/// S6g: how strongly a note at `frequency` sets a sympathetic string at
/// `string_hz` ringing (0 when their partials do not meet).
#[must_use]
pub fn sympathetic_match(frequency: f64, string_hz: f64) -> f32 {
    if string_hz <= 0.0 || frequency <= 0.0 {
        return 0.0;
    }
    SYMPATHETIC_MULTIPLES
        .iter()
        .map(|multiple| {
            let up = (1200.0 * libm::log2(frequency / (multiple * string_hz))).abs();
            let down = (1200.0 * libm::log2(string_hz / (multiple * frequency))).abs();
            if up.min(down) <= SYMPATHETIC_CENTS {
                (1.0 / libm::sqrt(*multiple)) as f32
            } else {
                0.0
            }
        })
        .fold(0.0, f32::max)
}

/// The Karplus–Strong delay for a frequency: whole samples and the fraction
/// (the loop filter adds `smoothing` samples).
#[must_use]
pub fn karplus_period(frequency: f64, smoothing: f32) -> (usize, f32) {
    let period =
        (SAMPLE_RATE_HZ / frequency - f64::from(smoothing)).clamp(2.0, (KARPLUS_LINE - 2) as f64);
    let whole = libm::floor(period);
    (whole as usize, (period - whole) as f32)
}

/// Bring the per-pass loss at 4 kHz close to the nominal smoothing plus
/// the mean loss of linear interpolation. Both filters are two-tap convex
/// combinations. Changing the smoothing also changes the fractional delay,
/// so compare the joint response, including that shift in the delay.
pub(crate) fn karplus_smoothing(frequency: f64, nominal: f32) -> f32 {
    const LOSS_AT_4_KHZ: f64 = 0.267_949_192_431_122_7; // 2 · (1 − cos(π / 6))
    let power = |mix: f64| 1.0 - LOSS_AT_4_KHZ * mix * (1.0 - mix);
    let target = power(f64::from(nominal)) * (1.0 - LOSS_AT_4_KHZ / 6.0);
    let error = |smoothing: f32| {
        let (_, fraction) = karplus_period(frequency, smoothing);
        (power(f64::from(smoothing)) * power(f64::from(fraction)) - target).abs()
    };
    let mut best = nominal;
    let mut best_error = error(nominal);
    let mut consider = |smoothing: f32| {
        let difference = error(smoothing);
        if difference < best_error {
            best = smoothing;
            best_error = difference;
        }
    };
    for step in 0..=64 {
        consider(step as f32 / 128.0);
    }
    best
}

/// The Karplus–Strong delay line (down to 23.4 Hz).
pub const KARPLUS_LINE: usize = 2048;

fn ms_to_samples(ms: u32) -> u32 {
    ms.saturating_mul(48)
}

fn envelope_samples(envelope: &VoiceEnvelope, voice: &PreparedVoice) -> EnvelopeSamples {
    let decay = envelope.decay_ms.map(|ms| ms_to_samples(ms).max(1));
    let sustain_milli = envelope
        .sustain_milli
        .unwrap_or(if envelope.decay_ms.is_some() { 0 } else { 1000 })
        .min(1000);
    let attack = ms_to_samples(envelope.attack_ms);
    let held = decay.is_none() || sustain_milli > 0;
    let shortest = match voice.engine {
        Engine::Subtractive { .. } | Engine::Formant { .. } => SOFT_ATTACK_SAMPLES,
        Engine::Additive { .. } if held => SOFT_ATTACK_SAMPLES,
        Engine::Additive { .. } | Engine::Fm { .. } => FM_ATTACK_SAMPLES,
        Engine::Noise { .. } => NOISE_ATTACK_SAMPLES,
        Engine::Karplus { .. } | Engine::Modal { .. } => 0,
    };
    EnvelopeSamples {
        attack: attack.max(shortest),
        decay,
        sustain_milli,
        release: ms_to_samples(envelope.release_ms.unwrap_or(0))
            .clamp(MIN_RELEASE_SAMPLES, MAX_RELEASE_SAMPLES),
    }
}

/// The per-sample factor that falls 60 dB in `seconds` (1 for 0).
#[must_use]
pub fn decay_factor(seconds: f64) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    libm::exp(-3.0 * libm::log(10.0) / (seconds * SAMPLE_RATE_HZ)) as f32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Done,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EnvelopeCurve {
    pub(crate) smooth_attack: bool,
    pub(crate) curved_release: bool,
}

impl EnvelopeCurve {
    pub(crate) fn for_note(voice: &PreparedVoice, reverse: bool, grain: bool) -> Self {
        Self {
            smooth_attack: !reverse && !grain && voice.envelope.attack >= 4800,
            // Keep the FM piano's existing release. The other curves are
            // for struck and plucked voices, including modal membranes.
            // A leading voice floats off first and is gone early, before it
            // blurs the next chord.
            curved_release: matches!(voice.engine, Engine::Fm { piano: Some(_), .. })
                || matches!(voice.engine, Engine::Formant { lead, .. }
                    if lead != Lead::default() && !reverse && !grain)
                || (!reverse
                    && !grain
                    && matches!(
                        voice.engine,
                        Engine::Karplus { .. }
                            | Engine::Modal { .. }
                            | Engine::Fm { piano: None, .. }
                    )),
        }
    }
}

/// An ADSR envelope stepped once a sample; its peak is 1. A curved envelope
/// (a reversed attack) gives the square of its attack ramp, so it swells
/// slowly and rises fastest at its end, as a struck sound played backwards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Envelope {
    pub level: f32,
    pub stage: Stage,
    curved: bool,
    smooth_attack: bool,
    curved_release: bool,
    attack_step: f32,
    decay_factor: f32,
    sustain: f32,
    release_samples: u32,
    release_start: f32,
    release_step: f32,
}

impl Envelope {
    pub(crate) fn set_release(&mut self, samples: u32) {
        self.release_samples = samples.max(1);
    }

    pub(crate) fn set_curves(&mut self, curves: EnvelopeCurve) {
        self.smooth_attack = curves.smooth_attack;
        self.curved_release = curves.curved_release;
    }

    /// A reversed attack: the note swells over its whole length `samples`
    /// and stops over `release`.
    #[must_use]
    pub fn reversed(samples: u32, release: u32) -> Self {
        let mut envelope = Self::start(&EnvelopeSamples {
            attack: samples.max(1),
            decay: None,
            sustain_milli: 1000,
            release,
        });
        envelope.curved = true;
        envelope
    }

    #[must_use]
    pub fn start(shape: &EnvelopeSamples) -> Self {
        let sustain = shape.sustain_milli as f32 / 1000.0;
        let mut envelope = Self {
            level: 0.0,
            stage: Stage::Attack,
            curved: false,
            smooth_attack: false,
            curved_release: false,
            attack_step: if shape.attack == 0 {
                1.0
            } else {
                1.0 / shape.attack as f32
            },
            decay_factor: shape
                .decay
                .map_or(1.0, |decay| decay_factor(f64::from(decay) / SAMPLE_RATE_HZ)),
            sustain: if shape.decay.is_some() { sustain } else { 1.0 },
            release_samples: shape.release.max(1),
            release_start: 0.0,
            release_step: 0.0,
        };
        if shape.attack == 0 {
            envelope.level = 1.0;
            envelope.stage = if shape.decay.is_some() {
                Stage::Decay
            } else {
                Stage::Sustain
            };
        }
        envelope
    }

    pub fn release(&mut self) {
        if matches!(self.stage, Stage::Release | Stage::Done) {
            return;
        }
        if self.stage == Stage::Attack {
            self.level = self.attack_output();
        }
        self.stage = Stage::Release;
        if self.curved_release {
            self.release_start = self.level;
            self.level = 1.0;
            self.release_step = 1.0 / self.release_samples as f32;
        } else {
            self.release_step = self.level / self.release_samples as f32;
        }
    }

    #[inline]
    fn attack_output(&self) -> f32 {
        let t = self.level;
        if self.curved {
            t * t
        } else if self.smooth_attack {
            t * t * (3.0 - 2.0 * t)
        } else {
            t
        }
    }

    #[inline]
    fn release_output(&self) -> f32 {
        if self.curved_release {
            self.release_start * self.level * self.level
        } else {
            self.level
        }
    }

    /// The current audible amplitude, including the attack or release curve.
    #[must_use]
    pub fn output(&self) -> f32 {
        match self.stage {
            Stage::Attack => self.attack_output(),
            Stage::Release => self.release_output(),
            _ => self.level,
        }
    }

    #[inline]
    pub fn step(&mut self) -> f32 {
        match self.stage {
            Stage::Attack => {
                let level = self.attack_output();
                self.level += self.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = if self.decay_factor < 1.0 {
                        Stage::Decay
                    } else {
                        Stage::Sustain
                    };
                }
                level
            }
            Stage::Decay => {
                let level = self.level;
                let excess = (self.level - self.sustain) * self.decay_factor;
                if excess < 1e-6 {
                    self.level = self.sustain;
                    self.stage = if self.sustain <= 0.0 {
                        Stage::Done
                    } else {
                        Stage::Sustain
                    };
                } else {
                    self.level = self.sustain + excess;
                }
                level
            }
            Stage::Sustain | Stage::Done => self.level,
            Stage::Release => {
                let level = self.release_output();
                self.level -= self.release_step;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Done;
                }
                level
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_starts_at_the_audible_level_during_smooth_attack() {
        for curved_release in [false, true] {
            let mut envelope = Envelope::start(&EnvelopeSamples {
                attack: 4800,
                decay: None,
                sustain_milli: 1000,
                release: 4800,
            });
            envelope.set_curves(EnvelopeCurve {
                smooth_attack: true,
                curved_release,
            });
            for _ in 0..1199 {
                envelope.step();
            }
            let previous = envelope.step();
            let reached = envelope.output();
            envelope.release();
            assert_eq!(envelope.step(), reached);
            assert!((envelope.output() - reached).abs() <= 2.0 * (reached - previous).abs());
        }
    }

    /// S6d: a vowel's weight is highest at its formants, never above 1 and
    /// never below its floor, so a Shepard glide through it stays within
    /// its bound and no partial vanishes.
    #[test]
    fn a_vowel_weights_the_partials_by_its_formants() {
        let a = VOWELS[0].1;
        let weights: Vec<f64> = (1..=80)
            .map(|step| vowel_weight(&a, 50.0 * f64::from(step)))
            .collect();
        assert!(
            weights
                .iter()
                .all(|weight| (VOWEL_FLOOR..=1.0).contains(weight))
        );
        assert!(vowel_weight(&a, a[0]) > 0.9);
        assert!(vowel_weight(&a, 1800.0) < 0.5 * vowel_weight(&a, a[1]));
        assert!(vowel_weight(&a, 4000.0) < 0.2);
    }
}
