//! The melody: a motif of two bars with one thing to remember in it, then
//! phrases that repeat, answer, lift and shorten it, one high point, and
//! places to breathe.
use super::reading::{Gait, Plan, Reading};
use super::scale::{Chord, Scale};
use super::{BEAT, Dice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub at: i32,
    pub dur: i32,
    pub pitch: i32,
}

/// Where a two-bar unit wants to arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Free,
    Open,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// The motif where it lives.
    Motif,
    /// Its first bar where it lives, and a new second bar.
    Return,
    /// The motif at another height.
    Shift,
    /// The motif upside down.
    Mirror,
    /// Its first bar, then somewhere to rest.
    Answer,
    /// Its first bar twice, one step on.
    Twice,
    /// Its first bar in double lengths.
    Slow,
    /// Up to the highest note of the part.
    Summit,
    /// Its first bar, then a whole bar of rest for the sea or the wind.
    Breath,
    /// The line stops on one long note, then moves on from it.
    Hold,
    /// Steps that run up into a long note.
    Run,
    /// The first beat is left empty.
    Late,
    Rest,
}

/// Two bars of four; 12 is a quarter. A rhythm has a long and a short note
/// and a rest. A negative time begins before the bar line.
const FACES: [[&[(i32, i32)]; 8]; 4] = [
    [
        &[(0, 30), (30, 6), (36, 12), (48, 24)],
        &[(-12, 12), (0, 36), (36, 12), (48, 24)],
        &[(0, 18), (18, 6), (24, 24), (48, 12), (60, 18)],
        &[(0, 24), (24, 18), (42, 6), (48, 24)],
        &[(0, 12), (12, 36), (48, 24)],
        &[(0, 36), (36, 6), (42, 6), (48, 30)],
        &[(0, 12), (12, 24), (36, 12), (48, 12), (60, 24)],
        &[(-6, 6), (0, 24), (24, 12), (36, 12), (48, 36)],
    ],
    [
        &[(0, 12), (12, 12), (24, 18), (42, 6), (48, 24)],
        &[
            (-12, 6),
            (-6, 6),
            (0, 12),
            (12, 12),
            (24, 24),
            (48, 12),
            (60, 18),
        ],
        &[(0, 12), (12, 6), (18, 6), (24, 12), (36, 12), (48, 24)],
        &[(0, 18), (18, 6), (24, 12), (36, 12), (48, 24)],
        &[(0, 12), (12, 18), (30, 6), (36, 12), (48, 24)],
        &[(0, 6), (6, 6), (12, 24), (36, 12), (48, 24)],
        &[(0, 24), (24, 6), (30, 6), (36, 12), (48, 12), (60, 24)],
        &[(-12, 12), (0, 18), (18, 6), (24, 24), (48, 30)],
    ],
    [
        &[(6, 6), (12, 6), (18, 18), (42, 30)],
        &[(-6, 18), (12, 6), (18, 12), (30, 12), (42, 30)],
        &[(0, 18), (18, 18), (36, 6), (42, 30)],
        &[(0, 12), (12, 18), (30, 12), (42, 30)],
        &[(0, 6), (6, 12), (18, 18), (36, 12), (48, 24)],
        &[(0, 18), (18, 18), (36, 12), (48, 6), (54, 24)],
        &[(12, 6), (18, 12), (30, 6), (36, 6), (42, 36)],
        &[(0, 6), (6, 24), (30, 6), (36, 12), (48, 30)],
    ],
    [
        &[(0, 16), (16, 8), (24, 16), (40, 8), (48, 24)],
        &[(-8, 8), (0, 16), (16, 8), (24, 24), (48, 16), (64, 14)],
        &[(0, 12), (12, 4), (16, 4), (20, 4), (24, 24), (48, 24)],
        &[(0, 8), (8, 16), (24, 16), (40, 8), (48, 24)],
        &[(0, 24), (24, 8), (32, 8), (40, 8), (48, 24)],
        &[(0, 32), (32, 8), (40, 8), (48, 24)],
        &[(8, 8), (16, 8), (24, 24), (48, 16), (64, 20)],
        &[(0, 16), (16, 8), (24, 8), (32, 8), (40, 8), (48, 36)],
    ],
];
const WALTZ: [[&[(i32, i32)]; 3]; 4] = [
    [
        &[(0, 24), (24, 12), (36, 24)],
        &[(0, 30), (30, 6), (36, 24)],
        &[(-12, 12), (0, 24), (24, 12), (36, 30)],
    ],
    [
        &[(0, 12), (12, 12), (24, 6), (30, 6), (36, 24)],
        &[(0, 18), (18, 6), (24, 12), (36, 24)],
        &[(0, 12), (12, 18), (30, 6), (36, 12), (48, 12)],
    ],
    [
        &[(0, 18), (18, 12), (30, 30)],
        &[(6, 6), (12, 12), (24, 6), (30, 30)],
        &[(0, 6), (6, 18), (24, 12), (36, 24)],
    ],
    [
        &[(0, 16), (16, 8), (24, 8), (32, 4), (36, 24)],
        &[(0, 24), (24, 8), (32, 4), (36, 24)],
        &[(-4, 4), (0, 16), (16, 8), (24, 12), (36, 24)],
    ],
];

/// How a note of a unit finds its pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// So many degrees from the unit's first note: the motif's own shape.
    Own(i32),
    /// So many degrees from the note before it.
    Step(i32),
    /// Wherever it sings best: a small step, or up to a third at the end.
    Free,
}
use Way::{Free, Own, Step};
type Cell = Vec<(i32, i32, Way)>;

/// An even off-beat moved to the last third of its beat.
pub fn lilting(t: i32) -> i32 {
    t + 2 * i32::from(t.rem_euclid(BEAT) == 6)
}

/// The longest note of the first bar broken in two by a step.
fn split(cell: &Cell, lilt: bool) -> Option<Cell> {
    let i = (0..cell.len())
        .filter(|&i| (0..48).contains(&cell[i].0))
        .max_by_key(|&i| cell[i].1)?;
    let (at, dur, way) = cell[i];
    if dur < 16 {
        return None;
    }
    let first = if lilt {
        dur - 8
    } else if dur % 12 == 0 {
        dur / 2
    } else {
        dur - 6
    };
    let mut out = cell.clone();
    out[i] = (at, first, way);
    out.insert(i + 1, (at + first, dur - first, Free));
    Some(out)
}

