//! The S2b rules (PLAN §6.5): figures, surfaces, arrangement, processes and
//! motion. T-MAP-2 changes one field of a frozen material (layer B, the seed
//! held) and checks that only what that field should move moves.

use std::collections::{BTreeMap, BTreeSet};

use inku_onpu::{LayerRole, Onpu};
use inku_onpu_compose::rules::motif::euclid;
use inku_onpu_compose::{OnpuMaterial, onpu_from_material, onpu_material_from_work, read_input};
use serde_json::{Value, json};

const W05: &str = include_str!("fixtures/materials/w05.json");
const W07: &str = include_str!("fixtures/materials/w07.json");

fn compose(material: &Value) -> Onpu {
    let material: OnpuMaterial = serde_json::from_value(material.clone()).unwrap();
    onpu_from_material(&material).unwrap()
}

fn base(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The paths at which two Onpu differ, records (`provenance`,
/// `diagnostics`) left out. A layer's events compare as a multiset per field
/// (`layers[2].events.at`), so moving one note does not mark the others.
/// S6e: the nature layers (one or, for waves, two, drawn by the material's
/// colours and grounds) are left out too.
fn differences(left: &Onpu, right: &Onpu) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut left = serde_json::to_value(left).unwrap();
    let mut right = serde_json::to_value(right).unwrap();
    for value in [&mut left, &mut right] {
        let object = value.as_object_mut().unwrap();
        object.remove("provenance");
        object.remove("diagnostics");
        if let Some(Value::Array(layers)) = object.get_mut("layers") {
            layers.retain(|layer| layer["origin"]["rule"] != "ground.nature");
            for layer in layers.iter_mut() {
                layer.as_object_mut().unwrap().remove("id");
            }
        }
    }
    walk(&left, &right, String::new(), &mut out);
    out
}

fn walk(left: &Value, right: &Value, path: String, out: &mut BTreeSet<String>) {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                let next = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => walk(x, y, next, out),
                    _ => {
                        out.insert(next);
                    }
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if path.ends_with(".events") => {
            if a.len() != b.len() {
                out.insert(format!("{path}.len"));
            }
            for field in ["at", "dur", "degree", "detune_cents_x100", "velocity_milli"] {
                let column = |events: &[Value]| {
                    let mut values: Vec<i64> = events
                        .iter()
                        .map(|event| event[field].as_i64().unwrap())
                        .collect();
                    values.sort_unstable();
                    values
                };
                if column(a) != column(b) {
                    out.insert(format!("{path}.{field}"));
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.insert(format!("{path}.len"));
                return;
            }
            for (index, (x, y)) in a.iter().zip(b).enumerate() {
                walk(x, y, format!("{path}[{index}]"), out);
            }
        }
        _ => {
            if left != right {
                out.insert(path);
            }
        }
    }
}

/// The ids of the layers of instruction 0 made from its figure (the figure,
/// its echoes and its octave copies; not the filled shape's held pad).
fn figure_layers(onpu: &Onpu) -> Vec<usize> {
    onpu.layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| {
            layer.origin.instruction_index == Some(0)
                && layer.origin.rule != "form.min_layers.sustain"
        })
        .map(|(index, _)| index)
        .collect()
}

/// Every difference is one of `fields` of instruction 0's figure layers, and
/// there is at least one.
fn assert_only_figure_fields(name: &str, before: &Onpu, after: &Onpu, fields: &[&str]) {
    let differences = differences(before, after);
    assert!(!differences.is_empty(), "{name}: nothing changed");
    let allowed: BTreeSet<String> = figure_layers(before)
        .into_iter()
        .flat_map(|layer| {
            fields
                .iter()
                .map(move |field| format!("layers[{layer}].{field}"))
        })
        .collect();
    let stray: Vec<&String> = differences.difference(&allowed).collect();
    assert!(stray.is_empty(), "{name}: {stray:?}");
}

fn with_field(material: &Value, field: &str, value: Value) -> Value {
    let mut changed = material.clone();
    changed["instructions"][0][field] = value;
    changed
}

