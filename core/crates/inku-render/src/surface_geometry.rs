//! Pure contour and scan geometry used by surface painting.

use inku_score::math::DetFloat;

use crate::cloudform::{CloudformRequest, generate_cloudform_contour, sample_closed_catmull_rom};
use crate::determinism::{SaltedStream, hash01};
use crate::geometry::{
    circle_points, crescent_contour_points, ellipse_perimeter, point_to_pixels, polygon_points,
    size_to_pixels, stroke_sample_count,
};
use crate::mark_geometry::MarkGeometry;
use crate::marks::{MarkContext, geometry_point, geometry_points};
use crate::types::{Instruction, Point, Seed};

/// Pixel bounds of a closed shape's own geometry.
///
/// Lines, open Arcs and, without a group transform, crescents have none here;
/// [`mark_bbox`] bounds the latter two for the extent check.
pub(crate) fn shape_bbox(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<(f64, f64, f64, f64)> {
    if instruction.is_outline_face() || !context.geometry_transform.is_identity() {
        let contour = stated_contour(geometry, instruction, context)?;
        let min_x = contour
            .iter()
            .map(|point| point.x)
            .fold(f64::INFINITY, f64::min);
        let max_x = contour
            .iter()
            .map(|point| point.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = contour
            .iter()
            .map(|point| point.y)
            .fold(f64::INFINITY, f64::min);
        let max_y = contour
            .iter()
            .map(|point| point.y)
            .fold(f64::NEG_INFINITY, f64::max);
        return Some((min_x, min_y, max_x - min_x, max_y - min_y));
    }
    let canvas = context.canvas;
    match geometry {
        MarkGeometry::Circle { center, radius } | MarkGeometry::Polygon { center, radius, .. } => {
            let center = point_to_pixels(center, canvas);
            let radius = radius * canvas.unit();
            Some((
                center.x - radius,
                center.y - radius,
                radius * 2.0,
                radius * 2.0,
            ))
        }
        MarkGeometry::Ellipse { center, size } => {
            let center = point_to_pixels(center, canvas);
            let size = size_to_pixels(size, canvas);
            Some((
                center.x - size.x / 2.0,
                center.y - size.y / 2.0,
                size.x,
                size.y,
            ))
        }
        MarkGeometry::Cloudform { center, size } => {
            let center = point_to_pixels(center, canvas);
            let size = size_to_pixels(size, canvas);
            Some((
                center.x - size.x * 0.56,
                center.y - size.y * 0.56,
                size.x * 1.12,
                size.y * 1.12,
            ))
        }
        MarkGeometry::Square { position, size } | MarkGeometry::Triangle { position, size } => {
            let position = point_to_pixels(position, canvas);
            let size = size_to_pixels(size, canvas);
            Some((position.x, position.y, size.x, size.y))
        }
        MarkGeometry::Line { .. }
        | MarkGeometry::FreeLine { .. }
        | MarkGeometry::Arc(_)
        | MarkGeometry::Crescent { .. } => None,
    }
}

/// Pixel bounds of one performed mark's own geometry, after its group transform.
///
/// Lines have none: a stroke keeps at most `STROKE_SAMPLE_MAX` samples, so a
/// long line costs no more than a short one. Nor do free lines, whose paths
/// keep at most 512 points (`free_line.rs`). Arcs are bounded by their circle
/// or crescent box; every other primitive uses [`shape_bbox`].
pub(crate) fn mark_bbox(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<(f64, f64, f64, f64)> {
    let canvas = context.canvas;
    let (center, half) = match geometry {
        _ if instruction.is_outline_face() => return shape_bbox(geometry, instruction, context),
        MarkGeometry::Line { .. } | MarkGeometry::FreeLine { .. } => return None,
        MarkGeometry::Crescent { center, size } => {
            let size = size_to_pixels(size, canvas);
            (
                point_to_pixels(center, canvas),
                Point::new(size.x / 2.0, size.y / 2.0),
            )
        }
        MarkGeometry::Arc(arc) => {
            let radius = arc.radius * canvas.unit();
            (
                point_to_pixels(arc.center, canvas),
                Point::new(radius, radius),
            )
        }
        _ => return shape_bbox(geometry, instruction, context),
    };
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
        geometry_point(
            instruction,
            context,
            Point::new(center.x + x * half.x, center.y + y * half.y),
        )
    });
    let (mut min, mut max) = (corners[0], corners[0]);
    for corner in &corners[1..] {
        min = Point::new(min.x.min(corner.x), min.y.min(corner.y));
        max = Point::new(max.x.max(corner.x), max.y.max(corner.y));
    }
    Some((min.x, min.y, max.x - min.x, max.y - min.y))
}

/// Bounds for the extent guard: an open arc uses only its swept stroke.
pub(crate) fn mark_extent_bbox(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<(f64, f64, f64, f64)> {
    let MarkGeometry::Arc(arc) = geometry else {
        return mark_bbox(geometry, instruction, context);
    };
    let center = point_to_pixels(arc.center, context.canvas);
    let radius = arc.radius * context.canvas.unit();
    let point = |degrees: f64| {
        let angle = degrees.to_radians();
        Point::new(
            center.x + angle.dcos() * radius,
            center.y - angle.dsin() * radius,
        )
    };
    let lo = arc.start.min(arc.end);
    let hi = arc.start.max(arc.end);
    let mut min = point(lo);
    let mut max = min;
    let mut include = |p: Point| {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    };
    include(point(hi));
    let span = hi - lo;
    let start = lo.rem_euclid(360.0);
    for angle in [0.0_f64, 90.0, 180.0, 270.0] {
        let offset = (angle - start).rem_euclid(360.0);
        if span >= 360.0 || (offset > 0.0 && offset < span) {
            include(point(angle));
        }
    }
    let corners = [
        Point::new(min.x, min.y),
        Point::new(max.x, min.y),
        Point::new(max.x, max.y),
        Point::new(min.x, max.y),
    ]
    .map(|p| geometry_point(instruction, context, p));
    let (mut min, mut max) = (corners[0], corners[0]);
    for corner in &corners[1..] {
        min = Point::new(min.x.min(corner.x), min.y.min(corner.y));
        max = Point::new(max.x.max(corner.x), max.y.max(corner.y));
    }
    Some((min.x, min.y, max.x - min.x, max.y - min.y))
}

/// The varied contour the mark's own edge is drawn from, so that the surface
/// meets it. `None` where the edge does not vary or is drawn another way.
fn swayed_mark_contour(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
    stated: bool,
) -> Option<Vec<Point>> {
    let canvas = context.canvas;
    if instruction.weight.is_geometric_pen()
        && context.geometry_transform.is_identity()
        && matches!(
            geometry,
            MarkGeometry::Circle { .. } | MarkGeometry::Ellipse { .. }
        )
    {
        return None;
    }
    let variation = instruction
        .variation
        .as_ref()
        .filter(|variation| crate::determinism::needs_contour_variation(variation))?;
    let round = |center: Point, rx: f64, ry: f64, perimeter: f64| {
        let mut count = stroke_sample_count(perimeter, canvas);
        if !context.geometry_transform.is_identity() {
            let provisional = circle_points(center, rx, ry, count);
            let moved = geometry_points(instruction, context, &provisional);
            let length = crate::mark_paths::measured_path_length(&moved, true);
            count = count.max(stroke_sample_count(length, canvas));
        }
        crate::geometry::varied_round(
            &circle_points(center, rx, ry, count),
            center,
            variation,
            context.seed_for(instruction),
            crate::mark_paths::amplitude_for_length(instruction, canvas, perimeter),
            (2. * rx, 2. * ry),
        )
    };
    let corners = |corners: Vec<Point>| {
        let length = crate::mark_paths::measured_path_length(&corners, true);
        let corners = if stated {
            corners
        } else {
            crate::page_edge::face(instruction, context, corners)
        };
        crate::geometry::edge_contour_with_anchors(
            &corners,
            Some(variation),
            context.seed_for(instruction),
            crate::mark_paths::amplitude_for_length(instruction, canvas, length),
            canvas,
        )
        .points
    };
    Some(match geometry {
        MarkGeometry::Circle { center, radius } => {
            let radius = radius * canvas.unit();
            round(
                point_to_pixels(center, canvas),
                radius,
                radius,
                std::f64::consts::TAU * radius,
            )
        }
        MarkGeometry::Ellipse { center, size } => {
            let size = size_to_pixels(size, canvas);
            let (rx, ry) = (size.x / 2.0, size.y / 2.0);
            round(
                point_to_pixels(center, canvas),
                rx,
                ry,
                ellipse_perimeter(rx, ry),
            )
        }
        MarkGeometry::Square { position, size } => {
            let p = point_to_pixels(position, canvas);
            let s = size_to_pixels(size, canvas);
            corners(vec![
                p,
                Point::new(p.x + s.x, p.y),
                Point::new(p.x + s.x, p.y + s.y),
                Point::new(p.x, p.y + s.y),
            ])
        }
        MarkGeometry::Triangle { position, size } => {
            let p = point_to_pixels(position, canvas);
            let s = size_to_pixels(size, canvas);
            corners(vec![
                Point::new(p.x + s.x / 2.0, p.y),
                Point::new(p.x, p.y + s.y),
                Point::new(p.x + s.x, p.y + s.y),
            ])
        }
        MarkGeometry::Polygon {
            center,
            radius,
            sides,
        } => corners(polygon_points(
            point_to_pixels(center, canvas),
            radius * canvas.unit(),
            sides,
            0.0,
        )),
        _ => return None,
    })
}

/// The closed outline a surface fills, in pixels after the group transform, as
/// it is drawn: a face that reaches the paper's edge goes on past it (I-866).
///
/// Lines and open Arcs have none.
pub(crate) fn surface_contour(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<Vec<Point>> {
    contour(geometry, instruction, context, false)
}

/// [`surface_contour`] as the Score states it, which is where the mark is.
pub(crate) fn stated_contour(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<Vec<Point>> {
    contour(geometry, instruction, context, true)
}

fn contour(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
    stated: bool,
) -> Option<Vec<Point>> {
    let canvas = context.canvas;
    if let Some(points) = crate::mix::followed(instruction, stated) {
        return Some(points);
    }
    if instruction.is_outline_face() {
        return Some(crate::marks::outline_contour(instruction, context, stated));
    }
    if let Some(points) = swayed_mark_contour(geometry, instruction, context, stated) {
        return Some(if context.geometry_transform.is_identity() {
            points
        } else {
            geometry_points(instruction, context, &points)
        });
    }
    let contour = match geometry {
        MarkGeometry::Circle { center, radius } => {
            let center = point_to_pixels(center, canvas);
            let radius = radius * canvas.unit();
            Some(circle_points(
                center,
                radius,
                radius,
                stroke_sample_count(std::f64::consts::TAU * radius, canvas),
            ))
        }
        MarkGeometry::Ellipse { center, size } => {
            let center = point_to_pixels(center, canvas);
            let size = size_to_pixels(size, canvas);
            let rx = size.x / 2.0;
            let ry = size.y / 2.0;
            Some(circle_points(
                center,
                rx,
                ry,
                stroke_sample_count(ellipse_perimeter(rx, ry), canvas),
            ))
        }
        MarkGeometry::Square { position, size } => {
            let position = point_to_pixels(position, canvas);
            let size = size_to_pixels(size, canvas);
            Some(vec![
                position,
                Point::new(position.x + size.x, position.y),
                Point::new(position.x + size.x, position.y + size.y),
                Point::new(position.x, position.y + size.y),
            ])
        }
        MarkGeometry::Triangle { position, size } => {
            // The surface winds the other way round from the mark's own corners.
            let position = point_to_pixels(position, canvas);
            let size = size_to_pixels(size, canvas);
            Some(vec![
                Point::new(position.x + size.x / 2.0, position.y),
                Point::new(position.x + size.x, position.y + size.y),
                Point::new(position.x, position.y + size.y),
            ])
        }
        MarkGeometry::Polygon {
            center,
            radius,
            sides,
        } => Some(polygon_points(
            point_to_pixels(center, canvas),
            radius * canvas.unit(),
            sides,
            0.0,
        )),
        MarkGeometry::Cloudform { center, size } => {
            let controls = generate_cloudform_contour(CloudformRequest {
                center: point_to_pixels(center, canvas),
                size: size_to_pixels(size, canvas),
                performance_seed: Some(context.shape_seed_for(instruction)),
                instruction_index: context.cloud_place().0,
                mark_index: context.cloud_place().1,
                variation: instruction.variation.as_ref(),
                weight: instruction.weight,
                point_count: 49,
            });
            Some(sample_closed_catmull_rom(&controls, 5))
        }
        MarkGeometry::Crescent { center, size } => Some(crescent_contour_points(
            point_to_pixels(center, canvas),
            size_to_pixels(size, canvas),
            25,
        )),
        MarkGeometry::Line { .. } | MarkGeometry::FreeLine { .. } | MarkGeometry::Arc(_) => None,
    };
    let contour = contour.map(|points| match geometry {
        MarkGeometry::Square { .. }
        | MarkGeometry::Triangle { .. }
        | MarkGeometry::Polygon { .. }
            if !stated =>
        {
            crate::page_edge::face(instruction, context, points)
        }
        _ => points,
    });
    contour.map(|points| {
        if !context.geometry_transform.is_identity() {
            geometry_points(instruction, context, &points)
        } else {
            points
        }
    })
}

pub(crate) fn winding(p: Point, points: &[Point]) -> i32 {
    let mut n = 0;
    for (j, a) in points.iter().enumerate() {
        let b = points[(j + 1) % points.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            n += if b.y > a.y { 1 } else { -1 };
        }
    }
    n
}
pub(crate) fn contains(p: Point, points: &[Point], nonzero: bool) -> bool {
    if nonzero {
        winding(p, points) != 0
    } else {
        point_in_polygon(p, points)
    }
}

/// Reduce crossings to the boundaries of visible intervals. Ordinary shapes
/// retain their original sorted pairs, including ties.
pub(crate) fn crossings(mut hits: Vec<(f64, i32)>, nonzero: bool) -> Vec<f64> {
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut n = 0;
    hits.into_iter()
        .filter_map(|(x, step)| {
            let before = n;
            n += step;
            (!nonzero || before == 0 || n == 0).then_some(x)
        })
        .collect()
}

#[test]
fn overlapping_turns_keep_their_stipples_and_hatches() {
    let rect = [
        Point::new(0., 0.),
        Point::new(3., 0.),
        Point::new(3., 2.),
        Point::new(0., 2.),
    ];
    let path = [rect, rect].concat();
    let p = Point::new(1., 1.);
    assert!(!contains(p, &path, false));
    assert!(contains(p, &path, true));
    assert_eq!(
        line_spans(true, &path, p, Point::new(1., 0.)),
        vec![(-1., 2.)]
    );
}

pub(crate) fn point_in_polygon(point: Point, contour: &[Point]) -> bool {
    let mut inside = false;
    for index in 0..contour.len() {
        let a = contour[index];
        let b = contour[(index + 1) % contour.len()];
        if (a.y > point.y) != (b.y > point.y) {
            let t = (point.y - a.y) / (b.y - a.y);
            if point.x < a.x + (b.x - a.x) * t {
                inside = !inside;
            }
        }
    }
    inside
}

pub(crate) fn scanline_segments(
    nonzero: bool,
    contour: &[Point],
    angle: f64,
    spacing: f64,
    seed: Seed,
) -> Vec<(usize, Point, Point)> {
    let direction = Point::new(angle.dcos(), angle.dsin());
    let normal = Point::new(-direction.y, direction.x);
    let projections = contour
        .iter()
        .map(|point| point.x * normal.x + point.y * normal.y)
        .collect::<Vec<_>>();
    let low = projections.iter().copied().fold(f64::INFINITY, f64::min);
    let high = projections
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let mut offset = low + spacing * 0.5;
    let mut index = 0_usize;
    let mut result = Vec::new();
    while offset < high && index < 4096 {
        let mut hits = Vec::new();
        for edge in 0..contour.len() {
            let a = contour[edge];
            let b = contour[(edge + 1) % contour.len()];
            let da = a.x * normal.x + a.y * normal.y - offset;
            let db = b.x * normal.x + b.y * normal.y - offset;
            if (da <= 0.0 && db > 0.0) || (db <= 0.0 && da > 0.0) {
                let t = da / (da - db);
                let point = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                hits.push((
                    point.x * direction.x + point.y * direction.y,
                    if db > da { 1 } else { -1 },
                ));
            }
        }
        let hits = crossings(hits, nonzero);
        for pair in (0..hits.len().saturating_sub(1)).step_by(2) {
            let start = Point::new(
                normal.x * offset + direction.x * hits[pair],
                normal.y * offset + direction.y * hits[pair],
            );
            let end = Point::new(
                normal.x * offset + direction.x * hits[pair + 1],
                normal.y * offset + direction.y * hits[pair + 1],
            );
            result.push((index, start, end));
        }
        let step = 1.0 + (hash01(index as i64, seed, "fill-spacing") - 0.5) * 0.24;
        offset += spacing * step;
        index += 1;
    }
    result
}

pub(crate) fn line_spans(
    nonzero: bool,
    contour: &[Point],
    point: Point,
    direction: Point,
) -> Vec<(f64, f64)> {
    let mut hits = Vec::new();
    for edge in 0..contour.len() {
        let a = contour[edge];
        let b = contour[(edge + 1) % contour.len()];
        let edge_vector = Point::new(b.x - a.x, b.y - a.y);
        let denominator = direction.x * edge_vector.y - direction.y * edge_vector.x;
        if denominator.abs() < 1.0e-12 {
            continue;
        }
        let delta = Point::new(a.x - point.x, a.y - point.y);
        let edge_t = (delta.x * direction.y - delta.y * direction.x) / denominator;
        if !(0.0..1.0).contains(&edge_t) {
            continue;
        }
        hits.push((
            (delta.x + edge_vector.x * edge_t) * direction.x
                + (delta.y + edge_vector.y * edge_t) * direction.y,
            if denominator > 0. { 1 } else { -1 },
        ));
    }
    let hits = crossings(hits, nonzero);
    (0..hits.len().saturating_sub(1))
        .step_by(2)
        .map(|index| (hits[index], hits[index + 1]))
        .collect()
}

pub(crate) fn scatter(nonzero: bool, contour: &[Point], count: usize, seed: Seed) -> Vec<Point> {
    if count == 0 || contour.len() < 3 {
        return Vec::new();
    }
    let angle = hash01(0, seed, "fill-angle") * std::f64::consts::PI;
    let min_x = contour
        .iter()
        .map(|point| point.x)
        .fold(f64::INFINITY, f64::min);
    let max_x = contour
        .iter()
        .map(|point| point.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = contour
        .iter()
        .map(|point| point.y)
        .fold(f64::INFINITY, f64::min);
    let max_y = contour
        .iter()
        .map(|point| point.y)
        .fold(f64::NEG_INFINITY, f64::max);
    let diagonal = (max_x - min_x).dhypot(max_y - min_y).max(1.0e-6);
    let rows = ((count as f64 * 1.6).sqrt().round_ties_even() as usize).max(2);
    let spacing = diagonal / rows as f64;
    let segments = scanline_segments(nonzero, contour, angle, spacing, seed);
    let lengths = segments
        .iter()
        .map(|(_, start, end)| (end.x - start.x).dhypot(end.y - start.y))
        .collect::<Vec<_>>();
    let total = lengths.iter().sum::<f64>();
    if total <= 0.0 {
        return Vec::new();
    }
    let normal = Point::new(-angle.dsin(), angle.dcos());
    let mut points = Vec::new();
    let share_stream = SaltedStream::new(seed, "surface-share");
    let u_stream = SaltedStream::new(seed, "surface-u");
    let n_stream = SaltedStream::new(seed, "surface-n");
    for (segment_index, ((_, start, end), length)) in segments.iter().zip(lengths).enumerate() {
        let share = count as f64 * length / total;
        let mut taken = share.floor() as usize;
        if share_stream.unit(segment_index as i64) < share - taken as f64 {
            taken += 1;
        }
        for point_index in 0..taken {
            let salt_index = segment_index * 4096 + point_index;
            let u = (point_index as f64 + u_stream.unit(salt_index as i64)) / taken as f64;
            let point = Point::new(
                start.x + (end.x - start.x) * u,
                start.y + (end.y - start.y) * u,
            );
            let drift = (n_stream.unit(salt_index as i64) - 0.5) * spacing * 0.8;
            let shifted = Point::new(point.x + normal.x * drift, point.y + normal.y * drift);
            points.push(if contains(shifted, contour, nonzero) {
                shifted
            } else {
                point
            });
        }
    }
    points
}
