//! The surfaces (PLAN §4.4, §6.5 S2b `texture.*`): one texture layer for an
//! instruction whose surface has a texture, shaped by the surface's
//! direction (`surface.*`), spacing gradient (`spacing.*`) and tone steps.
//!
//! Where a rule may choose, it takes the side that tires the ear less (the
//! author's S5 listening): pulses tick at half the density's grid, every
//! texture sits at or below the instruction's centre, the dark surface is a
//! low open chord rather than a cluster of seconds, and the strengths stay
//! low (0.3 to 0.6 of the instruction's intensity).

use inku_onpu::{Layer, LayerRole, Motion, MotionShape, MotionTarget};

use super::motif::grain_layer;
use super::{MotifBase, Note, Pattern, RuleContext, held_pattern};
use crate::digest::pick;
use crate::material::{MaterialInstruction, MaterialSurface};

/// The reverb send a wet pad adds (1/1000), once a work.
pub const WET_SEND_MILLI: u16 = 200;

/// What a surface makes.
#[derive(Clone, Debug)]
pub enum Texture {
    Pattern(Pattern),
    Layer(Layer),
}

/// The texture of an instruction's surface, or `None` for no surface or the
/// texture `none`. `rule` is the mapping's rule id for the texture.
#[must_use]
pub fn texture(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    rule: &str,
) -> Option<Texture> {
    let surface = instruction.surface.as_ref()?;
    let strength = f64::from(base.intensity_milli);
    let mut pattern = match rule {
        "texture.pad" => texture_pad(context, base, strength, rule),
        "texture.pad_wet" => texture_pad(context, base, strength, rule),
        "texture.swell" => texture_swell(context, base, strength),
        "texture.dark_cluster" => texture_dark_cluster(context, base, strength),
        "texture.tremolo_steps" => texture_tremolo_steps(context, base, strength),
        "texture.points" => texture_points(context, instruction, base, strength),
        "texture.pulse" => texture_pulse(context, base, strength),
        "texture.cross_pulse" => texture_cross_pulse(context, base, strength),
        "texture.grain" => {
            return Some(Texture::Layer(grain_layer(
                context,
                instruction,
                &base.voice_id,
                rule,
                (surface.density_milli / 2).clamp(100, 4000),
                [base.center, base.center + context.degrees],
            )));
        }
        _ => return None,
    };
    surface_direction(context, surface, &mut pattern);
    spacing_gradient(context, surface, &mut pattern);
    tone_steps(surface, &mut pattern);
    Some(Texture::Pattern(pattern))
}

/// `texture.pad` (solid) and `texture.pad_wet` (bleed): a pad held through
/// each quarter of the loop at the centre (the wet pad also sends more to
/// the reverb, [`WET_SEND_MILLI`]).
#[must_use]
pub fn texture_pad(context: &RuleContext, base: &MotifBase, strength: f64, rule: &str) -> Pattern {
    held_pattern(context, base.center, 4, strength * 3.0 / 4.0, rule)
}

/// `texture.swell` (sweep, wash): the pad, its loudness rising and falling
/// eight times round the loop.
#[must_use]
pub fn texture_swell(context: &RuleContext, base: &MotifBase, strength: f64) -> Pattern {
    let mut pattern = held_pattern(
        context,
        base.center,
        4,
        strength * 3.0 / 4.0,
        "texture.swell",
    );
    pattern.motion = Some(Motion {
        target: MotionTarget::Gain,
        shape: MotionShape::Sine,
        depth_milli: 600,
        depth_cents_x100: 0,
        cycles_per_loop: 8,
        phase_milli: 0,
    });
    pattern
}

/// `texture.dark_cluster` (aquatint): a low open chord (the 1st, 3rd and 5th
/// steps two octaves below the centre), held through each half of the loop.
#[must_use]
pub fn texture_dark_cluster(context: &RuleContext, base: &MotifBase, strength: f64) -> Pattern {
    let mut pattern = held_pattern(
        context,
        base.center - 2 * context.degrees,
        2,
        strength * 0.5,
        "texture.dark_cluster",
    );
    let root = pattern.notes[0].clone();
    for step in [2, 4] {
        pattern.notes.push(Note {
            degree: root.degree + step,
            ..root.clone()
        });
    }
    pattern
}

