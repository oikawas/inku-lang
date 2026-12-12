//! S6f: the voices modelled on real sounds (the author chose "keep
//! synthesizing and refine it"): a piano's stiff strings and felt hammer, a
//! stream's bubbles, a wave's backwash, a man's voice and a breath at a
//! sung note's end.

mod common;

use common::{onpu, render};
use inku_onpu::voice::{BubbleSpec, Bubbles, Piano, PreparedVoice};
use inku_onpu::{Event, Layer, Onpu, SplitMix64, Synth, VoicesAsset, voices_asset};

fn prepared(id: &str) -> PreparedVoice {
    PreparedVoice::from_patch(
        voices_asset()
            .voices
            .iter()
            .find(|patch| patch.id == id)
            .unwrap(),
    )
    .unwrap()
}

/// `all_voices` with one layer of `voice` playing `events`, no ground, no
/// delay, no reverb.
fn alone(voice: &str, events: Vec<Event>) -> Onpu {
    let mut value = onpu("all_voices");
    value.tonic_shifts.clear();
    value.space.delay = None;
    value.space.reverb_send_milli = 0;
    let template = value.layers[2].clone();
    value.layers = vec![Layer {
        id: 0,
        voice_id: voice.into(),
        motion: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
        procedural: None,
        pan_milli: 0,
        events,
        ..template
    }];
    value
}

fn note(at: u64, dur: u64, degree: i16) -> Event {
    Event {
        at,
        dur,
        degree,
        detune_cents_x100: 0,
        velocity_milli: 900,
    }
}

/// The left channel's sign changes in `[from, to)` frames, a second.
fn crossing_rate(samples: &[f32], from: usize, to: usize) -> f64 {
    let left: Vec<f32> = samples.iter().step_by(2).copied().collect();
    let changes = left[from..to]
        .windows(2)
        .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
        .count();
    changes as f64 * 48_000.0 / (to - from) as f64
}

fn with_parameter(voice: &str, name: &str, value: i64) -> VoicesAsset {
    let mut table = voices_asset().clone();
    let patch = table
        .voices
        .iter_mut()
        .find(|patch| patch.id == voice)
        .unwrap();
    patch.params.insert(name.into(), value.into());
    table
}

/// A piano's partials stretch sharp, more in the treble than in the bass;
/// a soft touch softens the upper partials; low notes ring longer. Its
/// strings' bound falls with the sum of its modes (the strike's quick
/// decay, then the aftersound's small share), not with its slowest mode.
#[test]
fn a_piano_stretches_its_partials_and_softens_with_a_soft_touch() {
    let piano = Piano {
        stretch: 0.0004,
        hardness: 1.0,
    };
    assert!((piano.stretch_of(262.0, 1.0) - 1.0).abs() < 1e-12);
    let eighth = |hz: f64| piano.stretch_of(hz, 8.0);
    assert!(eighth(131.0) > 1.0 && eighth(131.0) < eighth(262.0));
    assert!(eighth(262.0) > 1.01 && eighth(262.0) < eighth(1048.0));
    assert!((piano.felt(1.0, 4.0) - 1.0).abs() < 1e-12);
    assert!(piano.felt(0.3, 4.0) < piano.felt(0.8, 4.0) && piano.felt(0.8, 4.0) < 1.0);
    assert!((piano.felt(0.3, 1.0) - 1.0).abs() < 1e-12);
    assert!(Piano::sustain(110.0) > 1.0 && Piano::sustain(1000.0) < 1.0);

    let keys = prepared("keys.soft");
    let steps = keys.decay_steps(440.0, false);
    let quarter = steps.iter().find(|step| step.1 <= 0.25).unwrap().0;
    // The slowest mode alone (9 s to fall 60 dB) takes 1.8 s to a quarter.
    assert!(quarter < 48_000, "{quarter}");
}

