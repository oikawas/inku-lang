//! S3b's voice assignment, after the author's first listening (S5: "the
//! tones sound like sine waves only", "white noise and sine waves tire the
//! ear"): over the twelve frozen materials, no figure is played by a voice
//! slow to rise, held pads are bowed strings, the paper grain is low,
//! coloured noise, and no layer of notes stays silent in its window.

use inku_onpu::{LayerRole, Procedural, VoiceAlgorithm, voices_asset};
use inku_onpu_compose::{OnpuMaterial, mapping_asset, onpu_from_material};

const MATERIALS: [&str; 12] = [
    include_str!("fixtures/materials/w01.json"),
    include_str!("fixtures/materials/w02.json"),
    include_str!("fixtures/materials/w03.json"),
    include_str!("fixtures/materials/w04.json"),
    include_str!("fixtures/materials/w05.json"),
    include_str!("fixtures/materials/w06.json"),
    include_str!("fixtures/materials/w07.json"),
    include_str!("fixtures/materials/w08.json"),
    include_str!("fixtures/materials/w09.json"),
    include_str!("fixtures/materials/w10.json"),
    include_str!("fixtures/materials/w11.json"),
    include_str!("fixtures/materials/w12.json"),
];

#[test]
fn figures_take_quick_voices_and_the_ground_is_soft() {
    let mapping = mapping_asset();
    let slow: Vec<&String> = mapping.quick_voice.keys().collect();
    assert!(!slow.is_empty());
    // Every quick voice is in the voices table.
    for voice in mapping.quick_voice.values() {
        assert!(voices_asset().voices.iter().any(|patch| &patch.id == voice));
    }
    let mut held_strings = 0;
    for text in MATERIALS {
        let material: OnpuMaterial = serde_json::from_str(text).unwrap();
        let onpu = onpu_from_material(&material).unwrap();
        let length = onpu.cycle.length_samples;
        for layer in &onpu.layers {
            // Every layer of notes sounds in its window (the parent's ruling 3:
            // w08's held pad had no note starting inside it).
            if layer.role != LayerRole::Rest && layer.procedural.is_none() {
                let [enter, leave] = layer.window;
                let span = (leave + length - enter) % length;
                assert!(
                    span == 0
                        || layer
                            .events
                            .iter()
                            .any(|event| (event.at + length - enter) % length < span),
                    "{} never sounds",
                    layer.origin.rule
                );
            }
            if matches!(layer.role, LayerRole::Ostinato | LayerRole::Pulse) {
                assert!(
                    !slow.contains(&&layer.voice_id),
                    "{}: {}",
                    layer.origin.rule,
                    layer.voice_id
                );
            }
            if layer.origin.rule == "form.min_layers.sustain" && layer.voice_id == "strings.soft" {
                held_strings += 1;
            }
            if layer.origin.rule == "ground.tooth" {
                let Some(Procedural::Noise { band_high_hz, .. }) = layer.procedural else {
                    panic!("the paper grain is a noise layer");
                };
                assert!(band_high_hz <= 3000);
                let voice = voices_asset()
                    .voices
                    .iter()
                    .find(|patch| patch.id == layer.voice_id)
                    .unwrap();
                assert_eq!(voice.algorithm, VoiceAlgorithm::Noise);
                assert_ne!(voice.params["color"], "white");
                assert!(layer.gain_cdb <= -5400);
            }
        }
    }
    // The held pads of form.min_layers (w01, w05, w06, w08, w09).
    assert_eq!(held_strings, 5);
}
