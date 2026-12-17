//! The figures of the shapes (PLAN §6.5, S2b): `motif.ostinato.closed`
//! (circle), `motif.ostinato.pair` (ellipse), `motif.group.n` (triangle,
//! square, polygon), `motif.sustain` and `motif.gliss` (line),
//! `motif.arch` and `motif.half_arch` (arc), `motif.walk` (free line),
//! `motif.points` (point) and `motif.cloud` (cloudform).

use inku_onpu::{Event, Layer, LayerRole, OnpuDiagnostic, Procedural, SplitMix64};
use inku_score::math::DetFloat;

use super::{
    MINIMUM_NOTE_SAMPLES, MotifBase, Note, Pattern, RuleContext, mark_values, mark_velocity,
    mean_mark, motif_points, origin,
};
use crate::digest::{hash01, pick};
use crate::harmony::nearest_tone;
use crate::material::{MaterialInstruction, MaterialMark};

const CLOSED_STEPS: [i32; 4] = [0, 2, 4, 2];
const CLOSED_CELLS: [&[i32]; 5] = [
    &CLOSED_STEPS,
    &[0, 4, 2, 3],
    &[0, 2, 2, 4],
    &[0, 3, 2, 4],
    &[0, 2, 4, 5, 4, 2],
];
/// A glide step is at least this long (0.4 s), and there are at most 32.
pub const GLIDE_STEP_SAMPLES: f64 = 19_200.0;
pub const GLIDE_STEPS_MAX: f64 = 32.0;
/// Notes of a free line's walk in one mark's share of the period.
pub const WALK_NOTES: usize = 16;

/// The figures of one drawn instruction, by its primitive. `cloudform` is
/// not a pattern; see [`motif_cloud`].
pub fn motif_patterns(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    diagnostics: &mut Vec<OnpuDiagnostic>,
) -> Vec<Pattern> {
    match instruction.primitive.as_str() {
        "circle" => vec![motif_ostinato_closed(context, instruction, base)],
        "ellipse" => motif_ostinato_pair(context, instruction, base, diagnostics),
        "triangle" => vec![motif_group(context, instruction, base, 3)],
        "square" => vec![motif_group(context, instruction, base, 4)],
        "polygon" => vec![motif_group(
            context,
            instruction,
            base,
            instruction.sides.unwrap_or(5).clamp(3, 12),
        )],
        "line" => vec![motif_line(context, instruction, base)],
        "arc" if instruction.arc_form.as_deref() == Some("crescent") => {
            vec![motif_half_arch(context, instruction, base)]
        }
        "arc" => vec![motif_arch(context, instruction, base)],
        "free_line" => vec![motif_walk(context, instruction, base)],
        _ => vec![motif_points(context, instruction, base)],
    }
}

/// Grid steps in a beat for the instruction's density (`density.*`:
/// 8ths, 16ths or 32nds of a bar of four).
fn steps_per_beat(base: &MotifBase) -> u64 {
    u64::from(base.subdivision / 4).max(1)
}

