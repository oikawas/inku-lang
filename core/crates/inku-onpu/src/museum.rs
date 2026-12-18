//! Deterministic relief choreography. Times are heard frames, never wall time.
use crate::{LayerRole, MAX_EVENTS, MAX_LAYERS, Onpu, SAMPLE_RATE};
use std::collections::BTreeMap;

const SECOND: u64 = SAMPLE_RATE as u64;
#[derive(Clone, Copy, Debug)]
struct Cue {
    at: u64,
    source: u32,
    strength: f32,
    length: u64,
    lead: bool,
    pan: f32,
    degree: i16,
}

/// An immutable, seekable reading of one loop. No synth or GPU state.
pub struct Exhibition {
    length: u64,
    margin: u64,
    cues: Vec<Cue>,
    holds: Vec<(u64, u64)>,
    views: Vec<(u64, f32, f32, Option<u32>)>,
    voices: BTreeMap<u32, Vec<Cue>>,
    beat: u64,
}

/// Angles in degrees. Light and opening are normalized. None means no solo.
#[derive(Default, Debug, PartialEq)]
pub struct Pose {
    pub open: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom_in: f32,
    pub solo: Option<u32>,
    pub light: f32,
    pub focus: [Option<u32>; 2],
    pub blend: f32,
}

fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

impl Exhibition {
    pub fn prepare(score: &Onpu) -> Option<Self> {
        let length = score.cycle.length_samples;
        let beat = u64::from(score.cycle.beat_samples);
        if length == 0
            || length > u64::from(u32::MAX)
            || beat == 0
            || score.cycle.sample_rate != SAMPLE_RATE
            || score.layers.len() > MAX_LAYERS
            || score.layers.iter().map(|l| l.events.len()).sum::<usize>() > MAX_EVENTS
        {
            return None;
        }
        let margin = (SECOND / 6).min(length / 20);
        let mut voices: BTreeMap<u32, Vec<Cue>> = BTreeMap::new();
        let mut cues = Vec::new();
        let mut phrases = Vec::new();
        for layer in &score.layers {
            let Some(source) = layer.origin.instruction_index else {
                continue;
            };
            if layer.role == LayerRole::Rest {
                continue;
            }
            let [start, end] = layer.window;
            if start > length || end > length {
                return None;
            }
            let span = if end > start {
                end - start
            } else {
                length - start + end
            };
            let mut notes = BTreeMap::new();
            for e in &layer.events {
                if e.at >= length || e.dur > length || e.velocity_milli > 1000 {
                    return None;
                }
                let age = (e.at + length - start) % length;
                if age >= span || e.velocity_milli == 0 || e.dur == 0 {
                    continue;
                }
                let fade = layer.window_fade_samples.max(1) as u64;
                let a = if layer.window_fade_samples == 0 {
                    1.
                } else {
                    ((age + e.dur.min(SECOND / 10)).min(span - age) as f32 / fade as f32).min(1.)
                };
                let strength = (e.velocity_milli as f32 / 1000.
                    * a
                    * libm::powf(10., layer.gain_cdb as f32 / 2000.))
                .min(1.);
                if strength < 0.015 {
                    continue;
                }
                let note = notes.entry(e.at).or_insert((e.degree, 0f32, 0u64));
                if strength > note.1 {
                    *note = (e.degree, strength, e.dur.min(span - age))
                }
            }
            let mut line: Vec<(u64, i16, u64)> = Vec::new();
            for (at, (degree, strength, dur)) in notes {
                // Retain simultaneous voices and repeated attacks independently
                // of the sparser camera and lighting score.
                let cue = Cue {
                    pan: (layer.pan_milli as f32 / 1000.).clamp(-1., 1.),
                    degree,
                    at,
                    source,
                    strength,
                    length: dur.clamp(SECOND / 4, SECOND * 3 / 4),
                    lead: matches!(layer.role, LayerRole::Melody | LayerRole::Vocal),
                };
                voices.entry(source).or_default().push(cue);
                if let Some(last) = line.last_mut()
                    && last.1 == degree
                    && last.0 + last.2 >= at
                {
                    last.2 = last.2.max(at + dur - last.0);
                    continue;
                }
                line.push((at, degree, dur));
                if at >= length - margin {
                    continue;
                }
                cues.push(cue);
            }
            for w in line.windows(3) {
                let [(a, x, _), (b, y, _), (c, z, d)] = [w[0], w[1], w[2]];
                if a < margin || c >= length - margin || c - a > beat * 6 || (x == y && y == z) {
                    continue;
                }
                let key = (y.cmp(&x), z.cmp(&y), (b - a) * 4 / beat, (c - b) * 4 / beat);
                phrases.push((a, c + d, source, key));
            }
        }
        // A repeated contour can pass to another voice. Keep the camera
        // still across the reply, leave later answers to the listener.
        phrases.sort_unstable();
        let mut repeats = BTreeMap::new();
        let mut holds: Vec<(u64, u64)> = Vec::new();
        let mut answer = None;
        for (at, end, source, key) in phrases {
            if let Some((pattern, receiver)) = answer {
                if key == pattern && source == receiver && at >= holds[0].1 {
                    cues.retain(|c| c.source != source || c.at < at || c.at >= end);
                    break;
                }
                continue;
            }
            let (prev, until, count) = repeats.entry(key).or_insert((source, 0, 0));
            if at < *until {
                continue;
            }
            if source != *prev && *count >= 2 && at > *until && at - *until <= beat * 4 {
                holds.push((*until, end.min(length - margin).max(at)));
                answer = Some((key, source));
            }
            *count = if source == *prev { *count + 1 } else { 1 };
            *prev = source;
            *until = end;
        }
        cues.sort_by(|a, b| {
            a.at.cmp(&b.at)
                .then(b.lead.cmp(&a.lead))
                .then(b.strength.total_cmp(&a.strength))
                .then(a.source.cmp(&b.source))
        });
        let mut selected: Vec<Cue> = Vec::new();
        for cue in cues {
            if let Some(last) = selected.last_mut() {
                let gap = cue.at - last.at;
                if gap < (beat / 4).clamp(SECOND / 8, SECOND / 3) {
                    continue;
                }
                last.length = last.length.min(gap);
            }
            selected.push(cue);
        }
        // Let the camera follow the broad contour, not the pulse.
        for notes in voices.values_mut() {
            notes.sort_by_key(|n| n.at);
        }
        let mut views = vec![(0, 0., 0., None)];
        for cue in &selected {
            let mut at = cue.at;
            for &(start, end) in &holds {
                at -= cue.at.clamp(start, end) - start;
            }
            if at - views.last()?.0 < (2 * beat).clamp(SECOND * 5 / 4, SECOND * 2) {
                continue;
            }
            let side = if views.len() % 2 == 1 { 1. } else { -1. };
            views.push((
                at,
                side * 16. + cue.pan * 6.,
                (cue.degree as f32 * 1.5).clamp(-11., 11.),
                Some(cue.source),
            ));
        }
        Some(Self {
            voices,
            beat,
            views,
            length,
            margin,
            cues: selected,
            holds,
        })
    }

