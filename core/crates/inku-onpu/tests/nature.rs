//! The nature sounds of a song (`nature::place`).

use inku_onpu::nature::{FIRST_LAYER, MAX_NATURE_LAYERS, Nature, Peak, place};
use inku_onpu::{Onpu, SONG_RULE, Synth};
use serde_json::{Value, json};

const SECOND: u64 = 48_000;

/// A loop of `seconds` with one layer: `notes` are `(at, dur, semitones
/// from 262 Hz, velocity)`.
fn score(voice: &str, seconds: u64, notes: &[(u64, u64, i32, u16)], procedural: Value) -> Onpu {
    let length = seconds * SECOND;
    let events: Vec<Value> = notes
        .iter()
        .map(|&(at, dur, degree, velocity)| {
            json!({ "at": at, "dur": dur, "degree": degree, "detune_cents_x100": 0,
                    "velocity_milli": velocity })
        })
        .collect();
    let role = match &procedural {
        Value::Null => "Melody",
        value if value.get("Shepard").is_some() => "Shepard",
        _ => "Noise",
    };
    let degrees: Vec<i32> = (0..12).map(|step| step * 10_000).collect();
    serde_json::from_value(json!({
        "schema": "inku.onpu.v1", "engine_version": inku_onpu::ONPU_ENGINE_VERSION, "seed": "7",
        "cycle": { "sample_rate": 48_000, "beat_samples": length / 4, "beats_per_bar": 4,
                   "bars": 1, "length_samples": length },
        "tuning": { "scale_id": "trial", "tradition": "trial", "tonic_millihz": 261_626,
                    "degrees_cents_x100": degrees, "pair_beat_millihz": 0 },
        "tonic_shifts": [],
        "space": { "ground": "paper", "absorb_milli": 1000, "tooth_milli": 1000,
                   "reverb_lowpass_milli": 270, "reverb_send_milli": 300,
                   "tooth_noise_cdb": -6200, "delay": null },
        "layers": [{ "id": 0, "origin": { "instruction_index": null, "chunk": null,
                     "rule": SONG_RULE }, "role": role, "voice_id": voice, "cycles_per_loop": 1,
                     "window": [0, length], "window_fade_samples": 0, "gain_cdb": 0,
                     "pan_milli": 200, "events": events, "motion": null,
                     "procedural": procedural }],
        "swell": [],
        "form": { "kind": "trial", "bpm_x100": 8000, "polymeter": null,
                  "technique_weights_milli": [0, 0, 0] },
        "provenance": { "material_digest": "", "score_digest": "", "render_engine_version": "",
                        "mapping_asset_sha256": "", "scales_asset_sha256": "",
                        "rhythms_asset_sha256": "",
                        "voices_asset_sha256": inku_onpu::VOICES_ASSET_SHA256 },
        "diagnostics": []
    }))
    .expect("a score")
}

fn play(synth: &mut Synth, frames: u64) -> Vec<f32> {
    let mut out = vec![0.0_f32; 2 * frames as usize];
    synth.render(&mut out);
    out
}