/// The two shortest neighbours of the first bar sung as one note.
fn merge(cell: &Cell) -> Option<Cell> {
    let i = (1..cell.len().saturating_sub(1))
        .filter(|&i| (0..48).contains(&cell[i].0) && cell[i + 1].0 < 48)
        .min_by_key(|&i| cell[i].1 + cell[i + 1].1)?;
    let mut out = cell.clone();
    let last = out.remove(i + 1);
    out[i].1 = last.0 + last.1 - out[i].0;
    Some(out)
}

pub struct Motif {
    pub face: Vec<(i32, i32)>,
    /// Degrees counted from the tonic, in the register it is sung in.
    pub line: Vec<i32>,
}

/// The register of one leading voice for one part, as degrees.
#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub low: i32,
    pub high: i32,
}

pub fn face(r: &Reading, beats: i32, slow: bool, dice: &Dice) -> (Gait, Vec<(i32, i32)>) {
    // A choir or bowed strings speak too late for three quick notes.
    let gait = if slow && r.gait == Gait::Lilt && dice.roll(40, 2) == 0 {
        Gait::Held
    } else {
        r.gait
    };
    let row = match gait {
        Gait::Held => 0,
        Gait::Walk => 1,
        Gait::Push => 2,
        Gait::Lilt => 3,
    };
    // The width of the first shape and the gap to the next choose the type.
    let a = r.path[0];
    let b = *r.path.get(1).unwrap_or(&a);
    let gap = (a.x - b.x).abs() + (a.y - b.y).abs();
    let mut kind = ((a.w / 90 + gap / 60) as usize + dice.roll(41, 4) as usize) % 8;
    if slow && row == 3 && matches!(kind, 2 | 4 | 5 | 7) {
        kind = 0;
    }
    if beats == 3 {
        return (gait, WALTZ[row][kind % 3].to_vec());
    }
    let mut face: Vec<(i32, i32)> = FACES[row][kind].to_vec();
    if face[0].0 == 0 && dice.roll(42, 5) < 2 {
        // A pickup, in the gait of the rest.
        let d = if gait == Gait::Lilt { 4 } else { 6 };
        face.insert(0, (-d, d));
    }
    // The second bar rests on one note, or walks a step further.
    if let Some(&(48, 24)) = face.last()
        && dice.roll(43, 3) == 0
    {
        let turn = if gait == Gait::Lilt { 16 } else { 12 };
        face.pop();
        face.extend([(48, turn), (48 + turn, 14)]);
    }
    if beats == 5 {
        // Two and three: the third beat of every bar is held for one more.
        let map = |t: i32| t + BEAT * (t.div_euclid(48) + i32::from(t.rem_euclid(48) > 24));
        for n in &mut face {
            let end = map(n.0 + n.1);
            n.0 = map(n.0);
            n.1 = end - n.0;
        }
    }
    (gait, face)
}

fn cost_of_step(s: &Scale, a: i32, b: i32) -> i32 {
    let c = s.gap(a, b).abs();
    let k = (b - a).abs();
    match k {
        0 => 6,
        // In a scale of five the next tone may be a fourth away.
        1 => 4 * i32::from(c > 44000),
        _ if c < 45000 => 3,
        _ if (56500..63500).contains(&c) => 16,
        _ if c <= 71000 => 6,
        _ if c <= 91000 => 11,
        _ if c <= 121000 => 18,
        _ => 200,
    }
}

/// The cost of a line's steps; a leap wants a step back the other way.
fn line_cost(s: &Scale, line: &[i32]) -> i32 {
    let mut cost = 0;
    for w in line.windows(2) {
        cost += cost_of_step(s, w[0], w[1]);
    }
    for w in line.windows(3) {
        let (a, b) = (w[1] - w[0], w[2] - w[1]);
        let leap = s.gap(w[0], w[1]).abs() > 44000 && a.abs() > 1;
        if leap && a.signum() == b.signum() {
            cost += 9 + 6 * i32::from(b.abs() > 1);
        }
        if a == 0 && b == 0 {
            cost += 12;
        }
        // Rocking between two notes goes nowhere.
        if a == -b && a != 0 {
            cost += 2;
        }
    }
    cost
}

/// How badly the notes of a span fit the best chord allowed there.
pub fn fit(s: &Scale, chord: &Chord, notes: &[(i32, i32, bool)]) -> i32 {
    let mut cost = 0;
    for &(pc, dur, strong) in notes {
        if chord.has(pc) {
            continue;
        }
        let clash = s.rubs(chord, pc);
        cost += match (clash, dur) {
            (true, 13..) => 2 * dur,
            (true, _) => dur / 2 + 6 * i32::from(strong && dur > 6),
            (false, 18..) => dur,
            (false, _) => dur / 6 + 2 * i32::from(strong),
        };
        // Against the bass it is heard twice.
        cost += dur / 2 * i32::from(s.clash(chord.bass, pc));
    }
    cost
}

/// The notes that a span has to answer for: pitch class, length, on a beat.
/// A note pushed over the bar line belongs to the bar it is held in.
pub fn heard(s: &Scale, tones: &[Tone], from: i32, to: i32) -> Vec<(i32, i32, bool)> {
    tones
        .iter()
        .filter_map(|t| {
            let (a, b) = (t.at.max(from), (t.at + t.dur).min(to));
            (b - a > 2).then(|| (s.pc(t.pitch), b - a, a % (2 * BEAT) == 0))
        })
        .collect()
}

pub struct Singer<'a> {
    pub scale: &'a Scale,
    pub chords: &'a [Chord],
    pub range: Range,
    pub bar: i32,
    /// The voice rings on after a phrase.
    pub slow: bool,
    pub lilt: bool,
}

/// The chords a phrase may end on: at home, or away from it.
pub fn at_home(s: &Scale, c: &Chord) -> bool {
    c.bass == s.home && c.cost < 12
}
pub fn away(s: &Scale, c: &Chord) -> bool {
    !c.has(s.home) || c.bass != s.home
}

