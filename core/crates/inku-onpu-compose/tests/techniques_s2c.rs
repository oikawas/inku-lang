//! The S2c rules (PLAN §7, §6.5): the weights of the three techniques choose
//! their rules. Materials are made from the frozen w05 material (layer B):
//! its circle, re-drawn with the tools and shapes that strengthen each
//! technique.

mod common;

use std::collections::BTreeSet;

use inku_onpu::{LayerRole, Onpu};
use inku_onpu_compose::rules::dynamics::{SHAPE_MOST, struck};
use inku_onpu_compose::techniques::{self, RULES};
use inku_onpu_compose::{OnpuMaterial, mapping_asset, onpu_from_material};
use serde_json::{Value, json};

const W05: &str = include_str!("fixtures/materials/w05.json");
const WORKS: [&str; 12] = [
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

fn material(value: &Value) -> OnpuMaterial {
    serde_json::from_value(value.clone()).unwrap()
}

fn compose(value: &Value) -> Onpu {
    onpu_from_material(&material(value)).unwrap()
}

/// w05's circle as instruction `index`, with `primitive` and the fields.
fn instruction(primitive: &str, index: u32, fields: &[(&str, Value)]) -> Value {
    let base: Value = serde_json::from_str(W05).unwrap();
    let mut instruction = base["instructions"][0].clone();
    instruction["index"] = json!(index);
    instruction["primitive"] = json!(primitive);
    instruction["marks"] = json!(instruction["marks"].as_array().unwrap()[..3]);
    for (field, value) in fields {
        instruction[*field] = value.clone();
    }
    instruction
}

/// A line whose marks rise to the right.
fn rising_line(index: u32, fields: &[(&str, Value)]) -> Value {
    let mut line = instruction("line", index, fields);
    for mark in line["marks"].as_array_mut().unwrap() {
        mark["ends_q"] = json!([100, 800, 700, 200]);
    }
    line
}

fn surface(texture: &str) -> Value {
    json!({"texture": texture, "density_milli": 500, "scale_milli": 1000,
           "direction": "none", "spacing_gradient": "none", "tone_steps": 0})
}

fn work(instructions: Vec<Value>, edit: impl FnOnce(&mut Value)) -> Value {
    let mut value: Value = serde_json::from_str(W05).unwrap();
    value["instructions"] = Value::Array(instructions);
    edit(&mut value);
    value
}

/// Only what strengthens the phase loops: thin wet tools, scattered points,
/// an absorbent ground.
fn phase_only() -> Value {
    work(
        vec![
            instruction(
                "point",
                0,
                &[
                    ("weight", json!("watercolor")),
                    ("layout", json!("scatter")),
                ],
            ),
            instruction("point", 1, &[("weight", json!("silverpoint"))]),
        ],
        |value| {
            value["ground"] = json!("washi");
            value["absorb_milli"] = json!(2200);
        },
    )
}

/// Only what strengthens the build: thick oil, hatching, a strong presence
/// that does not sing.
fn build_only() -> Value {
    work(
        vec![instruction(
            "circle",
            0,
            &[
                ("weight", json!("oil_paint")),
                ("thinness", json!("thick")),
                ("surface", surface("hatch")),
            ],
        )],
        |value| {
            value["absorb_milli"] = json!(200);
            value["presence"] =
                json!({"kind": "creature_like", "intensity": "high", "symmetry": "none"});
        },
    )
}

/// Only what strengthens the sequenced scales: the computer on a grid of
/// squares, a figure that sings.
fn sequence_only() -> Value {
    work(
        vec![instruction(
            "square",
            0,
            &[
                ("weight", json!("computer")),
                ("layout", json!("grid")),
                ("rows", json!(3)),
                ("cols", json!(8)),
            ],
        )],
        |value| {
            value["absorb_milli"] = json!(200);
            value["presence"] =
                json!({"kind": "figure_like", "intensity": "none", "symmetry": "none"});
        },
    )
}

/// The rules each S2c material is made to call up.
fn rule_materials() -> Vec<(&'static str, Value, &'static [&'static str])> {
    vec![
        (
            "phase",
            work(
                vec![
                    instruction(
                        "point",
                        0,
                        &[
                            ("weight", json!("watercolor")),
                            ("surface", surface("solid")),
                        ],
                    ),
                    instruction("line", 1, &[("weight", json!("silverpoint"))]),
                    instruction(
                        "circle",
                        2,
                        &[
                            ("weight", json!("watercolor")),
                            ("process", json!("restated")),
                            ("ink_spread", json!(true)),
                        ],
                    ),
                ],
                |value| {
                    value["ground"] = json!("washi");
                    value["absorb_milli"] = json!(2200);
                },
            ),
            &["tech.phase_loops", "tech.slow_envelopes", "tech.tape_delay"],
        ),
        (
            "build",
            work(
                vec![
                    instruction(
                        "circle",
                        0,
                        &[("weight", json!("oil_paint")), ("thinness", json!("thick"))],
                    ),
                    rising_line(
                        1,
                        &[
                            ("weight", json!("painting_knife")),
                            ("thinness", json!("extra_thick")),
                        ],
                    ),
                    instruction(
                        "square",
                        2,
                        &[
                            ("weight", json!("oil_paint")),
                            ("surface", surface("hatch")),
                        ],
                    ),
                    instruction(
                        "point",
                        3,
                        &[("weight", json!("oil_paint")), ("style", json!("dotted"))],
                    ),
                ],
                |value| {
                    value["presence"] =
                        json!({"kind": "creature_like", "intensity": "high", "symmetry": "none"});
                },
            ),
            &[
                "tech.ostinato_build",
                "tech.pedal_chords",
                "tech.shepard",
                "tech.braam",
                "tech.clock",
                "tech.drums",
            ],
        ),
        (
            "sequence",
            work(
                vec![instruction(
                    "square",
                    0,
                    &[
                        ("weight", json!("computer")),
                        ("layout", json!("grid")),
                        ("rows", json!(3)),
                        ("cols", json!(8)),
                    ],
                )],
                |value| {
                    value["canvas_ratio"] = json!([4, 7]);
                    value["presence"] =
                        json!({"kind": "group_like", "intensity": "low", "symmetry": "none"});
                },
            ),
            &[
                "tech.sequenced_scales",
                "tech.layered_vocal",
                "tech.step_modulation",
            ],
        ),
    ]
}

fn chosen(onpu: &Onpu) -> Vec<String> {
    let detail = &onpu
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "techniques")
        .expect("a techniques diagnostic")
        .detail;
    let rules = detail.split("rules=").nth(1).unwrap_or("");
    rules
        .split(',')
        .filter(|rule| !rule.is_empty())
        .map(str::to_owned)
        .collect()
}

/// T-TECH-1: a work made only of what strengthens one technique weighs that
/// technique above 0.5, makes it the main one and plays its central rule.
#[test]
fn t_tech_1_each_technique_wins_its_own_material() {
    for (index, (name, value, central)) in [
        ("phase_loops", phase_only(), "tech.phase_loops"),
        ("build", build_only(), "tech.ostinato_build"),
        ("sequenced_scales", sequence_only(), "tech.sequenced_scales"),
    ]
    .into_iter()
    .enumerate()
    {
        let onpu = compose(&value);
        let weights = onpu.form.technique_weights_milli;
        assert!(weights[index] > 500, "{name}: {weights:?}");
        assert!(
            onpu.layers.iter().any(|layer| layer.origin.rule == central),
            "{name}"
        );
        let detail = format!("main={name};");
        assert!(
            onpu.diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail.starts_with(&detail)),
            "{name}"
        );
    }
}

