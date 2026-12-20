//! Read a painting as a melody, harmonise the whole line, then distribute
//! it to the players. No platform random state or floating point geometry.
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pigment {
    pub mark: Mark,
    pub rgb: [u8; 3],
    pub primitive: String,
    pub filled: bool,
}

const FELT: Part = Part("modal.soft_keys", -715, -90, Melody);
const GLASS: Part = Part("bell.glass", -1150, 245, Texture);
const BREATH: Part = Part("formant.solo.e", -560, -60, Vocal);
const DARK: Part = Part("formant.choir.male", -1010, -160, Texture);
const BRONZE: Part = Part("fm.metallophone.tuned", -1470, 240, Texture);
const HUM: Part = Part("formant.choir.u", -825, 145, Vocal);
const PLUCK: Part = Part("pluck.soft", -800, -170, Melody);
const PULSE: Part = Part("seq.square", -1690, 60, Pulse);

struct Reading {
    cast: Vec<Mark>,
    // Each cell describes a visit from left to right: height, breadth, gap.
    line: Vec<(i16, u16, u16)>,
    tuning: Tuning,
    unit: u64,
    beats: u8,
    width: u64,
    bars: u64,
    entry: u64,
    reprise: u64,
    peak: u64,
    pair: bool,
    single: bool,
    busy: bool,
    cool: bool,
    ink: bool,
    curved: bool,
}

