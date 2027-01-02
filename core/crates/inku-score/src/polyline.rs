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

/// The curve of an open line or a band. I-874: a side written with its midpoint
/// is straight and turns at its ends.
pub fn smooth(points: &[Point]) -> Vec<Point> {
    smooth_as(points, points)
}

/// [`smooth`] through `drawn`, points moved a little from `stated` (I-866):
/// which sides are straight is read from the stated ones.
pub fn smooth_as(drawn: &[Point], stated: &[Point]) -> Vec<Point> {
    curve_as(drawn, stated, written_sides(stated))
}

/// [`curve`] through `drawn`, with the points written in line with their
/// neighbors in `stated` kept in line where those have moved: a side whose end
/// alone went out would otherwise bow at its midpoint.
fn curve_as(drawn: &[Point], stated: &[Point], outline: Option<Outline>) -> Vec<Point> {
    let Some(o) = &outline else {
        return curve(drawn, outline);
    };
    let m = o.straight.len();
    let closed = stated[0] == stated[m];
    let mut on_side = drawn.to_vec();
    for k in usize::from(!closed)..m {
        let (before, after) = ((k + m - 1) % m, if closed { (k + 1) % m } else { k + 1 });
        let (a, p, b) = (stated[before], stated[k], stated[after]);
        if o.sharp[k] || turn(a, p, b) > FLAT {
            continue;
        }
        if drawn[before] == a && drawn[after] == b {
            continue;
        }
        let share = dist(a, p) / (dist(a, p) + dist(p, b)).max(1e-12);
        on_side[k] = lerp(drawn[before], drawn[after], 0.0, 1.0, share);
        if closed && k == 0 {
            on_side[m] = on_side[0];
        }
    }
    curve(&on_side, outline)
}

/// The road of things placed along a path, which I-874 does not change.
pub fn smooth_row(points: &[Point]) -> Vec<Point> {
    curve(points, None)
}

/// The midpoint of a straight side turns at most this much (degrees)...
const MIDDLE_TURN: f64 = 2.0;
/// ...and the shorter of its two halves is at least this share of the longer.
const MIDDLE_RATIO: f64 = 0.85;
/// A side is honored when an end of it turns at least this much.
const SIDE_TURN: f64 = 28.0;

/// The turn at `b`, in degrees, positive one way and negative the other.
fn signed_turn(a: Point, b: Point, c: Point) -> f64 {
    let d = (c.y - b.y).datan2(c.x - b.x) - (b.y - a.y).datan2(b.x - a.x);
    let d = d.to_degrees();
    if d > 180.0 {
        d - 360.0
    } else if d < -180.0 {
        d + 360.0
    } else {
        d
    }
}

/// Straight sides written as end, middle, end. `None` keeps the plain curve.
fn written_sides(points: &[Point]) -> Option<Outline> {
    let n = points.len();
    if n < 3 {
        return None;
    }
    let closed = points[0] == points[n - 1];
    let m = n - 1;
    // The turn at vertex k; an open path has none at its ends.
    let bend: Vec<Option<f64>> = (0..m)
        .map(|k| {
            (closed || k > 0)
                .then(|| signed_turn(points[(k + m - 1) % m], points[k], points[(k + 1) % n]))
        })
        .collect();
    let bend_at = |k: usize| {
        if closed {
            bend[k % m]
        } else {
            bend.get(k).copied().flatten()
        }
    };
    // Vertex k is the middle of segments k - 1 and k.
    let middle: Vec<bool> = (0..m)
        .map(|k| {
            bend[k].is_some_and(|b| {
                let a = dist(points[(k + m - 1) % m], points[k]);
                let c = dist(points[k], points[(k + 1) % n]);
                b.abs() <= MIDDLE_TURN && a.min(c) >= MIDDLE_RATIO * a.max(c) && a > 0.0
            })
        })
        .collect();
    let mut in_side = vec![false; m];
    for k in (0..m).filter(|&k| middle[k]) {
        in_side[(k + m - 1) % m] = true;
        in_side[k] = true;
    }
    // Whether the side ending at vertex e may stop there (`None`: it may not),
    // and whether e is then a corner. `after` says which way from e it lies.
    let closing = |e: usize, after: bool| -> Option<bool> {
        let Some(turned) = bend_at(e) else {
            return Some(false);
        };
        if turned.abs() < SIDE_TURN {
            return None;
        }
        let other = if after { e % m } else { (e + m - 1) % m };
        let beyond = if after {
            bend_at(e + 1)
        } else {
            bend_at(e + m - 1)
        };
        // A turn that goes on the same way is a round shape, not a corner.
        (turned.abs() >= CORNER
            || in_side[other]
            || beyond.is_none_or(|b| b * turned < 0.0 || b.abs() < FLAT))
        .then_some(true)
    };
    let mut straight = vec![false; m];
    let mut corner = vec![false; m];
    for k in (0..m).filter(|&k| middle[k]) {
        let first = (k + m - 1) % m;
        let last = if closed { (k + 1) % m } else { k + 1 };
        let (Some(a), Some(b)) = (closing(first, false), closing(last, true)) else {
            continue;
        };
        // A reversal is a corner already; only a turn the curve would round counts.
        let rounded = |e: usize| bend_at(e).is_some_and(|b| b.abs() < 120.0);
        if !(a && rounded(first) || b && rounded(last)) {
            continue;
        }
        straight[first] = true;
        straight[k] = true;
        if a {
            corner[first] = true;
        }
        if b {
            corner[last] = true;
        }
    }
    if !straight.contains(&true) {
        return None;
    }
    let sharp = (0..m)
        .map(|k| corner[k] || bend[k].is_some_and(|b| b.abs() >= 120.0))
        .collect();
    Some(Outline {
        straight,
        sharp,
        keeps_bend: corner,
    })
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
    smooth_outline_as(points, points)
}