/// The events of the layers of each (rule, instruction), in order.
/// S6e: the main melody's notes without their strengths (it is raised to
/// the strength of the layers around it, `focus::lift_main`).
fn events_by_origin(onpu: &Onpu) -> BTreeMap<(String, Option<u32>, usize), Value> {
    let mut seen: BTreeMap<(String, Option<u32>), usize> = BTreeMap::new();
    onpu.layers
        .iter()
        .map(|layer| {
            let key = (layer.origin.rule.clone(), layer.origin.instruction_index);
            let nth = seen.entry(key.clone()).or_default();
            *nth += 1;
            let mut events = serde_json::to_value(&layer.events).unwrap();
            if layer.send_milli == inku_onpu_compose::focus::MAIN_SEND_MILLI {
                for event in events.as_array_mut().unwrap() {
                    event.as_object_mut().unwrap().remove("velocity_milli");
                }
            }
            ((key.0, key.1, *nth), events)
        })
        .collect()
}

/// T-MAP-2, the fields read per note: each moves only its own quantity of
/// the instruction's figure layers.
#[test]
fn t_map_2_one_field_moves_only_its_own_quantity() {
    let material = base(W05);
    let before = compose(&material);
    let cases: [(&str, &str, Value, &[&str]); 7] = [
        // On the harmony side a note's length decides whether it is pulled
        // to the chord (S6c), so the gate may move a degree too.
        (
            "style",
            "style",
            json!("dotted"),
            &["events.dur", "events.degree"],
        ),
        (
            "dash_dot",
            "style",
            json!("dash_dot"),
            &["events.dur", "events.degree"],
        ),
        ("path", "path", json!("diagonal"), &["events.degree"]),
        ("wave", "path", json!("wave"), &["events.degree"]),
        (
            "fade",
            "fade",
            json!("directional"),
            &["events.velocity_milli"],
        ),
        (
            "rhythm",
            "rhythm_spacing",
            json!("syncopated"),
            // The onsets move, and with them a plucked melody's phrases
            // and its strengths (S6d).
            &["events.at", "events.dur", "events.velocity_milli"],
        ),
        (
            "variation",
            "variation",
            json!({"amplitude": "medium", "frequency": "slow", "quality": "wave",
                   "dimensions": ["position_y"]}),
            // A plucked string whose pitch moves may take the buzzing
            // bridge (`pluck.sawari`, S6b).
            &["motion", "voice_id"],
        ),
    ];
    for (name, field, value, fields) in cases {
        let after = compose(&with_field(&material, field, value));
        assert_only_figure_fields(name, &before, &after, fields);
    }
    // A vertical layout sounds each period's notes together: fewer notes.
    let after = compose(&with_field(&material, "layout", json!("vertical")));
    assert_only_figure_fields(
        "layout",
        &before,
        &after,
        &[
            "events.len",
            "events.at",
            "events.dur",
            "events.degree",
            "events.detune_cents_x100",
            "events.velocity_milli",
        ],
    );
    // Check every chord on its original grid, including the window-local
    // rests. The complete pattern now repeats once per loop.
    let figure = figure_layers(&after)[0];
    let onsets: BTreeSet<u64> = after.layers[figure]
        .events
        .iter()
        .map(|event| event.at)
        .collect();
    let onsets: Vec<u64> = onsets.into_iter().collect();
    let period = 2 * u64::from(after.cycle.beat_samples) * u64::from(after.cycle.beats_per_bar);
    let [enter, leave] = after.layers[figure].window;
    let expected: Vec<_> = (0..after.cycle.length_samples)
        .step_by(period as usize)
        .filter(|&at| !(enter..leave).contains(&at) || ((at - enter) / period).is_multiple_of(2))
        .collect();
    assert_eq!(
        onsets, expected,
        "one chord per period except the alternating rests"
    );
}

/// T-MAP-2, the colour: the pitch moves (the tuning or the figure's
/// degrees), the time does not.
#[test]
fn t_map_2_colour_moves_pitch_only() {
    let material = base(W05);
    let mut blue = with_field(&material, "color", json!("blue"));
    for mark in blue["instructions"][0]["marks"].as_array_mut().unwrap() {
        mark["color"] = json!("blue");
    }
    let before = compose(&material);
    let after = compose(&blue);
    let differences = differences(&before, &after);
    assert!(!differences.is_empty());
    for path in &differences {
        assert!(
            path.starts_with("tuning.")
                || path.ends_with(".events.degree")
                || path.ends_with(".events.detune_cents_x100"),
            "{path}"
        );
    }
}

