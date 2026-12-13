//! S6d: the dynamics and the small timing of a struck or plucked melody
//! (the author found 22dba803's strings "played flat", where a plucked
//! string takes strong dynamics and rhythm).
//!
//! Both work on a written-out layer, by each note's place in the layer's
//! period, so every period is shaped and moved alike (T-LOOP-1).

use inku_onpu::{Layer, LayerRole, Motion, MotionShape, MotionTarget};
use inku_score::math::DetFloat;

use super::RuleContext;
use crate::digest::{hash01, pick};

/// The voices whose melodies are shaped: plucked strings, keys, struck
/// bars and FM bells.
pub const STRUCK_PREFIXES: [&str; 4] = ["pluck.", "keys.", "modal.", "fm."];
/// A phrase begins after a gap this many times the usual onset interval.
pub const PHRASE_GAP: f64 = 1.6;
/// Without gaps, a phrase is this many onsets.
pub const PHRASE_ONSETS: usize = 4;
/// A phrase's first onset is this much stronger.
pub const PHRASE_HEAD: f64 = 1.18;
/// Inside a phrase the strength rises to the middle and falls again:
/// `ARC_LOW + ARC_SPAN · sin(π r)`.
pub const ARC_LOW: f64 = 0.82;
pub const ARC_SPAN: f64 = 0.30;
/// On the beat grid: a bar's head, a beat and between the beats.
pub const BAR_HEAD: f64 = 1.12;
pub const OFF_BEAT: f64 = 0.88;
/// Each onset varies by up to ± this share.
pub const NOTE_SWAY: f64 = 0.06;
/// A shaped note is at most this many times its strength before.
pub const SHAPE_MOST: f64 = 1.5;
/// The most a note is played late (10 ms).
pub const RUBATO_SAMPLES: f64 = 480.0;

/// Whether a voice's melodies are shaped.
#[must_use]
pub fn struck(voice_id: &str) -> bool {
    STRUCK_PREFIXES
        .iter()
        .any(|prefix| voice_id.starts_with(prefix))
}

fn rubato_eligible(role: LayerRole, voice_id: &str) -> bool {
    matches!(role, LayerRole::Melody | LayerRole::Ostinato) && struck(voice_id)
}

fn velocity_shaped(role: LayerRole, voice_id: &str) -> bool {
    role == LayerRole::Pulse || voice_id.starts_with("strings.") || voice_id.starts_with("formant.")
}

/// The period of a written-out layer: its notes per period, or `None`
/// when they do not divide into its periods.
fn per_period(layer: &Layer) -> Option<usize> {
    let cycles = layer.cycles_per_loop.max(1) as usize;
    (!layer.events.is_empty() && layer.events.len().is_multiple_of(cycles))
        .then(|| layer.events.len() / cycles)
}

/// Shape the onsets of the first period, using the next period's first
/// note to find a phrase that starts or ends at the period boundary.
fn phrase_factors(
    onsets: &[u64],
    next_first: u64,
    factor: impl Fn(usize, usize, bool) -> f64,
) -> Vec<f64> {
    let groups = onsets.len();
    let gaps: Vec<u64> = (0..groups)
        .map(|index| {
            if index + 1 < groups {
                onsets[index + 1] - onsets[index]
            } else {
                next_first.saturating_sub(onsets[index])
            }
        })
        .collect();
    let mut sorted = gaps.clone();
    sorted.sort_unstable();
    let usual = sorted[groups / 2] as f64;
    let mut heads: Vec<bool> = (0..groups)
        .map(|index| gaps[(index + groups - 1) % groups] as f64 > PHRASE_GAP * usual)
        .collect();
    if groups > 1 && !heads.iter().any(|head| *head) {
        heads = (0..groups)
            .map(|index| index % PHRASE_ONSETS == 0)
            .collect();
    }
    let first = heads.iter().position(|head| *head).unwrap_or(0);
    let mut factors = vec![1.0; groups];
    let mut done = 0;
    while done < groups {
        let start = (first + done) % groups;
        let mut phrase = 1;
        while done + phrase < groups && !heads[(first + done + phrase) % groups] {
            phrase += 1;
        }
        for step in 0..phrase {
            factors[(start + step) % groups] = factor(step, phrase, groups > 1);
        }
        done += phrase;
    }
    factors
}

