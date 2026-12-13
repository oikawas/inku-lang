//! The rules of PLAN §6.5, one function for each rule id.
//!
//! S2a: `ground.drone`, `ground.tooth`, `motif.points` and the extra layers
//! of `form.min_layers` (here). S2b: the figures of the shapes
//! ([`motif`]), the surfaces ([`texture`]), the arrangement, rhythm, fade,
//! articulation and motion ([`arrange`]) and the processes ([`process`]).
//!
//! Most rules make or change a [`Pattern`]: the notes of one period of a
//! layer, positions in samples from the period's start. [`expand`] writes a
//! pattern out over the loop as the layer's events, so every rule that works
//! on one period keeps the layer periodic (PLAN §6.2).

pub mod arrange;
pub mod dynamics;
pub mod motif;
pub mod process;
pub mod texture;

use inku_onpu::{
    Event, Layer, LayerOrigin, LayerRole, Motion, MotionShape, MotionTarget, Procedural,
};

use crate::digest::{hash01, pick};
use crate::material::{MaterialInstruction, MaterialMark, OnpuMaterial};
use crate::tables::NatureTable;

/// Free periods (L/k) for layers off the beat grid: pairwise coprime but 16,
/// so two such layers meet again only at the loop's end.
pub const FREE_CYCLES: [u32; 8] = [7, 9, 11, 13, 16, 17, 19, 23];
/// The shortest note, samples (20 ms).
pub const MINIMUM_NOTE_SAMPLES: u64 = 960;

/// What every rule reads.
#[derive(Clone, Debug)]
pub struct RuleContext {
    pub seed: u64,
    pub length: u64,
    /// The number of scale degrees in an octave.
    pub degrees: i32,
    pub beat_samples: u64,
    pub beats_per_bar: u64,
    pub bars: u64,
    /// The scale's degrees above the tonic, 1/100 cents.
    pub scale_cents_x100: Vec<i32>,
    /// The degree class a melody's first phrase (the question) ends on: the
    /// scale's first stable degree above the tonic (S6c). The answer ends
    /// on the tonic.
    pub question_class: i32,
    /// Characteristic and penultimate cadence degree classes of the scale.
    pub color_degrees: Vec<u8>,
    pub cadence_degree: u8,
}

impl RuleContext {
    #[must_use]
    pub fn bar_samples(&self) -> u64 {
        self.beat_samples * self.beats_per_bar
    }

    /// The bars of a beat-grid period of about `wanted` bars: the largest
    /// divisor of the loop's bars that is `wanted` or less, so k = bars /
    /// period divides the bars (PLAN §6.2 rule 6).
    #[must_use]
    pub fn grid_period_bars(&self, wanted: u64) -> u64 {
        (1..=wanted.max(1))
            .rev()
            .find(|period| self.bars.is_multiple_of(*period))
            .unwrap_or(1)
    }

    /// k of a beat-grid period of `period_bars` bars.
    #[must_use]
    pub fn grid_cycles(&self, period_bars: u64) -> u32 {
        u32::try_from(self.bars / period_bars.max(1))
            .unwrap_or(1)
            .max(1)
    }

    /// The pitch of a degree above the tonic, 1/100 cents.
    #[must_use]
    pub fn cents_x100(&self, degree: i32) -> i64 {
        let steps = self.degrees.max(1);
        let index = degree.rem_euclid(steps) as usize;
        i64::from(self.scale_cents_x100.get(index).copied().unwrap_or(0))
            + 120_000 * i64::from(degree.div_euclid(steps))
    }

    /// The degree with class `class` nearest `degree` (ties go down).
    #[must_use]
    pub fn nearest_of_class(&self, degree: i32, class: i32) -> i32 {
        let n = self.degrees.max(1);
        let below = degree - (degree - class).rem_euclid(n);
        if degree - below <= below + n - degree {
            below
        } else {
            below + n
        }
    }

    /// The highest degree an instruction's figure keeps (an octave and a
    /// half above the tonic); a figure above it moves down by octaves.
    #[must_use]
    pub fn ceiling(&self) -> i32 {
        self.degrees + self.degrees / 2
    }

