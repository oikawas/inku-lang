//! S6e, after the author's fourth listening: the theme in front ("the theme
//! blurred, everything sounds too much"), the layers spread from left to
//! right (the author chose "wider"), waves instead of rain ("crackling
//! noise"; "the waves come and go too fast, no foam, no breaking") and a
//! cloud of soft keys on the chords' tones ("a rubber band").

use std::collections::BTreeSet;

use inku_onpu::{Layer, LayerRole, Onpu};
use inku_onpu_compose::compose::{SAWARI_LIFT_CDB, SAWARI_SUFFIX};
use inku_onpu_compose::focus::{
    HELD_AT_ONCE, MAIN_LIFT_CDB, MAIN_SEND_MILLI, MELODIC_AT_ONCE, OTHER_CUT_CDB, held,
};
use inku_onpu_compose::rules::RuleContext;
use inku_onpu_compose::rules::motif::CLOUD_VOICE;
use inku_onpu_compose::{OnpuMaterial, mapping_asset, onpu_from_material, rules};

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

fn onpus() -> Vec<Onpu> {
    MATERIALS
        .iter()
        .map(|text| {
            let material: OnpuMaterial = serde_json::from_str(text).unwrap();
            onpu_from_material(&material).unwrap()
        })
        .collect()
}

fn covers(window: [u64; 2], position: u64, length: u64) -> bool {
    let span = match (window[1] + length - window[0]) % length {
        0 => length,
        span => span,
    };
    (position + length - window[0]) % length < span
}

/// The most layers of one kind (melodic or held, as the cap counts them)
/// sounding at once, the buzzing copies of a string apart.
fn most_at_once(onpu: &Onpu, want_held: bool) -> usize {
    let length = onpu.cycle.length_samples;
    let counted: Vec<&Layer> = onpu
        .layers
        .iter()
        .filter(|layer| {
            layer.origin.instruction_index.is_some()
                && layer.origin.rule != "tech.braam"
                && layer.procedural.is_none()
                && !layer.events.is_empty()
                && layer.voice_id != "pluck.sawari"
                && !matches!(
                    layer.role,
                    LayerRole::Rest | LayerRole::Grain | LayerRole::Noise | LayerRole::Shepard
                )
                && (held(&layer.voice_id)
                    && !matches!(layer.role, LayerRole::Ostinato | LayerRole::Pulse))
                    == want_held
        })
        .collect();
    counted
        .iter()
        .map(|layer| {
            counted
                .iter()
                .filter(|other| covers(other.window, layer.window[0], length))
                .count()
        })
        .max()
        .unwrap_or(0)
}

/// Every work has one main melody (or says it has none): it stands
/// `MAIN_LIFT − OTHER_CUT` above the other layers, in the middle, drier;
/// and no more than four melodic and three held layers sound at once.
#[test]
fn a_main_melody_stands_in_front_of_a_few_layers() {
    let mut mains = 0;
    for (number, onpu) in onpus().iter().enumerate() {
        let detail = onpu
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "main_melody")
            .map(|diagnostic| diagnostic.detail.clone())
            .expect("a main_melody diagnostic");
        let main: Vec<&Layer> = onpu
            .layers
            .iter()
            .filter(|layer| layer.send_milli == MAIN_SEND_MILLI)
            .collect();
        if detail == "none" {
            assert!(main.is_empty(), "w{:02}", number + 1);
        } else {
            mains += 1;
            assert!(!main.is_empty(), "w{:02}", number + 1);
            let rule = detail.split(':').next().unwrap();
            assert!(main.iter().all(|layer| layer.origin.rule == rule));
            assert!(main.iter().all(|layer| layer.pan_milli == 0));
            let other = onpu
                .layers
                .iter()
                .find(|layer| {
                    layer.send_milli != MAIN_SEND_MILLI && layer.origin.rule == "ground.drone"
                })
                .unwrap();
            // S6g: a main melody with a sawari stands a little higher.
            let sawari = if main[0].voice_id.ends_with(SAWARI_SUFFIX) {
                i32::from(SAWARI_LIFT_CDB)
            } else {
                0
            };
            assert_eq!(
                i32::from(main[0].gain_cdb) - i32::from(other.gain_cdb),
                MAIN_LIFT_CDB - OTHER_CUT_CDB + sawari,
                "w{:02}",
                number + 1
            );
        }
        assert!(
            most_at_once(onpu, false) <= MELODIC_AT_ONCE,
            "w{:02}",
            number + 1
        );
        assert!(
            most_at_once(onpu, true) <= HELD_AT_ONCE,
            "w{:02}",
            number + 1
        );
    }
    assert!(mains >= 10, "{mains}");
}

/// The layers spread from left to right: in every work with three or more
/// instrument layers, they reach both sides, at least 0.4 apart in all.
#[test]
fn the_layers_spread_from_left_to_right() {
    for (number, onpu) in onpus().iter().enumerate() {
        let pans: Vec<i16> = onpu
            .layers
            .iter()
            .filter(|layer| layer.origin.instruction_index.is_some())
            .map(|layer| layer.pan_milli)
            .collect();
        for layer in &onpu.layers {
            if layer.origin.rule.starts_with("ground.") {
                assert_eq!(layer.pan_milli, 0);
            }
        }
        if pans.len() >= 3 {
            let (low, high) = (pans.iter().min().unwrap(), pans.iter().max().unwrap());
            assert!(*low < 0 && *high > 0, "w{:02}: {pans:?}", number + 1);
            assert!(high - low >= 400, "w{:02}: {pans:?}", number + 1);
        }
    }
}

