//! Reading an Onpu into the synthesizer: what it refuses, and the loudness
//! bound it computes (ADOPTION S3a: the loudness comes from the score).

mod common;

use common::{SEAMS, SONGS, WORKS, WORST, onpu, render};
use inku_onpu::loudness::TARGET_RMS;
use inku_onpu::{Synth, SynthStats};

/// Another schema, engine version or voices table is refused with its own
/// code (the Web finds an old cache by these).
#[test]
fn the_synthesizer_refuses_another_schema_engine_or_voices_table() {
    let code = |change: fn(&mut inku_onpu::Onpu)| {
        let mut value = onpu("layers_w01");
        change(&mut value);
        Synth::new(&value).err().map(|error| error.code)
    };
    assert_eq!(code(|_| {}), None);
    assert_eq!(code(|o| o.schema = "inku.onpu.v0".into()), Some("schema"));
    assert_eq!(code(|o| o.engine_version += 1), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 13), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 12), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 11), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 10), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 9), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 8), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 6), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 5), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 4), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 3), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 2), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 1), Some("engine_version"));
    assert_eq!(code(|o| o.engine_version = 0), Some("engine_version"));
    assert_eq!(
        code(|o| o.provenance.voices_asset_sha256 = "0".repeat(64)),
        Some("voices_asset")
    );
}

/// An Onpu outside the limits the synthesizer relies on is refused.
#[test]
fn the_synthesizer_refuses_an_onpu_outside_its_limits() {
    let invalid = |change: fn(&mut inku_onpu::Onpu)| {
        let mut value = onpu("seam_hits");
        change(&mut value);
        Synth::new(&value).err().map(|error| error.code)
    };
    let refused = Some("invalid");
    // The swell must end where it starts (the seam).
    assert_eq!(invalid(|o| o.swell[0].gain_milli = 900), refused);
    assert_eq!(
        invalid(|o| o.layers[2].events[0].at = o.cycle.length_samples),
        refused
    );
    assert_eq!(
        invalid(|o| o.layers[2].voice_id = "no.such.voice".into()),
        refused
    );
    // No layer is louder than 0 dB.
    assert_eq!(invalid(|o| o.layers[2].gain_cdb = 100), refused);
    assert_eq!(invalid(|o| o.cycle.bars += 1), refused);
    // The last key change returns to the tonic.
    assert_eq!(invalid(|o| o.tonic_shifts[1].cents_x100 = 100), refused);
    // S3b: a key change's ramp ends before the next one starts.
    assert_eq!(
        invalid(|o| o.tonic_shifts[0].ramp_samples = 200_000),
        refused
    );
    let s3b = |change: fn(&mut inku_onpu::Onpu)| {
        let mut value = onpu("all_voices");
        change(&mut value);
        Synth::new(&value).err().map(|error| error.code)
    };
    assert_eq!(s3b(|_| {}), None);
    // A notch only lowers, and a layer carries at most eight.
    assert_eq!(s3b(|o| o.layers[0].notches[0].depth_cdb = 100), refused);
    assert_eq!(
        s3b(|o| {
            let notch = o.layers[0].notches[0].clone();
            o.layers[0].notches = vec![notch; 9];
        }),
        refused
    );
    // The tape delay stays within 4 s and a feedback of 0.9.
    assert_eq!(
        s3b(|o| o.space.delay.as_mut().unwrap().feedback_milli = 950),
        refused
    );
    assert_eq!(
        s3b(|o| o.space.delay.as_mut().unwrap().time_samples = 1),
        refused
    );
    // Grains last 2 ms to 1 s.
    assert_eq!(
        s3b(|o| {
            let grain = o
                .layers
                .iter()
                .position(|layer| {
                    matches!(layer.procedural, Some(inku_onpu::Procedural::Grain { .. }))
                })
                .unwrap();
            if let Some(inku_onpu::Procedural::Grain { grain_samples, .. }) =
                &mut o.layers[grain].procedural
            {
                *grain_samples = 10;
            }
        }),
        refused
    );
}

