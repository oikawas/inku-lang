//! The players around the melody: bass, chords, a second voice, small
//! answers in the rests, and drums. Each keeps out of the melody's way.
use super::reading::{Opening, Reading};
use super::scale::{OCTAVE, Scale, cents_of};
use super::tune::{self, Tone, Unit};
use super::{BEAT, Dice, Part, Slot};
use crate::{Event, Layer, LayerOrigin, LayerRole, SONG_RULE};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Lead,
    Chord,
    Bass,
    Second,
    Spark,
    Great,
    Light,
}

impl Role {
    /// Gain (1/100 dB), share of the reverb.
    fn desk(self) -> (i16, u16) {
        match self {
            Role::Lead => (-600, 540),
            Role::Chord => (-1400, 900),
            Role::Bass => (-1000, 300),
            Role::Second => (-1200, 700),
            Role::Spark => (-1600, 1000),
            Role::Great => (-600, 500),
            Role::Light => (-900, 400),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    /// One long breath a chord.
    Breath,
    /// Low, then high: a slow walk through the bar.
    Pulse,
    Broken,
    /// Between the beats.
    Off,
}
use Figure::{Breath, Broken, Off, Pulse};

pub struct Ensemble {
    pub lead: &'static str,
    pub middle: &'static str,
    /// Chords for the first, second, middle and last part.
    pub chords: [(&'static str, Figure); 4],
    pub bass: &'static str,
    pub second: &'static str,
    pub spark: &'static str,
    pub great: &'static str,
    pub gong: bool,
    pub wood: bool,
    /// Heavy strokes only where a part begins.
    pub sparse: bool,
}

const fn ensemble(
    [lead, middle, bass, second, spark, great]: [&'static str; 6],
    chords: [(&'static str, Figure); 4],
    [gong, wood, sparse]: [bool; 3],
) -> Ensemble {
    Ensemble {
        lead,
        middle,
        chords,
        bass,
        second,
        spark,
        great,
        gong,
        wood,
        sparse,
    }
}

const TINE: &str = "keys.tine";
const PIANO: &str = "keys.soft";
const ROUND: &str = "bass.round";
const BRIGHT: &str = "bass.bright";
const BRASS: &str = "brass.analog";
const AH: &str = "formant.lead.a";
const OO: &str = "formant.lead.u";
const MEN: &str = "formant.lead.low";
const PAD: &str = "pad.short";
const KEYS: &str = "modal.soft_keys";
const BOWS: &str = "strings.ensemble";
const GREAT: &str = "drum.great";
const KICK: &str = "drum.kick";
const GONG: &str = "drum.gong";
const WOOD: &str = "modal.wood";

pub static ENSEMBLES: [Ensemble; 9] = [
    // Night keys
    ensemble(
        [TINE, OO, ROUND, OO, "bell.glass", GREAT],
        [(PAD, Breath), (PAD, Breath), (TINE, Broken), (PAD, Breath)],
        [false, false, false],
    ),
    // Low song
    ensemble(
        [ROUND, TINE, BOWS, OO, "sho", GREAT],
        [(TINE, Breath), (TINE, Off), (PAD, Breath), (TINE, Pulse)],
        [false, true, false],
    ),
    // Cathedral
    ensemble(
        [AH, TINE, BOWS, TINE, "fm.bell", GREAT],
        [(BOWS, Breath), (BOWS, Pulse), (BOWS, Breath), (BOWS, Pulse)],
        [true, false, false],
    ),
    // Electric river
    ensemble(
        [BRIGHT, OO, ROUND, OO, "seq.square", KICK],
        [(PAD, Breath), (PAD, Pulse), (PAD, Breath), (PAD, Breath)],
        [false, false, false],
    ),
    // City lights
    ensemble(
        [TINE, BRIGHT, ROUND, BOWS, "fm.metallophone.tuned", GREAT],
        [(OO, Breath), (OO, Breath), (TINE, Off), (OO, Breath)],
        [false, true, false],
    ),
    // Tide
    ensemble(
        [OO, TINE, ROUND, MEN, BOWS, GREAT],
        [(PAD, Breath), (PAD, Breath), (PAD, Breath), (PAD, Pulse)],
        [false, false, true],
    ),
    // Chamber
    ensemble(
        [BOWS, AH, BOWS, AH, "bell.glass", GREAT],
        [
            (PIANO, Broken),
            (PIANO, Pulse),
            (PIANO, Broken),
            (PIANO, Broken),
        ],
        [false, false, false],
    ),
    // Shadow
    ensemble(
        [MEN, BRIGHT, BOWS, BOWS, KEYS, GREAT],
        [(BOWS, Breath), (BOWS, Pulse), (BOWS, Pulse), (BOWS, Breath)],
        [true, false, false],
    ),
    // Analog
    ensemble(
        [BRASS, AH, ROUND, TINE, "seq.square", GREAT],
        [(PAD, Breath), (BOWS, Pulse), (BOWS, Breath), (PAD, Pulse)],
        [false, false, false],
    ),
];

/// Three ensembles that suit the picture, one of them by the seed.
pub fn choose(r: &Reading, dice: &Dice) -> u8 {
    let dark = i32::from(r.light < 95);
    let pale = i32::from(r.light > 165);
    let warm = i32::from(r.warm > 18);
    let cool = i32::from(r.warm < -8);
    let few = i32::from(r.density == 0);
    let many = i32::from(r.density == 2);
    let lines = i32::from(r.filled < 350);
    let planes = i32::from(r.cover > 300);
    let round = i32::from(r.curved > 600);
    let points = [
        2 * dark + cool + round,
        2 * lines + dark + few,
        2 * planes + pale + few,
        2 * lines + many + (1 - round) + cool,
        2 * many + warm + (1 - lines),
        2 * round + cool + pale,
        2 * pale + warm + (1 - planes),
        2 * dark + planes + warm,
        planes + (1 - round) + cool + dark,
    ];
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by_key(|&i| -(4 * points[i] + dice.roll(400 + i as u64, 7) as i32));
    order[dice.roll(410, 3) as usize] as u8 + 1
}

/// Where a leading voice sings well, in cents ×100 above 1 Hz.
pub fn singing(voice: &str) -> (i32, i32) {
    let (low, high) = match voice {
        ROUND => (82, 328),
        BRIGHT => (84, 392),
        BRASS => (220, 740),
        MEN => (98, 345),
        AH | OO => (225, 760),
        _ => (240, 880),
    };
    (cents_of(f64::from(low)), cents_of(f64::from(high)))
}

pub fn slow(voice: &str) -> bool {
    voice.starts_with("formant") || voice.starts_with("strings")
}
pub fn deep(voice: &str) -> bool {
    matches!(voice, ROUND | BRIGHT | MEN)
}
/// A voice whose tunes go at a broad pace.
pub fn broad(voice: &str) -> bool {
    slow(voice) || deep(voice) || voice == BRASS
}
fn struck(voice: &str) -> bool {
    !slow(voice) && !voice.starts_with("pad") && voice != "sho"
}

/// Does the voice let go quickly when its next note follows at once?
fn joins(voice: &str) -> bool {
    voice.starts_with("formant") || matches!(voice, PAD | TINE | ROUND | BRIGHT | BRASS)
}

/// Milliseconds until a released note is 20 dB down.
fn tail(voice: &str) -> i32 {
    match voice {
        "sho" => 1800,
        "bell.glass" => 1300,
        PAD => 750,
        BOWS => 540,
        ROUND | BRIGHT => 220,
        BRASS => 170,
        v if v.starts_with("formant") => 1300,
        _ => 420,
    }
}

#[derive(Clone, Debug)]
pub struct Note {
    pub role: Role,
    pub voice: &'static str,
    pub at: i32,
    pub dur: i32,
    pub key: usize,
    pub degree: i32,
    pub velocity: u16,
    /// Notes of one gesture move one shape of the painting.
    pub hand: u32,
}

pub struct Band<'a> {
    pub r: &'a Reading,
    pub dice: &'a Dice,
    pub players: &'static Ensemble,
    pub keys: &'a [Scale; 2],
    pub parts: &'a [Part],
    pub slots: &'a [Slot],
    pub roomy: bool,
    /// Three to the beat.
    pub lilt: bool,
    pub bar: i32,
    pub end: i32,
    pub beat_samples: i32,
    pub notes: Vec<Note>,
    /// Chords and bass keep silent here.
    pub cuts: Vec<(i32, i32)>,
    pub gaps: Vec<(i32, i32, u16)>,
}

const LEVEL: [i32; 6] = [600, 720, 760, 680, 820, 620];

impl Band<'_> {
    pub fn play(&mut self) {
        self.strokes();
        self.silences();
        self.lead();
        self.bass();
        // The second voice first: the chords make room for it.
        self.second();
        self.chords();
        self.sparks();
        self.light();
        self.tidy();
    }

    fn ticks(&self, ms: i32) -> i32 {
        (ms * 48 * BEAT + self.beat_samples - 1) / self.beat_samples
    }

    /// Every melody note, in order.
    fn melody(&self) -> Vec<(usize, Tone)> {
        self.parts
            .iter()
            .flat_map(|p| p.tones.iter().map(|&t| (p.key, t)))
            .collect()
    }

    /// How long a tone would rub against the melody or its lingering ends.
    fn rubs(&self, h: i32, from: i32, to: i32) -> i32 {
        let mut ticks = 0;
        for p in self.parts {
            let s = &self.keys[p.key];
            let part = p.from + p.bars * self.bar;
            if p.from >= to || part + 18 <= from {
                continue;
            }
            for (j, t) in p.tones.iter().enumerate() {
                let next = p.tones.get(j + 1).map_or(part, |n| n.at);
                let mut end = t.at + t.dur;
                if slow(p.lead) && next - end >= BEAT {
                    end = (end + 18).min(next);
                }
                let shared = end.min(to) - t.at.max(from);
                if shared > 0 && super::scale::clashes(s.height(t.pitch) - h) {
                    ticks += shared;
                }
            }
        }
        ticks
    }

    /// A short kick, a synth horn or a figure that runs on leaves a heavy
    /// stroke alone: there it is struck harder and the bass falls with it.
    fn firm(&self) -> bool {
        self.players.great == KICK
            || self.players.lead == BRASS
            || self.players.chords[0].1 == Broken
    }

    fn height(&self, n: &Note) -> i32 {
        self.keys[n.key].height(n.degree)
    }

    /// The heavy strokes, and the held breath before and after each.
    fn strokes(&mut self) {
        let phrase = 4 * self.bar;
        let mut hits: Vec<(i32, u16)> = Vec::new();
        if self.r.opening == Opening::Stroke {
            hits.push((0, 820));
        }
        for (i, p) in self.parts.iter().enumerate().skip(1) {
            let head = [0, 900, 760, 860, 950, 880][i];
            hits.push((p.from, head));
            if self.players.sparse && i != 4 || self.roomy || i == 5 {
                continue;
            }
            for n in 1..p.bars / 4 {
                // The middle part keeps four bars free after its first stroke.
                if i != 3 || n > 1 {
                    let soft = if self.firm() { 720 } else { 600 };
                    hits.push((
                        p.from + n * phrase,
                        if i == 4 { soft.max(740) } else { soft },
                    ));
                }
            }
        }
        let last = &self.parts[4];
        if let Some(u) = last.units.iter().position(|&u| u == Unit::Summit) {
            hits.push((last.from + u as i32 * 2 * self.bar + self.bar, 860));
        }
        for &(at, velocity) in &hits {
            let part = self.parts.iter().any(|p| p.from == at);
            self.notes.push(Note {
                role: Role::Great,
                voice: self.players.great,
                at,
                dur: 24,
                key: 0,
                degree: self.drum(self.players.great),
                velocity,
                hand: 0,
            });
            if self.players.gong && part && velocity >= 860 {
                self.notes.push(Note {
                    role: Role::Great,
                    voice: GONG,
                    at,
                    dur: 48,
                    key: 0,
                    degree: self.gong(at),
                    velocity: 640,
                    hand: 1,
                });
            }
            let back = if self.lilt {
                tune::lilting(at + 6)
            } else {
                at + 6
            };
            if part {
                self.cuts.push((at - 6, back));
                if at == 0 {
                    self.cuts.push((self.end - 6, self.end));
                }
            } else if velocity < 860 {
                let breath = if self.firm() { 6 } else { 3 };
                self.cuts.push((at - breath, back));
            }
        }
    }

    /// The gong rings for ten seconds: of its pitches the one that rubs least
    /// against the chords it rings into.
    fn gong(&self, at: i32) -> i32 {
        let s = &self.keys[0];
        let until = at + self.ticks(10_000);
        let rubs = |h: i32| {
            let mut sum = 0;
            for slot in self.slots.iter().filter(|c| c.to > at && c.from < until) {
                let k = &self.keys[slot.key];
                let near = (until - slot.from.max(at)) / BEAT;
                let clash = |pc: i32| super::scale::clashes(k.height(pc) - h);
                sum += near * slot.chord.list().filter(|&pc| clash(pc)).count() as i32;
            }
            sum
        };
        let usual = self.drum(GONG);
        let body = cents_of(70.0)..=cents_of(108.0);
        let low = s.near(cents_of(70.0));
        (low..=low + s.size())
            .filter(|&d| body.contains(&s.height(d)))
            .min_by_key(|&d| (rubs(s.height(d)), d != usual, d))
            .unwrap_or(usual)
    }

    fn hits(&self) -> Vec<i32> {
        (self.notes.iter())
            .filter(|n| n.role == Role::Great)
            .map(|n| n.at)
            .collect()
    }

    /// A drum speaks on the tonic or the fifth, whichever lies in its body.
    fn drum(&self, voice: &str) -> i32 {
        let s = &self.keys[0];
        let want = cents_of(if voice == GONG { 88.0 } else { 53.0 });
        [0, s.fifth]
            .map(|pc| s.place(pc, want))
            .into_iter()
            .min_by_key(|&d| (s.height(d) - want).abs())
            .unwrap_or(0)
    }

    /// Where the melody has finished and the rest wait: the sea's places.
    fn silences(&mut self) {
        let tones = self.melody();
        let gap_before = |edge: i32| {
            let last = tones.iter().rev().find(|t| t.1.at < edge - 6)?.1;
            let next = tones
                .iter()
                .find(|t| t.1.at >= edge - 12 && t.1.at > last.at);
            let from = (last.at + last.dur).max(edge - self.bar);
            let to = next.map_or(edge, |t| t.1.at.min(edge));
            (to - from >= 12).then_some((from, to))
        };
        for (i, p) in self.parts.iter().enumerate() {
            if i == 0 {
                if self.r.opening == Opening::Stroke {
                    self.gaps.push((6, self.bar, 800));
                }
                continue;
            }
            if i == 5 {
                continue;
            }
            for n in 1..=p.bars / 4 {
                let edge = p.from + n * 4 * self.bar;
                let last = n == p.bars / 4;
                if !(last || n % 2 == 0 || self.roomy) {
                    continue;
                }
                let deep = p.units[(2 * n - 1) as usize] == Unit::Breath;
                if deep && !(i == 3 && last) && !self.roomy {
                    // The other players answer here.
                    continue;
                }
                if let Some((a, b)) = gap_before(edge) {
                    let strength = if deep {
                        1000
                    } else if last {
                        550
                    } else {
                        450
                    };
                    self.gaps.push((a, b, strength));
                }
            }
        }
        self.cuts.extend(self.gaps.iter().map(|g| (g.0, g.1)));
        self.cuts.sort_unstable();
    }

    fn lead(&mut self) {
        let mut hand = 0;
        for (i, p) in self.parts.iter().enumerate() {
            let s = &self.keys[p.key];
            let mid = p.tones.iter().map(|t| s.height(t.pitch)).sum::<i32>()
                / (p.tones.len() as i32).max(1);
            let mut unit_hand = BTreeMap::new();
            let mut held = 0;
            for (j, t) in p.tones.iter().enumerate() {
                let next = p.tones.get(j + 1);
                // A note begun before the bar line belongs to the next unit.
                let long = if slow(p.lead) { 4 } else { 2 };
                let unit = (t.at - p.from + BEAT).div_euclid(long * self.bar);
                let kind = p.units.get((unit * long / 2) as usize);
                let mut now = *unit_hand.entry(unit).or_insert_with(|| {
                    if i <= 1 && kind.is_none() || matches!(kind, Some(Unit::Motif | Unit::Return))
                    {
                        0
                    } else {
                        hand += 1;
                        hand
                    }
                });
                // A choir hands the tune on where it breathes, never in a slur.
                let joined = j > 0 && t.at - p.tones[j - 1].at - p.tones[j - 1].dur <= 9;
                if joined && slow(p.lead) {
                    now = held;
                }
                held = now;
                let rise = (s.height(t.pitch) - mid) / 1000;
                let mut velocity = LEVEL[i] + rise + 25 * i32::from(t.at % 24 == 0);
                // The end of a phrase falls away.
                if next.is_none_or(|n| n.at - t.at - t.dur >= BEAT) {
                    velocity -= 70;
                }
                let mut dur = t.dur;
                if next.is_some_and(|n| n.pitch == t.pitch && n.at <= t.at + t.dur) {
                    dur -= 1;
                } else if let Some(n) = next
                    && slow(p.lead)
                    && (1..=9).contains(&(n.at - t.at - t.dur))
                {
                    // Too short for a breath: the voice carries over.
                    dur = n.at - t.at - i32::from(n.pitch == t.pitch);
                }
                // The bows let go of a note a little before the next.
                if p.lead == BOWS && dur >= BEAT && next.is_some_and(|n| n.at - t.at - dur < 3) {
                    // Sooner before a half step, where the two would beat.
                    let rubs = next.is_some_and(|n| s.clash(n.pitch, t.pitch));
                    dur -= if rubs && dur >= 18 { 6 } else { 3 };
                }
                let velocity = velocity.clamp(380, 980) as u16;
                let note = Note {
                    role: Role::Lead,
                    voice: p.lead,
                    at: t.at,
                    dur,
                    key: p.key,
                    degree: t.pitch,
                    velocity,
                    hand: now,
                };
                self.notes.push(note);
            }
        }
    }

    fn bass(&mut self) {
        let mut last = cents_of(82.0);
        let hits = if self.firm() { self.hits() } else { vec![] };
        let tones = self.melody();
        for (i, slot) in self.slots.iter().enumerate() {
            let part = &self.parts[slot.part];
            let s = &self.keys[slot.key];
            let sung_low = matches!(part.lead, ROUND | BRIGHT);
            let voice = if sung_low && slot.part == 3 {
                // The bass sings: a bow keeps the ground under its rests.
                BOWS
            } else if part.lead == TINE && self.players.lead == ROUND {
                ROUND
            } else {
                self.players.bass
            };
            // Where the bows' lowest string lies too high for a bass.
            let voice = if voice == BOWS && s.tonic - 2 * OCTAVE > cents_of(98.5) {
                ROUND
            } else {
                voice
            };
            let (floor, mut ceil) = if voice == BOWS {
                // Its lowest string: two octaves under the tonic.
                (s.tonic - 2 * OCTAVE, cents_of(196.0))
            } else {
                (cents_of(48.0), cents_of(150.0))
            };
            if sung_low && voice == ROUND {
                ceil = ceil.min(cents_of(92.0));
            }
            let place = |pc: i32, near: i32| {
                let d = s.place(pc, near);
                [d, d - s.size(), d + s.size()]
                    .into_iter()
                    .filter(|&d| (floor..=ceil).contains(&s.height(d)))
                    .min_by_key(|&d| {
                        (s.height(d) - near).abs() + (s.height(d) - cents_of(85.0)).abs() / 3
                    })
                    .unwrap_or_else(|| {
                        let mut d = d;
                        while s.height(d) > ceil {
                            d -= s.size();
                        }
                        while s.height(d) < cents_of(41.0) {
                            d += s.size();
                        }
                        d
                    })
            };
            let root = place(slot.chord.bass, last);
            last = s.height(root);
            // Another tone of the chord for the second half of a long chord.
            let other = (slot.chord.list())
                .filter(|&pc| pc != slot.chord.bass)
                .map(|pc| place(pc, last))
                .min_by_key(|&d| {
                    let c = s.gap(root, d).abs();
                    (c - 70000).abs().min((c - 50000).abs())
                })
                .unwrap_or(root);
            let len = slot.to - slot.from;
            let next = self.slots.get(i + 1).or(self.slots.first());
            let walk = next.map(|n| {
                let k = &self.keys[n.key];
                let goal = k.place(n.chord.bass, last);
                // One step short of the next bass, from this side.
                let goal = s.near(k.height(goal));
                let near = if goal > root {
                    [goal - 1, goal + 1]
                } else {
                    [goal + 1, goal - 1]
                };
                let rubs = |d: i32| s.rubs(&slot.chord, d);
                near.into_iter().find(|&d| !rubs(d)).unwrap_or(other)
            });
            // A choir has no edge to hold its own against a round bass.
            let give = match part.lead {
                OO if voice == ROUND => 140,
                v if v.starts_with("formant") && voice == ROUND => 80,
                _ => 0,
            };
            let level = LEVEL[slot.part] - give;
            let six = self.ticks(5800);
            let mut put = |at: i32, dur: i32, degree: i32, soft: i32| {
                self.notes.push(Note {
                    role: Role::Bass,
                    voice,
                    at: slot.from + at,
                    dur,
                    key: slot.key,
                    degree,
                    velocity: (level - soft).clamp(250, 900) as u16,
                    hand: slot.part as u32 * 100 + (slot.from / (4 * self.bar)) as u32,
                });
            };
            if sung_low {
                if voice == ROUND && slot.part != 3 {
                    // Only the first beat of a bar, short.
                    for b in 0..len / self.bar {
                        let at = b * self.bar;
                        let dur = if hits.contains(&(slot.from + at)) {
                            18
                        } else {
                            9
                        };
                        put(at, dur, if b == 0 { root } else { other }, 40);
                    }
                } else {
                    // Under the rests of the singing bass.
                    let mut t = slot.from;
                    while t < slot.to {
                        let busy = tones.iter().find(|n| n.1.at <= t && n.1.at + n.1.dur > t);
                        if let Some(b) = busy {
                            t = b.1.at + b.1.dur;
                            continue;
                        }
                        let until = (tones.iter().map(|n| n.1.at).find(|&a| a > t))
                            .map_or(slot.to, |a| a.min(slot.to));
                        if until - t >= 24 {
                            put(t - slot.from, until - t, root, 120);
                        }
                        t = until;
                    }
                }
                continue;
            }
            let walking = matches!(slot.part, 2 | 4) && !self.roomy;
            let bars = len / self.bar;
            for b in 0..bars {
                let t = b * self.bar;
                let tone = if b % 2 == 0 { root } else { other };
                let turn = b == bars - 1;
                match (slot.part, walking) {
                    (0 | 5, _) => {
                        if b % 2 == 0 {
                            let dur = (2 * self.bar - 6).min(six).min(len - t);
                            put(t, dur, tone, 60);
                        }
                    }
                    (_, true) if self.bar >= 48 => {
                        put(t, 24, tone, 0);
                        let second = if tone == root { other } else { root };
                        if turn {
                            put(t + 24, self.bar - 36, second, 60);
                            put(t + self.bar - 12, 12, walk.unwrap_or(second), 80);
                        } else {
                            put(t + 24, self.bar - 24, second, 60);
                        }
                    }
                    (_, true) => {
                        put(t, 24, tone, 0);
                        put(
                            t + 24,
                            self.bar - 24,
                            if turn { walk.unwrap_or(other) } else { other },
                            70,
                        );
                    }
                    (3, _) if self.bar >= 48 => {
                        put(t, 30, tone, 0);
                        put(t + 30, self.bar - 33, other, 90);
                    }
                    _ => put(t, self.bar - 3, tone, 20),
                }
            }
            // The close walks into the first bass of the next turn.
            if i + 1 == self.slots.len()
                && let Some(d) = walk
            {
                put(len - 12, 12, d, 60);
            }
        }
    }

    /// Three upper voices, close to where they were and clear of the melody.
    fn voicing(
        &self,
        voice: &str,
        slot: &Slot,
        from: i32,
        to: i32,
        last: &[i32],
        turn: bool,
    ) -> Vec<i32> {
        let s = &self.keys[slot.key];
        let part = &self.parts[slot.part];
        let near: Vec<i32> = (self.melody().iter())
            .filter(|(_, t)| t.at < to && t.at + t.dur > from)
            .map(|&(k, t)| self.keys[k].height(t.pitch))
            .collect();
        let (floor, mut ceil) = if deep(part.lead) {
            let top = near.iter().max().copied().unwrap_or(cents_of(200.0));
            let floor = (top + 50000).clamp(cents_of(262.0), cents_of(370.0));
            (floor, floor + 150_000)
        } else {
            let low = near.iter().min().copied().unwrap_or(cents_of(420.0));
            let ceil = (low - 28000).clamp(cents_of(262.0), cents_of(520.0));
            // The FM piano goes no lower than an octave under the tonic.
            let floor = if voice == PIANO {
                s.tonic - OCTAVE
            } else {
                cents_of(138.0)
            };
            (floor.max(cents_of(138.0)), ceil)
        };
        ceil = ceil.max(floor + 80000);
        // Under the second voice, and thinner where that leaves little room.
        let second = (self.notes.iter())
            .filter(|n| n.role == Role::Second && n.at < to && n.at + n.dur > from)
            .map(|n| self.height(n))
            .min();
        let mut thin = false;
        if let Some(h) = second
            && h - 25000 < ceil
        {
            thin = h - 25000 < floor + 95000;
            ceil = (h - 25000).max(floor + 80000);
        }
        let mut pcs: Vec<i32> = slot.chord.list().collect();
        if pcs.len() > 3 {
            pcs.retain(|&pc| pc != slot.chord.bass);
        }
        // A tone that would rub against the melody is left to the melody.
        let mut rubbing: Vec<(i32, i32)> = (pcs.iter())
            .map(|&pc| (self.rubs(s.height(pc), from, to), pc))
            .collect();
        rubbing.sort_unstable();
        rubbing.reverse();
        for &(ticks, pc) in &rubbing {
            if pcs.len() > 2 && 8 * ticks >= to - from {
                pcs.retain(|&p| p != pc);
            }
        }
        if thin {
            // Two tones that have a place there.
            let seated = |pc: i32, ceil: i32| {
                let d = s.place(pc, floor);
                (d - s.size()..=d + s.size())
                    .step_by(s.size() as usize)
                    .any(|d| (floor..=ceil).contains(&s.height(d)))
            };
            if pcs.iter().filter(|&&pc| seated(pc, ceil)).count() < 2 {
                ceil = floor + OCTAVE;
            }
            pcs.retain(|&pc| seated(pc, ceil));
            if pcs.len() > 2 {
                pcs.retain(|&pc| pc != slot.chord.bass);
                pcs.truncate(2);
            }
        } else if pcs.len() == 2 && self.rubs(s.height(slot.chord.bass), from, to) == 0 {
            pcs.push(slot.chord.bass);
        }
        let choices: Vec<Vec<i32>> = pcs
            .iter()
            .map(|&pc| {
                let mut d = s.place(pc, floor) - s.size();
                let mut v = vec![];
                while s.height(d) <= ceil {
                    if s.height(d) >= floor {
                        v.push(d);
                    }
                    d += s.size();
                }
                v
            })
            .collect();
        let middle = i32::midpoint(floor, ceil);
        let mut best: (i32, Vec<i32>) = (i32::MAX, vec![]);
        let sizes: Vec<usize> = choices.iter().map(|c| c.len().max(1)).collect();
        for code in 0..sizes.iter().product::<usize>() {
            let mut code = code;
            let mut v: Vec<i32> = Vec::new();
            for (c, size) in choices.iter().zip(&sizes) {
                if let Some(&d) = c.get(code % size) {
                    v.push(d);
                }
                code /= size;
            }
            v.sort_unstable();
            v.dedup();
            let mut cost = 12 * (pcs.len() as i32 - v.len() as i32);
            for w in v.windows(2) {
                let gap = s.gap(w[0], w[1]);
                cost += 9 * i32::from(gap < 18000)
                    + 3 * i32::from(gap < 25000)
                    + 4 * i32::from(gap > 90000)
                    + 7 * i32::from(gap < 45000 && s.height(w[0]) < cents_of(175.0));
            }
            for (i, &d) in v.iter().enumerate() {
                if let Some(&p) = last.get(i) {
                    cost += (s.height(d) - p).abs() / 12000;
                }
                cost += (s.height(d) - middle).abs() / 40000;
            }
            // The other half of a long chord takes another shape of it.
            if turn && v.iter().map(|&d| s.height(d)).eq(last.iter().copied()) {
                cost += 20;
            }
            if cost < best.0 {
                best = (cost, v);
            }
        }
        best.1
    }

    fn chords(&mut self) {
        let mut last: Vec<i32> = vec![];
        let tones = self.melody();
        let sung = |t: i32| {
            tones
                .iter()
                .any(|n| (n.1.at..n.1.at + n.1.dur).contains(&t))
        };
        let struck_at = |t: i32| tones.iter().any(|n| n.1.at == t);
        let strokes = self.hits();
        let rung = |t: i32| strokes.iter().any(|&s| (s..s + BEAT).contains(&t));
        for slot in self.slots {
            let s = &self.keys[slot.key];
            let part = &self.parts[slot.part];
            let (mut voice, mut figure) = self.players.chords[match slot.part {
                0 => 0,
                5 => 3,
                p => p - 1,
            }];
            // Held fifths that beat are left to a voice that dies away.
            // The FM piano's lowest octave may lie above the melody.
            let high = voice == PIANO && s.tonic - OCTAVE > cents_of(200.0);
            if high || s.rough() && !struck(voice) {
                voice = TINE;
            }
            if voice == part.lead && !deep(voice) && slot.part == 3 {
                voice = PAD;
            }
            if struck(voice) {
                // The number of shapes thickens or thins the figure.
                figure = match (figure, self.r.density) {
                    (Pulse, 2) => Broken,
                    (Broken, 0) => Pulse,
                    (f, _) => f,
                };
                if slot.part == 5 {
                    figure = Breath;
                }
                if slot.part == 0 && self.r.opening == Opening::Figure {
                    figure = Broken;
                }
            } else if slot.part == 5 {
                figure = Breath;
            }
            // The softest lead gets a softer pad under it.
            let give = i32::from(part.lead == OO && voice == PAD) * 110;
            let level = LEVEL[slot.part] - 60 - give;
            // Turn the chord over at the bar: nothing is struck on and on.
            let fall = self.ticks(tail(voice));
            let step = if !struck(voice)
                && figure == Breath
                && slot.part != 3
                && (slot.to - slot.from) <= self.ticks(6000)
            {
                slot.to - slot.from
            } else {
                self.bar
            };
            let mut t = slot.from;
            while t < slot.to {
                let end = (t + step).min(slot.to);
                let v = self.voicing(voice, slot, t, end, &last, t > slot.from);
                last = v.iter().map(|&d| s.height(d)).collect();
                let hand = if voice.starts_with("formant") {
                    slot.part as u32 * 100 + ((t - part.from) / (4 * self.bar)) as u32
                } else {
                    (t / (2 * self.bar)) as u32
                };
                let mut new: Vec<Note> = Vec::new();
                let mut put = |at: i32, dur: i32, degree: i32, soft: i32| {
                    new.push(Note {
                        role: Role::Chord,
                        voice,
                        at,
                        dur,
                        key: slot.key,
                        degree,
                        velocity: (level - soft).clamp(220, 900) as u16,
                        hand,
                    });
                };
                let len = end - t;
                match figure {
                    Breath => {
                        for (j, &d) in v.iter().enumerate() {
                            let roll = if struck(voice) { j as i32 } else { 0 };
                            put(t + roll, len - roll - 1, d, 20 * j as i32);
                        }
                    }
                    Pulse => {
                        let half = if self.bar >= 48 { 24 } else { self.bar };
                        for b in 0..(len / half).max(1) {
                            let at = t + b * half;
                            if struck(voice) {
                                if let Some(&d) = v.get((b as usize % 2).min(v.len().max(1) - 1)) {
                                    put(at, half - 2, d, 0);
                                }
                                let skip = 1 + b as usize % 2;
                                for &d in v.iter().skip(skip) {
                                    put(at + 12, half - 14, d, 90);
                                }
                            } else {
                                for (j, &d) in v.iter().enumerate() {
                                    // The inner voices breathe; the top keeps the bar.
                                    if j + 1 == v.len() {
                                        if b == 0 {
                                            put(at, len - fall.min(12), d, 30);
                                        }
                                    } else {
                                        put(at, half - 3, d, 40 + 60 * (b % 2));
                                    }
                                }
                            }
                        }
                    }
                    Broken => {
                        let mut ladder = v.clone();
                        if let Some(&d) = v.first() {
                            ladder.push(d + s.size());
                        }
                        let k = ladder.len();
                        let step = match (self.r.density, self.lilt) {
                            (0, _) => 12,
                            (_, true) => 8,
                            _ => 6,
                        };
                        let orders: [&[usize]; 4] = [
                            &[0, 1, 2, 3, 2, 1, 2, 1],
                            &[0, 2, 1, 3, 1, 2, 1, 3],
                            &[0, 1, 3, 2, 0, 2, 3, 1],
                            &[0, 3, 2, 1, 3, 2, 1, 2],
                        ];
                        let order = orders[self.dice.roll(500 + slot.part as u64, 4) as usize];
                        for b in 0..if k > 0 { len / step } else { 0 } {
                            // Now and then a place in the figure stays empty.
                            if b % 8 == 7 && (t / self.bar) % 2 == 1 {
                                continue;
                            }
                            let at = t + b * step;
                            // Under the melody only the beats it leaves free,
                            // held longer; a heavy stroke rings for a beat.
                            let under = sung(at);
                            let taken = b > 0 && struck_at(at);
                            if under && (at % BEAT != 0 || taken) || rung(at) {
                                continue;
                            }
                            // Another tone of it where the melody would rub.
                            let first = order[b as usize % 8];
                            let long = if under { 2 * BEAT } else { step * 2 };
                            let free = (0..k).map(|j| ladder[(first + j) % k]);
                            let d = (free.into_iter())
                                .find(|&d| self.rubs(s.height(d), at, at + long + 4) == 0)
                                .unwrap_or(ladder[first % k]);
                            let soft = if at % 24 == 0 { 40 } else { 110 };
                            if under {
                                put(at, long - 1, d, soft + 90);
                                // Fewer strokes, so two tones to each.
                                let free = |e: i32| {
                                    e != d && self.rubs(s.height(e), at, at + long + 4) == 0
                                };
                                let mate = (1..k).map(|j| ladder[(first + j) % k]);
                                if let Some(e) = mate.into_iter().find(|&e| free(e)) {
                                    put(at, long - 1, e, soft + 120);
                                }
                            } else {
                                put(at, long - 1, d, soft);
                            }
                        }
                    }
                    Off => {
                        let spots: &[i32] = if self.r.density == 0 {
                            &[18, 42]
                        } else if (t / self.bar) % 2 == 0 {
                            &[6, 18, 42]
                        } else {
                            &[18, 30, 42]
                        };
                        if let Some(&d) = v.first() {
                            put(t, 10, d, 60);
                        }
                        for (j, &at) in spots.iter().filter(|&&a| a < len).enumerate() {
                            for &d in v.iter().skip(1) {
                                // Not the same dyad each time: thin it in the middle.
                                if j == 1 && d == v[v.len() - 1] && v.len() > 2 {
                                    continue;
                                }
                                let at = if self.lilt { tune::lilting(at) } else { at };
                                if !struck_at(t + at) {
                                    put(t + at, 6, d, 90);
                                }
                            }
                        }
                    }
                }
                self.notes.extend(new);
                t = end;
            }
        }
    }

    /// A second line: it moves while the melody holds and holds while the
    /// melody moves.
    fn second(&mut self) {
        if self.roomy {
            return;
        }
        let tones = self.melody();
        let sung = |t: i32| {
            tones
                .iter()
                .rev()
                .find(|n| n.1.at <= t)
                .map(|&(k, n)| self.keys[k].height(n.pitch))
        };
        let mut spans = Vec::new();
        let a2 = &self.parts[2];
        spans.push((
            2,
            a2.from + a2.bars / 2 * self.bar,
            a2.from + a2.bars * self.bar,
        ));
        let last = &self.parts[4];
        let skip = if last.bars > 8 { 4 * self.bar } else { 0 };
        spans.push((4, last.from + skip, last.from + last.bars * self.bar));
        let voice = self.players.second;
        let mut new = Vec::new();
        for (part, from, to) in spans {
            let high = deep(self.parts[part].lead);
            let mut line: Vec<(i32, i32, i32, usize)> = Vec::new();
            let mut bar = from;
            while bar < to {
                // The span's rhythm: where does the melody stand still?
                let half = (self.bar / 2 + 6) / 12 * 12;
                let still =
                    |a: i32, b: i32| !tones.iter().any(|n| n.1.at > a + 3 && n.1.at < b - 3);
                let mut cells = Vec::new();
                if still(bar + half, bar + self.bar) {
                    cells.push((bar, half));
                    cells.push((bar + half, 12));
                    if self.bar - half > 12 {
                        cells.push((bar + half + 12, self.bar - half - 12));
                    }
                } else if still(bar, bar + half) {
                    cells.push((bar + 12, half - 12));
                    cells.push((bar + half, self.bar - half));
                } else {
                    cells.push((bar, self.bar));
                }
                for (at, dur) in cells {
                    let Some(slot) = self.slots.iter().find(|s| s.from <= at && at < s.to) else {
                        continue;
                    };
                    let s = &self.keys[slot.key];
                    let over = sung(at).unwrap_or(cents_of(400.0));
                    let before = line.last().map(|n| n.2);
                    let was = line.last().and_then(|n| sung(n.0));
                    let (floor, ceil) = if high {
                        (over + 70000, (over + 230_000).min(cents_of(760.0)))
                    } else {
                        // A third to a tenth under the melody.
                        ((over - 160_000).max(cents_of(165.0)), over - 25000)
                    };
                    let (floor, ceil) = match voice {
                        MEN => (floor.max(cents_of(92.0)), ceil.min(cents_of(330.0))),
                        AH | OO => (floor.max(cents_of(205.0)), ceil),
                        _ => (floor, ceil),
                    };
                    let low = s.near(floor);
                    let mut best: Option<(i32, i32)> = None;
                    for d in low - 1..=low + 2 * s.size() {
                        let h = s.height(d);
                        if h < floor || h > ceil {
                            continue;
                        }
                        let inside = slot.chord.has(s.pc(d));
                        let passing =
                            dur <= 12 && before.is_some_and(|p| (p - h).abs() <= 25000 && p != h);
                        if !inside && !passing {
                            continue;
                        }
                        if !inside && s.rubs(&slot.chord, d) {
                            continue;
                        }
                        let rub = tones.iter().any(|n| {
                            n.1.at < at + dur
                                && n.1.at + n.1.dur > at
                                && super::scale::clashes(self.keys[n.0].height(n.1.pitch) - h)
                        });
                        let apart = (over - h).abs().rem_euclid(OCTAVE);
                        let mut cost = 14 * i32::from(rub) + 4 * i32::from(!inside);
                        cost += match apart {
                            25000..44000 | 76000..95000 => 0,
                            44000..76000 => 3,
                            _ => 6,
                        };
                        if let Some(p) = before {
                            let leap = (h - p).abs();
                            cost += if leap < 3000 { 13 } else { leap / 11000 };
                            if let Some(w) = was {
                                let own = (h - p).signum();
                                let sung = (over - w).signum();
                                cost += 3 * i32::from(own == sung && own != 0);
                                let old = (w - p).abs().rem_euclid(OCTAVE);
                                let perfect = |c: i32| {
                                    !(3000..=117_000).contains(&c) || (68000..72500).contains(&c)
                                };
                                if perfect(old) && perfect(apart) && own != 0 {
                                    cost += 12;
                                }
                            }
                        } else {
                            cost += (h - i32::midpoint(floor, ceil)).abs() / 20000;
                        }
                        if best.is_none_or(|b| cost < b.0) {
                            best = Some((cost, d));
                        }
                    }
                    if let Some((cost, d)) = best
                        && cost < 16
                    {
                        line.push((at, dur, s.height(d), slot.key));
                        new.push(Note {
                            role: Role::Second,
                            voice,
                            at,
                            dur: dur - 1,
                            key: slot.key,
                            degree: d,
                            velocity: (LEVEL[part] - 60).clamp(300, 900) as u16,
                            hand: if slow(voice) {
                                part as u32
                            } else {
                                (bar / (2 * self.bar)) as u32
                            },
                        });
                    }
                }
                bar += self.bar;
            }
        }
        self.notes.extend(new);
    }

    /// Small answers where the melody rests or holds.
    fn sparks(&mut self) {
        let tones = self.melody();
        let voice = self.players.spark;
        let run = voice.starts_with("seq") || voice == BOWS || voice == KEYS;
        let (floor, ceil) = match voice {
            "bell.glass" => (620.0, 1500.0),
            "fm.bell" => (560.0, 1300.0),
            "fm.metallophone.tuned" => (440.0, 1100.0),
            "sho" => (390.0, 900.0),
            _ => (330.0, 900.0),
        };
        let (floor, ceil) = (cents_of(floor), cents_of(ceil));
        let turns = self.r.turns();
        let mut windows = Vec::new();
        for (i, &(_, t)) in tones.iter().enumerate() {
            let end = t.at + t.dur;
            let next = tones.get(i + 1).map_or(self.end, |n| n.1.at);
            if next - end >= 12 {
                windows.push((end, next, true));
            }
            if t.dur >= 30 {
                windows.push((t.at + 12, end, false));
            }
        }
        let first = tones.first().map_or(self.end, |t| t.1.at);
        if self.r.opening == Opening::Figure && first > 24 {
            windows.push((12, first.min(2 * self.bar), true));
        }
        windows.sort_unstable();
        let mut count = 0;
        for (from, to, rest) in windows {
            let Some(slot) = self.slots.iter().find(|s| s.from <= from && from < s.to) else {
                continue;
            };
            let part = slot.part;
            let wanted = match part {
                0 | 5 => rest,
                1 => rest,
                3 => rest || run,
                _ => true,
            };
            // Some places stay silent, more of them in a sparse picture.
            let odds = if self.roomy {
                2
            } else {
                4 + u64::from(self.r.density)
            };
            let open = to - from >= if rest { self.bar * 3 / 4 } else { self.bar };
            if !(open || wanted && self.dice.roll(600 + from as u64, 7) < odds) {
                continue;
            }
            // Leave the sea its place.
            if self.gaps.iter().any(|g| g.0 < to && g.1 > from) {
                continue;
            }
            let s = &self.keys[slot.key];
            let ladder: Vec<i32> = (s.near(floor)..=s.near(ceil))
                .filter(|&d| slot.chord.has(s.pc(d)))
                // The glass bell begins at the tonic.
                .filter(|&d| voice != "bell.glass" || s.height(d) >= self.keys[0].tonic)
                .collect();
            if ladder.len() < 2 {
                continue;
            }
            count += 1;
            let step = if self.lilt { 8 } else { 6 };
            let grid = if self.lilt { 4 } else { 6 };
            let start = (from + grid - 1) / grid * grid;
            let last = to.min(slot.to);
            if voice == "sho" {
                let k = ladder.len() / 2;
                for &d in &ladder[k - 1..=k] {
                    let hold = (slot.to - start).min(self.ticks(5000));
                    if hold >= 24 {
                        self.notes.push(Note {
                            role: Role::Spark,
                            voice,
                            at: start,
                            dur: hold,
                            key: slot.key,
                            degree: d,
                            velocity: 420,
                            hand: count,
                        });
                    }
                }
                continue;
            }
            // A bow answers in beats, and nobody runs on while the melody holds.
            let bowed = voice == BOWS;
            let ease = if voice == KEYS { 90 } else { 0 };
            let step = if bowed { BEAT } else { step };
            let many = match (open, rest) {
                (true, true) => 5,
                (true, false) => 3,
                _ if run => 3,
                _ => 2,
            };
            let fit = ((last - start) / step).min(many);
            let up = turns.get(count as usize % turns.len().max(1)) != Some(&-1);
            let offset = self.dice.roll(700 + from as u64, 2) as usize;
            let top = ladder.len() - 1;
            let mut last = usize::MAX;
            for j in 0..fit {
                // The outline of the first notes of the melody, small and high.
                let j2 = [0, 2, 1, 2, 3, 2, 1][j as usize % 7] + offset;
                let mut k = if up {
                    j2.min(top)
                } else {
                    top.saturating_sub(j2)
                };
                if k == last {
                    k = if k > 0 { k - 1 } else { 1 };
                }
                last = k;
                self.notes.push(Note {
                    role: Role::Spark,
                    voice,
                    at: start + j * step,
                    dur: if bowed { step - 1 } else { step * 2 },
                    key: slot.key,
                    degree: ladder[k],
                    velocity: (if rest { 560 } else { 440 } - ease - 40 * j + LEVEL[part] / 10)
                        as u16,
                    hand: count,
                });
            }
        }
    }

    /// Soft drums between the heavy strokes.
    fn light(&mut self) {
        let great = self.players.great;
        let mut new = Vec::new();
        for (i, p) in self.parts.iter().enumerate().skip(1) {
            for b in 0..p.bars {
                let t = p.from + b * self.bar;
                let mut put = |voice: &'static str, at: i32, velocity: u16| {
                    if at >= self.bar || self.gaps.iter().any(|g| g.0 <= t + at && t + at < g.1) {
                        return;
                    }
                    let at = if self.lilt { tune::lilting(at) } else { at };
                    let degree = if voice == WOOD { 0 } else { self.drum(voice) };
                    new.push(Note {
                        role: Role::Light,
                        voice,
                        at: t + at,
                        dur: 6,
                        key: 0,
                        degree,
                        velocity,
                        hand: 0,
                    });
                };
                if self.roomy || matches!(i, 1 | 5) || i == 3 && b < 4 {
                    continue;
                }
                let full = i == 4;
                if b % 2 == 1 {
                    put(great, 24, if full { 400 } else { 330 });
                } else if full && b % 4 == 2 {
                    put(great, 30, 340);
                }
                if self.players.wood || full && !self.players.sparse {
                    if b % 2 == 0 {
                        put(WOOD, 36, 380);
                    } else if full {
                        put(WOOD, 18, 340);
                        put(WOOD, 42, 300);
                    }
                }
            }
        }
        self.notes.extend(new);
    }

    /// The last look over the page: silences kept, no rubbing against a held
    /// melody note, nothing struck on and on.
    fn tidy(&mut self) {
        let tones = self.melody();
        let end = self.end;
        let hits = if self.firm() { self.hits() } else { vec![] };
        let mut kept: Vec<Note> = Vec::new();
        for mut n in std::mem::take(&mut self.notes) {
            if !matches!(
                n.role,
                Role::Chord | Role::Bass | Role::Second | Role::Spark
            ) {
                kept.push(n);
                continue;
            }
            if matches!(n.role, Role::Chord | Role::Bass) {
                for &(a, mut b) in &self.cuts {
                    if n.role == Role::Bass
                        && let Some(&hit) = hits.iter().find(|&&h| a < h && h < b)
                    {
                        b = hit;
                    }
                    if n.at < a && n.at + n.dur > a {
                        n.dur = a - n.at;
                    } else if n.at >= a && n.at < b {
                        // Come back in softly after the stroke.
                        let left = n.at + n.dur - b;
                        n.velocity = n.velocity * 4 / 5;
                        n.dur = left.max(0);
                        n.at = b;
                    }
                }
            }
            let h = self.height(&n);
            let whole = n.dur;
            for &(k, t) in &tones {
                if t.at >= n.at + n.dur || t.at + t.dur <= n.at {
                    continue;
                }
                if !super::scale::clashes(self.keys[k].height(t.pitch) - h) {
                    continue;
                }
                let held = t.dur > BEAT;
                let leaning = t.at % 24 == 0 && t.dur >= 6;
                let long = n.dur > BEAT;
                // A passing tone: the chord's tone waits for it, or has gone.
                let passes = n.role == Role::Chord && long && t.dur >= 5 && {
                    let (before, after) = (t.at - n.at, n.at + n.dur - t.at - t.dur);
                    before.max(after) * 5 >= whole * 3
                };
                if passes && !held && !leaning {
                    let after = n.at + n.dur - t.at - t.dur;
                    if after > t.at - n.at {
                        n.at = t.at + t.dur;
                        n.dur = after;
                    } else {
                        n.dur = t.at - n.at;
                    }
                } else if held || leaning && long {
                    if n.at >= t.at - 3 {
                        let left = n.at + n.dur - t.at - t.dur;
                        n.at = t.at + t.dur;
                        n.dur = left.max(0);
                    } else {
                        n.dur = t.at - n.at;
                    }
                }
            }
            if n.dur >= if struck(n.voice) { 3 } else { 9 } {
                kept.push(n);
            }
        }
        // Where a tail would rub against the next chord, let go in time.
        let starts: Vec<(Role, &str, u32, i32)> = kept
            .iter()
            .map(|n| (n.role, n.voice, n.hand, n.at))
            .collect();
        for n in &mut kept {
            if !matches!(
                n.role,
                Role::Chord | Role::Bass | Role::Second | Role::Spark
            ) {
                continue;
            }
            let Some(i) = self
                .slots
                .iter()
                .position(|s| s.from <= n.at && n.at < s.to)
            else {
                continue;
            };
            let to = self.slots[i].to;
            let next = self.slots.get(i + 1).unwrap_or(&self.slots[0]);
            let stop = n.at + n.dur;
            let linked = joins(n.voice)
                && starts.iter().any(|s| {
                    (s.0, s.1, s.2) == (n.role, n.voice, n.hand)
                        && (stop - 3..=stop + 1).contains(&s.3)
                        && s.3 > n.at
                });
            let fall = self.ticks(tail(n.voice));
            if linked || stop + fall <= to {
                continue;
            }
            let k = &self.keys[next.key];
            let h = self.keys[n.key].height(n.degree);
            if next
                .chord
                .list()
                .any(|pc| super::scale::clashes(k.height(pc) - h))
            {
                let least = if n.role == Role::Second { 3 } else { 2 };
                n.dur = (to - fall - n.at)
                    .max(n.dur.min((to - n.at) / least))
                    .min(n.dur)
                    .max(3);
            }
        }
        let mut under: Vec<Note> = Vec::new();
        for n in &mut kept {
            n.at = n.at.rem_euclid(end);
            // The lowest string of the bows.
            while n.voice == BOWS
                && self.keys[n.key].height(n.degree) < self.keys[0].tonic - 2 * OCTAVE
            {
                n.degree += self.keys[n.key].size();
            }
            // A chord that is about to change lets go in time.
            n.dur = n.dur.min(self.ticks(5900));
            // A soft synth bass an octave under the bows gives them ground.
            let low = Note {
                voice: ROUND,
                degree: n.degree - self.keys[n.key].size(),
                velocity: n.velocity * 3 / 5,
                ..n.clone()
            };
            if n.role == Role::Bass
                && n.voice == BOWS
                && self.players.lead != ROUND
                && n.dur >= 20
                && self.height(&low) >= cents_of(46.0)
            {
                under.push(low);
            }
        }
        kept.extend(under);
        kept.sort_by_key(|n| (n.role, n.voice, n.at, n.key, n.degree));
        kept.dedup_by(|b, a| {
            a.role == b.role
                && a.voice == b.voice
                && a.at == b.at
                && a.key == b.key
                && a.degree == b.degree
        });
        // Two strikes of one pitch by one player do not overlap, and a
        // fourth in a row is left out.
        let mut runs: BTreeMap<(Role, &str, i32), (usize, i32, usize)> = BTreeMap::new();
        let mut onsets: BTreeMap<(Role, &str), (i32, usize)> = BTreeMap::new();
        let mut out: Vec<Note> = Vec::new();
        for n in kept {
            if matches!(n.role, Role::Great | Role::Light | Role::Lead) {
                out.push(n);
                continue;
            }
            // Onsets are counted when something of them stays.
            let now = onsets.entry((n.role, n.voice)).or_insert((-1, 0));
            let turn = now.1 + usize::from(now.0 != n.at);
            let h = self.keys[n.key].height(n.degree);
            let run = runs
                .entry((n.role, n.voice, h))
                .or_insert((turn, 0, usize::MAX));
            let count = if run.0 + 1 >= turn { run.1 + 1 } else { 1 };
            if count > 3 {
                continue;
            }
            run.1 = count;
            run.0 = turn;
            *now = (n.at, turn);
            if let Some(p) = out.get_mut(run.2)
                && p.at + p.dur >= n.at
                && p.at < n.at
            {
                p.dur = (n.at - p.at - 1).max(1);
            }
            run.2 = out.len();
            out.push(n);
        }
        out.sort_by_key(|n| (n.at, n.role, n.voice, n.degree));
        self.notes = out;
    }
}

/// Seat the players: one layer for each voice and the shape it moves.
pub fn layers(
    notes: &[Note],
    r: &Reading,
    keys: &[Scale; 2],
    length: u64,
    at: &dyn Fn(i32) -> u64,
) -> Vec<Layer> {
    let cast: Vec<u32> = r.path.iter().map(|s| s.source).take(30).collect();
    // The melody's gestures in order; the first shape carries the motif.
    let mut sung: Vec<u32> = vec![0];
    for n in notes.iter().filter(|n| n.role == Role::Lead) {
        if !sung.contains(&n.hand) {
            sung.push(n.hand);
        }
    }
    let leads = cast.len().min(8).min(sung.len());
    // Shapes the melody does not use answer in the other parts.
    let mut hands: BTreeMap<(Role, &'static str), Vec<u32>> = BTreeMap::new();
    for n in notes {
        if matches!(
            n.role,
            Role::Chord | Role::Bass | Role::Second | Role::Spark
        ) {
            let v = hands.entry((n.role, n.voice)).or_default();
            if !v.contains(&n.hand) {
                v.push(n.hand);
            }
        }
    }
    let mut seats: BTreeMap<(Role, &'static str), Vec<u32>> = BTreeMap::new();
    let mut pool = cast[leads..].iter().copied().peekable();
    while pool.peek().is_some() {
        let mut moved = false;
        for (&key, v) in &hands {
            let cap = match key.0 {
                Role::Chord => 10,
                Role::Spark => 7,
                _ => 4,
            };
            let seat = seats.entry(key).or_default();
            if seat.len() < cap.min(v.len())
                && let Some(source) = pool.next()
            {
                seat.push(source);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let mut out: Vec<Layer> = Vec::new();
    for n in notes {
        let source = match n.role {
            Role::Lead => {
                let turn = sung.iter().position(|&h| h == n.hand).unwrap_or(0);
                Some(cast[turn % leads])
            }
            Role::Great => Some(r.great),
            Role::Light => None,
            _ => {
                let seat = seats.get(&(n.role, n.voice));
                let order = hands[&(n.role, n.voice)].iter().position(|&h| h == n.hand);
                seat.filter(|s| !s.is_empty())
                    .zip(order)
                    .map(|(s, i)| s[i % s.len()])
            }
        };
        let (mut gain, send) = n.role.desk();
        if n.role == Role::Lead && n.voice == BOWS {
            // Bows begin softly: they need the front of the stage.
            gain += 150;
        }
        let place = |l: &Layer| {
            l.voice_id == n.voice && l.origin.instruction_index == source && l.gain_cdb == gain
        };
        let index = out.iter().position(place).unwrap_or_else(|| {
            let x = source
                .and_then(|id| r.path.iter().find(|s| s.source == id))
                .map_or(512, |s| s.x);
            let side = (x - 512) as i16;
            let pan = match n.role {
                Role::Lead => side / 6,
                Role::Chord => side * 2 / 3 - 60,
                Role::Second => 230,
                Role::Spark => 320 * if side < 0 { -1 } else { 1 },
                Role::Light if n.voice == WOOD => 300,
                _ => 0,
            };
            let role = match n.role {
                Role::Great | Role::Light => LayerRole::Pulse,
                Role::Lead if n.voice.starts_with("formant") => LayerRole::Vocal,
                Role::Lead => LayerRole::Melody,
                _ => LayerRole::Texture,
            };
            out.push(Layer {
                id: out.len() as u16,
                origin: LayerOrigin {
                    instruction_index: source,
                    chunk: None,
                    rule: SONG_RULE.into(),
                },
                role,
                voice_id: n.voice.into(),
                cycles_per_loop: 1,
                window: [0, length],
                window_fade_samples: 0,
                gain_cdb: gain,
                pan_milli: pan,
                events: vec![],
                motion: None,
                procedural: None,
                reverse_attack: false,
                notches: vec![],
                send_milli: send,
                duck_milli: 0,
            });
            out.len() - 1
        });
        let start = at(n.at);
        out[index].events.push(Event {
            at: start,
            dur: (at(n.at + n.dur) - start).max(1),
            degree: n.degree as i16,
            detune_cents_x100: keys[n.key].shift,
            velocity_milli: n.velocity.min(1000),
        });
    }
    for layer in &mut out {
        layer.events.sort_by_key(|e| (e.at, e.degree));
    }
    out
}
