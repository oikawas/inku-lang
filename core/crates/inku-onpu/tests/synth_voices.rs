//! S3b: every voice of the table sounds by its own method within the
//! loudness bound, and the S3b features do what they say (the held drone
//! follows a key change, a reversed attack swells, a notch cuts, a plucked
//! string takes a pitch motion), and so do S6b's and S6d's.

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
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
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
            "partials": [[1000, 1000, 0]], "chorus_cents_x100": 0, "shimmer_milli": 0
        }))
        .unwrap(),
        envelope: serde_json::from_value(json!({ "attack_ms": 30, "release_ms": 100 })).unwrap(),
        register_cents: None,
        level_cdb: 0,
        reverb_milli: None,
        width_milli: None,
        register_hz: None,
        gain_cdb: None,
        sway: None,
        apart: false,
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

#[test]
fn the_plucked_strings_keep_their_pitch_with_compensated_smoothing() {
    use inku_onpu::dsp::{Svf, SvfCoefficients};

    for voice in ["pluck.soft", "pluck.bright", "pluck.harp", "pluck.sawari"] {
        for hz in [220.0, 440.0, 880.0, 1500.0, 2000.0] {
            let mut value = solo(voice);
            value.tuning.tonic_millihz = (1000.0 * hz) as u32;
            value.layers[0].events = vec![event(0, 48_000, 0)];
            value.space.reverb_send_milli = 0;
            let pcm = render(&mut Synth::new(&value).unwrap(), 26_400, 4800);
            // Isolate the fundamental so that its harmonics do not add zero crossings.
            let band = SvfCoefficients::new(hz, 8.0);
            let mut filters = [Svf::default(); 3];
            let fundamental = pcm.as_chunks::<2>().0.iter().map(|frame| {
                filters
                    .iter_mut()
                    .fold(frame[0], |sample, f| f.band(&band, sample))
            });
            let mut previous = 0.0;
            let mut upward = Vec::new();
            for (frame, sample) in fundamental.enumerate() {
                if frame >= 10_560 && previous < 0.0 && sample >= 0.0 {
                    upward.push(frame as f64 - 1.0 + f64::from(-previous / (sample - previous)));
                }
                previous = sample;
            }
            assert!(
                upward.len() >= 2,
                "{voice} {hz} Hz: not enough upward crossings"
            );
            let periods = (upward.len() - 1) as f64;
            let duration = upward.last().unwrap() - upward[0];
            let measured = 48_000.0 * periods / duration;
            let cents = 1200.0 * libm::log2(measured / hz);
            println!("{voice} {hz} Hz: {cents:+.3} cents");
            assert!(cents.abs() < 1.0, "{voice} {hz} Hz: {cents:+.3} cents");
        }
    }
}

/// A table whose `voice` has its integer parameter `name` set to `value`.
fn with_parameter(voice: &str, name: &str, value: i64) -> VoicesAsset {
    let mut table = voices_asset().clone();
    let patch = table
        .voices
        .iter_mut()
        .find(|patch| patch.id == voice)
        .unwrap();
    patch.params.insert(name.into(), json!(value));
    table
}

/// The RMS of the first difference over the RMS: high when a sound is bright.
fn brightness(samples: &[f32]) -> f64 {
    let left: Vec<f32> = samples.chunks(2).map(|frame| frame[0]).collect();
    let difference: Vec<f32> = left.windows(2).map(|pair| pair[1] - pair[0]).collect();
    rms(&difference) / rms(&left)
}

#[test]
fn a_formant_brightness_motion_only_darkens_below_neutral() {
    use inku_onpu::{Motion, MotionShape};

    let mut score = solo("formant.solo");
    score.space.reverb_send_milli = 0;
    // Isolate the glottal source from the independent breath noise.
    let table = with_parameter("formant.solo", "breath_milli", 0);
    let render_note = |score: &Onpu| {
        render(
            &mut Synth::with_voices(score, &table).unwrap(),
            48_000,
            4800,
        )
    };
    let neutral = render_note(&score);
    score.layers[0].motion = Some(Motion {
        target: MotionTarget::Brightness,
        shape: MotionShape::Sine,
        depth_milli: 1000,
        depth_cents_x100: 0,
        cycles_per_loop: 1,
        phase_milli: 250,
    });
    assert_eq!(render_note(&score), neutral);
    score.layers[0].motion.as_mut().unwrap().phase_milli = 750;
    let dark = render_note(&score);
    assert!(brightness(&dark[19200..]) < brightness(&neutral[19200..]));
}