/// A bubble's sine rises in pitch as it dies away within its life (30 to
/// 70 cycles), and another block draws no bubble when the rate is 0.
#[test]
fn a_bubble_rises_and_dies() {
    let born = BubbleSpec {
        rate: 48_000.0 / 128.0,
        low_hz: 1000.0,
        high_hz: 1000.0,
        level: 1.0,
        typical: 0.0,
    };
    let none = BubbleSpec { rate: 0.0, ..born };
    let mut bubbles = Bubbles::default();
    let mut draw = SplitMix64::from_parts(&[1, 2, 3]);
    let mut out = Vec::new();
    for block in 0..80 {
        bubbles.plan(if block == 0 { &born } else { &none }, &mut draw, 128);
        for frame in 0..128 {
            out.push(bubbles.tick(frame).0);
        }
    }
    let start = out.iter().position(|value| *value != 0.0).unwrap();
    let crossings = |from: usize, to: usize| {
        out[from..to]
            .windows(2)
            .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
            .count()
    };
    // 1000 Hz at birth: about 24 crossings in its first 12 ms, more later.
    let early = crossings(start, start + 576);
    let late = crossings(start + 1152, start + 1728);
    assert!((22..=26).contains(&early), "{early}");
    assert!(late > early, "{early} {late}");
    let peak = |range: std::ops::Range<usize>| {
        out[range]
            .iter()
            .fold(0.0_f32, |peak, value| peak.max(value.abs()))
    };
    // 70 cycles at most (70 ms) to fall 60 dB.
    assert!(peak(start + 3360..out.len()) < 2e-3 * peak(start..start + 96));
}

/// A wave drawing back: its band falls after the onset, so its hiss
/// crosses zero more slowly late in the note than early.
#[test]
fn the_backwash_falls() {
    let value = alone("noise.wash", vec![note(0, 4 * 48_000, 0)]);
    let out = render(&mut Synth::new(&value).unwrap(), 5 * 48_000, 4800);
    let early = crossing_rate(&out, 4800, 24_000);
    let late = crossing_rate(&out, 120_000, 168_000);
    assert!(late < 0.6 * early, "{early} {late}");
}

/// The share of the left channel's power below about 300 Hz (a one-pole
/// low-pass).
fn low_share(samples: &[f32]) -> f64 {
    let pole = 1.0 - libm::exp(-std::f64::consts::TAU * 300.0 / 48_000.0);
    let mut low = 0.0;
    let (mut below, mut all) = (0.0, 0.0);
    for value in samples.iter().step_by(2) {
        let value = f64::from(*value);
        low += pole * (value - low);
        below += low * low;
        all += value * value;
    }
    below / all
}

/// A man's voice: lower formants and the chest's resonance put more of it
/// low than the same voice without them; as a sung note dies its breath
/// takes over (more of its release is high, airy sound).
#[test]
fn a_man_sings_low_and_breathes_out() {
    let events = vec![note(0, 2 * 48_000, -14)];
    let value = alone("formant.choir.male", events);
    let play = |table: &VoicesAsset| {
        let mut synth = Synth::with_voices(&value, table).unwrap();
        render(&mut synth, 3 * 48_000, 4800)
    };
    let man = play(voices_asset());
    let mut plain = with_parameter("formant.choir.male", "chest_milli", 0);
    for patch in &mut plain.voices {
        if patch.id == "formant.choir.male" {
            patch
                .params
                .insert("formant_scale_milli".into(), 1000.into());
        }
    }
    let plain = play(&plain);
    assert!(
        low_share(&man[..2 * 96_000]) > 1.2 * low_share(&plain[..2 * 96_000]),
        "{} {}",
        low_share(&man),
        low_share(&plain)
    );

    let solo = alone("formant.solo", vec![note(0, 48_000, 2)]);
    let sing = |table: &VoicesAsset| {
        let mut synth = Synth::with_voices(&solo, table).unwrap();
        render(&mut synth, 3 * 48_000, 4800)
    };
    let breathing = sing(voices_asset());
    let held = sing(&with_parameter("formant.solo", "release_breath_milli", 0));
    // The power of the change from sample to sample over the power: the
    // breath's high band raises it.
    let airy = |samples: &[f32]| {
        let left: Vec<f64> = samples[2 * 120_000..2 * 140_000]
            .iter()
            .step_by(2)
            .map(|value| f64::from(*value))
            .collect();
        let change: f64 = left
            .windows(2)
            .map(|pair| (pair[1] - pair[0]) * (pair[1] - pair[0]))
            .sum();
        change / left.iter().map(|value| value * value).sum::<f64>()
    };
    assert!(
        airy(&breathing) > 1.3 * airy(&held),
        "{} {}",
        airy(&breathing),
        airy(&held)
    );
}
