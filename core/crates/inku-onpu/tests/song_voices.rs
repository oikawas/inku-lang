//! The voices made for songs, and the voices as a song plays them: every other
//! Onpu sounds as it did before they came, and the new ones keep their
//! promises.

use inku_onpu::{Onpu, SONG_RULE, Synth, VoiceAlgorithm, song_voices, voices_asset};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SECOND: u64 = 48_000;
/// How many voices the table had before the songs' voices were added after
/// them.
const EARLIER: usize = 57;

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

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Every sample of every earlier voice, in an Onpu that is no song, is what it
/// was before the songs' voices came (the digest is the synthesizer's before
/// them).
#[test]
fn the_earlier_voices_have_not_changed() {
    let mut all = Sha256::new();
    for voice in &voices_asset().voices[..EARLIER] {
        let procedural = match voice.algorithm {
            VoiceAlgorithm::Shepard => json!({ "Shepard": { "rising": true, "octaves": 6,
                "cycles_per_loop": 1, "center_octave_x100": 200, "base_millihz": 100_000 } }),
            VoiceAlgorithm::Noise => {
                json!({ "Noise": { "band_low_hz": 200, "band_high_hz": 1800 } })
            }
            _ => Value::Null,
        };
        let line = [
            (0, 40_000, 0, 700),
            (40_000, 30_000, 4, 900),
            (71_000, 20_000, -9, 500),
            (100_000, 60_000, 16, 1000),
        ];
        let mut scores = vec![score(&voice.id, 4, &line, Value::Null)];
        if !procedural.is_null() {
            scores.push(score(&voice.id, 4, &[], procedural));
        }
        let mut played = 0;
        for mut onpu in scores {
            onpu.layers[0].origin.rule = "trial".into();
            // A Shepard voice takes no notes and some noises no ground.
            let Ok(mut synth) = Synth::with_voices(&onpu, voices_asset()) else {
                continue;
            };
            for sample in play(&mut synth, 4 * SECOND) {
                all.update(sample.to_le_bytes());
            }
            played += 1;
        }
        assert!(played > 0, "{}", voice.id);
    }
    assert_eq!(
        hex(&all.finalize()),
        "3c06f1fb87d8b1219c6101e0fdf4a10107a6ea10584417a9aa464fd1e329496f"
    );
}

/// A song's table is the shared one with its changes, and only an Onpu with a
/// layer of the song's rule plays with it.
#[test]
fn only_a_song_plays_with_the_tuned_voices() {
    let (shared, table) = (voices_asset(), song_voices());
    assert_eq!(shared.tuned.len(), 32);
    for (one, other) in shared.voices.iter().zip(&table.voices) {
        other.validate().unwrap();
        let mut plain = other.clone();
        if let Some(tuned) = shared.tuned.iter().find(|tuned| tuned.id == one.id) {
            assert_ne!(one, other);
            assert_eq!(tuned.gain_cdb, other.gain_cdb);
            (plain.gain_cdb, plain.apart) = (one.gain_cdb, one.apart);
            plain.envelope.legato_ms = one.envelope.legato_ms;
        }
        assert_eq!(*one, plain);
    }
    let song = score("strings.low", 4, &[(0, SECOND, -12, 800)], Value::Null);
    let mut other = song.clone();
    other.layers[0].origin.rule = "trial".into();
    let pcm = |mut synth: Synth| play(&mut synth, SECOND);
    let table_pcm = |onpu: &Onpu, table| pcm(Synth::with_voices(onpu, table).unwrap());
    assert!(pcm(Synth::new(&song).unwrap()) == table_pcm(&song, table));
    assert!(pcm(Synth::new(&other).unwrap()) == table_pcm(&other, shared));
}

/// A sung note is let go quickly when the next one follows and slowly at the
/// end of the line.
#[test]
fn a_line_is_linked_and_its_end_floats() {
    // The voice itself, without the hall that rings on after it.
    let mut dry = song_voices().clone();
    for voice in &mut dry.voices {
        if voice.id == "formant.lead.a" {
            voice.params.insert("hall_milli".into(), 0.into());
        }
    }
    let after = |notes: &[(u64, u64, i32, u16)], from: u64| {
        let mut onpu = score("formant.lead.a", 12, notes, Value::Null);
        onpu.space.reverb_send_milli = 0;
        let mut synth = Synth::with_voices(&onpu, &dry).unwrap();
        let master = synth.loudness().master_gain;
        let pcm = play(&mut synth, 12 * SECOND);
        let at = 2 * (from + SECOND / 2) as usize;
        (pcm[at..at + 24_000]
            .iter()
            .map(|sample| f64::from(sample / master))
            .map(|sample| sample * sample)
            .sum::<f64>()
            / 24_000.0)
            .sqrt()
    };
    // The same note, half a second after its end: alone, and with a next
    // note too soft to hear.
    let end = 2 * SECOND;
    let floats = after(&[(0, end, 0, 800)], end);
    let linked = after(&[(0, end, 0, 800), (end, 4 * SECOND, 5, 1)], end);
    assert!(floats > 5.0 * linked, "{floats} {linked}");
}

/// The choir's hall and crowd are the leading choirs' alone: another voice
/// beside one sounds as it does without.
#[test]
fn the_hall_is_the_choirs_own() {
    let keys = score("keys.tine", 8, &[(0, SECOND, 0, 800)], Value::Null);
    let mut both = keys.clone();
    let mut choir = score(
        "formant.lead.a",
        8,
        &[(4 * SECOND, SECOND, 0, 1)],
        Value::Null,
    );
    choir.layers[0].id = 1;
    both.layers.append(&mut choir.layers);
    let render = |onpu: &Onpu| {
        let mut synth = Synth::new(onpu).unwrap();
        let master = synth.loudness().master_gain;
        let pcm = play(&mut synth, 4 * SECOND);
        pcm.iter().map(|sample| sample / master).collect::<Vec<_>>()
    };
    for (one, other) in render(&keys).iter().zip(render(&both)) {
        assert!((one - other).abs() < 1e-5, "{one} {other}");
    }
}
