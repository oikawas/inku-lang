//! The loudness of an Onpu, read from the score itself.
//!
//! **The bound.** Every sounding note adds at most `voice peak × velocity ×
//! layer gain × largest swell × pan` to a channel of the dry mix (the
//! envelope, the window fade, the gain motion and a stolen voice's fade never
//! exceed 1). The bound is the largest sum over the loop of the notes
//! sounding together: each note sounds from its start for its length and its
//! release (a tied note only until its successor, plus the steal fade),
//! mapped onto the circle of the loop, so the tails that cross the seam are
//! counted at the loop's head. At most `slots` notes sound at once, so at
//! each position only the largest `slots` bounds are summed. Procedural
//! layers sound everywhere. The dry mix never passes it (T-CLIP-1).
//!
//! **The estimate (S6a).** The master gain is set from the mean power the
//! score is reckoned to give, not from the bound: the bound is 2–9 times the
//! real peak, by a factor that differs from work to work, so a bound-set gain
//! left the works 20 dB apart. Each note adds `(layer gain × velocity × voice
//! peak × swell at its start × pan)² × ∫ envelope²` times its voice's
//! measured level (`level_cdb` in the voices table: the power the
//! synthesizer gives the voice's reference notes over what this estimate
//! reckons for them, [`measured_level_cdb`]). The envelope is the voice's
//! decay steps, ramped by its attack and release, with the same curves as
//! the synthesizer.
//! The master gain is [`TARGET_RMS`] over the square root of the mean power,
//! at most [`MASTER_GAIN_MAX`] and at most what puts the estimated peak (the
//! bound summed as power, not amplitude) at [`PEAK_CEILING`]. Only `+ − × ÷`, `sqrt` and libm, so every
//! host computes the same gain. The soft limiter stays the guard against
//! clipping; the works and fixtures never reach it (T-CLIP-1).

use serde_json::json;

use crate::synth::Synth;
use crate::types::Onpu;
use crate::voice::EnvelopeCurve;
use crate::voices::{VoiceAlgorithm, VoicesAsset};

/// The output level every Onpu is set to: −28 dBFS RMS over its loop.
pub const TARGET_RMS: f64 = 0.04;
/// The largest master gain (+30 dB): an almost silent Onpu (a tiny
/// estimate) is not raised without end.
pub const MASTER_GAIN_MAX: f64 = 32.0;
/// The estimated peak stays at or below this (0 dBFS; S6d: from 0.8 to
/// 0.85, so the plucked 11276002, whose real peak stays 5 dB below the
/// estimate, sounds within 6 dB of the other works; S6e: 1.0, a main
/// melody of plucks raised in front (w03) left its work 4 dB quiet; of the
/// twelve works and the eleven listening works, those held by this ceiling
/// peak 6.5 to 11 dB below it) after the master gain. The estimate is the square root of the largest sum of the squared
/// note bounds sounding together (notes of different pitches add as power),
/// so a sparse Onpu of a few short hits, whose RMS is far below its peaks,
/// is not raised into the limiter by the RMS target. Over the twelve works
/// and the seven listening works the real peak was −7 to +4 dB from it.
pub const PEAK_CEILING: f64 = 1.0;

/// `∫ ramp(t)² dt` over `[from, to)` for the attack ramp `min(1, t/attack)`.
#[must_use]
pub fn ramp_square_integral(from: f64, to: f64, attack: f64) -> f64 {
    if to <= from {
        return 0.0;
    }
    if attack <= 0.0 {
        return to - from;
    }
    let inside = to.min(attack);
    let ramp = if from < inside {
        (inside * inside * inside - from * from * from) / (3.0 * attack * attack)
    } else {
        0.0
    };
    ramp + (to - from.max(attack)).max(0.0)
}

