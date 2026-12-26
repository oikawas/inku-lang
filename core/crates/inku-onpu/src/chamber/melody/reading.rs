//! What the painting gives the song: an order of looking, a gait, a way of
//! building phrases, a colour. Integers only.
use super::{Dice, Shape};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub source: u32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// How the motif walks. One gait lasts the whole song: it is its face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Held,
    Walk,
    Push,
    Lilt,
}

/// How the phrases grow out of the motif.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Question,
    Build,
    Song,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Call,
    Figure,
    Stroke,
}

#[derive(Clone, Debug)]
pub struct Reading {
    pub path: Vec<Stop>,
    /// The largest shape, for the heavy strokes.
    pub great: u32,
    pub gait: Gait,
    pub plan: Plan,
    pub opening: Opening,
    /// Shapes: 0 a few, 1 some, 2 many.
    pub density: u8,
    /// Mean of the painted colours, 0 to 255.
    pub light: i32,
    pub warm: i32,
    pub curved: i32,
    pub filled: i32,
    /// Share of the paper under paint, 1/1000.
    pub cover: i32,
}

/// Look first at the largest shape, then at the nearest one not yet seen.
fn path(marks: &[Shape]) -> Vec<Stop> {
    let mut boxes: BTreeMap<u32, [i32; 5]> = BTreeMap::new();
    for p in marks {
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        let (w, h) = (i32::from(p.width), i32::from(p.height));
        let area = w * h;
        let b = boxes
            .entry(p.source)
            .or_insert([x - w / 2, y - h / 2, x + w / 2, y + h / 2, 0]);
        *b = [
            b[0].min(x - w / 2),
            b[1].min(y - h / 2),
            b[2].max(x + w / 2),
            b[3].max(y + h / 2),
            b[4].max(area),
        ];
    }
    let mut left: Vec<(i32, Stop)> = boxes
        .into_iter()
        .map(|(source, [l, t, r, b, area])| {
            let stop = Stop {
                source,
                x: (l + r) / 2,
                y: (t + b) / 2,
                w: r - l,
                h: b - t,
            };
            (area, stop)
        })
        .collect();
    let mut seen = Vec::new();
    let Some(first) = (0..left.len()).max_by_key(|&i| (left[i].0, std::cmp::Reverse(i))) else {
        return seen;
    };
    seen.push(left.remove(first).1);
    while !left.is_empty() {
        let last = seen[seen.len() - 1];
        let next = (0..left.len())
            .min_by_key(|&i| {
                let s = left[i].1;
                ((s.x - last.x).pow(2) + (s.y - last.y).pow(2), i)
            })
            .unwrap_or(0);
        seen.push(left.remove(next).1);
    }
    seen
}