    /// Overlapping attacks share a bounded envelope, even after seeking.
    pub fn pulse(&self, frame: u64, source: u32) -> f32 {
        let Some(notes) = self.voices.get(&source) else {
            return 0.;
        };
        let t = frame % self.length;
        let end = notes.partition_point(|n| n.at <= t);
        notes[..end]
            .iter()
            .rev()
            .take_while(|n| t - n.at < SECOND * 3 / 4)
            .map(|n| {
                let u = (t - n.at) as f32 / n.length as f32;
                n.strength.sqrt() * ease(u * 4.) * ease((1. - u) * 1.35)
            })
            .fold(0., f32::max)
    }

    pub fn evaluate(&self, frame: u64) -> Pose {
        let t = frame % self.length;
        let edge = t.min(self.length - t).saturating_sub(self.margin);
        if edge == 0 || self.cues.is_empty() {
            return Pose::default();
        }
        let open = ease(edge as f32 / SECOND as f32);
        let mut clock = t;
        for &(start, end) in &self.holds {
            clock -= t.clamp(start, end) - start;
        }
        let j = self.views.partition_point(|v| v.0 <= clock);
        let (a, x, y, from) = self.views[j - 1];
        let (b, u, v, to) = self
            .views
            .get(j)
            .copied()
            .unwrap_or((self.length, 0., 0., None));
        let blend = ease((clock - a) as f32 / (b - a) as f32);
        let period = (self.beat * 6).clamp(SECOND * 3, SECOND * 5);
        let phase = (clock % period) as f32 / period as f32 * std::f32::consts::TAU;
        let mut pose = Pose {
            open,
            yaw: open * (x + (u - x) * blend),
            pitch: open * (y + (v - y) * blend),
            zoom_in: open * (0.85 - 0.70 * libm::cosf(phase)),
            focus: [from, to],
            blend,
            ..Pose::default()
        };
        let i = self.cues.partition_point(|c| c.at <= t);
        if i > 0 {
            let c = self.cues[i - 1];
            let dt = t - c.at;
            if dt < c.length {
                let u = dt as f32 / c.length as f32;
                pose.solo = Some(c.source);
                pose.light = open * c.strength.sqrt() * ease(u * 6.) * ease((1. - u) * 1.2);
            }
        }
        pose
    }
}
