//! S3b: every voice of the table sounds by its own method within the
//! loudness bound, and the S3b features do what they say (the held drone
//! follows a key change, a reversed attack swells, a notch cuts, a plucked
//! string takes a pitch motion).

mod common;

use common::{onpu, render};
use inku_onpu::{
    Event, Layer, MotionTarget, Onpu, Synth, VoiceAlgorithm, VoicePatch, VoicesAsset, voices_asset,
};
use serde_json::json;

/// `all_voices` with one layer left: `voice`, two notes, no ground.
fn solo(voice: &str) -> Onpu {
    let mut value = onpu("all_voices");
    value.tonic_shifts.clear();
    value.space.delay = None;
    let template = value.layers[2].clone();
    value.layers = vec![Layer {
        id: 0,
        voice_id: voice.into(),
        motion: None,
        reverse_attack: false,
        notches: Vec::new(),
        procedural: None,
        events: vec![event(0, 72_000, 2), event(96_000, 48_000, 4)],
        ..template
    }];
    value
}

fn event(at: u64, dur: u64, degree: i16) -> Event {
    Event {
        at,
        dur,
        degree,
        detune_cents_x100: 0,
        velocity_milli: 900,
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn rms(samples: &[f32]) -> f64 {
    (samples
        .iter()
        .map(|s| f64::from(*s) * f64::from(*s))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt()
}

/// T-TAB-3 (S3b): each voice of the table, played alone, makes sound, stays
/// finite and below its loudness bound, and every one of the ten methods
/// is in the table.
#[test]
fn every_voice_sounds_within_the_bound() {
    let mut methods = std::collections::BTreeSet::new();
    for patch in &voices_asset().voices {
        methods.insert(patch.algorithm);
        let mut synth = Synth::new(&solo(&patch.id)).unwrap();
        let pcm = render(&mut synth, 4 * 48_000, 4800);
        assert!(pcm.iter().all(|s| s.is_finite()), "{}", patch.id);
        assert!(peak(&pcm) > 1e-3, "{} is silent", patch.id);
        let stats = synth.stats();
        assert!(
            f64::from(stats.peak_dry) <= synth.loudness().dry_bound * (1.0 + 1e-6),
            "{}: {} above {}",
            patch.id,
            stats.peak_dry,
            synth.loudness().dry_bound
        );
        assert_eq!(stats.limited_samples, 0, "{}", patch.id);
    }
    assert_eq!(methods.len(), VoiceAlgorithm::ALL.len());
}

/// A one-partial additive voice: its zero crossings give its frequency.
fn sine_table() -> VoicesAsset {
    let mut table = voices_asset().clone();
    table.voices.push(VoicePatch {
        id: "test.sine".into(),
        algorithm: VoiceAlgorithm::Additive,
        params: serde_json::from_value(json!({
            "partials": [[1000, 1000, 0]], "chorus_cents_x100": 0
        }))
        .unwrap(),
        envelope: serde_json::from_value(json!({ "attack_ms": 30, "release_ms": 100 })).unwrap(),
        register_cents: None,
        level_cdb: 0,
        note: "test".into(),
    });
    table
}

fn crossings(samples: &[f32]) -> usize {
    samples
        .chunks(2)
        .map(|frame| frame[0])
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
        .count()
}

/// S2c's ruling 4: a note held through a key change glides with the tonic
/// (a whole tone up: 2^(200/1200) = 1.1225 times as many cycles) and back.
#[test]
fn the_held_drone_follows_the_key_change() {
    let mut value = solo("test.sine");
    value.layers[0].events = vec![event(0, value.cycle.length_samples, 0)];
    value.space.reverb_send_milli = 0;
    value.tonic_shifts = onpu("all_voices").tonic_shifts;
    let mut synth = Synth::with_voices(&value, &sine_table()).unwrap();
    // 0–4 s at the tonic, the glide up at 4 s, back at 9 s.
    let pcm = render(&mut synth, 12 * 48_000, 4800);
    let second = |at: usize| crossings(&pcm[2 * at * 48_000..2 * (at + 1) * 48_000]) as f64;
    let ratio = second(6) / second(2);
    assert!((ratio - 1.1225).abs() < 0.01, "{ratio}");
    assert!((second(11) / second(2) - 1.0).abs() < 0.01);
}

/// `process.scraped`: a reversed attack holds the string and rises to the
/// note's end, where a plain pluck has already died down.
#[test]
fn a_reversed_attack_swells_to_the_end_of_the_note() {
    let level = |reverse: bool| {
        let mut value = solo("pluck.soft");
        value.space.reverb_send_milli = 0;
        value.layers[0].events = vec![event(0, 96_000, 2)];
        value.layers[0].reverse_attack = reverse;
        let pcm = render(&mut Synth::new(&value).unwrap(), 96_000, 4800);
        (rms(&pcm[..2 * 9600]), rms(&pcm[2 * 86_400..]))
    };
    let (plain_head, plain_tail) = level(false);
    let (reversed_head, reversed_tail) = level(true);
    assert!(plain_head > 4.0 * plain_tail);
    assert!(reversed_tail > 4.0 * reversed_head);
}

/// `carve.*`: a notch on the pitch class of a held note cuts it by its depth.
#[test]
fn a_notch_cuts_the_carved_pitch_class() {
    let level = |depth: Option<i16>| {
        let mut value = solo("test.sine");
        value.layers[0].events = vec![event(0, 192_000, 0)];
        value.layers[0].notches = depth
            .map(|depth_cdb| inku_onpu::Notch {
                degree: 5,
                depth_cdb,
            })
            .into_iter()
            .collect();
        value.space.reverb_send_milli = 0;
        let mut synth = Synth::with_voices(&value, &sine_table()).unwrap();
        let gain = f64::from(synth.loudness().master_gain);
        rms(&render(&mut synth, 96_000, 4800)[96_000..]) / gain
    };
    // Degree 5 of a five-step scale is the tonic an octave up: the same class.
    let ratio = level(Some(-1200)) / level(None);
    assert!((ratio - 0.251).abs() < 0.01, "{ratio}");
}

/// S2b's ruling 4: a plucked string takes the layer's pitch motion.
#[test]
fn a_plucked_string_takes_the_pitch_motion() {
    let mut still = solo("pluck.soft");
    still.layers[0].events = vec![event(0, 96_000, 2)];
    let mut moving = still.clone();
    moving.layers[0].motion = onpu("all_voices")
        .layers
        .iter()
        .filter_map(|layer| layer.motion.clone())
        .find(|motion| motion.target == MotionTarget::Pitch);
    assert!(moving.layers[0].motion.is_some());
    let a = render(&mut Synth::new(&still).unwrap(), 96_000, 4800);
    let b = render(&mut Synth::new(&moving).unwrap(), 96_000, 4800);
    assert_ne!(a, b);
}
