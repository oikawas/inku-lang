//! Deterministic tool grammar and straight-stroke synthesis.

use std::collections::{BTreeMap, BTreeSet};

use inku_score::math::DetFloat;

use crate::determinism::{SaltedStream, seed_salt_index_digest};
use crate::geometry::{IRREGULARITY_REFERENCE_SAMPLES, centerline_normals};
use crate::support::{Support, support_response};
use crate::types::{Point, Seed, Weight};

const HAND_GROUP_SIZE: f64 = 0.35;
const HAND_GROUP_ROTATION: f64 = 27.0;
/// The largest share of the paper's short side that a line's gesture may reach,
/// before the wild gain.
const GESTURE_CAP_SHARE: f64 = 0.02;

const WILD_GAIN: f64 = 3.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolGrammar {
    pub stiffness: f64,
    pub damping: f64,
    pub energy_width: f64,
    pub energy_lateral: f64,
    pub event_rate: f64,
    pub taper: f64,
    pub bulge: f64,
    pub gesture: f64,
    pub periodic: bool,
    pub quantize: f64,
    pub width_steps: u8,
    pub fill_hand: f64,
    pub group_hand: f64,
    pub group_rotation: f64,
    pub fill_contrast: f64,
}

macro_rules! hand_grammar {
    ($stiffness:expr, $damping:expr, $energy_width:expr, $energy_lateral:expr,
     $event_rate:expr, $taper:expr, $bulge:expr, $gesture:expr,
     $fill_hand:expr, $fill_contrast:expr) => {
        ToolGrammar {
            stiffness: $stiffness,
            damping: $damping,
            energy_width: $energy_width,
            energy_lateral: $energy_lateral,
            event_rate: $event_rate,
            taper: $taper,
            bulge: $bulge,
            gesture: $gesture,
            periodic: false,
            quantize: 0.0,
            width_steps: 0,
            fill_hand: $fill_hand,
            group_hand: HAND_GROUP_SIZE,
            group_rotation: HAND_GROUP_ROTATION,
            fill_contrast: $fill_contrast,
        }
    };
}

