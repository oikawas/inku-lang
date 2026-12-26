//! A song written around one melody. The painting gives the motif, the way
//! its phrases are built, the players and the thickness of the accompaniment;
//! chords, bass, answers and drums serve the melody. Every choice is an
//! integer drawn from the work's seed.
//!
//! [`compose`] puts the song in the place of an ordinary performance.
use super::playable;
use crate::nature::{FIRST_LAYER, Peak};
use crate::{Cycle, FormRecord, Layer, Onpu, SAMPLE_RATE, SplitMix64, SwellPoint, Tuning};

mod band;
mod harmony;
mod reading;
mod scale;
#[cfg(test)]
mod tests;
mod tune;

use band::Band;
use reading::{Gait, Opening, Reading};
use scale::{Chord, Scale};
use tune::{Ask, Goal, Range, Singer, Tone, Unit, ask};

/// A quarter in ticks: halves, quarters and thirds of a beat all fit.
const BEAT: i32 = 12;

/// One painted mark on the 1024 grid of the paper.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// The command that drew it.
    pub source: u32,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub rgb: [u8; 3],
    /// A curved outline (a circle, an arc), not a straight one.
    pub curved: bool,
    pub filled: bool,
}

/// All a song is made from.
struct Subject<'a> {
    shapes: &'a [Shape],
    seed: u64,
    tuning: &'a Tuning,
    beats_per_bar: u8,
    beat_samples: u32,
}

/// The song as it is written, in ticks, before its players take their seats.
struct Draft {
    reading: Reading,
    keys: [Scale; 2],
    notes: Vec<band::Note>,
    /// Where chords and bass are silent: start, end and strength.
    gaps: Vec<(i32, i32, u16)>,
    beats: i32,
    beat_samples: u64,
    end: i32,
    #[cfg(test)]
    parts: Vec<Part>,
    #[cfg(test)]
    ensemble: u8,
    #[cfg(test)]
    roomy: bool,
}

/// Draws from the seed, each named by a number: a new draw never moves
/// another one.
struct Dice(u64);
impl Dice {
    fn roll(&self, salt: u64, sides: u64) -> u64 {
        SplitMix64::from_parts(&[self.0, salt]).next_u64() % sides.max(1)
    }
}

#[derive(Clone, Debug)]
struct Slot {
    from: i32,
    to: i32,
    key: usize,
    part: usize,
    goal: Goal,
    first: bool,
    /// The third bar of a phrase, where the harmony should be on its way.
    crest: bool,
    notes: Vec<(i32, i32, bool)>,
    chord: Chord,
}

struct Part {
    from: i32,
    bars: i32,
    key: usize,
    lead: &'static str,
    tones: Vec<Tone>,
    units: Vec<Unit>,
}

/// The bars of introduction, first, second, middle, last part and close.
fn form(bar_milli: u64, beats: i32, dice: &Dice) -> [i32; 6] {
    let mut intros = vec![2];
    intros.extend(
        [3, 4]
            .into_iter()
            .filter(|&n| n as u64 * bar_milli <= 9_400),
    );
    let intro = intros[dice.roll(100, intros.len() as u64) as usize];
    let second = if beats == 3 { 16 } else { 8 };
    let mut found = Vec::new();
    for first in [8, 16] {
        for middle in [8, 16] {
            for last in [8, 16] {
                let bars = intro + first + second + middle + last + 4;
                let length = bars as u64 * bar_milli;
                // 150 to 200 seconds; a return shorter than the start is no return.
                let miss = 150_000_u64.saturating_sub(length)
                    + length.saturating_sub(200_000)
                    + 4000 * u64::from(first > last);
                found.push((miss, [intro, first, second, middle, last, 4]));
            }
        }
    }
    found.sort_unstable();
    let fair = found.iter().filter(|f| f.0 == found[0].0).count();
    found[dice.roll(101, fair as u64) as usize].1
}

/// The degrees a leading voice may sing in this key.
fn register(voice: &str, s: &Scale) -> Range {
    let (low, high) = band::singing(voice);
    let mut range = Range {
        low: s.near(low),
        high: s.near(high),
    };
    while s.height(range.low) < low {
        range.low += 1;
    }
    while s.height(range.high) > high {
        range.high -= 1;
    }
    range
}