impl Singer<'_> {
    fn best_fit(&self, tones: &[Tone], from: i32, to: i32, goal: Goal) -> i32 {
        let notes = heard(self.scale, tones, from, to);
        let mut best: Option<i32> = None;
        for c in self.chords {
            if best.is_some_and(|b| c.cost / 2 >= b)
                || match goal {
                    Goal::Free => false,
                    Goal::Open => !away(self.scale, c),
                    Goal::Close => !at_home(self.scale, c),
                }
            {
                continue;
            }
            let cost = fit(self.scale, c, &notes) + c.cost / 2;
            best = Some(best.map_or(cost, |b| b.min(cost)));
        }
        best.unwrap_or(60)
    }

    /// Many motifs from the seed and the turns of the look. Those out of the
    /// voice's reach fall away; of the best the picture picks one.
    ///
    /// Over 205 works the tries leave (median) 9 lines of 64, 18 of 128, 36
    /// of 256, 69 of 512 and 131 of 1024; the chosen line costs 34, 31, 30, 28
    /// and 26. Past 512 little is gained, and the time doubles.
    pub fn motif(&self, r: &Reading, face: &[(i32, i32)], dice: &Dice) -> Motif {
        let s = self.scale;
        let turns = r.turns();
        let k = face.len();
        let longest = (0..k).max_by_key(|&i| (face[i].1, i)).unwrap_or(0);
        let mut found: Vec<(i32, i32, Vec<i32>)> = Vec::new();
        for i in 0..512_u64 {
            let roll = |salt: u64, n: u64| dice.roll(1000 + 64 * i + salt, n) as i32;
            // Where the leap falls and how the looking is read.
            let leap = roll(0, k as u64 - 1);
            let phase = roll(1, turns.len().max(1) as u64) as usize;
            let start = {
                let home: Vec<i32> = self
                    .chords
                    .iter()
                    .filter(|c| at_home(s, c))
                    .flat_map(|c| c.list())
                    .collect();
                let pc = home
                    .get(roll(2, home.len().max(1) as u64) as usize)
                    .copied();
                pc.unwrap_or(s.home) + s.size() * (roll(3, 5) - 2)
            };
            let mut line = vec![start];
            let mut sign = 1;
            for j in 0..k - 1 {
                let last = line[j];
                let turn = turns.get((j + phase) % turns.len().max(1)).copied();
                sign = if j as i32 == leap + 1 {
                    -sign
                } else if roll(4 + j as u64, 4) == 0 {
                    -turn.unwrap_or(1)
                } else {
                    turn.unwrap_or(1)
                };
                let size = if j as i32 == leap {
                    let want = [50000, 50000, 70000, 80000, 90000][roll(20, 5) as usize];
                    (2..=s.size())
                        .min_by_key(|&d| (s.gap(last, last + sign * d).abs() - want).abs())
                        .unwrap_or(2)
                } else if roll(30 + j as u64, 9) == 0 {
                    0
                } else if roll(40 + j as u64, 6) == 0 {
                    2
                } else {
                    1
                };
                line.push(last + sign * size);
            }
            let _ = sign;
            let (low, high) = (line.iter().min().copied(), line.iter().max().copied());
            let (Some(low), Some(high)) = (low, high) else {
                continue;
            };
            let span = s.gap(low, high);
            // Room above for the summit.
            let room = s.gap(high, self.range.high);
            if low < self.range.low || room < 40000 || !(30000..=121000).contains(&span) {
                continue;
            }
            let leaps = line
                .windows(2)
                .filter(|w| (w[1] - w[0]).abs() > 1 && s.gap(w[0], w[1]).abs() >= 44000)
                .count() as i32;
            let mut cost = 2 * line_cost(s, &line) + 24 * (leaps - 1).abs();
            // The leap is remembered when it lands on a long note.
            if line.get(leap as usize + 1).is_some() && leap as usize + 1 == longest {
                cost -= 5;
            } else if leap as usize != longest {
                cost += 6;
            }
            let mean = line.iter().map(|&d| s.height(d)).sum::<i32>() / k as i32;
            let (floor, roof) = (s.height(self.range.low), s.height(self.range.high));
            cost += (mean - floor - (roof - floor) * 2 / 5).abs() / 5000;
            let last = line[k - 1];
            if s.pc(last) == s.home {
                cost += 9;
            }
            let mut colours = line.clone();
            colours.sort_unstable();
            colours.dedup();
            // Rocking between two notes is no tune.
            cost += 9 * line
                .windows(4)
                .filter(|w| w[0] == w[2] && w[1] == w[3])
                .count() as i32;
            cost += 7 * (4 - colours.len() as i32).max(0);
            if line.windows(4).any(|w| {
                let d = w[1] - w[0];
                d.abs() == 1 && w[2] - w[1] == d && w[3] - w[2] == d
            }) {
                cost += 5;
            }
            // A long note with a colour of its own, not the tonic or its fifth.
            let plain = |d: i32| s.pc(d) == s.home || s.pc(d) == s.fifth;
            let long: Vec<usize> = (0..k).filter(|&i| face[i].1 >= 18).collect();
            if !long.is_empty() && long.iter().all(|&i| plain(line[i])) {
                cost += 10;
            }
            cost += (50000 - span).max(0) / 5000 + (span - 90000).max(0) / 6000;
            cost += (70000 - room).max(0) / 5000;
            let tones: Vec<Tone> = face
                .iter()
                .zip(&line)
                .map(|(n, &pitch)| Tone {
                    at: n.0,
                    dur: n.1,
                    pitch,
                })
                .collect();
            let whole = self.best_fit(&tones, 0, 2 * self.bar, Goal::Free);
            let halves = self.best_fit(&tones, 0, self.bar, Goal::Free)
                + self.best_fit(&tones, self.bar, 2 * self.bar, Goal::Free);
            cost += (whole.min(halves + 8)) / 2;
            // How near is it to the way the shapes themselves lie?
            let like = r
                .path
                .iter()
                .cycle()
                .zip(&line)
                .map(|(p, &d)| ((1024 - p.y) * 7 / 1024 - (d - low)).abs())
                .sum::<i32>();
            found.push((cost, like, line));
        }
        found.sort();
        found.dedup_by(|a, b| a.2 == b.2);
        let best = found.first().map_or(0, |f| f.0);
        found.truncate(24);
        found.retain(|f| f.0 <= best + 16);
        found.sort_by_key(|f| (f.1, f.0, dice.roll(50, 2)));
        let pick = dice.roll(51, found.len().clamp(1, 9) as u64) as usize;
        let line = found.get(pick).map_or_else(
            || {
                let d = s.near((s.height(self.range.low) + s.height(self.range.high)) / 2);
                (0..k as i32)
                    .map(|i| d + [0, 1, 2, 1][i as usize % 4])
                    .collect()
            },
            |f| f.2.clone(),
        );
        Motif {
            face: face.to_vec(),
            line,
        }
    }
}