#[must_use]
pub const fn grammar(weight: Weight) -> ToolGrammar {
    match weight {
        Weight::Silverpoint => {
            hand_grammar!(0.93, 0.90, 0.08, 0.05, 0.04, 0.05, 0.02, 0.012, 0.05, 1.0)
        }
        Weight::Pencil => hand_grammar!(0.58, 0.68, 0.34, 0.42, 0.55, 0.12, 0.14, 0.05, 0.60, 1.0),
        Weight::Pen => hand_grammar!(0.82, 0.80, 0.16, 0.12, 0.12, 0.08, 0.06, 0.022, 0.25, 1.0),
        Weight::Rotring | Weight::TechnicalPen => ToolGrammar {
            stiffness: 1.0,
            damping: 1.0,
            energy_width: 0.0,
            energy_lateral: 0.0,
            event_rate: 0.0,
            taper: 0.0,
            bulge: 0.0,
            gesture: 0.0,
            periodic: false,
            quantize: 0.0,
            width_steps: 0,
            fill_hand: 0.0,
            group_hand: 0.0,
            group_rotation: 0.0,
            fill_contrast: 1.0,
        },
        Weight::Crayon => hand_grammar!(0.48, 0.60, 0.38, 0.34, 0.75, 0.14, 0.18, 0.06, 0.72, 1.0),
        Weight::Chalk => hand_grammar!(0.42, 0.56, 0.42, 0.38, 0.90, 0.18, 0.20, 0.07, 0.80, 1.13),
        Weight::BrushThin | Weight::Gouache => {
            hand_grammar!(0.36, 0.52, 0.66, 0.48, 0.48, 0.88, 0.28, 0.10, 0.90, 1.0)
        }
        // てざわりの整理 (step 3 B): a wet, soft brush; a blunt stick; a stiff blade.
        Weight::Watercolor => {
            hand_grammar!(0.32, 0.50, 0.72, 0.50, 0.45, 0.90, 0.30, 0.11, 0.95, 1.0)
        }
        Weight::OilPastel => {
            hand_grammar!(0.52, 0.62, 0.22, 0.24, 0.30, 0.03, 0.08, 0.05, 0.65, 1.0)
        }
        Weight::PaintingKnife => {
            hand_grammar!(0.80, 0.88, 0.06, 0.05, 0.03, 0.01, 0.02, 0.015, 0.30, 1.0)
        }
        Weight::BrushThick => {
            hand_grammar!(0.30, 0.48, 0.78, 0.55, 0.58, 0.92, 0.34, 0.13, 1.00, 1.0)
        }
        Weight::OilPaint => {
            hand_grammar!(0.42, 0.78, 0.30, 0.18, 0.08, 0.18, 0.20, 0.035, 0.65, 1.0)
        }
        Weight::Burin => hand_grammar!(0.91, 0.86, 0.58, 0.09, 0.08, 0.98, 1.0, 0.018, 0.10, 1.0),
        Weight::Drypoint | Weight::Etching => {
            hand_grammar!(0.68, 0.70, 0.44, 0.20, 0.45, 0.55, 0.48, 0.05, 0.45, 1.0)
        }
        Weight::Computer => ToolGrammar {
            stiffness: 1.0,
            damping: 1.0,
            energy_width: 0.30,
            energy_lateral: 0.34,
            event_rate: 0.0,
            taper: 0.0,
            bulge: 0.0,
            gesture: 0.06,
            periodic: true,
            quantize: 0.018,
            width_steps: 4,
            fill_hand: 0.0,
            group_hand: 0.0,
            group_rotation: 0.0,
            fill_contrast: 1.0,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeEvent {
    Catch,
    Fade,
    Correction,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeSample {
    pub t: f64,
    pub point: Point,
    pub width: f64,
    pub energy: f64,
    pub lateral: f64,
    pub event: Option<StrokeEvent>,
    pub residual: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrokeResult {
    pub samples: Vec<StrokeSample>,
    pub outline: Vec<Point>,
    pub event_count: usize,
    pub burr_side: i8,
    pub burr_opacity: f64,
    pub grid_step: f64,
    pub cuts: Vec<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeRequest {
    pub start: Point,
    pub end: Point,
    pub base_width: f64,
    pub weight: Weight,
    pub seed: Seed,
    pub sample_count: usize,
    pub wild: bool,
    pub grid_step: f64,
    pub support: Support,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeTerminal {
    Taper,
    Loaded,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContourStrokeResult {
    pub samples: Vec<StrokeSample>,
    pub left: Vec<Point>,
    pub right: Vec<Point>,
    pub event_count: usize,
    pub burr_side: i8,
    pub burr_opacity: f64,
    pub closed: bool,
    pub grid_step: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContourStrokeRequest<'a> {
    pub centerline: &'a [Point],
    pub base_width: f64,
    pub weight: Weight,
    pub seed: Seed,
    pub closed: bool,
    pub anchors: &'a BTreeSet<usize>,
    pub grid_step: f64,
    pub wild: bool,
    pub support: Support,
    pub terminal: StrokeTerminal,
}

/// The hand a stroke is performed with (render engine 92).
///
/// A sweep's band is three of its tool's widths, and its sideways sway and
/// kicks followed that width: a thick band was a small stroke enlarged, and its
/// noise's finest octaves, finer than its samples, set every sample's corner
/// into a zigzag that the band's bristle streaks repeated in parallel (the
/// author, 2026-10-23). A band's hand sways by the round tool's width and keeps
/// only the octaves its samples can draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandHand {
    /// The share of the stroke's width its sway and kicks follow.
    pub sway_share: f64,
    /// Keep only the noise octaves with at least four samples a cycle.
    pub smooth: bool,
}

impl BandHand {
    /// The round tool's own hand: the stroke's width, every octave.
    pub const ROUND: Self = Self {
        sway_share: 1.0,
        smooth: false,
    };

    /// The octaves the hand's latent energy sums for a stroke of `samples`
    /// samples: octave k has 2^k cycles a stroke.
    fn octaves(self, samples: usize) -> usize {
        if !self.smooth {
            return ENERGY_OCTAVES;
        }
        (1..=ENERGY_OCTAVES)
            .take_while(|octave| samples as f64 / 2_f64.powi(*octave as i32) >= 4.0)
            .count()
            .max(1)
    }
}

/// The octaves of a stroke's latent energy.
const ENERGY_OCTAVES: usize = 6;

fn unit_from_digest(digest: [u8; 32]) -> f64 {
    let raw = u64::from_le_bytes(digest[..8].try_into().expect("eight digest bytes"));
    raw as f64 / u64::MAX as f64
}

/// Stable unit value used by all stroke and support event streams.
#[must_use]
pub(crate) fn unit(seed: Seed, label: &str, index: i64) -> f64 {
    unit_from_digest(seed_salt_index_digest(seed, label, i128::from(index)))
}

/// `unit(seed, label, index)` for a stream whose seed and label are fixed.
pub(crate) fn stream_unit(stream: &SaltedStream, index: i64) -> f64 {
    unit_from_digest(stream.digest(i128::from(index)))
}

/// Salts of the latent-energy octaves, spelled as `format!("energy-{octave}")`.
const ENERGY_OCTAVE_SALTS: [&str; 6] = [
    "energy-1", "energy-2", "energy-3", "energy-4", "energy-5", "energy-6",
];

fn smooth_noise(t: f64, seed: Seed, octave: i32) -> f64 {
    let frequency = 2_f64.powi(octave);
    let salt = usize::try_from(octave - 1)
        .ok()
        .and_then(|index| ENERGY_OCTAVE_SALTS.get(index));
    match salt {
        Some(salt) => smooth_noise_salted(t, seed, salt, frequency),
        None => smooth_noise_salted(t, seed, &format!("energy-{octave}"), frequency),
    }
}

/// Smoothstep interpolation between the lattice values around `x`.
fn interpolate_lattice(x: f64, mut lattice: impl FnMut(i64) -> f64) -> f64 {
    let index = x.floor() as i64;
    let fraction = x - index as f64;
    let smooth = fraction * fraction * (3.0 - 2.0 * fraction);
    let lower = lattice(index) * 2.0 - 1.0;
    let upper = lattice(index + 1) * 2.0 - 1.0;
    lower * (1.0 - smooth) + upper * smooth
}

fn smooth_noise_salted(t: f64, seed: Seed, salt: &str, frequency: f64) -> f64 {
    interpolate_lattice(t * frequency, |index| unit(seed, salt, index))
}

#[must_use]
pub fn latent_energy(t: f64, seed: Seed) -> f64 {
    ((1..=6)
        .map(|octave| smooth_noise(t, seed, octave) / 2_f64.powi(octave).sqrt())
        .sum::<f64>()
        / 1.75)
        .clamp(-1.0, 1.0)
}

/// One smooth-noise field of a stroke, hashing each lattice point once.
///
/// A stroke samples its fields at up to 129 parameters, and neighbouring
/// samples share lattice points. Each cached value is `unit(seed, salt,
/// index)` itself, so a stroke is performed exactly as before.
struct NoiseField {
    stream: SaltedStream,
    frequency: f64,
    lattice: Vec<Option<f64>>,
}

impl NoiseField {
    fn new(seed: Seed, salt: &str, frequency: f64) -> Self {
        // Parameters in [0, 1] reach lattice points 0 ..= ceil(frequency) + 1.
        let points = frequency.ceil() as usize + 2;
        Self {
            stream: SaltedStream::new(seed, salt),
            frequency,
            lattice: vec![None; points],
        }
    }

    fn sample(&mut self, t: f64) -> f64 {
        let (stream, lattice) = (&self.stream, &mut self.lattice);
        interpolate_lattice(t * self.frequency, |index| {
            match usize::try_from(index)
                .ok()
                .and_then(|slot| lattice.get_mut(slot))
            {
                Some(slot) => *slot.get_or_insert_with(|| stream_unit(stream, index)),
                None => stream_unit(stream, index),
            }
        })
    }
}

/// Every smooth-noise field that one performed stroke samples.
struct StrokeNoise {
    energy: [NoiseField; 6],
    swell: NoiseField,
    gesture_lateral: [NoiseField; 2],
    gesture_longitudinal: [NoiseField; 2],
}

impl StrokeNoise {
    fn new(seed: Seed) -> Self {
        Self {
            energy: std::array::from_fn(|index| {
                let octave = i32::try_from(index).expect("six octaves") + 1;
                NoiseField::new(seed, ENERGY_OCTAVE_SALTS[index], 2_f64.powi(octave))
            }),
            swell: NoiseField::new(seed, "swell", 1.5),
            gesture_lateral: [
                NoiseField::new(seed, "gesture-lat", 1.0),
                NoiseField::new(seed, "gesture-lat", 2.0),
            ],
            gesture_longitudinal: [
                NoiseField::new(seed, "gesture-lon", 1.0),
                NoiseField::new(seed, "gesture-lon", 2.0),
            ],
        }
    }

    /// The value of `latent_energy(t, seed)` from its first `octaves` octaves
    /// (all six give it exactly).
    fn latent_energy(&mut self, t: f64, octaves: usize) -> f64 {
        (self
            .energy
            .iter_mut()
            .zip(1..=6)
            .take(octaves)
            .map(|(field, octave)| field.sample(t) / 2_f64.powi(octave).sqrt())
            .sum::<f64>()
            / 1.75)
            .clamp(-1.0, 1.0)
    }

    fn swell(&mut self, t: f64) -> f64 {
        0.45 + 0.55 * (0.5 + 0.5 * self.swell.sample(t))
    }

    fn gesture_wave(fields: &mut [NoiseField; 2], t: f64) -> f64 {
        (fields[0].sample(t) * 0.7 + fields[1].sample(t) * 0.35).clamp(-1.0, 1.0)
    }

    fn gesture_lateral(&mut self, t: f64) -> f64 {
        Self::gesture_wave(&mut self.gesture_lateral, t)
    }

    fn gesture_longitudinal(&mut self, t: f64) -> f64 {
        Self::gesture_wave(&mut self.gesture_longitudinal, t)
    }
}

fn edge_window(t: f64) -> f64 {
    const EDGE: f64 = 0.16;
    if t <= 0.0 || t >= 1.0 {
        0.0
    } else if t < EDGE {
        0.5 * (1.0 - (std::f64::consts::PI * t / EDGE).dcos())
    } else if t > 1.0 - EDGE {
        0.5 * (1.0 - (std::f64::consts::PI * (1.0 - t) / EDGE).dcos())
    } else {
        1.0
    }
}

fn quantize(value: f64, step: f64) -> f64 {
    if step <= 0.0 {
        value
    } else {
        (value / step).round_ties_even() * step
    }
}

#[must_use]
pub fn grid_point(value: f64, step: f64) -> f64 {
    quantize(value, step)
}

fn machine_energy(t: f64) -> f64 {
    0.72 * (t * std::f64::consts::TAU * 5.0).dsin()
        + 0.28 * (t * std::f64::consts::TAU * 10.0).dsin()
}

fn machine_swell(t: f64) -> f64 {
    0.45 + 0.55 * (std::f64::consts::PI * t).dsin()
}

fn machine_gesture(t: f64) -> f64 {
    (t * std::f64::consts::TAU * 2.0).dsin()
}

fn loaded_profile(t: f64) -> f64 {
    const LANDING: f64 = 0.45;
    const SETTLE: f64 = 0.10;
    const LIFT_AT: f64 = 0.94;
    const LIFT_TO: f64 = 0.55;
    let landing = 1.0 + LANDING * (-t / SETTLE).dexp();
    if t < LIFT_AT {
        landing
    } else {
        landing * (LIFT_TO + (1.0 - LIFT_TO) * (1.0 - t) / (1.0 - LIFT_AT))
    }
}

fn event_map(seed: Seed, rate: f64, count: usize) -> BTreeMap<usize, StrokeEvent> {
    let mut events = BTreeMap::new();
    // Events arrive per length, so a long stroke catches more often than a
    // short one (render engine 88; before, about `rate` events per stroke).
    let probability = (rate / IRREGULARITY_REFERENCE_SAMPLES).min(0.12);
    let cap = (count / 12).max(2);
    let arrivals = SaltedStream::new(seed, "event-arrival");
    for index in 3..count.saturating_sub(3) {
        if stream_unit(&arrivals, index as i64) < probability {
            let kind = (unit(seed, "event-kind", index as i64) * 3.0) as usize % 3;
            events.insert(
                index,
                [
                    StrokeEvent::Catch,
                    StrokeEvent::Fade,
                    StrokeEvent::Correction,
                ][kind],
            );
            if events.len() >= cap {
                break;
            }
        }
    }
    events
}

/// The `event_count` that `synthesize_stroke` reports for these inputs.
pub(crate) fn stroke_event_count(weight: Weight, seed: Seed, sample_count: usize) -> usize {
    event_map(seed, grammar(weight).event_rate, sample_count).len()
}

fn ink_runs(cuts: &[bool], minimum: usize) -> Vec<Vec<usize>> {
    let mut runs = Vec::new();
    let mut current = Vec::new();
    for (index, cut) in cuts.iter().copied().enumerate() {
        if cut {
            if current.len() >= minimum {
                runs.push(std::mem::take(&mut current));
            }
        } else {
            current.push(index);
        }
    }
    if current.len() >= minimum {
        runs.push(current);
    }
    runs
}

fn arc_length_parameters(points: &[Point], closed: bool) -> Vec<f64> {
    let mut running = Vec::with_capacity(points.len());
    running.push(0.0);
    let mut total = 0.0;
    for pair in points.windows(2) {
        total += (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y);
        running.push(total);
    }
    if closed && points.len() > 1 {
        let first = points[0];
        let last = points[points.len() - 1];
        total += (first.x - last.x).dhypot(first.y - last.y);
    }
    if total <= 1.0e-9 {
        vec![0.0; points.len()]
    } else {
        running.into_iter().map(|value| value / total).collect()
    }
}

fn banks_for_centerline(
    points: &[Point],
    widths: &[f64],
    closed: bool,
) -> (Vec<Point>, Vec<Point>) {
    let normals = centerline_normals(points, closed);
    let mut left = Vec::with_capacity(points.len());
    let mut right = Vec::with_capacity(points.len());
    for (index, point) in points.iter().copied().enumerate() {
        let normal = normals[index];
        let width = widths[index.min(widths.len() - 1)];
        left.push(Point::new(
            point.x + normal.x * width / 2.0,
            point.y + normal.y * width / 2.0,
        ));
        right.push(Point::new(
            point.x - normal.x * width / 2.0,
            point.y - normal.y * width / 2.0,
        ));
    }
    (left, right)
}

/// Build the variable-width polygon around a caller-supplied centerline.
#[must_use]
pub fn outline_for_centerline(points: &[Point], widths: &[f64], cuts: &[bool]) -> Vec<Point> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let (left, right) = banks_for_centerline(points, widths, false);
    if !cuts.iter().any(|cut| *cut) {
        return left.into_iter().chain(right.into_iter().rev()).collect();
    }
    let mut outline = Vec::new();
    for run in ink_runs(&cuts[..cuts.len().min(left.len())], 2) {
        if !outline.is_empty() {
            outline.push(Point::new(f64::NAN, f64::NAN));
        }
        outline.extend(run.iter().map(|index| left[*index]));
        outline.extend(run.iter().rev().map(|index| right[*index]));
    }
    outline
}

fn correct_closed_seam(samples: &mut [StrokeSample], intended: &[Point], parameters: &[f64]) {
    let span = parameters[parameters.len() - 1];
    if span <= 1.0e-9 {
        return;
    }
    let first = samples[0];
    let last_index = samples.len() - 1;
    let last = samples[last_index];
    let gap = Point::new(
        (last.point.x - intended[last_index].x) - (first.point.x - intended[0].x),
        (last.point.y - intended[last_index].y) - (first.point.y - intended[0].y),
    );
    let width_gap = last.width - first.width;
    for (index, sample) in samples.iter_mut().enumerate() {
        let factor = parameters[index] / span;
        sample.point.x -= gap.x * factor;
        sample.point.y -= gap.y * factor;
        sample.width = (sample.width - width_gap * factor).max(0.015);
    }
}

#[must_use]
pub fn synthesize_stroke(request: StrokeRequest) -> StrokeResult {
    synthesize_stroke_by(request, BandHand::ROUND)
}

/// Synthesize a straight stroke performed with `hand`.
#[must_use]
pub fn synthesize_stroke_by(request: StrokeRequest, hand: BandHand) -> StrokeResult {
    synthesize_line(request, hand, None)
}

// Fill and surface strokes have no paper scale and keep their full fade.
fn event_width(event: Option<StrokeEvent>, width: f64, short_side: Option<f64>) -> f64 {
    match event {
        Some(StrokeEvent::Catch) => 1.45,
        Some(StrokeEvent::Fade) => {
            let Some(side) = short_side else { return 0.04 };
            0.04 + 0.96 * broadness(width, side)
        }
        _ => 1.0,
    }
}

// 0 for a line up to 4 per mille of the short side, 1 from 16 on.
fn broadness(width: f64, side: f64) -> f64 {
    let t = ((width * 1000.0 / side - 4.0) / 12.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The share of a hand's catch and correction that a stroke of this width
/// keeps (I-864): on a broad line they stand out as knots.
fn hand_kick(width: f64, short_side: Option<f64>) -> f64 {
    short_side.map_or(1.0, |side| 1.0 - broadness(width, side))
}

// A catch's swell and a catch or correction's sideways kick, at that share.
fn held_event(
    event: Option<StrokeEvent>,
    kick: f64,
    natural: f64,
    short_side: Option<f64>,
) -> (f64, f64) {
    let keep = hand_kick(natural, short_side);
    let mut swell = event_width(event, natural, short_side);
    if event == Some(StrokeEvent::Catch) && keep < 1.0 {
        swell = 1.0 + (swell - 1.0) * keep;
    }
    (kick * keep, swell)
}

pub(crate) fn synthesize_line(
    request: StrokeRequest,
    hand: BandHand,
    short_side: Option<f64>,
) -> StrokeResult {
    synthesize_line_by(request, hand, short_side, true)
}

/// [`synthesize_line`], without the gesture's bow unless `bows` (I-865).
pub(crate) fn synthesize_line_by(
    request: StrokeRequest,
    hand: BandHand,
    short_side: Option<f64>,
    bows: bool,
) -> StrokeResult {
    let StrokeRequest {
        start,
        end,
        base_width,
        weight,
        seed,
        sample_count,
        wild,
        grid_step,
        support,
    } = request;
    // A stroke needs two samples; a public caller below that gets no stroke.
    if sample_count < 2 {
        return StrokeResult {
            samples: Vec::new(),
            outline: Vec::new(),
            event_count: 0,
            burr_side: 1,
            burr_opacity: 0.0,
            grid_step,
            cuts: Vec::new(),
        };
    }
    let grammar = grammar(weight);
    let delta = Point::new(end.x - start.x, end.y - start.y);
    let length = delta.x.dhypot(delta.y).max(1.0e-6);
    let direction = Point::new(delta.x / length, delta.y / length);
    let normal = Point::new(-direction.y, direction.x);
    let events = event_map(seed, grammar.event_rate, sample_count);
    let mut noise = StrokeNoise::new(seed);
    let octaves = hand.octaves(sample_count);
    let sway_width = base_width * hand.sway_share;
    let mut position = start;
    let mut velocity = Point::new(
        delta.x / (sample_count - 1) as f64,
        delta.y / (sample_count - 1) as f64,
    );
    let mut gesture_amplitude = length * grammar.gesture;
    // A long line must not bow away from what it follows.
    if let Some(side) = short_side {
        gesture_amplitude = gesture_amplitude.min(GESTURE_CAP_SHARE * side);
    }
    if wild && !grammar.periodic {
        gesture_amplitude *= WILD_GAIN;
    }
    if !bows {
        gesture_amplitude = 0.0;
    }
    let mut samples = Vec::with_capacity(sample_count);
    for index in 0..sample_count {
        let t = index as f64 / (sample_count - 1) as f64;
        let target = Point::new(start.x + delta.x * t, start.y + delta.y * t);
        if index > 0 {
            velocity.x = velocity.x * grammar.damping + (target.x - position.x) * grammar.stiffness;
            velocity.y = velocity.y * grammar.damping + (target.y - position.y) * grammar.stiffness;
            position.x += velocity.x * 0.72;
            position.y += velocity.y * 0.72;
        }
        let (energy, envelope) = if grammar.periodic {
            (machine_energy(t), machine_swell(t))
        } else {
            (
                noise.latent_energy(t, octaves),
                edge_window(t) * noise.swell(t),
            )
        };
        let mut lateral = energy * grammar.energy_lateral * sway_width * (0.18 + 0.82 * envelope);
        let event = events.get(&index).copied();
        let kick = match event {
            Some(StrokeEvent::Catch) => {
                (unit(seed, "catch-side", index as i64) * 2.0 - 1.0) * sway_width * 0.35
            }
            Some(StrokeEvent::Correction) => {
                (unit(seed, "correction-kick", index as i64) * 2.0 - 1.0) * sway_width * 0.25
            }
            Some(StrokeEvent::Fade) | None => 0.0,
        };
        let mut profile = 1.0;
        if grammar.taper != 0.0 {
            profile *= (1.0 - grammar.taper) + grammar.taper * envelope;
        }
        if grammar.bulge != 0.0 {
            profile *= 1.0 + grammar.bulge * envelope;
        }
        let natural = base_width * profile * (1.0 + grammar.energy_width * energy * 0.45);
        let (kick, swell) = held_event(event, kick, natural, short_side);
        lateral += kick;
        let mut width = (natural * swell).max(0.015);
        let mut gesture = Point::new(0.0, 0.0);
        if gesture_amplitude != 0.0 {
            let (window, lateral_gesture, longitudinal_gesture) = if grammar.periodic {
                (1.0, machine_gesture(t), 0.0)
            } else {
                (
                    edge_window(t),
                    noise.gesture_lateral(t),
                    noise.gesture_longitudinal(t),
                )
            };
            gesture.x = gesture_amplitude
                * window
                * (normal.x * lateral_gesture + direction.x * longitudinal_gesture);
            gesture.y = gesture_amplitude
                * window
                * (normal.y * lateral_gesture + direction.y * longitudinal_gesture);
        }
        let mut point = Point::new(
            position.x + normal.x * lateral + gesture.x,
            position.y + normal.y * lateral + gesture.y,
        );
        let mut residual = 0.0;
        if grid_step > 0.0 {
            let quantized = Point::new(quantize(point.x, grid_step), quantize(point.y, grid_step));
            residual = (point.x - quantized.x).dhypot(point.y - quantized.y);
            point = quantized;
        }
        if grammar.width_steps > 0 {
            width = quantize(width, base_width / f64::from(grammar.width_steps)).max(0.015);
        }
        samples.push(StrokeSample {
            t,
            point,
            width,
            energy,
            lateral,
            event,
            residual,
        });
    }
    samples[0].point = start;
    samples[0].lateral = 0.0;
    samples[0].event = None;
    samples[0].residual = 0.0;
    samples[sample_count - 1].point = end;
    samples[sample_count - 1].lateral = 0.0;
    samples[sample_count - 1].event = None;
    samples[sample_count - 1].residual = 0.0;

    let widths: Vec<f64> = samples.iter().map(|sample| sample.width).collect();
    let (widths, cuts) = support_response(&widths, weight, seed, support);
    for (sample, width) in samples.iter_mut().zip(&widths) {
        sample.width = *width;
    }
    let mut outline = Vec::new();
    if cuts.iter().any(|cut| *cut) {
        for run in ink_runs(&cuts, 2) {
            if !outline.is_empty() {
                outline.push(Point::new(f64::NAN, f64::NAN));
            }
            outline.extend(run.iter().map(|index| {
                let sample = samples[*index];
                Point::new(
                    sample.point.x + normal.x * sample.width / 2.0,
                    sample.point.y + normal.y * sample.width / 2.0,
                )
            }));
            outline.extend(run.iter().rev().map(|index| {
                let sample = samples[*index];
                Point::new(
                    sample.point.x - normal.x * sample.width / 2.0,
                    sample.point.y - normal.y * sample.width / 2.0,
                )
            }));
        }
    } else {
        outline.extend(samples.iter().map(|sample| {
            Point::new(
                sample.point.x + normal.x * sample.width / 2.0,
                sample.point.y + normal.y * sample.width / 2.0,
            )
        }));
        outline.extend(samples.iter().rev().map(|sample| {
            Point::new(
                sample.point.x - normal.x * sample.width / 2.0,
                sample.point.y - normal.y * sample.width / 2.0,
            )
        }));
    }
    let burr_side = if unit(seed, "burr-side", 0) < 0.5 {
        -1
    } else {
        1
    };
    let slow_energy =
        samples.iter().map(|sample| sample.energy).sum::<f64>() / samples.len() as f64;
    let burr_opacity =
        (0.15 + 0.12 * (1.0 - slow_energy) + 0.08 * unit(seed, "burr-ink", 0)).min(0.35);
    StrokeResult {
        samples,
        outline,
        event_count: events.len(),
        burr_side,
        burr_opacity,
        grid_step,
        cuts,
    }
}

/// Pass widths over which an oil fill pass draws its latent energy. A pass
/// shorter than this meets only part of the wave, so the noise follows the
/// brush's size rather than the pass's own length (render engine 79).
const OIL_FILL_NOISE_SPAN: f64 = 8.0;

/// Synthesize one performed stroke along an arbitrary intended centerline.
#[must_use]
pub fn synthesize_contour(request: ContourStrokeRequest<'_>) -> ContourStrokeResult {
    synthesize_contour_by(request, BandHand::ROUND, None)
}

/// Synthesize one performed stroke along a centerline with `hand`.
#[must_use]
pub(crate) fn synthesize_contour_by(
    request: ContourStrokeRequest<'_>,
    hand: BandHand,
    short_side: Option<f64>,
) -> ContourStrokeResult {
    let ContourStrokeRequest {
        centerline,
        base_width,
        weight,
        seed,
        closed,
        anchors,
        grid_step,
        wild,
        support,
        terminal,
    } = request;
    // A contour needs a point; a public caller without one gets no stroke.
    if centerline.is_empty() {
        return ContourStrokeResult {
            samples: Vec::new(),
            left: Vec::new(),
            right: Vec::new(),
            event_count: 0,
            burr_side: 1,
            burr_opacity: 0.0,
            closed,
            grid_step: 0.0,
        };
    }
    let grammar = grammar(weight);
    if centerline.len() < 2 {
        let sample = StrokeSample {
            t: 0.0,
            point: centerline[0],
            width: base_width,
            energy: 0.0,
            lateral: 0.0,
            event: None,
            residual: 0.0,
        };
        return ContourStrokeResult {
            samples: vec![sample],
            left: centerline.to_vec(),
            right: centerline.to_vec(),
            event_count: 0,
            burr_side: 1,
            burr_opacity: 0.0,
            closed,
            grid_step: 0.0,
        };
    }

    let count = centerline.len();
    let normals = centerline_normals(centerline, closed);
    let parameters = arc_length_parameters(centerline, closed);
    // An oil fill pass is one of many laid side by side as an area of paint,
    // where a single-sample hand event pinches the pass into an X or kicks it
    // into a zigzag; oil lines and outlines keep their events.
    let events = if terminal == StrokeTerminal::Loaded && weight == Weight::OilPaint {
        BTreeMap::new()
    } else {
        event_map(seed, grammar.event_rate, count)
    };
    let mut noise = StrokeNoise::new(seed);
    let octaves = hand.octaves(count);
    let sway_width = base_width * hand.sway_share;
    // A short oil fill pass would pack every octave of the wave into a few
    // samples; widened threefold, its marks turned into a jagged line.
    let noise_scale = if terminal == StrokeTerminal::Loaded && weight == Weight::OilPaint {
        let length = centerline
            .windows(2)
            .map(|pair| (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y))
            .sum::<f64>();
        (length / (OIL_FILL_NOISE_SPAN * base_width)).min(1.0)
    } else {
        1.0
    };
    let mut gesture_amplitude = 0.0;
    if wild && !grammar.periodic {
        let total_length = centerline
            .windows(2)
            .map(|pair| (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y))
            .sum::<f64>()
            .max(1.0e-6);
        let size = if closed {
            total_length / std::f64::consts::TAU
        } else {
            total_length
        };
        gesture_amplitude = size * grammar.gesture * WILD_GAIN;
    }
    let mut gestures = vec![0.0; count];
    if gesture_amplitude != 0.0 {
        gestures = parameters
            .iter()
            .map(|t| noise.gesture_lateral(*t))
            .collect();
        if closed {
            let mean = gestures.iter().sum::<f64>() / count as f64;
            for gesture in &mut gestures {
                *gesture -= mean;
            }
        }
    }

    let mut position = centerline[0];
    let mut velocity = Point::new(0.0, 0.0);
    let mut samples = Vec::with_capacity(count);
    for (index, target) in centerline.iter().copied().enumerate() {
        let t = parameters[index];
        if index > 0 {
            let previous = centerline[index - 1];
            let step = Point::new(target.x - previous.x, target.y - previous.y);
            velocity.x =
                velocity.x * grammar.damping + (target.x - position.x - step.x) * grammar.stiffness;
            velocity.y =
                velocity.y * grammar.damping + (target.y - position.y - step.y) * grammar.stiffness;
            position.x += step.x + velocity.x * 0.72;
            position.y += step.y + velocity.y * 0.72;
        }
        let (energy, envelope) = if grammar.periodic {
            (
                machine_energy(t),
                if closed { 1.0 } else { machine_swell(t) },
            )
        } else if closed {
            (
                noise.latent_energy(t * noise_scale, octaves),
                noise.swell(t),
            )
        } else {
            (
                noise.latent_energy(t * noise_scale, octaves),
                edge_window(t) * noise.swell(t),
            )
        };
        let mut lateral = energy * grammar.energy_lateral * sway_width * (0.18 + 0.82 * envelope);
        let mut event = events.get(&index).copied();
        let kick = match event {
            Some(StrokeEvent::Catch) => {
                (unit(seed, "catch-side", index as i64) * 2.0 - 1.0) * sway_width * 0.35
            }
            Some(StrokeEvent::Correction) => {
                (unit(seed, "correction-kick", index as i64) * 2.0 - 1.0) * sway_width * 0.25
            }
            Some(StrokeEvent::Fade) | None => 0.0,
        };
        let mut profile = 1.0;
        if terminal == StrokeTerminal::Loaded && !grammar.periodic {
            profile = loaded_profile(t);
        } else {
            if grammar.taper != 0.0 {
                profile *= (1.0 - grammar.taper) + grammar.taper * envelope;
            }
            if grammar.bulge != 0.0 {
                profile *= 1.0 + grammar.bulge * envelope;
            }
        }
        let natural = base_width * profile * (1.0 + grammar.energy_width * energy * 0.45);
        let (kick, swell) = held_event(event, kick, natural, short_side);
        lateral += kick;
        let mut width = (natural * swell).max(0.015);
        let mut gesture = 0.0;
        if gesture_amplitude != 0.0 {
            let mut window = if closed { 1.0 } else { edge_window(t) };
            if !anchors.is_empty() {
                let distance = anchors
                    .iter()
                    .map(|anchor| index.abs_diff(*anchor))
                    .min()
                    .expect("anchors are nonempty");
                window *= (distance as f64 / 12.0).min(1.0);
            }
            gesture = gesture_amplitude * window * gestures[index];
        }
        let normal = normals[index];
        let mut point = Point::new(
            position.x + normal.x * (lateral + gesture),
            position.y + normal.y * (lateral + gesture),
        );
        let mut residual = 0.0;
        if grid_step > 0.0 {
            let quantized = Point::new(quantize(point.x, grid_step), quantize(point.y, grid_step));
            residual = (point.x - quantized.x).dhypot(point.y - quantized.y);
            point = quantized;
        }
        if grammar.width_steps > 0 {
            width = quantize(width, base_width / f64::from(grammar.width_steps)).max(0.015);
        }
        if anchors.contains(&index) {
            point = target;
            lateral = 0.0;
            event = None;
            position = target;
            residual = 0.0;
        }
        samples.push(StrokeSample {
            t,
            point,
            width,
            energy,
            lateral,
            event,
            residual,
        });
    }

    if !closed {
        samples[0].point = centerline[0];
        samples[0].lateral = 0.0;
        samples[0].event = None;
        samples[0].residual = 0.0;
        samples[count - 1].point = centerline[count - 1];
        samples[count - 1].lateral = 0.0;
        samples[count - 1].event = None;
        samples[count - 1].residual = 0.0;
    } else if anchors.is_empty() && count > 2 {
        correct_closed_seam(&mut samples, centerline, &parameters);
    }

    let widths: Vec<f64> = samples.iter().map(|sample| sample.width).collect();
    let (widths, cuts) = support_response(&widths, weight, seed, support);
    for (sample, width) in samples.iter_mut().zip(&widths) {
        sample.width = *width;
    }
    let performed: Vec<Point> = samples.iter().map(|sample| sample.point).collect();
    let (mut left, mut right) = banks_for_centerline(&performed, &widths, closed);
    if !closed && cuts.iter().any(|cut| *cut) {
        for ((left, right), cut) in left.iter_mut().zip(&mut right).zip(cuts) {
            if cut {
                *left = Point::new(f64::NAN, f64::NAN);
                *right = Point::new(f64::NAN, f64::NAN);
            }
        }
    }
    let burr_side = if unit(seed, "burr-side", 0) < 0.5 {
        -1
    } else {
        1
    };
    let slow_energy =
        samples.iter().map(|sample| sample.energy).sum::<f64>() / samples.len() as f64;
    let burr_opacity =
        (0.15 + 0.12 * (1.0 - slow_energy) + 0.08 * unit(seed, "burr-ink", 0)).min(0.35);
    ContourStrokeResult {
        samples,
        left,
        right,
        event_count: events.len(),
        burr_side,
        burr_opacity,
        closed,
        grid_step,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_recovers_monotonically_in_short_side_units() {
        let fade = |width, side| event_width(Some(StrokeEvent::Fade), width, Some(side));
        assert_eq!(fade(4.0, 1000.0), 0.04);
        assert_eq!(fade(16.0, 1000.0), 1.0);
        for i in 1..=200 {
            let w = f64::from(i) / 10.0;
            assert!(fade(w, 1000.0) >= fade(w - 0.1, 1000.0));
            assert_eq!(fade(w, 1000.0), fade(w * 2.0, 2000.0));
        }
    }

    #[test]
    fn long_lines_limit_the_gesture_before_adding_fine_sway() {
        use crate::types::CanvasSize;
        for (w, h) in [(1000., 1000.), (800., 1200.), (1200., 800.)] {
            let side = CanvasSize::new(w, h).unit();
            for weight in [Weight::Gouache, Weight::Watercolor, Weight::Chalk] {
                let line = StrokeRequest {
                    start: Point::new(0., 0.),
                    end: Point::new(0.9 * w, 0.),
                    weight,
                    seed: 431,
                    base_width: 5.,
                    sample_count: 101,
                    wild: false,
                    grid_step: 0.,
                    support: crate::support::DEFAULT_SUPPORT,
                };
                let mut noise = StrokeNoise::new(line.seed);
                let result = synthesize_line(line, BandHand::ROUND, Some(side));
                for s in result.samples {
                    let bow = s.point.y - s.lateral;
                    let expected = 0.02 * side * edge_window(s.t) * noise.gesture_lateral(s.t);
                    assert!((bow - expected).abs() < 1e-9);
                    assert!(bow.abs() <= 0.02 * side);
                }
            }
        }
    }

    #[test]
    fn wide_lines_and_contours_keep_their_width_at_fades() {
        let points: Vec<_> = (0..101)
            .map(|i| Point::new(f64::from(i) * 10.0, 0.0))
            .collect();
        let weight = Weight::BrushThick;
        let seed = (0..1000)
            .find(|&seed| {
                event_map(seed, grammar(weight).event_rate, points.len())
                    .values()
                    .any(|event| *event == StrokeEvent::Fade)
            })
            .unwrap();
        let line = StrokeRequest {
            start: points[0],
            // Stay below the gesture limit to isolate the width at fades.
            end: points[15],
            base_width: 60.0,
            weight,
            seed,
            sample_count: points.len(),
            wild: false,
            grid_step: 0.0,
            support: crate::support::DEFAULT_SUPPORT,
        };
        let contour = ContourStrokeRequest {
            centerline: &points,
            base_width: line.base_width,
            weight,
            seed,
            closed: false,
            anchors: &BTreeSet::new(),
            grid_step: 0.0,
            wild: false,
            support: line.support,
            terminal: StrokeTerminal::Taper,
        };
        let hand = BandHand::ROUND;
        let thin = StrokeRequest {
            base_width: 1.0,
            ..line
        };
        assert_eq!(
            synthesize_line(thin, hand, Some(1000.0)),
            synthesize_stroke(thin)
        );
        // Fills use loaded ends, surfaces use tapered ends. Both keep
        // the original 4% width even for a broad pass.
        let fill = ContourStrokeRequest {
            terminal: StrokeTerminal::Loaded,
            ..contour
        };
        for pass in [fill, contour] {
            let full_fade = synthesize_contour_by(pass, hand, Some(100_000.0));
            let original = synthesize_contour(pass);
            assert_eq!(original, full_fade);
        }
        for (marks, original) in [
            (
                synthesize_line(line, hand, Some(1000.0)).samples,
                synthesize_stroke(line).samples,
            ),
            (
                synthesize_contour_by(contour, hand, Some(1000.0)).samples,
                synthesize_contour(contour).samples,
            ),
            (
                synthesize_contour_by(fill, hand, Some(1000.0)).samples,
                synthesize_contour(fill).samples,
            ),
        ] {
            let mut fades = 0;
            for (i, sample) in marks.iter().enumerate() {
                if sample.event == Some(StrokeEvent::Fade) {
                    fades += 1;
                    // The paper response multiplies both widths after the fade.
                    assert!((original[i].width / sample.width - 0.04).abs() < 1e-14);
                    assert!(sample.width > 0.7 * marks[i - 1].width.min(marks[i + 1].width));
                } else if !matches!(
                    sample.event,
                    Some(StrokeEvent::Catch | StrokeEvent::Correction)
                ) {
                    assert_eq!(*sample, original[i]);
                }
            }
            assert!(fades > 0);
        }
    }

    #[test]
    fn a_broad_line_and_ring_have_no_catch_or_correction() {
        let points: Vec<_> = (0..101).map(|i| Point::new(f64::from(i), 0.0)).collect();
        let circle: Vec<_> = (0..101)
            .map(|i| {
                let (s, c) = (std::f64::consts::TAU * f64::from(i) / 101.0).dsin_cos();
                Point::new(300. * c, 300. * s)
            })
            .collect();
        let weight = Weight::Pen;
        // Quantized widths would hide the 1.45 of a catch.
        assert_eq!(grammar(weight).width_steps, 0);
        let has = |seed, kind| {
            event_map(seed, grammar(weight).event_rate, points.len())
                .values()
                .any(|event| *event == kind)
        };
        let seed = (0..10_000)
            .find(|&seed| has(seed, StrokeEvent::Catch) && has(seed, StrokeEvent::Correction))
            .unwrap();
        let line = |width: f64, side| {
            let request = StrokeRequest {
                start: points[0],
                end: points[100],
                base_width: width,
                weight,
                seed,
                sample_count: points.len(),
                wild: false,
                grid_step: 0.,
                support: crate::support::DEFAULT_SUPPORT,
            };
            synthesize_line(request, BandHand::ROUND, side).samples
        };
        // An anchor keeps the seam's correction off the widths compared here.
        let anchors = BTreeSet::from([0]);
        let ring = |width: f64, side| {
            let request = ContourStrokeRequest {
                centerline: &circle,
                base_width: width,
                weight,
                seed,
                closed: true,
                anchors: &anchors,
                grid_step: 0.,
                wild: false,
                support: crate::support::DEFAULT_SUPPORT,
                terminal: StrokeTerminal::Taper,
            };
            synthesize_contour_by(request, BandHand::ROUND, side).samples
        };
        // A short side of 1000: widths are per mille of it.
        for marks in [
            &line as &dyn Fn(f64, Option<f64>) -> Vec<StrokeSample>,
            &ring,
        ] {
            // 40 per mille keeps neither kick nor swell; 2 per mille keeps both.
            let (broad, as_before) = (marks(40., Some(1000.)), marks(40., None));
            let (thin, thin_before) = (marks(2., Some(1000.)), marks(2., None));
            let mut held = [0, 0];
            for (i, sample) in broad.iter().enumerate().take(100).skip(1) {
                assert_eq!(thin[i].lateral, thin_before[i].lateral);
                let old = &as_before[i];
                // What the sway alone gives, from the thin line's kickless samples.
                let sway = sample.lateral / 40.;
                match sample.event {
                    Some(StrokeEvent::Catch) => {
                        held[0] += 1;
                        assert!((old.width / sample.width - 1.45).abs() < 1e-12);
                        assert!((old.lateral / 40. - sway).abs() > 1e-6);
                        assert!((thin[i].width - thin_before[i].width).abs() < 1e-12);
                    }
                    Some(StrokeEvent::Correction) => {
                        held[1] += 1;
                        assert_eq!(old.width, sample.width);
                        assert!((old.lateral / 40. - sway).abs() > 1e-6);
                    }
                    Some(StrokeEvent::Fade) => {}
                    None => assert_eq!(old.lateral, sample.lateral),
                }
                if matches!(
                    sample.event,
                    Some(StrokeEvent::Catch | StrokeEvent::Correction)
                ) {
                    assert!((thin[i].lateral / 2. - old.lateral / 40.).abs() < 1e-9);
                    assert!(sway.abs() <= grammar(weight).energy_lateral * 1.5);
                }
            }
            assert!(held[0] > 0 && held[1] > 0, "{held:?}");
        }
    }

    #[test]
    fn a_band_hand_keeps_the_octaves_its_samples_can_draw() {
        let smooth = BandHand {
            sway_share: 1.0,
            smooth: true,
        };
        assert_eq!(smooth.octaves(3), 1);
        assert_eq!(smooth.octaves(17), 2);
        assert_eq!(smooth.octaves(39), 3);
        assert_eq!(smooth.octaves(129), 5);
        assert_eq!(smooth.octaves(257), ENERGY_OCTAVES);
        assert_eq!(BandHand::ROUND.octaves(17), ENERGY_OCTAVES);
    }
}