/// A layer's rule, voice, role and the pitches it plays.
type OwnLayer = (String, String, LayerRole, BTreeSet<(i16, i32)>);

/// T-MAP-2, the ground: the space moves; the tuning, and the rules, voices
/// and pitches of the instruction's own layers stay. The ground's absorption
/// is also a term of the phase-loop weight (PLAN §7.4), so the technique
/// weights move, and with them the tempo, the loop's bars and the windows
/// (for w05, paper → washi changes the tempo); the notes then repeat a
/// different number of times, but on the same pitches. Since S2c the weights
/// also choose the techniques' rules: washi strengthens the phase loops
/// (§7.1), so `tech.phase_loops` adds its loops, and `form.min_layers`,
/// which fills up to four layers, adds fewer. Those two are compared apart.
#[test]
fn t_map_2_ground_moves_the_space() {
    let material = base(W05);
    let mut washi = material.clone();
    washi["ground"] = json!("washi");
    washi["absorb_milli"] = json!(2200);
    washi["tooth_milli"] = json!(500);
    let before = compose(&material);
    let after = compose(&washi);
    let differences = differences(&before, &after);
    assert!(differences.iter().any(|path| path.starts_with("space.")));
    assert!(differences.iter().all(|path| !path.starts_with("tuning.")));
    // The instruction's own layers and the ground, in order.
    let own = |onpu: &Onpu| -> Vec<OwnLayer> {
        onpu.layers
            .iter()
            .filter(|layer| {
                !layer.origin.rule.starts_with("tech.")
                    && !layer.origin.rule.starts_with("form.min_layers")
                    // The ground's nature sound follows the ground (S6d).
                    && layer.origin.rule != "ground.nature"
            })
            .map(|layer| {
                (
                    layer.origin.rule.clone(),
                    layer.voice_id.clone(),
                    layer.role,
                    layer
                        .events
                        .iter()
                        .map(|event| (event.degree, event.detune_cents_x100))
                        .collect(),
                )
            })
            .collect()
    };
    assert_eq!(own(&before), own(&after));
    let techniques = |onpu: &Onpu| -> BTreeSet<String> {
        onpu.layers
            .iter()
            .filter(|layer| layer.origin.rule.starts_with("tech."))
            .map(|layer| layer.origin.rule.clone())
            .collect()
    };
    let added: Vec<String> = techniques(&after)
        .difference(&techniques(&before))
        .cloned()
        .collect();
    assert_eq!(added, vec!["tech.phase_loops".to_owned()]);
    assert!(techniques(&before).is_subset(&techniques(&after)));
    assert_eq!(before.space.ground, "paper");
    assert_eq!(after.space.ground, "washi");
    assert!(after.space.reverb_send_milli > before.space.reverb_send_milli);
}

/// T-MAP-2, the processes and the surface add layers; the layers there were
/// keep their notes (but those `form.min_layers` adds to reach four layers,
/// which the added layers make fewer).
#[test]
fn t_map_2_added_layers_keep_the_others() {
    // A plucked circle now rests on alternate periods relative to its
    // window, which adding echoes moves. Isolate the additive rule with strings.
    let material = with_field(&base(W05), "weight", json!("oil_paint"));
    let before = compose(&material);
    let old = events_by_origin(&before);
    for (field, value, rule, added) in [
        ("process", json!("restated"), "process.restated", 2),
        (
            "surface",
            json!({"texture": "solid", "density_milli": 500, "scale_milli": 1000,
                   "direction": "none", "spacing_gradient": "none", "tone_steps": 0}),
            "texture.pad",
            1,
        ),
    ] {
        let after = compose(&with_field(&material, field, value));
        let new = events_by_origin(&after);
        assert_eq!(
            new.keys().filter(|key| key.0 == rule).count(),
            added,
            "{rule}"
        );
        for (key, events) in &old {
            if !key.0.starts_with("form.min_layers") {
                assert_eq!(new.get(key), Some(events), "{rule}: {key:?}");
            }
        }
    }
    // The echoes share their figure's window, softer and later.
    let after = compose(&with_field(&material, "process", json!("restated")));
    let figure = &after.layers[figure_layers(&after)[0]];
    let echoes: Vec<_> = after
        .layers
        .iter()
        .filter(|layer| layer.origin.rule == "process.restated")
        .collect();
    for echo in echoes {
        assert_eq!(echo.window, figure.window);
        let loudest = |layer: &inku_onpu::Layer| {
            layer
                .events
                .iter()
                .map(|event| event.velocity_milli)
                .max()
                .unwrap()
        };
        assert!(loudest(echo) < loudest(figure));
    }
}

