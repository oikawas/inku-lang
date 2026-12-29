//! The nature of a song: the waves and the wind are layers of notes for the
//! noise voices `noise.wave.*` and `noise.wind.*`, made from the work's seed
//! and from the places where the music opens for them; a stream or a great
//! river (`noise.stream`, `noise.river`) runs on all through.
//!
//! A wave is one event told by many sounds: the water rises, the crest
//! falls (a low thump under a large one), the break runs along the shore
//! from one side to the other, spray flies, foam fizzes and thins, and the
//! water draws back until the next wave rises. The wind has no such moment:
//! it never stops, gathers and slackens unevenly but alike on both sides,
//! and its hum climbs and falls with its speed. No two waves (or gusts) are
//! alike; the same seed and openings give the same ones.

use crate::rng::SplitMix64;
use crate::types::{
    Event, FULL_SEND_MILLI, Layer, LayerOrigin, LayerRole, Motion, MotionShape, MotionTarget,
    Procedural, SAMPLE_RATE,
};

/// The first id of the nature layers (a song's own are below it) and how
/// many there are at most.
pub const FIRST_LAYER: u16 = 48;
pub const MAX_NATURE_LAYERS: usize = 16;
pub const RULE: &str = "ground.nature";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    Waves,
    Wind,
    Stream,
    River,
}

/// A place where the music opens (its chords and bass are cut): from `at`
/// for `length` samples; `strength_milli` is how much the wave or the gust
/// may fill it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peak {
    pub at: u64,
    pub length: u64,
    pub strength_milli: u16,
}

/// Where the parts of the break stand along the shore (pan, 1/1000).
const SHORE: [i16; 6] = [-880, -540, -190, 190, 540, 880];
/// Seconds between waves the music does not place, and the least between
/// two breaks.
const WAVE_SPACING: (f64, f64) = (18.5, 27.0);
const WAVE_LEAST: f64 = 12.0;
/// A wave from this size falls with a thump; one in four at most does.
const LARGE: f64 = 0.8;
const GUST_SPACING: (f64, f64) = (16.0, 30.0);
const GUST_LEAST: f64 = 11.0;
const MINIMUM_NOTE: u64 = 960;

/// How far under its own mean the music may lie around a wave (dB) before the
/// wave is made smaller, dB for dB; a small wave the music did not open for is
/// left out where it would shrink by more than `BARE`.
const QUIET_FREE: f64 = 2.5;
const BARE: f64 = 1.5;
/// A wave hisses in 1 to 6 kHz: what covers it there. Each voice's level in
/// that band against its loudness (dB, measured over the notes the songs give
/// it; a voice not named: `BRIGHT_USUAL`). The brass lead is held 5 dB under the
/// other leads by its own row, and that is in its number.
const BRIGHT: [(&str, f64); 15] = [
    ("strings.ensemble", -9.0),
    ("formant.lead.a", -7.9),
    ("formant.lead.u", -11.0),
    ("formant.lead.low", -12.1),
    ("keys.tine", -12.2),
    ("pad.short", -14.2),
    ("bass.round", -25.2),
    ("bass.bright", -14.4),
    ("brass.analog", -10.2),
    ("seq.square", -9.5),
    ("fm.bell", -0.9),
    ("fm.metallophone.tuned", -10.1),
    ("bell.glass", -3.1),
    ("sho", -14.7),
    ("modal.soft_keys", -17.6),
];
const BRIGHT_USUAL: f64 = -12.0;
/// The level in that band (dB, as [`Around`] reckons it) under which a song
/// leaves its waves bare; from there they sink three times as fast as it, then
/// as fast, `BARE_KNEE` dB further on, and in all at most `BARE_MOST`; and they
/// stand further apart by up to `BARE_SPACING`.
const BARE_FROM: f64 = -20.1;
const BARE_KNEE: f64 = 1.5;
const BARE_MOST: f64 = 6.0;
const BARE_SPACING: f64 = 0.3;
/// The seconds before and after a crest that count as around it, and how long
/// a struck note is heard.
const AROUND: (f64, f64) = (4.0, 5.0);
const STRUCK: f64 = 1.2;

