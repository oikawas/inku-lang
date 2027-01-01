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
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let closed = points[0] == points[n - 1];
    let neighbor = |vertex: usize| -> Option<(Point, Point)> {
        let (before, after) = if vertex == 0 || vertex == n - 1 {
            if !closed {
                return None;
            }
            (points[n - 2], points[1])
        } else {
            (points[vertex - 1], points[vertex + 1])
        };
        (turn(before, points[vertex], after) < 120.0).then_some((before, after))
    };
    let mut out = vec![points[0]];
    for i in 0..n - 1 {
        let (p1, p2) = (points[i], points[i + 1]);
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
        let p0 = neighbor(i).map_or(before, |v| v.0);
        let p3 = neighbor(i + 1).map_or(after, |v| v.1);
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
}
impl StrokeMetrics {
    pub fn area(&self) -> f64 {
        self.length * self.mean_width
    }
}

pub fn measure(points: &[Point], width: [f64; 2]) -> StrokeMetrics {
    let path = smooth(points);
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
        mean_width: f64::midpoint(width[0], width[1]),
    }
}