impl Reading {
    pub fn read(paint: &[Shape], dice: &Dice) -> Option<Self> {
        if paint.is_empty() || paint.len() > 4096 {
            return None;
        }
        if paint
            .iter()
            .any(|p| [p.x, p.y, p.width, p.height].iter().any(|&v| v > 1024))
        {
            return None;
        }
        let marks: Vec<Shape> = paint
            .iter()
            .filter(|p| p.width > 0 && p.height > 0)
            .copied()
            .collect();
        let path = path(&marks);
        let first = *path.first()?;
        let count = marks.len() as i32;
        let mut rgb = [0_i64; 3];
        let mut weight = 0_i64;
        let mut cover = 0_i64;
        for p in &marks {
            let area = i64::from(p.width) * i64::from(p.height);
            // A large plane colours the picture more than a dot, not as its area does.
            let w = 1 + (area as u64).isqrt() as i64;
            for (sum, v) in rgb.iter_mut().zip(p.rgb) {
                *sum += w * i64::from(v);
            }
            weight += w;
            if p.filled {
                cover += area;
            }
        }
        let [r, g, b] = rgb.map(|v| (v / weight) as i32);
        let share = |f: &dyn Fn(&Shape) -> bool| {
            marks.iter().filter(|p| f(p)).count() as i32 * 1000 / count
        };
        let curved = share(&|p| p.curved);
        let filled = share(&|p| p.filled);
        let density = match count {
            ..=14 => 0,
            15..=90 => 1,
            _ => 2,
        };
        // Is each shape about as far from the next as the last one was?
        let hops: Vec<i32> = path
            .windows(2)
            .map(|p| (p[0].x - p[1].x).abs() + (p[0].y - p[1].y).abs())
            .collect();
        let mean = hops.iter().sum::<i32>() / (hops.len() as i32).max(1);
        let uneven =
            hops.iter().map(|h| (h - mean).abs()).sum::<i32>() / (hops.len() as i32).max(1) * 1000
                / mean.max(1);
        let tall = path.iter().filter(|s| s.h > s.w).count() * 2 > path.len();
        // Four gaits, each with its reasons in the picture; the seed weighs in.
        let scores = [
            (
                Gait::Held,
                3 * i32::from(density == 0) + 2 * i32::from(first.w > 500),
            ),
            (
                Gait::Walk,
                2 + 2 * i32::from(uneven < 550) + 2 * i32::from(filled > 600) + i32::from(tall),
            ),
            (
                Gait::Push,
                2 * i32::from(uneven > 700) + 2 * i32::from(curved < 400) + i32::from(density == 2),
            ),
            (
                Gait::Lilt,
                2 * i32::from(curved > 700) + 2 * i32::from(density >= 1) + i32::from(mean < 200),
            ),
        ];
        let gait = scores
            .iter()
            .enumerate()
            .max_by_key(|(i, s)| 3 * s.1 + dice.roll(10 + *i as u64, 9) as i32)
            .map(|(_, s)| s.0)?;
        let pair = path
            .get(1)
            .is_some_and(|s| (s.x - first.x).abs() > 280 && (s.y - first.y).abs() < 90);
        let rows = count >= 3 * path.len() as i32;
        let scores = [
            (Plan::Question, 3 * i32::from(pair) + 1),
            (Plan::Build, 3 * i32::from(rows) + i32::from(density == 2)),
            (
                Plan::Song,
                3 * i32::from(density == 0) + i32::from(!pair && !rows),
            ),
        ];
        let plan = scores
            .iter()
            .enumerate()
            .max_by_key(|(i, s)| 3 * s.1 + dice.roll(20 + *i as u64, 7) as i32)
            .map(|(_, s)| s.0)?;
        let scores = [
            (Opening::Call, 1 + 2 * i32::from(density == 0)),
            (Opening::Figure, 2 * i32::from(density >= 1)),
            (Opening::Stroke, 2 * i32::from(first.w * first.h > 200_000)),
        ];
        let opening = scores
            .iter()
            .enumerate()
            .max_by_key(|(i, s)| 3 * s.1 + dice.roll(30 + *i as u64, 9) as i32)
            .map(|(_, s)| s.0)?;
        Some(Self {
            great: first.source,
            path,
            gait,
            plan,
            opening,
            density,
            light: (r + 2 * g + b) / 4,
            warm: r - b,
            curved,
            filled,
            cover: (cover * 1000 / (1024 * 1024)).min(1000) as i32,
        })
    }

    /// A few shapes on the paper: the eye rests between them, and so does the
    /// music.
    pub fn roomy(&self) -> bool {
        self.density == 0
    }

    /// The turns of the look, up 1 or down -1. A single shape is read along
    /// its outline.
    pub fn turns(&self) -> Vec<i32> {
        let ys: Vec<i32> = if self.path.len() > 2 {
            self.path.iter().take(12).map(|s| s.y).collect()
        } else {
            self.path
                .iter()
                .flat_map(|s| [s.y, s.y - s.h / 2, s.y - s.h / 8, s.y + s.h / 2])
                .collect()
        };
        ys.windows(2)
            .map(|p| if p[1] <= p[0] { 1 } else { -1 })
            .collect()
    }
}