/// What the notes of a song say of the sound around its waves; the drums do
/// not count.
struct Around {
    /// How loud it is, a tenth of a second each (a power).
    power: Vec<f64>,
    /// How much its waves sink in it (dB).
    sink: f64,
}

impl Around {
    fn new(music: &[Layer], length: u64) -> Self {
        let rate = f64::from(SAMPLE_RATE);
        let count = ((length as f64 / rate * 10.0) as usize).max(1);
        let mut power = vec![0.0; count];
        let mut bright = 0.0;
        for layer in music {
            if layer.role == LayerRole::Pulse || layer.voice_id.starts_with("noise.") {
                continue;
            }
            let held = [
                "strings.", "formant.", "pad.", "sho", "bass.", "brass.", "drone.",
            ]
            .iter()
            .any(|family| layer.voice_id.starts_with(family));
            let gain = libm::pow(10.0, f64::from(layer.gain_cdb) / 1000.0);
            let named = BRIGHT.iter().find(|(id, _)| *id == layer.voice_id);
            let hiss = libm::pow(10.0, named.map_or(BRIGHT_USUAL, |(_, level)| *level) / 10.0);
            for event in &layer.events {
                let velocity = f64::from(event.velocity_milli) / 1000.0;
                let mut seconds = event.dur as f64 / rate;
                if !held {
                    seconds = seconds.min(STRUCK);
                }
                let from = (event.at as f64 / rate * 10.0) as usize;
                let to = ((event.at as f64 / rate + seconds) * 10.0) as usize;
                for place in from..to.max(from + 1).min(from + count) {
                    power[place % count] += gain * velocity * velocity;
                    bright += gain * velocity * velocity * hiss;
                }
            }
        }
        let sink = if bright > 0.0 {
            let under = (BARE_FROM - 10.0 * libm::log10(bright / count as f64)).max(0.0);
            (3.0 * under).min(BARE_KNEE + under).min(BARE_MOST)
        } else {
            0.0
        };
        Self { power, sink }
    }

    /// How far the music lies under its mean around `at` seconds, in dB (0
    /// for none, or a song without notes).
    fn quiet(&self, at: f64) -> f64 {
        let count = self.power.len();
        let mean = self.power.iter().sum::<f64>() / count as f64;
        if mean <= 0.0 {
            return 0.0;
        }
        let from = libm::floor((at - AROUND.0) * 10.0) as i64;
        let tenths = ((AROUND.0 + AROUND.1) * 10.0) as i64;
        let sum: f64 = (from..from + tenths)
            .map(|place| self.power[place.rem_euclid(count as i64) as usize])
            .sum();
        let here = sum / tenths as f64;
        -10.0 * libm::log10((here / mean).max(1e-6))
    }
}

/// The layers of `nature` over a loop of `length` samples (ids from
/// [`FIRST_LAYER`]; at most [`MAX_NATURE_LAYERS`], and at most 16 notes
/// sounding at once). Every song comes out about as loud, so the gains are
/// the same for each. `music` is the song's own layers: where it is thin
/// around a wave the wave is smaller, and a small one is left out (the others
/// take no notice of it).
#[must_use]
pub fn place(
    nature: Nature,
    seed: u64,
    length: u64,
    peaks: &[Peak],
    music: &[Layer],
) -> Vec<Layer> {
    if length < u64::from(SAMPLE_RATE) * 4 {
        return Vec::new();
    }
    let mut layers = match nature {
        Nature::Waves => waves(seed, length, peaks, &Around::new(music, length)),
        Nature::Wind => wind(seed, length, peaks),
        Nature::Stream => vec![running(seed, length, "noise.stream", [70, 450], 250, 4)],
        Nature::River => vec![running(seed, length, "noise.river", [50, 700], 300, 3)],
    };
    for (layer, id) in layers.iter_mut().zip(FIRST_LAYER..) {
        layer.id = id;
        layer.gain_cdb = layer.gain_cdb.min(0);
        layer.events.sort_by_key(|event| (event.at, event.dur));
    }
    layers
}

/// The draws of one wave or gust (or of the whole, `index` = u64::MAX).
struct Draw(SplitMix64);