    /// The degrees a position `y` (0 top, 1 bottom) moves a figure:
    /// `round((0.5 − y)·2n)`, two octaves over the canvas's height.
    #[must_use]
    pub fn y_degrees(&self, y: f64) -> i32 {
        ((0.5 - y) * 2.0 * f64::from(self.degrees)).round() as i32
    }
}

/// One note of a pattern: `at` and `dur` in samples from the period's start.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub at: f64,
    pub dur: f64,
    pub degree: i32,
    pub detune_cents_x100: i32,
    /// 0..=1000.
    pub velocity_milli: f64,
    /// The mark (index into the instruction's marks) the note was read from.
    pub mark: Option<usize>,
}

/// The notes of one period of a layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub rule: String,
    pub role: LayerRole,
    pub voice_id: String,
    /// k of L/k.
    pub cycles: u32,
    /// On the beat grid: the first period starts at the loop's start. Off
    /// it, a free layer starts at a drawn offset.
    pub grid: bool,
    pub notes: Vec<Note>,
    pub motion: Option<Motion>,
}

impl Pattern {
    #[must_use]
    pub fn period(&self, context: &RuleContext) -> f64 {
        context.length as f64 / f64::from(self.cycles.max(1))
    }
}

/// What an instruction's figure starts from.
#[derive(Clone, Debug)]
pub struct MotifBase {
    pub voice_id: String,
    /// The instruction's centre degree (colour and thinness).
    pub center: i32,
    pub intensity_milli: u32,
    /// k of a free layer of this instruction.
    pub free_cycles: u32,
    /// Grid steps in a bar of four beats (`density.*`: 8, 16 or 32).
    pub subdivision: u32,
}

pub(crate) fn origin(instruction: Option<&MaterialInstruction>, rule: &str) -> LayerOrigin {
    LayerOrigin {
        instruction_index: instruction.map(|instruction| instruction.index),
        chunk: instruction.and_then(|instruction| instruction.chunk),
        rule: rule.into(),
    }
}

fn degree(value: i64) -> i16 {
    value.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
}

/// `x`, `y` and the size `s = min(size / 0.25 short side, 1)` of a mark.
#[must_use]
pub fn mark_values(mark: &MaterialMark) -> (f64, f64, f64) {
    (
        f64::from(mark.x_q) / 1024.0,
        f64::from(mark.y_q) / 1024.0,
        (f64::from(mark.size_q) / 1024.0 / 0.25).min(1.0),
    )
}

/// `(400 + 600s)·intensity`, the strength of a mark of size `s`.
#[must_use]
pub fn mark_velocity(s: f64, intensity_milli: u32) -> f64 {
    (400.0 + 600.0 * s) * f64::from(intensity_milli) / 1000.0
}

/// The mean position and size of an instruction's marks.
#[must_use]
pub fn mean_mark(instruction: &MaterialInstruction) -> (f64, f64, f64) {
    if instruction.marks.is_empty() {
        return (0.5, 0.5, 0.0);
    }
    let count = instruction.marks.len() as f64;
    let (x, y, s) = instruction
        .marks
        .iter()
        .map(mark_values)
        .fold((0.0, 0.0, 0.0), |(x, y, s), (a, b, c)| {
            (x + a, y + b, s + c)
        });
    (x / count, y / count, s / count)
}

/// `at` wrapped into `[0, period)`.
#[must_use]
pub fn wrap(at: f64, period: f64) -> f64 {
    let wrapped = at % period;
    if wrapped < 0.0 {
        wrapped + period
    } else {
        wrapped
    }
}

/// Where the first period of a pattern starts in the loop: 0 on the beat
/// grid, else a drawn share of the period for the instruction's layer.
#[must_use]
pub fn pattern_offset(context: &RuleContext, instruction: Option<u32>, pattern: &Pattern) -> f64 {
    match (pattern.grid, instruction) {
        (false, Some(index)) => {
            hash01(i64::from(index), context.seed, "onpu:offset") * pattern.period(context)
        }
        _ => 0.0,
    }
}

