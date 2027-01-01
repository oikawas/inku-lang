//! Pure point and scalar geometry used by the render core.

use std::collections::BTreeSet;

use inku_score::math::DetFloat;

use crate::determinism::{hash_to_unit, periodic_value_noise_1d, value_noise_1d, wave_phase};
use crate::types::{
    CRESCENT_REFERENCE_CUBICS, CanvasSize, Dimension, Frequency, Point, Quality, Seed, Variation,
    crescent_transform_point,
};

pub const SEGMENT_TARGET_RATIO: f64 = 0.01;

// Keep the paper scale in local coordinates for all passes over one mark.
// A repeated object also excludes all the marks inside it.
thread_local! {
    static PAPER: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}
pub(crate) struct SwayScope(Option<f64>);
impl SwayScope {
    pub(crate) fn enter(
        unit: f64,
        transform: crate::affine::AffineTransform,
        single: bool,
    ) -> Self {
        let scale = transform.a.dhypot(transform.b);
        let paper = if single && scale > 0. && PAPER.get() != Some(0.) {
            unit / scale
        } else {
            0.
        };
        Self(PAPER.replace(Some(paper)))
    }
}
impl Drop for SwayScope {
    fn drop(&mut self) {
        PAPER.set(self.0);
    }
}

#[derive(Clone, Copy)]
struct Small {
    ratio: f64,
    wave: f64,
}
fn small((w, h): (f64, f64)) -> Option<Small> {
    let paper = PAPER.get()?;
    let short = w.min(h);
    let limit = 0.03 * paper;
    let eps = 1e-12 * paper;
    (short > 0. && short + eps < limit && w.max(h) <= 3. * short + eps).then(|| Small {
        ratio: short / limit,
        wave: 0.016 * paper,
    })
}
pub const SEGMENT_COUNT_MIN: usize = 32;
pub const SEGMENT_COUNT_MAX: usize = 200;
pub const STROKE_SAMPLE_TARGET_RATIO: f64 = 1.0 / 49.0;
pub const STROKE_SAMPLE_MIN: usize = 17;
/// A long stroke keeps its sample spacing up to 257 samples (render engine 88; 129 before).
pub const STROKE_SAMPLE_MAX: usize = 257;
/// Stroke events and paper responses arrive at their tool's rate per this many
/// samples (about 0.8 of the short side), not per stroke (render engine 88).
pub(crate) const IRREGULARITY_REFERENCE_SAMPLES: f64 = 40.0;

pub(crate) fn frequency_cycles(frequency: Frequency) -> f64 {
    match frequency {
        Frequency::Slow => 2.0,
        Frequency::Medium => 6.0,
        Frequency::High => 14.0,
    }
}

fn distance(a: Point, b: Point) -> f64 {
    (b.x - a.x).dhypot(b.y - a.y)
}

/// Ramanujan's second approximation of an ellipse perimeter.
#[must_use]
pub fn ellipse_perimeter(rx: f64, ry: f64) -> f64 {
    let (a, b) = (rx.abs(), ry.abs());
    if a + b <= 0.0 {
        return 0.0;
    }
    let h = ((a - b) / (a + b)).powi(2);
    std::f64::consts::PI * (a + b) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()))
}

/// Segment count with Python-compatible ties-to-even rounding.
#[must_use]
pub fn segment_count(path_length_px: f64, canvas: CanvasSize) -> usize {
    let target = canvas.unit() * SEGMENT_TARGET_RATIO;
    if target <= 0.0 {
        return SEGMENT_COUNT_MIN;
    }
    (path_length_px / target)
        .round_ties_even()
        .clamp(SEGMENT_COUNT_MIN as f64, SEGMENT_COUNT_MAX as f64) as usize
}

/// Hand-stroke sample count with Python-compatible ties-to-even rounding.
#[must_use]
pub fn stroke_sample_count(length_px: f64, canvas: CanvasSize) -> usize {
    let target = canvas.unit() * STROKE_SAMPLE_TARGET_RATIO;
    if target <= 0.0 {
        return STROKE_SAMPLE_MIN;
    }
    (length_px / target)
        .round_ties_even()
        .clamp(STROKE_SAMPLE_MIN as f64, STROKE_SAMPLE_MAX as f64) as usize
}