/// Write the song, or `None` when the picture has no shape to follow. The
/// picture chooses the ensemble (1 to 9) and whether more silence stands
/// between the phrases, unless the caller does.
fn write(subject: &Subject, ensemble: Option<u8>, roomy: Option<bool>) -> Option<Draft> {
    let tuning = subject.tuning;
    if !(18_000..=96_000).contains(&subject.beat_samples) {
        return None;
    }
    let dice = Dice(subject.seed);
    let r = Reading::read(subject.shapes, &dice)?;
    let home = Scale::new(tuning)?;
    let chords = home.chords();
    if chords.is_empty() {
        return None;
    }
    let set = ensemble.unwrap_or_else(|| band::choose(&r, &dice));
    let players = &band::ENSEMBLES[usize::from(set) - 1];
    let roomy = roomy.unwrap_or_else(|| r.roomy());

    let beats = i32::from(subject.beats_per_bar).clamp(3, 5);
    // Short bars of three hurry the melody and its breath.
    let floor = if beats == 3 { 36_000 } else { 0 };
    let beat = u64::from(subject.beat_samples.max(floor));
    let bars = form(beat * beats as u64 / 48, beats, &dice);
    let bar = beats * BEAT;

    let mut singer = Singer {
        scale: &home,
        chords: &chords,
        range: register(players.lead, &home),
        bar,
        slow: band::slow(players.lead),
        lilt: false,
    };
    let slow = band::slow(players.lead) || band::deep(players.lead);
    let (gait, face) = tune::face(&r, beats, slow, &dice);
    singer.lilt = gait == Gait::Lilt;
    let motif = singer.motif(&r, &face, &dice);
    // A tenth or so, the motif in its lower half.
    let low = *motif.line.iter().min()?;
    let mut span = singer.range;
    while span.high > low + 4 && home.gap(low, span.high) > 155_000 {
        span.high -= 1;
    }
    while span.low < low && home.gap(span.low, span.high) > 170_000 {
        span.low += 1;
    }
    singer.range = span;

    // The middle part turns to a near key, or to the scale's other resting tone.
    let western = tuning.tradition == "western" && home.size() == 7;
    let mut other = home.clone();
    if western && home.steps.iter().any(|&s| (s - 70000).abs() < 1500) {
        match dice.roll(110, 3) {
            0 => other.shift = 50000,
            1 => other.shift = -50000,
            _ => other.home = if home.steps[2] > 35000 { 5 } else { 2 },
        }
    } else {
        other.home = home.fifth;
    }
    let mid_chords = other.chords();
    let mut mid = Singer {
        scale: &other,
        chords: &mid_chords,
        range: register(players.middle, &other),
        bar,
        slow: band::slow(players.middle),
        lilt: singer.lilt,
    };
    let mut trim = true;
    while other.gap(mid.range.low, mid.range.high) > 165_000 {
        if trim {
            mid.range.high -= 1;
        } else {
            mid.range.low += 1;
        }
        trim = !trim;
    }

    // Does the motif sit on one chord for its two bars, or does it want two?
    let motif_tones: Vec<Tone> = (motif.face.iter().zip(&motif.line))
        .map(|(n, &pitch)| Tone {
            at: n.0,
            dur: n.1,
            pitch,
        })
        .collect();
    let best = |from: i32, to: i32| {
        let notes = tune::heard(&home, &motif_tones, from, to);
        let costs = chords.iter().map(|c| tune::fit(&home, c, &notes) + c.cost);
        costs.min().unwrap_or(0)
    };
    let two = best(0, 2 * bar) > best(0, bar) + best(bar, 2 * bar) + 6;

    let mut parts: Vec<Part> = Vec::new();
    let mut slots: Vec<Slot> = Vec::new();
    let mut from = 0;
    for (i, &count) in bars.iter().enumerate() {
        let is_mid = i == 3;
        let mut asks: Vec<Ask> = match i {
            0 => vec![],
            1 => tune::first_part(r.plan, count, &dice),
            2 if count > 8 => {
                let mut asks = tune::first_part(r.plan, 8, &dice);
                asks.extend(tune::second_part(r.plan, &dice));
                asks
            }
            2 => tune::second_part(r.plan, &dice),
            3 => tune::middle_part(count, &dice),
            4 => tune::last_part(r.plan, count, &dice),
            _ => vec![
                ask(Unit::Slow, Goal::Free, 330),
                ask(Unit::Answer, Goal::Open, 250),
            ],
        };
        for (u, a) in asks.iter_mut().enumerate() {
            a.split = u % 2 == 1 || is_mid || two;
            if roomy && u % 4 == 1 && a.unit == Unit::Answer {
                a.unit = Unit::Breath;
            }
        }
        let singer = if is_mid { &mid } else { &singer };
        let top = match i {
            1 => singer.range.high - 1,
            5 => singer.range.high - 2,
            _ => singer.range.high,
        };
        let mut tones = if i == 0 {
            intro_call(&r, &motif, bar)
        } else {
            singer.sing(&motif, &asks, top, &Dice(subject.seed ^ i as u64))
        };
        if matches!(i, 2 | 4) {
            for (u, a) in asks.iter().enumerate() {
                if matches!(a.unit, Unit::Motif | Unit::Return) {
                    let t = u as i32 * 2 * bar;
                    let turn = dice.roll(130, 3) as i32 + i as i32 / 2 + u as i32;
                    tune::retell(singer, &mut tones, (t, t + 2 * bar), turn);
                }
            }
            ornament(singer, &mut tones, &dice, i as u64);
        }
        let voice = if is_mid { players.middle } else { players.lead };
        let sounding = if band::slow(voice) {
            tune::ringing(&tones, count * bar)
        } else {
            tones.clone()
        };
        let mut spans: Vec<(i32, i32, Goal)> = Vec::new();
        match i {
            0 => spans.push((0, count * bar, Goal::Free)),
            5 => {
                spans.push((0, 2 * bar, Goal::Free));
                spans.push((2 * bar, 4 * bar, Goal::Open));
            }
            _ => {
                for (u, a) in asks.iter().enumerate() {
                    let t = u as i32 * 2 * bar;
                    if a.split {
                        spans.push((t, t + bar, Goal::Free));
                        spans.push((t + bar, t + 2 * bar, a.goal));
                    } else {
                        spans.push((t, t + 2 * bar, a.goal));
                    }
                }
            }
        }
        let key = usize::from(is_mid);
        for (a, b, goal) in spans {
            slots.push(Slot {
                from: from + a,
                to: from + b,
                key,
                part: i,
                goal,
                first: i == 1 && a == 0,
                crest: (a / bar) % 4 == 2,
                notes: tune::heard(singer.scale, &sounding, a, b),
                chord: chords[0],
            });
        }
        for t in &mut tones {
            t.at += from;
        }
        // A pickup takes its time from the part before.
        if let (Some(b), Some(p)) = (tones.first(), parts.last_mut()) {
            p.tones.retain(|t| t.at + 3 <= b.at);
            if let Some(t) = p.tones.last_mut() {
                t.dur = t.dur.min(b.at - t.at);
            }
        }
        parts.push(Part {
            from,
            bars: count,
            key,
            lead: voice,
            tones,
            units: asks.iter().map(|a| a.unit).collect(),
        });
        from += count * bar;
    }
    let keys = [home.clone(), other.clone()];
    harmony::harmonise(&keys, &mut slots, &dice);

    let mut band = Band {
        r: &r,
        dice: &dice,
        players,
        keys: &keys,
        parts: &parts,
        slots: &slots,
        roomy,
        lilt: gait == Gait::Lilt,
        bar,
        end: from,
        beat_samples: beat as i32,
        notes: vec![],
        cuts: vec![],
        gaps: vec![],
    };
    band.play();
    let Band { notes, gaps, .. } = band;
    Some(Draft {
        reading: r,
        keys,
        notes,
        gaps,
        beats,
        beat_samples: beat,
        end: from,
        #[cfg(test)]
        parts,
        #[cfg(test)]
        ensemble: set,
        #[cfg(test)]
        roomy,
    })
}

