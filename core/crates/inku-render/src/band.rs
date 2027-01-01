//! A single union of round-ended strokes. March the signed distance field
//! once, so crossings are painted only once and holes have opposite winding.
use inku_score::{Point, math::DetFloat};

fn dist(a: Point, b: Point) -> f64 {
    (b.x - a.x).dhypot(b.y - a.y)
}

// Iterative Douglas–Peucker, including the start point of closed rings.
pub(crate) fn simplify(path: &[Point], epsilon: f64) -> Vec<Point> {
    let last = path.len() - 1;
    let mut stack = vec![(0, last)];
    let mut out = vec![path[0]];
    while let Some((i, j)) = stack.pop() {
        let (a, b) = (path[i], path[j]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = (dx * dx + dy * dy).max(1e-20);
        let mut far = epsilon * epsilon;
        let mut split = None;
        for (k, p) in path.iter().enumerate().take(j).skip(i + 1) {
            let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len).clamp(0., 1.);
            let (x, y) = (p.x - a.x - dx * t, p.y - a.y - dy * t);
            let d = x * x + y * y;
            if d > far {
                far = d;
                split = Some(k);
            }
        }
        if let Some(k) = split {
            stack.push((k, j));
            stack.push((i, k));
        } else {
            out.push(b);
        }
    }
    out
}

// A technical pen has a crisp edge. Textured strokes can use fewer vertices.
pub(crate) const TECHNICAL_OUTLINE: f64 = 0.00005;
pub(crate) const STANDARD_OUTLINE: f64 = 0.00015;