#[must_use]
pub fn sample_offset(
    t: f64,
    variation: &Variation,
    seed: Seed,
    segment: usize,
    amplitude: f64,
) -> f64 {
    let frequency = frequency_cycles(variation.frequency);
    match variation.quality {
        Quality::Wave => {
            (t * std::f64::consts::TAU * frequency + wave_phase(seed)).dsin() * amplitude
        }
        Quality::Perlin => value_noise_1d(t * frequency, seed) * amplitude,
        Quality::Pink => {
            (value_noise_1d(t * frequency, seed) * amplitude
                + value_noise_1d(t * frequency * 2.0, seed ^ 0x9E37) * amplitude * 0.5)
                / 1.5
        }
        Quality::White => hash_to_unit(segment as i64, seed) * amplitude,
        Quality::None => 0.0,
    }
}

/// The share of an open stroke, at each end, over which its variation settles:
/// the 0.16 over which a hand stroke tapers (`stroke.rs`), or half a wave when
/// the wave is shorter.
fn settle_span(variation: &Variation) -> f64 {
    (0.5 / frequency_cycles(variation.frequency)).min(0.16)
}

/// Raised-cosine weight: 0 at both ends, 1 from `span` inwards.
fn settle(t: f64, span: f64) -> f64 {
    let edge = t.min(1.0 - t);
    if edge >= span {
        1.0
    } else {
        0.5 * (1.0 - (std::f64::consts::PI * edge / span).dcos())
    }
}

/// A polygon edge's varied centerline. The variation keeps its full size up to
/// the corners, which the contour stroke anchors and continues through.
#[must_use]
pub fn line_with_variation(
    start: Point,
    end: Point,
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
    canvas: CanvasSize,
) -> Vec<Point> {
    varied_line(
        start,
        end,
        variation,
        seed,
        amplitude,
        canvas,
        LineSway::Edge(None),
    )
}

/// An open line's varied centerline. Its ends stay where the Score put them,
/// and the variation settles to nothing towards both: the seeded wave phase
/// and the noise are rarely zero at the ends, and a pinned end otherwise made
/// the first and last segment jump sideways, a thin straight whisker on a
/// tapered brush (render engine 76).
#[must_use]
pub fn open_line_with_variation(
    start: Point,
    end: Point,
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
    canvas: CanvasSize,
) -> Vec<Point> {
    let span = settle_span(variation);
    varied_line(
        start,
        end,
        variation,
        seed,
        amplitude,
        canvas,
        LineSway::Open(span),
    )
}

/// A free line's varied centerline (I-715). Each inner point moves along the
/// path's normal, or along the one axis the variation names, by the open
/// line's offset at its share of the path's length, and the variation
/// settles to nothing towards both ends, which stay where they are.
#[must_use]
pub fn open_path_with_variation(
    points: &[Point],
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
) -> Vec<Point> {
    let mut lengths = Vec::with_capacity(points.len());
    let mut total = 0.0;
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            total += distance(points[index - 1], *point);
        }
        lengths.push(total);
    }
    if points.len() < 3 || total < 1.0e-6 {
        return points.to_vec();
    }
    let axis_x = variation.dimensions.contains(&Dimension::PositionX);
    let axis_y = variation.dimensions.contains(&Dimension::PositionY);
    let span = settle_span(variation);
    let last = points.len() - 1;
    let mut varied = Vec::with_capacity(points.len());
    varied.push(points[0]);
    for index in 1..last {
        let t = lengths[index] / total;
        let offset = sample_offset(t, variation, seed, index, amplitude) * settle(t, span);
        let point = points[index];
        varied.push(if axis_x && !axis_y {
            Point::new(point.x + offset, point.y)
        } else if axis_y && !axis_x {
            Point::new(point.x, point.y + offset)
        } else {
            let tangent = Point::new(
                points[index + 1].x - points[index - 1].x,
                points[index + 1].y - points[index - 1].y,
            );
            let length = tangent.x.dhypot(tangent.y);
            if length < 1.0e-12 {
                point
            } else {
                Point::new(
                    point.x - offset * tangent.y / length,
                    point.y + offset * tangent.x / length,
                )
            }
        });
    }
    varied.push(points[last]);
    varied
}

enum LineSway {
    Open(f64),
    Edge(Option<Small>),
    Triangle(Small),
}

