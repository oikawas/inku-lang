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
) -> Vec<Group> {
    let mut groups = Vec::new();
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
        for &b in cues.iter().skip(i + 1).take(3) {
            let a = notes.last().unwrap();
            if !(SECOND / 3..=2 * SECOND).contains(&(b.at - a.at))
                || b.strength < 0.24
                || notes.iter().any(|n| n.source == b.source)
                || (sounds(a.source, b.at) && sounds(b.source, a.at))
                || !free(first.at, b.at + SECOND)
            {
                break;
            }
            notes.push(b);
        }
        if notes.len() < 2 {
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
        groups.push(Group {
            start: if recall { preview } else { first.at },
            end,
            notes,
            formation,
        });
        next = end + (5 * SECOND).max(beat * 8);
    }
    groups
}

impl Exhibition {
    /// Four IDs, formation, anticipation, reunion flag, count, then up to
    /// three edges (progress, travelling light, contact, reply, affinity).
    /// Slot 23 is reserved. Only the count determines valid IDs.
    pub fn dialogue(&self, frame: u64) -> [f32; 24] {
        let t = frame % self.length;
        let mut out = [0.; 24];
        let groups = &self.passages.groups;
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