/// Every rule of §6.5 S2c makes what it writes (a layer, the tape delay, a
/// key change, the slow voice), the synthesizer reads the Onpu, and the loop
/// rules (T-LOOP-1 with the Shepard rise and the key change) hold.
#[test]
fn every_s2c_rule_makes_its_part() {
    let mut seen = BTreeSet::new();
    for (name, value, rules) in rule_materials() {
        let onpu = compose(&value);
        let chosen = chosen(&onpu);
        for rule in rules {
            assert!(chosen.iter().any(|known| known == rule), "{name}: {rule}");
            seen.insert(*rule);
        }
        // S6e: or the cap on layers at once took it out.
        let made = |rule: &str| {
            onpu.layers.iter().any(|layer| layer.origin.rule == rule)
                || onpu.diagnostics.iter().any(|diagnostic| {
                    diagnostic.code == "melodic_cap"
                        && diagnostic.detail.contains(&format!("{rule}:"))
                })
        };
        for rule in rules {
            match *rule {
                "tech.tape_delay" => assert!(onpu.space.delay.is_some(), "{name}"),
                "tech.step_modulation" => {
                    assert_eq!(onpu.tonic_shifts.len(), 2, "{name}");
                    assert!(onpu.tonic_shifts[0].cents_x100 > 0, "{name}");
                }
                "tech.slow_envelopes" => assert!(
                    onpu.layers.iter().any(|layer| {
                        layer.origin.rule == "motif.sustain" && layer.voice_id == "pad.slow"
                    }),
                    "{name}: the silverpoint line holds in the slow voice"
                ),
                rule => assert!(made(rule), "{name}: {rule}"),
            }
        }
        // The braam sounds at the head of its window.
        if let Some(braam) = onpu
            .layers
            .iter()
            .find(|layer| layer.origin.rule == "tech.braam")
        {
            assert!(!braam.events.is_empty());
            assert!(
                braam
                    .events
                    .iter()
                    .all(|event| (braam.window[0]..braam.window[1]).contains(&event.at))
            );
        }
        assert!(
            onpu.diagnostics
                .iter()
                .all(|diagnostic| diagnostic.code != "layer_dropped_for_limit"),
            "{name}"
        );
        common::check_loop(name, &onpu);
        let synth = inku_onpu::Synth::new(&onpu);
        assert!(synth.is_ok(), "{name}: {:?}", synth.err());
    }
    let all: BTreeSet<&str> = RULES
        .iter()
        .flat_map(|rules| rules.iter().copied())
        .collect();
    assert_eq!(seen, all);
}

