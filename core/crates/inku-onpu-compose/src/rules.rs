//! The S2a rules (PLAN §6.5): `ground.drone`, `ground.tooth`, `motif.points`
//! and the extra layers of `form.min_layers`.

use inku_onpu::{
    Event, Layer, LayerOrigin, LayerRole, Motion, MotionShape, MotionTarget, Procedural,
};

use crate::digest::hash01;
use crate::material::{MaterialInstruction, MaterialMark};

/// Free periods (L/k) for layers off the beat grid: pairwise coprime but 16,
/// so two such layers meet again only at the loop's end.
pub const FREE_CYCLES: [u32; 8] = [7, 9, 11, 13, 16, 17, 19, 23];
/// The shortest note, samples (20 ms).
pub const MINIMUM_NOTE_SAMPLES: u64 = 960;

/// What every rule reads.
pub struct RuleContext {
    pub seed: u64,
    pub length: u64,
    /// The number of scale degrees in an octave.
    pub degrees: i32,
}

fn origin(instruction: Option<&MaterialInstruction>, rule: &str) -> LayerOrigin {
    LayerOrigin {
        instruction_index: instruction.map(|instruction| instruction.index),
        chunk: instruction.and_then(|instruction| instruction.chunk),
        rule: rule.into(),
    }
}

fn degree(value: i64) -> i16 {
    value.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
}

/// `ground.drone`: one note two octaves below the tonic for the whole loop,
/// its brightness moving three times round the loop.
#[must_use]
pub fn ground_drone(context: &RuleContext, voice_id: &str) -> Layer {
    Layer {
        id: 0,
        origin: origin(None, "ground.drone"),
        role: LayerRole::Drone,
        voice_id: voice_id.into(),
        cycles_per_loop: 1,
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: vec![Event {
            at: 0,
            dur: context.length,
            degree: degree(-2 * i64::from(context.degrees)),
            detune_cents_x100: 0,
            velocity_milli: 600,
        }],
        motion: Some(Motion {
            target: MotionTarget::Brightness,
            shape: MotionShape::Sine,
            depth_milli: 200,
            depth_cents_x100: 0,
            cycles_per_loop: 3,
            phase_milli: 0,
        }),
        procedural: None,
    }
}

/// `ground.tooth`: the paper grain, band-limited noise for the whole loop.
#[must_use]
pub fn ground_tooth(context: &RuleContext, gain_cdb: i16) -> Layer {
    Layer {
        id: 1,
        origin: origin(None, "ground.tooth"),
        role: LayerRole::Noise,
        voice_id: "noise.grain".into(),
        cycles_per_loop: 1,
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb,
        pan_milli: 0,
        events: Vec::new(),
        motion: None,
        procedural: Some(Procedural::Noise {
            band_low_hz: 2000,
            band_high_hz: 8000,
        }),
    }
}

/// One `motif.points` layer's choices.
#[derive(Clone, Copy, Debug)]
pub struct Motif<'a> {
    pub voice_id: &'a str,
    /// The instruction's centre degree (colour and thinness).
    pub center: i32,
    pub intensity_milli: u32,
    /// k of L/k.
    pub cycles: u32,
    /// Whole octaves added to every note.
    pub octave: i32,
    pub rule: &'a str,
}

/// `x`, `y` and the size `s = min(size / 0.25 short side, 1)` of a mark.
fn mark_values(mark: &MaterialMark) -> (f64, f64, f64) {
    (
        f64::from(mark.x_q) / 1024.0,
        f64::from(mark.y_q) / 1024.0,
        (f64::from(mark.size_q) / 1024.0 / 0.25).min(1.0),
    )
}

