//! Build (PLAN §7.2): a short figure kept going and stacked
//! (`tech.ostinato_build`), few chords held long over a pedal
//! (`tech.pedal_chords`), an endless rise (`tech.shepard`), a low growl at
//! the head of a section (`tech.braam`), a clock's tick (`tech.clock`) and
//! low drums (`tech.drums`).

use inku_onpu::{Event, Layer, LayerRole, Motion, MotionShape, MotionTarget, Procedural};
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
/// S6f: the low strings (cellos and basses) under the ostinato and the
/// chords (the author: df08241b's strings lack a low end).
pub const LOW_STRINGS_VOICE: &str = "strings.low";
/// The low strings' strength against the strings' (S6f 0.9).
pub const LOW_STRINGS_SHARE: f64 = 1.0;
/// S6g (the author: the low strings may be grander): their layers stand
/// this much higher (1/100 dB): six bows and a slower swell alone left them
/// 4 to 8 dB quieter, and they stand 2 to 4 dB above S6f's. A gain, not a
/// strength, so the techniques keep their gentle strengths.
pub const LOW_STRINGS_LIFT_CDB: i16 = 680;
/// S6f: the ostinato's period (bars) and the root it stands on in each of
/// its bars (scale steps): a figure of four bars that moves, not one bar
/// over and over (the author: df08241b's loop is short).
pub const OSTINATO_BARS: u64 = 4;
pub const OSTINATO_ROOTS: [i32; 4] = [0, 0, 3, 4];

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

/// An occasional call, counted with the instruction's other pitched layers.
pub(crate) fn creature(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    voice: &str,
) -> Pattern {
    let (first, last) = crate::form::seam_bars(context.bars);
    let seed = context.seed;
    let index = i64::from(instruction.index);
    let bar = context.bar_samples();
    let mut notes = Vec::new();
    let mut call = first + 2 + pick(index, seed, "onpu:creature.entry", 3) as u64;
    while call < last {
        let key = index * context.bars as i64 + call as i64;
        let count = 2 + pick(key, seed, "onpu:creature.notes", 2);
        let pitch =
            base.center + context.degrees / 2 + pick(key, seed, "onpu:creature.pitch", 4) as i32;
        for step in 0..count {
            notes.push(Note {
                at: (call * bar + step as u64 * MINIMUM_ONSET_GAP) as f64,
                dur: (context.beat_samples / 8).clamp(2400, 4800) as f64,
                degree: pitch + if step % 2 == 0 { 0 } else { 2 },
                detune_cents_x100: 0,
                velocity_milli: 0.2 * f64::from(base.intensity_milli),
                mark: None,
            });
        }
        call += 4 + pick(key, seed, "onpu:creature.interval", 5) as u64;
    }
    grid(
        context,
        "ornament.creature",
        LayerRole::Texture,
        voice,
        context.bars,
        notes,
    )
}

