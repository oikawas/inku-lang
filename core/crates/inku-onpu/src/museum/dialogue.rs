//! Short exchanges scheduled once, sampled without a playback history.
use super::{BTreeMap, Cue, Exhibition, SECOND, ease};

pub(super) struct Group {
    start: u64,
    end: u64,
    notes: Vec<Cue>,
    formation: bool,
}

fn affinity(interval: i64) -> f32 {
    let d = interval.abs() % 120000;
    let near = |target: i64| 1. - ease(d.abs_diff(target) as f32 / 8500.);
    near(0) + near(120000) + near(70000) - near(10000) - near(110000) - near(60000)
}

pub(super) fn schedule(
    cues: &[Cue],
    length: u64,
    beat: u64,
    holds: &[(u64, u64)],
    changes: &[Cue],
    voices: &BTreeMap<u32, Vec<Cue>>,
    attacks: &[Cue],
) -> (Vec<Group>, Vec<Group>) {
    let mut groups = Vec::new();
    let mut counter = Vec::new();
    let mut memory = BTreeMap::<(u32, u32), Vec<(u64, i64, u64)>>::new();
    let mut next = 8 * SECOND;
    let mut staged = false;
    let free = |start, end| {
        end <= length.saturating_sub(2 * SECOND)
            && !holds.iter().any(|&(a, b)| start < b && end > a)
            && !changes
                .iter()
                .any(|c| start < c.at + 5 * SECOND && end > c.at)
    };
    let sounds = |id, at| {
        voices
            .get(&id)
            .is_some_and(|ns| ns.binary_search_by_key(&at, |n| n.at).is_ok())
    };
    for (i, &first) in cues.iter().enumerate() {
        if first.at < next || first.strength < 0.24 {
            continue;
        }
        let mut notes = vec![first];
        for &b in cues.iter().skip(i + 1).take(8) {
            let a = notes.last().unwrap();
            if b.at - a.at > 2 * SECOND
                || b.at - first.at > 4 * SECOND
                || notes.len() == 4
                || !free(first.at, b.at + SECOND)
            {
                break;
            }
            if b.at - a.at < SECOND / 3
                || b.strength < 0.24
                || notes.iter().any(|n| n.source == b.source)
                || (sounds(a.source, b.at) && sounds(b.source, a.at))
            {
                continue;
            }
            notes.push(b);
        }
        if notes.len() < 2 {
            // A long isolated note can cast its colour back to the last
            // distinct voice. This visual echo never creates a new attack.
            if first.duration >= 2 * SECOND
                && cues.get(i + 1).is_none_or(|c| c.at - first.at > 2 * SECOND)
                && let Some(&other) = cues[..i].iter().rev().find(|c| c.source != first.source)
                && (3 * SECOND..=24 * SECOND).contains(&(first.at - other.at))
                && !sounds(other.source, first.at)
            {
                let at = first.at + (first.duration * 2 / 3).min(2 * SECOND);
                if free(first.at, at + SECOND) {
                    groups.push(Group {
                        start: first.at,
                        end: at + SECOND,
                        notes: vec![
                            first,
                            Cue {
                                at,
                                strength: 0.65,
                                ..other
                            },
                        ],
                        formation: false,
                    });
                    next = at + 2 * SECOND;
                }
            }
            continue;
        }
        let end = notes.last().unwrap().at + SECOND;
        let b = notes[1];
        let preview = first.at - SECOND / 2;
        let recall = preview >= next
            && free(preview, end)
            && memory.get(&(first.source, b.source)).is_some_and(|past| {
                past.iter().any(|&(at, interval, gap)| {
                    first.at >= at + 12 * SECOND
                        && interval.abs_diff(b.cents - first.cents) <= 5000
                        && gap.abs_diff(b.at - first.at) <= beat / 8
                })
            });
        for edge in notes.windows(2) {
            let (x, y) = (edge[0], edge[1]);
            memory.entry((x.source, y.source)).or_default().push((
                x.at,
                y.cents - x.cents,
                y.at - x.at,
            ));
        }
        let formation = !staged
            && length >= 60 * SECOND
            && notes.len() >= 3
            && notes.iter().map(|n| n.strength).sum::<f32>() >= 0.5 * notes.len() as f32;
        staged |= formation;
        // Look also at attacks removed by the camera's thinning. A softer
        // countervoice may overlap the first flight, never sharing a mark.
        let start = attacks.partition_point(|c| c.at < first.at);
        let stop = attacks.partition_point(|c| c.at < end - SECOND);
        let unused = |c: &Cue| !notes.iter().any(|n| n.source == c.source);
        let candidates: Vec<_> = attacks[start..stop]
            .iter()
            .filter(|c| unused(c))
            .take(24)
            .collect();
        let mut quiet_until = end;
        'search: for &x in &candidates {
            let begin = attacks.partition_point(|c| c.at < x.at + SECOND / 3);
            for &y in attacks[begin..].iter().take(48) {
                if y.at > x.at + SECOND * 3 / 2 || y.at > end {
                    break;
                }
                if !unused(&y)
                    || y.source == x.source
                    || (sounds(x.source, y.at) && sounds(y.source, x.at))
                    || !free(x.at, y.at + SECOND)
                {
                    continue;
                }
                let accent = |c: Cue| Cue {
                    strength: (c.strength / 0.075).clamp(0.32, 0.76),
                    ..c
                };
                counter.push(Group {
                    start: x.at,
                    end: y.at + SECOND,
                    formation: false,
                    notes: vec![accent(*x), accent(y)],
                });
                quiet_until = end.max(y.at + SECOND);
                break 'search;
            }
        }
        groups.push(Group {
            start: if recall { preview } else { first.at },
            end,
            notes,
            formation,
        });
        next = quiet_until + (beat * 3 / 2).clamp(SECOND, 2 * SECOND);
    }
    (groups, counter)
}