/// The nature's layers: the same ones for the same seed, others for another,
/// at most sixteen from id 48, within a loop and sixteen notes at once, and
/// the largest wave in the opening.
#[test]
fn nature_keeps_to_its_places() {
    let length = 120 * SECOND;
    let peaks = [20, 61, 97].map(|at| Peak {
        at: at * SECOND,
        length: 4 * SECOND,
        strength_milli: 1000,
    });
    for nature in [Nature::Waves, Nature::Wind, Nature::Stream, Nature::River] {
        for seed in 0..40 {
            let layers = place(nature, seed, length, &peaks, &[]);
            assert_eq!(layers, place(nature, seed, length, &peaks, &[]));
            assert_ne!(layers, place(nature, seed + 1000, length, &peaks, &[]));
            assert!(layers.len() <= MAX_NATURE_LAYERS);
            for (layer, id) in layers.iter().zip(FIRST_LAYER..) {
                assert_eq!(layer.id, id);
                assert!(layer.events.iter().all(|event| event.at < length));
            }
        }
        // It sounds through the loop's end without a voice stolen.
        let mut onpu = score("keys.tine", 120, &[(0, SECOND, 0, 1)], Value::Null);
        onpu.layers.extend(place(nature, 3, length, &peaks, &[]));
        let mut synth = Synth::new(&onpu).unwrap();
        let mut most = 0;
        for _ in 0..1200 {
            let pcm = play(&mut synth, 4800);
            assert!(pcm.iter().all(|sample| sample.is_finite()));
            most = most.max(synth.sounding());
        }
        assert!(most <= 17, "{nature:?}: {most}");
        assert_eq!(synth.stats().steals, 0);
        // The second turn begins as the first went on: no jump at the seam.
        let seam = play(&mut synth, 64);
        assert!(seam.iter().all(|sample| sample.abs() < 0.8));
    }
    let waves = place(Nature::Waves, 9, length, &peaks, &[]);
    let hits: Vec<u64> = waves
        .iter()
        .filter(|layer| layer.voice_id == "noise.wave.thump")
        .flat_map(|layer| layer.events.iter().map(|event| event.at / SECOND))
        .collect();
    // Every opening keeps its large wave, however few the others are.
    assert_eq!(hits, [20, 61, 97]);
    // Where the music is thin a wave is smaller and the small ones are left
    // out; elsewhere, and for the wind, nothing changes.
    let full: Vec<(u64, u64, i32, u16)> =
        (0..120).map(|at| (at * SECOND, SECOND, 0, 800)).collect();
    let mut holed = full.clone();
    holed.retain(|note| !(70..120).contains(&(note.0 / SECOND)));
    let music = |notes: &[_]| score("strings.ensemble", 120, notes, Value::Null).layers;
    let even = place(Nature::Waves, 9, length, &peaks, &music(&full));
    assert_eq!(even, waves);
    let heeding = place(Nature::Waves, 9, length, &peaks, &music(&holed));
    let rises = |layers: &[inku_onpu::Layer]| {
        let rise = layers
            .iter()
            .find(|layer| layer.voice_id == "noise.wave.rise");
        rise.expect("a rise").events.clone()
    };
    assert!(rises(&heeding).len() < rises(&waves).len());
    let at_the_hole = |layers| {
        let strengths = rises(layers).into_iter().filter(|event| {
            let crest = (event.at + event.dur) / SECOND;
            (96..99).contains(&crest)
        });
        strengths.map(|event| event.velocity_milli).max().unwrap()
    };
    assert!(at_the_hole(&heeding) < at_the_hole(&waves));
    assert_eq!(
        place(Nature::Wind, 9, length, &peaks, &[]),
        place(Nature::Wind, 9, length, &peaks, &music(&holed))
    );
}

/// A drum or a wave does not make the tune quieter: the master gain is set
/// from the tune.
#[test]
fn percussion_and_nature_leave_the_music_as_loud() {
    let line: Vec<(u64, u64, i32, u16)> = (0..24)
        .map(|beat| (beat * SECOND, SECOND, [0, 4, 7, 5][beat as usize % 4], 750))
        .collect();
    let alone = score("keys.tine", 24, &line, Value::Null);
    let mut with = alone.clone();
    with.layers.extend(place(
        Nature::Waves,
        5,
        24 * SECOND,
        &[Peak {
            at: 8 * SECOND,
            length: 4 * SECOND,
            strength_milli: 1000,
        }],
        &[],
    ));
    let mut drum = score("drum.great", 24, &[(0, SECOND, 0, 1000)], Value::Null);
    drum.layers[0].id = 1;
    with.layers.append(&mut drum.layers);
    let gain = |onpu: &Onpu| Synth::new(onpu).unwrap().loudness().master_gain;
    assert_eq!(gain(&alone), gain(&with));
    let mut synth = Synth::new(&with).unwrap();
    play(&mut synth, 24 * SECOND);
    assert_eq!(synth.stats().limited_samples, 0);
    assert_eq!(synth.stats().steals, 0);
}
