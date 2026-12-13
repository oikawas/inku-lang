//! S6c's harmony and melody, after the author's second and third listening
//! ("classical chords should be in mind too", "the dissonance feels like
//! the screen music of the sixties", "the keys' melody is not yet a
//! melody") and the ruling H3 (each work by its material): the strength
//! toward harmony, the four things of the harmony side, the modes side's
//! draw, the progressions and the walk's question and answer.

use std::collections::BTreeSet;

use inku_onpu::{Layer, LayerRole, Onpu};
use inku_onpu_compose::harmony::{self, nearest_tone, plain_triad, soft_chord};
use inku_onpu_compose::material::MaterialInstruction;
use inku_onpu_compose::rules::motif::motif_walk;
use inku_onpu_compose::rules::{MotifBase, RuleContext};
use inku_onpu_compose::select::{choose, equal_tempered, variants};
use inku_onpu_compose::{OnpuMaterial, mapping_asset, onpu_from_material, scales_asset};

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

fn material(index: usize) -> OnpuMaterial {
    serde_json::from_str(MATERIALS[index]).unwrap()
}

/// The `harmony` diagnostic's fields.
fn harmony_of(onpu: &Onpu) -> Vec<(String, String)> {
    onpu.diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "harmony")
        .expect("every Onpu says its side")
        .detail
        .split(';')
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap();
            (key.to_owned(), value.to_owned())
        })
        .collect()
}

fn field<'a>(fields: &'a [(String, String)], key: &str) -> &'a str {
    &fields.iter().find(|(name, _)| name == key).unwrap().1
}

/// The context a work's rules read (as the composer builds it).
fn context_of(onpu: &Onpu) -> RuleContext {
    let scale = scales_asset()
        .scales
        .iter()
        .find(|scale| scale.id == onpu.tuning.scale_id)
        .unwrap();
    RuleContext {
        seed: onpu.seed.0,
        length: onpu.cycle.length_samples,
        degrees: onpu.tuning.degrees_cents_x100.len() as i32,
        beat_samples: u64::from(onpu.cycle.beat_samples),
        beats_per_bar: u64::from(onpu.cycle.beats_per_bar),
        bars: u64::from(onpu.cycle.bars),
        scale_cents_x100: onpu.tuning.degrees_cents_x100.clone(),
        question_class: scale
            .stable_degrees
            .iter()
            .copied()
            .find(|&degree| degree != 0)
            .unwrap_or(scale.cadence_degree)
            .into(),
        color_degrees: scale.color_degrees.clone(),
        cadence_degree: scale.cadence_degree,
    }
}

/// The strength reads the material: a lighter background, more chroma,
/// fewer marks and softer tools raise it, each alone; every value is in
/// 0..=1000; the twelve works fall on both sides.
#[test]
fn the_strength_reads_the_material() {
    let table = &mapping_asset().harmony;
    let mut sides = BTreeSet::new();
    for index in 0..MATERIALS.len() {
        let base = material(index);
        let strength = harmony::strength(&base, table);
        assert!(strength.milli <= 1000);
        sides.insert(harmony::scope(strength.milli, table).is_some());
        let mut light = base.clone();
        light.background = "white".into();
        let mut dark = base.clone();
        dark.background = "black".into();
        assert!(
            harmony::strength(&light, table).brightness
                > harmony::strength(&dark, table).brightness
        );
        let mut soft = base.clone();
        let mut sharp = base.clone();
        for instruction in &mut soft.instructions {
            instruction.weight = "watercolor".into();
            instruction.primitive = "arc".into();
        }
        for instruction in &mut sharp.instructions {
            instruction.weight = "etching".into();
            instruction.primitive = "triangle".into();
        }
        if base
            .instructions
            .iter()
            .any(|instruction| !instruction.marks.is_empty())
        {
            let (soft, sharp) = (
                harmony::strength(&soft, table),
                harmony::strength(&sharp, table),
            );
            assert!(soft.sharpness < sharp.sharpness);
            assert!(soft.milli >= sharp.milli);
        }
    }
    assert_eq!(sides.len(), 2, "the twelve works fall on both sides");
}

