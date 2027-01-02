//! SVG path construction and performed stroke emission for primitive marks.

use std::collections::BTreeSet;

use inku_score::math::DetFloat;

use crate::broken_line::{self, Dashes};
use crate::determinism::{needs_contour_variation, needs_path_variation};
use crate::flat_brush::{FlatBandRequest, FlatHold, flat_band, flat_band_element, sweeps_flat};
use crate::geometry::{
    ArcGeometry, arc_points, arc_points_with_variation, frequency_cycles, open_line_with_variation,
    point_to_pixels, size_to_pixels, stroke_sample_count,
};
use crate::marks::{
    MarkContext, MarkStyle, apply_style, is_closed, is_open_band, mark_width, open_band_width,
    round_width,
};
use crate::materials::{OilPaintStyle, oil_paint_stroke, with_texture_filter};
use crate::planning::instruction_anchor_on_canvas;
use crate::stroke::{
    BandHand, ContourStrokeRequest, ContourStrokeResult, StrokeRequest, StrokeSample,
    StrokeTerminal, line_outline, stroke_event_count, synthesize_contour_by, synthesize_line,
    synthesize_line_by,
};
use crate::support::{Support, support_with_mark_word};
use crate::svg::{Element, closed_polyline_path, format_number, points_list, write_number};
use crate::types::{
    Amplitude, CanvasSize, Instruction, LineStyle, Point, Primitive, Quality, SurfaceIntensity,
    SvgProfile, Weight,
};

pub(crate) fn rotate(
    mut element: Element,
    instruction: &Instruction,
    canvas: CanvasSize,
) -> Element {
    let Some(rotation) = instruction
        .rotation
        .filter(|rotation| rotation.abs() >= 1.0e-9)
    else {
        return element;
    };
    let center = point_to_pixels(
        instruction_anchor_on_canvas(instruction, Some(canvas)),
        canvas,
    );
    element.set_attr(
        "transform",
        format!(
            "rotate({} {} {})",
            format_number(rotation),
            format_number(center.x),
            format_number(center.y)
        ),
    );
    element
}

fn closed_subpath(points: &[Point]) -> String {
    closed_polyline_path(points)
}

fn split_at_breaks(points: &[Point], minimum: usize) -> Vec<Vec<Point>> {
    let mut runs = Vec::new();
    let mut current = Vec::new();
    for point in points {
        if !point.x.is_finite() || !point.y.is_finite() {
            if current.len() >= minimum {
                runs.push(std::mem::take(&mut current));
            }
        } else {
            current.push(*point);
        }
    }
    if current.len() >= minimum {
        runs.push(current);
    }
    runs
}

pub(crate) fn polygon_path(points: &[Point]) -> String {
    if points
        .iter()
        .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        split_at_breaks(points, 3)
            .iter()
            .map(|run| closed_subpath(run))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        closed_subpath(points)
    }
}

pub(crate) fn contour_stroke_path(stroke: &ContourStrokeResult) -> String {
    bank_path(stroke, false)
}

/// The two rings of the edge round a filled face, wound against each other so
/// that the non-zero rule keeps the paint where the inner bank crosses itself.
fn face_ring_path(stroke: &ContourStrokeResult, curve: bool) -> String {
    let back = stroke.right.iter().rev().copied().collect::<Vec<_>>();
    format!(
        "{} {}",
        crate::edges::path(&stroke.left, curve),
        crate::edges::path(&back, curve)
    )
}

