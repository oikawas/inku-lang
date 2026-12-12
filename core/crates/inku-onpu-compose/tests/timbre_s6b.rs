//! S6b's timbres, after the author's second listening ("the background
//! sound rules the whole; try it in many variations", "a choir-like part
//! should vary", "the braam could be far more extreme", the sound should
//! start sooner): the ground drone and the Shepard glide vary from work to
//! work, the technique voices keep their own voices under the slow
//! envelopes, and a layer whose first note comes late enters at its
//! window's head with the notes sounding across it.

use std::collections::BTreeSet;

use inku_onpu::{Event, Layer, LayerOrigin, LayerRole, MotionTarget, Procedural};
use inku_onpu_compose::compose::{Entered, SAWARI_TRADITIONS, enter_window};
use inku_onpu_compose::rules::DRONE_VELOCITY_MILLI;
use inku_onpu_compose::techniques::phase_loops::slow_envelopes;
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

/// Over the twelve frozen materials the ground drone takes several voices
/// of its families, a second note in some works and not in others, and
/// more than one kind of motion, and stays at its lowered strength.
#[test]
fn the_ground_drone_varies_from_work_to_work() {
    let mapping = mapping_asset();
    let family: BTreeSet<&str> = mapping
        .background_drone
        .values()
        .flat_map(|drone| {
            std::iter::once(drone.voice_id.as_str())
                .chain(drone.alternates.iter().map(String::as_str))
        })
        .collect();
    let mut voices = BTreeSet::new();
    let mut seconds = BTreeSet::new();
    let mut motions = BTreeSet::new();
    for text in MATERIALS {
        let material: OnpuMaterial = serde_json::from_str(text).unwrap();
        let onpu = onpu_from_material(&material).unwrap();
        let drone = &onpu.layers[0];
        assert_eq!(drone.origin.rule, "ground.drone");
        assert!(
            family.contains(drone.voice_id.as_str()),
            "{}",
            drone.voice_id
        );
        voices.insert(drone.voice_id.clone());
        seconds.insert(drone.events.len());
        assert!(
            drone
                .events
                .iter()
                .all(|event| event.velocity_milli <= DRONE_VELOCITY_MILLI
                    && event.dur == onpu.cycle.length_samples)
        );
        motions.insert(format!("{:?}", drone.motion.as_ref().unwrap().target));
    }
    assert!(voices.len() >= 3, "{voices:?}");
    assert_eq!(seconds, BTreeSet::from([1, 2]));
    assert!(motions.len() >= 2, "{motions:?}");
}

