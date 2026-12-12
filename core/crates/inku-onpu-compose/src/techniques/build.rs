//! Build (PLAN §7.2): a short figure kept going and stacked
//! (`tech.ostinato_build`), few chords held long over a pedal
//! (`tech.pedal_chords`), an endless rise (`tech.shepard`), a low growl at
//! the head of a section (`tech.braam`), a clock's tick (`tech.clock`) and
//! low drums (`tech.drums`).

use inku_onpu::{Event, Layer, LayerRole, Procedural};
use inku_score::math::DetFloat;

use crate::digest::{hash01, pick};
use crate::material::MaterialInstruction;
use crate::rules::motif::euclid;
use crate::rules::{MotifBase, Note, Pattern, RuleContext, origin};

/// The ostinato's degrees above its base: 1st, 5th, 3rd, 5th.
pub const OSTINATO_STEPS: [i32; 4] = [0, 4, 2, 4];
/// The most layers the build stacks (the ostinato and two more).
pub const MAXIMUM_STACK: usize = 3;
/// Each stacked layer enters this many bars after the one before it.
pub const STACK_ENTRY_BARS: u64 = 4;
/// Onsets are never closer than this (0.25 s).
pub const MINIMUM_ONSET_GAP: u64 = 12_000;
/// The ensemble voice of the ostinato and the chords.
pub const STRINGS_VOICE: &str = "strings.ensemble";

/// Ticks in a beat: sixteenths when they stay [`MINIMUM_ONSET_GAP`] apart
/// (60 BPM), else eighths.
#[must_use]
pub fn ticks_per_beat(context: &RuleContext) -> u64 {
    if context.beat_samples / 4 >= MINIMUM_ONSET_GAP {
        4
    } else {
        2
    }
}

fn grid(
    context: &RuleContext,
    rule: &str,
    role: LayerRole,
    voice: &str,
    period_bars: u64,
    notes: Vec<Note>,
) -> Pattern {
    Pattern {
        rule: rule.into(),
        role,
        voice_id: voice.into(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes,
        motion: None,
    }
}

/// `tech.ostinato_build`: a bar of even ticks on the ostinato steps an
/// octave below the centre, in the string ensemble; with `stack` layers, the
/// same figure again an octave lower and a third higher, softer each time
/// (their entries are staggered by [`STACK_ENTRY_BARS`] in the form).
#[must_use]
pub fn ostinato_build(context: &RuleContext, base: &MotifBase, stack: usize) -> Vec<Pattern> {
    let per_beat = ticks_per_beat(context);
    let ticks = context.beats_per_bar * per_beat;
    let tick = context.beat_samples as f64 / per_beat as f64;
    let low = base.center - context.degrees;
    let strength = f64::from(base.intensity_milli);
    [(0, 1.0), (-context.degrees, 0.9), (2, 0.8)]
        .into_iter()
        .take(stack.clamp(1, MAXIMUM_STACK))
        .map(|(shift, softer)| {
            let notes = (0..ticks)
                .map(|index| Note {
                    at: index as f64 * tick,
                    dur: tick,
                    degree: low + shift + OSTINATO_STEPS[index as usize % OSTINATO_STEPS.len()],
                    detune_cents_x100: 0,
                    velocity_milli: strength
                        * softer
                        * if index % per_beat == 0 { 0.4 } else { 0.3 },
                    mark: None,
                })
                .collect();
            grid(
                context,
                "tech.ostinato_build",
                LayerRole::Ostinato,
                STRINGS_VOICE,
                1,
                notes,
            )
        })
        .collect()
}

/// The period (bars, a divisor of the loop's bars) and the number of chords
/// of `tech.pedal_chords`: 2 to 4 chords of 2 to 4 bars each.
#[must_use]
pub fn chord_period(context: &RuleContext) -> (u64, u64) {
    for period in [12, 8, 9, 6, 16, 4] {
        if !context.bars.is_multiple_of(period) {
            continue;
        }
        for chords in [3, 2, 4] {
            if period.is_multiple_of(chords) && (2..=4).contains(&(period / chords)) {
                return (period, chords);
            }
        }
    }
    (context.grid_period_bars(4), 1)
}

/// `tech.pedal_chords`: two to four chords (1st, 3rd and 5th steps on the
/// roots 0, 3, 4 / 0, 3 / 0, 5, 3, 4) held for two to four bars each, an
/// octave below the centre; the ground drone is the pedal. A tradition
/// without chords (`harmony` `none` or `drone`) holds the base instead and
/// lets a second voice, 10 cents off, move between the roots (heterophony).
#[must_use]
pub fn pedal_chords(context: &RuleContext, base: &MotifBase, harmony: &str) -> Pattern {
    let (period_bars, chords) = chord_period(context);
    let roots: &[i32] = match chords {
        2 => &[0, 3],
        3 => &[0, 3, 4],
        4 => &[0, 5, 3, 4],
        _ => &[0],
    };
    let chord_bars = period_bars / chords;
    let span = (chord_bars * context.bar_samples()) as f64;
    let low = base.center - context.degrees;
    let velocity = f64::from(base.intensity_milli) * 0.35;
    let mut notes = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        let note = |degree, detune| Note {
            at: index as f64 * span,
            dur: span * 0.95,
            degree,
            detune_cents_x100: detune,
            velocity_milli: velocity,
            mark: None,
        };
        if harmony == "stacked" {
            notes.extend([0, 2, 4].map(|step| note(low + root + step, 0)));
        } else {
            notes.push(note(low, 0));
            notes.push(note(low + root, 1000));
        }
    }
    grid(
        context,
        "tech.pedal_chords",
        LayerRole::Texture,
        STRINGS_VOICE,
        period_bars,
        notes,
    )
}