impl Draw {
    fn new(seed: u64, salt: u64, index: u64) -> Self {
        Self(SplitMix64::from_parts(&[
            seed,
            0x006e_6174_7572_6500,
            salt,
            index,
        ]))
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * f64::from(self.0.next_unit_f32())
    }

    fn chance(&mut self, share: f64) -> bool {
        self.between(0.0, 1.0) < share
    }
}

/// One wave or gust: its crest (seconds in the loop) and its size (0 to 1).
#[derive(Clone, Copy, Debug)]
struct Crest {
    at: f64,
    size: f64,
    /// The music opened for it.
    opened: bool,
}

/// The crests around the loop: one in every opening (a little after the
/// music stops), and smaller ones between them at irregular spacings.
fn crests(
    seed: u64,
    salt: u64,
    seconds: f64,
    peaks: &[Peak],
    into: impl Fn(f64) -> f64,
    spacing: (f64, f64),
    least: f64,
) -> Vec<Crest> {
    let rate = f64::from(SAMPLE_RATE);
    let mut placed: Vec<Crest> = Vec::new();
    // The strongest openings first; one too near another is left out.
    let mut order: Vec<&Peak> = peaks
        .iter()
        .filter(|peak| peak.strength_milli > 0)
        .collect();
    order.sort_by_key(|peak| (u16::MAX - peak.strength_milli, peak.at));
    let apart = |a: f64, b: f64| {
        let distance = (a - b).abs();
        distance.min(seconds - distance)
    };
    for peak in order {
        let at = (peak.at as f64 / rate + into(peak.length as f64 / rate)) % seconds;
        if placed.iter().all(|other| apart(other.at, at) >= least) {
            placed.push(Crest {
                at,
                size: (f64::from(peak.strength_milli) / 1000.0).clamp(0.3, 1.0),
                opened: true,
            });
        }
    }
    let mut whole = Draw::new(seed, salt, u64::MAX);
    let alone = placed.is_empty();
    if alone {
        placed.push(Crest {
            at: whole.between(0.02, 0.12) * seconds,
            size: 1.0,
            opened: false,
        });
    }
    placed.sort_by(|a, b| a.at.total_cmp(&b.at));
    // Fill each gap with whole waves of its own spacing.
    let mut all = Vec::new();
    for (index, crest) in placed.iter().enumerate() {
        all.push(*crest);
        let next = placed[(index + 1) % placed.len()].at;
        let gap = if placed.len() == 1 {
            seconds
        } else {
            (next - crest.at).rem_euclid(seconds)
        };
        let count = libm::round(gap / whole.between(spacing.0, spacing.1)).max(1.0);
        if gap / count < least {
            continue;
        }
        // Alone, a large one comes every fourth to seventh.
        let mut until = libm::floor(whole.between(4.0, 8.0));
        for step in 1..count as u64 {
            let jitter = (0.5 - 0.5 * least * count / gap).clamp(0.0, 0.24);
            let at = crest.at + (step as f64 + whole.between(-jitter, jitter)) * gap / count;
            until -= 1.0;
            let size = if alone && until <= 0.0 {
                until = libm::floor(whole.between(4.0, 8.0));
                whole.between(0.85, 1.0)
            } else {
                let x = whole.between(0.0, 1.0);
                0.3 + 0.28 * x * x
            };
            all.push(Crest {
                at: at % seconds,
                size,
                opened: false,
            });
        }
    }
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    // One in four at most is large (two are always allowed); a wave the
    // music opened for keeps the size it was given.
    let allowed = (all.len().div_ceil(4)).max(2);
    let opened = all.iter().filter(|x| x.opened && x.size >= LARGE).count();
    let mut large: Vec<usize> = (0..all.len())
        .filter(|&i| !all[i].opened && all[i].size >= LARGE)
        .collect();
    large.sort_by(|&a, &b| all[b].size.total_cmp(&all[a].size).then(a.cmp(&b)));
    for &index in large.iter().skip(allowed.saturating_sub(opened)) {
        all[index].size = 0.7;
    }
    all
}