/// `∫ (1 − u/release)² du` over `[from, to)` inside the release (`u` from its
/// start): a linear release from 1 to 0.
#[must_use]
pub fn release_square_integral(from: f64, to: f64, release: f64) -> f64 {
    if release <= 0.0 {
        return 0.0;
    }
    let (from, to) = (from.clamp(0.0, release), to.clamp(0.0, release));
    if to <= from {
        return 0.0;
    }
    let cube = |u: f64| {
        let rest = 1.0 - u / release;
        rest * rest * rest
    };
    release * (cube(from) - cube(to)) / 3.0
}

/// `∫ envelope²` of one note: `steps` (from `decay_steps`) times the attack
/// ramp while the note is held (`duration`), then a linear release from where
/// the attack ramp reached.
#[must_use]
pub(crate) fn note_energy(
    steps: &[(u64, f64)],
    duration: f64,
    attack: f64,
    release: f64,
    curve: EnvelopeCurve,
) -> f64 {
    let reached = if attack > 0.0 {
        (duration / attack).min(1.0)
    } else {
        1.0
    };
    let reached = if curve.smooth_attack {
        reached * reached * (3.0 - 2.0 * reached)
    } else {
        reached
    };
    let end = duration + release;
    let mut energy = 0.0;
    for (index, &(from, factor)) in steps.iter().enumerate() {
        let from = from as f64;
        if from >= end {
            break;
        }
        let until = steps
            .get(index + 1)
            .map_or(end, |next| (next.0 as f64).min(end));
        let held = if curve.smooth_attack && attack > 0.0 {
            smooth_attack_power(from, until.min(duration), attack)
        } else {
            ramp_square_integral(from, until.min(duration), attack)
        };
        let released = if curve.curved_release && release > 0.0 {
            let rest5 = |position: f64| {
                let t = 1.0 - (position / release).clamp(0.0, 1.0);
                let t2 = t * t;
                t2 * t2 * t
            };
            release * (rest5(from - duration) - rest5(until - duration)) / 5.0
        } else {
            release_square_integral(from - duration, until - duration, release)
        };
        energy += factor * factor * (held + reached * reached * released);
    }
    energy
}

fn smooth_attack_power(from: f64, to: f64, attack: f64) -> f64 {
    if to <= from {
        return 0.0;
    }
    let integral = |sample: f64| {
        let t = (sample / attack).min(1.0);
        let t2 = t * t;
        t2 * t2 * t * (9.0 / 5.0 + t * (-2.0 + (4.0 / 7.0) * t))
    };
    attack * (integral(to) - integral(from)) + (to - from.max(attack)).max(0.0)
}

/// The master gain of a score whose voices all count apart (a drum or a wave
/// played alone, to try it): about what a song gets, so it sounds as loud as
/// in one.
pub const APART_GAIN: f64 = 0.4;

/// A song's share of its master gain (−1.1 dB). Its drums and its nature are
/// left out of the estimate and add about that much: with this a song comes
/// out as loud as another Onpu, and the tops of its drums stay under the
/// soft limiter (the highest of 205 songs without it: 0.985; the limiter
/// begins at 0.88).
pub const SONG_SHARE: f64 = 0.88;

/// The master gain for an estimated RMS and an estimated peak (both before
/// the gain): the target RMS, but no more than puts the estimated peak at
/// [`PEAK_CEILING`], and at most [`MASTER_GAIN_MAX`].
#[must_use]
pub fn master_gain(estimated_rms: f64, estimated_peak: f64) -> f64 {
    let mut gain = MASTER_GAIN_MAX;
    if estimated_rms * gain > TARGET_RMS {
        gain = TARGET_RMS / estimated_rms;
    }
    if estimated_peak * gain > PEAK_CEILING {
        gain = PEAK_CEILING / estimated_peak;
    }
    gain
}

/// The reference conditions of a voice's level: tonic 400 Hz, the paper
/// ground's reverb, notes at 1/6, 1/2 and 5/6 of the voice's register (an
/// octave either side of the tonic without one), held 8 s by a voice that
/// sustains and 2 s by one that dies away. A Shepard voice glides as
/// `tech.shepard` plays it (procedural, over a 20 s loop).
const REFERENCE_TONIC_MILLIHZ: u32 = 400_000;
const REFERENCE_HELD_SECONDS: u64 = 8;
const REFERENCE_STRUCK_SECONDS: u64 = 2;