pub(crate) fn rings(
    points: &[Point],
    width: [f64; 2],
    unit: f64,
    outline_tolerance: f64,
) -> Vec<Vec<Point>> {
    let cell = unit * (width[0].min(width[1]) * 0.2).clamp(0.0005, 0.002);
    let points = simplify(points, unit * 0.00003);
    let mut length = vec![0.];
    for pair in points.windows(2) {
        length.push(length.last().unwrap() + dist(pair[0], pair[1]));
    }
    let total = length.last().copied().unwrap().max(1e-10);
    let radius: Vec<_> = length
        .into_iter()
        .map(|s| (width[0] + (width[1] - width[0]) * s / total) * unit * 0.5)
        .collect();
    union_outline(&points, &radius, cell, outline_tolerance)
}
fn union_outline(
    path: &[Point],
    radius: &[f64],
    mut cell: f64,
    outline_tolerance: f64,
) -> Vec<Vec<Point>> {
    use std::collections::BTreeMap;
    let pad = radius.iter().copied().fold(0.0, f64::max) + cell * 3.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in path {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    // Bound memory for long diagonals, off-page paths and extreme aspect ratios.
    cell = cell
        .max(((x1 - x0 + 2. * pad) * (y1 - y0 + 2. * pad) / 1_500_000.).sqrt())
        .max((x1 - x0).max(y1 - y0) / 4096.);
    let pad = pad + cell * 2.;
    let (x0, y0) = (x0 - pad, y0 - pad);
    let nx = ((x1 + pad - x0) / cell).ceil() as usize + 1;
    let ny = ((y1 + pad - y0) / cell).ceil() as usize + 1;
    let mut field = vec![cell * 2.0; nx * ny];
    for i in 0..path.len() - 1 {
        let (a, b) = (path[i], path[i + 1]);
        let reach = radius[i].max(radius[i + 1]) + cell * 2.0;
        let lo = |v: f64, o: f64| ((v - reach - o) / cell).floor().max(0.0) as usize;
        let hi = |v: f64, o: f64, n: usize| (((v + reach - o) / cell).ceil() as usize).min(n - 1);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = (dx * dx + dy * dy).max(1e-12);
        for gy in lo(a.y.min(b.y), y0)..=hi(a.y.max(b.y), y0, ny) {
            for gx in lo(a.x.min(b.x), x0)..=hi(a.x.max(b.x), x0, nx) {
                let p = Point::new(x0 + gx as f64 * cell, y0 + gy as f64 * cell);
                let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len).clamp(0.0, 1.0);
                let d = dist(p, Point::new(a.x + dx * t, a.y + dy * t))
                    - (radius[i] + (radius[i + 1] - radius[i]) * t);
                let slot = &mut field[gy * nx + gx];
                *slot = slot.min(d);
            }
        }
    }
    let mut next: BTreeMap<(usize, usize), (usize, usize)> = BTreeMap::new();
    let mut at: BTreeMap<(usize, usize), Point> = BTreeMap::new();
    for gy in 0..ny - 1 {
        for gx in 0..nx - 1 {
            let corners = [(gx, gy), (gx + 1, gy), (gx + 1, gy + 1), (gx, gy + 1)];
            let mut crossings = Vec::new();
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                let (va, vb) = (field[a.1 * nx + a.0], field[b.1 * nx + b.0]);
                if (va < 0.0) == (vb < 0.0) {
                    continue;
                }
                let key = (a.1.min(b.1) * nx + a.0.min(b.0), usize::from(a.0 == b.0));
                let t = va / (va - vb);
                at.insert(
                    key,
                    Point::new(
                        x0 + (a.0 as f64 + (b.0 as f64 - a.0 as f64) * t) * cell,
                        y0 + (a.1 as f64 + (b.1 as f64 - a.1 as f64) * t) * cell,
                    ),
                );
                crossings.push((key, va < 0.0));
            }
            for i in 0..crossings.len() {
                if crossings[i].1 {
                    let to = crossings[(i + 1) % crossings.len()].0;
                    next.insert(crossings[i].0, to);
                }
            }
        }
    }
    let mut out = Vec::new();
    while let Some((&start, _)) = next.iter().next() {
        let mut ring = Vec::new();
        let mut key = start;
        while let Some(to) = next.remove(&key) {
            ring.push(at[&key]);
            key = to;
        }
        if ring.len() >= 3 {
            ring.push(ring[0]);
            let mut simple = simplify(&ring, outline_tolerance);
            simple.pop();
            if simple.len() >= 3 {
                out.push(simple);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_ring_outer_chords_stay_close_to_the_circle() {
        let unit = 1000.;
        let center = Point::new(unit * 0.5, unit * 0.5);
        let mut path = crate::geometry::circle_points(center, 0.45 * unit, 0.45 * unit, 1024);
        path.push(path[0]);
        for ratio in [TECHNICAL_OUTLINE, STANDARD_OUTLINE] {
            let tolerance = unit * ratio;
            let rings = rings(&path, [0.05; 2], unit, tolerance);
            assert_eq!(rings.len(), 2);
            let outer = rings
                .iter()
                .find(|ring| dist(ring[0], center) > 0.45 * unit)
                .unwrap();
            for (&p, &q) in outer.iter().zip(outer.iter().cycle().skip(1)) {
                // The farthest point is an endpoint, the nearest is the clamped projection.
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let t = (((center.x - p.x) * dx + (center.y - p.y) * dy)
                    / (dx * dx + dy * dy).max(1e-20))
                .clamp(0., 1.);
                for point in [p, Point::new(p.x + t * dx, p.y + t * dy)] {
                    let error = (dist(center, point) - unit * 0.475).abs();
                    assert!(
                        error <= tolerance + unit * 0.00005,
                        "{point:?}: {error} at tolerance {tolerance}"
                    );
                }
            }
        }
    }

    #[test]
    fn ring_area_tracks_width_and_preserves_hole() {
        let p = [
            Point::new(0., 0.),
            Point::new(1., 0.),
            Point::new(1., 1.),
            Point::new(0., 1.),
            Point::new(0., 0.),
        ];
        let path = inku_score::polyline::smooth(&p);
        let length = crate::mark_paths::measured_path_length(&path, false);
        for width in [0.01, 0.03, 0.08, 0.25] {
            let rings = rings(&path, [width, width], 1., STANDARD_OUTLINE);
            assert_eq!(rings.len(), 2);
            let area = rings
                .iter()
                .map(|r| {
                    r.iter()
                        .zip(r.iter().cycle().skip(1))
                        .map(|(a, b)| a.x * b.y - a.y * b.x)
                        .sum::<f64>()
                })
                .sum::<f64>()
                .abs()
                / 2.;
            assert!((area / (length * width) - 1.).abs() < 0.1);
        }
    }
}
