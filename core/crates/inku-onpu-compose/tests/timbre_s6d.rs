//! S6d's timbres, after the author's third listening: a nature sound under
//! every ground ("like a hearing test"; "backgrounds with the taste of
//! nature sounds"), a Shepard glide that moves slowly below the melodies
//! and never alone ("not yet a singing voice", "a drawn-out organ"), a
//! plucked melody with phrases and a little rubato ("played flat"), and
//! the sawari only on the leaps ("where the fingers move far").

use inku_onpu::{Event, Layer, LayerOrigin, LayerRole, Procedural};
use inku_onpu_compose::compose::{SAWARI_VOICE, buzz_on_accents};
use inku_onpu_compose::rules::RuleContext;
use inku_onpu_compose::rules::dynamics::{PHRASE_HEAD, RUBATO_SAMPLES, rubato, shape};
use inku_onpu_compose::techniques::build::SHEPARD_CENTER_HZ;
use inku_onpu_compose::{OnpuMaterial, mapping_asset, onpu_from_material};
use inku_score::math::DetFloat;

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

fn onpus() -> Vec<inku_onpu::Onpu> {
    MATERIALS
        .iter()
        .map(|text| {
            let material: OnpuMaterial = serde_json::from_str(text).unwrap();
            onpu_from_material(&material).unwrap()
        })
        .collect()
}

/// Every work has one nature layer under its ground (S6e: or two for
/// waves, the swells and the foam, written as notes; S6f: four, with the
/// backwash and the far waves), in a voice of the
/// table's kinds, over the whole loop, sinking while the others sound; the
/// twelve works take more than one kind.
#[test]
fn every_ground_has_a_nature_sound() {
    let mapping = mapping_asset();
    let mut kinds = std::collections::BTreeSet::new();
    for onpu in onpus() {
        let nature: Vec<&Layer> = onpu
            .layers
            .iter()
            .filter(|layer| layer.origin.rule == "ground.nature")
            .collect();
        let kind = mapping
            .nature
            .kinds
            .values()
            .find(|kind| kind.voice_id == nature[0].voice_id)
            .unwrap_or_else(|| panic!("{}", nature[0].voice_id));
        match &kind.waves {
            // S6f: the swells, the foam, the backwash and the far waves.
            Some(waves) => {
                assert_eq!(nature.len(), 4);
                assert_eq!(nature[1].voice_id, waves.foam_voice_id);
                assert_eq!(nature[2].voice_id, waves.wash_voice_id);
                assert_eq!(nature[3].voice_id, waves.far.voice_id);
                assert!(nature[..3].iter().all(|layer| layer.procedural.is_none()));
                assert!(nature[3].procedural.is_some() && nature[3].events.is_empty());
                assert_eq!(nature[0].events.len(), nature[1].events.len());
                assert_eq!(nature[0].events.len(), nature[2].events.len());
            }
            None => {
                assert_eq!(nature.len(), 1);
                assert!(nature[0].procedural.is_some() && nature[0].events.is_empty());
            }
        }
        for layer in &nature {
            assert_eq!(layer.window, [0, onpu.cycle.length_samples]);
            assert_eq!(layer.duck_milli, mapping.nature.duck_milli);
        }
        kinds.insert(nature[0].voice_id.clone());
    }
    assert!(kinds.len() >= 2, "{kinds:?}");
}

/// Every Shepard glide moves an octave a loop with its bell at 400–566 Hz,
/// and sounds in its instruction's own window (never alone). The twelve
/// materials, every instruction quickening (which strengthens the glide).
#[test]
fn the_shepard_glide_is_slow_low_and_never_alone() {
    let mut glides = 0;
    let quickening = MATERIALS.iter().map(|text| {
        let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
        for instruction in value["instructions"].as_array_mut().unwrap() {
            instruction["rhythm_spacing"] = serde_json::json!("accelerando");
        }
        let material: OnpuMaterial = serde_json::from_value(value).unwrap();
        onpu_from_material(&material).unwrap()
    });
    for onpu in quickening {
        for layer in &onpu.layers {
            let Some(Procedural::Shepard {
                cycles_per_loop,
                center_octave_x100,
                base_millihz,
                ..
            }) = layer.procedural
            else {
                continue;
            };
            glides += 1;
            assert_eq!(cycles_per_loop, 1);
            let center = f64::from(base_millihz) / 1000.0
                * 2.0_f64.dpowf(f64::from(center_octave_x100) / 100.0);
            let (low, high) = SHEPARD_CENTER_HZ;
            assert!((low * 0.995..=high * 1.005).contains(&center), "{center}");
            let own = onpu.layers.iter().find(|other| {
                other.origin.instruction_index == layer.origin.instruction_index
                    && other.origin.rule.starts_with("motif.")
            });
            if let Some(own) = own {
                assert_eq!(layer.window, own.window);
            }
        }
    }
    assert!(glides > 0);
}