fn varied_line(
    start: Point,
    end: Point,
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
    canvas: CanvasSize,
    sway: LineSway,
) -> Vec<Point> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length = dx.dhypot(dy);
    if length < 1.0e-6 {
        return vec![start, end];
    }
    let (settle_within, small) = match sway {
        LineSway::Open(span) => (Some(span), None),
        LineSway::Edge(s) => (None, s),
        // Full offsets next to a fixed sharp tip can reverse the two sides.
        LineSway::Triangle(s) => (Some(0.16), Some(s)),
    };
    let cycles = frequency_cycles(variation.frequency);
    let limited = small.map(|s| (length / s.wave).clamp(1., cycles));
    let perpendicular = Point::new(-dy / length, dx / length);
    let axis_x = variation.dimensions.contains(&Dimension::PositionX);
    let axis_y = variation.dimensions.contains(&Dimension::PositionY);
    let segments = segment_count(length, canvas);
    let mut points = Vec::with_capacity(segments + 1);
    points.push(start);
    for index in 1..segments {
        let t = index as f64 / segments as f64;
        let mut point = Point::new(start.x + t * dx, start.y + t * dy);
        let at = limited.map_or(t, |n| t * n / cycles);
        let mut offset = sample_offset(at, variation, seed, index, amplitude);
        if let Some(span) = settle_within {
            offset *= settle(t, span);
        }
        if axis_x && !axis_y {
            point.x += offset;
        } else if axis_y && !axis_x {
            point.y += offset;
        } else {
            point.x += offset * perpendicular.x;
            point.y += offset * perpendicular.y;
        }
        points.push(point);
    }
    points.push(end);
    points
}

#[must_use]
pub fn sample_offset_periodic(
    t: f64,
    variation: &Variation,
    seed: Seed,
    segment: usize,
    amplitude: f64,
) -> f64 {
    periodic(
        t,
        variation,
        seed,
        segment,
        amplitude,
        frequency_cycles(variation.frequency),
    )
}

fn periodic(
    t: f64,
    variation: &Variation,
    seed: Seed,
    segment: usize,
    amplitude: f64,
    frequency: f64,
) -> f64 {
    match variation.quality {
        Quality::Wave => {
            (t * std::f64::consts::TAU * frequency + wave_phase(seed)).dsin() * amplitude
        }
        Quality::Perlin => {
            let period = frequency.round_ties_even().max(1.0) as i64;
            periodic_value_noise_1d(t * frequency, seed, period) * amplitude
        }
        Quality::White => hash_to_unit(segment as i64, seed) * amplitude,
        Quality::None | Quality::Pink => 0.0,
    }
}

#[must_use]
pub fn offset_contour_point(
    point: Point,
    offset: f64,
    center: Point,
    axis_x: bool,
    axis_y: bool,
) -> Point {
    if axis_x && !axis_y {
        return Point::new(point.x + offset, point.y);
    }
    if axis_y && !axis_x {
        return Point::new(point.x, point.y + offset);
    }
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    let norm = dx.dhypot(dy);
    if norm <= 1.0e-6 {
        return point;
    }
    Point::new(point.x + offset * dx / norm, point.y + offset * dy / norm)
}

#[must_use]
pub fn closed_contour_with_variation(
    points: &[Point],
    center: Point,
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
) -> Vec<Point> {
    varied_round(points, center, variation, seed, amplitude, extent(points))
}

// Walk the perimeter in arc length and displace along the outward normal.
pub(crate) fn varied_outline(
    points: &[Point],
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
) -> Vec<Point> {
    let n = points.len();
    let size = crate::edges::outline_sides(points);
    let small = small(size);
    let (amplitude, bend) = limited_amplitude(points, variation, amplitude, small);
    let cap = small.map_or(SWAY_CAP_SHARE, |s| 0.05 + (SWAY_CAP_SHARE - 0.05) * s.ratio) * size.0;
    let length = crate::mark_paths::measured_path_length(points, true);
    let area = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - a.y * b.x)
        .sum::<f64>();
    let outward = if area < 0. { -1. } else { 1. };
    let cycles = frequency_cycles(variation.frequency);
    let cycles = small.map_or(cycles, |s| {
        (length / s.wave).round_ties_even().clamp(2., cycles)
    });
    let mut along = 0.;
    let mut varied = Vec::with_capacity(n);
    for (k, p) in points.iter().enumerate() {
        let a = points[(k + n - 1) % n];
        let b = points[(k + 1) % n];
        let d = periodic(
            along / length.max(1e-9),
            variation,
            seed,
            k,
            amplitude.min(cap),
            cycles,
        );
        let scale = outward * d / distance(a, b).max(1e-9);
        varied.push(Point::new(
            p.x + (b.y - a.y) * scale,
            p.y - (b.x - a.x) * scale,
        ));
        along += distance(*p, b);
    }
    bend_whole(points, varied, variation, seed, bend)
}