/// No rain any more (drawn as before, it sounds as the stream; leaves as
/// the waves); the waves come every 8 to 16 seconds (mean 12 s) in macro
/// waxing-and-waning sets synchronized with the far sea-roar's tide, each
/// swelling and then breaking into foam where its swell ends, then drawing
/// back before the next comes in.
#[test]
fn the_waves_come_and_go_and_break() {
    let mapping = mapping_asset();
    let kinds = &mapping.nature.kinds;
    assert_eq!(kinds["rain"].becomes.as_deref(), Some("stream"));
    assert_eq!(kinds["leaves"].becomes.as_deref(), Some("waves"));
    assert!(kinds.values().all(|kind| kind.voice_id != "noise.drop"));
    for kind in kinds.values() {
        if let Some(other) = &kind.becomes {
            assert!(kinds[other].becomes.is_none() && !kinds[other].voice_id.is_empty());
        }
    }
    let shape = mapping.nature.kinds["waves"].waves.clone().unwrap();
    for length_s in [165_u64, 180, 195] {
        let context = RuleContext {
            seed: length_s,
            length: length_s * 48_000,
            degrees: 7,
            beat_samples: 24_000,
            beats_per_bar: 4,
            bars: length_s / 2,
            scale_cents_x100: vec![0, 20_000, 40_000, 50_000, 70_000, 90_000, 110_000],
            question_class: 2,
            color_degrees: vec![2],
            cadence_degree: 2,
        };
        let (swells, foam, wash) = rules::waves(&context, &shape);
        assert_eq!(swells.len(), foam.len());
        assert_eq!(swells.len(), wash.len());
        let mut onsets: Vec<u64> = swells.iter().map(|event| event.at).collect();
        onsets.sort_unstable();
        let gaps = onsets
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .chain(std::iter::once(
                onsets[0] + context.length - onsets[onsets.len() - 1],
            ));
        for gap in gaps {
            assert!((8 * 48_000..=16 * 48_000).contains(&gap), "{gap}");
        }
        // Each backwash starts after its break and ends before the next
        // wave comes in.
        for swell in &swells {
            let ahead = |at: u64| (at + context.length - swell.at) % context.length;
            let next = onsets
                .iter()
                .map(|&at| ahead(at))
                .filter(|&gap| gap > 0)
                .min()
                .unwrap();
            let start = wash.iter().map(|back| ahead(back.at)).min().unwrap();
            let back = wash.iter().find(|back| ahead(back.at) == start).unwrap();
            assert!(start > swell.dur && start < next, "{start} {next}");
            assert!(start + back.dur <= next, "{} {next}", start + back.dur);
        }
        let breaks: BTreeSet<u64> = swells
            .iter()
            .map(|event| (event.at + event.dur) % context.length)
            .collect();
        assert!(foam.iter().all(|event| breaks.contains(&event.at)));
        // Smaller waves break more gently than their swell, while peak-set
        // waves have stronger swells than trough waves (ebb and flow).
        let min_swell = swells.iter().map(|e| e.velocity_milli).min().unwrap();
        let max_swell = swells.iter().map(|e| e.velocity_milli).max().unwrap();
        assert!(max_swell > min_swell + 200, "{min_swell} {max_swell}");
        let mean_foam = foam
            .iter()
            .map(|e| f64::from(e.velocity_milli))
            .sum::<f64>()
            / foam.len() as f64;
        let mean_swell = swells
            .iter()
            .map(|e| f64::from(e.velocity_milli))
            .sum::<f64>()
            / swells.len() as f64;
        assert!(mean_foam < mean_swell, "{mean_foam} {mean_swell}");
    }
}

/// A cloud of grains is written as notes (not plucks) in its window, the
/// first at its head.
#[test]
fn a_cloud_is_written_as_notes() {
    let mut clouds = 0;
    // Each work's first instruction drawn as a cloud with a pen (a pluck).
    let clouded = MATERIALS.iter().map(|text| {
        let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
        value["instructions"][0]["primitive"] = serde_json::json!("cloudform");
        value["instructions"][0]["weight"] = serde_json::json!("pen");
        let material: OnpuMaterial = serde_json::from_value(value).unwrap();
        onpu_from_material(&material).unwrap()
    });
    for onpu in clouded {
        for layer in onpu
            .layers
            .iter()
            .filter(|layer| layer.origin.rule == "motif.cloud")
        {
            clouds += 1;
            assert!(layer.procedural.is_none());
            assert!(!layer.voice_id.starts_with("pluck."), "{}", layer.voice_id);
            assert!(!layer.events.is_empty());
            let length = onpu.cycle.length_samples;
            assert!(
                layer
                    .events
                    .iter()
                    .all(|event| covers(layer.window, event.at, length))
            );
            assert_eq!(
                layer.events.iter().map(|event| event.at).min(),
                Some(layer.window[0])
            );
        }
    }
    assert!(clouds > 0);
    assert_eq!(CLOUD_VOICE, "modal.soft_keys");
}
