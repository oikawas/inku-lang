//! S6g (the author's sixth listening): a great river apart from the stream
//! for broad works, and the sawari on the main melody's own plucked string
//! (no layer of its own).

use inku_onpu::{Event, Layer, LayerOrigin, LayerRole};
use inku_onpu_compose::compose::{SAWARI_LIFT_CDB, SAWARI_SUFFIX, sawari_main};
use inku_onpu_compose::focus::MAIN_SEND_MILLI;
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

fn nature(material: &OnpuMaterial) -> String {
    onpu_from_material(material)
        .unwrap()
        .layers
        .iter()
        .find(|layer| layer.origin.rule == "ground.nature")
        .map(|layer| layer.voice_id.clone())
        .unwrap()
}

/// A work drawn for the stream (or the rain) is a great river when its
/// canvas is broad (at least half again as wide as high) or its background
/// deep (black, blue or purple); the other kinds stay. The canvas does not
/// move the draw, so a square and a broad canvas of one work differ only
/// there.
#[test]
fn a_broad_work_has_a_great_river() {
    let broad = mapping_asset().nature.kinds["stream"]
        .broad
        .clone()
        .unwrap();
    assert_eq!(broad.kind.voice_id, "noise.river");
    let mut streams = 0;
    for text in MATERIALS {
        let mut material: OnpuMaterial = serde_json::from_str(text).unwrap();
        material.canvas_ratio = [1, 1];
        let square = nature(&material);
        material.canvas_ratio = [2, 1];
        let wide = nature(&material);
        let deep = broad
            .when
            .contains(&format!("background.{}", material.background));
        match square.as_str() {
            "noise.stream" => {
                assert!(!deep, "{}", material.background);
                streams += 1;
                assert_eq!(wide, "noise.river");
            }
            "noise.river" => {
                assert!(deep, "{}", material.background);
                assert_eq!(wide, "noise.river");
            }
            _ => assert_eq!(wide, square),
        }
    }
    assert!(streams > 0);
}

fn plucked(voice: &str, send_milli: u16) -> Layer {
    Layer {
        id: 3,
        origin: LayerOrigin {
            instruction_index: Some(0),
            chunk: None,
            rule: "motif.sustain".into(),
        },
        role: LayerRole::Melody,
        voice_id: voice.into(),
        cycles_per_loop: 1,
        window: [0, 96_000],
        window_fade_samples: 0,
        gain_cdb: -1800,
        pan_milli: 0,
        events: vec![Event {
            at: 0,
            dur: 12_000,
            degree: 0,
            detune_cents_x100: 0,
            velocity_milli: 800,
        }],
        motion: None,
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli,
        duck_milli: 0,
    }
}

/// The sawari is the main melody's: in a tradition of buzzing bridges a
/// plucked main melody takes its string's sawari voice (a little higher,
/// the buzz taking energy from the string); another plucked layer, a main
/// melody of another voice and another tradition buzz nowhere.
#[test]
fn the_sawari_is_the_main_melodys_own() {
    let full = inku_onpu::FULL_SEND_MILLI;
    let mut layers = vec![
        plucked("pluck.soft", full),
        plucked("pluck.bright", MAIN_SEND_MILLI),
    ];
    assert!(sawari_main(&mut layers, "japanese"));
    assert_eq!(layers[0].voice_id, "pluck.soft");
    assert_eq!(layers[1].voice_id, format!("pluck.bright{SAWARI_SUFFIX}"));
    assert_eq!(layers[1].gain_cdb, -1800 + SAWARI_LIFT_CDB);
    assert_eq!(layers.len(), 2);

    let mut western = vec![plucked("pluck.harp", MAIN_SEND_MILLI)];
    assert!(!sawari_main(&mut western, "western"));
    assert_eq!(western[0].voice_id, "pluck.harp");
    let mut keys = vec![
        plucked("pluck.soft", full),
        plucked("keys.soft", MAIN_SEND_MILLI),
    ];
    assert!(!sawari_main(&mut keys, "hindustani"));
    assert!(keys.iter().all(|layer| !layer.voice_id.contains("sawari")));
    // Every sawari voice is in the table.
    for voice in ["pluck.soft", "pluck.bright", "pluck.harp"] {
        let id = format!("{voice}{SAWARI_SUFFIX}");
        assert!(
            inku_onpu::voices_asset()
                .voices
                .iter()
                .any(|patch| patch.id == id),
            "{id}"
        );
    }
}