fn context() -> RuleContext {
    RuleContext {
        seed: 7,
        length: 8 * 4 * 24_000,
        degrees: 7,
        beat_samples: 24_000,
        beats_per_bar: 4,
        bars: 8,
        scale_cents_x100: vec![0, 20_000, 40_000, 50_000, 70_000, 90_000, 110_000],
        question_class: 4,
    }
}

fn layer(events: Vec<Event>, cycles: u32, voice: &str) -> Layer {
    Layer {
        id: 3,
        origin: LayerOrigin {
            instruction_index: Some(0),
            chunk: None,
            rule: "motif.walk".into(),
        },
        role: LayerRole::Melody,
        voice_id: voice.into(),
        cycles_per_loop: cycles,
        window: [0, 8 * 4 * 24_000],
        window_fade_samples: 0,
        gain_cdb: -1800,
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

fn note(at: u64, degree: i16) -> Event {
    Event {
        at,
        dur: 12_000,
        degree,
        detune_cents_x100: 0,
        velocity_milli: 400,
    }
}

/// S6f: a buzzing string buzzes on the accents a listener follows (the
/// author heard S6e's buzz on leaps as random): a bar's downbeat, the head
/// of a phrase after a gap and a long note go to a `pluck.sawari` copy of
/// the layer, the rest stay; a layer all on accents buzzes whole.
#[test]
fn the_sawari_buzzes_on_the_accents() {
    let context = context();
    let beat = context.beat_samples;
    // Beats 0-4 (downbeats 0 and 4), a rest, beats 7-9 (7 after the gap,
    // 8 a downbeat), and a long note on beat 10.
    let mut events: Vec<Event> = [0, 1, 2, 3, 4, 7, 8, 9, 10]
        .iter()
        .map(|&step| note(step * beat, (step % 5) as i16))
        .collect();
    events[8].dur = 3 * 12_000;
    let mut plucked = layer(events.clone(), 1, "pluck.soft");
    let accents = buzz_on_accents(&context, &mut plucked).unwrap();
    assert_eq!(accents.voice_id, SAWARI_VOICE);
    assert_eq!(plucked.voice_id, "pluck.soft");
    let buzzed: Vec<u64> = accents.events.iter().map(|event| event.at / beat).collect();
    assert_eq!(buzzed, [0, 4, 7, 8, 10]);
    assert_eq!(plucked.events.len() + accents.events.len(), events.len());
    assert_eq!(accents.window, plucked.window);
    // Two downbeats: every note on an accent, the layer buzzes whole.
    let mut downbeats = layer(vec![note(0, 0), note(4 * beat, 2)], 1, "pluck.soft");
    assert!(buzz_on_accents(&context, &mut downbeats).is_none());
    assert_eq!(downbeats.voice_id, SAWARI_VOICE);
}

/// A plucked melody's strengths follow its phrases, alike in every period
/// and with the same mean; its notes off the beat come a little late, alike
/// in every period, and its notes on the beat stay.
#[test]
fn a_plucked_melody_takes_phrases_and_a_little_rubato() {
    let context = context();
    let period = context.length / 2;
    // Two periods of a phrase of six eighths and a rest.
    let mut events = Vec::new();
    for turn in 0..2 {
        for step in 0..6 {
            events.push(note(turn * period + step * 12_000, step as i16));
        }
    }
    let mut melody = layer(events.clone(), 2, "pluck.bright");
    assert!(shape(&context, &mut melody));
    let strengths: Vec<u16> = melody
        .events
        .iter()
        .map(|event| event.velocity_milli)
        .collect();
    assert_eq!(strengths[..6], strengths[6..]);
    let mean = strengths.iter().map(|&v| f64::from(v)).sum::<f64>() / 12.0;
    assert!((mean - 400.0).abs() < 2.0, "{mean}");
    assert!(
        f64::from(strengths[0]) > mean * (PHRASE_HEAD - 0.1),
        "{strengths:?}"
    );
    let before = melody.events.clone();
    assert!(rubato(&context, &mut melody));
    for (moved, was) in melody.events.iter().zip(&before) {
        let late = moved.at - was.at;
        assert!(late as f64 <= RUBATO_SAMPLES);
        if was.at % context.beat_samples == 0 {
            assert_eq!(late, 0);
        }
    }
    let late = |index: usize| melody.events[index].at - before[index].at;
    assert!((0..6).all(|index| late(index) == late(index + 6)));
    assert!((0..6).any(|index| late(index) > 0));
    // A held voice is neither shaped nor moved.
    let mut pad = layer(events, 2, "pad.slow");
    assert!(!shape(&context, &mut pad) && !rubato(&context, &mut pad));
}
