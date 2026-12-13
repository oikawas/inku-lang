//! Sequenced scales (PLAN §7.3): a machine's sequence played through the
//! chosen scale (`tech.sequenced_scales`), layered voices
//! (`tech.layered_vocal`) and a step up in key (`tech.step_modulation`).

use inku_onpu::{Cycle, Layer, LayerRole, Motion, MotionShape, MotionTarget, TonicShift};

use crate::form::seam_bars;
use crate::harmony::Progression;
use crate::material::MaterialInstruction;
use crate::rules::motif::euclid;
use crate::rules::{MotifBase, Note, Pattern, RuleContext};

/// Onsets of the sequence in eight pulses (E(5, 8), scaled to the bar).
pub const SEQUENCE_ONSETS_IN_EIGHT: u64 = 5;
/// The degrees the sequence climbs through, without a grid's rows.
pub const SEQUENCE_SPAN: u64 = 5;
/// The key change rises by the scale's first step, at most this much
/// (1/100 cents; a whole tone).
pub const MAXIMUM_SHIFT_CENTS_X100: i32 = 20_000;
/// The key change starts this many bars before the swell's peak.
pub const SHIFT_LEAD_BARS: u64 = 4;

/// `tech.sequenced_scales`: eighths on the Euclidean rhythm E(5, 8) of each
/// bar (scaled to the bar), two bars a period: the first bar climbs the
/// scale step by step from an octave below the centre, the second comes
/// back. A grid's rows set how many steps it climbs (2 to 5). The voice is
/// the square lead when a computer drew, else the metallophone.
#[must_use]
pub fn sequenced_scales(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    voice: &str,
) -> Pattern {
    let period_bars = context.grid_period_bars(2);
    let pulses = context.beats_per_bar * 2;
    let onsets = (pulses * SEQUENCE_ONSETS_IN_EIGHT).div_ceil(8).max(1);
    let span = match (instruction.layout.as_deref(), instruction.rows) {
        (Some("grid"), Some(rows)) => u64::from(rows).clamp(2, 5),
        _ => SEQUENCE_SPAN,
    };
    let tick = context.beat_samples as f64 / 2.0;
    let low = base.center - context.degrees;
    let strength = f64::from(base.intensity_milli);
    let mut notes = Vec::new();
    for bar in 0..period_bars {
        let onsets_of_bar = (0..pulses).filter(|&pulse| euclid(onsets, pulses, pulse));
        for (step, pulse) in onsets_of_bar.enumerate() {
            let step = step as u64;
            let up = (step % span) as i32;
            let degree = if bar % 2 == 0 {
                up
            } else {
                span as i32 - 1 - up
            };
            notes.push(Note {
                at: (bar * pulses + pulse) as f64 * tick,
                dur: tick,
                degree: low + degree,
                detune_cents_x100: 0,
                velocity_milli: strength * if step == 0 { 0.4 } else { 0.3 },
                mark: None,
            });
        }
    }
    Pattern {
        rule: "tech.sequenced_scales".into(),
        role: LayerRole::Pulse,
        voice_id: voice.into(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes,
        motion: None,
    }
}

/// The voices of a choir (S6e: they sing four parts).
pub const CHOIR_PREFIX: &str = "formant.choir";

/// S6f: the men's voices under a choir and under a solo voice (the
/// author: the choir and the solo lack a low end).
pub const MEN_CHOIR_VOICE: &str = "formant.choir.male";
pub const MAN_SOLO_VOICE: &str = "formant.solo.male";
/// Where the men's root lies below the tonic (1/100 cents): the works'
/// tonics lie at 390 to 625 Hz, so a man sings from about 100 to 250 Hz.
pub const MEN_ROOT_CENTS_X100: (i64, i64) = (-270_000, -150_000);
/// The men sing at this share of the upper voices' strength (under them).
pub const MEN_SHARE: f64 = 0.7;

/// `tech.layered_vocal`: the presence's voice (one voice or a choir) holding
/// the 1st, 3rd and 5th steps at the centre through each four bars (S6e: a
/// choir with the root an octave below too). S6f: and a man's voice (or a
/// men's choir) on the root in the octave of [`MEN_ROOT_CENTS_X100`] and
/// the fifth above it.
#[must_use]
pub fn layered_vocal(context: &RuleContext, base: &MotifBase, voice: &str) -> Vec<Pattern> {
    let period_bars = context.grid_period_bars(4);
    let period = (period_bars * context.bar_samples()) as f64;
    // The step nearest a fifth above the root.
    let fifth = (1..context.degrees.max(2))
        .min_by_key(|&step| (context.cents_x100(step) - 70_000).abs())
        .unwrap_or(1);
    // The centre's octave lying 1500 to 2700 cents below the tonic.
    let mut men_root = base.center;
    while context.cents_x100(men_root) >= MEN_ROOT_CENTS_X100.1 {
        men_root -= context.degrees.max(1);
    }
    while context.cents_x100(men_root) < MEN_ROOT_CENTS_X100.0 {
        men_root += context.degrees.max(1);
    }
    let men = Pattern {
        rule: "tech.layered_vocal".into(),
        role: LayerRole::Vocal,
        voice_id: if voice.starts_with(CHOIR_PREFIX) {
            MEN_CHOIR_VOICE
        } else {
            MAN_SOLO_VOICE
        }
        .into(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes: [0, fifth]
            .iter()
            .map(|step| Note {
                at: 0.0,
                dur: period * 0.9,
                degree: men_root + step,
                detune_cents_x100: 0,
                velocity_milli: f64::from(base.intensity_milli) * 0.35 * MEN_SHARE,
                mark: None,
            })
            .collect(),
        motion: None,
    };
    let upper = Pattern {
        rule: "tech.layered_vocal".into(),
        role: LayerRole::Vocal,
        voice_id: voice.into(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        // S6e (the author: deepen the choir, layer it): a choir sings its
        // chord over the root an octave below, four voices.
        notes: [0, 2, 4]
            .iter()
            .copied()
            .chain(voice.starts_with(CHOIR_PREFIX).then_some(-context.degrees))
            .map(|step| Note {
                at: 0.0,
                dur: period * 0.9,
                degree: base.center + step,
                detune_cents_x100: 0,
                velocity_milli: f64::from(base.intensity_milli) * 0.35,
                mark: None,
            })
            .collect(),
        motion: None,
    };
    let mut parts = vec![upper, men];
    let stagger = (0.08 * period).min(context.beat_samples as f64);
    for (order, pattern) in parts.iter_mut().enumerate() {
        for note in &mut pattern.notes {
            note.at += order as f64 * stagger;
            note.dur = note.dur.min(period - note.at);
        }
    }
    parts
}

/// Give each layer of the choir a slow change of brightness unless the
/// score has already given it a motion.
pub(crate) fn vocal_motion(layer: &mut Layer) {
    if layer.origin.rule == "tech.layered_vocal" && layer.motion.is_none() {
        layer.motion = Some(Motion {
            target: MotionTarget::Brightness,
            shape: MotionShape::Smooth,
            depth_milli: 220,
            depth_cents_x100: 0,
            cycles_per_loop: 2,
            phase_milli: 0,
        });
    }
}

/// `tech.step_modulation`: once a loop, the tonic rises by the scale's first
/// step (at most a whole tone) [`SHIFT_LEAD_BARS`] before the swell's peak
/// (0.66 L for jo-ha-kyu, 0.5 L for the circle), gliding over a bar, and
/// returns at the last bar a layer may sound in (0.97 L), where only the
/// ground sounds; the ground's held note keeps its pitch throughout. `None`
/// when the scale has one degree or the loop has no room.
///
/// `switch` (the harmony side, S6c): the rise moves to the nearest start of a turn of the progression
/// (else of a chord) inside the seam margins, and both changes take `ramp`
/// samples, a switch rather than a glide.
#[must_use]
pub fn step_modulation(
    context: &RuleContext,
    cycle: &Cycle,
    kind: &str,
    switch: Option<(&Progression, u32)>,
) -> Option<Vec<TonicShift>> {
    let cents = (*context.scale_cents_x100.get(1)?).min(MAXIMUM_SHIFT_CENTS_X100);
    let bars = u64::from(cycle.bars);
    let (first, last) = seam_bars(bars);
    let peak = if kind == "jo_ha_kyu" { 0.66 } else { 0.5 };
    let mut up = ((peak * bars as f64).round() as u64)
        .saturating_sub(SHIFT_LEAD_BARS)
        .max(first);
    if let Some((progression, _)) = switch {
        // The nearest start of a turn of the progression inside the
        // margins, else the nearest chord change.
        let nearest = |turn_only: bool| {
            progression
                .slots
                .iter()
                .filter(|slot| !turn_only || slot.turn_start)
                .map(|slot| slot.from_bar)
                .filter(|&at| (first..last).contains(&at))
                .min_by_key(|&at| (at.abs_diff(up), at))
        };
        if let Some(at) = nearest(true).or_else(|| nearest(false)) {
            up = at;
        }
    }
    if cents <= 0 || up >= last {
        return None;
    }
    let bar = context.bar_samples();
    let ramp = switch.map_or_else(|| u32::try_from(bar).unwrap_or(u32::MAX), |(_, ramp)| ramp);
    Some(vec![
        TonicShift {
            at: up * bar,
            cents_x100: cents,
            ramp_samples: ramp,
        },
        TonicShift {
            at: last * bar,
            cents_x100: 0,
            ramp_samples: ramp,
        },
    ])
}
