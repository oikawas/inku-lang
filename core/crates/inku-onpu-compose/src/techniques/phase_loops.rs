//! Phase loops (PLAN §7.1): loops of different lengths that keep meeting
//! differently (`tech.phase_loops`), slow attacks and releases
//! (`tech.slow_envelopes`) and a tape delay fed back through a low-pass
//! (`tech.tape_delay`).

use std::collections::BTreeMap;

use inku_onpu::{Layer, LayerRole, TapeDelay};

use crate::rules::{FREE_CYCLES, MotifBase, Note, Pattern, RuleContext};

/// The degrees (above the base) a phrase draws its few notes from, in turn:
/// the 1st, 3rd and 5th steps, then the 2nd and 4th.
pub const PHRASE_STEPS: [i32; 5] = [0, 2, 4, 1, 3];
/// A phrase's notes last 2 to 6 s.
pub const PHRASE_NOTE_SAMPLES: (f64, f64) = (96_000.0, 288_000.0);
/// The voice of a slow envelope (attack 4 s, release 5 s).
pub const SLOW_VOICE: &str = "pad.slow";
/// A layer whose every note is this long (2 s) or longer is held, and takes
/// the slow voice under `tech.slow_envelopes`.
pub const HELD_NOTE_SAMPLES: u64 = 96_000;

/// `tech.phase_loops`: `loops` short phrases, each repeating on its own
/// period L/k, the k the free periods ([`FREE_CYCLES`], pairwise coprime but
/// 16) no layer uses yet. A phrase has 3 to 5 notes (the instruction's
/// count), long and soft, in the first 70% of its period; the second loop
/// sits an octave lower. Being coprime, no two loops line up again before
/// the loop's end.
#[must_use]
pub fn phase_loops(
    context: &RuleContext,
    base: &MotifBase,
    count: u32,
    loops: usize,
    used_cycles: &[u32],
) -> Vec<Pattern> {
    let notes = (count as usize).clamp(3, PHRASE_STEPS.len());
    let free: Vec<u32> = FREE_CYCLES
        .iter()
        .copied()
        .filter(|cycles| !used_cycles.contains(cycles))
        .chain(FREE_CYCLES)
        .take(loops)
        .collect();
    free.iter()
        .enumerate()
        .map(|(index, &cycles)| {
            let period = context.length as f64 / f64::from(cycles);
            let dur = (period / (notes + 1) as f64)
                .clamp(PHRASE_NOTE_SAMPLES.0, PHRASE_NOTE_SAMPLES.1)
                .min(period * 0.3);
            let low = base.center - context.degrees * (index as i32 % 2);
            Pattern {
                rule: "tech.phase_loops".into(),
                role: LayerRole::Melody,
                voice_id: base.voice_id.clone(),
                cycles,
                grid: false,
                notes: (0..notes)
                    .map(|note| Note {
                        at: period * (0.08 * index as f64 + 0.6 * note as f64 / notes as f64),
                        dur,
                        degree: low + PHRASE_STEPS[(note + index) % PHRASE_STEPS.len()],
                        detune_cents_x100: 0,
                        velocity_milli: f64::from(base.intensity_milli)
                            * 0.45
                            * (1.0 - 0.1 * note as f64),
                        mark: None,
                    })
                    .collect(),
                motion: None,
            }
        })
        .collect()
}

/// `tech.slow_envelopes`: every held instruction layer (each note 2 s or
/// longer) plays in the slow voice. Returns the layers changed. The braam and
/// the vowel layers keep their own voices (S6b: they had become the slow
/// pad in most works whose rules they were in).
pub fn slow_envelopes(layers: &mut [Layer]) -> usize {
    let mut changed = 0;
    for layer in layers {
        if layer.origin.instruction_index.is_none()
            || layer.role == LayerRole::Rest
            || layer.role == LayerRole::Vocal
            || layer.role == LayerRole::Shepard
            || layer.origin.rule == "tech.braam"
            || layer.procedural.is_some()
            || layer.events.is_empty()
            || layer.voice_id == SLOW_VOICE
            || layer
                .events
                .iter()
                .any(|event| event.dur < HELD_NOTE_SAMPLES)
        {
            continue;
        }
        layer.voice_id = SLOW_VOICE.into();
        changed += 1;
    }
    changed
}

/// `tech.tape_delay`: a dotted quarter's delay fed back at 0.55 (the soft
/// end of 0.5–0.7) through a low-pass, its wobble nine times round the loop.
#[must_use]
pub fn tape_delay(context: &RuleContext) -> TapeDelay {
    TapeDelay {
        time_samples: u32::try_from(context.beat_samples * 3 / 2).unwrap_or(u32::MAX),
        feedback_milli: 550,
        lowpass_milli: 400,
        wobble_cents_x100: 300,
        wobble_cycles_per_loop: 9,
    }
}

/// The voice-assignment fix of S3b: a layer whose voice is slow to rise
/// (`mapping.quick_voice`: `pad.slow`, a four-second attack) takes the
/// quick voice instead (a soft key) when it is a figure (an ostinato or a
/// pulse) or has a note shorter than [`HELD_NOTE_SAMPLES`], so its notes
/// do not blur into a smear (S2b: watercolor's back-and-forth figure of
/// 2.3-second notes). Held melodies and pads keep the slow voice.
pub fn quick_voices(layers: &mut [Layer], quick: &BTreeMap<String, String>) -> usize {
    let mut changed = 0;
    for layer in layers {
        let Some(voice) = quick.get(&layer.voice_id) else {
            continue;
        };
        if matches!(layer.role, LayerRole::Ostinato | LayerRole::Pulse)
            || layer
                .events
                .iter()
                .any(|event| event.dur < HELD_NOTE_SAMPLES)
        {
            layer.voice_id.clone_from(voice);
            changed += 1;
        }
    }
    changed
}