impl Draft {
    /// Seat the players: the loop, its layers and the openings the waves and
    /// the wind are placed in. `None` for a song of more layers than a song
    /// may have.
    fn seat(self) -> Option<(Cycle, Vec<Layer>, Vec<Peak>)> {
        let at = |tick: i32| tick as u64 * self.beat_samples / BEAT as u64;
        let cycle = Cycle {
            sample_rate: SAMPLE_RATE,
            beat_samples: self.beat_samples as u32,
            beats_per_bar: self.beats as u8,
            bars: (self.end / (self.beats * BEAT)) as u16,
            length_samples: at(self.end),
        };
        let length = cycle.length_samples;
        let layers = band::layers(&self.notes, &self.reading, &self.keys, length, &at);
        if layers.len() > usize::from(FIRST_LAYER) {
            return None;
        }
        let peaks = (openings(self.gaps, at(1) as i64).iter())
            .map(|&(from, to, strength_milli)| Peak {
                at: at(from),
                length: at(to) - at(from),
                strength_milli,
            })
            .collect();
        Some((cycle, layers, peaks))
    }
}

/// The song of `shapes` in the place of the performance `music`, with its
/// seed, tuning, metre and tempo, and the openings it leaves for nature
/// ([`crate::nature::place`]). `None` when no song can be written from them.
#[must_use]
pub fn compose(mut music: Onpu, shapes: &[Shape]) -> Option<(Onpu, Vec<Peak>)> {
    if !playable(&music) {
        return None;
    }
    let subject = Subject {
        shapes,
        seed: music.seed.0,
        tuning: &music.tuning,
        beats_per_bar: music.cycle.beats_per_bar,
        beat_samples: music.cycle.beat_samples,
    };
    let (cycle, layers, peaks) = write(&subject, None, None)?.seat()?;
    music.form = FormRecord {
        kind: "circle".into(),
        bpm_x100: 288_000_000 / cycle.beat_samples,
        polymeter: None,
        technique_weights_milli: [0, 1000, 0],
    };
    music.cycle = cycle;
    music.layers = layers;
    music.tonic_shifts.clear();
    music.diagnostics.clear();
    music.space.delay = None;
    music.space.reverb_send_milli = 340;
    music.swell = [0, 1000]
        .map(|at_milli| SwellPoint {
            at_milli,
            gain_milli: 1000,
        })
        .to_vec();
    Some((music, peaks))
}