/// S6b: a plucked string whose pitch moves scrapes (its slide noise) and
/// stays within its loudness bound; with no motion the scrape is silent.
#[test]
fn a_moving_pluck_scrapes_within_the_bound() {
    let mut moving = solo("pluck.bright");
    moving.space.reverb_send_milli = 0;
    moving.layers[0].events = vec![event(0, 96_000, 2)];
    moving.layers[0].motion = onpu("all_voices")
        .layers
        .iter()
        .filter_map(|layer| layer.motion.clone())
        .find(|motion| motion.target == MotionTarget::Pitch);
    let still = {
        let mut still = moving.clone();
        still.layers[0].motion = None;
        still
    };
    let quiet = with_parameter("pluck.bright", "slide_noise_milli", 0);
    let play = |value: &Onpu, table: &VoicesAsset| {
        let mut synth = Synth::with_voices(value, table).unwrap();
        let pcm = render(&mut synth, 96_000, 4800);
        let stats = synth.stats();
        assert!(f64::from(stats.peak_dry) <= synth.loudness().dry_bound * (1.0 + 1e-6));
        assert_eq!(stats.limited_samples, 0);
        pcm
    };
    // The tail, where the string has died down and the finger still slides.
    let tail = |pcm: &[f32]| rms(&pcm[2 * 72_000..]);
    let scraping = play(&moving, voices_asset());
    let ratio = tail(&scraping) / tail(&play(&moving, &quiet));
    assert!(ratio > 1.5, "{ratio}");
    assert_eq!(play(&still, voices_asset()), play(&still, &quiet));
}

/// S6b: a plucked string starts with its pick's noise: the first 10 ms are
/// brighter than without it.
#[test]
fn a_pluck_starts_with_its_pick_noise() {
    let mut value = solo("pluck.harp");
    value.space.reverb_send_milli = 0;
    value.layers[0].events = vec![event(0, 48_000, 2)];
    let play = |table: &VoicesAsset| {
        let mut synth = Synth::with_voices(&value, table).unwrap();
        let gain = synth.loudness().master_gain;
        let pcm = render(&mut synth, 48_000, 4800);
        pcm.iter().map(|sample| sample / gain).collect::<Vec<f32>>()
    };
    let picked = play(voices_asset());
    let plain = play(&with_parameter("pluck.harp", "pick_noise_milli", 0));
    let noise: Vec<f32> = picked.iter().zip(&plain).map(|(a, b)| a - b).collect();
    // The burst is some 12–20 dB under the string and over within 50 ms.
    let head = rms(&noise[..2 * 480]) / rms(&plain[..2 * 480]);
    let after = rms(&noise[2 * 2400..2 * 4800]) / rms(&plain[2 * 2400..2 * 4800]);
    assert!(head > 0.1, "{head}");
    assert!(after < 0.1 * head, "{after}");
}

/// S6b: the braam's filter bursts open at the attack and closes: its first
/// half second is brighter than its third second.
#[test]
fn the_braam_opens_and_closes() {
    let mut value = solo("braam");
    value.space.reverb_send_milli = 0;
    value.layers[0].events = vec![event(0, 4 * 48_000, -5)];
    let pcm = render(&mut Synth::new(&value).unwrap(), 4 * 48_000, 4800);
    let early = brightness(&pcm[2 * 2400..2 * 24_000]);
    let late = brightness(&pcm[2 * 120_000..2 * 168_000]);
    assert!(early > 1.5 * late, "{early} {late}");
}

/// S6b: a singing voice breathes (noise above its formants) and moves its
/// vowel (the sound changes along the loop where a still vowel's does not).
#[test]
fn a_voice_breathes_and_moves_its_vowel() {
    let mut value = solo("formant.solo");
    value.space.reverb_send_milli = 0;
    // S6d's vibrato, drift, entries and onset breath held still, so only
    // the vowel and the breath move the brightness.
    let steady = |mut table: VoicesAsset, name: &str, value: i64| {
        let patch = table
            .voices
            .iter_mut()
            .find(|patch| patch.id == "formant.solo")
            .unwrap();
        for key in [
            "vibrato_cents_x100",
            "drift_cents_x100",
            "stagger_ms",
            "onset_breath_milli",
        ] {
            patch.params.insert(key.into(), json!(0));
        }
        patch.params.insert(name.into(), json!(value));
        table
    };
    let vowel_cycles = voices_asset()
        .voices
        .iter()
        .find(|patch| patch.id == "formant.solo")
        .unwrap()
        .params["vowel_cycles"]
        .as_i64()
        .unwrap();
    value.layers[0].events = vec![event(0, value.cycle.length_samples - 48_000, 2)];
    let frames = value.cycle.length_samples as usize - 48_000;
    let play = |table: &VoicesAsset| {
        render(
            &mut Synth::with_voices(&value, table).unwrap(),
            frames,
            4800,
        )
    };
    let breathing = play(&steady(
        voices_asset().clone(),
        "vowel_cycles",
        vowel_cycles,
    ));
    let breathless = play(&steady(voices_asset().clone(), "breath_milli", 0));
    let second = |pcm: &[f32], at: usize| brightness(&pcm[2 * at * 48_000..2 * (at + 1) * 48_000]);
    assert!(second(&breathing, 2) > second(&breathless, 2));
    // Five turns of the vowel in the 12-second loop: the brightness of each
    // second moves; a still vowel's stays.
    let spread = |pcm: &[f32]| {
        let values: Vec<f64> = (1..10).map(|at| second(pcm, at)).collect();
        values.iter().cloned().fold(0.0, f64::max) / values.iter().cloned().fold(f64::MAX, f64::min)
    };
    let still = play(&steady(voices_asset().clone(), "vowel_cycles", 0));
    assert!(
        spread(&breathless) > 1.1 * spread(&still) || spread(&breathing) > 1.1 * spread(&still)
    );
}