/// A slanted line glides from its start's pitch to its end's; a level line
/// holds one note.
#[test]
fn a_slanted_line_glides_and_a_level_line_holds() {
    let material = base(W07);
    let level = compose(&material);
    let level_layer = &level.layers[figure_layers(&level)[0]];
    assert_eq!(level_layer.origin.rule, "motif.sustain");
    assert!(
        level_layer
            .events
            .iter()
            .all(|event| event.detune_cents_x100 == 0)
    );
    let mut slanted = material.clone();
    for mark in slanted["instructions"][0]["marks"].as_array_mut().unwrap() {
        let ends = mark["ends_q"].as_array().unwrap().clone();
        mark["ends_q"] = json!([ends[0], 900, ends[2], 100]);
    }
    let glide = compose(&slanted);
    let glide_layer = &glide.layers[figure_layers(&glide)[0]];
    assert_eq!(glide_layer.origin.rule, "motif.gliss");
    let detunes: BTreeSet<i32> = glide_layer
        .events
        .iter()
        .map(|event| event.detune_cents_x100)
        .collect();
    assert!(detunes.len() > 2, "{detunes:?}");
    assert!(detunes.iter().all(|&detune| detune >= 0), "rising");
}

fn instruction(primitive: &str, index: u32, extra: &[(&str, Value)]) -> Value {
    let material = base(W05);
    let mut instruction = material["instructions"][0].clone();
    instruction["index"] = json!(index);
    instruction["primitive"] = json!(primitive);
    instruction["marks"] = json!(instruction["marks"].as_array().unwrap()[..3]);
    for (field, value) in extra {
        instruction[*field] = value.clone();
    }
    instruction
}

fn surface(texture: &str, direction: &str, gradient: &str) -> Value {
    json!({"texture": texture, "density_milli": 600, "scale_milli": 1000,
           "direction": direction, "spacing_gradient": gradient, "tone_steps": 3})
}

