//! Equal distances along a validated path, in canvas short-side units.
use crate::{Point, math::DetFloat};

#[must_use]
pub fn centers(points: &[Point], count: usize) -> Vec<Point> {
    if points.len() < 2 || count == 0 {
        return Vec::new();
    }
    let mut lengths = vec![0.0];
    let mut total = 0.0;
    for pair in points.windows(2) {
        total += (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y);
        lengths.push(total);
    }
    let last = points.len() - 1;
    let open = points[0] != points[last];
    let mut edge = 1;
    (0..count)
        .map(|i| {
            if count > 1 && i == 0 {
                return points[0];
            }
            if count > 1 && open && i + 1 == count {
                return points[last];
            }
            let d = if count == 1 {
                total / 2.0
            } else {
                total * (i as f64) / ((count - usize::from(open)) as f64)
            };
            while edge < last && lengths[edge] < d {
                edge += 1;
            }
            let span = lengths[edge] - lengths[edge - 1];
            if span == 0.0 || d >= lengths[edge] {
                return points[edge];
            }
            let t = (d - lengths[edge - 1]) / span;
            let (a, b) = (points[edge - 1], points[edge]);
            Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
        .collect()
}

#[cfg(test)]
mod outline_tests {
    use super::*;
    #[test]
    fn round_samples_and_straight_sides() {
        for n in [7, 12, 24] {
            let mut p: Vec<_> = (0..n)
                .map(|k| {
                    let (s, c) = (std::f64::consts::TAU * f64::from(k) / f64::from(n)).dsin_cos();
                    Point::new(c, s)
                })
                .collect();
            p.push(p[0]);
            let ring = smooth_outline(&p);
            assert!(ring.len() > p.len());
            assert!(ring.iter().all(|p| (p.x.dhypot(p.y) - 1.).abs() < 0.03));
        }
        let p = [
            (0., 0.),
            (1., 0.),
            (2., 0.),
            (2., 0.5),
            (2., 1.),
            (1., 1.),
            (0., 1.),
            (0., 0.5),
            (0., 0.),
        ]
        .map(|(x, y)| Point::new(x, y));
        assert!((measure_outline(&p, None).area() - 2.).abs() < 1e-10);
        assert!(
            smooth_outline(&p)
                .iter()
                .all(|p| p.x == 0. || p.x == 2. || p.y == 0. || p.y == 1.)
        );
        assert!(!crate::Instruction::encloses_face(&[p[0], p[1], p[0]]));
        assert!(!crate::Instruction::encloses_face(&[
            p[0], p[1], p[2], p[0]
        ]));
        let eight = [p[0], p[4], p[6], p[2], p[0]];
        assert!(crate::Instruction::encloses_face(&eight));
        assert!(measure_outline(&eight, None).area() > 0.9);
    }
}

/// Centripetal Catmull–Rom through the written points in physical coordinates.
/// Extrapolate an end at a reversal to keep that corner on both sides.
fn dist(a: Point, b: Point) -> f64 {
    (b.x - a.x).dhypot(b.y - a.y)
}

fn lerp(a: Point, b: Point, ta: f64, tb: f64, t: f64) -> Point {
    let u = (t - ta) / (tb - ta);
    Point::new(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u)
}

fn turn(a: Point, b: Point, c: Point) -> f64 {
    let first = (b.y - a.y).datan2(b.x - a.x);
    let second = (c.y - b.y).datan2(c.x - b.x);
    let mut d = (second - first).to_degrees().abs();
    if d > 180.0 {
        d = 360.0 - d;
    }
    d
}

// Continue the turn by one chord of the same length beyond an open end.
// Reflect the next direction about the first, avoiding angle wrap at ±pi.
fn continued(end: Point, second: Point, third: Point, straight: Point) -> Point {
    let bend = turn(end, second, third);
    let a = dist(end, second);
    let b = dist(second, third);
    if !(1.0..120.0).contains(&bend) || a == 0. || b == 0. {
        return straight;
    }
    let (ux, uy) = ((second.x - end.x) / a, (second.y - end.y) / a);
    let (vx, vy) = ((third.x - second.x) / b, (third.y - second.y) / b);
    let twice = 2. * (ux * vx + uy * vy);
    Point::new(end.x - a * (twice * ux - vx), end.y - a * (twice * uy - vy))
}

pub fn smooth(points: &[Point]) -> Vec<Point> {
    curve(points, None)
}

/// I-852: a turn of this many degrees or more stays a corner of an outline.
const CORNER: f64 = 63.0;
/// A run of turns this small, whose sum is also this small, is a straight stretch.
const FLAT: f64 = 4.0;
/// ...when both turns around the run are this many times its largest turn.
const FLAT_RATIO: f64 = 2.5;
/// ...and bend the same way, or are both at least this large.
const FLAT_OPPOSITE: f64 = 45.0;
/// A segment this many times longer than both neighbors is straight.
const LONG_RATIO: f64 = 3.0;
/// A straight-to-curve joint turning at least this much may stay a corner.
const JOINT: f64 = 30.0;

/// The curve of a closed line without width, and of the face painted inside it.
pub fn smooth_outline(points: &[Point]) -> Vec<Point> {
    let n = points.len();
    if n <= 3 || points[0] != points[n - 1] {
        return smooth(points);
    }
    curve(points, Some(classify(&points[..n - 1])))
}

struct Outline {
    /// Segment k (point k to k + 1) is a straight line.
    straight: Vec<bool>,
    /// Point k is a corner.
    sharp: Vec<bool>,
}

fn curve(points: &[Point], outline: Option<Outline>) -> Vec<Point> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let closed = points[0] == points[n - 1];
    let m = n - 1;
    let neighbor = |vertex: usize| -> Option<(Point, Point)> {
        let (before, after) = if vertex == 0 || vertex == n - 1 {
            if !closed {
                return None;
            }
            (points[n - 2], points[1])
        } else {
            (points[vertex - 1], points[vertex + 1])
        };
        let smooth = match &outline {
            Some(o) => !o.sharp[vertex % m],
            None => turn(before, points[vertex], after) < 120.0,
        };
        smooth.then_some((before, after))
    };
    let mut out = vec![points[0]];
    for i in 0..n - 1 {
        let (p1, p2) = (points[i], points[i + 1]);
        if outline.as_ref().is_some_and(|o| o.straight[i]) {
            out.push(p2);
            continue;
        }
        let before = Point::new(2.0 * p1.x - p2.x, 2.0 * p1.y - p2.y);
        let after = Point::new(2.0 * p2.x - p1.x, 2.0 * p2.y - p1.y);
        let before = if !closed && i == 0 {
            continued(p1, p2, points[2], before)
        } else {
            before
        };
        let after = if !closed && i == n - 2 {
            continued(p2, p1, points[n - 3], after)
        } else {
            after
        };
        // An outline curve that ends in a corner keeps its bend.
        let before = match neighbor(i + 1) {
            Some((_, next)) if outline.is_some() && neighbor(i).is_none() => {
                continued(p1, p2, next, before)
            }
            _ => before,
        };
        let after = match neighbor(i) {
            Some((prev, _)) if outline.is_some() && neighbor(i + 1).is_none() => {
                continued(p2, p1, prev, after)
            }
            _ => after,
        };
        let p0 = neighbor(i).map_or(before, |v| v.0);
        let p3 = neighbor(i + 1).map_or(after, |v| v.1);
        // Where a straight stretch meets a curve without a corner, only the curve bends.
        if let Some(o) = &outline {
            let tangent_in = (o.straight[(i + m - 1) % m] && neighbor(i).is_some())
                .then(|| unit(points[(i + m - 1) % m], p1));
            let tangent_out = (o.straight[(i + 1) % m] && neighbor(i + 1).is_some())
                .then(|| unit(p2, points[(i + 2) % m]));
            if tangent_in.is_some() || tangent_out.is_some() {
                joined(
                    &mut out,
                    [p0, p1, p2, p3],
                    tangent_in,
                    tangent_out,
                    neighbor(i).is_none(),
                    neighbor(i + 1).is_none(),
                );
                continue;
            }
        }
        let t1 = dist(p0, p1).sqrt().max(1e-6);
        let t2 = t1 + dist(p1, p2).sqrt().max(1e-6);
        let t3 = t2 + dist(p2, p3).sqrt().max(1e-6);
        for step in 1..=48 {
            if step == 48 {
                out.push(p2);
                break;
            }
            let t = t1 + (t2 - t1) * f64::from(step) / 48.0;
            let a1 = lerp(p0, p1, 0.0, t1, t);
            let a2 = lerp(p1, p2, t1, t2, t);
            let a3 = lerp(p2, p3, t2, t3, t);
            let b1 = lerp(a1, a2, 0.0, t2, t);
            let b2 = lerp(a2, a3, t1, t3, t);
            out.push(lerp(b1, b2, t1, t2, t));
        }
    }
    out
}

fn unit(a: Point, b: Point) -> (f64, f64) {
    let d = dist(a, b).max(1e-12);
    ((b.x - a.x) / d, (b.y - a.y) / d)
}

/// `v` is the closed ring without the repeated point. Segment k runs from v[k] to v[k+1].
fn classify(v: &[Point]) -> Outline {
    let m = v.len();
    let bend: Vec<f64> = (0..m)
        .map(|k| {
            let (a, b, c) = (v[(k + m - 1) % m], v[k], v[(k + 1) % m]);
            let d = (c.y - b.y).datan2(c.x - b.x) - (b.y - a.y).datan2(b.x - a.x);
            let d = d.to_degrees();
            if d > 180.0 {
                d - 360.0
            } else if d < -180.0 {
                d + 360.0
            } else {
                d
            }
        })
        .collect();
    let len: Vec<f64> = (0..m).map(|k| dist(v[k], v[(k + 1) % m])).collect();
    let mut straight = vec![false; m];
    let small = |k: usize| bend[k % m].abs() <= FLAT;
    for start in 0..m {
        if !small(start) || small(start + m - 1) {
            continue;
        }
        let mut end = start;
        let mut most = bend[start].abs();
        let mut sum = bend[start];
        while small(end + 1) {
            end += 1;
            most = most.max(bend[end % m].abs());
            sum += bend[end % m];
        }
        let before = bend[(start + m - 1) % m];
        let after = bend[(end + 1) % m];
        let least = before.abs().min(after.abs());
        if sum.abs() <= FLAT
            && least >= FLAT_RATIO * most
            && (before * after > 0.0 || least >= FLAT_OPPOSITE)
        {
            for k in start + m - 1..=end + m {
                straight[k % m] = true;
            }
        }
    }
    for k in 0..m {
        let (a, b) = (bend[k], bend[(k + 1) % m]);
        if len[k] >= LONG_RATIO * len[(k + m - 1) % m]
            && len[k] >= LONG_RATIO * len[(k + 1) % m]
            && a * b > 0.0
            && a.abs() < CORNER
            && b.abs() < CORNER
        {
            straight[k] = true;
        }
    }
    let touches = |k: usize| straight[(k + m - 1) % m] || straight[k % m];
    let sharp = (0..m)
        .map(|k| {
            let (before, after) = (straight[(k + m - 1) % m], straight[k]);
            if bend[k].abs() >= CORNER {
                return true;
            }
            if before == after || bend[k].abs() < JOINT {
                return false;
            }
            let other = if before { (k + 1) % m } else { (k + m - 1) % m };
            !touches(other) && bend[k].abs() > bend[other].abs()
        })
        .collect();
    Outline { straight, sharp }
}

/// One curved segment p1..p2 with the direction of a straight neighbor at one or both ends.
fn joined(
    out: &mut Vec<Point>,
    [p0, p1, p2, p3]: [Point; 4],
    tangent_in: Option<(f64, f64)>,
    tangent_out: Option<(f64, f64)>,
    corner_in: bool,
    corner_out: bool,
) {
    let chord = dist(p1, p2);
    let c = unit(p1, p2);
    // Handle length of a circular arc whose end tangent is d.
    let reach = |d: (f64, f64)| 2.0 * chord / (3.0 * (1.0 + (d.0 * c.0 + d.1 * c.1).max(0.0)));
    let mirror = |d: (f64, f64)| {
        let dot = d.0 * c.0 + d.1 * c.1;
        (2.0 * dot * c.0 - d.0, 2.0 * dot * c.1 - d.1)
    };
    // The control points of the centripetal curve drawn elsewhere.
    let t01 = dist(p0, p1).sqrt().max(1e-6);
    let t12 = chord.sqrt().max(1e-6);
    let t23 = dist(p2, p3).sqrt().max(1e-6);
    let slope = |a: f64, b: f64, d: f64| {
        ((b - a) / t01 - (d - a) / (t01 + t12) + (d - b) / t12) * t12 / 3.0
    };
    let slope_out = |b: f64, d: f64, e: f64| {
        ((d - b) / t12 - (e - b) / (t12 + t23) + (e - d) / t23) * t12 / 3.0
    };
    let mut c1 = Point::new(
        p1.x + slope(p0.x, p1.x, p2.x),
        p1.y + slope(p0.y, p1.y, p2.y),
    );
    let mut c2 = Point::new(
        p2.x - slope_out(p1.x, p2.x, p3.x),
        p2.y - slope_out(p1.y, p2.y, p3.y),
    );
    let along = |p: Point, d: (f64, f64), h: f64| Point::new(p.x + d.0 * h, p.y + d.1 * h);
    if let Some(d) = tangent_in {
        c1 = along(p1, d, reach(d));
        if tangent_out.is_none() && corner_out {
            c2 = along(p2, mirror(d), -reach(d));
        }
    }
    if let Some(d) = tangent_out {
        c2 = along(p2, d, -reach(d));
        if tangent_in.is_none() && corner_in {
            c1 = along(p1, mirror(d), reach(d));
        }
    }
    for step in 1..48 {
        let t = f64::from(step) / 48.0;
        let s = 1.0 - t;
        let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        out.push(Point::new(
            a * p1.x + b * c1.x + c * c2.x + d * p2.x,
            a * p1.y + b * c1.y + c * c2.y + d * p2.y,
        ));
    }
    out.push(p2);
}

/// Orient a closed path clockwise (top points outside) and an open one
/// toward the right. A vertical line keeps the author's direction.
pub fn aligned(points: &[Point], count: usize) -> Vec<(Point, f64)> {
    if points.len() < 2 || count == 0 {
        return vec![];
    }
    let mut path = points.to_vec();
    let closed = path.first() == path.last();
    let reverse = if closed {
        path.windows(2)
            .map(|p| p[0].x * p[1].y - p[0].y * p[1].x)
            .sum::<f64>()
            < 0.
    } else {
        path.last().unwrap().x < path[0].x
    };
    if reverse {
        path.reverse();
    }
    let path = smooth(&path);
    let mut lengths = vec![0.];
    for w in path.windows(2) {
        lengths.push(lengths.last().unwrap() + dist(w[0], w[1]));
    }
    let last = path.len() - 1;
    let mut out: Vec<_> = centers(&path, count)
        .into_iter()
        .enumerate()
        .map(|(i, center)| {
            let d = if count == 1 {
                lengths[last] / 2.
            } else {
                lengths[last] * i as f64 / (count - usize::from(!closed)) as f64
            };
            let end = lengths.partition_point(|&s| s < d).clamp(1, last);
            let a = if closed && i == 0 {
                path[last - 1]
            } else {
                path[end - 1]
            };
            let b = if (lengths[end] - d).abs() < 1e-10 && end < last {
                path[end + 1]
            } else {
                path[end]
            };
            (center, (b.y - a.y).datan2(b.x - a.x).to_degrees())
        })
        .collect();
    if reverse {
        out.reverse();
        if closed {
            out.rotate_right(1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pond() {
        let p = Point::new;
        let vertices = [
            p(0.3, 0.3),
            p(0.7, 0.3),
            p(0.7, 0.7),
            p(0.3, 0.7),
            p(0.3, 0.3),
        ];
        let actual = centers(&vertices, 8);
        println!("pond {actual:?}");
        for (a, b) in actual.iter().zip([
            p(0.3, 0.3),
            p(0.5, 0.3),
            p(0.7, 0.3),
            p(0.7, 0.5),
            p(0.7, 0.7),
            p(0.5, 0.7),
            p(0.3, 0.7),
            p(0.3, 0.5),
        ]) {
            assert!((a.x - b.x).abs() < 1e-12 && (a.y - b.y).abs() < 1e-12);
        }
        assert_eq!(centers(&vertices, 2), [vertices[0], vertices[2]]);
        assert_eq!(centers(&vertices, 1), [vertices[2]]);
    }
    #[test]
    fn short_edge() {
        let p = Point::new;
        let path = [p(0., 0.), p(1., 0.), p(1., 0.5)];
        assert_eq!(centers(&path, 4), [path[0], p(0.5, 0.), path[1], path[2]]);
        assert_eq!(centers(&path, 2), [path[0], path[2]]);
        assert_eq!(centers(&path, 1), [p(0.75, 0.)]);
    }
}

#[test]
fn three_points_continue_the_turn_without_overshooting_on_reversal() {
    let p = Point::new;
    for points in [
        [p(0., 0.), p(1., 1.), p(2., 0.)],
        [p(0., 0.), p(0.08, 0.08), p(1., 0.)],
    ] {
        let curve = smooth(&points);
        let mut backwards = points;
        backwards.reverse();
        let reversed = smooth(&backwards);
        assert!(curve[1].y > curve[1].x * 1.5);
        for (a, b) in curve.iter().zip(reversed.iter().rev()) {
            assert!(dist(*a, *b) < 1e-12);
            assert!((0.0..=points[2].x).contains(&a.x) && (0.0..=1.0).contains(&a.y));
        }
    }
    for last in [p(2., 0.001), p(0.2, 0.1)] {
        let points = [p(0., 0.), p(1., 0.), last];
        assert_eq!(
            continued(points[0], points[1], last, p(-1., 0.)),
            p(-1., 0.)
        );
    }
}

#[test]
fn orientation_keeps_the_outside_and_top_on_reversal() {
    for path in [
        vec![
            Point::new(0., 0.),
            Point::new(2., 0.),
            Point::new(2., 1.),
            Point::new(0., 1.),
            Point::new(0., 0.),
        ],
        vec![Point::new(0., 1.), Point::new(1., 0.), Point::new(2., 1.)],
    ] {
        let mut rev = path.clone();
        rev.reverse();
        let a = aligned(&path, 24);
        let mut b = aligned(&rev, 24);
        b.reverse();
        if path.first() == path.last() {
            b.rotate_right(1);
        }
        assert_eq!(a, b);
        for (p, angle) in a {
            if path.first() == path.last() {
                assert!(
                    (p.x - 1.) * angle.to_radians().dsin()
                        - (p.y - 0.5) * angle.to_radians().dcos()
                        > 0.
                );
            } else {
                assert!(angle.abs() < 90.);
            }
        }
    }
}

/// A stroke in short-side units. Use the same samples for size, ink and placement.
pub struct StrokeMetrics {
    pub bounds: [f64; 4],
    pub length: f64,
    pub mean_width: f64,
    face_area: Option<f64>,
}
impl StrokeMetrics {
    pub fn area(&self) -> f64 {
        self.face_area.unwrap_or(self.length * self.mean_width)
    }
}

pub fn measure(points: &[Point], width: [f64; 2]) -> StrokeMetrics {
    measure_samples(&smooth(points), width, None)
}

/// Measure the same contour as the renderer. A bare loop has a stroke,
/// a painted loop has the area inside its nonzero winding.
pub fn measure_outline(points: &[Point], stroke: Option<f64>) -> StrokeMetrics {
    let path = smooth_outline(points);
    measure_samples(
        &path,
        [stroke.unwrap_or_default(); 2],
        stroke.is_none().then(|| outline_area(&path, &[]).0),
    )
}

/// Fraction of the translated polygon outside its original contour.
pub fn outline_exposure(points: &[Point], shift: Point) -> f64 {
    let path = smooth_outline(points);
    let copy: Vec<_> = path
        .iter()
        .map(|p| Point::new(p.x + shift.x, p.y + shift.y))
        .collect();
    let (area, overlap) = outline_area(&path, &copy);
    if area > 0. {
        (1. - overlap / area).clamp(0., 1.)
    } else {
        1.
    }
}

fn outline_area(path: &[Point], copy: &[Point]) -> (f64, f64) {
    // Between vertices the width of each span is linear. Split also at
    // crossings, where two edges exchange their order (e.g. a fishtail).
    let mut ys: Vec<_> = path.iter().chain(copy).map(|p| p.y).collect();
    let edges: Vec<_> = [path, copy]
        .into_iter()
        .enumerate()
        .flat_map(|(owner, p)| {
            p.windows(2)
                .filter(|e| e[0].y != e[1].y)
                .map(move |e| (owner, e))
        })
        .collect();
    let x_at =
        |e: &[Point], y: f64| e[0].x + (e[1].x - e[0].x) * ((y - e[0].y) / (e[1].y - e[0].y));
    for (i, (_, a)) in edges.iter().enumerate() {
        for (_, b) in &edges[..i] {
            let lo = a[0].y.min(a[1].y).max(b[0].y.min(b[1].y));
            let hi = a[0].y.max(a[1].y).min(b[0].y.max(b[1].y));
            if lo < hi {
                let d = x_at(a, lo) - x_at(b, lo);
                let f = x_at(a, hi) - x_at(b, hi);
                if d * f < 0. {
                    ys.push(lo + (hi - lo) * d / (d - f));
                }
            }
        }
    }
    ys.sort_by(f64::total_cmp);
    ys.dedup();
    let mut cuts = Vec::new();
    let (mut area, mut overlap) = (0., 0.);
    for w in ys.windows(2) {
        let y = w[0].midpoint(w[1]);
        cuts.clear();
        for &(owner, e) in &edges {
            if (e[0].y > y) != (e[1].y > y) {
                cuts.push((x_at(e, y), owner, if e[0].y < e[1].y { 1 } else { -1 }));
            }
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut prev, mut winding) = (0., [0, 0]);
        for &(x, owner, delta) in &cuts {
            if winding[0] != 0 {
                let span = (x - prev) * (w[1] - w[0]);
                area += span;
                if winding[1] != 0 {
                    overlap += span;
                }
            }
            winding[owner] += delta;
            prev = x;
        }
    }
    (area, overlap)
}

fn measure_samples(path: &[Point], width: [f64; 2], face_area: Option<f64>) -> StrokeMetrics {
    let length = path.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut along = 0.;
    for (at, p) in path.iter().enumerate() {
        if at > 0 {
            along += dist(path[at - 1], *p);
        }
        let r = 0.5 * (width[0] + (width[1] - width[0]) * along / length.max(1e-15));
        bounds[0] = bounds[0].min(p.x - r);
        bounds[1] = bounds[1].min(p.y - r);
        bounds[2] = bounds[2].max(p.x + r);
        bounds[3] = bounds[3].max(p.y + r);
    }
    StrokeMetrics {
        bounds,
        length,
        face_area,
        mean_width: f64::midpoint(width[0], width[1]),
    }
}