/// `tech.ostinato_build`: even ticks on the ostinato steps an octave below
/// the centre, in the string ensemble, over [`OSTINATO_BARS`] bars each on
/// its root of [`OSTINATO_ROOTS`], the last tick a step above the base
/// leading back (S6f: one bar before); with `stack` layers, the low strings
/// on the roots two octaves below (a note a beat, the fifth on the third
/// beat of four) and the figure a third higher, softer each time (their
/// entries are staggered by [`STACK_ENTRY_BARS`] in the form).
#[must_use]
pub fn ostinato_build(context: &RuleContext, base: &MotifBase, stack: usize) -> Vec<Pattern> {
    let per_beat = ticks_per_beat(context);
    let ticks = context.beats_per_bar * per_beat;
    let tick = context.beat_samples as f64 / per_beat as f64;
    let beat = context.beat_samples as f64;
    let bar = context.bar_samples() as f64;
    let low = base.center - context.degrees;
    let strength = f64::from(base.intensity_milli);
    let period = context.grid_period_bars(OSTINATO_BARS);
    let root = |bar_index: u64| OSTINATO_ROOTS[(bar_index % OSTINATO_BARS) as usize];
    let fifth = context.degrees.min(7) * 4 / 7;
    let figure = |shift: i32, softer: f64| -> Vec<Note> {
        (0..period)
            .flat_map(|bar_index| {
                (0..ticks).map(move |index| {
                    let last = bar_index + 1 == period && index + 1 == ticks && period > 1;
                    let step = if last {
                        1
                    } else {
                        root(bar_index) + OSTINATO_STEPS[index as usize % OSTINATO_STEPS.len()]
                    };
                    Note {
                        at: bar_index as f64 * bar + index as f64 * tick,
                        dur: tick,
                        degree: low + shift + step,
                        detune_cents_x100: 0,
                        velocity_milli: strength
                            * softer
                            * if index % per_beat == 0 { 0.4 } else { 0.3 },
                        mark: None,
                    }
                })
            })
            .collect()
    };
    let bass = || -> Vec<Note> {
        (0..period)
            .flat_map(|bar_index| {
                (0..context.beats_per_bar).map(move |index| Note {
                    at: bar_index as f64 * bar + index as f64 * beat,
                    dur: beat,
                    degree: low - context.degrees
                        + root(bar_index)
                        + if index == 2 && context.beats_per_bar == 4 {
                            fifth
                        } else {
                            0
                        },
                    detune_cents_x100: 0,
                    velocity_milli: strength
                        * LOW_STRINGS_SHARE
                        * if index == 0 { 0.4 } else { 0.3 },
                    mark: None,
                })
            })
            .collect()
    };
    let mut patterns = Vec::new();
    for layer in 0..stack.clamp(1, MAXIMUM_STACK) {
        let (voice, notes) = match layer {
            0 => (STRINGS_VOICE, figure(0, 1.0)),
            1 => (LOW_STRINGS_VOICE, bass()),
            _ => (STRINGS_VOICE, figure(2, 0.8)),
        };
        patterns.push(grid(
            context,
            "tech.ostinato_build",
            LayerRole::Ostinato,
            voice,
            period,
            notes,
        ));
    }
    patterns
}

/// The period (bars, a divisor of the loop's bars) and the number of chords
/// of `tech.pedal_chords`: 2 to 4 chords of 2 to 4 bars each, twice over
/// (another way the second time) where the loop's bars allow (S6f: the
/// author found 74c5804d's strings looping).
#[must_use]
pub fn chord_period(context: &RuleContext) -> (u64, u64) {
    for period in [12, 8, 9, 6, 16, 4] {
        if !context.bars.is_multiple_of(period) {
            continue;
        }
        for chords in [3, 2, 4] {
            if period.is_multiple_of(chords) && (2..=4).contains(&(period / chords)) {
                if context.bars.is_multiple_of(2 * period) {
                    return (2 * period, 2 * chords);
                }
                return (period, chords);
            }
        }
    }
    (context.grid_period_bars(4), 1)
}

/// The roots (scale steps) of `tech.pedal_chords`' chords: 0, 3 / 0, 3, 4 /
/// 0, 5, 3, 4, and twice as many the second way (S6f).
#[must_use]
pub fn chord_roots(chords: u64) -> &'static [i32] {
    match chords {
        2 => &[0, 3],
        3 => &[0, 3, 4],
        4 => &[0, 5, 3, 4],
        6 => &[0, 3, 4, 5, 3, 4],
        8 => &[0, 5, 3, 4, 0, 2, 3, 4],
        _ => &[0],
    }
}

