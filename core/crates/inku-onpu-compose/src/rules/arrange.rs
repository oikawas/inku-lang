//! The arrangement of an instruction applied to its figure's notes (PLAN
//! §4.4, §6.5 S2b): `layout.*`, `path.*`, `rhythm.*`, `fade.*`,
//! `articulation.*` and `motion.*`. Every rule works on one period of the
//! pattern, so the layer stays periodic.

use inku_onpu::{Motion, MotionTarget};
use inku_score::math::DetFloat;

use super::{Note, Pattern, RuleContext, mark_values, motion_shape, wrap};
use crate::digest::hash01;
use crate::material::MaterialInstruction;
use crate::tables::MappingAsset;

/// Every arrangement rule the instruction asks for, in order; returns the
/// ids of the rules that changed the pattern.
pub fn arrange(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    mapping: &MappingAsset,
    pattern: &mut Pattern,
) -> Vec<String> {
    let mut applied = Vec::new();
    let mut note = |id: &str, changed: bool| {
        if changed {
            applied.push(id.to_owned());
        }
    };
    match instruction.layout.as_deref() {
        Some("vertical") => note("layout.chord", layout_chord(pattern)),
        Some("radial") => note("layout.angle", layout_angle(context, instruction, pattern)),
        Some("grid") => note(
            "layout.step_grid",
            layout_step_grid(context, instruction, pattern),
        ),
        _ => {}
    }
    match instruction.path.as_deref() {
        Some("diagonal") => note("path.rise", path_slope(context, pattern, 1)),
        Some("top_to_bottom") => note("path.fall", path_slope(context, pattern, -1)),
        Some("wave") => note("path.wave", path_wave(context, pattern)),
        Some("right_half") => note("path.second_half", path_second_half(context, pattern)),
        _ => {}
    }
    match instruction.rhythm_spacing.as_deref() {
        Some("syncopated") => note("rhythm.syncopated", rhythm_syncopated(context, pattern)),
        Some("accelerando") => note("rhythm.accelerando", rhythm_accelerando(context, pattern)),
        Some("loose") => note("rhythm.loose", rhythm_loose(context, instruction, pattern)),
        _ => {}
    }
    match instruction.fade.as_deref() {
        Some("outward") => note(
            "fade.outward",
            fade(context, instruction, pattern, Fade::Outward),
        ),
        Some("directional") => note(
            "fade.directional",
            fade(context, instruction, pattern, Fade::Directional),
        ),
        _ => {}
    }
    let style = instruction.style.as_str();
    note(
        &format!("articulation.{style}"),
        articulation(mapping, style, pattern),
    );
    if let Some(motion) = variation_motion(instruction, mapping) {
        let id = format!(
            "motion.{}",
            if motion.target == MotionTarget::Gain {
                "gain"
            } else {
                "pitch"
            }
        );
        pattern.motion = Some(motion);
        note(&id, true);
    }
    applied
}

/// Moves each mark's notes together so the mark's first note lands at `at`.
fn move_marks(pattern: &mut Pattern, period: f64, place: impl Fn(usize) -> Option<f64>) -> bool {
    let mut firsts: Vec<(usize, f64)> = Vec::new();
    for note in &pattern.notes {
        if let Some(mark) = note.mark
            && !firsts.iter().any(|(known, _)| *known == mark)
        {
            firsts.push((mark, note.at));
        }
    }
    let mut changed = false;
    for note in &mut pattern.notes {
        let Some(mark) = note.mark else { continue };
        let Some(&(_, first)) = firsts.iter().find(|(known, _)| *known == mark) else {
            continue;
        };
        if let Some(target) = place(mark) {
            let at = wrap(note.at - first + target, period);
            changed |= at != note.at;
            note.at = at;
        }
    }
    changed
}

/// `layout.chord` (vertical): the notes of a period sound together at its
/// first onset (one note for each pitch).
pub fn layout_chord(pattern: &mut Pattern) -> bool {
    let Some(first) = pattern.notes.iter().map(|note| note.at).reduce(f64::min) else {
        return false;
    };
    let before = pattern.notes.clone();
    let mut chord: Vec<Note> = Vec::new();
    for mut note in pattern.notes.drain(..) {
        note.at = first;
        if !chord.iter().any(|other| {
            other.degree == note.degree && other.detune_cents_x100 == note.detune_cents_x100
        }) {
            chord.push(note);
        }
    }
    pattern.notes = chord;
    pattern.notes != before
}