/// One unit asked of a singer.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub unit: Unit,
    pub goal: Goal,
    /// Where the middle of the unit lies in the range, 1/1000.
    pub lift: i32,
    /// Chords change with the bar (two) or once in two bars.
    pub split: bool,
}

#[derive(Clone)]
struct State {
    cost: i32,
    tones: Vec<Tone>,
    lines: Vec<Vec<i32>>,
    /// The rhythm of each unit's first bar.
    steps: Vec<Vec<(i32, i32)>>,
}

impl Motif {
    fn head(&self, bar: i32) -> Vec<(usize, i32, i32)> {
        self.face
            .iter()
            .enumerate()
            .filter(|(_, n)| n.0 < bar)
            .map(|(i, n)| (i, n.0, n.1))
            .collect()
    }
    fn crosses(&self, bar: i32) -> bool {
        self.face.iter().any(|n| n.0 < bar && n.0 + n.1 > bar)
    }
}

impl Singer<'_> {
    /// The rhythms a unit may take, and how each of its notes finds a pitch.
    fn shapes(&self, m: &Motif, ask: &Ask) -> Vec<Cell> {
        let bar = self.bar;
        let half = (bar / 2 + 6) / 12 * 12;
        let base = m.line[0];
        let head = m.head(bar);
        let inner: Vec<_> = head.iter().filter(|n| n.1 + n.2 <= bar).copied().collect();
        let crossing = m.crosses(bar);
        let own = |n: &(usize, i32, i32), sign: i32| (n.1, n.2, Own(sign * (m.line[n.0] - base)));
        // The first half of the motif, the part that is broken off and reused.
        let first: Vec<_> = inner
            .iter()
            .filter(|n| (0..half).contains(&n.1))
            .map(|n| (n.0, n.1, n.2.min(half - n.1)))
            .collect();
        // It again in the second half of a bar, from wherever the line is.
        let later = |at: i32, sign: i32| -> Cell {
            first
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    let way = if i == 0 {
                        Free
                    } else {
                        Step(sign * (m.line[n.0] - m.line[first[i - 1].0]))
                    };
                    (n.1 + at, n.2, way)
                })
                .collect()
        };
        let loosen = |mut cell: Cell, n: usize| {
            for x in cell.iter_mut().skip(1).rev().take(n) {
                x.2 = Free;
            }
            cell
        };
        match ask.unit {
            Unit::Rest => vec![vec![]],
            Unit::Motif | Unit::Shift | Unit::Mirror => {
                let sign = if ask.unit == Unit::Mirror { -1 } else { 1 };
                let all: Cell = (0..m.face.len())
                    .map(|i| (m.face[i].0, m.face[i].1, Own(sign * (m.line[i] - base))))
                    .collect();
                if ask.unit == Unit::Motif {
                    return vec![all];
                }
                // A new ending, or the same steps in a slightly other rhythm.
                let mut out = vec![loosen(all.clone(), 1), loosen(all.clone(), 2)];
                for cell in [split(&all, self.lilt), merge(&all)].into_iter().flatten() {
                    out.push(loosen(cell.clone(), 1));
                    out.push(cell);
                }
                out.push(all);
                out
            }
            Unit::Return => {
                let mut all: Cell = (0..m.face.len())
                    .map(|i| (m.face[i].0, m.face[i].1, Own(m.line[i] - base)))
                    .collect();
                let kept = all.iter().filter(|n| n.0 + n.1 <= bar).count();
                let n = all.len();
                all = loosen(all, (n - kept).max(1));
                let mut out = vec![all.clone()];
                // A held second bar moves on instead.
                if let Some(last) = all.last().copied()
                    && last.1 >= 30
                {
                    all.pop();
                    all.push((last.0, 12, Free));
                    all.push((last.0 + 12, last.1 - 12, Free));
                    out.push(all);
                }
                out
            }
            Unit::Answer => {
                let mut bodies: Vec<Cell> = Vec::new();
                for sign in [1, -1] {
                    // As the motif, or its first half and a long note, or a
                    // long note and then the first half, or plain steps.
                    let mut start: Cell = inner.iter().map(|n| own(n, sign)).collect();
                    bodies.push(loosen(start.clone(), 1));
                    start.retain(|n| (0..half).contains(&n.0));
                    let room = if crossing { half - 6 } else { half };
                    if !crossing {
                        start.push((half, bar - half, Free));
                        bodies.push(start);
                    }
                    let mut turned: Cell = vec![(0, half, Own(0))];
                    turned.extend(later(half, sign).into_iter().filter(|n| n.0 < half + room));
                    if turned.len() > 1 && first.len() < 5 {
                        bodies.push(turned);
                    }
                }
                bodies.push(vec![(0, 12, Own(0)), (12, 12, Free), (24, bar - 24, Free)]);
                if bar >= 48 {
                    bodies.push(vec![
                        (0, 12, Own(0)),
                        (12, 12, Free),
                        (24, 12, Free),
                        (36, 12, Free),
                    ]);
                    bodies.push(vec![(0, 24, Own(0)), (24, 12, Free), (36, 12, Free)]);
                    bodies.push(vec![(0, 18, Own(0)), (18, 6, Free), (24, 24, Free)]);
                }
                // The rest before the next pickup is a whole beat.
                let room = bar - 12 + m.face[0].0.min(0);
                let mut out = Vec::new();
                for body in bodies {
                    let ends: Vec<Cell> = if crossing {
                        let at = head.last().map_or(bar - 6, |n| n.1);
                        vec![vec![(at, bar + 24 - at, Free)], vec![(bar, 24, Free)]]
                    } else {
                        vec![
                            // Two beats and more of rest, unless this is home.
                            vec![(
                                bar,
                                room.min(if ask.goal == Goal::Close { 30 } else { 18 }),
                                Free,
                            )],
                            vec![(bar, 12, Free), (bar + 12, (room - 12).clamp(9, 15), Free)],
                            vec![(bar, 12, Free)],
                        ]
                    };
                    for end in ends {
                        let to = end[0].0;
                        let mut all: Cell = body.iter().filter(|n| n.0 < to).copied().collect();
                        if let Some(last) = all.last_mut() {
                            last.1 = last.1.min(to - last.0);
                        }
                        all.extend(end);
                        out.push(all);
                    }
                }
                out
            }
            Unit::Breath => {
                // Come to rest in the first bar and leave the second empty.
                let mut body: Cell = first.iter().map(|n| own(n, 1)).collect();
                body.push((half, bar - half, Free));
                let plain = vec![
                    (0, 12, Own(0)),
                    (12, half - 12, Free),
                    (half, bar - half, Free),
                ];
                let mut out = vec![body.clone(), loosen(body, 2)];
                if half > 12 {
                    out.push(plain);
                }
                out
            }
            Unit::Twice => {
                let cell: Cell = inner.iter().map(|n| own(n, 1)).collect();
                let mut out = Vec::new();
                for step in [-2, -1, 1, 2] {
                    let again: Cell = inner
                        .iter()
                        .filter(|n| n.1 >= 0)
                        .map(|n| (n.1 + bar, n.2, Own(m.line[n.0] - base + step)))
                        .collect();
                    let join = |b: Cell| -> Cell { cell.iter().chain(&b).copied().collect() };
                    // The second time shorter, or opening into a long note.
                    let mut long: Cell =
                        again.iter().filter(|n| n.0 < bar + half).copied().collect();
                    long.push((bar + half, bar - half - 12, Free));
                    let mut again = loosen(again, 1);
                    if let Some(last) = again.last_mut() {
                        last.1 = last.1.min((2 * bar - 12 - last.0).max(6));
                    }
                    out.push(join(again));
                    out.push(join(long));
                }
                out
            }
            Unit::Hold => {
                let end = 2 * bar;
                let mut out = vec![
                    vec![(0, bar, Own(0)), (bar, half, Free), (bar + half, 12, Free)],
                    vec![(0, bar - 12, Own(0)), (bar - 12, 12, Free), (bar, 24, Free)],
                    vec![
                        (0, bar + half, Own(0)),
                        (end - 18, 6, Free),
                        (end - 12, 9, Free),
                    ],
                ];
                // The broken-off head of the motif falls into the long note.
                let mut into: Cell = first.iter().map(|n| own(n, 1)).collect();
                into.push((half, bar, Free));
                let mut tail = into.clone();
                tail.push((bar + half, 12, Free));
                out.push(loosen(into, 1));
                out.push(loosen(tail, 1));
                out
            }
            Unit::Run => {
                // In the gait of the song; a choir cannot hurry.
                let k = if self.slow {
                    12
                } else if self.lilt {
                    8
                } else {
                    6
                };
                let mut out = Vec::new();
                for (from, up) in [(half, 1), (half - 12, 1), (half, -1)] {
                    let mut run: Cell = vec![(0, from.max(12), Own(0))];
                    let mut t = from.max(12);
                    while t < bar {
                        run.push((t, k, Step(up)));
                        t += k;
                    }
                    let mut long = run.clone();
                    long.push((bar, bar - 12, Free));
                    run.extend([(bar, 24, Free), (bar + 24, bar - 36, Free)]);
                    run.retain(|n| n.1 > 0);
                    out.extend([long, run]);
                }
                // From a pickup, straight up to it.
                out.push(vec![
                    (-2 * k, k, Own(0)),
                    (-k, k, Step(1)),
                    (0, bar - 12, Free),
                    (bar - 12, 12, Free),
                    (bar, 24, Free),
                ]);
                out
            }
            Unit::Late => {
                let off = if self.lilt { 8 } else { 6 };
                let mut tail = later(half, 1);
                if let Some(n) = tail.first_mut() {
                    n.2 = Own(0);
                }
                let mut out = Vec::new();
                for sign in [1, -1] {
                    // The head of the motif in the second half of the bar.
                    let mut moved = tail.clone();
                    for n in &mut moved {
                        if let Step(d) = n.2 {
                            n.2 = Step(sign * d);
                        }
                    }
                    moved.push((bar, 30, Free));
                    out.push(moved);
                }
                out.push(vec![
                    (off, 24 - off, Own(0)),
                    (24, 12, Free),
                    (bar - 12 + 12 * i32::from(bar < 48), 12, Free),
                    (bar + 12 * i32::from(bar < 48), 24, Free),
                ]);
                out.push(vec![
                    (off, 24 - off, Own(0)),
                    (24, bar - 24, Free),
                    (bar, 12, Free),
                    (bar + 12, 18, Free),
                ]);
                out.push(vec![
                    (12, half, Own(0)),
                    (12 + half, bar - half - 12, Free),
                    (bar, 30, Free),
                ]);
                out
            }
            Unit::Slow => {
                let mut out = Vec::new();
                for sign in [1, -1] {
                    let mut all: Cell = Vec::new();
                    for n in head.iter().filter(|n| n.1 >= 0) {
                        let at = (2 * n.1 + 3) / 6 * 6;
                        let end = ((2 * (n.1 + n.2) + 3) / 6 * 6).min(2 * bar - 12);
                        // Short notes that double to less than a beat are let go.
                        if end - at >= 12 && at < 2 * bar - 12 {
                            all.push((at, (end - at).min(48), Own(sign * (m.line[n.0] - base))));
                        }
                    }
                    // Join what the dropped notes left open.
                    for i in 1..all.len() {
                        let next = all[i].0;
                        all[i - 1].1 = (next - all[i - 1].0).min(48);
                    }
                    if all.len() < 3 {
                        all = vec![
                            (0, bar - 12, Own(0)),
                            (bar - 12, 12, Free),
                            (bar, bar - 12, Free),
                        ];
                    }
                    if let Some(last) = all.last_mut() {
                        last.1 = last.1.min(24).min((2 * bar - 24 - last.0).max(12));
                    }
                    out.push(loosen(all.clone(), 2));
                    out.push(loosen(all, 1));
                }
                // A long note, then movement.
                out.push(vec![
                    (0, bar, Own(0)),
                    (bar, 12, Free),
                    (bar + 12, bar - 30, Free),
                ]);
                out
            }
            Unit::Summit => {
                let at = if crossing {
                    head.last().map_or(bar, |n| n.1)
                } else {
                    bar
                };
                let mut fall: Cell = vec![(at, bar + 24 - at, Free), (bar + 24, 12, Step(-1))];
                if bar >= 48 {
                    fall.push((bar + 36, 12, Step(-1)));
                }
                let mut out = Vec::new();
                let body: Cell = inner.iter().map(|n| own(n, 1)).collect();
                let walk = vec![
                    (0, 18, Own(0)),
                    (18, 6, Free),
                    (24, (at - 24).min(12), Free),
                    (36, at - 36, Free),
                ];
                for mut b in [loosen(body.clone(), 1), loosen(body, 2), walk] {
                    b.retain(|n| n.0 < at && n.1 > 0);
                    b.extend(&fall);
                    out.push(b);
                }
                out
            }
        }
    }

    /// Every way to place one unit in the range, the better ones first.
    fn ways(&self, m: &Motif, ask: &Ask, base: i32, top: i32) -> Vec<(i32, Vec<Tone>)> {
        let found = self.placed(m, ask, base, top);
        if found.is_empty() && !matches!(ask.unit, Unit::Rest | Unit::Answer) {
            // Too wide for the register: answer instead.
            let ask = Ask {
                unit: Unit::Answer,
                ..*ask
            };
            return self.placed(m, &ask, base, top);
        }
        found
    }

    fn placed(&self, m: &Motif, ask: &Ask, base: i32, top: i32) -> Vec<(i32, Vec<Tone>)> {
        let s = self.scale;
        let mut out = Vec::new();
        if ask.unit == Unit::Rest {
            return vec![(0, Vec::new())];
        }
        let anchors: Vec<i32> = if matches!(ask.unit, Unit::Motif | Unit::Return) {
            vec![m.line[0]]
        } else {
            (self.range.low..=top)
                .filter(|&d| d != m.line[0] || ask.unit != Unit::Shift)
                .collect()
        };
        let (low, high) = (s.height(self.range.low), s.height(self.range.high));
        let want = low + (high - low) / 1000 * ask.lift;
        let mut lines: Vec<(i32, i32, usize, Vec<i32>)> = Vec::new();
        let mut shapes = self.shapes(m, ask);
        for cell in &mut shapes {
            if self.lilt {
                // The off-beat of a lilting song is the third of the beat.
                for n in cell.iter_mut() {
                    let end = lilting(n.0 + n.1);
                    n.0 = lilting(n.0);
                    n.1 = end - n.0;
                }
            }
            // In order, and none into the next.
            let mut i = 1;
            while i < cell.len() {
                if cell[i].0 <= cell[i - 1].0 {
                    cell.remove(i - 1);
                    i = i.max(2) - 1;
                    continue;
                }
                cell[i - 1].1 = cell[i - 1].1.min(cell[i].0 - cell[i - 1].0);
                i += 1;
            }
            cell.retain(|n| n.1 > 0);
        }
        let cap = match ask.unit {
            Unit::Summit => top,
            Unit::Motif => self.range.high,
            _ => top - 1,
        };
        const NEAR: [i32; 4] = [-1, 1, -2, 2];
        for (which, shape) in shapes.iter().enumerate() {
            let free = shape.iter().filter(|n| n.2 == Free).count() as u32;
            let k = shape.len();
            // The last free note reaches a little further.
            let ways = 4_i32.pow(free.saturating_sub(1)) * if free > 0 { 7 } else { 1 };
            for &anchor in &anchors {
                'code: for code in 0..ways {
                    let mut code = code;
                    let mut left = free;
                    let mut line: Vec<i32> = Vec::with_capacity(k);
                    for n in shape {
                        let last = line.last().copied().unwrap_or(anchor);
                        let d = match n.2 {
                            Own(d) => anchor + d,
                            Step(d) => last + d,
                            Free if left == 1 => {
                                left = 0;
                                last + code % 7 - 3
                            }
                            Free => {
                                left -= 1;
                                let step = NEAR[code as usize % 4];
                                code /= 4;
                                last + step
                            }
                        };
                        if d < self.range.low || d > cap {
                            continue 'code;
                        }
                        line.push(d);
                    }
                    let mut cost = line_cost(s, &line);
                    if ask.unit == Unit::Summit {
                        // The highest note is the long one, reached not too far.
                        let i = k - if self.bar >= 48 { 3 } else { 2 };
                        if line[i] != top || line.iter().filter(|&&d| d == top).count() != 1 {
                            continue;
                        }
                        cost += (s.gap(line[i - 1], top) - 71000).max(0) / 4000;
                    }
                    let last = line[k - 1];
                    let before = line[k - 2];
                    cost += match ask.goal {
                        Goal::Free => 0,
                        Goal::Open => 40 * i32::from(s.pc(last) == s.home),
                        Goal::Close => {
                            if s.pc(last) != s.home {
                                400
                            } else if s.pc(before) == s.pc(s.home + s.leading)
                                && (before - last).abs() == 1
                            {
                                0
                            } else if (before - last).abs() == 1 {
                                3
                            } else {
                                12
                            }
                        }
                    };
                    let mean = line.iter().map(|&d| s.height(d)).sum::<i32>() / k as i32;
                    if !matches!(ask.unit, Unit::Motif | Unit::Return) {
                        cost += (mean - want).abs() / 6000;
                    }
                    lines.push((cost, code, which, line));
                }
            }
        }
        lines.sort_unstable();
        // The better ones of every rhythm, not of the easiest rhythm alone.
        let mut taken = vec![0; shapes.len()];
        lines.retain(|l| {
            taken[l.2] += 1;
            taken[l.2] <= 60
        });
        let end = base + 2 * self.bar;
        let mid = base + self.bar;
        for (cost, _, which, line) in lines {
            let tones: Vec<Tone> = (shapes[which].iter().zip(&line))
                .map(|(n, &pitch)| Tone {
                    at: base + n.0,
                    dur: n.1,
                    pitch,
                })
                .collect();
            let fits = if ask.split {
                self.best_fit(&tones, base, mid, Goal::Free)
                    + self.best_fit(&tones, mid, end, ask.goal)
            } else {
                self.best_fit(&tones, base, end, ask.goal)
            };
            out.push((cost + fits, tones));
        }
        out.sort_by_cached_key(|w| (w.0, w.1.iter().map(|t| (t.at, t.pitch)).collect::<Vec<_>>()));
        let mut taken: Vec<(Vec<(i32, i32)>, i32)> = Vec::new();
        out.retain(|w| {
            let steps: Vec<(i32, i32)> = w.1.iter().map(|t| (t.at, t.dur)).collect();
            let i = taken.iter().position(|t| t.0 == steps).unwrap_or_else(|| {
                taken.push((steps, 0));
                taken.len() - 1
            });
            taken[i].1 += 1;
            taken[i].1 <= 14
        });
        out
    }

    /// Sing a part: a search over its units together, so that every join is
    /// a melodic step as well.
    pub fn sing(&self, m: &Motif, asks: &[Ask], top: i32, dice: &Dice) -> Vec<Tone> {
        let s = self.scale;
        let mut beam = vec![State {
            cost: 0,
            tones: vec![],
            lines: vec![],
            steps: vec![],
        }];
        for (i, ask) in asks.iter().enumerate() {
            let base = i as i32 * 2 * self.bar;
            // Only the summit itself may touch the top.
            let ways = self.ways(m, ask, base, top);
            let lines: Vec<Vec<i32>> = (ways.iter())
                .map(|w| w.1.iter().map(|t| t.pitch).collect())
                .collect();
            let steps: Vec<Vec<(i32, i32)>> = ways
                .iter()
                .map(|w| {
                    let first = w.1.iter().map(|t| (t.at - base, t.dur));
                    first.filter(|n| (0..self.bar).contains(&n.0)).collect()
                })
                .collect();
            let colours = |line: &[i32]| line.iter().fold(0_u16, |m, &d| m | 1 << s.pc(d));
            let shades: Vec<u16> = lines.iter().map(|l| colours(l)).collect();
            let mut next = Vec::new();
            for state in &beam {
                let before = state.lines.last().map_or(0, |l| colours(l));
                let mut tail: Vec<i32> =
                    state.tones.iter().rev().take(3).map(|t| t.pitch).collect();
                tail.reverse();
                for (w, (cost, tones)) in ways.iter().enumerate() {
                    let line = &lines[w];
                    let mut c =
                        state.cost + cost + dice.roll(7000 + 97 * i as u64 + w as u64, 4) as i32;
                    if let (Some(a), Some(b)) = (state.tones.last(), tones.first()) {
                        // After a breath the voice may come in anywhere near.
                        let breath = b.at - (a.at + a.dur) >= BEAT;
                        let step = cost_of_step(s, a.pitch, b.pitch);
                        c += if a.pitch == b.pitch {
                            2 + 4 * i32::from(!breath)
                        } else if breath {
                            step * 2 / 3
                        } else {
                            step
                        };
                        c += 14 * i32::from(self.slow && breath && s.clash(a.pitch, b.pitch));
                    }
                    // One rhythm after another: the face returns, the rest moves on.
                    if !matches!(ask.unit, Unit::Motif | Unit::Return) {
                        for (back, old) in state.steps.iter().rev().take(4).enumerate() {
                            if *old == steps[w] {
                                c += [22, 14, 8, 6][back];
                            }
                        }
                    }
                    if !line.is_empty() {
                        // No rocking between two notes over a join, and
                        // every two units use most of the scale's colours.
                        let n = tail.len();
                        let note = |i: usize| if i < n { tail[i] } else { line[i - n] };
                        let rocks = (0..(n + line.len()).saturating_sub(3))
                            .filter(|&i| note(i) == note(i + 2) && note(i + 1) == note(i + 3))
                            .count();
                        c += 9 * rocks as i32;
                        c += 6 * (5 - (before | shades[w]).count_ones() as i32).max(0);
                    }
                    if ask.unit != Unit::Motif && !line.is_empty() {
                        // Say nothing twice that is not the motif.
                        c += 22 * state.lines.iter().filter(|l| *l == line).count() as i32;
                        if state
                            .lines
                            .last()
                            .is_some_and(|l| l.last() == line.last() && l.len() > 1)
                        {
                            c += 6;
                        }
                    }
                    next.push((c, state, w));
                }
            }
            if next.is_empty() {
                // Nothing fits the register: let the unit pass in silence.
                continue;
            }
            next.sort_by_key(|n| (n.0, n.2));
            next.truncate(48);
            let grown = next
                .iter()
                .map(|&(cost, state, w)| {
                    let mut state = state.clone();
                    state.cost = cost;
                    state.lines.push(lines[w].clone());
                    state.steps.push(steps[w].clone());
                    // A pickup takes its time from the note before it.
                    if let Some(b) = ways[w].1.first() {
                        while state.tones.last().is_some_and(|a| a.at + 3 > b.at) {
                            state.tones.pop();
                        }
                    }
                    if let (Some(a), Some(b)) = (state.tones.last_mut(), ways[w].1.first())
                        && a.at + a.dur > b.at
                    {
                        a.dur = (b.at - a.at).max(3);
                    }
                    state.tones.extend(&ways[w].1);
                    state
                })
                .collect();
            beam = grown;
        }
        beam.swap_remove(0).tones
    }
}