/// The Shepard glide's bell is loudest between these (Hz), drawn by the
/// seed: below the melodies' band (S6d: 217025de's glide sang at 830 Hz,
/// among the melodies; 0e639200's, which the author found blended in, at
/// 554 Hz).
pub const SHEPARD_CENTER_HZ: (f64, f64) = (400.0, 566.0);

/// `tech.shepard`: the endless glide, an octave a loop. Procedural: the
/// synthesizer computes its phase from the loop position (PLAN §6.2 rule 3);
/// it sounds from S3b on. Each work varies it by its seed (S6b): its voice
/// (one of `voices`, tones with harmonics), four to seven octaves from two
/// or one octave below the tonic, and where its bell is loudest. S6d (the
/// author heard 217025de's glide as a fifties thriller's organ, 0e639200's
/// as blending in): every glide moves an octave a loop, as slow as a glide
/// can and still close at the seam (1 to 3 before); it rises in one work of
/// three and falls in the others (rising in two of three before), and its
/// bell sits at [`SHEPARD_CENTER_HZ`].
#[must_use]
pub fn shepard(
    instruction: &MaterialInstruction,
    tonic_millihz: u32,
    voices: &[String],
    seed: u64,
) -> Layer {
    let cycles = 1;
    let octaves = 4 + pick(3, seed, "onpu:shepard.octaves", 4) as u8;
    let below = 1 + pick(4, seed, "onpu:shepard.base", 2) as u32;
    let base_millihz = tonic_millihz >> below;
    let (low, high) = SHEPARD_CENTER_HZ;
    let target = low * (high / low).dpowf(hash01(5, seed, "onpu:shepard.center"));
    let center = (target * 1000.0 / f64::from(base_millihz.max(1))).dln() / std::f64::consts::LN_2;
    let center_octave_x100 = (100.0 * center)
        .round()
        .clamp(50.0, 100.0 * f64::from(octaves) - 50.0) as i16;
    Layer {
        id: 0,
        origin: origin(Some(instruction), "tech.shepard"),
        role: LayerRole::Shepard,
        voice_id: voices
            .get(pick(0, seed, "onpu:shepard.voice", voices.len()))
            .map_or_else(|| "shepard.sine".into(), Clone::clone),
        cycles_per_loop: cycles,
        window: [0, 0],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: Vec::new(),
        motion: None,
        procedural: Some(Procedural::Shepard {
            // S6e: every glide falls, as 0e639200's (the author found the
            // others a drawn-out siren and 0e639200's at one with the rest).
            rising: false,
            octaves,
            cycles_per_loop: cycles,
            center_octave_x100,
            base_millihz,
        }),
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// `tech.braam`: a layer whose notes [`place_braam`] puts at the head of its
/// window once the form has given it one.
#[must_use]
pub fn braam(instruction: &MaterialInstruction) -> Layer {
    Layer {
        id: 0,
        origin: origin(Some(instruction), "tech.braam"),
        role: LayerRole::Texture,
        voice_id: "braam".into(),
        cycles_per_loop: 1,
        window: [0, 0],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: Vec::new(),
        motion: None,
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// The bars from one braam to the next (S6b: 8, before one braam and a
/// second in the middle of a window of 16 bars or more; S6d: 12, the
/// author found it could be held back more), the bars each lasts at most,
/// and its strength (a share of the instruction's intensity).
pub const BRAAM_EVERY_BARS: u64 = 12;
pub const BRAAM_BARS: u64 = 3;
pub const BRAAM_STRENGTH: f64 = 0.6;

/// The braam's notes: a bar after its window opens (past the fade) and then
/// every [`BRAAM_EVERY_BARS`]; each up to [`BRAAM_BARS`] long, two octaves
/// below the centre, at [`BRAAM_STRENGTH`] of the instruction's intensity
/// (S6b: 0.9 every 8 bars for 4; it took 74% of 6f80d218's energy).
pub fn place_braam(context: &RuleContext, base: &MotifBase, layer: &mut Layer) {
    let bar = context.bar_samples();
    let [enter, leave] = layer.window;
    let bars = (leave - enter) / bar;
    let first = if bars >= 2 { enter + bar } else { enter };
    let heads: Vec<u64> = (0..)
        .map(|index| first + index * BRAAM_EVERY_BARS * bar)
        .take_while(|&at| at < leave)
        .collect();
    let velocity = (f64::from(base.intensity_milli) * BRAAM_STRENGTH).round() as u16;
    layer.events = heads
        .into_iter()
        .filter(|&at| at < leave)
        .map(|at| Event {
            at,
            dur: (BRAAM_BARS * bar).min(leave - at).max(1),
            degree: (base.center - 2 * context.degrees) as i16,
            detune_cents_x100: 0,
            velocity_milli: velocity.min(1000),
        })
        .collect();
}

/// `tech.clock`: a soft wooden tick on every beat, an octave above the
/// centre (a struck voice rather than the white-noise tick, which tires the
/// ear).
#[must_use]
pub fn clock(context: &RuleContext, base: &MotifBase) -> Pattern {
    let beat = context.beat_samples as f64;
    let notes = (0..context.beats_per_bar)
        .map(|index| Note {
            at: index as f64 * beat,
            dur: beat / 4.0,
            degree: base.center + context.degrees,
            detune_cents_x100: 0,
            velocity_milli: f64::from(base.intensity_milli) * 0.2,
            mark: None,
        })
        .collect();
    grid(
        context,
        "tech.clock",
        LayerRole::Pulse,
        "modal.wood",
        1,
        notes,
    )
}

/// `tech.drums`: the low membrane on the Euclidean rhythm E(3, 8) of a
/// bar's eighths (scaled to the bar), two octaves below the centre.
#[must_use]
pub fn drums(context: &RuleContext, base: &MotifBase) -> Pattern {
    let pulses = context.beats_per_bar * 2;
    let onsets = (pulses * 3).div_ceil(8).max(1);
    let tick = context.beat_samples as f64 / 2.0;
    let notes = (0..pulses)
        .filter(|&index| euclid(onsets, pulses, index))
        .map(|index| Note {
            at: index as f64 * tick,
            dur: tick * 2.0,
            degree: base.center - 2 * context.degrees,
            detune_cents_x100: 0,
            velocity_milli: f64::from(base.intensity_milli) * 0.45,
            mark: None,
        })
        .collect();
    grid(
        context,
        "tech.drums",
        LayerRole::Pulse,
        "membrane.low",
        1,
        notes,
    )
}