/// Every figure, surface and process of §6.5 S2b makes its rule's layer (or,
/// for the two that need S3b's voice parameters, records the deferral), and
/// the loop rules hold for all of them.
#[test]
fn every_s2b_rule_makes_its_layer() {
    let mut figures = base(W05);
    let slanted = {
        let mut line = instruction("line", 6, &[]);
        for mark in line["marks"].as_array_mut().unwrap() {
            mark["ends_q"] = json!([100, 200, 600, 800]);
        }
        line
    };
    figures["instructions"] = json!([
        instruction("circle", 0, &[]),
        instruction("ellipse", 1, &[]),
        instruction("triangle", 2, &[]),
        instruction("square", 3, &[]),
        instruction("polygon", 4, &[("sides", json!(6))]),
        instruction("line", 5, &[]),
        slanted,
        instruction("arc", 7, &[]),
        instruction("arc", 8, &[("arc_form", json!("crescent"))]),
        instruction("free_line", 9, &[]),
        instruction("point", 10, &[]),
        instruction("cloudform", 11, &[]),
        instruction("circle", 12, &[("process", json!("restated"))]),
        instruction("circle", 13, &[("process", json!("scraped"))]),
        instruction("circle", 14, &[("carve", json!("bright"))]),
        instruction(
            "circle",
            15,
            &[
                ("geometry", json!("reserved")),
                ("process", json!("reserved")),
                ("marks", json!([]))
            ]
        ),
    ]);
    let mut surfaces = base(W05);
    let textures = [
        ("solid", "vertical", "none"),
        ("sweep", "diagonal_rising", "none"),
        ("wash", "diagonal_falling", "none"),
        ("brushmarks", "none", "none"),
        ("grain", "none", "none"),
        ("paper_grain", "none", "none"),
        ("stipple", "none", "coarse_to_dense"),
        ("hatch", "none", "dense_to_coarse"),
        ("crosshatch", "none", "coarse_to_dense"),
        ("aquatint", "none", "none"),
        ("bleed", "none", "none"),
    ];
    surfaces["instructions"] = Value::Array(
        textures
            .iter()
            .enumerate()
            .map(|(index, (texture, direction, gradient))| {
                instruction(
                    "point",
                    index as u32,
                    &[("surface", surface(texture, direction, gradient))],
                )
            })
            .collect(),
    );

    let mut rules = BTreeSet::new();
    let mut deferred = BTreeSet::new();
    for material in [&figures, &surfaces] {
        let onpu = compose(material);
        assert!(
            onpu.diagnostics
                .iter()
                .all(|diagnostic| diagnostic.code != "layer_dropped_for_limit"),
            "{:?}",
            onpu.diagnostics
        );
        // S6e: a layer the cap on layers at once took out was made too.
        for diagnostic in &onpu.diagnostics {
            if diagnostic.code == "melodic_cap" {
                let names = diagnostic.detail.split(';').next().unwrap_or("");
                for name in names.split(',') {
                    rules.insert(name.split(':').next().unwrap_or("").to_owned());
                }
            }
        }
        for layer in &onpu.layers {
            rules.insert(layer.origin.rule.clone());
            if layer.origin.rule == "texture.grain" {
                assert!(matches!(
                    layer.procedural,
                    Some(inku_onpu::Procedural::Grain {
                        grain_samples: 4320,
                        ..
                    })
                ));
            }
            if matches!(layer.role, LayerRole::Pulse | LayerRole::Ostinato) {
                assert_eq!(
                    u32::from(onpu.cycle.bars) % layer.cycles_per_loop,
                    0,
                    "{}",
                    layer.origin.rule
                );
            }
            for event in &layer.events {
                assert!(event.at < onpu.cycle.length_samples && event.dur > 0);
            }
        }
        for diagnostic in &onpu.diagnostics {
            if diagnostic.code == "rule_deferred" {
                deferred.insert(diagnostic.detail.split(':').next().unwrap().to_owned());
            }
        }
        let synth = inku_onpu::Synth::new(&onpu);
        assert!(synth.is_ok(), "{:?}", synth.err());
    }
    for rule in [
        "motif.ostinato.closed",
        "motif.ostinato.pair",
        "motif.group.n",
        "motif.sustain",
        "motif.gliss",
        "motif.arch",
        "motif.half_arch",
        "motif.walk",
        "motif.points",
        "motif.cloud",
        "process.restated",
        "process.reserved",
        "texture.pad",
        "texture.swell",
        "texture.tremolo_steps",
        "texture.grain",
        "texture.points",
        "texture.pulse",
        "texture.cross_pulse",
        "texture.dark_cluster",
        "texture.pad_wet",
    ] {
        assert!(rules.contains(rule), "{rule}: {rules:?}");
    }
    // S3b: no rule is deferred any more. process.scraped reverses the
    // attack of its instruction's layers (only theirs); carve.bright cuts
    // the carved figure's pitch out of the ground drone by 12 dB.
    assert!(deferred.is_empty(), "{deferred:?}");
    let onpu = compose(&figures);
    let scraped: Vec<&inku_onpu::Layer> = onpu
        .layers
        .iter()
        .filter(|layer| layer.reverse_attack)
        .collect();
    assert!(
        scraped
            .iter()
            .all(|layer| layer.origin.instruction_index == Some(13))
    );
    // S6e: the cap on layers at once may take the scraped figure out of
    // the crowd of fourteen; alone, its own layer swells to its ends.
    let mut alone = figures.clone();
    let mut figure = figures["instructions"][13].clone();
    assert_eq!(figure["index"], 13);
    figure["index"] = json!(0);
    alone["instructions"] = json!([figure]);
    let scraped_alone = compose(&alone)
        .layers
        .iter()
        .filter(|layer| layer.origin.instruction_index == Some(0))
        .map(|layer| layer.reverse_attack)
        .collect::<Vec<_>>();
    assert!(scraped_alone.iter().any(|reversed| *reversed));
    let drone = &onpu.layers[0];
    assert_eq!(drone.origin.rule, "ground.drone");
    assert_eq!(drone.notches.len(), 1);
    assert_eq!(drone.notches[0].depth_cdb, -1200);
    assert!(
        onpu.layers[1..]
            .iter()
            .all(|layer| layer.notches.is_empty())
    );
}