impl Reading {
    fn read(paint: &[Pigment]) -> Option<Self> {
        if paint.is_empty() || paint.len() > 1024 {
            return None;
        }
        let mut points = Vec::new();
        let mut colour = [0_u32; 3];
        for c in paint {
            let m = c.mark;
            if m.x > 1024 || m.y > 1024 || m.width > 1024 || m.height > 1024 {
                return None;
            }
            if m.width == 0 || m.height == 0 {
                continue;
            }
            for (sum, value) in colour.iter_mut().zip(c.rgb) {
                *sum += u32::from(value);
            }
            points.push(m);
        }
        let cast = cast(&points);
        let a = *cast.first()?;
        let b = *cast.get(1).unwrap_or(&a);
        let lead = paint.iter().find(|c| {
            c.mark.source == a.source && c.mark.width == a.width && c.mark.height == a.height
        })?;
        let curved = matches!(
            lead.primitive.as_str(),
            "circle" | "ellipse" | "arc" | "point"
        );
        let ink = !lead.filled;
        let count = points.len();
        let [r, g, b_colour] = colour.map(|n| n / count as u32);
        let cool = b_colour > r + 12;
        let dark = (r + 2 * g + b_colour) / 4 < 86;
        let warm = r > b_colour + 24;
        // Keep the modes' actual asset names and intervals in the v1 score.
        let (mode, cents) = if cool && dark {
            ("we_aeolian", [0, 2, 3, 5, 7, 8, 10])
        } else if cool || (dark && !warm) {
            ("we_dorian", [0, 2, 3, 5, 7, 9, 10])
        } else if warm && count > 3 {
            ("we_mixolydian", [0, 2, 4, 5, 7, 9, 10])
        } else {
            ("we_ionian", [0, 2, 4, 5, 7, 9, 11])
        };
        let tuning = Tuning {
            scale_id: mode.into(),
            tradition: "western".into(),
            tonic_millihz: [220000, 246942, 261626, 293665, 329628][((1024 - a.y) / 206) as usize],
            degrees_cents_x100: cents.map(|v| v * 10000).to_vec(),
            pair_beat_millihz: 0,
        };
        points.sort_by_key(|m| (m.x / 24, m.y / 24, m.source, m.x, m.y));
        let spread = points.iter().map(|m| m.x).max()? - points.iter().map(|m| m.x).min()?;
        let pair = cast.len() > 1 && a.x.abs_diff(b.x) > 320 && a.y.abs_diff(b.y) < 64;
        let busy = count >= 10 || cast.len() >= 4;
        // An eighth is the clock unit. Each bar contains either three
        // quarter beats, four quarters, or two groups of three eighths.
        let (width, beats, unit) = if busy && (curved || spread > 480) {
            (6, 6, if dark { 18000 } else { 16000 })
        } else if pair || (count < 4 && curved) || a.height > 2 * a.width {
            (6, 3, if cool || count == 1 { 22500 } else { 20000 })
        } else {
            (
                8,
                4,
                if busy {
                    16000
                } else if ink {
                    18000
                } else {
                    20000
                },
            )
        };
        let bar = unit * width;
        let bars = ((180 * 48000 + bar * 2) / (bar * 4)) * 4;
        let entry = (10 * 48000_u64).div_ceil(bar) + u64::from(a.x / 440);
        let reprise = bars * (53 + u64::from(spread / 128)) / 100;
        let peak = bars * (70 + u64::from((1024 - a.y) / 95)) / 100;
        // Sample at most 32 positions, including both ends of a long row.
        let n = count.min(32);
        let mut line = Vec::new();
        let mut prev = 0;
        for i in 0..n {
            let m = points[i * (count - 1) / (n - 1).max(1)];
            line.push((3 - (m.y / 147) as i16, m.width, m.x.abs_diff(prev)));
            prev = m.x;
        }
        // A single mark has an outline as well as a centre.
        if n == 1 {
            let h = line[0].0;
            let rise = 1 + (a.height / 300) as i16;
            line.extend([
                (h + rise, a.height, a.width / 2),
                (h - rise, a.width, a.width / 2),
                (h, a.height, 1024 - a.x),
            ]);
        }
        Some(Self {
            cast,
            line,
            tuning,
            unit,
            beats,
            width,
            bars,
            entry,
            reprise,
            peak,
            pair,
            single: count == 1,
            busy,
            cool,
            ink,
            curved,
        })
    }
    fn source(&self, n: usize) -> Option<u32> {
        Some(self.cast[n % self.cast.len()].source)
    }
    fn visit(&self, n: u64) -> (i16, u16, u16) {
        self.line[n as usize % self.line.len()]
    }
    // Settle before the closing fade in both short film lengths.
    fn landing(&self, bar: u64) -> bool {
        [27, 57]
            .into_iter()
            .any(|sec| sec * 48000 / (self.unit * self.width) == bar)
    }
    fn call(&self) -> [i16; 4] {
        let a = self.cast[0];
        let b = *self.cast.get(1).unwrap_or(&a);
        let gap = a.x.abs_diff(b.x) + a.y.abs_diff(b.y);
        let leap = if b.y > a.y + 110 {
            -3
        } else if gap > 360 || a.height > 480 {
            4
        } else if self.curved {
            2
        } else {
            3
        };
        let turn = if leap < 0 {
            -2
        } else if self.visit(2).0 > self.visit(1).0 {
            leap + 1
        } else {
            leap - 1
        };
        [0, leap, turn, if self.pair { 0 } else { 1 }]
    }
    fn tune(&self) -> Vec<i16> {
        let mut melody = vec![0; self.bars as usize];
        let theme = self.call();
        let mut last = 0;
        for bar in self.entry..self.bars - 2 {
            let k = bar - self.entry;
            let h = self.visit(k).0;
            let phrase = if bar >= self.reprise {
                bar - self.reprise
            } else {
                k
            };
            let pitch = match bar {
                x if x == self.reprise || x == self.entry => 0,
                x if x == self.reprise + 1 || x == self.entry + 1 => theme[2],
                x if x == self.entry + 2 || x + 1 == self.reprise || x == self.bars - 4 => 1,
                x if self.landing(x) => 0,
                x if x == self.reprise + 2 || x == self.bars - 3 => 0,
                x if x == self.peak => {
                    if self.pair {
                        0
                    } else {
                        7
                    }
                }
                x if x == self.peak + 1 => {
                    if self.pair {
                        2
                    } else {
                        5
                    }
                }
                x if x == self.peak - 1 => 4,
                _ => {
                    // Revisit each phrase from the next shape. A wide gap
                    // reverses the direction of the answer. A broad stroke
                    // lets it start in a different register.
                    let group = phrase / 4;
                    let (y, breadth, gap) = self.visit(group);
                    let position = (phrase % 4) as usize;
                    let head = theme[position];
                    let fragment = match (group + u64::from(gap / 128)) % 5 {
                        0 => head,
                        1 => theme[3 - position],
                        2 => theme[1] - head,
                        3 => theme[(position + 2) % 4] - 1,
                        _ => head + 1,
                    };
                    let lift = if bar > self.reprise && bar < self.peak {
                        2
                    } else if bar > self.peak {
                        -1
                    } else if breadth > 360 {
                        1
                    } else {
                        0
                    };
                    let target = (fragment + (h + y) / 3 + lift).clamp(-3, 5);
                    // Leave a space above the singer for the single highest note.
                    [-3_i16, -2, 0, 1, 2, 4, 5]
                        .into_iter()
                        .min_by_key(|&d| {
                            let repeats = melody[(bar - 4) as usize] == d && phrase >= 4;
                            4 * (d - target).abs()
                                + 2 * (d - last).abs()
                                + 7 * i16::from(d == last)
                                + 5 * i16::from(repeats)
                        })
                        .unwrap_or(0)
                }
            };
            melody[bar as usize] = pitch;
            last = pitch;
        }
        melody
    }
}