/// `motif.points` (S2a's provisional figure for every shape): each mark is a
/// note in each of the layer's `cycles` periods, at `offset + x·P`, the
/// degree `center + round((0.5 − y)·2n)`, as long as `P·(0.1 + 0.8s)` and
/// as strong as `(400 + 600s)·intensity`. `octave` raises every note by
/// whole octaves (the `form.min_layers` copies).
#[must_use]
pub fn motif_points(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    motif: &Motif<'_>,
) -> Layer {
    let Motif {
        voice_id,
        center,
        intensity_milli,
        cycles,
        octave,
        rule,
    } = *motif;
    let length = context.length as f64;
    let period = length / f64::from(cycles);
    let offset = hash01(i64::from(instruction.index), context.seed, "onpu:offset") * period;
    let n = f64::from(context.degrees);
    let mut events = Vec::with_capacity(instruction.marks.len() * cycles as usize);
    for repeat in 0..cycles {
        for mark in &instruction.marks {
            let (x, y, s) = mark_values(mark);
            let at =
                (offset + f64::from(repeat) * period + x * period).round() as u64 % context.length;
            let dur = (period * (0.1 + 0.8 * s))
                .round()
                .clamp(MINIMUM_NOTE_SAMPLES as f64, period.floor()) as u64;
            let velocity = ((400.0 + 600.0 * s) * f64::from(intensity_milli) / 1000.0).round();
            events.push(Event {
                at,
                dur,
                degree: degree(
                    i64::from(center)
                        + ((0.5 - y) * 2.0 * n).round() as i64
                        + i64::from(octave) * i64::from(context.degrees),
                ),
                detune_cents_x100: 0,
                velocity_milli: velocity.clamp(0.0, 1000.0) as u16,
            });
        }
    }
    events.sort_by_key(|event| (event.at, event.degree));
    Layer {
        id: 0,
        origin: origin(Some(instruction), rule),
        role: LayerRole::Melody,
        voice_id: voice_id.into(),
        cycles_per_loop: cycles,
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events,
        motion: None,
        procedural: None,
    }
}

/// `form.min_layers` ①: a surface held as a pad, one note in each quarter.
#[must_use]
pub fn surface_layer(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    center: i32,
    intensity_milli: u32,
) -> Layer {
    held_layer(
        context,
        instruction,
        center,
        4,
        (intensity_milli * 3 / 4) as u16,
        "form.min_layers.surface",
    )
}

/// `form.min_layers` ②: a filled shape held, an octave below, in two halves.
#[must_use]
pub fn sustain_layer(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    center: i32,
) -> Layer {
    held_layer(
        context,
        instruction,
        center - context.degrees,
        2,
        500,
        "form.min_layers.sustain",
    )
}

fn held_layer(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    center: i32,
    cycles: u32,
    velocity_milli: u16,
    rule: &str,
) -> Layer {
    let period = context.length / u64::from(cycles);
    Layer {
        id: 0,
        origin: origin(Some(instruction), rule),
        role: LayerRole::Texture,
        voice_id: "pad.slow".into(),
        cycles_per_loop: cycles,
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: (0..u64::from(cycles))
            .map(|repeat| Event {
                at: repeat * period,
                dur: period * 9 / 10,
                degree: degree(i64::from(center)),
                detune_cents_x100: 0,
                velocity_milli,
            })
            .collect(),
        motion: None,
        procedural: None,
    }
}

/// The pitch motion of a varied instruction (`form.min_layers` ③), or `None`
/// for a quality without a shape.
#[must_use]
pub fn pitch_motion(depth_cents: u32, cycles: u32, shape: &str) -> Option<Motion> {
    let shape = match shape {
        "Sine" => MotionShape::Sine,
        "Smooth" => MotionShape::Smooth,
        "Pink" => MotionShape::Pink,
        "Jitter" => MotionShape::Jitter,
        _ => return None,
    };
    Some(Motion {
        target: MotionTarget::Pitch,
        shape,
        depth_milli: 1000,
        depth_cents_x100: (depth_cents * 100).min(u32::from(u16::MAX)) as u16,
        cycles_per_loop: cycles.max(1),
        phase_milli: 0,
    })
}