/// A reserve (`process.reserved`) is a rest layer; the layers sounding in
/// its window give up every second note there (the hocket of w08).
#[test]
fn a_reserve_takes_every_second_note_in_its_window() {
    let material: OnpuMaterial =
        serde_json::from_str(include_str!("fixtures/materials/w08.json")).unwrap();
    let onpu = onpu_from_material(&material).unwrap();
    let rest = onpu
        .layers
        .iter()
        .find(|layer| layer.role == LayerRole::Rest)
        .expect("a rest layer");
    assert_eq!(rest.origin.rule, "process.reserved");
    assert!(rest.events.is_empty());
    let taken: usize = onpu
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "hocket")
        .map(|diagnostic| diagnostic.detail.parse().unwrap())
        .expect("hocket diagnostic");
    assert!(taken > 0);
    // In the rest window (and the figure's own), the figure keeps about half
    // the notes it has a sample elsewhere in the loop (its events are written
    // over the whole loop; the window only silences them).
    let figure = onpu
        .layers
        .iter()
        .find(|layer| layer.origin.rule == "motif.ostinato.closed")
        .unwrap();
    let [enter, leave] = rest.window;
    let [own_enter, own_leave] = figure.window;
    let (low, high) = (enter.max(own_enter), leave.min(own_leave));
    assert!(low < high);
    let inside = figure
        .events
        .iter()
        .filter(|event| (low..high).contains(&event.at))
        .count() as f64;
    let outside = figure.events.len() as f64 - inside;
    let length = onpu.cycle.length_samples as f64;
    let span = (high - low) as f64;
    let rate_inside = inside / span;
    let rate_outside = outside / (length - span);
    assert!(
        (rate_inside / rate_outside - 0.5).abs() < 0.1,
        "{rate_inside} {rate_outside}"
    );
}

/// The Euclidean rhythm spreads its onsets evenly from pulse 0.
#[test]
fn euclid_spreads_the_onsets() {
    let pattern = |onsets, pulses| -> String {
        (0..pulses)
            .map(|index| {
                if euclid(onsets, pulses, index) {
                    'x'
                } else {
                    '.'
                }
            })
            .collect()
    };
    assert_eq!(pattern(3, 8), "x..x..x.");
    assert_eq!(pattern(5, 8), "x.x.xx.x");
    assert_eq!(pattern(3, 6), "x.x.x.");
    assert_eq!(pattern(5, 6), "x.xxxx");
}

/// Layer A: an open drawn path (a line, an arc) records its two ends; a
/// circle records none.
#[test]
fn open_paths_record_their_ends() {
    for (key, text, open) in [
        (
            "w07",
            include_str!("fixtures/works/w07_old_brush_thick.json"),
            true,
        ),
        (
            "w12",
            include_str!("fixtures/works/w12_english_arcs.json"),
            true,
        ),
        (
            "w01",
            include_str!("fixtures/works/w01_black_pen_circles.json"),
            false,
        ),
    ] {
        let input = read_input(text.as_bytes()).unwrap();
        let material = onpu_material_from_work(&input).unwrap();
        for mark in &material.instructions[0].marks {
            assert_eq!(mark.ends_q.is_some(), open, "{key}");
            assert!(mark.axes_q.is_none(), "{key}");
            if let Some(ends) = mark.ends_q {
                assert!(ends.iter().all(|&value| value <= 1024), "{key}");
            }
        }
    }
}