/// Shape strengths after voices settle. Struck melodies keep their mean
/// strength. String and vowel phrases and pulse accents only soften notes.
/// Each period repeats the first period's dynamics.
pub fn shape(context: &RuleContext, layer: &mut Layer) -> bool {
    let gentle = velocity_shaped(layer.role, &layer.voice_id);
    if (!gentle && !rubato_eligible(layer.role, &layer.voice_id))
        || layer.procedural.is_some()
        || layer.origin.instruction_index.is_none()
    {
        return false;
    }
    let Some(count) = per_period(layer) else {
        return false;
    };
    let length = context.length;
    let cycles = u64::from(layer.cycles_per_loop.max(1));
    let events = &layer.events;
    let mut onsets: Vec<u64> = events[..count].iter().map(|event| event.at).collect();
    onsets.dedup();
    let next_first = events
        .get(count)
        .map_or(events[0].at + length, |event| event.at);
    let bar = context.bar_samples();
    if gentle {
        let factors = if layer.role == LayerRole::Pulse {
            onsets
                .iter()
                .map(|at| {
                    if at.is_multiple_of(bar) {
                        1.0
                    } else if at.is_multiple_of(context.beat_samples) {
                        0.90
                    } else {
                        0.78
                    }
                })
                .collect()
        } else {
            phrase_factors(&onsets, next_first, |step, phrase, _| {
                let u = (step as f64 + 0.5) / phrase as f64;
                0.85 + 0.15 * (std::f64::consts::PI * u).dsin()
            })
        };
        let note_factors: Vec<_> = events[..count]
            .iter()
            .map(|event| factors[onsets.partition_point(|&at| at < event.at)])
            .collect();
        for (index, event) in layer.events.iter_mut().enumerate() {
            event.velocity_milli =
                (f64::from(event.velocity_milli) * note_factors[index % count]).round() as u16;
        }
        return true;
    }
    let mut factors = phrase_factors(&onsets, next_first, |step, phrase, multiple| {
        let r = (step as f64 + 0.5) / phrase as f64;
        let mut factor = ARC_LOW + ARC_SPAN * (std::f64::consts::PI * r).dsin();
        if step == 0 && multiple {
            factor *= PHRASE_HEAD;
        }
        factor
    });
    let whole_bars = length.is_multiple_of(cycles) && (length / cycles).is_multiple_of(bar);
    let salt = format!(
        "onpu:dynamics:{}:{}",
        layer.origin.instruction_index.unwrap_or(0),
        layer.origin.rule
    );
    for (index, factor) in factors.iter_mut().enumerate() {
        if whole_bars {
            let at = onsets[index];
            *factor *= if at.is_multiple_of(bar) {
                BAR_HEAD
            } else if at.is_multiple_of(context.beat_samples) {
                1.0
            } else {
                OFF_BEAT
            };
        }
        *factor *= 1.0 + NOTE_SWAY * (2.0 * hash01(index as i64, context.seed, &salt) - 1.0);
    }
    let note_factor: Vec<f64> = events[..count]
        .iter()
        .map(|event| factors[onsets.partition_point(|&onset| onset < event.at)])
        .collect();
    let before: f64 = events[..count]
        .iter()
        .map(|event| f64::from(event.velocity_milli))
        .sum();
    let after: f64 = events[..count]
        .iter()
        .zip(&note_factor)
        .map(|(event, factor)| f64::from(event.velocity_milli) * factor)
        .sum();
    if after <= 0.0 {
        return false;
    }
    let scale = before / after;
    for (index, event) in layer.events.iter_mut().enumerate() {
        let strength =
            (note_factor[index % count] * scale).min(SHAPE_MOST) * f64::from(event.velocity_milli);
        event.velocity_milli = strength.round().clamp(0.0, 1000.0) as u16;
    }
    true
}