/// The melody as it lingers: the last note before a rest rings on into it.
pub fn ringing(tones: &[Tone], end: i32) -> Vec<Tone> {
    let mut out = tones.to_vec();
    for (i, tone) in out.iter_mut().enumerate() {
        let next = tones.get(i + 1).map_or(end, |t| t.at);
        if next - tone.at - tone.dur >= BEAT {
            tone.dur = (tone.dur + 18).min(next - tone.at);
        }
    }
    out
}

pub fn ask(unit: Unit, goal: Goal, lift: i32) -> Ask {
    Ask {
        unit,
        goal,
        lift,
        split: false,
    }
}

/// What breaks the walk of one rhythm, a new one each time it is asked.
fn others(dice: &Dice, salt: u64) -> [Unit; 3] {
    use Unit::{Hold, Late, Run};
    [
        [Hold, Run, Late],
        [Run, Late, Hold],
        [Late, Hold, Run],
        [Hold, Late, Run],
        [Run, Hold, Late],
        [Late, Run, Hold],
    ][dice.roll(120 + salt, 6) as usize]
}

/// The units of each part, two bars each.
pub fn first_part(plan: Plan, bars: i32, dice: &Dice) -> Vec<Ask> {
    use Goal::{Close, Free, Open};
    use Unit::{Answer, Breath, Mirror, Motif, Return, Shift, Twice};
    let [x, y, _] = others(dice, 1);
    match (plan, bars > 8) {
        (Plan::Question, false) => vec![
            ask(Motif, Free, 400),
            ask(x, Open, 420),
            ask(Motif, Free, 400),
            ask(Answer, Close, 350),
        ],
        (Plan::Question, true) => vec![
            ask(Motif, Free, 400),
            ask(Answer, Open, 420),
            ask(Motif, Free, 400),
            ask(Breath, Open, 330),
            ask(x, Free, 560),
            ask(Shift, Open, 600),
            ask(y, Free, 520),
            ask(Answer, Close, 350),
        ],
        (Plan::Build, false) => vec![
            ask(Motif, Free, 400),
            ask(Shift, Open, 520),
            ask(x, Free, 600),
            ask(Answer, Close, 380),
        ],
        (Plan::Build, true) => vec![
            ask(Motif, Free, 400),
            ask(Shift, Open, 520),
            ask(x, Free, 560),
            ask(Breath, Open, 420),
            ask(Return, Free, 400),
            ask(y, Open, 600),
            ask(Twice, Free, 640),
            ask(Answer, Close, 380),
        ],
        (Plan::Song, false) => vec![
            ask(Motif, Free, 400),
            ask(Answer, Open, 380),
            ask(x, Free, 560),
            ask(Answer, Close, 380),
        ],
        (Plan::Song, true) => vec![
            ask(Motif, Free, 400),
            ask(Answer, Open, 400),
            ask(Motif, Free, 400),
            ask(Breath, Open, 340),
            ask(Mirror, Free, 600),
            ask(x, Open, 560),
            ask(Return, Free, 400),
            ask(Answer, Close, 380),
        ],
    }
}

