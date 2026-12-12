//! S6g: the voices after the author's sixth listening: waves that open
//! their band as they rise and rumble apart left and right (the author
//! heard S6f's as a PSG's noise), a great river that churns slowly, a
//! piano's quicker hammer, and a sawari that is the plucked string's own:
//! the harder the pluck the more it buzzes, and the sympathetic strings
//! ring with the notes that meet them.

mod common;

use common::{onpu, render};
use inku_onpu::voice::sympathetic_match;
use inku_onpu::{Event, Layer, Onpu, Procedural, Synth, VoicesAsset, voices_asset};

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

fn note(at: u64, dur: u64, degree: i16, velocity_milli: u16) -> Event {
    Event {
        at,
        dur,
        degree,
        detune_cents_x100: 0,
        velocity_milli,
    }
}

fn with_parameters(voice: &str, values: &[(&str, i64)]) -> VoicesAsset {
    let mut table = voices_asset().clone();
    let patch = table
        .voices
        .iter_mut()
        .find(|patch| patch.id == voice)
        .unwrap();
    for (name, value) in values {
        patch.params.insert((*name).into(), (*value).into());
    }
    table
}

fn play(value: &Onpu, table: &VoicesAsset, seconds: usize) -> Vec<f32> {
    let mut synth = Synth::with_voices(value, table).unwrap();
    render(&mut synth, seconds * 48_000, 4800)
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

/// The power of the left channel in `[from, to)` frames.
fn power(samples: &[f32], from: usize, to: usize) -> f64 {
    samples[2 * from..2 * to]
        .iter()
        .step_by(2)
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum::<f64>()
        / (to - from) as f64
}

/// A wave's band opens with its swell: while it is still quiet its hiss is
/// darker (crosses zero more slowly) than the same wave's without the
/// opening; at its height the two are alike.
#[test]
fn a_wave_brightens_as_it_rises() {
    let value = alone("noise.surf", vec![note(0, 6 * 48_000, 0, 900)]);
    let quiet = [("low_milli", 0), ("churn_milli", 0)];
    let opening = play(&value, &with_parameters("noise.surf", &quiet), 7);
    let mut flat = quiet.to_vec();
    flat.push(("rise_cents_x100", 0));
    let flat = play(&value, &with_parameters("noise.surf", &flat), 7);
    let early = |out: &[f32]| crossing_rate(out, 4800, 24_000);
    let height = |out: &[f32]| crossing_rate(out, 192_000, 240_000);
    assert!(
        early(&opening) < 0.6 * early(&flat),
        "{} {}",
        early(&opening),
        early(&flat)
    );
    let ratio = height(&opening) / height(&flat);
    assert!((0.85..1.15).contains(&ratio), "{ratio}");
}

/// The correlation of the two channels below about 100 Hz (a one-pole
/// low-pass on each).
fn low_correlation(samples: &[f32]) -> f64 {
    let pole = 1.0 - libm::exp(-std::f64::consts::TAU * 100.0 / 48_000.0);
    let (mut left, mut right) = (0.0, 0.0);
    let (mut both, mut ll, mut rr) = (0.0, 0.0, 0.0);
    for pair in samples.chunks(2) {
        left += pole * (f64::from(pair[0]) - left);
        right += pole * (f64::from(pair[1]) - right);
        both += left * right;
        ll += left * left;
        rr += right * right;
    }
    both / libm::sqrt(ll * rr)
}

/// The wave's rumble below 100 Hz differs left and right (two noises), as
/// its band does; a wave of one noise (no width) is the same on both sides.
#[test]
fn a_wave_rumbles_apart_left_and_right() {
    let value = alone("noise.surf", vec![note(0, 4 * 48_000, 0, 900)]);
    let wide = play(&value, voices_asset(), 4);
    let mut narrow = voices_asset().clone();
    for patch in &mut narrow.voices {
        if patch.id == "noise.surf" {
            patch.width_milli = Some(0);
        }
    }
    let narrow = play(&value, &narrow, 4);
    assert!(
        low_correlation(&wide).abs() < 0.5,
        "{}",
        low_correlation(&wide)
    );
    assert!(
        low_correlation(&narrow) > 0.99,
        "{}",
        low_correlation(&narrow)
    );
}

/// A great river (a procedural layer) churns: its level moves more from
/// half second to half second than the same river's without the churn.
#[test]
fn a_river_churns_slowly() {
    let mut value = alone("noise.river", Vec::new());
    value.layers[0].procedural = Some(Procedural::Noise {
        band_low_hz: 50,
        band_high_hz: 700,
    });
    let spread = |out: &[f32]| {
        let levels: Vec<f64> = (0..20)
            .map(|half| 10.0 * libm::log10(power(out, half * 24_000, (half + 1) * 24_000)))
            .collect();
        let mean = levels.iter().sum::<f64>() / levels.len() as f64;
        libm::sqrt(
            levels
                .iter()
                .map(|level| (level - mean) * (level - mean))
                .sum::<f64>()
                / 20.0,
        )
    };
    let churning = play(&value, voices_asset(), 10);
    let still = play(
        &value,
        &with_parameters("noise.river", &[("churn_milli", 0)]),
        10,
    );
    assert!(
        spread(&churning) > spread(&still) + 0.5,
        "{} {}",
        spread(&churning),
        spread(&still)
    );
}

/// A piano's hammer touches for a tenth of the period, a mallet's for a
/// quarter: the quicker hammer leaves the strike brighter.
#[test]
fn a_piano_hammer_is_quick_and_hard() {
    // S6h: the resonator piano (the table's is an FM piano since).
    let value = alone("keys.soft", vec![note(0, 48_000, 0, 900)]);
    let quick = play(&value, &common::with_modal_piano(), 1);
    let mut table = common::with_modal_piano();
    for patch in &mut table.voices {
        if patch.id == "keys.soft" {
            patch.params.insert("mallet_milli".into(), 250.into());
        }
    }
    let soft = play(&value, &table, 1);
    // The power of the change from sample to sample over the power in the
    // first 20 ms: the upper partials raise it.
    let bright = |out: &[f32]| {
        let left: Vec<f64> = out[..2 * 960]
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
        bright(&quick) > 1.08 * bright(&soft),
        "{} {}",
        bright(&quick),
        bright(&soft)
    );
}

/// The buzz (the sawari string against the same string without its
/// barrier) of a note, over its strength, in `[from, to)` frames.
fn buzz(voice: &str, velocity_milli: u16, from: usize, to: usize) -> f64 {
    let value = alone(voice, vec![note(0, 2 * 48_000, 2, velocity_milli)]);
    let still = [("sympathetic_milli", 0)];
    let buzzing = play(&value, &with_parameters(voice, &still), 2);
    let plain = play(
        &value,
        &with_parameters(voice, &[("sympathetic_milli", 0), ("buzz_milli", 0)]),
        2,
    );
    let difference: Vec<f32> = buzzing.iter().zip(&plain).map(|(a, b)| a - b).collect();
    power(&difference, from, to) / (f64::from(velocity_milli) * f64::from(velocity_milli))
}

/// A harder pluck swings the string wider against the bridge: it buzzes
/// more than a soft one; the buzz dies in the aftersound.
#[test]
fn a_harder_pluck_buzzes_more_and_the_buzz_dies() {
    let voice = "pluck.soft.sawari";
    let hard = buzz(voice, 1000, 2400, 24_000);
    let soft = buzz(voice, 400, 2400, 24_000);
    assert!(hard > 1.5 * soft, "{hard} {soft}");
    let late = buzz(voice, 1000, 48_000, 72_000);
    assert!(late < 0.2 * hard, "{hard} {late}");
}

/// The sympathetic strings (the tonic's and the fifth's) ring with a
/// note whose partials meet theirs, and barely with another.
#[test]
fn the_sympathetic_strings_ring_with_the_tonic_and_the_fifth() {
    assert!(sympathetic_match(440.0, 220.0) > 0.0);
    assert!(sympathetic_match(660.0, 220.0) > 0.0);
    assert!(sympathetic_match(110.0, 220.0) > 0.0);
    assert!((sympathetic_match(466.2, 220.0) - 0.0).abs() < f32::EPSILON);
    assert!((sympathetic_match(440.0, 0.0) - 0.0).abs() < f32::EPSILON);
    let voice = "pluck.soft.sawari";
    // `all_voices`: tonic 440 Hz, steps 0, 100, 500, 700 and 800 cents.
    let ring = |degree: i16| {
        let value = alone(voice, vec![note(0, 24_000, degree, 900)]);
        let with = play(&value, voices_asset(), 2);
        let without = play(
            &value,
            &with_parameters(voice, &[("sympathetic_milli", 0)]),
            2,
        );
        let difference: Vec<f32> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
        power(&difference, 0, 48_000) / power(&without, 0, 48_000)
    };
    let (tonic, fifth, second) = (ring(0), ring(3), ring(1));
    assert!(tonic > 10.0 * second, "{tonic} {second}");
    assert!(fifth > 10.0 * second, "{fifth} {second}");
}