/// [`smooth_outline`] through `drawn`, points moved a little from `stated`
/// (I-866): straight sides and corners are read from the stated ones.
pub fn smooth_outline_as(drawn: &[Point], stated: &[Point]) -> Vec<Point> {
    let n = stated.len();
    if n <= 3 || stated[0] != stated[n - 1] {
        return smooth_as(drawn, stated);
    }
    curve_as(drawn, stated, Some(classify(&stated[..n - 1])))
}

struct Outline {
    /// Segment k (point k to k + 1) is a straight line.
    straight: Vec<bool>,
    /// Point k is a corner.
    sharp: Vec<bool>,
    /// A curve ending in this corner keeps its bend.
    keeps_bend: Vec<bool>,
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
        let turns = |v: usize| outline.as_ref().is_some_and(|o| o.keeps_bend[v % m]);
        // An open end does not take its bend from beyond a written corner.
        // (A painted face is closed and has no open end.)
        let before = if !closed && i == 0 && !turns(1) {
            continued(p1, p2, points[2], before)
        } else {
            before
        };
        let after = if !closed && i == n - 2 && !turns(n - 2) {
            continued(p2, p1, points[n - 3], after)
        } else {
            after
        };
        // An outline curve that ends in a corner keeps its bend.
        let before = match neighbor(i + 1) {
            Some((_, next)) if turns(i) && neighbor(i).is_none() => continued(p1, p2, next, before),
            _ => before,
        };
        let after = match neighbor(i) {
            Some((prev, _)) if turns(i + 1) && neighbor(i + 1).is_none() => {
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
    let keeps_bend = vec![true; m];
    Outline {
        straight,
        sharp,
        keeps_bend,
    }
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
    let path = smooth_row(&path);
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

    fn points(at: &[(f64, f64)]) -> Vec<Point> {
        at.iter().map(|&(x, y)| Point::new(x, y)).collect()
    }

    #[test]
    fn a_side_written_with_its_midpoint_is_straight_and_turns_at_its_ends() {
        // Two sides of a right angle, each with its midpoint.
        let angle = points(&[(0.2, 0.2), (0.5, 0.2), (0.8, 0.2), (0.8, 0.5), (0.8, 0.8)]);
        let drawn = smooth(&angle);
        assert_eq!(drawn, angle);
        // The same as a closed square: every side straight.
        let square = points(&[
            (0.2, 0.2),
            (0.5, 0.2),
            (0.8, 0.2),
            (0.8, 0.5),
            (0.8, 0.8),
            (0.5, 0.8),
            (0.2, 0.8),
            (0.2, 0.5),
            (0.2, 0.2),
        ]);
        assert_eq!(smooth(&square), square);
    }

    #[test]
    fn a_round_path_and_a_wave_keep_their_curve() {
        // Near an octagon, and a ring that goes on turning the same way.
        let mut round: Vec<_> = (0..8)
            .map(|k| {
                let (s, c) = (std::f64::consts::TAU * f64::from(k) / 8.0).dsin_cos();
                Point::new(0.5 + 0.3 * c, 0.5 + 0.3 * s)
            })
            .collect();
        round.push(round[0]);
        // A gentle wave through its crossings, and one written by its crests only.
        let gentle = points(&[(0.1, 0.5), (0.3, 0.47), (0.5, 0.5), (0.7, 0.53), (0.9, 0.5)]);
        let crests = points(&[(0.1, 0.4), (0.3, 0.6), (0.5, 0.4), (0.7, 0.6), (0.9, 0.4)]);
        for path in [round, gentle, crests] {
            let drawn = smooth(&path);
            assert!(drawn.len() > path.len());
            assert_eq!(drawn, smooth_row(&path));
        }
    }

    #[test]
    fn things_placed_along_a_written_side_keep_their_places() {
        let angle = points(&[(0.2, 0.2), (0.5, 0.2), (0.8, 0.2), (0.8, 0.5), (0.8, 0.8)]);
        // The road of a row is the curve as before, which passes outside the corner.
        let row = smooth_row(&angle);
        assert!(row.len() > angle.len());
        assert_eq!(aligned(&angle, 9).len(), 9);
        for (at, want) in aligned(&angle, 9).iter().zip(centers(&row, 9)) {
            assert_eq!(at.0, want);
        }
    }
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