/// A voice's level (1/100 dB): what the synthesizer gives its reference notes
/// over what the estimate reckons, the mean of the three notes. With the
/// voice's own `level_cdb` set to 0 first, so the value does not depend on
/// the table's.
///
/// # Panics
///
/// When the voice is not in the table or a reference note bends the limiter.
#[must_use]
pub fn measured_level_cdb(table: &VoicesAsset, voice_id: &str) -> i32 {
    let mut table = table.clone();
    let patch = table
        .voices
        .iter_mut()
        .find(|patch| patch.id == voice_id)
        .expect("a voice of the table");
    patch.level_cdb = 0;
    patch.apart = false;
    let patch = patch.clone();
    let probes: Vec<Onpu> = if patch.algorithm == VoiceAlgorithm::Shepard {
        vec![reference_onpu(voice_id, 20, None)]
    } else {
        let [low, high] = patch.register_hz.map_or_else(
            || patch.register_cents.unwrap_or([-1200, 1200]),
            |range| {
                let tonic = f64::from(REFERENCE_TONIC_MILLIHZ) / 1000.0;
                range.map(|hz| libm::round(1200.0 * libm::log2(f64::from(hz) / tonic)) as i32)
            },
        );
        let prepared =
            crate::voice::PreparedVoice::from_patch(&patch).expect("a valid voice of the table");
        let seconds = if prepared.sustains() {
            REFERENCE_HELD_SECONDS
        } else {
            REFERENCE_STRUCK_SECONDS
        };
        let release = u64::from(prepared.envelope.release).div_ceil(48_000);
        [1, 3, 5]
            .iter()
            .map(|sixths| {
                let cents = low + (high - low) * sixths / 6;
                reference_onpu(
                    voice_id,
                    seconds + release + 2,
                    Some((cents, seconds * 48_000)),
                )
            })
            .collect()
    };
    let mut sum = 0.0;
    for probe in &probes {
        let mut synth = Synth::with_voices(probe, &table).expect("a reference Onpu");
        let mut out = vec![0.0_f32; 2 * synth.cycle_length() as usize];
        synth.render(&mut out);
        assert_eq!(synth.stats().limited_samples, 0, "{voice_id}");
        let loudness = synth.loudness();
        let gain = f64::from(loudness.master_gain);
        let measured = out
            .iter()
            .map(|&sample| f64::from(sample) * f64::from(sample))
            .sum::<f64>()
            / out.len() as f64
            / (gain * gain);
        let estimated = loudness.estimated_rms * loudness.estimated_rms;
        sum += libm::log10(measured / estimated);
    }
    (1000.0 * sum / probes.len() as f64).round() as i32
}

