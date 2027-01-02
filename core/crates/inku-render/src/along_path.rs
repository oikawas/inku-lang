//! I-869: the streaks of a curved wide line follow its road, bent with it,
//! so that they never cut across the band in one direction.

use inku_score::math::DetFloat;

use crate::types::Point;

/// A road straighter than this (from its mean axis) stays as it was drawn.
const STRAIGHT_DEGREES: f64 = 20.0;

pub(crate) struct Spine {
    points: Vec<Point>,
    tangents: Vec<Point>,
    lengths: Vec<f64>,
    pub half: f64,
    /// A closed road is held twice over, so a streak may start anywhere on it
    /// and run on past the start point.
    pub closed: bool,
    lap: usize,
}

fn unit_vector(dx: f64, dy: f64) -> Point {
    let d = dx.dhypot(dy).max(1.0e-9);
    Point::new(dx / d, dy / d)
}

/// `None` where the road is near enough to straight.
pub(crate) fn spine(line: &[Point], half: f64, unit: f64) -> Option<Spine> {
    if line.len() < 2 || half <= 0.0 {
        return None;
    }
    let closed = {
        let (a, b) = (line[0], line[line.len() - 1]);
        (a.x - b.x).dhypot(a.y - b.y) < unit * 0.001
    };
    let step = unit * 0.004;
    let mut points = vec![line[0]];
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let n = ((b.x - a.x).dhypot(b.y - a.y) / step).ceil().max(1.0) as usize;
        for j in 1..=n {
            let t = j as f64 / n as f64;
            let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            let last = points[points.len() - 1];
            if (p.x - last.x).dhypot(p.y - last.y) > step * 0.25 {
                points.push(p);
            }
        }
    }
    if points.len() < 4 {
        return None;
    }
    let count = points.len();
    let window = ((half * 0.6).max(unit * 0.012) / step).round().max(1.0) as usize;
    let tangents_of = |points: &[Point]| {
        let count = points.len();
        (0..count)
            .map(|i| {
                let (a, b) = if closed {
                    (
                        points[(i + count - window % count) % count],
                        points[(i + window) % count],
                    )
                } else {
                    (
                        points[i.saturating_sub(window)],
                        points[(i + window).min(count - 1)],
                    )
                };
                unit_vector(b.x - a.x, b.y - a.y)
            })
            .collect::<Vec<_>>()
    };
    let tangents = tangents_of(&points);
    let (mut c, mut s) = (0.0, 0.0);
    for t in &tangents {
        c += t.x * t.x - t.y * t.y;
        s += 2.0 * t.x * t.y;
    }
    let axis = 0.5 * s.datan2(c);
    let (ax, ay) = (axis.dcos(), axis.dsin());
    let limit = STRAIGHT_DEGREES.to_radians().dcos();
    // A road with no mean axis (a ring) is curved by this test too.
    let curved = tangents
        .iter()
        .take(count)
        .any(|t| (t.x * ax + t.y * ay).abs() < limit);
    if !curved {
        return None;
    }
    // The band's round ends reach half a width past the road.
    if !closed {
        let reach = half + unit * 0.004;
        let extra = (reach / step).ceil() as usize;
        let (head, first) = (points[0], tangents[0]);
        let (tail, last) = (points[count - 1], tangents[count - 1]);
        let mut longer = (1..=extra)
            .rev()
            .map(|k| {
                let d = reach * k as f64 / extra as f64;
                Point::new(head.x - first.x * d, head.y - first.y * d)
            })
            .collect::<Vec<_>>();
        longer.extend_from_slice(&points);
        longer.extend((1..=extra).map(|k| {
            let d = reach * k as f64 / extra as f64;
            Point::new(tail.x + last.x * d, tail.y + last.y * d)
        }));
        points = longer;
    }
    let mut tangents = tangents_of(&points);
    let mut lap = points.len() - 1;
    if closed {
        let ends_meet = {
            let (a, b) = (points[0], points[points.len() - 1]);
            (a.x - b.x).dhypot(a.y - b.y) < step * 0.25
        };
        if ends_meet {
            points.pop();
        }
        let once = points.clone();
        tangents = tangents_of(&once);
        lap = once.len();
        points.extend_from_slice(&once);
        points.push(once[0]);
        let turns = tangents.clone();
        tangents.extend_from_slice(&turns);
        tangents.push(turns[0]);
    }
    let mut lengths = vec![0.0];
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        lengths.push(lengths[lengths.len() - 1] + (b.x - a.x).dhypot(b.y - a.y));
    }
    Some(Spine {
        points,
        tangents,
        lengths,
        half,
        closed,
        lap,
    })
}

impl Spine {
    /// One lap of the road.
    pub fn length(&self) -> f64 {
        self.lengths[self.lap]
    }

    fn offset(&self, i: usize, off: f64) -> Point {
        let (p, t) = (self.points[i], self.tangents[i]);
        Point::new(p.x - t.y * off, p.y + t.x * off)
    }

    /// The runs of the curve `offset(t)` beside the road from `from` to `to`.
    /// Inside a bend tighter than the offset the curve would run backwards;
    /// it is cut there.
    pub fn beside(
        &self,
        from: f64,
        to: f64,
        tolerance: f64,
        offset: impl Fn(f64) -> f64,
    ) -> Vec<Vec<Point>> {
        let mut runs = Vec::new();
        let mut run: Vec<Point> = Vec::new();
        let start = self.lengths.partition_point(|l| *l < from);
        for i in start..self.points.len() {
            if self.lengths[i] > to {
                break;
            }
            let p = self.offset(i, offset((self.lengths[i] - from) / (to - from)));
            if let Some(last) = run.last() {
                let t = self.tangents[i];
                if (p.x - last.x) * t.x + (p.y - last.y) * t.y <= 0.0 {
                    continue;
                }
                // A jump over a skipped loop starts another run.
                if (p.x - last.x).dhypot(p.y - last.y) > tolerance * 30.0 {
                    runs.push(std::mem::take(&mut run));
                }
            }
            run.push(p);
        }
        runs.push(run);
        runs.retain(|r| r.len() >= 2);
        runs.into_iter()
            .map(|r| crate::band::simplify(&r, tolerance))
            .collect()
    }
}