// Dynamic programming over the entire line, not a choice of chord loops.
// Minimise vertical clashes, reward a shared tone or fifth motion and
// approach the two returns from different bass notes.
fn harmony(r: &Reading, tune: &[i16]) -> Vec<i16> {
    let mut cost = [0_i32; 7];
    let mut parent = vec![[0_usize; 7]; tune.len()];
    let minor = r.tuning.degrees_cents_x100[2] == 30000;
    let diminished = match r.tuning.scale_id.as_str() {
        "we_dorian" => 5,
        "we_aeolian" => 1,
        "we_mixolydian" => 2,
        _ => 6,
    };
    for (i, &note) in tune.iter().enumerate() {
        let bar = i as u64;
        let previous = cost;
        for (root, total) in cost.iter_mut().enumerate() {
            let degree = (note - root as i16).rem_euclid(7);
            let mut vertical = match degree {
                0 | 2 | 4 => 0,
                1 | 5 => 8,
                _ => 24,
            };
            if root == diminished {
                vertical += 100
            }
            let forced = if bar <= r.entry || bar == r.peak || bar >= r.bars - 3 {
                Some(0)
            } else if bar == r.reprise {
                Some(if minor { 3 } else { 5 })
            } else if bar == r.bars - 4 || bar + 1 == r.reprise {
                Some(4)
            } else {
                None
            };
            if forced.is_some_and(|d| root != d) {
                vertical += 200
            }
            let bias = (r.visit(bar).0 + 3).rem_euclid(7) as usize;
            let (from, best) = previous
                .iter()
                .enumerate()
                .map(|(old, &c)| {
                    let motion = match (root + 7 - old) % 7 {
                        0 => 9,
                        3 => 0,
                        4 => 2,
                        2 | 5 => 3,
                        _ => 5,
                    };
                    (old, c + motion + i32::from(old == bias))
                })
                .min_by_key(|&(_, c)| c)
                .unwrap();
            *total = best + vertical + root.abs_diff(bias) as i32;
            parent[i][root] = from;
        }
    }
    let mut root = 0;
    let mut bass = vec![0; tune.len()];
    for i in (0..tune.len()).rev() {
        bass[i] = root as i16;
        root = parent[i][root];
    }
    bass
}

impl Reading {
    fn voices(&self) -> [Part; 4] {
        let attack = if self.cool {
            FELT
        } else if self.ink {
            KEY
        } else {
            HARP
        };
        let solo = if self.curved { BREATH } else { SONG };
        let moving = if self.busy {
            PLUCK
        } else if self.cool {
            KEY
        } else {
            BOW
        };
        let summit = if self.cool { HUM } else { CHOIR };
        [attack, solo, moving, summit]
    }