// A sampled circle may miss a diameter. Use the stated size at the 3% boundary.
pub(crate) fn varied_round(
    points: &[Point],
    center: Point,
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
    size: (f64, f64),
) -> Vec<Point> {
    let axis_x = variation.dimensions.contains(&Dimension::PositionX);
    let axis_y = variation.dimensions.contains(&Dimension::PositionY);
    let count = points.len();
    let small = small(size);
    let (amplitude, bend) = limited_amplitude(points, variation, amplitude, small);
    let mut cycles = frequency_cycles(variation.frequency);
    if let Some(s) = small {
        let length: f64 = (0..count)
            .map(|i| distance(points[i], points[(i + 1) % count]))
            .sum();
        cycles = (length / s.wave).round_ties_even().clamp(2., cycles);
    }
    let varied: Vec<Point> = points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let offset = periodic(
                index as f64 / count as f64,
                variation,
                seed,
                index,
                amplitude,
                cycles,
            );
            offset_contour_point(*point, offset, center, axis_x, axis_y)
        })
        .collect();
    bend_whole(points, varied, variation, seed, bend)
}

/// The largest share of a closed shape's short side that its two sides may sway
/// against each other.
const SWAY_CAP_SHARE: f64 = 0.15;

fn limited_amplitude(
    points: &[Point],
    variation: &Variation,
    amplitude: f64,
    small: Option<Small>,
) -> (f64, f64) {
    let (local, bend) = split_amplitude(points, variation, amplitude);
    let Some(s) = small else { return (local, bend) };
    let (w, h) = extent(points);
    let cap = (0.05 + (SWAY_CAP_SHARE - 0.05) * s.ratio) * w.min(h);
    (local.min(cap), bend * s.ratio)
}

/// How much of a closed shape's sway its two sides may do
/// against each other, and how much bends the shape as a whole.
fn split_amplitude(points: &[Point], variation: &Variation, amplitude: f64) -> (f64, f64) {
    let (w, h) = extent(points);
    let (axis_x, axis_y) = (
        variation.dimensions.contains(&Dimension::PositionX),
        variation.dimensions.contains(&Dimension::PositionY),
    );
    // A sway along the length alone leaves the width as it is.
    if axis_x != axis_y && axis_x == (w > h) {
        return (amplitude, 0.0);
    }
    let cap = SWAY_CAP_SHARE * w.min(h);
    if amplitude <= cap {
        return (amplitude, 0.0);
    }
    let line = amplitude * w.max(h) / (2.0 * (w + h));
    (cap, line * (1.0 - cap / amplitude))
}

fn extent(points: &[Point]) -> (f64, f64) {
    let f = |g: fn(&Point) -> f64| {
        let v = points.iter().map(g);
        v.clone().fold(f64::MIN, f64::max) - v.fold(f64::MAX, f64::min)
    };
    (f(|p| p.x), f(|p| p.y))
}

