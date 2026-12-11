//! A voice of the table made ready to play: its synthesis engine and its
//! envelope in samples.
//!
//! S3a plays three of the ten methods as themselves (additive, Karplus–Strong
//! and noise). The other seven are played by an additive stand-in built from
//! their parameters, so every voice of the table sounds; S3b replaces each
//! stand-in with its own method and rewrites the PCM goldens.

use serde_json::Value;

use crate::dsp::{SAMPLE_RATE_HZ, SvfCoefficients};
use crate::voices::{VoiceAlgorithm, VoiceEnvelope, VoicePatch};

/// Partials an additive voice may have.
pub const MAX_PARTIALS: usize = 16;
/// Every note is cut this long after its end at the latest (PLAN §6.4).
pub const MAX_RELEASE_SAMPLES: u32 = 12 * 48_000;
/// The shortest release (5 ms) and the shortest attack of a sustained voice
/// (1 ms), so no note starts or stops with a click.
const MIN_RELEASE_SAMPLES: u32 = 240;
const MIN_ATTACK_SAMPLES: u32 = 48;

/// One partial: frequency `ratio · f + offset_hz`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartialSpec {
    pub ratio: f64,
    pub offset_hz: f64,
    pub strength: f64,
    /// Seconds to fall 60 dB; 0 holds the level.
    pub decay_s: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    Additive {
        partials: Vec<PartialSpec>,
        /// A stand-in's low-pass on its partials (a subtractive voice's cutoff).
        lowpass_hz: Option<f64>,
    },
    Karplus {
        /// The loop gain per pass, ≤ 1.
        damping: f32,
        /// The averaging weight of the loop filter, 0 (bright) to 0.5 (dark).
        smoothing: f32,
        /// The one-pole coefficient of the excitation noise.
        excitation: f32,
        pick_milli: u32,
    },
    Noise {
        filter: SvfCoefficients,
        /// The band-pass's largest output for an input in [-1, 1].
        l1: f64,
        /// Seconds to fall 60 dB.
        decay_s: f64,
    },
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
    /// The method the table names is played by an additive stand-in.
    pub stand_in: bool,
}

impl PreparedVoice {
    /// The largest absolute output of the engine before the envelope.
    #[must_use]
    pub fn peak(&self) -> f64 {
        match &self.engine {
            Engine::Additive { .. } | Engine::Karplus { .. } => 1.0,
            Engine::Noise { l1, .. } => *l1,
        }
    }

