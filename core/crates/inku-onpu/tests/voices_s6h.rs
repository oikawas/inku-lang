//! S6h: the voices after the author's seventh listening: a wave that breaks
//! into many small hits of water thinning into foam, the sea's ground
//! swelling with many far waves apart left and right, and an FM piano
//! (the author: "not a classical piano, an FM piano") whose strike brightens
//! with the touch, rings like a bell at first, and lasts longer low.

mod common;

use common::{onpu, render};
use inku_onpu::voice::{CRASH_HIT_DECAY, CRASH_HIT_S, Crash, FmPiano};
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

/// One channel (0 left, 1 right) of `[from, to)` frames.
fn channel(samples: &[f32], side: usize, from: usize, to: usize) -> Vec<f64> {
    samples[2 * from..2 * to]
        .iter()
        .skip(side)
        .step_by(2)
        .map(|value| f64::from(*value))
        .collect()
}

fn power(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum::<f64>() / values.len() as f64
}

/// The fourth moment over the square of the second: 3 for a smooth noise,
/// more when it comes in hits.
fn kurtosis(values: &[f64]) -> f64 {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let count = values.len() as f64;
    let second = values
        .iter()
        .map(|value| (value - mean) * (value - mean))
        .sum::<f64>()
        / count;
    let fourth = values
        .iter()
        .map(|value| {
            let square = (value - mean) * (value - mean);
            square * square
        })
        .sum::<f64>()
        / count;
    fourth / (second * second)
}

/// The hits' decay is the time constant's, and their chance falls from the
/// break's density towards the foam's while the scale (the level of the
/// dense crash at 1) grows as `1/√m`.
#[test]
fn a_breaking_wave_thins_from_a_crash_into_foam() {
    let expected = libm::exp(-1.0 / (CRASH_HIT_S * 48_000.0)) as f32;
    assert!((CRASH_HIT_DECAY - expected).abs() < 1e-6);
    let crash = Crash {
        peak: 1500.0,
        tau_s: 0.35,
        floor: 60.0,
    };
    let (first, scale) = crash.at(0.0);
    assert!((f64::from(first) - 1500.0 / 48_000.0).abs() < 1e-6);
    assert!((f64::from(scale) * 0.5 * 1500.0 * CRASH_HIT_S - 1.0).abs() < 1e-3);
    let (late, late_scale) = crash.at(3.0);
    assert!((f64::from(late) - 60.0 / 48_000.0).abs() < 1e-4);
    assert!(late_scale > 4.0 * scale);
}

/// A breaking wave comes in hits: its foam (0.6 to 1.5 s after the break)
/// is far more hit-like than the same wave's without the hits, and quieter
/// than its crash.
#[test]
fn a_breaking_wave_comes_in_hits() {
    let value = alone("noise.foam", vec![note(0, 2 * 48_000, 0, 900)]);
    let quiet = [("low_milli", 0)];
    let hits = play(&value, &with_parameters("noise.foam", &quiet), 2);
    let mut smooth = quiet.to_vec();
    smooth.push(("hits_per_s", 0));
    let smooth = play(&value, &with_parameters("noise.foam", &smooth), 2);
    let foam = |out: &[f32]| kurtosis(&channel(out, 0, 28_800, 72_000));
    assert!(
        foam(&hits) > 2.0 * foam(&smooth),
        "{} {}",
        foam(&hits),
        foam(&smooth)
    );
    let crash = power(&channel(&hits, 0, 2400, 9600));
    let later = power(&channel(&hits, 0, 48_000, 72_000));
    assert!(later < 0.25 * crash, "{later} {crash}");
}

/// A breaking wave keeps some low water impact and darkens as its crest
/// collapses into foam.
#[test]
fn a_breaking_wave_darkens_and_carries_low_weight() {
    let value = alone("noise.foam", vec![note(0, 2 * 48_000, 0, 900)]);
    let out = play(&value, voices_asset(), 3);
    let early = bright(&out, 4800, 24_000);
    let late = bright(&out, 72_000, 120_000);
    assert!(late < 0.65 * early, "{early} {late}");
    let rumble = |level| with_parameters("noise.foam", &[("low_milli", level)]);
    let old = play(&value, &rumble(850), 3);
    let off = play(&value, &rumble(0), 3);
    // The former heavy impact put most power below 300 Hz. Keep a
    // substantial share, but no longer let the low end dominate.
    assert!(low_share(&old, 4800, 96_000) > 0.5);
    let share = low_share(&out, 4800, 96_000);
    assert!((0.4..0.5).contains(&share), "low share {share}");
    // Keep the first 200 ms heavier than a crash with no rumble, then
    // cut at least 20 percentage points from the old foam (0.2–1.4 s).
    assert!(low_share(&out, 0, 9600) > low_share(&off, 0, 9600) + 0.05);
    assert!(low_share(&out, 9600, 67_200) < low_share(&old, 9600, 67_200) - 0.2);
}