    fn accompany(&self, p: &mut Players, bar: u64, root: i16) {
        let w = self.width;
        let t = bar * w;
        let full = (self.reprise..self.peak + 2).contains(&bar);
        let moving = (self.entry + 6..self.reprise - 3).contains(&bar) || full;
        let bass = root - 14;
        let third = (root + 5) % 7 - 3;
        p.sing(CELLO, None, t, w - 1, bass, if full { 780 } else { 570 });
        if moving && bar % 4 != 3 {
            p.sing(
                if self.cool { DARK } else { VIOLA },
                None,
                t + 1,
                w - 1,
                if self.cool { third - 7 } else { third },
                605,
            );
        }
        if bar < self.entry || !moving || bar + 1 == self.peak || bar == self.peak {
            return;
        }
        if self.beats == 6 || (self.busy && bar % 2 == 1) {
            p.sing(
                SKIN,
                None,
                t,
                2,
                -14,
                if bar.is_multiple_of(4) { 820 } else { 630 },
            );
            p.sing(WOOD, None, t + 3, 1, root, 500);
        } else if !self.curved && bar.is_multiple_of(4) {
            p.sing(SKIN, None, t, 2, -14, 735);
        }
        if bar % 4 == 3 {
            return;
        }
        let (_, breadth, space) = self.visit(bar);
        let pattern: &[u64] = match self.beats {
            6 if space < 180 => &[0, 2, 3, 5],
            6 => &[0, 3],
            3 if breadth > 250 => &[0, 4],
            3 => &[0, 2, 4],
            _ if space > 240 => &[0, 4, 7],
            _ => &[0, 3, 4, 6],
        };
        let colour = if self.busy && (!self.curved || self.ink) {
            PULSE
        } else if self.cool {
            FELT
        } else {
            HARP
        };
        for (j, &at) in pattern.iter().enumerate() {
            let pitch = (root + [0, 4, 2, 4][j] - 7).min(4);
            let who = if self.cast.len() > 2
                && j == 1
                && bar > self.entry + 2
                && bar.abs_diff(self.reprise) > 3
            {
                self.source(bar as usize + 2)
            } else {
                None
            };
            p.sing(
                colour,
                who,
                t + at,
                1,
                pitch,
                if j == 0 { 482 } else { 365 },
            );
        }
        if bar % 8 == 1 {
            p.sing(
                if self.curved { GLASS } else { BRONZE },
                None,
                t + w - 2,
                2,
                (root + 4) % 7,
                470,
            );
        }
    }

    // The page fades in for two seconds. Begin with a growing sound and
    // put the first clear attack inside that fade, never on sample zero.
    // The opening borrows the pitches of the forthcoming call. Only the
    // first two bars carry visual cues, before the first flight of light.
    fn opening(&self, p: &mut Players, attack: Part, solo: Part, gap: u64) {
        let w = self.width;
        let a = self.cast[0];
        let [home, leap, turn, end] = self.call();
        let first = self.source(0);
        let next = self.source(1);
        let up = self.visit(1).0 > self.visit(0).0;
        let foot = if self.visit(0).2 > 320 { 3 } else { 2 };
        let colour = if up { 4 } else { 2 };
        let answer = if a.x < 512 { turn } else { leap };
        let soft = p.score.space.absorb_milli > 1500;

        if self.pair {
            // Mirror voices: converge from opposite sides of the tonic.
            p.sing(HUM, None, 0, w, 2, 575);
            p.sing(KEY, first, foot, 2, -3, 780);
            p.sing(FELT, next, w - 1, 2, 2, 825);
            p.sing(BOW, first, w, w - 2, -1, 605);
            p.sing(solo, next, w + 2, w - 2, home, 745);
        } else if self.busy {
            // A cloud starts with the answering voice. The meter is audible
            // before the theme, with two unequal groups for a dotted beat.
            let (bell, string) = if self.curved {
                (GLASS, HARP)
            } else {
                (BRONZE, PLUCK)
            };
            let pivot = if self.beats == 6 { 3 } else { 4 };
            p.sing(VIOLA, None, 0, w * 2, -3, 535);
            p.sing(bell, next, 2, 2, colour + 7, 780);
            p.sing(string, first, pivot, 2, home, 730);
            p.sing(string, next, w - 1, 1, colour, 525);
            p.sing(SKIN, None, w, 2, -14, 680);
            p.sing(string, first, w, 2, leap, 805);
            p.sing(
                if self.ink { WOOD } else { string },
                next,
                w + pivot,
                2,
                turn,
                660,
            );
        } else if soft || self.cool {
            // Let a single struck key emerge from a low human vowel.
            p.sing(DARK, None, 0, w + foot, -7, 735);
            p.sing(FELT, first, foot, w - foot, leap, 935);
            p.sing(
                if soft { PLUCK } else { SONG },
                next,
                w,
                w - gap,
                answer,
                760,
            );
            p.sing(FELT, first, w * 2 - gap, gap, end, 715);
        } else if self.curved && self.single {
            // For a solitary round form the vowel is already singing when
            // the first string is touched. Its arc resolves into the key.
            p.sing(solo, None, 0, w, leap, 680);
            p.sing(HARP, first, foot, w - foot, home, 680);
            p.sing(solo, first, w, w, turn, 795);
            p.sing(GLASS, None, w + 2, 3, leap + 7, 530);
        } else if self.ink || a.width > a.height {
            p.sing(CELLO, None, 0, w * 2, -14, 685);
            p.sing(BOW, first, foot, w - foot, home, 720);
            p.sing(attack, next, w, gap, leap, 780);
            p.sing(attack, first, w + gap, w - gap, turn, 625);
        } else if !self.curved {
            // Three edges: a wooden tap, a ringing corner and a bowed line.
            p.sing(VIOLA, None, 0, w, -3, 550);
            p.sing(WOOD, first, foot, 1, home, 880);
            p.sing(BRONZE, next, foot + 1, 2, leap, 830);
            p.sing(BOW, first, w, w, turn, 675);
        } else {
            p.sing(REED, None, 0, w * 2, -7, 685);
            let leading = if self.visit(0).1 < self.visit(1).1 {
                FELT
            } else {
                attack
            };
            p.sing(leading, first, foot, 2, colour, 790);
            p.sing(attack, next, w - 1, 2, home, 690);
            p.sing(solo, first, w + 1, w - 1, answer, 760);
        }
        // No extra dialogue in the space between the title and the call.
        let resolve = w * (self.entry - 1);
        if resolve > w * 2 {
            p.sing(
                if self.cool { HUM } else { VIOLA },
                None,
                w * 2,
                resolve - w * 2,
                leap,
                605,
            );
            p.sing(attack, None, w * 2, gap, home, 650);
            p.sing(attack, None, w * 2 + gap, w - gap, leap, 570);
        }
        p.sing(
            solo,
            None,
            resolve,
            w,
            if self.pair { home } else { turn },
            590,
        );
    }

