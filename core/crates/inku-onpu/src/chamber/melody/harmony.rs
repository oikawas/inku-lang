//! The chords under the finished bones of the melody: a search that keeps
//! its last few chords in mind, so that it moves on instead of circling.
use super::scale::{Chord, OCTAVE, Scale};
use super::tune::{Goal, at_home, away, fit};
use super::{Dice, Slot};

fn apart(a: i32, b: i32) -> i32 {
    let c = (a - b).rem_euclid(OCTAVE);
    c.min(OCTAVE - c)
}

/// The tones of a chord as places in the octave, comparable between keys.
fn places(s: &Scale, c: &Chord) -> Vec<i32> {
    c.list().map(|d| s.at(d).rem_euclid(OCTAVE)).collect()
}

struct Choice {
    chord: Chord,
    bass: i32,
    tones: Vec<i32>,
    cost: i32,
}

#[derive(Clone)]
struct Way {
    cost: i32,
    picks: Vec<usize>,
}

pub fn harmonise(keys: &[Scale], slots: &mut [Slot], dice: &Dice) {
    let opening = dice.roll(200, 100);
    let options: Vec<Vec<Choice>> = slots
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            let s = &keys[slot.key];
            let chords = s.chords();
            let strict: Vec<&Chord> = chords
                .iter()
                .filter(|c| match slot.goal {
                    Goal::Free => true,
                    Goal::Open => away(s, c),
                    Goal::Close => at_home(s, c),
                })
                .collect();
            let list = if strict.is_empty() {
                chords.iter().collect()
            } else {
                strict
            };
            let mut list: Vec<Choice> = list
                .into_iter()
                .enumerate()
                .map(|(j, c)| {
                    let mut cost = 2 * fit(s, c, &slot.notes)
                        + c.cost
                        + dice.roll(3000 + 131 * i as u64 + j as u64, 6) as i32;
                    if slot.first {
                        // Two songs in three begin at home.
                        cost += 9 * i32::from((opening < 66) != at_home(s, c));
                    }
                    if slot.crest {
                        cost += 5 * i32::from(c.has(s.home));
                    }
                    Choice {
                        chord: *c,
                        bass: s.at(c.bass).rem_euclid(OCTAVE),
                        tones: places(s, c),
                        cost,
                    }
                })
                .collect();
            list.sort_by_key(|o| (o.cost, o.chord.tones, o.chord.bass));
            list.truncate(36);
            list
        })
        .collect();
    let mut beam = vec![Way {
        cost: 0,
        picks: vec![],
    }];
    for (i, list) in options.iter().enumerate() {
        let mut next = Vec::new();
        for (b, way) in beam.iter().enumerate() {
            let back = |n: usize| {
                way.picks
                    .len()
                    .checked_sub(n)
                    .map(|at| &options[at][way.picks[at]])
            };
            for (j, o) in list.iter().enumerate() {
                let mut cost = way.cost + o.cost;
                if let Some(p) = back(1) {
                    let step = apart(o.bass, p.bass);
                    // Come home by a fifth or a step, not from anywhere.
                    if slots[i].goal == Goal::Close && (25000..44000).contains(&step) {
                        cost += 6;
                    }
                    cost += match step {
                        ..3000 => 9,
                        3000..25000 => 0,
                        25000..44000 => 3,
                        44000..56000 => 0,
                        _ => 9,
                    };
                    let kept = |t: i32, q: &Choice| q.tones.iter().any(|&u| apart(t, u) < 3000);
                    let common = o.tones.iter().filter(|&&t| kept(t, p)).count();
                    if common == o.tones.len() && common == p.tones.len() {
                        cost += 10;
                    } else if common == 0 {
                        cost += 3;
                    }
                    // A tone may stay for two chords, not for a third.
                    if let Some(q) = back(2) {
                        for &t in &o.tones {
                            if kept(t, p) && kept(t, q) {
                                cost += 3 + 4 * i32::from(back(3).is_some_and(|r| kept(t, r)));
                            }
                        }
                        if apart(o.bass, q.bass) < 3000 && step > 3000 {
                            cost += 4;
                        }
                    }
                }
                // The same four basses again are a loop.
                let same = |k: usize| {
                    back(k)
                        .zip(back(k + 4))
                        .is_some_and(|(a, b)| a.bass == b.bass)
                };
                if (1..4).all(same) && back(4).is_some_and(|q| q.bass == o.bass) {
                    cost += 14;
                }
                // The song turns round: its last chord leads into the first.
                if i + 1 == options.len()
                    && let Some(first) = way.picks.first().map(|&k| &options[0][k])
                {
                    if apart(o.bass, first.bass) < 3000 {
                        cost += 15;
                    }
                    if o.tones == first.tones {
                        cost += 10;
                    }
                }
                next.push((cost, b, j));
            }
        }
        next.sort_unstable();
        next.truncate(64);
        beam = next
            .iter()
            .map(|&(cost, b, j)| {
                let mut picks = beam[b].picks.clone();
                picks.push(j);
                Way { cost, picks }
            })
            .collect();
    }
    if let Some(best) = beam.first() {
        for (i, slot) in slots.iter_mut().enumerate() {
            slot.chord = options[i][best.picks[i]].chord;
        }
    }
}
