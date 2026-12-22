use super::{Cue, Exhibition, SECOND, ease};

/// Stable exhibition palette IDs, roughness, metallic response and transmission.
/// Legacy names follow the Onpu mapping. ID zero leaves the original paint alone.
pub fn material(weight: &str) -> [f32; 4] {
    match weight {
        "silverpoint" | "hair" => [1., 0.11, 0.91, 0.],
        "pencil" => [2., 0.73, 0.29, 0.],
        "pen" | "rotring" | "technical_pen" => [3., 0.17, 0.08, 0.],
        "chalk" => [4., 0.99, 0., 0.],
        "oil_pastel" | "crayon" => [5., 0.57, 0., 0.14],
        "gouache" => [6., 0.41, 0.02, 0.],
        "watercolor" | "brush_thin" => [7., 0.09, 0.04, 0.44],
        "oil_paint" | "brush_thick" => [8., 0.34, 0.11, 0.],
        "painting_knife" => [9., 0.23, 0.42, 0.],
        "etching" | "burin" | "drypoint" => [10., 0.54, 0.65, 0.],
        "computer" => [11., 0.21, 0.05, 0.17],
        _ => [0.; 4],
    }
}

/// Written height relative to the tonic, before instrument range folding.
pub(super) fn register(scale: &[i32], degree: i16, detune: i32) -> f32 {
    (0.5 + cents(scale, degree, detune) as f32 / 600000.).clamp(0., 1.)
}

pub(super) fn cents(scale: &[i32], degree: i16, detune: i32) -> i64 {
    if scale.is_empty() {
        return 0;
    }
    let n = scale.len() as i64;
    let d = i64::from(degree);
    120000 * d.div_euclid(n) + i64::from(scale[d.rem_euclid(n) as usize]) + i64::from(detune)
}

pub(super) struct Passages {
    pub(super) groups: Vec<super::dialogue::Group>,
    pub(super) counter: Vec<super::dialogue::Group>,
    pairs: Vec<(Cue, Cue)>,
    changes: Vec<Cue>,
}

impl Passages {
    pub(super) fn prepare(
        cues: &[Cue],
        length: u64,
        beat: u64,
        holds: &[(u64, u64)],
        voices: &std::collections::BTreeMap<u32, Vec<Cue>>,
        attacks: &[Cue],
    ) -> Self {
        let mut changes = Vec::new();
        let mut pairs = Vec::new();
        // Dense scores attenuate each layer. Scale only the visual accents,
        // preserving the performance's dynamics and the silence threshold.
        let peak = cues.iter().map(|c| c.strength).fold(0.06_f32, f32::max);
        let cues: Vec<_> = cues
            .iter()
            .map(|c| Cue {
                strength: c.strength / peak,
                ..*c
            })
            .collect();
        let free = |a: u64, b: u64| !holds.iter().any(|&(x, y)| a < y && b > x);
        if length >= 32 * SECOND {
            let parts = if length >= 100 * SECOND { 2 } else { 1 };
            for i in 0..parts {
                let center = length * (2 * i + 1) / (2 * parts);
                let best = cues
                    .iter()
                    .filter(|c| {
                        c.at.abs_diff(center) < length / (5 * parts)
                            && c.strength >= 0.35
                            && c.duration >= beat / 2
                            && free(c.at, c.at + 5 * SECOND)
                    })
                    .max_by_key(|c| (c.lead, (c.strength * 1000.) as u32, c.duration));
                if let Some(c) = best {
                    changes.push(*c);
                }
            }
        }
        let mut next = 8 * SECOND;
        for pair in cues.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let gap = b.at - a.at;
            if a.at < next
                || a.source == b.source
                || !(SECOND / 3..=2 * SECOND).contains(&gap)
                || b.at + SECOND >= length
                || !free(a.at, b.at + SECOND)
                || a.strength.min(b.strength) < 0.24
                || changes
                    .iter()
                    .any(|c| c.at < b.at + SECOND && c.at + 5 * SECOND > a.at)
            {
                continue;
            }
            pairs.push((a, b));
            next = b.at + (beat * 8).max(5 * SECOND);
        }
        let (groups, counter) =
            super::dialogue::schedule(&cues, length, beat, holds, &changes, voices, attacks);
        Self {
            pairs,
            changes,
            groups,
            counter,
        }
    }
}

impl Exhibition {
    /// Register, sustained intensity, afterglow, and progress of the strongest
    /// sounding note. A tie in strength keeps the first note in score order.
    pub fn resonance(&self, frame: u64, source: u32) -> [f32; 4] {
        let t = frame % self.length;
        let mut best = [0.5, 0., 0., 0.];
        let mut peak = 0.;
        let Some(notes) = self.voices.get(&source) else {
            return best;
        };
        for n in &notes[..notes.partition_point(|n| n.at <= t)] {
            let dt = t - n.at;
            if dt >= n.duration + SECOND {
                continue;
            }
            let age = dt as f32 / SECOND as f32;
            let tail = dt.saturating_sub(n.duration) as f32 / SECOND as f32;
            let gain = n.strength.sqrt() * ease(age * 9.);
            let body = gain * ease(1. - tail * 4.);
            let echo = gain * ease(age * 3.) * ease(1. - tail);
            let level = body.max(echo * 0.75);
            if level > peak {
                best = [n.pitch, body, echo, (dt as f32 / n.duration as f32).min(1.)];
                peak = level;
            }
        }
        best
    }

    /// Position in the full work, sender, receiver, transfer, brightness,
    /// featured source, phase change and opening amount for the light score.
    pub fn illumination(&self, frame: u64) -> [f32; 8] {
        let t = frame % self.length;
        let mut light = [t as f32 / self.length as f32, -1., -1., 0., 0., -1., 0., 0.];
        let pairs = &self.passages.pairs;
        if let Some(&(a, b)) = pairs[..pairs.partition_point(|(a, _)| a.at <= t)].last()
            && t < b.at + SECOND
        {
            let u = (t - a.at) as f32 / (b.at - a.at) as f32;
            light[1] = a.source as f32;
            light[2] = b.source as f32;
            light[3] = ease(u);
            light[4] = ease(u * 3.)
                * ease((b.at + SECOND - t) as f32 / SECOND as f32)
                * (a.strength * b.strength).sqrt();
        }
        for c in &self.passages.changes {
            if t >= c.at && t < c.at + 5 * SECOND {
                let u = (t - c.at) as f32 / (5 * SECOND) as f32;
                light[5] = c.source as f32;
                light[6] = ease(u * 2.) * ease(2. - u * 2.) * c.strength.sqrt();
            }
        }
        light[7] = self.evaluate(t).open;
        light
    }
}