    fn perform(&self, p: &mut Players) {
        let line = self.tune();
        let roots = harmony(self, &line);
        let [mut attack, solo, mut moving, summit] = self.voices();
        // A soft absorbent ground takes the edge off hammered attacks.
        if p.score.space.absorb_milli > 1500 {
            attack = FELT;
            moving = PLUCK;
        }
        let w = self.width;
        let call = self.call();
        let gap = if self.beats == 6 || self.visit(1).2 > 260 {
            3
        } else {
            2
        };
        let ground = if self.cool { DARK } else { GROUND };
        self.opening(p, attack, solo, gap);
        p.sing(ground, None, w * (self.bars - 3), 3 * w, -7, 775);
        let mut previous = 0;
        for bar in self.entry..self.bars - 2 {
            let t = w * bar;
            let n = line[bar as usize];
            let root = roots[bar as usize];
            if bar + 1 != self.reprise {
                self.accompany(p, bar, root);
            }
            // Keep both the sent note and its answer identifiable on return.
            if bar == self.entry || bar == self.reprise {
                p.sing(attack, self.source(0), t, gap, 0, 960);
                p.sing(attack, self.source(1), t + gap, w - gap, call[1], 880);
                if bar == self.reprise {
                    p.sing(summit, None, t + gap, w - gap, call[1], 630);
                }
                previous = call[1];
                continue;
            }
            if bar + 2 >= self.reprise && bar < self.reprise {
                // A breath in the light, not a silence in the music.
                p.sing(solo, None, t, w, n, 765);
                previous = n;
                continue;
            }
            let step = bar - self.entry;
            let source = self.source((step / 2) as usize);
            let other = self.source((step / 2) as usize + 1);
            // Answer the first question in shorter values. At the return
            // the bow sings across these same two beats in one breath.
            if step == 1 {
                p.sing(moving, other, t, 2, n, 815);
                p.sing(moving, other, t + 2, 2, call[1], 695);
                p.sing(solo, source, t + 4, w - 4, call[3], 710);
                previous = call[3];
                continue;
            }
            if bar == self.peak {
                p.sing(solo, self.source(0), t, w, n, 930);
                p.sing(
                    if self.pair { attack } else { BOW },
                    self.source(1),
                    t,
                    w,
                    n,
                    805,
                );
                p.sing(if self.cool { GLASS } else { LIGHT }, None, t, 3, n, 505);
                previous = n;
                continue;
            }
            if self.pair && (self.peak - 2..self.peak).contains(&bar) {
                let d = (self.peak - bar) as i16;
                p.sing(attack, self.source(0), t, w, -d, 820);
                p.sing(solo, self.source(1), t, w, d, 810);
                previous = d;
                continue;
            }
            let part = if bar >= self.bars - 6 {
                attack
            } else if bar > self.peak + 2 {
                solo
            } else if bar > self.reprise && self.cool && bar + 3 < self.peak {
                HUM
            } else if bar > self.reprise {
                BOW
            } else if step < 5 {
                solo
            } else if step < self.bars / 4 {
                moving
            } else if self.cool {
                BREATH
            } else {
                BOW
            };
            if bar > self.reprise && bar < self.peak && !bar.is_multiple_of(3) {
                p.sing(summit, None, t, w, n, 650);
            } else if step % 8 == 5 && bar < self.reprise && self.beats != 6 {
                p.sing(REED, None, t, w, (root + 4) % 7 - 7, 580);
            }
            // Follow the row's changing spacing. A long note lets a new
            // instrument grow out of the decay without retriggering light.
            let (h, breadth, space) = self.visit(step);
            let at = match self.beats {
                6 => 3,
                3 if space > 180 => 4,
                3 => 2,
                _ if breadth > 220 => 5,
                _ => 4,
            };
            let held = self.landing(bar)
                || bar >= self.bars - 4
                || bar == self.reprise + 1
                || step % 4 == 3
                || bar.abs_diff(self.peak) == 1;
            p.sing(
                part,
                source,
                t,
                if held { w } else { at },
                n,
                if held { 805 } else { 840 },
            );
            if !held {
                let target = if n.abs_diff(previous) > 3 {
                    n + (previous - n).signum()
                } else {
                    n + h.signum() * 2
                };
                let mut answer = answer(n, root, target.clamp(-3, 5));
                if answer == n {
                    // Step towards the next downbeat rather than striking
                    // the same key twice in a short breath.
                    let next = line[bar as usize + 1];
                    answer = if next > n { n + 1 } else { n - 1 };
                }
                let pickup = self.beats == 6
                    && bar < self.reprise
                    && step % 4 == 2
                    && !self.landing(bar + 1);
                p.sing(part, other, t + at, w - at - u64::from(pickup), answer, 710);
                if pickup {
                    let next = line[bar as usize + 1];
                    p.sing(
                        KEY,
                        other,
                        t + w - 1,
                        1,
                        next + (answer - next).signum(),
                        600,
                    );
                }
                previous = answer;
            } else {
                if bar == self.bars - 3 {
                    p.sing(solo, None, t + 1, w - 1, 0, 575);
                }
                previous = n;
            }
        }
    }
}