fn closed_pattern(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    period_bars: u64,
    shift: i32,
    rule: &str,
) -> Pattern {
    let per_beat = steps_per_beat(base);
    let steps = period_bars * context.beats_per_bar * per_beat;
    let step = context.beat_samples as f64 / per_beat as f64;
    let count = instruction.marks.len().clamp(3, 8) as u64;
    let (_, y, s) = mean_mark(instruction);
    let low = base.center + context.y_degrees(y) + shift;
    let pair = rule == "motif.ostinato.pair";
    let cell_index = if pair {
        0
    } else {
        pick(
            i64::from(instruction.index),
            context.seed,
            "onpu:closed.cell",
            CLOSED_CELLS.len(),
        )
    };
    let cell = CLOSED_CELLS[cell_index];
    let velocity = mark_velocity(s, base.intensity_milli);
    let onsets: Vec<u64> = (0..count)
        .map(|j| (j * steps + count / 2) / count)
        .collect();
    let period = (period_bars * context.bar_samples()) as f64;
    let notes = onsets
        .iter()
        .enumerate()
        .map(|(j, &onset)| {
            let at = onset as f64 * step;
            let next = onsets.get(j + 1).map_or(period, |&next| next as f64 * step);
            let step_index = j % cell.len();
            let degree = if pair && j + 1 == onsets.len() {
                low
            } else if cell_index == 2 && step_index == 2 {
                context
                    .nearest_of_class(low + cell[step_index], i32::from(context.color_degrees[0]))
            } else {
                low + cell[step_index]
            };
            Note {
                at,
                dur: next - at,
                degree,
                detune_cents_x100: 0,
                velocity_milli: velocity * if j == 0 { 1.0 } else { 0.85 },
                mark: None,
            }
        })
        .collect();
    Pattern {
        rule: rule.into(),
        role: LayerRole::Ostinato,
        voice_id: base.voice_id.clone(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes,
        motion: None,
    }
}

/// `motif.ostinato.closed` (circle): on the beat grid with a period of two
/// bars, `m` notes (the marks, 3 to 8) evenly on the density's grid,
/// with one of five degree cells chosen by the instruction and seed.
#[must_use]
pub fn motif_ostinato_closed(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Pattern {
    let bars = context.grid_period_bars(2);
    closed_pattern(context, instruction, base, bars, 0, "motif.ostinato.closed")
}

/// Articulate struck circle figures after harmonizing. Simultaneous
/// notes share the gap to the next onset, including across the seam.
pub fn gate_closed(layer: &mut Layer, length: u64) {
    gate_closed_with_ratio(layer, length, 82, false);
}

pub fn gate_closed_with_ratio(
    layer: &mut Layer,
    length: u64,
    ratio_pct: u64,
    allow_octave_copy: bool,
) {
    let rule_ok = layer.origin.rule == "motif.ostinato.closed"
        || (allow_octave_copy && layer.origin.rule == "form.min_layers.octave");
    if !rule_ok
        || !(layer.voice_id.starts_with("pluck.") || layer.voice_id.starts_with("keys."))
        || layer.events.is_empty()
    {
        return;
    }
    let wrapped = layer.events[0].at + length;
    let mut onsets = layer.events.chunk_by_mut(|a, b| a.at == b.at).peekable();
    while let Some(events) = onsets.next() {
        let next = onsets.peek().map_or(wrapped, |next| next[0].at);
        let gate = ((next - events[0].at) * ratio_pct / 100).max(MINIMUM_NOTE_SAMPLES);
        for event in events {
            event.dur = event.dur.min(gate);
        }
    }
}

/// The ellipse's width : height (or height : width), at least 1; 1.5 when
/// the marks hold no axes.
fn ellipse_ratio(marks: &[MaterialMark]) -> f64 {
    marks
        .iter()
        .find_map(|mark| mark.axes_q)
        .map_or(1.5, |[a, b]| {
            let (long, short) = (a.max(b), a.min(b).max(1));
            f64::from(long) / f64::from(short)
        })
}

/// `motif.ostinato.pair` (ellipse): two closed figures whose periods (in
/// bars) stand as 2:3 or 3:4, whichever is nearer the ellipse's axes; the
/// second an octave below. A ratio the loop's bars cannot hold falls back
/// to the other, then 1:2, then 1:1, with a diagnostic.
pub fn motif_ostinato_pair(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    diagnostics: &mut Vec<OnpuDiagnostic>,
) -> Vec<Pattern> {
    let ratio = ellipse_ratio(&instruction.marks);
    let mut candidates = if (ratio - 1.5).abs() <= (ratio - 4.0 / 3.0).abs() {
        vec![(2, 3), (3, 4)]
    } else {
        vec![(3, 4), (2, 3)]
    };
    let wanted = candidates[0];
    candidates.extend([(1, 2), (1, 1)]);
    let (first, second) = candidates
        .into_iter()
        .find(|&(a, b)| context.bars.is_multiple_of(a) && context.bars.is_multiple_of(b))
        .unwrap_or((1, 1));
    if (first, second) != wanted {
        diagnostics.push(OnpuDiagnostic {
            code: "ostinato_pair_ratio".into(),
            layer: None,
            detail: format!("{}:{first}:{second}", instruction.index),
        });
    }
    vec![
        closed_pattern(context, instruction, base, first, 0, "motif.ostinato.pair"),
        closed_pattern(
            context,
            instruction,
            base,
            second,
            -context.degrees,
            "motif.ostinato.pair",
        ),
    ]
}

/// Whether pulse `index` of `pulses` is an onset of the Euclidean rhythm
/// E(`onsets`, `pulses`): the onsets spread as evenly as they can, the
/// first on pulse 0.
#[must_use]
pub fn euclid(onsets: u64, pulses: u64, index: u64) -> bool {
    pulses > 0 && (index * onsets) % pulses < onsets
}

/// `motif.group.n` (triangle 3, square 4, polygon its sides): the Euclidean
/// rhythm E(m, 2n) of `m` onsets (the marks, 1 to 2n − 1) over a period of
/// two bars; each pulse's vertex (pulse mod n) is a degree, the n vertices
/// spread evenly round the octave.
#[must_use]
pub fn motif_group(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    sides: u32,
) -> Pattern {
    let period_bars = context.grid_period_bars(2);
    let period = (period_bars * context.bar_samples()) as f64;
    let pulses = u64::from(sides) * 2;
    let onsets = (instruction.marks.len() as u64).clamp(1, pulses - 1);
    let pulse = period / pulses as f64;
    let (_, y, s) = mean_mark(instruction);
    let low = base.center + context.y_degrees(y);
    let velocity = mark_velocity(s, base.intensity_milli);
    let hits: Vec<u64> = (0..pulses)
        .filter(|&index| euclid(onsets, pulses, index))
        .collect();
    let notes = hits
        .iter()
        .enumerate()
        .map(|(j, &hit)| {
            let next = hits.get(j + 1).copied().unwrap_or(pulses);
            let vertex = (hit % u64::from(sides)) as f64;
            Note {
                at: hit as f64 * pulse,
                dur: (next - hit) as f64 * pulse,
                degree: low
                    + (vertex * f64::from(context.degrees) / f64::from(sides)).round() as i32,
                detune_cents_x100: 0,
                velocity_milli: velocity * if j == 0 { 1.0 } else { 0.85 },
                mark: None,
            }
        })
        .collect();
    Pattern {
        rule: "motif.group.n".into(),
        role: LayerRole::Pulse,
        voice_id: base.voice_id.clone(),
        cycles: context.grid_cycles(period_bars),
        grid: true,
        notes,
        motion: None,
    }
}

/// The start and end `y` of a mark: its drawn ends, else its centre.
fn mark_ends_y(mark: &MaterialMark) -> (f64, f64) {
    mark.ends_q.map_or_else(
        || {
            let y = f64::from(mark.y_q) / 1024.0;
            (y, y)
        },
        |[_, y0, _, y1]| (f64::from(y0) / 1024.0, f64::from(y1) / 1024.0),
    )
}

fn free_pattern(base: &MotifBase, rule: &str, notes: Vec<Note>) -> Pattern {
    Pattern {
        rule: rule.into(),
        role: LayerRole::Melody,
        voice_id: base.voice_id.clone(),
        cycles: base.free_cycles,
        grid: false,
        notes,
        motion: None,
    }
}

/// The share of the period each mark of an instruction plays in.
fn mark_slot(context: &RuleContext, base: &MotifBase, marks: usize) -> f64 {
    context.length as f64 / f64::from(base.free_cycles) / marks.max(1) as f64
}

/// `motif.sustain` and `motif.gliss` (line): each mark holds one note for
/// 80% of its share of the period at the degree of its start. A mark whose
/// end lies on another degree glides there instead: the note in steps of at
/// least 0.4 s (at most 32), each step's detune moving from the start's
/// pitch to the end's. The layer is `motif.gliss` when any mark glides.
#[must_use]
pub fn motif_line(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Pattern {
    let slot = mark_slot(context, base, instruction.marks.len());
    let held = 0.8 * slot;
    let mut glides = false;
    let mut notes = Vec::new();
    for (index, mark) in instruction.marks.iter().enumerate() {
        let (_, _, s) = mark_values(mark);
        let (y0, y1) = mark_ends_y(mark);
        let from = base.center + context.y_degrees(y0);
        let to = base.center + context.y_degrees(y1);
        let velocity = mark_velocity(s, base.intensity_milli);
        let start = index as f64 * slot;
        if from == to {
            notes.push(Note {
                at: start,
                dur: held,
                degree: from,
                detune_cents_x100: 0,
                velocity_milli: velocity,
                mark: Some(index),
            });
            continue;
        }
        glides = true;
        let steps = (held / GLIDE_STEP_SAMPLES)
            .floor()
            .clamp(2.0, GLIDE_STEPS_MAX) as usize;
        let span = (context.cents_x100(to) - context.cents_x100(from)) as f64;
        let step = held / steps as f64;
        for i in 0..steps {
            notes.push(Note {
                at: start + i as f64 * step,
                dur: step,
                degree: from,
                detune_cents_x100: (span * i as f64 / (steps - 1) as f64).round() as i32,
                velocity_milli: velocity,
                mark: Some(index),
            });
        }
    }
    let rule = if glides {
        "motif.gliss"
    } else {
        "motif.sustain"
    };
    free_pattern(base, rule, notes)
}

/// The notes of a whole arch in one mark's share.
pub const ARCH_NOTES: usize = 7;

fn arch_notes(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
    notes_per_mark: usize,
) -> Vec<Note> {
    let slot = mark_slot(context, base, instruction.marks.len());
    let whole = notes_per_mark == ARCH_NOTES;
    let step = slot / (notes_per_mark + usize::from(whole)) as f64;
    let mut notes = Vec::new();
    for (index, mark) in instruction.marks.iter().enumerate() {
        let (_, y, s) = mark_values(mark);
        let low = base.center + context.y_degrees(y);
        let velocity = mark_velocity(s, base.intensity_milli);
        let rise = 3 + (2.0 * s) as i32;
        let top = low + rise;
        let peak = if whole {
            let salt = format!("onpu:arch.peak:{}", instruction.index);
            2 + pick(index as i64, context.seed, &salt, 2)
        } else {
            notes_per_mark - 1
        };
        // S6c: the whole arch's last note ends a phrase, a question on the
        // scale's first stable degree (even marks of two or more) or an
        // answer on the tonic.
        let end = if whole {
            let class = if index % 2 == 0 && instruction.marks.len() > 1 {
                context.question_class
            } else {
                0
            };
            let candidate = context.nearest_of_class(low, class);
            if candidate > top - 2 {
                candidate - context.degrees
            } else {
                candidate
            }
        } else {
            top
        };
        for i in 0..notes_per_mark {
            let (degree, shape) = if i <= peak {
                let u = i as f64 / peak as f64;
                (low + (f64::from(rise) * u).round() as i32, 0.78 + 0.22 * u)
            } else {
                let u = (i - peak) as f64 / (notes_per_mark - 1 - peak) as f64;
                (
                    top - (f64::from(top - end) * u).round() as i32,
                    1.0 - 0.28 * u,
                )
            };
            notes.push(Note {
                at: index as f64 * slot + i as f64 * step,
                dur: step,
                degree,
                detune_cents_x100: 0,
                velocity_milli: velocity * if whole { shape } else { 1.0 },
                mark: Some(index),
            });
        }
    }
    notes
}

/// `motif.arch` (arc): seven rising and falling notes with a single
/// high point and a rest at the end of each mark's share of the period.
#[must_use]
pub fn motif_arch(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Pattern {
    free_pattern(
        base,
        "motif.arch",
        arch_notes(context, instruction, base, ARCH_NOTES),
    )
}

/// `motif.half_arch` (arc with the crescent form): four rising notes.
#[must_use]
pub fn motif_half_arch(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Pattern {
    free_pattern(
        base,
        "motif.half_arch",
        arch_notes(context, instruction, base, 4),
    )
}

/// The steps of a phrase of the walk: the question takes the first half of
/// a mark's [`WALK_NOTES`] steps, the answer the second.
const PHRASE_STEPS: usize = WALK_NOTES / 2;
/// Seven sounding steps and one rest in each half of the mark.
const WALK_CELLS: [&[u8]; 4] = [
    &[1, 1, 2, 1, 1, 1],
    &[2, 1, 1, 1, 1, 1],
    &[1, 2, 1, 1, 2],
    &[1, 1, 1, 2, 1, 1],
];
/// The answer begins with the question's first notes.
pub const ANSWER_ECHO: usize = 3;
/// How often a free step of the walk leaps (two or three degrees).
pub const LEAP_CHANCE: f64 = 0.3;

/// One phrase's degrees above the start. The question visits a color
/// degree and ends on a stable degree. The answer echoes its head and
/// approaches the tonic through the scale's cadence degree.
fn phrase(
    context: &RuleContext,
    start: i32,
    question: Option<&[i32]>,
    notes: usize,
    draw_index: usize,
    salt: &str,
    direction: i32,
) -> Vec<i32> {
    let answering = question.is_some();
    let mut offsets = question.map_or_else(|| vec![0], |notes| notes[..ANSWER_ECHO].to_vec());
    let color_step = if answering { notes } else { notes - 3 };
    let mut leapt = 0_i32;
    while offsets.len() < notes - 2 {
        let position = offsets.len();
        let i = draw_index + position;
        let offset = offsets[position - 1];
        let draw = hash01(i as i64, context.seed, salt);
        let up = if offset >= 3 {
            false
        } else if offset <= -3 {
            true
        } else {
            draw >= 0.5 - 0.15 * f64::from(direction)
        };
        let next = if position == color_step {
            let color = context.color_degrees[pick(
                i as i64,
                context.seed,
                "onpu:walk.color",
                context.color_degrees.len(),
            )];
            context.nearest_of_class(start + offset + if up { 1 } else { -1 }, i32::from(color))
                - start
        } else if leapt != 0 {
            // After a leap, a step back the other way.
            offset - leapt.signum()
        } else if position + 1 < notes - 2
            && position + 1 != color_step
            && hash01(i as i64, context.seed, &format!("{salt}:leap")) < LEAP_CHANCE
        {
            let size = 2 + pick(i as i64, context.seed, &format!("{salt}:size"), 2) as i32;
            (offset + if up { size } else { -size }).clamp(-4, 4)
        } else {
            offset + if up { 1 } else { -1 }
        };
        let delta = next - offset;
        leapt = if delta.abs() >= 2 { delta } else { 0 };
        offsets.push(next);
    }
    let here = start + *offsets.last().unwrap_or(&0);
    let end_class = if answering { 0 } else { context.question_class };
    let end = context.nearest_of_class(here, end_class);
    let approach = if answering {
        context.nearest_of_class(end, i32::from(context.cadence_degree))
    } else if leapt != 0 {
        here - leapt.signum()
    } else if end == here {
        end + 1
    } else if (end - here).abs() >= 2 {
        end - (end - here).signum()
    } else {
        end + (end - here)
    };
    offsets.push(approach - start);
    offsets.push(end - start);
    offsets
}

/// `motif.walk` (free line): in each mark's share of the period, a question
/// and an answer. Each sounds for seven steps and leaves a step of rest.
/// The line's ends bias the direction of the walk.
#[must_use]
pub fn motif_walk(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Pattern {
    let slot = mark_slot(context, base, instruction.marks.len());
    let step = slot / WALK_NOTES as f64;
    let salt = format!("onpu:walk:{}", instruction.index);
    let mut notes = Vec::new();
    for (index, mark) in instruction.marks.iter().enumerate() {
        let (_, _, s) = mark_values(mark);
        let (y0, y1) = mark_ends_y(mark);
        let direction = (((y0 - y1) * 1024.0) as i32).signum();
        let start = base.center + context.y_degrees(y0);
        let velocity = mark_velocity(s, base.intensity_milli);
        let cell = WALK_CELLS[pick(index as i64, context.seed, &salt, WALK_CELLS.len())];
        let question = phrase(
            context,
            start,
            None,
            cell.len(),
            index * WALK_NOTES,
            &salt,
            direction,
        );
        let answer = phrase(
            context,
            start,
            Some(&question),
            cell.len(),
            index * WALK_NOTES + PHRASE_STEPS,
            &salt,
            direction,
        );
        for (half, offsets) in [question, answer].into_iter().enumerate() {
            let mut step_index = half * PHRASE_STEPS;
            for (offset, &steps) in offsets.into_iter().zip(cell) {
                notes.push(Note {
                    at: index as f64 * slot + step_index as f64 * step,
                    dur: f64::from(steps) * step,
                    degree: start + offset,
                    detune_cents_x100: 0,
                    velocity_milli: velocity,
                    mark: Some(index),
                });
                step_index += usize::from(steps);
            }
        }
    }
    free_pattern(base, "motif.walk", notes)
}

/// `motif.cloud` (cloudform): a grain cloud of `marks·250` grains a
/// thousand beats, 60 ms grains, degrees within an octave of the centre.
/// (The synthesizer sounds grain layers from S3b.)
#[must_use]
pub fn motif_cloud(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Layer {
    // S6e: a cloud of plucks rang like a taut string or a rubber band
    // (the author, 4651dec8); it plays soft keys instead.
    let voice = if base.voice_id.starts_with("pluck.") {
        CLOUD_VOICE
    } else {
        base.voice_id.as_str()
    };
    grain_layer(
        context,
        instruction,
        voice,
        "motif.cloud",
        instruction.marks.len().max(1) as u32 * 250,
        [base.center - context.degrees, base.center + context.degrees],
    )
}

/// S6e: the voice of a cloud whose instruction plucks, the most grains a
/// beat a cloud of notes keeps (1/1000) and the most notes it writes.
pub const CLOUD_VOICE: &str = "modal.soft_keys";
pub const CLOUD_MOST_PER_BEAT_MILLI: u32 = 2000;
pub const CLOUD_MAX_EVENTS: usize = 400;

/// S6e (the author: "more musical"): once a `motif.cloud` layer has its
/// window, its grains become notes: as many as the grain layer would play
/// in the window (at most [`CLOUD_MOST_PER_BEAT_MILLI`] a beat and
/// [`CLOUD_MAX_EVENTS`]), each at a drawn place of the window on the grid
/// of a quarter beat (the first at its head), half to twice the grain long, mostly soft (as S6d's
/// grains), at the tone of `tones(at)` (degree classes) nearest a drawn
/// degree of the grain range. Two notes on one place and pitch are one.
/// The layer is then the same one loop later. Nothing for another layer.
pub fn place_cloud(context: &RuleContext, layer: &mut Layer, tones: &dyn Fn(u64) -> Vec<i32>) {
    let Some(Procedural::Grain {
        grains_per_beat_milli,
        grain_samples,
        degree_low,
        degree_high,
        salt,
    }) = layer.procedural.clone()
    else {
        return;
    };
    if layer.origin.rule != "motif.cloud" {
        return;
    }
    let length = context.length.max(1);
    let [enter, leave] = layer.window;
    let span = match (leave + length - enter) % length {
        0 => length,
        span => span,
    };
    let beat = context.beat_samples.max(1);
    let grid = (beat / 4).max(1);
    let per_beat = u64::from(grains_per_beat_milli.min(CLOUD_MOST_PER_BEAT_MILLI));
    let count = ((u128::from(span) * u128::from(per_beat)) / (u128::from(beat) * 1000))
        .min(CLOUD_MAX_EVENTS as u128) as u64;
    let range = i64::from(degree_high) - i64::from(degree_low) + 1;
    let mut events: Vec<Event> = Vec::new();
    for grain in 0..count {
        let mut draw = SplitMix64::from_parts(&[u64::from(salt), grain, 6]);
        let place = f64::from(draw.next_unit_f32());
        // The first grain sounds at the window's head (its part enters).
        let into = if grain == 0 {
            0
        } else {
            ((place * span as f64) as u64 / grid * grid).min(span - 1)
        };
        let at = (enter + into) % length;
        let drawn = i64::from(degree_low) + (draw.next_u64() % range.max(1) as u64) as i64;
        let degree = nearest_tone(context, drawn as i32, &tones(at));
        let stretch = 2.0_f64.dpowf(2.0 * f64::from(draw.next_unit_f32()) - 1.0);
        let soft = f64::from(draw.next_unit_f32());
        events.push(Event {
            at,
            dur: ((f64::from(grain_samples / 2) * stretch) as u64).max(MINIMUM_NOTE_SAMPLES),
            degree: degree.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            detune_cents_x100: 0,
            velocity_milli: (1000.0 * (0.15 + 0.6 * soft * soft)).round() as u16,
        });
    }
    events.sort_by_key(|event| (event.at, event.degree));
    events.dedup_by_key(|event| (event.at, event.degree));
    layer.events = events;
    layer.procedural = None;
    layer.cycles_per_loop = 1;
}

/// A procedural grain layer (`motif.cloud`, `texture.grain`).
#[must_use]
pub fn grain_layer(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    voice_id: &str,
    rule: &str,
    grains_per_beat_milli: u32,
    [low, high]: [i32; 2],
) -> Layer {
    let clamp = |degree: i32| degree.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let scale = instruction
        .surface
        .as_ref()
        .map_or(350, |surface| surface.scale_milli.min(1000));
    let stretch = if scale < 350 {
        0.7_f64.dpowf(f64::from(350 - scale) / 350.0)
    } else {
        1.5_f64.dpowf(f64::from(scale - 350) / 650.0)
    };
    let grain_samples = ((2880.0 * stretch).round() as u32).max(MINIMUM_NOTE_SAMPLES as u32);
    Layer {
        id: 0,
        origin: origin(Some(instruction), rule),
        role: LayerRole::Grain,
        voice_id: voice_id.into(),
        cycles_per_loop: 1,
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: Vec::new(),
        motion: None,
        procedural: Some(Procedural::Grain {
            grains_per_beat_milli,
            grain_samples,
            degree_low: clamp(low),
            degree_high: clamp(high),
            salt: instruction.index,
        }),
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}
