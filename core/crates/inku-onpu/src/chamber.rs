//! An optional chamber score for the exhibition. Written in eighth notes,
//! then flattened to ordinary v1 notes so playback and film share one clock.
use crate::{
    Cycle, Event, FormRecord, Layer, LayerOrigin, LayerRole, Onpu, SAMPLE_RATE, SwellPoint, Tuning,
};
use std::collections::BTreeMap;
pub mod melody;
pub mod painting;

/// Painted bounds on the 1024 grid. Replicas share a player.
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub source: u32,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub related: Option<u32>,
}

#[derive(Clone, Copy)]
struct Part(&'static str, i16, i16, LayerRole);
use LayerRole::{Melody, Pulse, Texture, Vocal};
const KEY: Part = Part("keys.soft", -785, -130, Melody);
const HARP: Part = Part("pluck.harp", -530, 220, Melody);
const SONG: Part = Part("formant.solo.u", -430, 90, Vocal);
const BOW: Part = Part("strings.ensemble", -670, -180, Melody);
const CHOIR: Part = Part("formant.choir.a", -710, 190, Vocal);
const CELLO: Part = Part("strings.low", -1040, -40, Texture);
const VIOLA: Part = Part("strings.soft", -1270, 310, Texture);
const REED: Part = Part("sho", -1620, -370, Texture);
const SKIN: Part = Part("membrane.low", -1510, 0, Pulse);
const WOOD: Part = Part("modal.wood", -1920, 390, Pulse);
const GROUND: Part = Part("drone.bowed", -1320, 0, Texture);
const LIGHT: Part = Part("fm.bell", -1890, -340, Texture);

struct Players {
    rule: &'static str,
    score: Onpu,
    eighth: u64,
}

impl Players {
    fn sing(
        &mut self,
        part: Part,
        source: Option<u32>,
        time: u64,
        len: u64,
        pitch: i16,
        velocity: u16,
    ) {
        let Part(voice, gain, pan, role) = part;
        let layers = &mut self.score.layers;
        let index = layers
            .iter()
            .position(|l| l.voice_id == voice && l.origin.instruction_index == source)
            .unwrap_or_else(|| {
                let id = layers.len() as u16;
                layers.push(Layer {
                    id,
                    origin: LayerOrigin {
                        instruction_index: source,
                        chunk: None,
                        rule: self.rule.into(),
                    },
                    role,
                    voice_id: voice.into(),
                    cycles_per_loop: 1,
                    window: [0, self.score.cycle.length_samples],
                    window_fade_samples: 0,
                    gain_cdb: gain,
                    pan_milli: pan,
                    events: vec![],
                    motion: None,
                    procedural: None,
                    reverse_attack: false,
                    notches: vec![],
                    send_milli: if matches!(role, Melody | Vocal) {
                        540
                    } else {
                        940
                    },
                    duck_milli: 0,
                });
                usize::from(id)
            });
        layers[index].events.push(Event {
            at: time * self.eighth,
            dur: len * self.eighth,
            degree: pitch,
            detune_cents_x100: 0,
            velocity_milli: velocity,
        });
    }
}

// One vote per command. Prefer explicit pairs, then the widest gesture.
fn cast(marks: &[Mark]) -> Vec<Mark> {
    let mut map = BTreeMap::new();
    let size = |m: &Mark| u32::from(m.width) * u32::from(m.height);
    for m in marks {
        if size(m) == 0 || m.x > 1024 || m.y > 1024 {
            continue;
        }
        let entry = map.entry(m.source).or_insert(*m);
        if size(m) > size(entry) {
            *entry = *m;
        }
    }
    let mut cast: Vec<_> = map.into_values().collect();
    cast.sort_by_key(|m| std::cmp::Reverse(size(m)));
    if let Some(a) = cast.first().copied() {
        cast[1..].sort_by_key(|m| {
            std::cmp::Reverse((
                m.related == Some(a.source) || a.related == Some(m.source),
                a.x.abs_diff(m.x) + a.y.abs_diff(m.y),
            ))
        });
    }
    cast.truncate(6);
    cast
}

// Pick the continuation that takes the shortest singing path through
// the chord. The first two attacks remain free to identify the painting.
fn answer(last: i16, root: i16, target: i16) -> i16 {
    (-3i16..=6)
        .filter(|p| matches!((p - root).rem_euclid(7), 0 | 2 | 4))
        .min_by_key(|&p| 3 * (p - target).abs() + 2 * (p - last).abs() + i16::from(p == last) * 3)
        .unwrap_or(root)
}

fn playable(music: &Onpu) -> bool {
    !(music.schema != crate::ONPU_SCHEMA
        || music.engine_version != crate::ONPU_ENGINE_VERSION
        || music.provenance.voices_asset_sha256 != crate::VOICES_ASSET_SHA256
        || !music.layers.iter().any(|l| {
            l.role != LayerRole::Rest
                && l.origin.instruction_index.is_some()
                && l.events.iter().any(|e| e.dur > 0 && e.velocity_milli > 0)
        }))
}

/// Reorchestrate only a playable work; the host retains the original for
/// ordinary listening. The new performance is ephemeral, never a cache entry.
pub fn arrange(mut music: Onpu, marks: &[Mark]) -> Option<Onpu> {
    if marks.is_empty() || marks.len() > 1024 || !playable(&music) {
        return None;
    }
    let cast = cast(marks);
    let a = *cast.first()?;
    let b = *cast.get(1).unwrap_or(&a);
    let id = |i: usize| Some(cast[i % cast.len()].source);
    let seed = music.seed.0;
    // Read the horizontal procession as a second, slower contour. Quantise
    // heights so an incidental subpixel shift cannot rewrite a phrase.
    let mut procession = cast.clone();
    procession.sort_by_key(|m| (m.x / 64, m.source));
    let contour: Vec<i16> = procession.iter().map(|m| 2 - (m.y / 205) as i16).collect();
    let mirror = a.x.abs_diff(b.x) > 320 && a.y.abs_diff(b.y) < 56;
    let falling = b.y > a.y + 80;
    let span = a.x.abs_diff(b.x) + a.y.abs_diff(b.y);
    let jump = if falling {
        -3
    } else if span > 260 {
        4
    } else if a.height > a.width {
        3
    } else {
        2
    };
    let turn = if falling { -2 } else { jump + 1 };
    let first = if span < 180 { 2 } else { 3 };
    let beat = if cast.len() == 1 || mirror {
        38400
    } else {
        36000
    };
    let length = beat * 240;
    music.cycle = Cycle {
        sample_rate: SAMPLE_RATE,
        beat_samples: beat as u32,
        beats_per_bar: 4,
        bars: 60,
        length_samples: length,
    };
    music.form = FormRecord {
        kind: "circle".into(),
        bpm_x100: if beat == 36000 { 8000 } else { 7500 },
        polymeter: None,
        technique_weights_milli: [0, 1000, 0],
    };
    music.tuning = Tuning {
        scale_id: "we_ionian".into(),
        tradition: "western".into(),
        tonic_millihz: [261626, 293665, 329628, 246942, 311127][(seed % 5) as usize],
        degrees_cents_x100: vec![0, 20000, 40000, 50000, 70000, 90000, 110000],
        pair_beat_millihz: 0,
    };
    music.tonic_shifts.clear();
    music.space.delay = None;
    music.space.reverb_send_milli = 310;
    music.layers.clear();
    music.diagnostics.clear();
    music.swell = [
        (0, 760),
        (85, 815),
        (320, 885),
        (490, 940),
        (590, 770),
        (740, 1000),
        (830, 890),
        (1000, 760),
    ]
    .into_iter()
    .map(|(at_milli, gain_milli)| SwellPoint {
        at_milli,
        gain_milli,
    })
    .collect();
    let mut p = Players {
        score: music,
        rule: "exhibition.chamber.v1",
        eighth: beat / 2,
    };
    let m = |bar: u64| (bar - 1) * 8;
    // Bow across the seam. A second, shorter bow makes the cold start audible.
    p.sing(GROUND, None, 0, 32, -7, 795);
    p.sing(GROUND, None, m(57), 32, -14, 710);
    p.sing(KEY, id(0), m(3), first, 0, 865);
    p.sing(KEY, id(0), m(3) + first, 4, jump, 725);
    let colour = if a.width > a.height { HARP } else { KEY };
    let tail = if falling { [-1, 1] } else { [2, 1] };
    for bar in [5, 37] {
        let t = m(bar);
        p.sing(KEY, id(0), t, first, 0, 940);
        p.sing(KEY, id(1), t + first, 4 - first, jump, 855);
        if bar == 5 {
            p.sing(colour, id(1), t + 4, 2, turn, 805);
            p.sing(colour, id(1), t + 6, 2, jump, 742);
            p.sing(SONG, id(1), t + 8, 4, tail[0], 840);
            p.sing(SONG, id(1), t + 12, 4, tail[1], 780);
        } else {
            for (i, (at, dur, n)) in [
                (4, 4, turn),
                (8, 4, jump),
                (12, 8, tail[0]),
                (20, 4, tail[1]),
                (24, 8, 0),
            ]
            .into_iter()
            .enumerate()
            {
                p.sing(BOW, id(1 + i / 2), t + at, dur, n, 890);
                p.sing(CHOIR, None, t + at, dur, n, 735);
            }
        }
    }
    // Bass in scale degrees; first inversion, relative minor, suspended
    // dominant and pedal tones keep the repeated question in different light.
    let path = if falling {
        [5, 3, 0, 4, 2, 3, 1, 4]
    } else if mirror {
        [0, 2, 3, 5, 3, 1, 4, 0]
    } else {
        [0, 4, 5, 3, 2, 1, 3, 4]
    };
    let apex = if mirror {
        43
    } else if falling {
        46
    } else {
        45
    };
    let mut last = 1;
    for bar in 5..=58 {
        let t = m(bar);
        let i = (bar - 5) as usize;
        let root = match bar {
            9 | 18 if beat == 38400 => 0,
            5 | 8 | 20 | 38 | 40 | 57 | 58 => 0,
            6 | 39 | 56 => 4,
            7 | 10 | 37 => 5,
            35 | 36 => continue,
            x if x == apex => 0,
            x if x == apex - 1 => 3,
            x if x == apex - 2 => 5,
            _ => path[(i + 2 * (i / 8)) % 8],
        };
        let bass = if matches!(bar, 20 | 38) { 2 } else { root };
        let low = bass - 14;
        let quiet = matches!(bar,5..=12|32..=36|49..=58);
        p.sing(
            CELLO,
            None,
            t,
            if quiet { 6 } else { 7 },
            low,
            if quiet { 575 } else { 795 },
        );
        if !quiet || bar == 10 || bar == 57 {
            let middle = (root + 2 + 3) % 7 - 3;
            p.sing(VIOLA, None, t + 1, 6, middle, 620);
        }
        if matches!(bar, 25 | 29 | 33 | 41 | 49) {
            p.sing(REED, None, t, 13, 0, 535);
        }
        if matches!(bar,13..=31|39..=48) && bar + 1 < apex {
            p.sing(SKIN, None, t, 2, -14, if bar % 4 == 1 { 850 } else { 545 });
            if bar % 2 == 0 {
                p.sing(WOOD, None, t + 5, 1, root, 520);
            }
            // A breath before the singer changes. For a tall figure,
            // brush upwards. For a broad one let the fifth ring.
            let figure: &[(u64, i16)] = match (bar % 4, a.height > a.width) {
                (0, _) => &[(0, 0)],
                (3, _) => &[(0, 0), (2, 2), (5, 4)],
                (_, true) => &[(0, 0), (3, 2), (4, 4), (6, 7)],
                _ => &[(0, 0), (3, 4), (6, 2)],
            };
            for (j, &(at, step)) in figure.iter().enumerate() {
                let who = if j == 1 || j == 3 {
                    id(2 + i % 4)
                } else {
                    None
                };
                p.sing(
                    HARP,
                    who,
                    t + at,
                    2,
                    (root + step - 7).min(4),
                    if j == 0 { 455 } else { 335 },
                );
            }
        }
        if mirror && (apex - 2..apex).contains(&bar) {
            let d = (apex - bar) as i16;
            p.sing(KEY, id(0), t, 7, -d, 750);
            p.sing(SONG, id(1), t, 7, d, 760);
            continue;
        }
        if matches!(bar,7..=34|41..=56) {
            let who = id((i / 2) % cast.len());
            let other = id(i / 2 + 1);
            let part = match bar {
                7..=12 | 49..=52 => SONG,
                13..=20 | 53..=56 => KEY,
                21..=24 => HARP,
                _ => BOW,
            };
            if bar == apex {
                if mirror {
                    p.sing(KEY, id(0), t, 8, 0, 895);
                    p.sing(SONG, id(1), t, 8, 0, 880);
                } else {
                    p.sing(SONG, id(0), t, 6, 7, 970);
                    p.sing(BOW, None, t, 5, 7, 775);
                    p.sing(LIGHT, None, t, 4, 7, 540);
                    p.sing(BOW, id(1), t + 6, 2, 6, 810);
                }
                last = if mirror { 0 } else { 6 };
                continue;
            }
            let cadence =
                matches!(bar, 8 | 10 | 20 | 52) || (beat == 38400 && matches!(bar, 9 | 18));
            let shape = contour[(i / 2) % contour.len()];
            let target = if bar == apex - 1 {
                4
            } else if bar == apex + 1 {
                5
            } else {
                [0, jump, turn, jump, tail[0], 1, 0, 2][(i + (seed % 3) as usize) % 8] + shape
            };
            last = if cadence {
                0
            } else {
                answer(last, root, target)
            };
            let sustain = cadence || bar % 4 == 0 || bar == apex - 1;
            let split = if sustain {
                8
            } else if i.is_multiple_of(3) {
                5
            } else {
                4
            };
            p.sing(part, who, t, split, last, if quiet { 790 } else { 860 });
            if !sustain {
                let next = answer(
                    last,
                    root,
                    if bar == apex + 1 {
                        4
                    } else {
                        (last + tail[0]).clamp(-2, 5)
                    },
                );
                p.sing(part, other, t + split, 8 - split, next, 740);
                last = next;
            }
            if (apex - 4..apex).contains(&bar) {
                p.sing(CHOIR, None, t, 7, (root + 4) % 7, 610);
            }
        }
    }
    for (bar, degree) in [(35, 2), (36, 1), (57, 1), (58, 0)] {
        p.sing(
            if bar < 37 { SONG } else { KEY },
            if bar == 36 { None } else { id(0) },
            m(bar),
            8,
            degree,
            830,
        );
    }
    for layer in &mut p.score.layers {
        layer.events.sort_by_key(|e| e.at);
    }
    Some(p.score)
}