fn bend_whole(
    base: &[Point],
    mut varied: Vec<Point>,
    variation: &Variation,
    seed: Seed,
    bend: f64,
) -> Vec<Point> {
    if bend <= 0.0 {
        return varied;
    }
    let (w, h) = extent(base);
    let tall = h > w;
    let at = |p: &Point| if tall { p.y } else { p.x };
    let low = base.iter().map(at).fold(f64::MAX, f64::min);
    let length = w.max(h);
    let span = settle_span(variation);
    for (point, from) in varied.iter_mut().zip(base) {
        let t = ((at(from) - low) / length).clamp(0.0, 1.0);
        let offset =
            sample_offset(t, variation, seed ^ 0x5eed, (t * 97.0) as usize, bend) * settle(t, span);
        if tall {
            point.x += offset;
        } else {
            point.y += offset;
        }
    }
    varied
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnchoredContour {
    pub points: Vec<Point>,
    pub anchors: BTreeSet<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcGeometry {
    pub center: Point,
    pub radius: f64,
    pub start_degrees: f64,
    pub end_degrees: f64,
}

#[must_use]
pub fn edge_contour_with_anchors(
    corners: &[Point],
    variation: Option<&Variation>,
    seed: Seed,
    amplitude: f64,
    canvas: CanvasSize,
) -> AnchoredContour {
    let mut points = Vec::new();
    let mut anchors = BTreeSet::new();
    let small = small(extent(corners));
    let (amplitude, bend) = variation.map_or((amplitude, 0.0), |variation| {
        limited_amplitude(corners, variation, amplitude, small)
    });
    let mut base = Vec::new();
    for index in 0..corners.len() {
        let start = corners[index];
        let end = corners[(index + 1) % corners.len()];
        anchors.insert(points.len());
        let edge = if let Some(variation) = variation {
            varied_line(
                start,
                end,
                variation,
                seed + (index as Seed + 1) * 7_919,
                amplitude,
                canvas,
                match small {
                    Some(s) if corners.len() == 3 => LineSway::Triangle(s),
                    _ => LineSway::Edge(small),
                },
            )
        } else {
            let segments = stroke_sample_count(distance(start, end), canvas);
            (0..=segments)
                .map(|step| {
                    let t = step as f64 / segments as f64;
                    Point::new(
                        start.x + (end.x - start.x) * t,
                        start.y + (end.y - start.y) * t,
                    )
                })
                .collect()
        };
        let n = edge.len().saturating_sub(1);
        if bend > 0.0 {
            for step in 0..n {
                let t = step as f64 / n as f64;
                base.push(Point::new(
                    start.x + (end.x - start.x) * t,
                    start.y + (end.y - start.y) * t,
                ));
            }
        }
        points.extend_from_slice(&edge[..n]);
    }
    if let Some(variation) = variation {
        points = bend_whole(&base, points, variation, seed, bend);
    }
    AnchoredContour { points, anchors }
}

/// An arc's varied centerline. Both ends stay on the arc for the touching
/// contract, and, as on an open line, the variation settles towards them.
#[must_use]
pub fn arc_points_with_variation(
    arc: ArcGeometry,
    variation: &Variation,
    seed: Seed,
    amplitude: f64,
    canvas: CanvasSize,
) -> Vec<Point> {
    let arc_length =
        arc.radius * (arc.end_degrees.to_radians() - arc.start_degrees.to_radians()).abs();
    let base = arc_points(
        arc.center,
        arc.radius,
        arc.start_degrees,
        arc.end_degrees,
        segment_count(arc_length, canvas) + 1,
    );
    let axis_x = variation.dimensions.contains(&Dimension::PositionX);
    let axis_y = variation.dimensions.contains(&Dimension::PositionY);
    let last = base.len() - 1;
    let span = settle_span(variation);
    let mut result = Vec::with_capacity(base.len());
    result.push(base[0]);
    for (index, point) in base.iter().copied().enumerate().take(last).skip(1) {
        let t = index as f64 / last as f64;
        let offset = sample_offset(t, variation, seed, index, amplitude) * settle(t, span);
        result.push(offset_contour_point(
            point, offset, arc.center, axis_x, axis_y,
        ));
    }
    result.push(base[last]);
    result
}

#[must_use]
pub fn circle_points(center: Point, rx: f64, ry: f64, count: usize) -> Vec<Point> {
    (0..count)
        .map(|index| {
            let angle = index as f64 * std::f64::consts::TAU / count as f64;
            Point::new(center.x + angle.dcos() * rx, center.y + angle.dsin() * ry)
        })
        .collect()
}

/// Sample the fixed Saijiki crescent after scaling it to its physical bounding box.
#[must_use]
pub fn crescent_contour_points(center: Point, size: Point, samples_per_cubic: usize) -> Vec<Point> {
    let samples = samples_per_cubic.max(2);
    let mut points = Vec::with_capacity(CRESCENT_REFERENCE_CUBICS.len() * samples);
    for (segment_index, cubic) in CRESCENT_REFERENCE_CUBICS.iter().enumerate() {
        for sample in 0..samples {
            if segment_index > 0 && sample == 0 {
                continue;
            }
            let t = sample as f64 / (samples - 1) as f64;
            let inverse = 1.0 - t;
            let reference = Point::new(
                inverse.powi(3) * cubic[0].x
                    + 3.0 * inverse.powi(2) * t * cubic[1].x
                    + 3.0 * inverse * t.powi(2) * cubic[2].x
                    + t.powi(3) * cubic[3].x,
                inverse.powi(3) * cubic[0].y
                    + 3.0 * inverse.powi(2) * t * cubic[1].y
                    + 3.0 * inverse * t.powi(2) * cubic[2].y
                    + t.powi(3) * cubic[3].y,
            );
            points.push(crescent_transform_point(reference, center, size, 0.0));
        }
    }
    points
}

#[must_use]
pub fn arc_points(
    center: Point,
    radius: f64,
    start_degrees: f64,
    end_degrees: f64,
    count: usize,
) -> Vec<Point> {
    let count = count.max(2);
    let start = start_degrees.to_radians();
    let end = end_degrees.to_radians();
    (0..count)
        .map(|index| {
            let angle = start + (end - start) * index as f64 / (count - 1) as f64;
            Point::new(
                center.x + angle.dcos() * radius,
                center.y - angle.dsin() * radius,
            )
        })
        .collect()
}

#[must_use]
pub fn polygon_points(
    center: Point,
    radius: f64,
    sides: usize,
    rotation_degrees: f64,
) -> Vec<Point> {
    let sides = sides.clamp(5, 8);
    let start = (rotation_degrees - 90.0).to_radians();
    (0..sides)
        .map(|index| {
            let angle = start + std::f64::consts::TAU * index as f64 / sides as f64;
            Point::new(
                center.x + angle.dcos() * radius,
                center.y + angle.dsin() * radius,
            )
        })
        .collect()
}

#[must_use]
pub fn centerline_normals(points: &[Point], closed: bool) -> Vec<Point> {
    if points.is_empty() {
        return Vec::new();
    }
    let last = points.len() - 1;
    (0..points.len())
        .map(|index| {
            let before = if closed {
                points[(index + last) % points.len()]
            } else {
                points[index.saturating_sub(1)]
            };
            let after = if closed {
                points[(index + 1) % points.len()]
            } else {
                points[(index + 1).min(last)]
            };
            let dx = after.x - before.x;
            let dy = after.y - before.y;
            let length = dx.dhypot(dy).max(1.0e-6);
            Point::new(-dy / length, dx / length)
        })
        .collect()
}

#[must_use]
pub fn points_center(path: &[Point]) -> Point {
    if path.is_empty() {
        return Point::new(0.0, 0.0);
    }
    Point::new(
        path.iter().map(|point| point.x).sum::<f64>() / path.len() as f64,
        path.iter().map(|point| point.y).sum::<f64>() / path.len() as f64,
    )
}

/// Per-axis factors that express a short-side distance in normalized canvas axes.
#[must_use]
pub fn short_side_scales(canvas: Option<CanvasSize>) -> Point {
    canvas.map_or(Point::new(1.0, 1.0), |canvas| {
        Point::new(canvas.unit() / canvas.width, canvas.unit() / canvas.height)
    })
}

/// Convert an axes-normalized point into coordinates measured on the canvas short side.
#[must_use]
pub fn point_to_short_side_units(point: Point, canvas: Option<CanvasSize>) -> Point {
    let scale = short_side_scales(canvas);
    Point::new(point.x / scale.x, point.y / scale.y)
}

/// Convert a point measured on the canvas short side into normalized canvas axes.
#[must_use]
pub fn point_from_short_side_units(point: Point, canvas: Option<CanvasSize>) -> Point {
    let scale = short_side_scales(canvas);
    Point::new(point.x * scale.x, point.y * scale.y)
}

/// Express a short-side-sized vector in normalized canvas axes.
#[must_use]
pub fn size_in_normalized_axes(size: Point, canvas: Option<CanvasSize>) -> Point {
    point_from_short_side_units(size, canvas)
}

#[must_use]
pub fn point_to_pixels(point: Point, canvas: CanvasSize) -> Point {
    Point::new(point.x * canvas.width, point.y * canvas.height)
}

#[must_use]
pub fn size_to_pixels(size: Point, canvas: CanvasSize) -> Point {
    Point::new(size.x * canvas.unit(), size.y * canvas.unit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variation(json: &str) -> Variation {
        serde_json::from_str(json).expect("a variation")
    }

    const BROAD_SLOW_WAVE: &str = r#"{"amplitude":"broad","frequency":"slow","quality":"wave",
        "dimensions":["position_x","position_y"]}"#;

    #[test]
    fn the_settling_share_is_the_tapered_end_or_half_a_wave() {
        for (frequency, span) in [("slow", 0.16), ("medium", 0.5 / 6.0), ("high", 0.5 / 14.0)] {
            let json = format!(
                r#"{{"amplitude":"broad","frequency":"{frequency}","quality":"wave",
                    "dimensions":["position_x","position_y"]}}"#
            );
            assert_eq!(settle_span(&variation(&json)), span, "{frequency}");
        }
    }

    #[test]
    fn an_open_line_keeps_its_ends_and_settles_its_variation_towards_them() {
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let (start, end) = (Point::new(100.0, 500.0), Point::new(766.7, 500.0));
        let amplitude = 48.0;
        let variation = variation(BROAD_SLOW_WAVE);
        let span = settle_span(&variation);
        for seed in [7, 431, 4_434_821_668_328_665] {
            let edge = line_with_variation(start, end, &variation, seed, amplitude, canvas);
            let open = open_line_with_variation(start, end, &variation, seed, amplitude, canvas);
            assert_eq!(open.len(), edge.len());
            assert_eq!((open[0], open[open.len() - 1]), (start, end));
            // The chord is horizontal, so a point's variation is its height off it.
            let last = open.len() - 1;
            for neighbour in [open[1], open[last - 1]] {
                assert!(
                    (neighbour.y - start.y).abs() <= 0.03 * amplitude,
                    "{seed}: {neighbour:?}"
                );
            }
            for (index, (open, edge)) in open.iter().zip(&edge).enumerate() {
                let t = index as f64 / last as f64;
                if (span..=1.0 - span).contains(&t) {
                    assert_eq!(open, edge, "{seed}: the middle keeps the full variation");
                }
            }
        }
    }

    #[test]
    fn an_arc_keeps_its_ends_and_settles_its_variation_towards_them() {
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let arc = ArcGeometry {
            center: Point::new(500.0, 500.0),
            radius: 300.0,
            start_degrees: 0.0,
            end_degrees: 180.0,
        };
        let amplitude = 48.0;
        let variation = variation(BROAD_SLOW_WAVE);
        let span = settle_span(&variation);
        let length = arc.radius * std::f64::consts::PI;
        let base = arc_points(
            arc.center,
            arc.radius,
            arc.start_degrees,
            arc.end_degrees,
            segment_count(length, canvas) + 1,
        );
        let last = base.len() - 1;
        for seed in [7, 431, 4_434_821_668_328_665] {
            let points = arc_points_with_variation(arc, &variation, seed, amplitude, canvas);
            assert_eq!((points[0], points[last]), (base[0], base[last]));
            for neighbour in [points[1], points[last - 1]] {
                let off_the_arc = (distance(neighbour, arc.center) - arc.radius).abs();
                assert!(off_the_arc <= 0.03 * amplitude, "{seed}: {off_the_arc}");
            }
            for index in 1..last {
                let t = index as f64 / last as f64;
                if (span..=1.0 - span).contains(&t) {
                    let offset = sample_offset(t, &variation, seed, index, amplitude);
                    let full = offset_contour_point(base[index], offset, arc.center, true, true);
                    assert_eq!(
                        points[index], full,
                        "{seed}: the middle keeps the full variation"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod thin_sway {
    use super::*;
    use crate::mark_paths::{amplitude_for_length, measured_path_length};
    use crate::types::Instruction;

    fn mark(level: &str) -> Instruction {
        serde_json::from_value(serde_json::json!({
            "primitive":"square","position":[0.2,0.4],"size":[0.48,0.005],
            "weight":"pencil","filled":true,"rotation":31.,
            "variation":{"amplitude":level,"frequency":"medium","quality":"perlin",
                "dimensions":["position_x","position_y"]}
        }))
        .unwrap()
    }

    #[test]
    fn cap_is_continuous_and_longitudinal_sway_is_unchanged() {
        for tall in [true, false] {
            let center = Point::new(0., 0.);
            let (rx, ry) = if tall { (2.5, 240.) } else { (240., 2.5) };
            let base = circle_points(center, rx, ry, 96);
            let mut v = mark("medium").variation.unwrap();
            for x in [true, false] {
                v.dimensions = vec![if x {
                    Dimension::PositionX
                } else {
                    Dimension::PositionY
                }];
                let draw = |amp| closed_contour_with_variation(&base, center, &v, 7, amp);
                for amp in [0.5, 0.75, 20.] {
                    let varied = draw(amp);
                    let (local, bend) = split_amplitude(&base, &v, amp);
                    if x == tall && amp > 0.75 {
                        assert_eq!(local, 0.75);
                        assert!(bend > 0.);
                    } else {
                        for (i, p) in base.iter().enumerate() {
                            let off = sample_offset_periodic(i as f64 / 96., &v, 7, i, amp);
                            assert_eq!(varied[i], offset_contour_point(*p, off, center, x, !x));
                        }
                    }
                }
                for (a, b) in draw(0.75).iter().zip(draw(0.75 + 1e-9)) {
                    assert!((a.x - b.x).abs() + (a.y - b.y).abs() < 2e-9);
                }
            }
        }
    }

    #[test]
    fn thin_ellipses_boxes_and_triangles_keep_their_middle_width() {
        let canvas = CanvasSize::new(1000., 1000.);
        let center = Point::new(440., 402.5);
        let ellipse = circle_points(center, 240., 2.5, 96);
        for level in ["fine", "medium"] {
            let m = mark(level);
            let v = m.variation.as_ref().unwrap();
            let amp = |p: &[Point]| amplitude_for_length(&m, canvas, measured_path_length(p, true));
            assert!(amp(&ellipse) > 2.);
            for seed in [3, 7, 23, 91] {
                let e = closed_contour_with_variation(&ellipse, center, v, seed, amp(&ellipse));
                for i in 20..=28 {
                    assert!((0.0..=9.).contains(&(e[i].y - e[96 - i].y)));
                }
                for triangle in [false, true] {
                    let mut corners = vec![
                        Point::new(200., 400.),
                        Point::new(680., if triangle { 402.5 } else { 400. }),
                        Point::new(200., 405.),
                    ];
                    if !triangle {
                        corners.insert(2, Point::new(680., 405.));
                    }
                    let edge =
                        edge_contour_with_anchors(&corners, Some(v), seed, amp(&corners), canvas);
                    let last = *edge.anchors.last().unwrap();
                    for i in 18..=30 {
                        let width = edge.points[last - i].y - edge.points[i].y;
                        let stated = if triangle {
                            5. * (1. - i as f64 / 48.)
                        } else {
                            5.
                        };
                        assert!((width - stated).abs() <= 4. + 1e-9);
                        if !triangle {
                            assert!(width > 0.);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rotating_and_stretching_preserves_the_width_limit_in_the_local_frame() {
        use crate::affine::AffineTransform;
        let center = Point::new(440., 402.5);
        let canvas = CanvasSize::new(1000., 1000.);
        let ellipse = circle_points(center, 240., 2.5, 96);
        let corners = [
            Point::new(200., 400.),
            Point::new(680., 400.),
            Point::new(680., 405.),
            Point::new(200., 405.),
        ];
        for level in ["fine", "medium"] {
            let m = mark(level);
            let v = m.variation.as_ref().unwrap();
            let amp = |p: &[Point]| amplitude_for_length(&m, canvas, measured_path_length(p, true));
            let e = closed_contour_with_variation(&ellipse, center, v, 23, amp(&ellipse));
            let b = edge_contour_with_anchors(&corners, Some(v), 23, amp(&corners), canvas);
            let last = *b.anchors.last().unwrap();
            for (sx, sy) in [(1., 1.), (1.2, 0.8)] {
                let transform = AffineTransform::around(
                    center,
                    sx,
                    sy,
                    m.rotation.unwrap(),
                    Point::new(20., 30.),
                );
                let axis = transform.vector(Point::new(0., 1.));
                let check = |top, bottom| {
                    let a = transform.apply(top);
                    let b = transform.apply(bottom);
                    let width = ((b.x - a.x) * axis.x + (b.y - a.y) * axis.y) / sy;
                    assert!(width > 0. && width <= 1.8 * 5. * sy + 1e-9);
                };
                for i in 20..=28 {
                    check(e[96 - i], e[i]);
                    check(b.points[i], b.points[last - i]);
                }
            }
        }
    }

    #[test]
    fn thin_rectangles_and_triangles_limit_independent_edge_sway() {
        let corners = [
            Point::new(0., 0.),
            Point::new(480., 0.),
            Point::new(480., 5.),
            Point::new(0., 5.),
        ];
        let v = mark("medium").variation.unwrap();
        for n in [3, 4] {
            let (local, bend) = split_amplitude(&corners[..n], &v, 20.);
            assert_eq!(local, 0.75);
            assert!(bend > 0.);
        }
    }

    #[test]
    fn brushmarks_follow_the_entire_edge_through_rotation_and_affine_transform() {
        use crate::affine::AffineTransform;
        use crate::marks::{MarkContext, geometry_points};
        let mut m = mark("medium");
        m.surface = Some(
            serde_json::from_value(serde_json::json!({
                "texture":"brushmarks","tone_steps":3
            }))
            .unwrap(),
        );
        let colors = std::collections::BTreeMap::new();
        let canvas = CanvasSize::new(1000., 1000.);
        let v = m.variation.as_ref().unwrap();
        let corners = [
            Point::new(200., 400.),
            Point::new(680., 400.),
            Point::new(680., 405.),
            Point::new(200., 405.),
        ];
        let amp = amplitude_for_length(&m, canvas, measured_path_length(&corners, true));
        for transform in [
            AffineTransform::translation(Point::new(1., 0.)),
            AffineTransform::around(Point::new(440., 402.5), 1.2, 0.8, 17., Point::new(2., 5.)),
        ] {
            let context = MarkContext {
                canvas,
                clip_canvas: None,
                color_map: &colors,
                work_assignment: &colors,
                render_seed: Some(1),
                instruction_seed_override: None,
                instruction_index: 0,
                mark_index: 0,
                wild: false,
                use_filters: false,
                profile: crate::types::SvgProfile::Display,
                support: crate::support::DEFAULT_SUPPORT,
                geometry_transform: transform,
                oil_fill_pass_limit: crate::fills::MAX_OIL_FILL_PASSES,
                effects: Default::default(),
            };
            let surface = crate::surface_geometry::surface_contour(
                crate::mark_geometry::MarkGeometry::Square {
                    position: Point::new(0.2, 0.4),
                    size: Point::new(0.48, 0.005),
                },
                &m,
                context,
            )
            .unwrap();
            let seed = context.seed_for(&m);
            let edge = edge_contour_with_anchors(&corners, Some(v), seed, amp, canvas);
            assert_eq!(surface, geometry_points(&m, context, &edge.points));
        }
    }
}