/// An alternative to the original chamber arrangement. Neither changes
/// the saved score, ordinary listening, or the engine's render semantics.
pub fn compose(mut music: Onpu, paint: &[Pigment]) -> Option<Onpu> {
    if !playable(&music) {
        return None;
    }
    let r = Reading::read(paint)?;
    let beat = r.unit * r.width / u64::from(r.beats);
    music.cycle = Cycle {
        sample_rate: SAMPLE_RATE,
        beat_samples: beat as u32,
        beats_per_bar: r.beats,
        bars: r.bars as u16,
        length_samples: r.bars * r.width * r.unit,
    };
    music.form = FormRecord {
        kind: "circle".into(),
        bpm_x100: (288000000 / beat) as u32,
        polymeter: None,
        technique_weights_milli: [0, 1000, 0],
    };
    music.tuning = r.tuning.clone();
    music.tonic_shifts.clear();
    music.layers.clear();
    music.diagnostics.clear();
    music.space.delay = None;
    music.space.reverb_send_milli = if r.busy { 256 } else { 360 };
    let at = |bar: u64| (bar * 1000 / r.bars) as u16;
    music.swell = [
        (0, 785),
        (at(r.entry), 825),
        (at(r.reprise - 6), 910),
        (at(r.reprise - 1), 740),
        (at(r.peak), 1000),
        (at(r.bars - 3), 785),
        (1000, 785),
    ]
    .into_iter()
    .map(|(at_milli, gain_milli)| SwellPoint {
        at_milli,
        gain_milli,
    })
    .collect();
    let mut p = Players {
        score: music,
        eighth: r.unit,
        rule: "exhibition.painting.v1",
    };
    r.perform(&mut p);
    for layer in &mut p.score.layers {
        layer.events.sort_by_key(|e| e.at);
    }
    (p.score.layers.len() <= crate::MAX_LAYERS).then_some(p.score)
}