/// PLAN §7.4: above 0.6 the main technique takes all its rules and each of
/// the other two one; otherwise every technique takes all of its rules.
#[test]
fn a_dominant_technique_leaves_one_rule_to_each_other() {
    let dominant_milli = mapping_asset().technique_weights.dominant_milli;
    for (_, value, _) in rule_materials() {
        let material = material(&value);
        let all = techniques::plan(&material, [0.34, 0.33, 0.33], dominant_milli);
        assert!(!all.dominant);
        for main in 0..3 {
            let mut weights = [0.15, 0.15, 0.15];
            weights[main] = 0.7;
            let plan = techniques::plan(&material, weights, dominant_milli);
            assert!(plan.dominant && plan.main == main);
            for (technique, rules) in RULES.iter().enumerate() {
                let taken: Vec<&str> = plan
                    .rules
                    .iter()
                    .copied()
                    .filter(|rule| rules.contains(rule))
                    .collect();
                if technique == main {
                    assert!(taken.contains(&rules[0]));
                    let offered: Vec<&str> = all
                        .rules
                        .iter()
                        .copied()
                        .filter(|rule| rules.contains(rule))
                        .collect();
                    assert!(offered.iter().all(|rule| taken.contains(rule)));
                } else {
                    assert!(taken.len() <= 1, "{taken:?}");
                }
            }
        }
    }
}

/// The side that tires the ear less (the author's S5 listening): in every
/// technique layer of the twelve works and the rule materials, onsets stay
/// 0.25 s apart, strengths at most 0.45 of full (the braam 0.9: the author
/// wanted it far more extreme in S6b), at most three layers of the build
/// stacked, and the key change at most a whole tone.
#[test]
fn the_techniques_keep_to_the_gentle_side() {
    let mut onpus: Vec<(String, Onpu)> = WORKS
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let material: OnpuMaterial = serde_json::from_str(text).unwrap();
            (
                format!("w{:02}", index + 1),
                onpu_from_material(&material).unwrap(),
            )
        })
        .collect();
    onpus.extend(
        rule_materials()
            .into_iter()
            .map(|(name, value, _)| (name.to_owned(), compose(&value))),
    );
    for (key, onpu) in &onpus {
        for layer in &onpu.layers {
            if !layer.origin.rule.starts_with("tech.") {
                continue;
            }
            let onsets: BTreeSet<u64> = layer.events.iter().map(|event| event.at).collect();
            let onsets: Vec<u64> = onsets.into_iter().collect();
            for pair in onsets.windows(2) {
                assert!(pair[1] - pair[0] >= 12_000, "{key}: {}", layer.origin.rule);
            }
            // A plucked or struck melody's phrase heads may rise to
            // SHAPE_MOST of the gentle strength (S6d).
            let strongest = if layer.origin.rule == "tech.braam" {
                900
            } else if struck(&layer.voice_id)
                && matches!(layer.role, LayerRole::Melody | LayerRole::Ostinato)
            {
                (450.0 * SHAPE_MOST) as u16
            } else {
                450
            };
            // S6e: a main melody may be raised to the layers around it.
            let strongest = if layer.send_milli == inku_onpu_compose::focus::MAIN_SEND_MILLI {
                (f64::from(strongest) * inku_onpu_compose::focus::MAIN_STRENGTH_MOST).min(1000.0)
                    as u16
            } else {
                strongest
            };
            assert!(
                layer
                    .events
                    .iter()
                    .all(|event| event.velocity_milli <= strongest),
                "{key}: {}",
                layer.origin.rule
            );
            assert_ne!(layer.role, LayerRole::Noise, "{key}");
        }
        let stacked = onpu
            .layers
            .iter()
            .filter(|layer| layer.origin.rule == "tech.ostinato_build")
            .count();
        assert!(stacked <= 3, "{key}");
        assert!(
            onpu.tonic_shifts
                .iter()
                .all(|shift| shift.cents_x100 <= 20_000),
            "{key}"
        );
    }
}