fn grid_pattern(
    context: &RuleContext,
    base: &MotifBase,
    rule: &str,
    role: LayerRole,
    period_bars: u64,
    notes: Vec<Note>,
) -> Pattern {
    Pattern {
        rule: rule.into(),
        role,
        voice_id: base.voice_id.clone(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes,
        motion: None,
    }
}

/// The ticks in a beat of a pulse texture: half the density's grid
/// (quarters, eighths or sixteenths for 8ths, 16ths or 32nds).
fn ticks_per_beat(base: &MotifBase) -> u64 {
    u64::from(base.subdivision / 8).max(1)
}

/// `texture.tremolo_steps` (brushmarks): eighth notes through a period of
/// four bars, the chord on them growing step by step (1st; 1st and 3rd;
/// 1st, 3rd and 5th) and back, softly.
#[must_use]
pub fn texture_tremolo_steps(context: &RuleContext, base: &MotifBase, strength: f64) -> Pattern {
    let period_bars = context.grid_period_bars(4);
    let ticks = period_bars * context.beats_per_bar * 2;
    let tick = context.beat_samples as f64 / 2.0;
    let mut notes = Vec::new();
    for index in 0..ticks {
        let quarter = (index * 4 / ticks) as usize;
        let size = [1, 2, 3, 2][quarter];
        for step in [0, 2, 4].into_iter().take(size) {
            notes.push(Note {
                at: index as f64 * tick,
                dur: tick,
                degree: base.center - context.degrees + step,
                detune_cents_x100: 0,
                velocity_milli: strength * (0.3 + 0.05 * size as f64),
                mark: None,
            });
        }
    }
    grid_pattern(
        context,
        base,
        "texture.tremolo_steps",
        LayerRole::Texture,
        period_bars,
        notes,
    )
}

/// `texture.points` (stipple): six soft short notes a period of two bars,
/// on sixteenths drawn from the seed, on the 1st, 3rd or 5th step.
#[must_use]
pub fn texture_points(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    strength: f64,
) -> Pattern {
    let period_bars = context.grid_period_bars(2);
    let steps = (period_bars * context.beats_per_bar * 4) as usize;
    let step = context.beat_samples as f64 / 4.0;
    let salt = format!("onpu:stipple:{}", instruction.index);
    let mut taken: Vec<usize> = Vec::new();
    for index in 0..6 {
        let mut at = pick(index, context.seed, &salt, steps);
        while taken.contains(&at) {
            at = (at + 1) % steps;
        }
        taken.push(at);
    }
    taken.sort_unstable();
    let notes = taken
        .iter()
        .enumerate()
        .map(|(index, &at)| Note {
            at: at as f64 * step,
            dur: step,
            degree: base.center + [0, 2, 4][pick(index as i64, context.seed, &salt, 3)],
            detune_cents_x100: 0,
            velocity_milli: strength * 0.35,
            mark: None,
        })
        .collect();
    grid_pattern(
        context,
        base,
        "texture.points",
        LayerRole::Texture,
        period_bars,
        notes,
    )
}

/// `texture.pulse` (hatch): even ticks ([`ticks_per_beat`]) an octave below
/// the centre, through a period of two bars.
#[must_use]
pub fn texture_pulse(context: &RuleContext, base: &MotifBase, strength: f64) -> Pattern {
    let period_bars = context.grid_period_bars(2);
    let per_beat = ticks_per_beat(base);
    let ticks = period_bars * context.beats_per_bar * per_beat;
    let tick = context.beat_samples as f64 / per_beat as f64;
    let notes = (0..ticks)
        .map(|index| Note {
            at: index as f64 * tick,
            dur: tick,
            degree: base.center - context.degrees,
            detune_cents_x100: 0,
            velocity_milli: strength * if index % per_beat == 0 { 0.4 } else { 0.3 },
            mark: None,
        })
        .collect();
    grid_pattern(
        context,
        base,
        "texture.pulse",
        LayerRole::Pulse,
        period_bars,
        notes,
    )
}

/// `texture.cross_pulse` (crosshatch): two even pulses crossing three
/// against two in each bar, on the 1st and the 5th step below the centre.
#[must_use]
pub fn texture_cross_pulse(context: &RuleContext, base: &MotifBase, strength: f64) -> Pattern {
    let bar = context.bar_samples() as f64;
    let mut notes = Vec::new();
    for (count, step) in [(3, 0), (2, 4)] {
        for index in 0..count {
            notes.push(Note {
                at: f64::from(index) * bar / f64::from(count),
                dur: bar / f64::from(count),
                degree: base.center - context.degrees + step,
                detune_cents_x100: 0,
                velocity_milli: strength * 0.35,
                mark: None,
            });
        }
    }
    notes.sort_by(|a, b| a.at.total_cmp(&b.at));
    grid_pattern(
        context,
        base,
        "texture.cross_pulse",
        LayerRole::Pulse,
        1,
        notes,
    )
}

/// `surface.arpeggio` (vertical), `surface.gliss_up` (diagonal rising) and
/// `surface.gliss_down` (diagonal falling), for the held textures: an
/// arpeggio adds the 3rd and 5th a beat and two beats into each held note;
/// a glide splits it into four notes a step apart. Horizontal and none keep
/// the surface still.
pub fn surface_direction(context: &RuleContext, surface: &MaterialSurface, pattern: &mut Pattern) {
    if pattern
        .notes
        .iter()
        .any(|note| note.dur < (4 * context.beat_samples) as f64)
    {
        return;
    }
    let beat = context.beat_samples as f64;
    let mut notes = Vec::new();
    for note in &pattern.notes {
        match surface.direction.as_str() {
            "vertical" => {
                notes.push(note.clone());
                for (later, step) in [(1.0, 2), (2.0, 4)] {
                    notes.push(Note {
                        at: note.at + later * beat,
                        dur: note.dur - later * beat,
                        degree: note.degree + step,
                        ..note.clone()
                    });
                }
            }
            "diagonal_rising" | "diagonal_falling" => {
                let sign = if surface.direction == "diagonal_rising" {
                    1
                } else {
                    -1
                };
                for part in 0..4 {
                    notes.push(Note {
                        at: note.at + f64::from(part) * note.dur / 4.0,
                        dur: note.dur / 4.0,
                        degree: note.degree + sign * part,
                        ..note.clone()
                    });
                }
            }
            _ => notes.push(note.clone()),
        }
    }
    pattern.notes = notes;
}

/// `spacing.densify` (coarse to dense) and `spacing.thin` (dense to coarse):
/// the onsets of a period move by `t' = t^1.5` or `t' = t^(2/3)`.
pub fn spacing_gradient(context: &RuleContext, surface: &MaterialSurface, pattern: &mut Pattern) {
    let period = pattern.period(context);
    let map: fn(f64) -> f64 = match surface.spacing_gradient.as_str() {
        "coarse_to_dense" => |t| t * t.sqrt(),
        "dense_to_coarse" => |t| {
            use inku_score::math::DetFloat;
            (t * t).dcbrt()
        },
        _ => return,
    };
    let starts: Vec<f64> = pattern
        .notes
        .iter()
        .map(|note| map(note.at / period) * period)
        .collect();
    for (index, note) in pattern.notes.iter_mut().enumerate() {
        let next = starts
            .iter()
            .copied()
            .filter(|&at| at > starts[index])
            .reduce(f64::min)
            .unwrap_or(period);
        note.at = starts[index];
        note.dur = note.dur.min(next - note.at).max(1.0);
    }
}

/// The tone steps: the notes of a period step down through `tone_steps`
/// strengths (from full to half), one after another.
pub fn tone_steps(surface: &MaterialSurface, pattern: &mut Pattern) {
    let steps = usize::from(surface.tone_steps.min(8));
    if steps < 2 {
        return;
    }
    for (index, note) in pattern.notes.iter_mut().enumerate() {
        let level = (index % steps) as f64 / (steps - 1) as f64;
        note.velocity_milli *= 1.0 - 0.5 * level;
    }
}