/// A struck melody's notes off the beat played a little late (up to
/// [`RUBATO_SAMPLES`]), each by its place in the layer's period, so every
/// period moves alike. Notes on a beat, notes that would leave the window or
/// the loop, and layers whose notes do not divide into their periods stay.
/// Returns whether the layer changed.
pub fn rubato(context: &RuleContext, layer: &mut Layer) -> bool {
    if !rubato_eligible(layer.role, &layer.voice_id)
        || layer.procedural.is_some()
        || layer.events.is_empty()
        || layer.origin.instruction_index.is_none()
    {
        return false;
    }
    let Some(per_period) = per_period(layer) else {
        return false;
    };
    let length = context.length;
    let beat = context.beat_samples;
    let [enter, leave] = layer.window;
    let span = (leave + length - enter) % length;
    let inside = |at: u64| span == 0 || (at + length - enter) % length < span;
    let salt = format!(
        "onpu:rubato:{}:{}",
        layer.origin.instruction_index.unwrap_or(0),
        layer.origin.rule
    );
    // A note moves only when every period's copy of it can: off the beat,
    // staying inside the window and the loop.
    let late: Vec<u64> = (0..per_period)
        .map(|place| {
            let late = (hash01(place as i64, context.seed, &salt) * RUBATO_SAMPLES) as u64;
            let free = (place..layer.events.len())
                .step_by(per_period)
                .all(|index| {
                    let at = layer.events[index].at;
                    !at.is_multiple_of(beat)
                        && at + late < length
                        && inside(at) == inside(at + late)
                });
            if free { late } else { 0 }
        })
        .collect();
    let mut changed = false;
    for (index, event) in layer.events.iter_mut().enumerate() {
        let late = late[index % per_period];
        if late > 0 {
            event.at += late;
            changed = true;
        }
    }
    if changed {
        layer
            .events
            .sort_by_key(|event| (event.at, event.degree, event.detune_cents_x100));
    }
    changed
}

/// Give the main melody one arc per window. Cull a fifth of eligible
/// late, short offbeat onsets by their position in the whole loop.
pub fn main_arc(context: &RuleContext, layer: &mut Layer, vertical: bool) {
    layer.cycles_per_loop = 1;
    let [enter, leave] = layer.window;
    let span = leave.saturating_sub(enter).max(1);
    if !vertical {
        let instruction = layer.origin.instruction_index.unwrap_or(0);
        let salt = format!("onpu:main-arc:{instruction}");
        let late = context.length * 88 / 100;
        layer.events.retain(|event| {
            event.at <= late
                || event.dur >= context.beat_samples
                || event.at.is_multiple_of(context.beat_samples)
                || hash01(event.at as i64, context.seed, &salt) >= 0.20
        });
    }
    for event in &mut layer.events {
        let u = event.at.saturating_sub(enter).min(span) as f64 / span as f64;
        let factor = 0.82 + 0.18 * (std::f64::consts::PI * u.dpowf(0.85)).dsin();
        event.velocity_milli = (f64::from(event.velocity_milli) * factor).round() as u16;
    }
}

/// Add a slow whole-loop motion to a pad or cloud that has no motion yet.
pub fn texture_motion(context: &RuleContext, layer: &mut Layer) {
    if layer.motion.is_some() {
        return;
    }
    let (target, shape, depth_milli, rates) = match layer.origin.rule.as_str() {
        "texture.pad" => (MotionTarget::Brightness, MotionShape::Smooth, 220, 3),
        "texture.grain" | "motif.cloud" => (MotionTarget::Pan, MotionShape::Sine, 200, 2),
        _ => return,
    };
    let index = i64::from(layer.origin.instruction_index.unwrap_or(0));
    layer.motion = Some(Motion {
        target,
        shape,
        depth_milli,
        depth_cents_x100: 0,
        cycles_per_loop: 2 + pick(index, context.seed, "onpu:texture-motion.rate", rates) as u32,
        phase_milli: pick(index, context.seed, "onpu:texture-motion.phase", 1000) as u16,
    });
}