pub fn second_part(plan: Plan, dice: &Dice) -> Vec<Ask> {
    use Goal::{Free, Open};
    use Unit::{Answer, Return, Shift};
    let [x, y, _] = others(dice, 2);
    match plan {
        Plan::Question => vec![
            ask(Return, Free, 420),
            ask(Answer, Open, 480),
            ask(x, Free, 620),
            ask(Answer, Open, 520),
        ],
        Plan::Build => vec![
            ask(Shift, Free, 480),
            ask(x, Open, 560),
            ask(Return, Free, 420),
            ask(y, Open, 540),
        ],
        Plan::Song => vec![
            ask(Return, Free, 420),
            ask(x, Open, 520),
            ask(Shift, Free, 560),
            ask(Answer, Open, 480),
        ],
    }
}

pub fn middle_part(bars: i32, dice: &Dice) -> Vec<Ask> {
    use Goal::{Free, Open};
    use Unit::{Breath, Shift, Slow};
    let [x, y, _] = others(dice, 3);
    if bars > 8 {
        vec![
            ask(Slow, Free, 450),
            ask(Slow, Open, 520),
            ask(x, Free, 600),
            ask(Breath, Open, 500),
            ask(Slow, Free, 600),
            ask(Shift, Open, 680),
            ask(y, Free, 600),
            ask(Breath, Open, 450),
        ]
    } else {
        vec![
            ask(Slow, Free, 450),
            ask(Slow, Open, 600),
            ask(x, Free, 600),
            ask(Breath, Open, 450),
        ]
    }
}

