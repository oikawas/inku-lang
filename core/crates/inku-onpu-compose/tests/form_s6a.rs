//! S6a's form, after the author's second listening ("the interlude joining
//! the end to the start is long", "the sound could start in earnest
//! sooner"): the seam margins are 3% of the loop, a single window spans
//! them, and over the twelve frozen materials the ground sounds alone for
//! less than 20 s across the seam and the first note comes within 10 s.

use inku_onpu::{Cycle, LayerRole};
use inku_onpu_compose::form::{seam_bars, window};
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};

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
fn the_ground_sounds_alone_briefly_and_the_notes_come_early() {
    for (index, text) in MATERIALS.iter().enumerate() {
        let material: OnpuMaterial = serde_json::from_str(text).unwrap();
        let onpu = onpu_from_material(&material).unwrap();
        let length = onpu.cycle.length_samples;
        let seconds = |samples: u64| samples as f64 / 48_000.0;
        let layers: Vec<_> = onpu
            .layers
            .iter()
            .filter(|layer| layer.origin.instruction_index.is_some())
            .collect();
        let enter = layers.iter().map(|layer| layer.window[0]).min().unwrap();
        let leave = layers.iter().map(|layer| layer.window[1]).max().unwrap();
        let alone = seconds(enter + length - leave);
        let first = layers
            .iter()
            .filter(|layer| layer.role != LayerRole::Rest)
            .flat_map(|layer| {
                let [enter, leave] = layer.window;
                let onsets = layer
                    .events
                    .iter()
                    .map(|event| event.at)
                    .filter(move |&at| enter <= at && at < leave);
                let procedural = layer.procedural.as_ref().map(|_| enter);
                onsets.chain(procedural)
            })
            .min()
            .unwrap();
        let key = format!("w{:02}", index + 1);
        assert!(alone < 20.0, "{key}: the ground alone for {alone} s");
        assert!(
            seconds(first) < 10.0,
            "{key}: first note at {} s",
            seconds(first)
        );
    }
}

/// One window (one part, or one chunk) spans the margins, whatever the form;
/// two or more keep inside them.
#[test]
fn a_single_window_spans_the_margins() {
    for bars in [28_u16, 54, 60, 72, 96] {
        let cycle = Cycle {
            sample_rate: 48_000,
            beat_samples: 36_000,
            beats_per_bar: 4,
            bars,
            length_samples: 36_000 * 4 * u64::from(bars),
        };
        let bar = 36_000 * 4;
        let (first, last) = seam_bars(u64::from(bars));
        assert!(first >= 1 && last < u64::from(bars), "{bars}");
        for kind in ["circle", "jo_ha_kyu"] {
            for weight in [0.0, 0.5, 1.0] {
                assert_eq!(
                    window(kind, 0, 1, weight, &cycle),
                    [first * bar, last * bar],
                    "{kind} {bars}"
                );
                for count in 2..6 {
                    for index in 0..count {
                        let [enter, leave] = window(kind, index, count, weight, &cycle);
                        assert!(first * bar <= enter && enter < leave && leave <= last * bar);
                    }
                }
            }
        }
    }
}