fn layer(rule: &str, role: LayerRole, voice: &str, events: Vec<Event>) -> Layer {
    Layer {
        id: 0,
        origin: LayerOrigin {
            instruction_index: Some(0),
            chunk: None,
            rule: rule.into(),
        },
        role,
        voice_id: voice.into(),
        cycles_per_loop: 4,
        window: [0, 0],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events,
        motion: None,
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

fn note(at: u64, dur: u64, degree: i16) -> Event {
    Event {
        at,
        dur,
        degree,
        detune_cents_x100: 0,
        velocity_milli: 500,
    }
}

/// `tech.slow_envelopes` turns held instruction layers into the slow pad,
/// but no longer the braam or a vowel layer (it had silenced them in most
/// works whose rules they were in).
#[test]
fn the_slow_envelopes_leave_the_braam_and_the_voices() {
    let held = vec![note(0, 200_000, 0)];
    let mut layers = vec![
        layer(
            "motif.sustain",
            LayerRole::Melody,
            "strings.ensemble",
            held.clone(),
        ),
        layer("tech.braam", LayerRole::Texture, "braam", held.clone()),
        layer(
            "tech.layered_vocal",
            LayerRole::Vocal,
            "formant.choir",
            held,
        ),
    ];
    assert_eq!(slow_envelopes(&mut layers), 1);
    assert_eq!(layers[0].voice_id, "pad.slow");
    assert_eq!(layers[1].voice_id, "braam");
    assert_eq!(layers[2].voice_id, "formant.choir");
}

/// S6a's parent's ruling 1: a layer whose first onset in its window is more
/// than a bar after the head gains, at the head, the notes sounding across
/// it (one from the turn before too), for what they have left; a layer
/// whose first onset is within a bar, or with nothing sounding across the
/// head, stays as it was.
#[test]
fn a_late_layer_enters_with_the_notes_sounding_across_its_head() {
    let length = 1_000_000;
    let bar = 50_000;
    let mut late = layer(
        "tech.phase_loops",
        LayerRole::Melody,
        "pad.slow",
        vec![
            note(80_000, 60_000, 3),
            note(300_000, 100_000, 5),
            note(950_000, 200_000, 7),
        ],
    );
    late.window = [100_000, 900_000];
    // 80 000 + 60 000 crosses the head (40 000 left); so does 950 000 +
    // 200 000 from the turn before (50 000 left).
    assert_eq!(enter_window(&mut late, length, bar), Some(Entered::Late));
    let heads: Vec<(u64, u64, i16)> = late
        .events
        .iter()
        .filter(|event| event.at == 100_000)
        .map(|event| (event.at, event.dur, event.degree))
        .collect();
    assert_eq!(heads, vec![(100_000, 40_000, 3), (100_000, 50_000, 7)]);
    assert_eq!(late.events.len(), 5);
    assert_eq!(late.cycles_per_loop, 1);

    let mut early = late.clone();
    early.events = vec![note(80_000, 60_000, 3), note(140_000, 10_000, 5)];
    early.cycles_per_loop = 4;
    assert_eq!(enter_window(&mut early, length, bar), None);
    assert_eq!(early.cycles_per_loop, 4);

    let mut nothing = late.clone();
    nothing.events = vec![note(20_000, 10_000, 3), note(400_000, 10_000, 5)];
    nothing.cycles_per_loop = 4;
    assert_eq!(enter_window(&mut nothing, length, bar), None);
    assert_eq!(nothing.events.len(), 2);
}

/// Over the twelve frozen materials no layer of notes waits more than a bar
/// in its window while a note of it sounds across the head, every Shepard
/// glide has harmonics (not the sine voice), and the vowel layers sing in
/// a vowel voice.
#[test]
fn no_layer_waits_with_a_note_across_its_head() {
    for (index, text) in MATERIALS.iter().enumerate() {
        let material: OnpuMaterial = serde_json::from_str(text).unwrap();
        let onpu = onpu_from_material(&material).unwrap();
        let length = onpu.cycle.length_samples;
        let bar = u64::from(onpu.cycle.beat_samples) * u64::from(onpu.cycle.beats_per_bar);
        for layer in &onpu.layers {
            if layer.origin.instruction_index.is_none()
                || layer.events.is_empty()
                || layer.role == LayerRole::Rest
            {
                continue;
            }
            let [enter, leave] = layer.window;
            let span = (leave + length - enter) % length;
            let first = layer
                .events
                .iter()
                .map(|event| (event.at + length - enter) % length)
                .filter(|&into| into < span)
                .min()
                .unwrap();
            let across = layer.events.iter().any(|event| {
                let before = (enter + length - event.at) % length;
                before > 0 && before < event.dur
            });
            assert!(
                first <= bar || !across,
                "w{:02}: {} waits {first}",
                index + 1,
                layer.origin.rule
            );
            if let Some(Procedural::Shepard { .. }) = layer.procedural {
                assert_ne!(layer.voice_id, "shepard.sine");
            }
            if layer.role == LayerRole::Vocal {
                assert!(layer.voice_id.starts_with("formant."), "{}", layer.voice_id);
            }
            // S6d: only the leaping notes of a moving plucked layer buzz,
            // in a tradition of buzzing bridges.
            if layer.voice_id == "pluck.sawari" {
                assert!(
                    SAWARI_TRADITIONS.contains(&onpu.tuning.tradition.as_str()),
                    "{}",
                    onpu.tuning.tradition
                );
                assert_eq!(
                    layer.motion.as_ref().map(|motion| motion.target),
                    Some(MotionTarget::Pitch)
                );
            }
        }
    }
}