impl Exhibition {
    /// Four IDs, formation, anticipation, reunion flag, count, then up to
    /// three edges (progress, travelling light, contact, reply, affinity).
    /// Slot 23 is reserved. Only the count determines valid IDs.
    pub fn dialogue(&self, frame: u64) -> [f32; 24] {
        self.sample_group(frame, &self.passages.groups)
    }
    pub fn counterpoint(&self, frame: u64) -> [f32; 24] {
        self.sample_group(frame, &self.passages.counter)
    }
    fn sample_group(&self, frame: u64, groups: &[Group]) -> [f32; 24] {
        let t = frame % self.length;
        let mut out = [0.; 24];
        let Some(g) = groups[..groups.partition_point(|g| g.start <= t)].last() else {
            return out;
        };
        if t >= g.end {
            return out;
        }
        let first = g.notes[0].at;
        let recall = g.start < first;
        let elapsed = |at| t.saturating_sub(at) as f32 / SECOND as f32;
        let rise = ease(elapsed(first) * 2.);
        if g.formation {
            out[4] = rise * ease((g.end - t) as f32 / SECOND as f32);
        }
        if recall {
            out[5] = ease(elapsed(g.start) * 2.) * (1. - rise);
            out[6] = 1.;
        }
        out[7] = g.notes.len() as f32;
        for (slot, n) in out.iter_mut().zip(&g.notes) {
            *slot = n.source as f32;
        }
        for (s, edge) in out[8..]
            .as_chunks_mut::<5>()
            .0
            .iter_mut()
            .zip(g.notes.windows(2))
        {
            let (a, b) = (edge[0], edge[1]);
            let u = t.saturating_sub(a.at) as f32 / (b.at - a.at) as f32;
            let age = elapsed(b.at);
            let power = (a.strength * b.strength).sqrt();
            s[0] = ease(u) + age.min(1.); // after arrival the wave travels for a second
            s[1] = power * ease(u * 6.) * ease((1. - u) * 6.);
            s[2] = power * ease((u - 0.55) * 2.5) * ease(1. - age);
            s[3] = power * ease(age * 4.) * ease((1. - age) * 1.5);
            s[4] = affinity(b.cents - a.cents);
        }
        out
    }
}