/// T-CLIP-1 with the loudness bound: over a whole turn and the seam into
/// the next, the dry mix never passes the bound read from the score, the
/// soft limiter never bends a sample, and the output stays within ±1. No
/// second is silent (below -60 dBFS): the ground drone sounds throughout,
/// even when notes steal voices (layers_w03 steals hundreds); a song may
/// fall silent, but keeps every voice.
#[test]
fn t_clip_1_the_score_bound_holds_and_the_limiter_stays_out() {
    let names: Vec<&str> = WORKS
        .iter()
        .chain(SEAMS.iter())
        .chain(SONGS.iter())
        .copied()
        .chain([WORST])
        .collect();
    let results: Vec<(&str, f64, SynthStats, u64)> = std::thread::scope(|scope| {
        let handles: Vec<_> = names
            .iter()
            .map(|name| {
                scope.spawn(move || {
                    let mut synth = Synth::new(&onpu(name)).unwrap();
                    let frames = synth.cycle_length() as usize + 12 * 48_000;
                    let pcm = render(&mut synth, frames, 4800);
                    let peak = pcm
                        .iter()
                        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
                    assert_eq!(peak, synth.stats().peak_output, "{name}");
                    let song = SONGS.contains(name);
                    assert!(!song || synth.stats().steals == 0, "{name}");
                    for (second, frames) in pcm.chunks(2 * 48_000).enumerate() {
                        let loudest = frames.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
                        assert!(song || loudest > 1e-3, "{name}: second {second} is silent");
                    }
                    (
                        *name,
                        synth.loudness().dry_bound,
                        synth.stats(),
                        synth.cycle_length(),
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });
    for (name, bound, stats, _) in results {
        assert!(
            f64::from(stats.peak_dry) <= bound * (1.0 + 1e-6),
            "{name}: dry {} above the bound {bound}",
            stats.peak_dry
        );
        // A song's drums and waves are left out of its gain: a few of their
        // tops, far under a millisecond in all, may touch the soft limiter.
        let touched = if SONGS.contains(&name) { 16 } else { 0 };
        assert!(stats.limited_samples <= touched, "{name}");
        assert!(stats.peak_output <= 1.0, "{name}");
        assert!(stats.peak_output > 0.01, "{name} is nearly silent");
    }
}

/// S6a: the master gain comes from the loudness estimate, so the twelve works
/// and their songs sound at one level. Over the steady turn each is within 3 dB of the
/// target RMS (−28 dBFS), and the loudest is within 6 dB of the quietest
/// (they were 11.7 dB apart with the gain set from the bound).
#[test]
fn the_works_sound_at_one_level() {
    let levels: Vec<(&str, f64)> = std::thread::scope(|scope| {
        let handles: Vec<_> = WORKS
            .iter()
            .chain(SONGS.iter())
            .map(|name| {
                scope.spawn(move || {
                    let mut synth = Synth::new(&onpu(name)).unwrap();
                    let length = synth.cycle_length() as usize;
                    let mut turn = vec![0.0_f32; 2 * length];
                    synth.render(&mut turn);
                    synth.render(&mut turn);
                    let power = turn
                        .iter()
                        .map(|&sample| f64::from(sample) * f64::from(sample))
                        .sum::<f64>()
                        / turn.len() as f64;
                    (*name, 10.0 * libm::log10(power))
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });
    let target = 20.0 * libm::log10(TARGET_RMS);
    for (name, level) in &levels {
        assert!((level - target).abs() <= 3.0, "{name}: {level:.1} dBFS");
    }
    let loudest = levels
        .iter()
        .map(|(_, level)| *level)
        .fold(f64::MIN, f64::max);
    let quietest = levels
        .iter()
        .map(|(_, level)| *level)
        .fold(f64::MAX, f64::min);
    assert!(loudest - quietest <= 6.0, "{levels:?}");
}

#[test]
fn coincident_piano_points_count_shared_energy_only_on_the_same_key() {
    let mut score = onpu("layers_w04");
    let mut layer = score
        .layers
        .iter()
        .find(|l| l.voice_id == "keys.soft")
        .unwrap()
        .clone();
    layer.id = 0;
    layer.origin.rule = "motif.points".into();
    let mut note = layer.events[0].clone();
    note.at = layer.window[0] + 100_000;
    note.dur = 24_000;
    layer.events = vec![note.clone(), note];
    score.layers = vec![layer];
    let together = Synth::new(&score).unwrap().loudness().estimated_rms;
    score.layers[0].events[1].degree += 1;
    let apart = Synth::new(&score).unwrap().loudness().estimated_rms;
    assert!(together > apart);
    // Compare with the sum of the two isolated powers. Changing the
    // frequency alone also changes the piano decay and is not a control.
    score.layers[0].events[1].degree -= 1;
    score.layers[0].events[1].at += 48_000;
    let power = |o: &inku_onpu::Onpu| {
        let rms = Synth::new(o).unwrap().loudness().estimated_rms;
        rms * rms
    };
    let repeated = power(&score);
    let second = score.layers[0].events.pop().unwrap();
    let first_power = power(&score);
    score.layers[0].events[0] = second;
    assert!((repeated - first_power - power(&score)).abs() < 1e-12);
}

#[test]
fn overlapping_point_tones_include_additive_unisons_and_excess_room_send() {
    let mut score = onpu("layers_w04");
    let mut layer = score
        .layers
        .iter()
        .find(|l| l.voice_id == "keys.soft")
        .unwrap()
        .clone();
    layer.id = 0;
    layer.origin.rule = "motif.points".into();
    let mut note = layer.events[0].clone();
    note.at = layer.window[0] + 100_000;
    note.dur = 24_000;
    layer.events = vec![note.clone(), note];
    layer.send_milli = 900;
    score.layers = vec![layer];
    let power = |o: &inku_onpu::Onpu| {
        let rms = Synth::new(o).unwrap().loudness().estimated_rms;
        rms * rms
    };
    score.space.reverb_send_milli = 420;
    let wet = power(&score);
    score.space.reverb_send_milli = 0;
    assert!(wet > power(&score));

    // Without overlap the same boosted send needs no unison correction.
    score.layers[0].events[1].at += 48_000;
    let separate = power(&score);
    score.space.reverb_send_milli = 420;
    assert_eq!(power(&score), separate);

    score.layers[0].voice_id = "pad.slow".into();
    score.layers[0].events[1].at -= 48_000;
    score.space.reverb_send_milli = 0;
    let pair = power(&score);
    score.layers[0].events.pop();
    // At identical pitch and onset, doubling amplitude quadruples power.
    assert!((pair - 4.0 * power(&score)).abs() < 1e-12);
}