/// S6d: the strings' vibrato sets in after its delay (450 ms): before it the
/// note is the same as without vibrato to the bit, after it it is not.
#[test]
fn the_strings_vibrato_sets_in_late() {
    let mut value = solo("strings.ensemble");
    value.layers[0].events = vec![event(0, 2 * 48_000, 2)];
    let play = |table: &VoicesAsset| {
        render(
            &mut Synth::with_voices(&value, table).unwrap(),
            96_000,
            4800,
        )
    };
    let singing = play(voices_asset());
    let flat = play(&with_parameter("strings.ensemble", "vibrato_cents_x100", 0));
    let early = 2 * 20_000;
    assert_eq!(singing[..early], flat[..early]);
    let late = 2 * 40_000..2 * 96_000;
    let difference: Vec<f32> = singing[late.clone()]
        .iter()
        .zip(&flat[late.clone()])
        .map(|(a, b)| a - b)
        .collect();
    assert!(rms(&difference) > 0.05 * rms(&flat[late]));
}

/// S6d: a choir's singers enter one after another (`stagger_ms`): its first
/// 60 ms are softer than when they all enter at once, and once all have
/// entered the two are about as loud.
#[test]
fn the_singers_enter_one_after_another() {
    let mut value = solo("formant.choir");
    value.space.reverb_send_milli = 0;
    value.layers[0].events = vec![event(0, 2 * 48_000, 2)];
    let play = |table: &VoicesAsset| {
        render(
            &mut Synth::with_voices(&value, table).unwrap(),
            96_000,
            4800,
        )
    };
    let staggered = play(voices_asset());
    let together = play(&with_parameter("formant.choir", "stagger_ms", 0));
    let head = 2 * 1200..2 * 2880;
    let ratio = rms(&staggered[head.clone()]) / rms(&together[head]);
    assert!(ratio < 0.7, "{ratio}");
    let held = 2 * 48_000..2 * 96_000;
    let ratio = rms(&staggered[held.clone()]) / rms(&together[held]);
    assert!((0.8..1.25).contains(&ratio), "{ratio}");
}

/// The table with a voice's width set (`None` for none).
fn with_width(voice: &str, width: Option<u32>) -> VoicesAsset {
    let mut table = voices_asset().clone();
    for patch in &mut table.voices {
        if patch.id == voice {
            patch.width_milli = width;
        }
    }
    table
}

fn channel_power(samples: &[f32], channel: usize) -> f64 {
    samples
        .iter()
        .skip(channel)
        .step_by(2)
        .map(|&sample| f64::from(sample) * f64::from(sample))
        .sum::<f64>()
}