/// Writes a pattern out over the loop as a layer: each note in each of the
/// `cycles` periods, at `offset + j·P + at` (offset 0 on the beat grid, a
/// drawn share of P off it). A figure above [`RuleContext::ceiling`] moves
/// down by whole octaves first, keeping its shape.
#[must_use]
pub fn expand(
    context: &RuleContext,
    instruction: Option<&MaterialInstruction>,
    pattern: &Pattern,
) -> Layer {
    expand_with_colors(context, instruction, pattern, &[])
}

/// Expand the original periods, shifting each centre by its color in turn.
pub(crate) fn expand_with_colors(
    context: &RuleContext,
    instruction: Option<&MaterialInstruction>,
    pattern: &Pattern,
    color_steps: &[i32],
) -> Layer {
    let length = context.length as f64;
    let period = pattern.period(context);
    let offset = pattern_offset(
        context,
        instruction.map(|instruction| instruction.index),
        pattern,
    );
    let n = context.degrees.max(1);
    let highest = pattern.notes.iter().map(|note| note.degree).max();
    let mut events = Vec::with_capacity(pattern.notes.len() * pattern.cycles as usize);
    for repeat in 0..pattern.cycles {
        let color = if color_steps.is_empty() {
            0
        } else {
            color_steps[repeat as usize % color_steps.len()]
        };
        let excess = highest.map_or(0, |highest| (highest + color - context.ceiling()).max(0));
        let shift = color - n * (excess + n - 1).div_euclid(n);
        for note in &pattern.notes {
            let at = (offset + f64::from(repeat) * period + note.at).round() as u64
                % context.length.max(1);
            let dur = note
                .dur
                .round()
                .clamp(MINIMUM_NOTE_SAMPLES as f64, period.floor().min(length))
                as u64;
            events.push(Event {
                at,
                dur,
                degree: degree(i64::from(note.degree) + i64::from(shift)),
                detune_cents_x100: note.detune_cents_x100,
                velocity_milli: note.velocity_milli.round().clamp(0.0, 1000.0) as u16,
            });
        }
    }
    events.sort_by_key(|event| (event.at, event.degree, event.detune_cents_x100));
    Layer {
        id: 0,
        origin: origin(instruction, &pattern.rule),
        role: pattern.role,
        voice_id: pattern.voice_id.clone(),
        cycles_per_loop: if color_steps.is_empty() {
            pattern.cycles
        } else {
            1
        },
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: place_hint(instruction, pattern),
        events,
        motion: pattern.motion.clone(),
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// S6e: the horizontal place of the marks a pattern's notes read, kept in
/// a written-out layer's `pan_milli` until the pans are set
/// (`1 + round(999·x)`, 0 when the notes read no mark; [`layer_place`]
/// reads it back).
fn place_hint(instruction: Option<&MaterialInstruction>, pattern: &Pattern) -> i16 {
    let Some(instruction) = instruction else {
        return 0;
    };
    let places: Vec<f64> = pattern
        .notes
        .iter()
        .filter_map(|note| note.mark)
        .filter_map(|mark| instruction.marks.get(mark))
        .map(|mark| mark_values(mark).0)
        .collect();
    if places.is_empty() {
        return 0;
    }
    let mean = places.iter().sum::<f64>() / places.len() as f64;
    1 + (999.0 * mean.clamp(0.0, 1.0)).round() as i16
}

/// S6e: the horizontal place (0 left, 1 right) a layer reads: the marks of
/// its own notes when [`expand`] kept them, else the mean of its
/// instruction's marks; `None` for the ground and an instruction without
/// marks.
#[must_use]
pub fn layer_place(layer: &Layer, material: &OnpuMaterial) -> Option<f64> {
    let instruction = material
        .instructions
        .get(layer.origin.instruction_index? as usize)?;
    if layer.pan_milli > 0 {
        return Some(f64::from(layer.pan_milli - 1) / 999.0);
    }
    if instruction.marks.is_empty() {
        return None;
    }
    Some(mean_mark(instruction).0)
}

/// The ground drone's note and its second note (S6b: −7 dB from 600; the
/// author found the background ruling the whole).
pub const DRONE_VELOCITY_MILLI: u16 = 260;
pub const DRONE_SECOND_VELOCITY_MILLI: u16 = 150;

/// `ground.drone`: a note held for the whole loop, under the tonic. Each
/// work varies it by its seed (S6b): two octaves or one below the tonic, a
/// second note a fifth or an octave above it (or none) detuned 2–7 cents so
/// the two beat, and a slow motion of its brightness, level or pitch with its
/// own shape, rate and depth. The voice comes from the background's family
/// (the caller picks it by the seed).
#[must_use]
pub fn ground_drone(context: &RuleContext, voice_id: &str) -> Layer {
    let seed = context.seed;
    let degrees = i64::from(context.degrees);
    let octaves = 1 + pick(1, seed, "onpu:drone.octave", 2) as i64;
    let root = -octaves * degrees;
    let mut events = vec![Event {
        at: 0,
        dur: context.length,
        degree: degree(root),
        detune_cents_x100: 0,
        velocity_milli: DRONE_VELOCITY_MILLI,
    }];
    // The scale degree nearest a fifth (700 cents) above the tonic.
    let fifth = context
        .scale_cents_x100
        .iter()
        .enumerate()
        .min_by_key(|(_, cents)| (i64::from(**cents) - 70_000).abs())
        .map_or(0, |(index, _)| index as i64);
    let second = match pick(2, seed, "onpu:drone.second", 3) {
        1 if fifth > 0 => Some(root + fifth),
        2 => Some(root + degrees),
        _ => None,
    };
    if let Some(second) = second {
        events.push(Event {
            at: 0,
            dur: context.length,
            degree: degree(second),
            detune_cents_x100: 200 + 100 * pick(3, seed, "onpu:drone.beat", 6) as i32,
            velocity_milli: DRONE_SECOND_VELOCITY_MILLI,
        });
    }
    let target = [
        MotionTarget::Brightness,
        MotionTarget::Gain,
        MotionTarget::Pitch,
    ][pick(4, seed, "onpu:drone.motion", 3)];
    let shape = [MotionShape::Sine, MotionShape::Smooth, MotionShape::Pink]
        [pick(5, seed, "onpu:drone.shape", 3)];
    let amount = hash01(6, seed, "onpu:drone.depth");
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
        events,
        motion: Some(Motion {
            target,
            shape,
            depth_milli: match target {
                MotionTarget::Gain => 150 + (150.0 * amount) as u16,
                _ => 150 + (200.0 * amount) as u16,
            },
            depth_cents_x100: if target == MotionTarget::Pitch {
                300 + (500.0 * amount) as u16
            } else {
                0
            },
            cycles_per_loop: 2 + pick(7, seed, "onpu:drone.rate", 6) as u32,
            phase_milli: 0,
        }),
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// `ground.nature` (S6d): a layer of nature sound under the whole loop,
/// one kind of the table's drawn by the seed (S6e: rain becomes the stream
/// and leaves the waves, so they sound as wind, a stream or waves), each
/// kind weighing one plus `favour_weight` for every value of the material
/// that favours it (the background's colour, the
/// ground, the surfaces' textures and the marks' colours). A band of noise
/// moved by the kind's motion, or (S6e) waves written as notes: a layer
/// of swells and a layer of breaking foam ([`waves`]). Every layer sinks
/// by the table's `duck_milli` while the other layers sound (S6e). Empty
/// when the table has no kinds.
#[must_use]
pub fn ground_nature(
    context: &RuleContext,
    material: &OnpuMaterial,
    table: &NatureTable,
) -> Vec<Layer> {
    nature_layers(context, material, table).unwrap_or_default()
}

fn nature_layers(
    context: &RuleContext,
    material: &OnpuMaterial,
    table: &NatureTable,
) -> Option<Vec<Layer>> {
    let mut keys: Vec<String> = vec![
        format!("background.{}", material.background),
        format!("ground.{}", material.ground),
    ];
    for instruction in &material.instructions {
        if let Some(surface) = &instruction.surface {
            keys.push(format!("texture.{}", surface.texture));
        }
        keys.push(format!("color.{}", instruction.color));
    }
    keys.sort();
    keys.dedup();
    let weights: Vec<(&String, u64)> = table
        .kinds
        .keys()
        .map(|kind| {
            let favoured = keys
                .iter()
                .filter_map(|key| table.favour.get(key))
                .filter(|kinds| kinds.contains(kind))
                .count() as u64;
            (kind, 1 + u64::from(table.favour_weight) * favoured)
        })
        .collect();
    let total: u64 = weights.iter().map(|(_, weight)| weight).sum();
    if total == 0 {
        return None;
    }
    let mut draw = (hash01(0, context.seed, "onpu:nature.kind") * total as f64) as u64;
    let (name, _) = *weights.iter().find(|(_, weight)| {
        if draw < *weight {
            true
        } else {
            draw -= weight;
            false
        }
    })?;
    // S6e: a kind that became another sounds as that one.
    let mut kind = match &table.kinds[name].becomes {
        Some(other) => table.kinds.get(other)?,
        None => &table.kinds[name],
    };
    // S6g: a broad work's stream is a great river.
    if let Some(broad) = &kind.broad
        && (keys.iter().any(|key| broad.when.contains(key))
            || u64::from(material.canvas_ratio[0]) * 1000
                >= u64::from(broad.wide_milli) * u64::from(material.canvas_ratio[1]))
    {
        kind = &broad.kind;
    }
    let between = |index: i64, salt: &str, [low, high]: [u32; 2]| {
        low + (hash01(index, context.seed, salt) * f64::from(high.saturating_sub(low) + 1)) as u32
    };
    let layer = |voice_id: &str, gain_cdb: i32, role, events, motion, procedural| Layer {
        id: 0,
        origin: origin(None, "ground.nature"),
        role,
        voice_id: voice_id.into(),
        cycles_per_loop: 1,
        window: [0, context.length],
        window_fade_samples: 0,
        // The kind's gain against the other layers' (the caller adds theirs).
        gain_cdb: gain_cdb.clamp(-12_000, 12_000) as i16,
        pan_milli: 0,
        events,
        motion,
        procedural,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: table.duck_milli.min(1000),
    };
    if let Some(shape) = &kind.waves {
        let (swells, foam, wash) = waves(context, shape);
        let far = &shape.far;
        let (far_cycles, far_phase) = wave_tide(context, far);
        let far_motion = Motion {
            target: MotionTarget::Gain,
            shape: motion_shape(&far.motion.shape)?,
            depth_milli: far.motion.depth_milli.min(1000),
            depth_cents_x100: 0,
            cycles_per_loop: far_cycles,
            phase_milli: (far_phase * 1000.0) as u16 % 1000,
        };
        return Some(vec![
            layer(
                &kind.voice_id,
                kind.gain_cdb,
                LayerRole::Noise,
                swells,
                None,
                None,
            ),
            layer(
                &shape.foam_voice_id,
                shape.foam_gain_cdb,
                LayerRole::Noise,
                foam,
                None,
                None,
            ),
            layer(
                &shape.wash_voice_id,
                shape.wash_gain_cdb,
                LayerRole::Noise,
                wash,
                None,
                None,
            ),
            layer(
                &far.voice_id,
                far.gain_cdb,
                LayerRole::Noise,
                Vec::new(),
                Some(far_motion),
                Some(Procedural::Noise {
                    band_low_hz: far.band_hz[0],
                    band_high_hz: far.band_hz[1],
                }),
            ),
        ]);
    }
    let (role, procedural) = match (kind.band_hz, kind.grains_per_beat_milli) {
        (_, Some(range)) => (
            LayerRole::Grain,
            Procedural::Grain {
                grains_per_beat_milli: between(1, "onpu:nature.grains", range),
                grain_samples: 2880,
                degree_low: 0,
                degree_high: 0,
                salt: 0,
            },
        ),
        (Some([low, high]), None) => (
            LayerRole::Noise,
            Procedural::Noise {
                band_low_hz: low,
                band_high_hz: high,
            },
        ),
        (None, None) => return None,
    };
    let motion = kind.motion.as_ref().and_then(|motion| {
        Some(Motion {
            target: match motion.target.as_str() {
                "Brightness" => MotionTarget::Brightness,
                "Gain" => MotionTarget::Gain,
                _ => return None,
            },
            shape: motion_shape(&motion.shape)?,
            depth_milli: motion.depth_milli.min(1000),
            depth_cents_x100: 0,
            cycles_per_loop: between(2, "onpu:nature.rate", motion.cycles).max(1),
            phase_milli: (hash01(3, context.seed, "onpu:nature.phase") * 1000.0) as u16 % 1000,
        })
    });
    Some(vec![layer(
        &kind.voice_id,
        kind.gain_cdb,
        role,
        Vec::new(),
        motion,
        Some(procedural),
    )])
}

/// The macro tidal cycle (cycles per loop and phase in `[0, 1)`) shared by
/// the far sea-roar's slow gain motion and the near waves' set envelope so
/// the whole sea waxes and wanes together.
fn wave_tide(context: &RuleContext, far: &crate::tables::NatureFar) -> (u32, f64) {
    let [low, high] = far.motion.cycles;
    let cycles = (low
        + (hash01(4, context.seed, "onpu:nature.far") * f64::from(high.saturating_sub(low) + 1))
            as u32)
        .max(1);
    let phase = hash01(5, context.seed, "onpu:nature.far.phase");
    (cycles, phase)
}

/// S6e / S6f / wave-refinement: the notes of the waves (`ground.nature`'s
/// waves): `round(L / spacing)` waves (at least 2) a loop, the `i`-th at
/// `(i + ½ + j)·L/n` with `j` drawn within ±`jitter_milli`, giving a natural
/// ~8 to 16 s ebb-and-flow period for the table's 12 s and 150. Wave strength
/// follows the loop's macro tidal set envelope (synchronized with `far`'s
/// slow swell) blended with per-wave variation so waves arrive in natural
/// waxing-and-waning sets rather than isolated random hits. Smaller waves
/// break more gently (`foam` scales nonlinearly with set strength), while
/// larger waves swell slightly longer and fuller before breaking and drawing
/// back into the next incoming wave.
#[must_use]
pub fn waves(
    context: &RuleContext,
    shape: &crate::tables::NatureWaves,
) -> (Vec<Event>, Vec<Event>, Vec<Event>) {
    let length = context.length;
    let spacing = u64::from(shape.spacing_ms.max(1)) * 48;
    let count = ((length as f64 / spacing as f64).round() as u64).max(2);
    let unit = length as f64 / count as f64;
    let jitter = f64::from(shape.jitter_milli.min(400)) / 1000.0;
    let draw = |index: u64, salt: &str| hash01(index as i64, context.seed, salt);
    let lerp = |t: f64, [low, high]: [u32; 2]| {
        (f64::from(low) + t.clamp(0.0, 1.0) * f64::from(high.saturating_sub(low))) / 1000.0
    };
    let (tide_cycles, tide_phase) = wave_tide(context, &shape.far);
    let mut swells = Vec::new();
    let mut foam = Vec::new();
    let mut wash = Vec::new();
    let place = |index: u64| {
        let moved = (2.0 * draw(index % count, "onpu:nature.wave") - 1.0) * jitter;
        ((index as f64 + 0.5 + moved) * unit).round() as u64
    };
    for index in 0..count {
        let at = place(index) % length;
        let turn = f64::from(tide_cycles) * (at as f64 / length as f64) + tide_phase;
        let tide = 0.5 + 0.5 * f64::from(inku_onpu::dsp::sin_cycles(turn as f32));
        let wave_factor = 0.65 * tide + 0.35 * draw(index, "onpu:nature.swell");
        let rise_factor = 0.40 * wave_factor + 0.60 * draw(index, "onpu:nature.rise");
        let rise =
            ((lerp(rise_factor, shape.rise_milli) * unit).round() as u64).max(MINIMUM_NOTE_SAMPLES);
        let strength = (1000.0 * lerp(wave_factor, shape.strength_milli)).round() as u16;
        let foam_strength = (f64::from(strength) * (0.55 + 0.45 * wave_factor)).round() as u16;
        swells.push(Event {
            at,
            dur: rise,
            degree: 0,
            detune_cents_x100: 0,
            velocity_milli: strength.min(1000),
        });
        foam.push(Event {
            at: (at + rise) % length,
            dur: (u64::from(shape.foam_ms) * 48).max(MINIMUM_NOTE_SAMPLES),
            degree: 0,
            detune_cents_x100: 0,
            velocity_milli: foam_strength.min(1000),
        });
        // The water runs back until the next wave comes in.
        let from = place(index) + rise + u64::from(shape.wash_delay_ms) * 48;
        let left = place(index + 1).saturating_sub(from);
        let back = ((lerp(draw(index, "onpu:nature.wash"), shape.wash_milli) * left as f64).round()
            as u64)
            .max(MINIMUM_NOTE_SAMPLES);
        wash.push(Event {
            at: from % length,
            dur: back,
            degree: 0,
            detune_cents_x100: 0,
            velocity_milli: strength.min(1000),
        });
    }
    swells.sort_by_key(|event| event.at);
    foam.sort_by_key(|event| event.at);
    wash.sort_by_key(|event| event.at);
    (swells, foam, wash)
}

/// The paper grain's band (Hz): low and wide, brown noise from the
/// `noise.grain` voice (S3b; S3a's white 2–8 kHz hiss tired the ear).
pub const TOOTH_BAND_HZ: (u16, u16) = (250, 2500);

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
            band_low_hz: TOOTH_BAND_HZ.0,
            band_high_hz: TOOTH_BAND_HZ.1,
        }),
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// `motif.points` (the point's figure; S2a's figure for every shape): each
/// mark is a note at `x·P`, the degree `center + round((0.5 − y)·2n)`, as
/// long as `P·(0.1 + 0.8s)` and as strong as `(400 + 600s)·intensity`.
#[must_use]
pub fn motif_points(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    base: &MotifBase,
) -> Pattern {
    let cycles = base.free_cycles;
    let period = context.length as f64 / f64::from(cycles);
    let notes = instruction
        .marks
        .iter()
        .enumerate()
        .map(|(index, mark)| {
            let (x, y, s) = mark_values(mark);
            Note {
                at: x * period,
                dur: (period * (0.1 + 0.8 * s))
                    .round()
                    .clamp(MINIMUM_NOTE_SAMPLES as f64, period.floor()),
                degree: base.center + context.y_degrees(y),
                detune_cents_x100: 0,
                velocity_milli: mark_velocity(s, base.intensity_milli).clamp(0.0, 1000.0),
                mark: Some(index),
            }
        })
        .collect();
    Pattern {
        rule: "motif.points".into(),
        role: LayerRole::Melody,
        voice_id: base.voice_id.clone(),
        cycles,
        grid: false,
        notes,
        motion: None,
    }
}

/// `form.min_layers` ②: a filled shape held, an octave below, in two halves.
#[must_use]
pub fn sustain_layer(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    center: i32,
) -> Layer {
    let pattern = held_pattern(
        context,
        center - context.degrees,
        2,
        500.0,
        "form.min_layers.sustain",
    );
    expand(context, Some(instruction), &pattern)
}

/// The voice of a held pad: soft bowed strings (S3b; S3a held a sine pad,
/// which the author found tiring).
pub const HELD_VOICE: &str = "strings.soft";

/// A pad held for 9/10 of each of `cycles` periods (`texture.pad` and the
/// filled shape of `form.min_layers`).
#[must_use]
pub fn held_pattern(
    context: &RuleContext,
    center: i32,
    cycles: u32,
    velocity_milli: f64,
    rule: &str,
) -> Pattern {
    let period = (context.length / u64::from(cycles.max(1))) as f64;
    Pattern {
        rule: rule.into(),
        role: LayerRole::Texture,
        voice_id: HELD_VOICE.into(),
        cycles,
        grid: true,
        notes: vec![Note {
            at: 0.0,
            dur: (period * 9.0 / 10.0).floor(),
            degree: center,
            detune_cents_x100: 0,
            velocity_milli,
            mark: None,
        }],
        motion: None,
    }
}

/// The motion shape a mapping name stands for (`Sine`, `Smooth`, `Pink`, `Jitter`).
pub(crate) fn motion_shape(shape: &str) -> Option<MotionShape> {
    match shape {
        "Sine" => Some(MotionShape::Sine),
        "Smooth" => Some(MotionShape::Smooth),
        "Pink" => Some(MotionShape::Pink),
        "Jitter" => Some(MotionShape::Jitter),
        _ => None,
    }
}