/// The silences given to the sea and the wind: the deepest first, none within
/// half a minute of another. The rest stay silent.
fn openings(mut gaps: Vec<(i32, i32, u16)>, tick: i64) -> Vec<(i32, i32, u16)> {
    let near = (30 * i64::from(SAMPLE_RATE) / tick) as i32;
    gaps.sort_by_key(|g| (std::cmp::Reverse((g.2, g.1 - g.0)), g.0));
    let mut kept: Vec<(i32, i32, u16)> = Vec::new();
    for g in gaps {
        if kept.iter().all(|k| (k.0 - g.0).abs() >= near) {
            kept.push(g);
        }
    }
    kept.sort_unstable();
    kept
}

/// The head of the motif alone, its last note left hanging.
fn intro_call(r: &Reading, motif: &tune::Motif, bar: i32) -> Vec<Tone> {
    if r.opening != Opening::Call {
        return vec![];
    }
    let mut tones: Vec<Tone> = (motif.face.iter().zip(&motif.line))
        .filter(|(n, _)| n.0 >= 0 && n.0 < bar)
        .map(|(n, &pitch)| Tone {
            at: n.0,
            dur: n.1,
            pitch,
        })
        .collect();
    if let Some(last) = tones.last_mut() {
        last.dur = (bar + 24 - last.at).min(48);
    }
    tones
}

/// Small changes for a return: a held note leans in from the scale's next
/// tone above, or walks on towards the note after it.
fn ornament(singer: &Singer, tones: &mut Vec<Tone>, dice: &Dice, salt: u64) {
    let (s, bar) = (singer.scale, singer.bar);
    let phrases = tones.last().map_or(0, |t| t.at / (4 * bar) + 1);
    for phrase in 0..phrases {
        let span = phrase * 4 * bar..(phrase + 1) * 4 * bar;
        // Once a phrase at most: lean on the note.
        let spot = (1..tones.len()).find(|&i| {
            let t = tones[i];
            span.contains(&t.at)
                && t.at % 24 == 0
                && t.dur >= 24
                && (12000..=25000).contains(&s.gap(t.pitch, t.pitch + 1))
                && (0..=1).contains(&(tones[i - 1].pitch - t.pitch - 1))
        });
        if let Some(i) = spot
            && dice.roll(300 + 8 * salt + phrase as u64, 3) > 0
        {
            let t = tones[i];
            let lean = match singer.lilt {
                _ if t.dur >= 36 => 12,
                true => 8,
                false => 6,
            };
            tones[i].pitch += 1;
            tones[i].dur = lean;
            tones.insert(
                i + 1,
                Tone {
                    at: t.at + lean,
                    dur: t.dur - lean,
                    pitch: t.pitch,
                },
            );
            continue;
        }
        // Or fill a third.
        let spot = (0..tones.len().saturating_sub(1)).find(|&i| {
            let (t, n) = (tones[i], tones[i + 1]);
            span.contains(&t.at)
                && (18..=36).contains(&t.dur)
                && n.at == t.at + t.dur
                && (n.pitch - t.pitch).abs() == 2
        });
        if let Some(i) = spot {
            let (t, n) = (tones[i], tones[i + 1]);
            let quick = if singer.lilt { 4 } else { 6 };
            tones[i].dur -= quick;
            tones.insert(
                i + 1,
                Tone {
                    at: t.at + t.dur - quick,
                    dur: quick,
                    pitch: i32::midpoint(t.pitch, n.pitch),
                },
            );
        }
    }
}