/// `tech.pedal_chords`: two to four chords (1st, 3rd and 5th steps on the
/// roots of [`chord_roots`]) held for two to four bars each, an octave
/// below the centre; the ground drone is the pedal. A tradition without
/// chords (`harmony` `none` or `drone`) holds the base instead and lets a
/// second voice, 10 cents off, move between the roots (heterophony). S6f:
/// each chord is held to the next (the author heard 74c5804d's strings
/// stop and bow again every chord: 0.95 of it before), so a held tone is
/// tied and a moving one passes on without a gap; and the low strings play
/// each root two octaves below the centre.
#[must_use]
pub fn pedal_chords(context: &RuleContext, base: &MotifBase, harmony: &str) -> Vec<Pattern> {
    let (period_bars, chords) = chord_period(context);
    let roots = chord_roots(chords);
    let chord_bars = period_bars / chords;
    let span = (chord_bars * context.bar_samples()) as f64;
    let low = base.center - context.degrees;
    let bass_max = low - context.degrees + roots.iter().copied().max().unwrap_or(0);
    let velocity = f64::from(base.intensity_milli) * 0.35;
    let mut notes = Vec::new();
    let mut bass = Vec::new();
    let mut previous = None;
    for (index, root) in roots.iter().enumerate() {
        let note = |degree, detune, velocity| Note {
            at: index as f64 * span,
            dur: span,
            degree,
            detune_cents_x100: detune,
            velocity_milli: velocity,
            mark: None,
        };
        if harmony == "stacked" {
            let triad = [0, 2, 4].map(|step| low + root + step);
            let voiced =
                crate::harmony::voice_triad(context, triad, previous.unwrap_or(triad), bass_max);
            notes.extend(voiced.map(|degree| note(degree, 0, velocity)));
            previous = Some(voiced);
        } else {
            notes.push(note(low, 0, velocity));
            notes.push(note(low + root, 1000, velocity));
        }
        bass.push(note(
            low - context.degrees + root,
            0,
            LOW_STRINGS_SHARE * velocity,
        ));
    }
    vec![
        grid(
            context,
            "tech.pedal_chords",
            LayerRole::Texture,
            STRINGS_VOICE,
            period_bars,
            notes,
        ),
        grid(
            context,
            "tech.pedal_chords",
            LayerRole::Texture,
            LOW_STRINGS_VOICE,
            period_bars,
            bass,
        ),
    ]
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

/// S6f (the author: the Shepard glide goes nowhere and sounds like an organ
/// at times; take gagaku's instruments as the model): the shō. Its chords
/// (aitake) are clusters of the scale's tones nearest 0, 200, 700 and 900
/// cents above a root, in every octave between these (Hz), the ones near
/// the edges softer.
pub const SHO_WINDOW_HZ: (f64, f64) = (330.0, 1000.0);
pub const SHO_SHAPE_CENTS: [f64; 4] = [0.0, 200.0, 700.0, 900.0];
/// A chord lasts about this many bars; one pipe after another changes
/// this far apart (s), as the fingers move (temochi); the breath swells
/// once every two chords.
pub const SHO_CHORD_BARS: u64 = 2;
pub const SHO_STAGGER_S: f64 = 0.25;
pub const SHO_VOICE: &str = "sho";
/// S6g / mild refinement: 0.21 → 0.17 (with warm vowel o formants sitting
/// inside the cluster window, the shō blends softly without crowding the ear).
pub const SHO_STRENGTH: f64 = 0.17;
pub const SHO_BREATH_MILLI: u16 = 400;

/// `tech.shepard`'s shō (S6f): a chord every [`SHO_CHORD_BARS`] or so, its
/// root a scale step lower each time, so a whole octave falls over as many
/// chords as the scale has steps and the loop closes (the endless fall of
/// the glide, now carried by the chords: a tone falling out of the window
/// at the bottom comes back at the top). A tone in two chords running is
/// held; the others leave and enter one by one [`SHO_STAGGER_S`] apart,
/// high to low. The breath swells over every two chords.
#[must_use]
pub fn sho(context: &RuleContext, base: &MotifBase, tonic_millihz: u32) -> Pattern {
    let steps = context.degrees.max(1);
    let chords = u64::try_from(steps).unwrap_or(1);
    // The period: the divisor of the loop's bars nearest `chords` chords of
    // two bars (the longer of equals).
    let wanted = chords * SHO_CHORD_BARS;
    let period_bars = (1..=context.bars.max(1))
        .filter(|bars| context.bars.is_multiple_of(*bars))
        .min_by_key(|&bars| (bars.abs_diff(wanted), std::cmp::Reverse(bars)))
        .unwrap_or(1);
    let period = (period_bars * context.bar_samples()) as f64;
    let span = period / chords as f64;
    let tonic = f64::from(tonic_millihz.max(1)) / 1000.0;
    let cents = |degree: i32| context.cents_x100(degree) as f64 / 100.0;
    let window = (
        1200.0 * (SHO_WINDOW_HZ.0 / tonic).dln() / std::f64::consts::LN_2,
        1200.0 * (SHO_WINDOW_HZ.1 / tonic).dln() / std::f64::consts::LN_2,
    );
    // Every degree in the window.
    let lowest = (-6 * steps..=6 * steps)
        .find(|&degree| cents(degree) >= window.0)
        .unwrap_or(0);
    let in_window: Vec<i32> = (lowest..=lowest + 4 * steps)
        .filter(|&degree| cents(degree) <= window.1)
        .collect();
    // The classes of a chord on `root`: the steps nearest the shape's cents.
    let classes = |root: i32| -> Vec<i32> {
        let mut found: Vec<i32> = SHO_SHAPE_CENTS
            .iter()
            .map(|target| {
                (root..root + steps)
                    .min_by(|&a, &b| {
                        let distance = |degree: i32| (cents(degree) - cents(root) - target).abs();
                        distance(a).total_cmp(&distance(b))
                    })
                    .unwrap_or(root)
                    .rem_euclid(steps)
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    };
    let chord_of = |index: i64| -> Vec<i32> {
        let root = base.center - index as i32;
        let classes = classes(root);
        in_window
            .iter()
            .copied()
            .filter(|degree| classes.contains(&degree.rem_euclid(steps)))
            .collect()
    };
    let sets: Vec<Vec<i32>> = (0..chords as i64).map(chord_of).collect();
    let count = sets.len();
    let strength = f64::from(base.intensity_milli) * SHO_STRENGTH;
    let bell = |degree: i32| {
        let place = ((cents(degree) - window.0) / (window.1 - window.0)).clamp(0.0, 1.0);
        0.35 + 0.65 * (std::f64::consts::PI * place).dsin()
    };
    let mut notes = Vec::new();
    for index in 0..count {
        let before = &sets[(index + count - 1) % count];
        let entering: Vec<i32> = sets[index]
            .iter()
            .rev()
            .copied()
            .filter(|degree| !before.contains(degree) || count == 1)
            .collect();
        for (order, &degree) in entering.iter().enumerate() {
            // Held until the first chord without it (around the loop).
            let mut stop = index + 1;
            while stop < index + count && sets[stop % count].contains(&degree) {
                stop += 1;
            }
            let leaving_order = {
                let next = &sets[stop % count];
                let before_stop = &sets[(stop + count - 1) % count];
                before_stop
                    .iter()
                    .rev()
                    .filter(|other| !next.contains(other))
                    .position(|&other| other == degree)
                    .unwrap_or(0)
            };
            let at = index as f64 * span + order as f64 * SHO_STAGGER_S * 48_000.0;
            let end = stop as f64 * span + leaving_order as f64 * SHO_STAGGER_S * 48_000.0;
            notes.push(Note {
                at,
                dur: (end - at).min(period),
                degree,
                detune_cents_x100: 0,
                velocity_milli: strength * bell(degree),
                mark: None,
            });
        }
    }
    let chords_a_loop = context.bars / period_bars.max(1) * chords;
    Pattern {
        rule: "tech.shepard".into(),
        role: LayerRole::Shepard,
        voice_id: SHO_VOICE.into(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes,
        motion: Some(Motion {
            target: MotionTarget::Gain,
            shape: MotionShape::Smooth,
            depth_milli: SHO_BREATH_MILLI,
            depth_cents_x100: 0,
            cycles_per_loop: u32::try_from((chords_a_loop / 2).max(1)).unwrap_or(1),
            phase_milli: 0,
        }),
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