/// A harmony-side work: its scale bears chords, its tonic is an
/// equal-tempered pitch, its key switches, the metallophone takes its
/// whole-number twin, and every note of a non-melody layer (not the
/// ground, not procedural, not a glide) that starts on a bar's downbeat
/// sounds a tone of the chord there. A modes-side work keeps the scale
/// the first eighteen would give it, or a variant of that scale.
#[test]
fn each_side_does_its_own_things() {
    let mapping = mapping_asset();
    let scales = &scales_asset().scales;
    let originals: Vec<_> = scales
        .iter()
        .filter(|scale| scale.variant_of.is_none())
        .cloned()
        .collect();
    let ramp = mapping.harmony.switch_ramp_samples;
    let (mut chords, mut modes) = (0, 0);
    let mut all_on_chords = 0;
    for index in 0..MATERIALS.len() {
        let material = material(index);
        let onpu = onpu_from_material(&material).unwrap();
        let fields = harmony_of(&onpu);
        let scale = scales
            .iter()
            .find(|scale| scale.id == onpu.tuning.scale_id)
            .unwrap();
        if field(&fields, "side") == "modes" {
            modes += 1;
            let drawn = &originals[choose(&material, mapping, &originals, false).scale];
            let at = scales
                .iter()
                .position(|scale| scale.id == drawn.id)
                .unwrap();
            let allowed: Vec<&str> = std::iter::once(at)
                .chain(variants(scales, at))
                .map(|index| scales[index].id.as_str())
                .collect();
            assert!(allowed.contains(&scale.id.as_str()), "w{:02}", index + 1);
            continue;
        }
        chords += 1;
        assert!(scale.chords.is_some(), "w{:02}", index + 1);
        let tonic = f64::from(onpu.tuning.tonic_millihz) / 1000.0;
        assert!((equal_tempered(tonic) - tonic).abs() < 0.002, "{tonic}");
        assert!(
            onpu.tonic_shifts
                .iter()
                .all(|shift| shift.ramp_samples == ramp)
        );
        assert!(
            onpu.layers
                .iter()
                .all(|layer| layer.voice_id != "fm.metallophone")
        );
        let context = context_of(&onpu);
        let progression = harmony::progression(&context, scale, &mapping.harmony).unwrap();
        let roots = |key| {
            field(&fields, key)
                .split('-')
                .map(|root| root.parse().unwrap())
                .collect::<Vec<i32>>()
        };
        let a = roots("progression");
        let b = roots("progression_b");
        assert_ne!(a, b);
        let [start, end] = progression.section_b;
        let bar = context.bar_samples();
        assert_eq!(field(&fields, "section_b"), format!("{start}-{end}"));
        assert_eq!(progression.chord_at(&context, 0).root, a[0]);
        assert_eq!(progression.chord_at(&context, start * bar).root, b[0]);
        assert_eq!(progression.chord_at(&context, end * bar).root, a[0]);
        for boundary in [start, end] {
            assert_eq!(
                progression.next_boundary(&context, boundary * bar - 1),
                boundary * bar
            );
        }
        assert_eq!(progression.slots.first().unwrap().from_bar, 0);
        assert_eq!(progression.slots.last().unwrap().to_bar, context.bars);
        assert!(
            progression
                .slots
                .windows(2)
                .all(|slots| slots[0].to_bar == slots[1].from_bar)
        );
        let n = context.degrees;
        for chord in progression.a().iter().chain(progression.b()) {
            let color = mapping
                .harmony
                .colors
                .iter()
                .find(|color| color.name == chord.color)
                .unwrap();
            assert!(
                soft_chord(&context, chord.root, &color.steps),
                "{}",
                chord.color
            );
        }
        let checked = |layer: &Layer| {
            layer.origin.instruction_index.is_some()
                && layer.procedural.is_none()
                && layer.role != LayerRole::Rest
                && layer.role != LayerRole::Melody
                && layer.origin.rule != "motif.gliss"
                && !layer.voice_id.starts_with("noise.")
        };
        let mut on_chords = 0;
        for layer in onpu.layers.iter().filter(|layer| checked(layer)) {
            for event in &layer.events {
                if event.at % context.bar_samples() == 0 {
                    // The chords the note overlaps (it takes the one it
                    // overlaps most).
                    let class = i32::from(event.degree).rem_euclid(n);
                    let first = event.at / bar;
                    let last = (event.at + event.dur - 1) / bar;
                    assert!(
                        (first..=last).any(|at| progression
                            .chord_at(&context, at * bar)
                            .tones
                            .contains(&class)),
                        "w{:02} {} at {}",
                        index + 1,
                        layer.origin.rule,
                        event.at
                    );
                    on_chords += 1;
                }
            }
        }
        all_on_chords += on_chords;
    }
    assert!(all_on_chords > 0);
    assert!(chords >= 3 && modes >= 2, "{chords} {modes}");
}