/// One reference note (`Some((cents, samples))`) or a procedural Shepard
/// glide (`None`) of `voice_id` alone in a loop of `seconds`.
fn reference_onpu(voice_id: &str, seconds: u64, note: Option<(i32, u64)>) -> Onpu {
    let (events, procedural, role) = match note {
        Some((cents, samples)) => (
            json!([{ "at": 0, "dur": samples, "degree": (cents + 1200 * 10) / 100 - 120,
                     "detune_cents_x100": 0, "velocity_milli": 1000 }]),
            json!(null),
            "Melody",
        ),
        None => (
            json!([]),
            json!({ "Shepard": { "rising": true, "octaves": 6, "cycles_per_loop": 1,
                                 "center_octave_x100": 200, "base_millihz": 100_000 } }),
            "Shepard",
        ),
    };
    let length = seconds * 48_000;
    serde_json::from_value(json!({
        "schema": crate::types::ONPU_SCHEMA,
        "engine_version": crate::types::ONPU_ENGINE_VERSION,
        "seed": "0",
        "cycle": { "sample_rate": 48_000, "beat_samples": 12_000, "beats_per_bar": 4,
                   "bars": seconds, "length_samples": length },
        "tuning": { "scale_id": "reference", "tradition": "reference",
                    "tonic_millihz": REFERENCE_TONIC_MILLIHZ,
                    "degrees_cents_x100": (0..12).map(|step| step * 10_000).collect::<Vec<i32>>(),
                    "pair_beat_millihz": 0 },
        "tonic_shifts": [],
        "space": { "ground": "paper", "absorb_milli": 1000, "tooth_milli": 1000,
                   "reverb_lowpass_milli": 270, "reverb_send_milli": 300,
                   "tooth_noise_cdb": -6200, "delay": null },
        "layers": [{
            "id": 0,
            "origin": { "instruction_index": null, "chunk": null, "rule": "reference" },
            "role": role, "voice_id": voice_id, "cycles_per_loop": 1,
            "window": [0, length], "window_fade_samples": 0, "gain_cdb": 0, "pan_milli": 0,
            "events": events, "motion": null, "procedural": procedural
        }],
        "swell": [],
        "form": { "kind": "reference", "bpm_x100": 24_000, "polymeter": null,
                  "technique_weights_milli": [0, 0, 0] },
        "provenance": { "material_digest": "", "score_digest": "", "render_engine_version": "",
                        "mapping_asset_sha256": "", "scales_asset_sha256": "",
                        "rhythms_asset_sha256": "", "voices_asset_sha256": "" },
        "diagnostics": []
    }))
    .expect("a reference Onpu")
}

/// One note's span on the loop and its bound in each channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteSpan {
    pub start: u64,
    pub length: u64,
    pub bound: [f64; 2],
}