/// A layer without its notes.
fn layer(voice: &str, gain_cdb: i16, pan_milli: i16, length: u64) -> Layer {
    Layer {
        id: 0,
        origin: LayerOrigin {
            instruction_index: None,
            chunk: None,
            rule: RULE.into(),
        },
        role: LayerRole::Noise,
        voice_id: voice.into(),
        cycles_per_loop: 1,
        window: [0, length],
        window_fade_samples: 0,
        gain_cdb,
        pan_milli,
        events: Vec::new(),
        motion: None,
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// The layer's note at `seconds` (any turn of the loop) for `dur` seconds.
fn note(layer: &mut Layer, length: u64, seconds: f64, dur: f64, strength: f64) {
    let rate = f64::from(SAMPLE_RATE);
    let at = libm::round(seconds.rem_euclid(length as f64 / rate) * rate) as u64 % length;
    let velocity_milli = libm::round(1000.0 * strength.clamp(0.0, 1.0)) as u16;
    if velocity_milli == 0 {
        return;
    }
    layer.events.push(Event {
        at,
        dur: (libm::round(dur * rate) as u64).clamp(MINIMUM_NOTE, length),
        degree: 0,
        detune_cents_x100: 0,
        velocity_milli,
    });
}

/// A bed that sounds all through, moving slowly.
fn bed(
    voice: &str,
    gain_cdb: i16,
    band: [u16; 2],
    target: MotionTarget,
    depth_milli: u16,
    cycles: u32,
    length: u64,
) -> Layer {
    Layer {
        motion: Some(Motion {
            target,
            shape: MotionShape::Smooth,
            depth_milli,
            depth_cents_x100: 0,
            cycles_per_loop: cycles.max(1),
            phase_milli: 0,
        }),
        procedural: Some(Procedural::Noise {
            band_low_hz: band[0],
            band_high_hz: band[1],
        }),
        ..layer(voice, gain_cdb, 0, length)
    }
}

/// Water that runs on: a band swelling `least` to twice `least` times a loop.
fn running(
    seed: u64,
    length: u64,
    voice: &str,
    band: [u16; 2],
    depth_milli: u16,
    least: u32,
) -> Layer {
    let mut draw = Draw::new(seed, 5, u64::MAX);
    let least = f64::from(least);
    let cycles = draw.between(least, 2.0 * least + 1.0) as u32;
    let mut layer = bed(
        voice,
        GAIN_RUNNING,
        band,
        MotionTarget::Gain,
        depth_milli,
        cycles,
        length,
    );
    if let Some(motion) = &mut layer.motion {
        motion.phase_milli = draw.between(0.0, 1000.0) as u16 % 1000;
    }
    layer
}

fn waves(seed: u64, length: u64, peaks: &[Peak], around: &Around) -> Vec<Layer> {
    let seconds = length as f64 / f64::from(SAMPLE_RATE);
    // The crest falls just after the music has stopped.
    let further = 1.0 + BARE_SPACING * (around.sink / BARE_KNEE).min(1.0);
    let mut crests = crests(
        seed,
        1,
        seconds,
        peaks,
        |opening| (0.12 * opening).clamp(0.1, 0.45),
        (WAVE_SPACING.0 * further, WAVE_SPACING.1 * further),
        WAVE_LEAST,
    );
    crests.retain_mut(|crest| {
        let drop = (around.quiet(crest.at) - QUIET_FREE).max(0.0);
        crest.size *= libm::pow(10.0, -(drop + around.sink).min(BARE_MOST) / 20.0);
        crest.opened || drop <= BARE
    });
    let sea = bed(
        "noise.waves",
        GAIN_SEA,
        [50, 480],
        MotionTarget::Gain,
        300,
        libm::round(seconds / 58.0) as u32,
        length,
    );
    let mut rise = layer("noise.wave.rise", GAIN_RISE, 0, length);
    let mut thump = layer("noise.wave.thump", GAIN_THUMP, 0, length);
    let mut shore = SHORE.map(|pan| layer("noise.wave.break", GAIN_BREAK, pan, length));
    let mut spray = [-600, 600].map(|pan| layer("noise.wave.spray", GAIN_SPRAY, pan, length));
    let mut foam = [-520, 520].map(|pan| layer("noise.wave.foam", GAIN_FOAM, pan, length));
    let mut wash = layer("noise.wave.wash", GAIN_WASH, 0, length);

    for (index, crest) in crests.iter().enumerate() {
        let mut draw = Draw::new(seed, 2, index as u64);
        let Crest { at, size, .. } = *crest;
        let next = crests[(index + 1) % crests.len()];
        let mut until_next = (next.at - at).rem_euclid(seconds);
        if until_next <= 0.0 {
            until_next = seconds;
        }
        let rising = draw.between(2.0, 2.8) + 1.2 * size;
        note(&mut rise, length, at - rising, rising, 0.35 + 0.65 * size);
        // The crest spills before it falls: foam on its lip.
        if size >= 0.5 {
            let side = usize::from(draw.chance(0.5));
            let early = draw.between(0.6, 0.95);
            note(&mut foam[side], length, at - early, early, 0.5 * size);
        }
        if size >= LARGE {
            note(&mut thump, length, at, 0.6, size);
        }
        // The break runs along the shore: from one end, or from inside
        // both ways, each part a little later and most a little weaker.
        let leftward = draw.chance(0.5);
        let first = [0, 0, 1, 2][(draw.between(0.0, 4.0) as usize).min(3)];
        let mut places: Vec<usize> = (first..SHORE.len()).chain((0..first).rev()).collect();
        if leftward {
            for place in &mut places {
                *place = SHORE.len() - 1 - *place;
            }
        }
        let parts = if size >= LARGE {
            6
        } else {
            3 + libm::round(3.0 * size - 0.6).max(0.0) as usize
        };
        let quick = draw.between(0.75, 1.25);
        let mut when = at;
        for (step, &place) in places.iter().take(parts).enumerate() {
            // The crest itself: its two first parts almost together.
            when += match step {
                0 => 0.0,
                1 => draw.between(0.06, 0.15),
                _ => quick * draw.between(0.15, 0.4),
            };
            let strength = size
                * match step {
                    0 => 1.0,
                    1 => draw.between(0.8, 0.95),
                    _ => draw.between(0.5, 0.82) * (1.0 - 0.07 * step as f64),
                };
            let dur = draw.between(0.35, 0.8) + 0.5 * size;
            note(&mut shore[place], length, when, dur, strength);
        }
        let run = when - at;
        // Spray over the crest, then where the break has got to.
        let near = usize::from(SHORE[places[0]] > 0);
        note(
            &mut spray[near],
            length,
            at + draw.between(0.03, 0.08),
            0.4 + 0.6 * size,
            size,
        );
        note(
            &mut spray[1 - near],
            length,
            at + 0.5 * run + draw.between(0.05, 0.2),
            0.3 + 0.5 * size,
            size * draw.between(0.55, 0.8),
        );
        // Foam is left behind on both sides, first where it broke.
        let mut foam_end = 0.0_f64;
        for (step, side) in [near, 1 - near].into_iter().enumerate() {
            let from = draw.between(0.25, 0.45) + step as f64 * 0.6 * run;
            let dur = draw.between(1.2, 2.0) + 2.2 * size;
            let strength = size * draw.between(0.8, 1.0);
            note(&mut foam[side], length, at + from, dur, strength);
            foam_end = foam_end.max(from + dur);
        }
        // The water runs back until the next wave has nearly risen.
        let back = run + draw.between(0.2, 0.7);
        let left = until_next - (3.0 + 1.2 * next.size) + 1.4 - back;
        if left > 0.6 {
            let dur = left.min(draw.between(3.5, 6.0) + 1.5 * size);
            note(
                &mut wash,
                length,
                at + back,
                dur,
                size * draw.between(0.7, 1.0),
            );
        }
    }
    let mut layers = vec![sea, rise, thump];
    layers.extend(shore);
    layers.extend(spray);
    layers.extend(foam);
    layers.push(wash);
    layers
}

/// Seconds a breath of wind takes to gather (its voices' attack).
const GATHER: f64 = 2.6;

fn wind(seed: u64, length: u64, peaks: &[Peak]) -> Vec<Layer> {
    let seconds = length as f64 / f64::from(SAMPLE_RATE);
    // A gust is fullest in the middle of an opening.
    let crests = crests(
        seed,
        3,
        seconds,
        peaks,
        |opening| 0.5 * opening,
        GUST_SPACING,
        GUST_LEAST,
    );
    // Each gust gathers and slackens in its own time, neither the quicker.
    let gusts: Vec<(Crest, [f64; 2])> = crests
        .iter()
        .enumerate()
        .map(|(index, &crest)| {
            let mut draw = Draw::new(seed, 4, index as u64);
            (crest, [draw.between(2.6, 5.4), draw.between(2.6, 5.4)])
        })
        .collect();
    // The wind's speed (0 to 1): the gusts over a calm that never stops.
    let speed = |at: f64, calm: f64| {
        let gust = gusts
            .iter()
            .map(|&(Crest { at: full, size, .. }, widths)| {
                let since = (at - full + 0.5 * seconds).rem_euclid(seconds) - 0.5 * seconds;
                let x = since / widths[usize::from(since > 0.0)];
                size * libm::exp(-0.5 * x * x)
            })
            .fold(0.0, f64::max);
        calm + (1.0 - calm) * gust
    };
    let air = bed(
        "noise.wind",
        GAIN_AIR,
        [170, 620],
        MotionTarget::Gain,
        300,
        libm::round(seconds / 23.0) as u32,
        length,
    );
    // The flow crosses from side to side in two streams, slowly, apart.
    let mut flow = [(-300, 23.0, 0), (300, 31.0, 500)].map(|(pan, turn, phase_milli)| Layer {
        motion: Some(Motion {
            target: MotionTarget::Pan,
            shape: MotionShape::Smooth,
            depth_milli: 500,
            depth_cents_x100: 0,
            cycles_per_loop: (libm::round(seconds / turn) as u32).max(1),
            phase_milli,
        }),
        ..layer("noise.wind.flow", GAIN_FLOW, pan, length)
    });
    let mut hum = [-260, 300].map(|pan| layer("noise.wind.whistle", GAIN_HUM, pan, length));
    let mut gap = layer("noise.wind.whistle.high", GAIN_GAP, 520, length);

    // One breath after another, overlapping, at uneven distances.
    let mut draw = Draw::new(seed, 5, 0);
    let count = libm::round(seconds / 3.1).max(2.0);
    for breath in 0..count as u64 {
        let place = (breath as f64 + draw.between(-0.32, 0.32)) * seconds / count;
        let now = speed(place, draw.between(0.2, 0.4)) * draw.between(0.82, 1.0);
        let dur = GATHER + draw.between(0.1, 0.9);
        let side = (breath % 2) as usize;
        // Full at `place`.
        note(&mut flow[side], length, place - GATHER, dur, now);
        // The hum goes on through the calm, faint and low.
        let from = place - GATHER + draw.between(-0.4, 0.4);
        note(&mut hum[side], length, from, dur, now);
        // A gap in something sings when it blows hard.
        if now > 0.55 {
            let strength = (now - 0.35) * draw.between(0.7, 1.4);
            note(
                &mut gap,
                length,
                from + draw.between(0.0, 0.6),
                dur,
                strength,
            );
        }
    }
    let mut layers = vec![air];
    layers.extend(flow);
    layers.extend(hum);
    layers.push(gap);
    layers
}

/// The layers' gains (1/100 dB) against a tune at -6 dB, the largest wave's
/// crest and the strongest gust about as loud as it.
const GAIN_SEA: i16 = -2750;
const GAIN_RISE: i16 = -2850;
const GAIN_THUMP: i16 = -1350;
const GAIN_BREAK: i16 = -1700;
const GAIN_SPRAY: i16 = -2150;
const GAIN_FOAM: i16 = -2200;
const GAIN_WASH: i16 = -2400;
/// A stream or a river, where the listeners of the trial heard it.
const GAIN_RUNNING: i16 = -1950;
const GAIN_AIR: i16 = -2450;
const GAIN_FLOW: i16 = -2100;
const GAIN_HUM: i16 = -1500;
const GAIN_GAP: i16 = -1650;