/// Every scale with chords has progressions whose every chord is a plain
/// major or minor triad in it, and the nearest chord tone is within a step.
#[test]
fn every_chord_scale_has_plain_progressions() {
    let mapping = mapping_asset();
    for scale in scales_asset()
        .scales
        .iter()
        .filter(|scale| scale.chords.is_some())
    {
        let context = RuleContext {
            seed: 1,
            length: 48_000 * 180,
            degrees: scale.degrees_cents.len() as i32,
            beat_samples: 36_000,
            beats_per_bar: 4,
            bars: 60,
            scale_cents_x100: scale
                .degrees_cents
                .iter()
                .map(|cents| (cents * 100.0).round() as i32)
                .collect(),
            question_class: 4,
            color_degrees: vec![2, 6],
            cadence_degree: 6,
        };
        let class = &scale.chords.as_ref().unwrap().class;
        let plain = mapping.harmony.progressions[class]
            .iter()
            .filter(|roots| roots.iter().all(|&root| plain_triad(&context, root)))
            .count();
        assert!(plain >= 1, "{}", scale.id);
        let progression = harmony::progression(&context, scale, &mapping.harmony).unwrap();
        if progression.rotated_b {
            let mut rotated: Vec<_> = progression.a().iter().map(|chord| chord.root).collect();
            rotated.rotate_left(1);
            assert_eq!(
                rotated,
                progression
                    .b()
                    .iter()
                    .map(|chord| chord.root)
                    .collect::<Vec<_>>()
            );
        }
        for chord in progression.a().iter().chain(progression.b()) {
            assert!(plain_triad(&context, chord.root), "{}", scale.id);
            for degree in -10..10 {
                assert!((nearest_tone(&context, degree, &chord.tones) - degree).abs() <= 2);
            }
        }
    }
}

/// The walk visits a color degree, leaves a step of rest, echoes its
/// start, and approaches the tonic through the scale's cadence degree.
#[test]
fn the_walk_asks_and_answers() {
    let source = material(11);
    let mut instruction: MaterialInstruction = source
        .instructions
        .iter()
        .find(|instruction| !instruction.marks.is_empty())
        .unwrap()
        .clone();
    instruction.primitive = "free_line".into();
    instruction.marks.truncate(2);
    let context = RuleContext {
        seed: 42,
        length: 36_000 * 4 * 60,
        degrees: 7,
        beat_samples: 36_000,
        beats_per_bar: 4,
        bars: 60,
        scale_cents_x100: vec![0, 20_000, 40_000, 50_000, 70_000, 90_000, 110_000],
        question_class: 4,
        color_degrees: vec![2, 6],
        cadence_degree: 6,
    };
    let base = MotifBase {
        voice_id: "keys.soft".into(),
        center: 3,
        intensity_milli: 800,
        free_cycles: 9,
        subdivision: 16,
    };
    let mut lengths = BTreeSet::new();
    for seed in 0..20 {
        let context = RuleContext {
            seed,
            ..context.clone()
        };
        let pattern = motif_walk(&context, &instruction, &base);
        let slot =
            context.length as f64 / f64::from(base.free_cycles) / instruction.marks.len() as f64;
        let step = slot / 16.0;
        let marks: Vec<_> = pattern.notes.chunk_by(|a, b| a.mark == b.mark).collect();
        assert_eq!(marks.len(), instruction.marks.len());
        for mark in marks {
            let notes = mark.len() / 2;
            lengths.insert(notes);
            assert!((5..=6).contains(&notes));
            assert_eq!(mark.len(), 2 * notes);
            let (question, answer) = mark.split_at(notes);
            assert_eq!(question[notes - 1].degree.rem_euclid(7), 4);
            assert_eq!(answer[notes - 1].degree.rem_euclid(7), 0);
            assert_eq!(answer[notes - 2].degree.rem_euclid(7), 6);
            let color = question[notes - 3].degree.rem_euclid(7);
            assert!(context.color_degrees.contains(&(color as u8)));
            for i in 0..3 {
                assert_eq!(question[i].degree, answer[i].degree);
            }
            for phrase in [question, answer] {
                let last = &phrase[notes - 1];
                let sounded = last.at + last.dur - phrase[0].at;
                assert!((sounded - 7.0 * step).abs() < 1e-6);
                assert!(
                    phrase
                        .iter()
                        .all(|note| (step..=2.0 * step).contains(&note.dur))
                );
            }
            let last = &question[notes - 1];
            assert!((answer[0].at - last.at - last.dur - step).abs() < 1e-6);
            // An interior leap is followed by one degree back.
            for i in 1..notes - 2 {
                let leap = question[i].degree - question[i - 1].degree;
                if leap.abs() >= 2 {
                    let back = question[i + 1].degree - question[i].degree;
                    assert_eq!(back, -leap.signum(), "seed {seed}");
                }
            }
        }
    }
    assert_eq!(lengths, BTreeSet::from([5, 6]));
}