pub fn last_part(plan: Plan, bars: i32, dice: &Dice) -> Vec<Ask> {
    use Goal::{Close, Free, Open};
    use Unit::{Answer, Breath, Motif, Run, Shift, Summit, Twice};
    let [x, y, z] = others(dice, 4);
    let rise = match plan {
        Plan::Build => Twice,
        Plan::Song => Run,
        Plan::Question => Shift,
    };
    let other = if y == rise { z } else { y };
    if bars > 8 {
        vec![
            ask(Motif, Free, 420),
            ask(Answer, Open, 420),
            ask(if x == rise { z } else { x }, Free, 540),
            ask(Breath, Open, 560),
            ask(rise, Free, 680),
            ask(Summit, Open, 850),
            ask(other, Free, 520),
            ask(Answer, Close, 350),
        ]
    } else {
        vec![
            ask(Motif, Free, 420),
            ask(rise, Open, 640),
            ask(Summit, Free, 850),
            ask(Answer, Close, 380),
        ]
    }
}

/// The same words sung again: one note of a returning motif comes early,
/// or late, or from the step above.
pub fn retell(singer: &Singer, tones: &mut Vec<Tone>, span: (i32, i32), turn: i32) {
    let s = singer.scale;
    let spots: Vec<usize> = (1..tones.len())
        .filter(|&i| {
            let (p, t) = (tones[i - 1], tones[i]);
            t.at > span.0 + 6 && t.at < span.1 && t.at % BEAT == 0 && p.at + p.dur == t.at
        })
        .collect();
    let find = |ok: &dyn Fn(Tone, Tone) -> bool| {
        let found = spots.iter().filter(|&&i| ok(tones[i - 1], tones[i]));
        found.max_by_key(|&&i| tones[i].dur).copied()
    };
    let early = find(&|p, t| p.dur >= 12 && t.dur >= 12 && p.pitch != t.pitch);
    let late = find(&|p, t| t.dur >= 18 && p.dur <= 24 && p.pitch != t.pitch);
    let grace = find(&|p, t| {
        t.dur >= 18
            && p.pitch != t.pitch + 1
            && (8000..=25000).contains(&s.gap(t.pitch, t.pitch + 1))
    });
    let order = match turn.rem_euclid(3) {
        0 => [0, 1, 2],
        1 => [1, 2, 0],
        _ => [2, 0, 1],
    };
    for kind in order {
        match kind {
            0 => {
                if let Some(i) = early {
                    let d = if singer.lilt { 4 } else { 6 };
                    tones[i - 1].dur -= d;
                    tones[i].at -= d;
                    tones[i].dur += d;
                    return;
                }
            }
            1 => {
                if let Some(i) = late {
                    let d = if singer.lilt { 8 } else { 6 };
                    tones[i - 1].dur += d;
                    tones[i].at += d;
                    tones[i].dur -= d;
                    return;
                }
            }
            _ => {
                if let Some(i) = grace {
                    let t = tones[i];
                    let d = if singer.slow { 6 } else { 3 };
                    tones[i].at += d;
                    tones[i].dur -= d;
                    tones.insert(
                        i,
                        Tone {
                            at: t.at,
                            dur: d,
                            pitch: t.pitch + 1,
                        },
                    );
                    return;
                }
            }
        }
    }
}