/// Left channel power through a one-pole low-pass at 300 Hz, as a
/// fraction of its full-band power (independent of master gain).
fn low_share(out: &[f32], from: usize, to: usize) -> f64 {
    let left = channel(out, 0, from, to);
    let pole = 1.0 - libm::exp(-std::f64::consts::TAU * 300.0 / 48_000.0);
    let mut low = 0.0;
    let (mut below, mut all) = (0.0, 0.0);
    for value in left {
        low += pole * (value - low);
        below += low * low;
        all += value * value;
    }
    below / all
}

/// The sea's ground (a procedural layer) swells apart left and right and
/// never stops: the difference of the sides' half-second levels moves more
/// than without the swells, and no half second is far below the loudest.
#[test]
fn the_sea_swells_apart_and_never_stops() {
    let mut value = alone("noise.waves", Vec::new());
    value.layers[0].procedural = Some(Procedural::Noise {
        band_low_hz: 80,
        band_high_hz: 700,
    });
    let levels = |out: &[f32], side: usize| -> Vec<f64> {
        (0..24)
            .map(|half| {
                10.0 * libm::log10(power(&channel(
                    out,
                    side,
                    half * 24_000,
                    (half + 1) * 24_000,
                )))
            })
            .collect()
    };
    let apart = |out: &[f32]| {
        let (left, right) = (levels(out, 0), levels(out, 1));
        let difference: Vec<f64> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
        let mean = difference.iter().sum::<f64>() / difference.len() as f64;
        libm::sqrt(
            difference
                .iter()
                .map(|value| (value - mean) * (value - mean))
                .sum::<f64>()
                / difference.len() as f64,
        )
    };
    let swelling = play(&value, voices_asset(), 12);
    let still = play(
        &value,
        &with_parameters("noise.waves", &[("swells", 0)]),
        12,
    );
    assert!(
        apart(&swelling) > apart(&still) + 0.5,
        "{} {}",
        apart(&swelling),
        apart(&still)
    );
    let left = levels(&swelling, 0);
    let loudest = left.iter().fold(f64::MIN, |a, b| a.max(*b));
    let quietest = left.iter().fold(f64::MAX, |a, b| a.min(*b));
    assert!(loudest - quietest < 15.0, "{loudest} {quietest}");
}

/// The brightness of `[from, to)` frames: the power of the change from
/// sample to sample over the power (the upper partials raise it).
fn bright(out: &[f32], from: usize, to: usize) -> f64 {
    let left = channel(out, 0, from, to);
    let change: f64 = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) * (pair[1] - pair[0]))
        .sum();
    change / left.iter().map(|value| value * value).sum::<f64>()
}

#[test]
fn only_the_fm_piano_body_grows_in_the_low_register() {
    use inku_onpu::voice::{Engine, PreparedVoice};

    let patch = voices_asset()
        .voices
        .iter()
        .find(|patch| patch.id == "keys.soft")
        .unwrap();
    let Engine::Fm {
        piano: Some(piano), ..
    } = PreparedVoice::from_patch(patch).unwrap().engine
    else {
        panic!("expected an FM piano");
    };
    for velocity in [0.3, 1.0] {
        let touch = piano.touched(velocity);
        let bell = piano.bell * touch;
        for (hz, gain) in [
            (110.0, 1.26),
            (220.0, 1.26),
            (410.0, 1.13),
            (600.0, 1.0),
            (880.0, 1.0),
        ] {
            let [body, strike] = piano.amplitudes(hz, touch);
            assert_eq!(strike, bell);
            assert!((body - (1.0 - bell) * gain).abs() < 1e-12);
        }
    }
}