/// `layout.angle` (radial): each mark sounds at its angle round the
/// canvas's centre, as a share of the period (from the right, clockwise).
pub fn layout_angle(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    pattern: &mut Pattern,
) -> bool {
    let period = pattern.period(context);
    move_marks(pattern, period, |mark| {
        let (x, y, _) = mark_values(instruction.marks.get(mark)?);
        let turn = (y - 0.5).datan2(x - 0.5) / std::f64::consts::TAU;
        Some(wrap(turn, 1.0) * period)
    })
}

/// `layout.step_grid` (grid): onsets snap to the `cols` steps of the period
/// (a step sequencer); a mark's notes move to its column.
pub fn layout_step_grid(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    pattern: &mut Pattern,
) -> bool {
    let period = pattern.period(context);
    let cols = f64::from(instruction.cols.unwrap_or(4).max(1));
    let step = period / cols;
    let mut changed = move_marks(pattern, period, |mark| {
        let (x, _, _) = mark_values(instruction.marks.get(mark)?);
        Some((x * cols).floor().min(cols - 1.0) * step)
    });
    for note in &mut pattern.notes {
        let at = wrap((note.at / step).round() * step, period);
        changed |= at != note.at;
        note.at = at;
    }
    changed
}

/// The span of a path's movement, degrees (half an octave, at least 2).
fn path_span(context: &RuleContext) -> f64 {
    f64::from((context.degrees / 2).max(2))
}

fn shift_degrees(context: &RuleContext, pattern: &mut Pattern, by: impl Fn(f64) -> i32) -> bool {
    let period = pattern.period(context);
    let mut changed = false;
    for note in &mut pattern.notes {
        let step = by(note.at / period);
        changed |= step != 0;
        note.degree += step;
    }
    changed
}

/// `path.rise` (diagonal, `direction` 1) and `path.fall` (top to bottom,
/// −1): the notes climb (fall) half an octave through the period.
pub fn path_slope(context: &RuleContext, pattern: &mut Pattern, direction: i32) -> bool {
    let span = path_span(context);
    shift_degrees(context, pattern, |t| direction * (span * t).round() as i32)
}

/// `path.wave`: the notes rise and fall a quarter octave once a period.
pub fn path_wave(context: &RuleContext, pattern: &mut Pattern) -> bool {
    let span = path_span(context);
    shift_degrees(context, pattern, |t| {
        (span / 2.0 * (std::f64::consts::TAU * t).dsin()).round() as i32
    })
}

/// `path.second_half` (right half): only the notes of the period's second
/// half sound (all of them when none is there).
pub fn path_second_half(context: &RuleContext, pattern: &mut Pattern) -> bool {
    let period = pattern.period(context);
    let before = pattern.notes.len();
    let kept: Vec<Note> = pattern
        .notes
        .iter()
        .filter(|note| note.at >= period / 2.0)
        .cloned()
        .collect();
    if kept.is_empty() {
        return false;
    }
    pattern.notes = kept;
    pattern.notes.len() != before
}

fn move_onsets(
    context: &RuleContext,
    pattern: &mut Pattern,
    to: impl Fn(usize, f64) -> f64,
) -> bool {
    let period = pattern.period(context);
    let mut changed = false;
    for (index, note) in pattern.notes.iter_mut().enumerate() {
        let at = wrap(to(index, note.at), period);
        changed |= at != note.at;
        note.at = at;
        note.dur = note.dur.min(period);
    }
    changed
}

/// `rhythm.syncopated`: on the beat grid, the notes that fall on a beat come
/// half a beat late; off it, every second note does.
pub fn rhythm_syncopated(context: &RuleContext, pattern: &mut Pattern) -> bool {
    let beat = context.beat_samples as f64;
    let grid = pattern.grid;
    move_onsets(context, pattern, |index, at| {
        let on_beat = (at - (at / beat).round() * beat).abs() < 0.5;
        if (grid && on_beat) || (!grid && index % 2 == 1) {
            at + beat / 2.0
        } else {
            at
        }
    })
}