    /// Steps `(from, factor)` of an upper bound of the voice's level over a
    /// note's life (engine × envelope, before velocity), from `(0, 1)` down by
    /// halves to 1/4096: the envelope's decay towards its sustain, and the
    /// Karplus–Strong loop, whose largest value falls by the loop gain every
    /// pass. A note's release only ramps down from where it is.
    #[must_use]
    pub fn decay_steps(&self, frequency: f64) -> Vec<(u64, f64)> {
        let mut steps = vec![(0_u64, 1.0_f64)];
        let envelope = &self.envelope;
        let sustain = f64::from(envelope.sustain_milli) / 1000.0;
        let envelope_decay = envelope
            .decay
            .map(|decay| f64::from(decay_factor(f64::from(decay) / SAMPLE_RATE_HZ)));
        let karplus = match self.engine {
            Engine::Karplus {
                damping, smoothing, ..
            } if damping < 1.0 => {
                let (whole, _) = karplus_period(frequency, smoothing);
                Some((f64::from(damping), whole as u64 + 2))
            }
            _ => None,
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
            let at = match (by_envelope, by_loop) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => break,
            };
            steps.push((at, level));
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
        let rows = |name: &str| -> Vec<[i64; 3]> {
            patch
                .params
                .get(name)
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
        let partial = |ratio: f64, strength: f64, decay_s: f64| PartialSpec {
            ratio,
            offset_hz: 0.0,
            strength,
            decay_s,
        };
        let harmonics = |odd_only: bool| -> Vec<PartialSpec> {
            (1..=16)
                .filter(|n| !odd_only || n % 2 == 1)
                .take(8)
                .map(|n| partial(f64::from(n), 1.0 / f64::from(n), 0.0))
                .collect()
        };
        let (engine, stand_in) = match patch.algorithm {
            VoiceAlgorithm::Additive => (
                Engine::Additive {
                    partials: rows("partials")
                        .into_iter()
                        .map(|[ratio, strength, offset]| PartialSpec {
                            ratio: ratio as f64 / 1000.0,
                            offset_hz: offset as f64 / 1000.0,
                            strength: strength as f64 / 1000.0,
                            decay_s: 0.0,
                        })
                        .collect(),
                    lowpass_hz: None,
                },
                false,
            ),
            VoiceAlgorithm::KarplusStrong | VoiceAlgorithm::Sawari => {
                let brightness = int("brightness_milli") as f32 / 1000.0;
                (
                    Engine::Karplus {
                        damping: int("damping_milli") as f32 / 1000.0,
                        smoothing: 0.5 * (1.0 - brightness),
                        excitation: 0.1 + 0.9 * brightness,
                        pick_milli: int("pick_position_milli") as u32,
                    },
                    patch.algorithm == VoiceAlgorithm::Sawari,
                )
            }
            VoiceAlgorithm::Noise => {
                let filter =
                    SvfCoefficients::band(int("band_low_hz") as f64, int("band_high_hz") as f64);
                (
                    Engine::Noise {
                        l1: filter.band_l1(),
                        filter,
                        decay_s: int("decay_ms") as f64 / 1000.0,
                    },
                    false,
                )
            }
            // Stand-ins: the carrier and its first sidebands, fading with the index.
            VoiceAlgorithm::Fm2 => {
                let ratio = int("ratio_milli") as f64 / 1000.0;
                let index = int("index_milli") as f64 / 1000.0;
                let decay = 6.9 * 1000.0 / (int("index_decay_milli").max(1) as f64);
                let side = (index / 2.0).min(1.0);
                let mut partials = vec![
                    partial(1.0, 1.0, 0.0),
                    partial(1.0 + ratio, side, decay),
                    partial(
                        1.0 + 2.0 * ratio,
                        (index * index / 8.0).min(1.0),
                        decay / 2.0,
                    ),
                ];
                if (ratio - 1.0).abs() > 0.05 {
                    partials.push(partial((ratio - 1.0).abs(), side, decay));
                }
                (
                    Engine::Additive {
                        partials,
                        lowpass_hz: None,
                    },
                    true,
                )
            }
            VoiceAlgorithm::Subtractive => {
                let square = patch.params.get("waveform").and_then(Value::as_str) == Some("square");
                (
                    Engine::Additive {
                        partials: harmonics(square),
                        lowpass_hz: Some(int("cutoff_hz") as f64),
                    },
                    true,
                )
            }
            VoiceAlgorithm::Modal => (
                Engine::Additive {
                    partials: rows("modes")
                        .into_iter()
                        .map(|[ratio, strength, decay_ms]| {
                            partial(
                                ratio as f64 / 1000.0,
                                strength as f64 / 1000.0,
                                decay_ms as f64 / 1000.0,
                            )
                        })
                        .collect(),
                    lowpass_hz: None,
                },
                true,
            ),
            VoiceAlgorithm::Formant => (
                Engine::Additive {
                    partials: harmonics(false).into_iter().take(6).collect(),
                    lowpass_hz: Some(1200.0),
                },
                true,
            ),
            VoiceAlgorithm::Membrane => {
                let decay = int("decay_ms") as f64 / 1000.0;
                (
                    Engine::Additive {
                        partials: vec![partial(1.0, 1.0, decay), partial(1.5, 0.3, decay / 2.0)],
                        lowpass_hz: None,
                    },
                    true,
                )
            }
            VoiceAlgorithm::Shepard => (
                Engine::Additive {
                    partials: [0.5, 1.0, 2.0, 4.0]
                        .into_iter()
                        .map(|ratio| partial(ratio, 0.5, 0.0))
                        .collect(),
                    lowpass_hz: None,
                },
                true,
            ),
        };
        if let Engine::Additive { partials, .. } = &engine
            && (partials.is_empty() || partials.len() > MAX_PARTIALS)
        {
            return Err(format!("{}: {} partials", patch.id, partials.len()));
        }
        let sustains = matches!(engine, Engine::Additive { .. });
        Ok(Self {
            id: patch.id.clone(),
            envelope: envelope_samples(&patch.envelope, sustains),
            engine,
            register_cents: patch.register_cents,
            stand_in,
        })
    }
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

/// The Karplus–Strong delay line (down to 23.4 Hz).
pub const KARPLUS_LINE: usize = 2048;

fn ms_to_samples(ms: u32) -> u32 {
    ms.saturating_mul(48)
}

fn envelope_samples(envelope: &VoiceEnvelope, sustains: bool) -> EnvelopeSamples {
    let attack = ms_to_samples(envelope.attack_ms);
    EnvelopeSamples {
        attack: if sustains {
            attack.max(MIN_ATTACK_SAMPLES)
        } else {
            attack
        },
        decay: envelope.decay_ms.map(|ms| ms_to_samples(ms).max(1)),
        sustain_milli: envelope
            .sustain_milli
            .unwrap_or(if envelope.decay_ms.is_some() { 0 } else { 1000 })
            .min(1000),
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

/// An ADSR envelope stepped once a sample; its peak is 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Envelope {
    pub level: f32,
    pub stage: Stage,
    attack_step: f32,
    decay_factor: f32,
    sustain: f32,
    release_samples: u32,
    release_step: f32,
}

impl Envelope {
    #[must_use]
    pub fn start(shape: &EnvelopeSamples) -> Self {
        let sustain = shape.sustain_milli as f32 / 1000.0;
        let mut envelope = Self {
            level: 0.0,
            stage: Stage::Attack,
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
        self.stage = Stage::Release;
        self.release_step = self.level / self.release_samples as f32;
    }

    #[inline]
    pub fn step(&mut self) -> f32 {
        let level = self.level;
        match self.stage {
            Stage::Attack => {
                self.level += self.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = if self.decay_factor < 1.0 {
                        Stage::Decay
                    } else {
                        Stage::Sustain
                    };
                }
            }
            Stage::Decay => {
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
            }
            Stage::Sustain | Stage::Done => {}
            Stage::Release => {
                self.level -= self.release_step;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Done;
                }
            }
        }
        level
    }
}