/// S6e: a wide voice (strings, a choir, a pad, nature) sounds otherwise on
/// the left and the right, with the power of the narrow voice and within
/// the bound; a wide noise layer's two sides are two streams.
#[test]
fn a_wide_voice_sounds_apart_left_and_right() {
    for voice in ["strings.ensemble", "formant.choir", "pad.slow"] {
        let mut value = solo(voice);
        value.space.reverb_send_milli = 0;
        value.layers[0].events = vec![event(0, 3 * 48_000, 2)];
        value.layers[0].pan_milli = 0;
        // Before the master gain (the estimate counts the width's lean).
        let play = |table: &VoicesAsset| {
            let mut synth = Synth::with_voices(&value, table).unwrap();
            let out = render(&mut synth, 4 * 48_000, 4800);
            let (bound, peak) = (synth.loudness().dry_bound, synth.stats().peak_dry);
            assert!(f64::from(peak) <= bound, "{voice}: {peak} > {bound}");
            let master = synth.loudness().master_gain;
            out.iter()
                .map(|sample| sample / master)
                .collect::<Vec<f32>>()
        };
        let wide = play(voices_asset());
        let narrow = play(&with_width(voice, None));
        let difference: f64 = wide
            .chunks(2)
            .map(|frame| {
                let side = f64::from(frame[0] - frame[1]);
                side * side
            })
            .sum();
        let narrow_difference: f64 = narrow
            .chunks(2)
            .map(|frame| {
                let side = f64::from(frame[0] - frame[1]);
                side * side
            })
            .sum();
        let power = |samples: &[f32]| channel_power(samples, 0) + channel_power(samples, 1);
        assert!(narrow_difference < 1e-9 * power(&narrow), "{voice}");
        assert!(difference > 0.1 * power(&wide), "{voice}: {difference}");
        let ratio = power(&wide) / power(&narrow);
        assert!((0.7..1.4).contains(&ratio), "{voice}: {ratio}");
    }
    // The wind's two channels are two noises; the stream's band too, its
    // rumble and bubbles in the middle (S6f), so they agree more.
    for (voice, most) in [("noise.wind", 0.2), ("noise.stream", 0.8)] {
        let mut value = onpu("all_voices");
        value.space.reverb_send_milli = 0;
        value
            .layers
            .retain(|layer| layer.origin.rule == "ground.nature" && layer.voice_id == voice);
        let out = render(&mut Synth::new(&value).unwrap(), 2 * 48_000, 4800);
        let (left, right): (Vec<f64>, Vec<f64>) = out
            .chunks(2)
            .map(|frame| (f64::from(frame[0]), f64::from(frame[1])))
            .unzip();
        let dot: f64 = left.iter().zip(&right).map(|(a, b)| a * b).sum();
        let norm = (left.iter().map(|a| a * a).sum::<f64>()
            * right.iter().map(|b| b * b).sum::<f64>())
        .sqrt();
        assert!((dot / norm).abs() < most, "{voice}: {}", dot / norm);
    }
}

/// The period (samples) where the autocorrelation of a stretch of the left
/// channel peaks, between `low` and `high` samples.
fn period(samples: &[f32], from: usize, frames: usize, low: usize, high: usize) -> usize {
    let left: Vec<f32> = samples.iter().step_by(2).copied().collect();
    let stretch = &left[from..from + frames];
    (low..high)
        .max_by(|&a, &b| {
            let correlate = |lag: usize| -> f64 {
                stretch[..frames - lag]
                    .iter()
                    .zip(&stretch[lag..])
                    .map(|(x, y)| f64::from(*x) * f64::from(*y))
                    .sum::<f64>()
                    / (frames - lag) as f64
            };
            correlate(a).total_cmp(&correlate(b))
        })
        .unwrap()
}

/// S6e: a sung note that follows another of its layer within 0.3 s slides
/// in from that note's pitch (a fifth above here) and settles on its own.
#[test]
fn a_sung_note_slides_from_the_note_before() {
    let mut value = solo("formant.solo");
    value.space.reverb_send_milli = 0;
    // The tonic is 400 Hz; twelve degrees an octave: degree 7 is a fifth.
    value.tuning.degrees_cents_x100 = (0..12).map(|step| step * 10_000).collect();
    value.tuning.tonic_millihz = 200_000;
    // S6f: the second note held past the first's release (2 s).
    value.layers[0].events = vec![event(0, 48_000, 7), event(52_800, 120_000, 0)];
    let out = render(&mut Synth::new(&value).unwrap(), 4 * 48_000, 4800);
    let onset = period(&out, 52_800 + 240, 1440, 100, 360);
    let settled = period(&out, 150_000, 1440, 100, 360);
    assert!((230..250).contains(&settled), "{settled}");
    assert!(onset * 10 < settled * 9, "{onset} {settled}");
}

/// S6e: a ducking layer (nature) sinks while another layer's window is open
/// (by half its depth for one layer), and comes back where it closes.
#[test]
fn a_ducking_layer_sinks_while_the_others_sound() {
    let mut value = onpu("all_voices");
    value.space.reverb_send_milli = 0;
    value.tonic_shifts.clear();
    value.space.delay = None;
    let length = value.cycle.length_samples;
    let mut nature = value
        .layers
        .iter()
        .find(|layer| layer.origin.rule == "ground.nature")
        .unwrap()
        .clone();
    nature.duck_milli = 1000;
    nature.motion = None;
    let mut other = solo("pluck.soft").layers[0].clone();
    other.id = 1;
    other.gain_cdb = -12_000;
    other.window = [length / 2, length];
    other.window_fade_samples = 0;
    value.layers = vec![nature, other];
    let out = render(&mut Synth::new(&value).unwrap(), length as usize, 4800);
    let half = length as usize;
    let quiet = rms(&out[2 * 24_000..half - 2 * 24_000]);
    let ducked = rms(&out[half + 2 * 24_000..2 * length as usize - 2 * 24_000]);
    let sink = 20.0 * libm::log10(ducked / quiet);
    assert!((-7.5..-4.5).contains(&sink), "{sink}");
}