/// The FM piano's strike is brighter for a harder touch, and brighter than
/// its aftersound (the bell and the deep index die away).
#[test]
fn an_fm_piano_strikes_brighter_the_harder_it_is_touched() {
    let hard = play(
        &alone("keys.soft", vec![note(0, 48_000, 7, 1000)]),
        voices_asset(),
        1,
    );
    let soft = play(
        &alone("keys.soft", vec![note(0, 48_000, 7, 300)]),
        voices_asset(),
        1,
    );
    let strike = |out: &[f32]| bright(out, 0, 2400);
    assert!(
        strike(&hard) > 1.3 * strike(&soft),
        "{} {}",
        strike(&hard),
        strike(&soft)
    );
    let after = bright(&hard, 24_000, 33_600);
    assert!(strike(&hard) > 1.5 * after, "{} {after}", strike(&hard));
}

/// A low note of the FM piano rings longer than a high one: the share of
/// its power left a second after the strike is larger.
#[test]
fn an_fm_piano_rings_longer_low() {
    assert!(FmPiano::sustain(110.0) > 1.5 && FmPiano::sustain(1000.0) < 0.5);
    let left = |degree: i16| {
        let out = play(
            &alone("keys.soft", vec![note(0, 96_000, degree, 800)]),
            voices_asset(),
            2,
        );
        let strike = power(&channel(&out, 0, 0, 4800));
        power(&channel(&out, 0, 48_000, 52_800)) / strike
    };
    let (low, high) = (left(-7), left(14));
    assert!(low > 2.0 * high, "{low} {high}");
}

/// The 80s FM piano has a curved damper release (dropping below a linear
/// quarter-power midpoint so chords stay clear) and carries a lush stereo
/// reverb tail past the dry release.
#[test]
fn an_fm_piano_releases_cleanly_into_stereo_reverb() {
    let mut dry_score = alone("keys.soft", vec![note(0, 24_000, 7, 900)]);
    let dry = play(&dry_score, voices_asset(), 2);
    // At note-off (0.5 s) vs halfway through the 650 ms release (0.825 s):
    // a curved (quadratic) release has <= 1/16 (-12 dB) of the release-start power,
    // much cleaner than a linear release's 1/4 (-6 dB).
    let at_release = power(&channel(&dry, 0, 21_600, 24_000));
    let mid_release = power(&channel(&dry, 0, 38_400, 40_800));
    assert!(
        mid_release < 0.12 * at_release,
        "{mid_release} {at_release}"
    );
    // With room reverb active, a clear stereo tail rings past the dry release (1.2–1.8 s).
    dry_score.space.reverb_send_milli = 300;
    let wet = play(&dry_score, voices_asset(), 2);
    let dry_tail = power(&channel(&dry, 0, 57_600, 86_400));
    let wet_tail = power(&channel(&wet, 0, 57_600, 86_400));
    assert!(
        wet_tail > 10.0 * dry_tail.max(1e-12),
        "{wet_tail} {dry_tail}"
    );
    // Stereo difference is present in the reverb tail.
    let left = channel(&wet, 0, 57_600, 86_400);
    let right = channel(&wet, 1, 57_600, 86_400);
    let diff: Vec<f64> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    assert!(power(&diff) > 0.1 * wet_tail);
}

/// The shō and Shepard voices are mild and warm: shō's rounded vowel o
/// formants, chest resonance, and gentler breath produce far less harsh
/// high-frequency brightness than the earlier shrill vowel i settings.
#[test]
fn the_sho_is_mild_and_warm() {
    let value = alone("sho", vec![note(0, 3 * 48_000, 5, 800)]);
    let mild = play(&value, voices_asset(), 3);
    let mut shrill_table = voices_asset().clone();
    let patch = shrill_table
        .voices
        .iter_mut()
        .find(|p| p.id == "sho")
        .unwrap();
    patch.params.insert("vowel".into(), "i".into());
    patch.params.insert("vowel_to".into(), "i".into());
    patch
        .params
        .insert("formant_scale_milli".into(), 1150.into());
    patch.params.insert("chest_milli".into(), 0.into());
    patch.params.insert("breath_milli".into(), 200.into());
    patch
        .params
        .insert("onset_breath_milli".into(), 2500.into());
    let shrill = play(&value, &shrill_table, 3);
    assert!(
        bright(&mild, 24_000, 120_000) < 0.7 * bright(&shrill, 24_000, 120_000),
        "{} {}",
        bright(&mild, 24_000, 120_000),
        bright(&shrill, 24_000, 120_000)
    );
}