/// `rhythm.accelerando`: the gaps close through the period, `t' = t^1.5`.
pub fn rhythm_accelerando(context: &RuleContext, pattern: &mut Pattern) -> bool {
    let period = pattern.period(context);
    move_onsets(context, pattern, |_, at| {
        let t = at / period;
        period * t * t.sqrt()
    })
}

/// `rhythm.loose`: each note of the period moves by up to ±1/32 beat, drawn
/// from the seed and the note's place in the period (so every period moves
/// alike).
pub fn rhythm_loose(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    pattern: &mut Pattern,
) -> bool {
    let beat = context.beat_samples as f64;
    let salt = format!("onpu:loose:{}", instruction.index);
    move_onsets(context, pattern, |index, at| {
        at + (hash01(index as i64, context.seed, &salt) * 2.0 - 1.0) * beat / 32.0
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fade {
    Outward,
    Directional,
}

/// `fade.outward`: softer away from the canvas's centre (a mark's distance,
/// else the note's distance from the period's middle), down to half.
/// `fade.directional`: softer to the right (a mark's x, else the note's
/// place in the period), down to half.
fn fade(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    pattern: &mut Pattern,
    kind: Fade,
) -> bool {
    let period = pattern.period(context);
    let mut changed = false;
    for note in &mut pattern.notes {
        let t = note.at / period;
        let mark = note
            .mark
            .and_then(|mark| instruction.marks.get(mark))
            .map(mark_values);
        let distance = match (kind, mark) {
            (Fade::Outward, Some((x, y, _))) => {
                ((x - 0.5).dhypot(y - 0.5) / std::f64::consts::FRAC_1_SQRT_2).min(1.0)
            }
            (Fade::Outward, None) => (t - 0.5).abs() * 2.0,
            (Fade::Directional, Some((x, _, _))) => x,
            (Fade::Directional, None) => t,
        };
        let velocity = note.velocity_milli * (1.0 - 0.5 * distance);
        changed |= velocity != note.velocity_milli;
        note.velocity_milli = velocity;
    }
    changed
}

/// `articulation.<style>`: each note's length times the style's share
/// (solid 100%, dashed 70%, dotted 25%, dash-dot 70% and 25% in turn).
pub fn articulation(mapping: &MappingAsset, style: &str, pattern: &mut Pattern) -> bool {
    let Some(gates) = mapping.style_gate_milli.get(style) else {
        return false;
    };
    if gates.is_empty() {
        return false;
    }
    let mut changed = false;
    for (index, note) in pattern.notes.iter_mut().enumerate() {
        let gate = f64::from(gates[index % gates.len()]);
        if gate != 1000.0 {
            note.dur = (note.dur * gate / 1000.0).round();
            changed = true;
        }
    }
    changed
}

/// `motion.pitch` and `motion.gain` (the variation): the amplitude is the
/// depth (5, 15, 40 cents; a gain swing of ten times as many thousandths),
/// the frequency the cycles in the loop, the quality the shape. A variation
/// of the radius (and not of `y`) moves the gain; any other moves the pitch.
#[must_use]
pub fn variation_motion(
    instruction: &MaterialInstruction,
    mapping: &MappingAsset,
) -> Option<Motion> {
    let variation = instruction.variation.as_ref()?;
    let depth = *mapping.variation.depth_cents.get(&variation.amplitude)?;
    let cycles = *mapping
        .variation
        .cycles_per_loop
        .get(&variation.frequency)?;
    let shape = mapping
        .variation
        .quality_shape
        .get(&variation.quality)?
        .as_deref()?;
    let shape = motion_shape(shape)?;
    let has = |dimension: &str| variation.dimensions.iter().any(|known| known == dimension);
    let gain = has("radius") && !has("position_y");
    Some(Motion {
        target: if gain {
            MotionTarget::Gain
        } else {
            MotionTarget::Pitch
        },
        shape,
        depth_milli: if gain {
            (depth * 10).min(1000) as u16
        } else {
            1000
        },
        depth_cents_x100: if gain {
            0
        } else {
            (depth * 100).min(u32::from(u16::MAX)) as u16
        },
        cycles_per_loop: cycles.max(1),
        phase_milli: 0,
    })
}