/// The largest sum over the loop, per channel, then the larger channel.
#[must_use]
pub fn peak_bound(loop_length: u64, spans: &[NoteSpan], everywhere: [f64; 2], slots: usize) -> f64 {
    if loop_length == 0 {
        return 0.0;
    }
    // Segments inside [0, L): a span longer than the loop covers it whole
    // `length / L` times, then its remainder.
    let mut segments: Vec<(u64, u64, [f64; 2])> = Vec::new();
    for span in spans {
        if span.length == 0 {
            continue;
        }
        for _ in 0..span.length / loop_length {
            segments.push((0, loop_length, span.bound));
        }
        let rest = span.length % loop_length;
        if rest == 0 {
            continue;
        }
        let start = span.start % loop_length;
        let end = start + rest;
        if end <= loop_length {
            segments.push((start, end, span.bound));
        } else {
            segments.push((start, loop_length, span.bound));
            segments.push((0, end - loop_length, span.bound));
        }
    }
    // Sweep: at equal positions, ends before starts (half-open segments).
    let mut points: Vec<(u64, bool, usize)> = Vec::with_capacity(segments.len() * 2);
    for (index, (start, end, _)) in segments.iter().enumerate() {
        points.push((*start, true, index));
        points.push((*end, false, index));
    }
    points.sort_unstable_by_key(|&(position, starts, index)| (position, starts, index));
    let mut active: Vec<usize> = Vec::new();
    let mut best = [everywhere[0], everywhere[1]];
    let mut i = 0;
    let mut scratch: Vec<f64> = Vec::new();
    while i < points.len() {
        let position = points[i].0;
        let mut started = false;
        while i < points.len() && points[i].0 == position {
            let (_, starts, index) = points[i];
            if starts {
                active.push(index);
                started = true;
            } else if let Some(found) = active.iter().position(|&item| item == index) {
                active.swap_remove(found);
            }
            i += 1;
        }
        // The sum only grows where a segment starts (S6b: the sum after
        // ends alone is never larger, so it is not taken again).
        if !started || position >= loop_length || active.is_empty() {
            continue;
        }
        for channel in 0..2 {
            scratch.clear();
            scratch.extend(active.iter().map(|&index| segments[index].2[channel]));
            if scratch.len() > slots {
                // The largest `slots` (in no order), without a whole sort.
                if slots > 0 {
                    scratch.select_nth_unstable_by(slots - 1, |a, b| b.total_cmp(a));
                }
                scratch.truncate(slots);
            }
            let sum = everywhere[channel] + scratch.iter().sum::<f64>();
            if sum > best[channel] {
                best[channel] = sum;
            }
        }
    }
    best[0].max(best[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_crossing_the_seam_count_at_the_head() {
        let span = |start, length, bound| NoteSpan {
            start,
            length,
            bound: [bound, bound],
        };
        // Two notes overlapping in [90, 100), one wrapping to [0, 20).
        let spans = [span(50, 50, 0.25), span(90, 30, 0.5), span(10, 5, 0.125)];
        assert_eq!(peak_bound(100, &spans, [0.0, 0.0], 64), 0.75);
        // [10, 15) has the wrapped tail and the third note: 0.625 < 0.75.
        assert_eq!(peak_bound(100, &spans[1..], [0.0, 0.0], 64), 0.625);
        // Only the largest slot counts with one slot.
        assert_eq!(peak_bound(100, &spans, [0.0, 0.0], 1), 0.5);
        // A note longer than the loop covers it twice.
        assert_eq!(peak_bound(100, &[span(0, 150, 0.25)], [0.1, 0.0], 64), 0.6);
        assert_eq!(master_gain(0.02, 0.1), 2.0);
        assert_eq!(master_gain(0.16, 0.1), 0.25);
        assert_eq!(master_gain(0.001, 0.0), MASTER_GAIN_MAX);
        assert_eq!(master_gain(0.0, 0.0), MASTER_GAIN_MAX);
        // A sparse Onpu: the RMS target would put its peak past the ceiling.
        assert_eq!(master_gain(0.01, 0.4), PEAK_CEILING / 0.4);
    }

    /// The envelope integrals: a held note without attack is its length; an
    /// attack ramp gives a third of itself; a linear release a third of
    /// itself, from where the attack reached; decay steps scale by factor².
    #[test]
    fn note_energy_integrates_the_ramps_and_the_steps() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9 * b.abs().max(1.0);
        let note_energy = |steps: &[(u64, f64)], duration, attack, release| {
            super::note_energy(steps, duration, attack, release, EnvelopeCurve::default())
        };
        assert!(close(note_energy(&[(0, 1.0)], 100.0, 0.0, 0.0), 100.0));
        assert!(close(note_energy(&[(0, 1.0)], 100.0, 30.0, 0.0), 80.0));
        assert!(close(note_energy(&[(0, 1.0)], 100.0, 0.0, 30.0), 110.0));
        // Released at half the attack: (50³/3)/100² + 0.25 · 30/3.
        assert!(close(
            note_energy(&[(0, 1.0)], 50.0, 100.0, 30.0),
            50.0 * 50.0 * 50.0 / 3.0 / 10_000.0 + 0.25 * 10.0
        ));
        assert!(close(
            note_energy(&[(0, 1.0), (60, 0.5)], 100.0, 0.0, 0.0),
            70.0
        ));
        assert!(close(ramp_square_integral(10.0, 10.0, 5.0), 0.0));
        assert!(close(release_square_integral(-5.0, 0.0, 10.0), 0.0));
        let curved = EnvelopeCurve {
            smooth_attack: true,
            curved_release: true,
        };
        assert!(close(
            super::note_energy(&[(0, 1.0)], 100.0, 100.0, 25.0, curved),
            100.0 * 13.0 / 35.0 + 5.0
        ));
        let attack_half = 100.0 * (9.0 / 160.0 - 2.0 / 64.0 + 4.0 / 896.0);
        assert!(close(
            super::note_energy(&[(0, 1.0)], 50.0, 100.0, 25.0, curved),
            attack_half + 0.25 * 5.0
        ));
    }
}