fn bank_path(stroke: &ContourStrokeResult, curve: bool) -> String {
    if stroke.closed {
        return format!(
            "{} {}",
            crate::edges::path(&stroke.left, curve),
            crate::edges::path(&stroke.right, curve)
        );
    }
    if stroke
        .left
        .iter()
        .all(|point| point.x.is_finite() && point.y.is_finite())
    {
        let points = stroke
            .left
            .iter()
            .copied()
            .chain(stroke.right.iter().rev().copied())
            .collect::<Vec<_>>();
        return polygon_path(&points);
    }
    split_at_breaks(&stroke.left, 2)
        .into_iter()
        .zip(split_at_breaks(&stroke.right, 2))
        .map(|(left, right)| {
            let points = left
                .into_iter()
                .chain(right.into_iter().rev())
                .collect::<Vec<_>>();
            closed_subpath(&points)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn points_attribute(points: &[Point]) -> String {
    points_list(points)
}

pub(crate) fn uses_hand_stroke(weight: Weight) -> bool {
    !weight.is_geometric_pen()
}

fn instruction_support(instruction: &Instruction, support: Support) -> Support {
    if instruction.is_outline_face() || is_closed(instruction.primitive) {
        return support;
    }
    instruction.surface.as_ref().map_or(support, |surface| {
        support_with_mark_word(support, surface.texture)
    })
}

pub(crate) fn grid_step(weight: Weight, canvas: CanvasSize) -> f64 {
    let quantize = crate::stroke::grammar(weight).quantize;
    if quantize > 0.0 {
        canvas.unit() * quantize
    } else {
        0.0
    }
}

/// How far a varied contour may stray, from the tool's width and the mark's size.
///
/// The size comes from the Score's own fields, not from `MarkGeometry`, because
/// execution calls this before drawing too. A field the Score leaves out counts
/// as 0.02 short-side units, which is also the floor. That includes a Line's
/// omitted end, which drawing places on the canvas's midline, and a crescent's
/// radius, which a valid crescent never carries.
pub(crate) fn amplitude(instruction: &Instruction, canvas: CanvasSize) -> f64 {
    let Some(variation) = instruction.variation.as_ref() else {
        return 0.0;
    };
    let widths = amplitude_width(variation.amplitude);
    let representative =
        match instruction.primitive {
            Primitive::Circle | Primitive::Polygon | Primitive::Arc | Primitive::Point => {
                instruction.radius.unwrap_or(0.02) * canvas.unit()
            }
            Primitive::Ellipse => instruction.size.map_or(canvas.unit() * 0.02, |size| {
                let size = size_to_pixels(size, canvas);
                ((size.x / 2.0) * (size.y / 2.0)).max(0.0).sqrt()
            }),
            Primitive::Square | Primitive::Triangle | Primitive::Cloudform => {
                instruction.size.map_or(canvas.unit() * 0.02, |size| {
                    size_to_pixels(size, canvas)
                        .x
                        .min(size_to_pixels(size, canvas).y)
                        / 2.0
                })
            }
            Primitive::Line | Primitive::FreeLine => instruction.from_.zip(instruction.to).map_or(
                canvas.unit() * 0.02,
                |(start, end)| {
                    let start = point_to_pixels(start, canvas);
                    let end = point_to_pixels(end, canvas);
                    (end.x - start.x).dhypot(end.y - start.y)
                },
            ),
        }
        .max(canvas.unit() * 0.02);
    let trace = widths * mark_width(instruction, canvas);
    // Path sway follows length with a half-coupled frequency adjustment;
    // the tool's mark width remains the floor (render engine 103).
    let path = if instruction.primitive == Primitive::Line
        && matches!(
            variation.quality,
            Quality::Wave | Quality::Perlin | Quality::White
        ) {
        line_path_share(variation.amplitude) * representative / 6.0
            * (6.0 / frequency_cycles(variation.frequency)).sqrt()
    } else {
        0.0
    };
    let gain = if variation.quality == Quality::Perlin {
        1.7
    } else {
        1.0
    };
    (trace.max(path) * gain).min(0.40 * representative)
}

/// Apply the line's half-coupled rule to an explicitly measured path length.
/// Cloudforms retain their own variation; crescents retain their existing path.
pub(crate) fn amplitude_for_length(
    instruction: &Instruction,
    canvas: CanvasSize,
    length: f64,
) -> f64 {
    let Some(variation) = instruction.variation.as_ref() else {
        return 0.0;
    };
    let length = length.max(canvas.unit() * 0.02);
    let trace = amplitude_width(variation.amplitude) * mark_width(instruction, canvas);
    let path = if matches!(
        variation.quality,
        Quality::Wave | Quality::Perlin | Quality::White
    ) {
        line_path_share(variation.amplitude) * length / 6.0
            * (6.0 / frequency_cycles(variation.frequency)).sqrt()
    } else {
        0.0
    };
    let gain = if variation.quality == Quality::Perlin {
        1.7
    } else {
        1.0
    };
    (trace.max(path) * gain).min(0.40 * length)
}

/// Length of a sampled path, including its closing edge where appropriate.
pub(crate) fn measured_path_length(points: &[Point], closed: bool) -> f64 {
    let mut length = points
        .windows(2)
        .map(|pair| (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y))
        .sum::<f64>();
    if closed && points.len() > 1 {
        let (a, b) = (points[0], points[points.len() - 1]);
        length += (b.x - a.x).dhypot(b.y - a.y);
    }
    length
}

/// Base share of a path's length for the half-coupled frequency rule.
pub(crate) const fn line_path_share(amplitude: Amplitude) -> f64 {
    match amplitude {
        Amplitude::Fine => 0.032,
        Amplitude::Medium => 0.054,
        Amplitude::Broad => 0.135,
    }
}

pub(crate) const fn amplitude_width(amplitude: Amplitude) -> f64 {
    match amplitude {
        Amplitude::Fine => 0.35,
        Amplitude::Medium => 0.6,
        Amplitude::Broad => 2.0,
    }
}

/// Fix the visible centerline for a Line that an explicit path connection targets.
///
/// The result is in physical short-side units. Its variation is resolved before
/// later affine transforms so relation execution and final rendering can share
/// one curve and transform it together with dependents. A rotring line, drawn
/// along its varied centerline too, shares it the same way (render engine 83).
pub(crate) fn connected_line_centerline(
    instruction: &Instruction,
    seed: crate::types::Seed,
    canvas: CanvasSize,
    transform: crate::affine::AffineTransform,
    wild: bool,
) -> Option<Vec<Point>> {
    let variation = instruction
        .variation
        .as_ref()
        .filter(|variation| needs_path_variation(variation))?;
    if instruction.primitive != Primitive::Line {
        return None;
    }
    let unit = canvas.unit();
    if !unit.is_finite() || unit <= 0.0 {
        return None;
    }
    let start = point_to_pixels(instruction.from_?, canvas);
    let end = point_to_pixels(instruction.to?, canvas);
    let mut centerline = open_line_with_variation(
        start,
        end,
        variation,
        seed,
        amplitude(instruction, canvas),
        canvas,
    );
    if uses_hand_stroke(instruction.weight) && instruction.weight != Weight::Computer {
        let count = stroke_sample_count((end.x - start.x).dhypot(end.y - start.y), canvas);
        centerline = resample_line(&centerline, count);
        let width = mark_width(instruction, canvas);
        let hand = if is_open_band(instruction) && width > 0.0 {
            BandHand {
                sway_share: round_width(instruction, canvas) / width,
                smooth: true,
            }
        } else {
            BandHand::ROUND
        };
        let stroke = synthesize_line(
            StrokeRequest {
                start,
                end,
                base_width: width,
                weight: instruction.weight,
                seed,
                sample_count: count,
                wild,
                grid_step: grid_step(instruction.weight, canvas),
                support: crate::support::DEFAULT_SUPPORT,
            },
            hand,
            Some(canvas.unit()),
        );
        add_line_hand(&mut centerline, &stroke.samples, start, end);
    }
    if let Some(degrees) = instruction
        .rotation
        .filter(|degrees| degrees.abs() >= 1.0e-9)
    {
        let pivot = point_to_pixels(
            instruction_anchor_on_canvas(instruction, Some(canvas)),
            canvas,
        );
        let (sin, cos) = degrees.to_radians().dsin_cos();
        for point in &mut centerline {
            let dx = point.x - pivot.x;
            let dy = point.y - pivot.y;
            *point = Point::new(pivot.x + dx * cos - dy * sin, pivot.y + dx * sin + dy * cos);
        }
    }
    let transform = transform.in_pixels(unit);
    centerline
        .into_iter()
        .map(|point| {
            let point = transform.apply(point);
            let point = Point::new(point.x / unit, point.y / unit);
            (point.x.is_finite() && point.y.is_finite()).then_some(point)
        })
        .collect()
}

/// Fix the visible centerline for an Arc that an interior path connection targets.
///
/// The result is in physical short-side units and includes the instruction rotation
/// and every enclosing affine transform so execution and rendering share one path.
pub(crate) fn connected_arc_centerline(
    instruction: &Instruction,
    seed: crate::types::Seed,
    canvas: CanvasSize,
    transform: crate::affine::AffineTransform,
) -> Option<Vec<Point>> {
    if instruction.primitive != Primitive::Arc || instruction.arc_form.is_some() {
        return None;
    }
    let unit = canvas.unit();
    if !unit.is_finite() || unit <= 0.0 {
        return None;
    }
    let center = point_to_pixels(instruction.center?, canvas);
    let radius = instruction.radius? * unit;
    let start = instruction.angle_start?;
    let end = instruction.angle_end?;
    let length = radius * (end - start).to_radians().abs();
    let mut centerline = instruction
        .variation
        .as_ref()
        .filter(|variation| needs_contour_variation(variation))
        .map_or_else(
            || {
                arc_points(
                    center,
                    radius,
                    start,
                    end,
                    stroke_sample_count(length, canvas),
                )
            },
            |variation| {
                arc_points_with_variation(
                    ArcGeometry {
                        center,
                        radius,
                        start_degrees: start,
                        end_degrees: end,
                    },
                    variation,
                    seed,
                    amplitude_for_length(instruction, canvas, length),
                    canvas,
                )
            },
        );
    if let Some(degrees) = instruction
        .rotation
        .filter(|degrees| degrees.abs() >= 1.0e-9)
    {
        let pivot = point_to_pixels(
            instruction_anchor_on_canvas(instruction, Some(canvas)),
            canvas,
        );
        let (sin, cos) = degrees.to_radians().dsin_cos();
        for point in &mut centerline {
            let dx = point.x - pivot.x;
            let dy = point.y - pivot.y;
            *point = Point::new(pivot.x + dx * cos - dy * sin, pivot.y + dx * sin + dy * cos);
        }
    }
    let transform = transform.in_pixels(unit);
    centerline
        .into_iter()
        .map(|point| {
            let point = transform.apply(point);
            let point = Point::new(point.x / unit, point.y / unit);
            (point.x.is_finite() && point.y.is_finite()).then_some(point)
        })
        .collect()
}

/// The computer's material, the remainder of sampling (render engines 13 to 40,
/// restored in 84). A computer mark draws no body: each point of its drawn path
/// is rounded onto the one lattice of the canvas, and the cell it is rounded
/// into is laid in the mark's color, toned by how far the rounding moved it
/// (`COMPUTER_CELL_OPACITY` at half a cell, never below
/// `COMPUTER_CELL_OPACITY_FLOOR`). The tone does not take the mark's stroke
/// opacity, so neither intensity nor an arrangement's fade reaches the cells.
pub(crate) const COMPUTER_CELL_OPACITY: f64 = 0.45;
pub(crate) const COMPUTER_CELL_OPACITY_FLOOR: f64 = 0.15;

fn lattice(value: f64, step: f64) -> f64 {
    if step <= 0.0 {
        value
    } else {
        (value / step).round_ties_even() * step
    }
}

/// A stroke's points, each with how far the rounding onto the lattice moved it.
fn sample_cells(samples: &[StrokeSample]) -> Vec<(Point, f64)> {
    samples
        .iter()
        .map(|sample| (sample.point, sample.residual))
        .collect()
}

/// The drawn centerline at `count` points spaced evenly along its length, each
/// rounded onto the lattice like a stroke sample; both ends stay pinned.
fn centerline_cells(points: &[Point], count: usize, step: f64) -> Vec<(Point, f64)> {
    if points.len() < 2 || count < 2 {
        return Vec::new();
    }
    let mut lengths = vec![0.0];
    let mut total = 0.0;
    for pair in points.windows(2) {
        total += (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y);
        lengths.push(total);
    }
    let mut segment = 0;
    (0..count)
        .map(|index| {
            let target = total * index as f64 / (count - 1) as f64;
            while segment + 2 < points.len() && lengths[segment + 1] < target {
                segment += 1;
            }
            let span = lengths[segment + 1] - lengths[segment];
            let t = if span > 0.0 {
                ((target - lengths[segment]) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (a, b) = (points[segment], points[segment + 1]);
            let point = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            if index == 0 || index == count - 1 {
                return (point, 0.0);
            }
            let rounded = Point::new(lattice(point.x, step), lattice(point.y, step));
            (rounded, (point.x - rounded.x).dhypot(point.y - rounded.y))
        })
        .collect()
}

/// The cells of a computer mark, in the order of its path. A point the stroke
/// pins to the intention (an end or a corner) is not moved by the rounding, so
/// it is toned by its own distance from the lattice. Every point is re-snapped
/// onto the lattice, as engine 40's cells were, because a closed contour's seam
/// correction moves its samples. Where two consecutive cells are a cell or more
/// apart, the cells on the straight run between them are laid at the mean of
/// the two tones; a closed mark also joins its last cell to its first.
fn computer_cells(points: &[(Point, f64)], step: f64, color: &str, closed: bool) -> Vec<Element> {
    if step <= 0.0 {
        return Vec::new();
    }
    let half = step / 2.0;
    let mut cells = points
        .iter()
        .map(|&(point, residual)| {
            let rounded = Point::new(lattice(point.x, step), lattice(point.y, step));
            let moved = if residual > 0.0 {
                residual
            } else {
                (point.x - rounded.x).dhypot(point.y - rounded.y)
            };
            let tone =
                (COMPUTER_CELL_OPACITY * (moved / half).min(1.0)).max(COMPUTER_CELL_OPACITY_FLOOR);
            ((rounded.x / step).round(), (rounded.y / step).round(), tone)
        })
        .collect::<Vec<_>>();
    if cells.len() >= 2 {
        let pairs = if closed { cells.len() } else { cells.len() - 1 };
        let mut joined = Vec::with_capacity(cells.len() * 2);
        for (index, &cell) in cells.iter().enumerate() {
            joined.push(cell);
            if index >= pairs {
                continue;
            }
            let next = cells[(index + 1) % cells.len()];
            let gap = (next.0 - cell.0).abs().max((next.1 - cell.1).abs());
            for part in 1..(gap as usize) {
                let t = part as f64 / gap;
                joined.push((
                    (cell.0 + (next.0 - cell.0) * t).round(),
                    (cell.1 + (next.1 - cell.1) * t).round(),
                    (cell.2 + next.2) / 2.0,
                ));
            }
        }
        cells = joined;
    }
    cells
        .into_iter()
        .map(|(x, y, tone)| {
            Element::new("rect")
                .attr("class", "raster-bleed")
                .attr("x", format_number(x * step - half))
                .attr("y", format_number(y * step - half))
                .attr("width", format_number(step))
                .attr("height", format_number(step))
                .attr("fill", color)
                .attr("fill-opacity", format_number(tone))
                .attr("stroke", "none")
        })
        .collect()
}

/// The hand a line or an arc is performed with: an open band (a sweep or a
/// wash) sways by its round tool's width and keeps the octaves its samples
/// can draw (render engine 92); any other mark keeps the round hand.
fn band_hand(instruction: &Instruction, style: &MarkStyle, context: MarkContext<'_>) -> BandHand {
    if !is_open_band(instruction) || style.width <= 0.0 {
        return BandHand::ROUND;
    }
    BandHand {
        sway_share: round_width(instruction, context.canvas) / style.width,
        smooth: true,
    }
}

/// Sample a varied straight-line path at the hand's regular stroke parameters.
fn resample_line(points: &[Point], count: usize) -> Vec<Point> {
    if points.len() < 2 || count < 2 {
        return points.to_vec();
    }
    (0..count)
        .map(|i| {
            let at = i as f64 * (points.len() - 1) as f64 / (count - 1) as f64;
            let left = (at.floor() as usize).min(points.len() - 2);
            let t = at - left as f64;
            Point::new(
                points[left].x + (points[left + 1].x - points[left].x) * t,
                points[left].y + (points[left + 1].y - points[left].y) * t,
            )
        })
        .collect()
}

/// Add the straight hand's transverse sway and gesture to the varied path.
fn add_line_hand(centerline: &mut [Point], samples: &[StrokeSample], start: Point, end: Point) {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length = dx.dhypot(dy);
    if length < 1.0e-9 {
        return;
    }
    let normal = Point::new(-dy / length, dx / length);
    for (point, sample) in centerline.iter_mut().zip(samples) {
        let t = sample.t;
        let offset = (sample.point.x - (start.x + dx * t)) * normal.x
            + (sample.point.y - (start.y + dy * t)) * normal.y;
        point.x += normal.x * offset;
        point.y += normal.y * offset;
    }
}

/// Where the hand drew a line, for a reader of the drawn line rather than the
/// one the hand was asked to follow.
#[cfg(feature = "geometry-export")]
pub(crate) mod drawn_line {
    use std::cell::RefCell;

    use crate::types::Point;

    thread_local! {
        /// The first line a hand has drawn since [`recorded`] began.
        static DRAWN: RefCell<Option<Vec<Point>>> = const { RefCell::new(None) };
    }

    /// Draw one mark, and give the middle of its hand-drawn line in pixels.
    /// Empty when no hand drew one.
    pub(crate) fn recorded(draw: impl FnOnce()) -> Vec<Point> {
        DRAWN.with(|drawn| *drawn.borrow_mut() = Some(Vec::new()));
        draw();
        DRAWN
            .with(|drawn| drawn.borrow_mut().take())
            .unwrap_or_default()
    }

    pub(super) fn record(points: impl Iterator<Item = Point>) {
        DRAWN.with(|drawn| {
            if let Some(line) = drawn.borrow_mut().as_mut().filter(|line| line.is_empty()) {
                line.extend(points);
            }
        });
    }
}

pub(crate) fn hand_line(
    instruction: &Instruction,
    start: Point,
    end: Point,
    connected_centerline: Option<&[Point]>,
    style: &MarkStyle,
    context: MarkContext<'_>,
) -> Element {
    let seed = context.seed_for(instruction);
    let hand = band_hand(instruction, style, context);
    let connected_centerline = connected_centerline.map(|points| {
        points
            .iter()
            .map(|point| {
                Point::new(
                    point.x * context.canvas.unit(),
                    point.y * context.canvas.unit(),
                )
            })
            .collect::<Vec<_>>()
    });
    let has_connected_centerline = connected_centerline.is_some();
    let (start, end) = connected_centerline
        .as_deref()
        .and_then(|points| points.first().copied().zip(points.last().copied()))
        .unwrap_or((start, end));
    let sample_count = connected_centerline.as_ref().map_or_else(
        || stroke_sample_count((end.x - start.x).dhypot(end.y - start.y), context.canvas),
        Vec::len,
    );
    let support = instruction_support(instruction, context.support);
    let centerline = connected_centerline.or_else(|| {
        instruction
            .variation
            .as_ref()
            .filter(|variation| needs_path_variation(variation))
            .map(|variation| {
                open_line_with_variation(
                    start,
                    end,
                    variation,
                    seed,
                    amplitude(instruction, context.canvas),
                    context.canvas,
                )
            })
    });
    // The class records the straight stroke's controls and events. With a
    // varied centerline only the stroke along that centerline is drawn, so the
    // straight one is not synthesized just for these two counts.
    // A sweep of the thin or thick brush lays a flat band along the same
    // centerline; the straight stroke still gives its pressure and the counts.
    let flat = sweeps_flat(instruction);
    let lay_flat = |points: &[Point], energies: &[f64], hold: FlatHold| {
        flat_band(FlatBandRequest {
            centerline: points,
            energies,
            hold,
            base_width: style.width,
            weight: instruction.weight,
            seed,
            support,
            scale: context.canvas.unit() / 1000.0,
            brush_size: open_band_width(instruction, context.canvas),
            fine_streaks: true,
        })
    };
    // Only the computer rounds onto a lattice; its cells follow the path drawn.
    let step = grid_step(instruction.weight, context.canvas);
    // The path a hand was asked to follow and the one it drew, for a broken line.
    let broken = broken_line::cuts(instruction);
    let (mut intended, mut performed) = (Vec::new(), Vec::new());
    let (outline, event_count, band, cells) = if let Some(centerline) = centerline {
        let mut centerline = resample_line(&centerline, sample_count);
        if broken {
            intended.clone_from(&centerline);
        }
        let varied = synthesize_line_by(
            StrokeRequest {
                start,
                end,
                base_width: style.width,
                weight: instruction.weight,
                seed,
                sample_count,
                wild: context.wild,
                grid_step: grid_step(instruction.weight, context.canvas),
                support,
            },
            hand,
            Some(context.canvas.unit()),
            true,
            context.effects.skip_seed,
        );
        if !has_connected_centerline && instruction.weight != Weight::Computer {
            add_line_hand(&mut centerline, &varied.samples, start, end);
        }
        #[cfg(feature = "geometry-export")]
        drawn_line::record(centerline.iter().copied());
        if broken {
            performed.clone_from(&varied.samples);
            for (sample, point) in performed.iter_mut().zip(&centerline) {
                sample.point = *point;
            }
        }
        let event_count = stroke_event_count(instruction.weight, seed, sample_count);
        let band = if flat {
            let energies = varied
                .samples
                .iter()
                .map(|sample| sample.energy)
                .collect::<Vec<_>>();
            lay_flat(&centerline, &energies, FlatHold::Turning)
        } else {
            None
        };
        let cells = if step > 0.0 {
            centerline_cells(&centerline, sample_count, step)
        } else {
            Vec::new()
        };
        if band.is_some() {
            (Vec::new(), event_count, band, cells)
        } else {
            let widths = varied
                .samples
                .iter()
                .map(|sample| sample.width)
                .collect::<Vec<_>>();
            (
                line_outline(
                    &centerline,
                    &widths,
                    &varied.cuts,
                    instruction.weight,
                    style.width,
                    context.canvas.unit(),
                ),
                event_count,
                None,
                cells,
            )
        }
    } else {
        // I-865: on an earlier face's side the line keeps to that side. The
        // bow no longer lays it over the face, so a skip on the paper's tooth
        // would show as a notch in the edge: it does not skip there.
        let bows = !crate::face_lines::lies_on_side(instruction, context, start, end);
        let support = if bows {
            support
        } else {
            crate::support::Support {
                tooth: 0.,
                ..support
            }
        };
        let stroke = synthesize_line_by(
            StrokeRequest {
                start,
                end,
                base_width: style.width,
                weight: instruction.weight,
                seed,
                sample_count,
                wild: context.wild,
                grid_step: grid_step(instruction.weight, context.canvas),
                support,
            },
            hand,
            Some(context.canvas.unit()),
            bows,
            context.effects.skip_seed,
        );
        #[cfg(feature = "geometry-export")]
        drawn_line::record(stroke.samples.iter().map(|sample| sample.point));
        let band = if flat {
            let points = stroke
                .samples
                .iter()
                .map(|sample| sample.point)
                .collect::<Vec<_>>();
            let energies = stroke
                .samples
                .iter()
                .map(|sample| sample.energy)
                .collect::<Vec<_>>();
            lay_flat(&points, &energies, FlatHold::Fixed)
        } else {
            None
        };
        let cells = if step > 0.0 {
            sample_cells(&stroke.samples)
        } else {
            Vec::new()
        };
        if broken {
            intended = stroke
                .samples
                .iter()
                .map(|sample| {
                    Point::new(
                        start.x + (end.x - start.x) * sample.t,
                        start.y + (end.y - start.y) * sample.t,
                    )
                })
                .collect();
            performed = stroke.samples;
        }
        (stroke.outline, stroke.event_count, band, cells)
    };
    let mut group = Element::new("g").attr(
        "class",
        format!("stroke-engine-v1 controls-{sample_count} events-{event_count}"),
    );
    for cell in computer_cells(&cells, step, &style.color, false) {
        group.push(cell);
    }
    if let Some(band) = band {
        group.set_attr("opacity", format_number(style.stroke_opacity));
        group.push(flat_band_element(&band, &style.color, "flat-brush-v1"));
    } else if crate::media::owns(instruction.weight) && context.profile != SvgProfile::Compat {
        // The media of Saijiki v3 draw their own line along the hand's outline (Compat,
        // without filters and clips, draws the plain outline below).
        let _ids = crate::media::MarkIds::enter(format!(
            "l{}-{}",
            context.instruction_index, context.mark_index
        ));
        group.push(crate::media::stroke_outline(
            instruction.weight,
            &outline,
            &style.color,
            style.stroke_opacity,
            seed,
            context.canvas.unit(),
            instruction.surface_intensity,
        ));
    } else if instruction.weight == Weight::OilPaint {
        let middle = outline.len() / 2;
        let right = outline[middle..].iter().rev().copied().collect::<Vec<_>>();
        group.push(oil_paint_stroke(
            polygon_path(&outline),
            &outline[..middle],
            &right,
            OilPaintStyle::stroke(&style.color, style.stroke_opacity, context.canvas),
            seed,
            crate::media::Banks::Open,
        ));
    } else if instruction.weight != Weight::Computer {
        // A computer line is drawn by its lattice cells alone (render engine 84).
        group.push(
            Element::new("path")
                .attr("d", polygon_path(&outline))
                .attr("fill", &style.color)
                .attr("fill-opacity", format_number(style.stroke_opacity))
                .attr("stroke", "none"),
        );
    }
    if instruction.surface_intensity == SurfaceIntensity::Dense
        && matches!(instruction.weight, Weight::Pen | Weight::OilPaint)
    {
        for run in outline.split(|p| !p.x.is_finite() || !p.y.is_finite()) {
            if run.len() >= 4 {
                let middle = run.len() / 2;
                let right = run[middle..].iter().rev().copied().collect::<Vec<_>>();
                group.push(crate::media::dense_stroke_accents(
                    instruction.weight,
                    &run[..middle],
                    &right,
                    crate::media::Banks::Open,
                    &style.color,
                    context.canvas.unit(),
                ));
            }
        }
    }
    if broken {
        if let Some(dashes) = Dashes::along(
            instruction,
            &performed,
            &intended,
            style.width,
            context.canvas.unit(),
            false,
        ) {
            group = dashes.cut(group);
        }
    } else if instruction.style != LineStyle::Solid {
        // The computer's cells are laid over a thin broken line.
        let mut line_style = style.clone();
        line_style.width = (context.canvas.unit() / 1000.0 * 0.45).max(style.width * 0.42);
        group.push(apply_style(
            Element::new("line")
                .attr("x1", format_number(start.x))
                .attr("y1", format_number(start.y))
                .attr("x2", format_number(end.x))
                .attr("y2", format_number(end.y)),
            &line_style,
            false,
        ));
    }
    let group = with_texture_filter(group, instruction.weight, context.use_filters);
    if !has_connected_centerline && context.geometry_transform.is_identity() {
        rotate(group, instruction, context.canvas)
    } else {
        group
    }
}

/// The stroke of a hand tool along `centerline`: an open one or the edge of a
/// closed shape. A broken style keeps it between its dashes only.
pub(crate) fn hand_contour(
    instruction: &Instruction,
    centerline: &[Point],
    anchors: &BTreeSet<usize>,
    style: &MarkStyle,
    context: MarkContext<'_>,
    closed: bool,
) -> Element {
    let hand = if closed {
        BandHand::ROUND
    } else {
        band_hand(instruction, style, context)
    };
    let mut base_width = style.width;
    if closed {
        let (short, long) = if instruction.is_outline_face() {
            crate::edges::outline_sides(centerline)
        } else {
            crate::edges::sides(centerline)
        };
        // Test the original width: on small grains and narrow reflections
        // the edge is the visible part of the mark.
        let thin = style.width > 0.5 * short || (long >= 8. * short && style.width > 0.15 * short);
        if !thin
            && crate::media::owns(instruction.weight)
            && !instruction.filled
            && instruction.surface.as_ref().is_some_and(|s| {
                !matches!(
                    s.texture,
                    crate::types::SurfaceTexture::None | crate::types::SurfaceTexture::Solid
                )
            })
        {
            return Element::new("g").attr("class", "media-edge-in-face");
        }
        if short > 0. {
            base_width = base_width.min(short * 0.5);
        }
    }
    let mut stroke = synthesize_contour_by(
        ContourStrokeRequest {
            centerline,
            base_width,
            weight: instruction.weight,
            seed: context.seed_for(instruction),
            closed,
            anchors,
            grid_step: grid_step(instruction.weight, context.canvas),
            wild: context.wild,
            support: instruction_support(instruction, context.support),
            terminal: StrokeTerminal::Taper,
        },
        hand,
        Some(context.canvas.unit()),
    );
    let face_ring = is_face_ring(instruction, style, closed);
    if face_ring {
        sharpen_tips(&mut stroke, centerline, base_width, instruction.primitive);
    }
    let curve = closed && crate::edges::curved(instruction, context, centerline);
    let mut drawn = hand_contour_of(instruction, style, context, face_ring, &stroke, curve);
    if broken_line::cuts(instruction)
        && let Some(dashes) = Dashes::along(
            instruction,
            &stroke.samples,
            centerline,
            style.width,
            context.canvas.unit(),
            closed,
        )
    {
        drawn = dashes.cut(drawn);
    }
    if closed && let Some(mask) = &style.edge_mask {
        return crate::edges::masked(drawn, mask);
    }
    drawn
}

fn is_face_ring(instruction: &Instruction, style: &MarkStyle, closed: bool) -> bool {
    closed && style.fill && crate::accepted_fills::solid_fill(instruction)
}

/// A face tip is fully sharpened below this interior angle and not at all from
/// `TIP_NONE`, with a smooth step between.
const TIP_FULL: f64 = std::f64::consts::FRAC_PI_4;
const TIP_NONE: f64 = std::f64::consts::FRAC_PI_3;
/// The flattest opening the edge is drawn in to: the taper of a sharper tip is
/// no longer than that of this one (4 widths of the edge).
const TIP_SPREAD: f64 = 0.5;

/// Where a face ends in a sharp point, its edge draws in to that point: both
/// banks meet on the tip of the face and open smoothly to their own width.
fn sharpen_tips(
    stroke: &mut ContourStrokeResult,
    centerline: &[Point],
    width: f64,
    primitive: Primitive,
) {
    if matches!(primitive, Primitive::Circle | Primitive::Ellipse) || width <= 0.0 {
        return;
    }
    debug_assert_eq!(stroke.left.len(), centerline.len());
    debug_assert_eq!(stroke.right.len(), centerline.len());
    debug_assert_eq!(stroke.samples.len(), centerline.len());
    // Omit the seam duplicate only for finding corners, never for moving the banks.
    let points = if centerline.len() > 1 && centerline.first() == centerline.last() {
        &centerline[..centerline.len() - 1]
    } else {
        centerline
    };
    let count = points.len();
    if count < 3 {
        return;
    }
    // The direction towards the first point a stroke width away, either way round.
    let arm = |from: usize, step: usize| {
        let origin = points[from];
        let mut at = from;
        for _ in 0..count {
            at = (at + step) % count;
            if (points[at].x - origin.x).dhypot(points[at].y - origin.y) >= width {
                break;
            }
        }
        let (x, y) = (points[at].x - origin.x, points[at].y - origin.y);
        let length = x.dhypot(y).max(1.0e-9);
        (x / length, y / length)
    };
    let winding = broken_line::signed_area(points);
    let angles = (0..count)
        .map(|k| {
            let (a, b) = (arm(k, 1), arm(k, count - 1));
            // Outgoing arm crossed with the reversed incoming arm has
            // the ring's sign at a convex tip. Leave inward notches alone.
            let turn = a.0 * b.1 - a.1 * b.0;
            if turn * winding > 0.0 {
                turn.abs().datan2(a.0 * b.0 + a.1 * b.1)
            } else {
                std::f64::consts::PI
            }
        })
        .collect::<Vec<_>>();
    // Each tip: its point, the taper's opening and how strongly it applies.
    let tips = (0..count)
        .filter(|&k| {
            angles[k] < TIP_NONE
                && angles[k] <= angles[(k + 1) % count]
                && angles[k] <= angles[(k + count - 1) % count]
        })
        .map(|k| {
            let (sin, cos) = (angles[k] * 0.5).dsin_cos();
            let t = ((TIP_NONE - angles[k]) / (TIP_NONE - TIP_FULL)).clamp(0.0, 1.0);
            (
                points[k],
                (2.0 * sin / cos).max(TIP_SPREAD),
                t * t * (3.0 - 2.0 * t),
            )
        })
        .collect::<Vec<_>>();
    if tips.is_empty() {
        return;
    }
    let banks = stroke.left.iter_mut().zip(&mut stroke.right);
    for (((left, right), sample), aim) in banks.zip(&mut stroke.samples).zip(centerline) {
        let mut open: f64 = 1.0;
        for (tip, spread, strength) in &tips {
            let x = ((aim.x - tip.x).dhypot(aim.y - tip.y) * spread / width).min(2.0);
            open = open.min(1.0 - strength * (1.0 - (x - x * x * 0.25)));
        }
        if open < 1.0 {
            let center = Point::new((left.x + right.x) * 0.5, (left.y + right.y) * 0.5);
            let drawn = Point::new(
                aim.x + (center.x - aim.x) * open,
                aim.y + (center.y - aim.y) * open,
            );
            for bank in [left, right] {
                *bank = Point::new(
                    drawn.x + (bank.x - center.x) * open,
                    drawn.y + (bank.y - center.y) * open,
                );
            }
            sample.point = drawn;
            sample.width *= open;
        }
    }
}

/// The paint of one performed contour stroke.
fn hand_contour_of(
    instruction: &Instruction,
    style: &MarkStyle,
    context: MarkContext<'_>,
    face_ring: bool,
    stroke: &ContourStrokeResult,
    curve: bool,
) -> Element {
    let closed = stroke.closed;
    if !closed && sweeps_flat(instruction) {
        let points = stroke
            .samples
            .iter()
            .map(|sample| sample.point)
            .collect::<Vec<_>>();
        let energies = stroke
            .samples
            .iter()
            .map(|sample| sample.energy)
            .collect::<Vec<_>>();
        if let Some(band) = flat_band(FlatBandRequest {
            centerline: &points,
            energies: &energies,
            hold: FlatHold::Turning,
            base_width: style.width,
            weight: instruction.weight,
            seed: context.seed_for(instruction),
            support: instruction_support(instruction, context.support),
            scale: context.canvas.unit() / 1000.0,
            brush_size: open_band_width(instruction, context.canvas),
            fine_streaks: true,
        }) {
            let mut group = Element::new("g")
                .attr(
                    "class",
                    format!(
                        "contour-stroke-v1 controls-{} events-{}",
                        stroke.samples.len(),
                        stroke.event_count
                    ),
                )
                .attr("opacity", format_number(style.stroke_opacity));
            group.push(flat_band_element(&band, &style.color, "flat-brush-v1"));
            return with_texture_filter(group, instruction.weight, context.use_filters);
        }
    }
    let banks = if stroke.closed {
        crate::media::Banks::Ring { curve }
    } else {
        crate::media::Banks::Open
    };
    if crate::media::owns(instruction.weight) && context.profile != SvgProfile::Compat {
        // A filled face of these media carries its own edge (`media::fill`).
        if face_ring {
            return Element::new("g").attr("class", "media-edge-in-face");
        }
        let _ids = crate::media::MarkIds::enter(format!(
            "c{}-{}",
            context.instruction_index, context.mark_index
        ));
        return crate::media::stroke(
            instruction.weight,
            &stroke.left,
            &stroke.right,
            banks,
            &style.color,
            style.stroke_opacity,
            context.seed_for(instruction),
            context.canvas.unit(),
            instruction.surface_intensity,
        );
    }
    let ring_or_banks = || {
        if face_ring {
            face_ring_path(stroke, curve)
        } else {
            bank_path(stroke, curve)
        }
    };
    if instruction.weight == Weight::OilPaint {
        let mut result = oil_paint_stroke(
            ring_or_banks(),
            &stroke.left,
            &stroke.right,
            if face_ring {
                OilPaintStyle::filled(
                    &style.color,
                    style.stroke_opacity,
                    instruction.surface_intensity,
                    context.canvas,
                )
            } else {
                OilPaintStyle::stroke(&style.color, style.stroke_opacity, context.canvas)
            }
            .around_face(face_ring),
            context.seed_for(instruction),
            banks,
        );
        if instruction.surface_intensity == SurfaceIntensity::Dense && !face_ring {
            result.push(crate::media::dense_stroke_accents(
                instruction.weight,
                &stroke.left,
                &stroke.right,
                banks,
                &style.color,
                context.canvas.unit(),
            ));
        }
        return result;
    }
    with_texture_filter(
        Element::new("g")
            .attr(
                "class",
                format!(
                    "contour-stroke-v1 controls-{} events-{}",
                    stroke.samples.len(),
                    stroke.event_count
                ),
            )
            .tap(|group| {
                if instruction.weight == Weight::Computer {
                    // A computer contour is drawn by its lattice cells alone
                    // (render engine 84).
                    for cell in computer_cells(
                        &sample_cells(&stroke.samples),
                        grid_step(instruction.weight, context.canvas),
                        &style.color,
                        closed,
                    ) {
                        group.push(cell);
                    }
                } else {
                    group.push(
                        Element::new("path")
                            .attr("d", ring_or_banks())
                            .attr("fill", &style.color)
                            .attr("fill-opacity", format_number(style.stroke_opacity))
                            .attr(
                                "fill-rule",
                                if closed && !face_ring {
                                    "evenodd"
                                } else {
                                    "nonzero"
                                },
                            )
                            .attr("stroke", "none"),
                    );
                    if instruction.weight == Weight::Pen
                        && instruction.surface_intensity == SurfaceIntensity::Dense
                        && !face_ring
                    {
                        group.push(crate::media::dense_stroke_accents(
                            instruction.weight,
                            &stroke.left,
                            &stroke.right,
                            banks,
                            &style.color,
                            context.canvas.unit(),
                        ));
                    }
                }
            }),
        instruction.weight,
        context.use_filters,
    )
}

trait ElementTap {
    fn tap(self, action: impl FnOnce(&mut Self)) -> Self;
}

impl ElementTap for Element {
    fn tap(mut self, action: impl FnOnce(&mut Self)) -> Self {
        action(&mut self);
        self
    }
}

pub(crate) fn cloudform_path(points: &[Point]) -> String {
    if points.len() < 3 {
        return closed_subpath(points);
    }
    let count = points.len();
    let mut path = String::with_capacity(count * 72 + 16);
    path.push_str("M ");
    write_number(&mut path, points[0].x);
    path.push(' ');
    write_number(&mut path, points[0].y);
    for index in 0..count {
        let p0 = points[(index + count - 1) % count];
        let p1 = points[index];
        let p2 = points[(index + 1) % count];
        let p3 = points[(index + 2) % count];
        let c1 = Point::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
        let c2 = Point::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
        path.push_str(" C");
        for value in [c1.x, c1.y, c2.x, c2.y, p2.x, p2.y] {
            path.push(' ');
            write_number(&mut path, value);
        }
    }
    path.push_str(" Z");
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tip_stroke(points: &[Point], weight: Weight) -> ContourStrokeResult {
        crate::stroke::synthesize_contour(ContourStrokeRequest {
            centerline: points,
            base_width: 12.,
            weight,
            seed: 431,
            closed: true,
            anchors: &BTreeSet::new(),
            grid_step: 0.,
            wild: false,
            support: crate::support::DEFAULT_SUPPORT,
            terminal: StrokeTerminal::Taper,
        })
    }

    fn triangle_rule(weight: &str, filled: bool) -> String {
        use crate::types::{RenderOptions, RenderRequest};
        let score = serde_json::from_str(&format!(r#"{{"instructions":[{{"primitive":"triangle","position":[0.43,0.15],"size":[0.14,0.7],"weight":"{weight}","color":"blue","filled":{filled}}}]}}"#)).unwrap();
        let svg = crate::render::render(RenderRequest {
            score,
            options: RenderOptions {
                resolved_color_map: std::collections::BTreeMap::from([(
                    "blue".to_owned(),
                    "#2468ac".to_owned(),
                )]),
                catalog_id: None,
                canvas: CanvasSize::new(1000., 1000.),
                canvas_aspect_id: "square".to_owned(),
                svg_profile: SvgProfile::Compat,
                render_seed: Some(431),
                composition_seed: None,
                wild: false,
                error_policy: Default::default(),
            },
        })
        .unwrap()
        .svg;
        let ring = svg
            .split("<path ")
            .skip(1)
            .filter_map(|s| s.split_once('>'))
            .map(|(tag, _)| tag)
            .find(|tag| tag.matches("M ").count() == 2 && tag.contains("fill-rule="))
            .expect("two banks");
        ring.split_once("fill-rule=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn face_tip_tapers_the_banks_and_samples_locally() {
        let tip = Point::new(0., 0.);
        let points = [
            tip,
            Point::new(2., 20.),
            Point::new(6., 60.),
            Point::new(20., 200.),
            Point::new(-20., 200.),
            Point::new(-6., 60.),
            Point::new(-2., 20.),
            tip,
        ];
        for (weight, name) in [
            (Weight::OilPaint, "oil_paint"),
            (Weight::Gouache, "gouache"),
        ] {
            assert_eq!(triangle_rule(name, true), "nonzero");
            let before = tip_stroke(&points, weight);
            let mut after = before.clone();
            sharpen_tips(&mut after, &points, 12., Primitive::Triangle);
            for i in [0, 7] {
                assert_eq!(
                    (after.left[i], after.right[i], after.samples[i].point),
                    (tip, tip, tip)
                );
                assert_eq!(after.samples[i].width, 0.);
            }
            assert!(after.samples[1].width < before.samples[1].width);
            assert_eq!(after.left[2..6], before.left[2..6]);
            assert_eq!(after.right[2..6], before.right[2..6]);
            assert_eq!(after.samples[2..6], before.samples[2..6]);
        }
    }

    #[test]
    fn face_tip_preserves_sixty_degrees_and_round_ends() {
        for (primitive, x) in [
            (Primitive::Triangle, 100.),
            (Primitive::Circle, 10.),
            (Primitive::Ellipse, 10.),
        ] {
            // Even a sharp local sample on a round shape must not taper.
            let points = [
                Point::new(0., 0.),
                Point::new(x, 173.20508075688772),
                Point::new(-x, 173.20508075688772),
            ];
            let before = tip_stroke(&points, Weight::OilPaint);
            let mut after = before.clone();
            sharpen_tips(&mut after, &points, 12., primitive);
            assert_eq!(after, before);
        }
    }

    #[test]
    fn face_tip_leaves_an_inward_notch_in_either_winding() {
        let mut points = [
            Point::new(0., 0.),
            Point::new(90., 0.),
            Point::new(100., 120.),
            Point::new(110., 0.),
            Point::new(200., 0.),
            Point::new(200., 200.),
            Point::new(0., 200.),
        ];
        for i in [2, 4] {
            let before = tip_stroke(&points, Weight::OilPaint);
            let mut after = before.clone();
            sharpen_tips(&mut after, &points, 12., Primitive::Polygon);
            assert_eq!(after.samples[i], before.samples[i]);
            assert_eq!(after.left[i], before.left[i]);
            assert_eq!(after.right[i], before.right[i]);
            points.reverse();
        }
    }

    #[test]
    fn face_tip_keeps_unfilled_outlines_evenodd() {
        for name in ["oil_paint", "gouache"] {
            assert_eq!(triangle_rule(name, false), "evenodd");
        }
    }

    #[test]
    fn varied_line_keeps_the_hand() {
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let start = Point::new(100.0, 500.0);
        let end = Point::new(900.0, 500.0);
        let instruction = instruction(
            r#""primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"weight":"pencil""#,
            r#""quality":"wave","frequency":"medium","amplitude":"medium""#,
        );
        let count = stroke_sample_count(800.0, canvas);
        let path = open_line_with_variation(
            start,
            end,
            instruction.variation.as_ref().unwrap(),
            42,
            amplitude(&instruction, canvas),
            canvas,
        );
        let mut varied = resample_line(&path, count);
        let before = varied.clone();
        let request = StrokeRequest {
            start,
            end,
            base_width: 1.5,
            weight: Weight::Pencil,
            seed: 42,
            sample_count: count,
            wild: false,
            grid_step: 0.0,
            support: crate::support::DEFAULT_SUPPORT,
        };
        let hand = synthesize_line(request, BandHand::ROUND, Some(canvas.unit()));
        add_line_hand(&mut varied, &hand.samples, start, end);
        assert_eq!(varied.first(), Some(&start));
        assert_eq!(varied.last(), Some(&end));
        assert!(
            varied
                .iter()
                .zip(before)
                .any(|(a, b)| (a.y - b.y).abs() > 0.01)
        );
    }

    fn instruction(fields: &str, variation: &str) -> Instruction {
        serde_json::from_str(&format!(
            r#"{{{fields},"variation":{{{variation},"dimensions":["position_x","position_y"]}}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn a_line_variation_strays_by_a_share_of_its_wavelength_above_the_tool_width() {
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let pen_line = r#""primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"weight":"pen""#;
        // The slow medium wave uses the square root of the frequency ratio.
        let wave = instruction(
            pen_line,
            r#""quality":"wave","frequency":"slow","amplitude":"medium""#,
        );
        assert!((amplitude(&wave, canvas) - 0.054 * 800.0 / 6.0 * 3.0_f64.sqrt()).abs() < 1.0e-9);
        // High fine noise remains above the pen's 0.35 widths.
        let noise = instruction(
            pen_line,
            r#""quality":"perlin","frequency":"high","amplitude":"fine""#,
        );
        assert!(
            (amplitude(&noise, canvas) - 1.7 * 0.032 * 800.0 / 6.0 * (6.0_f64 / 14.0).sqrt()).abs()
                < 1.0e-9
        );
        assert!(amplitude(&noise, canvas) > 0.35 * mark_width(&noise, canvas));
        // An arc uses its actual length with the same wavelength rule.
        let arc = instruction(
            r#""primitive":"arc","center":[0.5,0.5],"radius":0.3,"angle_start":0,"angle_end":180,"weight":"pen""#,
            r#""quality":"wave","frequency":"slow","amplitude":"medium""#,
        );
        assert!(
            (amplitude_for_length(&arc, canvas, std::f64::consts::PI * 300.0)
                - 0.054 * std::f64::consts::PI * 300.0 / 6.0 * 3.0_f64.sqrt())
            .abs()
                < 1.0e-9
        );
        // A short thick brush line keeps its width-based value as the floor.
        let short = instruction(
            r#""primitive":"line","from":[0.45,0.5],"to":[0.55,0.5],"weight":"brush_thick""#,
            r#""quality":"wave","frequency":"slow","amplitude":"fine""#,
        );
        assert_eq!(amplitude(&short, canvas), 0.35 * mark_width(&short, canvas));
    }

    #[test]
    fn perlin_gain_is_capped_before_open_and_periodic_offsets() {
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let mark = instruction(
            r#""primitive":"line","from":[0.49,0.5],"to":[0.51,0.5],"weight":"watercolor","thinness":"thick""#,
            r#""quality":"perlin","frequency":"slow","amplitude":"broad""#,
        );
        let variation = mark.variation.as_ref().unwrap();
        let amount = amplitude(&mark, canvas);
        assert!((amount - 8.0).abs() < 1e-8);
        assert!((amplitude_for_length(&mark, canvas, 20.0) - 8.0).abs() < 1e-8);
        for i in 0..=100 {
            let t = f64::from(i) / 100.0;
            assert!(
                crate::geometry::sample_offset(t, variation, 42, i as usize, amount).abs()
                    <= 8.0 + 1e-9
            );
            assert!(
                crate::geometry::sample_offset_periodic(t, variation, 42, i as usize, amount).abs()
                    <= 8.0 + 1e-9
            );
        }
    }

    #[test]
    fn a_computer_centerline_lays_its_cells_within_a_cell_of_the_path() {
        let step = 18.0;
        // Two periods of a 40px sine over 600px, as a varied centerline is drawn.
        let wave = (0..=120)
            .map(|index| {
                let x = 100.0 + 5.0 * f64::from(index);
                let phase = std::f64::consts::TAU * (x - 100.0) / 300.0;
                Point::new(x, 500.0 + 40.0 * phase.dsin())
            })
            .collect::<Vec<_>>();
        let distance = |point: Point| {
            wave.windows(2)
                .map(|pair| {
                    let (a, b) = (pair[0], pair[1]);
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / (dx * dx + dy * dy))
                        .clamp(0.0, 1.0);
                    (point.x - a.x - t * dx).dhypot(point.y - a.y - t * dy)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let cells = centerline_cells(&wave, 31, step);
        assert_eq!(cells.len(), 31);
        assert_eq!(cells[0], (wave[0], 0.0));
        assert_eq!(cells[30], (wave[120], 0.0));
        for &(cell, moved) in &cells[1..30] {
            assert_eq!(
                cell,
                Point::new(lattice(cell.x, step), lattice(cell.y, step))
            );
            assert!(moved > 0.0 && moved <= step / 2.0 * std::f64::consts::SQRT_2 + 1.0e-9);
            assert!(distance(cell) <= moved + 1.0e-9);
        }
    }
}
