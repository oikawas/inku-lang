//! The S2a tests over the twelve saved works of `tests/fixtures/works/`
//! (layer A: what depends on the drawing is checked by invariants only).

use std::collections::BTreeSet;

use inku_onpu::{LayerRole, Onpu};
use inku_onpu_compose::digest::{canonical_json_bytes, onpu_digest};
use inku_onpu_compose::material::material_from_work_with_limit;
use inku_onpu_compose::select::material_pitches;
use inku_onpu_compose::{
    OnpuFromWorkInput, OnpuMaterial, mapping_asset, onpu_from_material, onpu_from_work_bytes,
    onpu_material_from_work, read_input, scales_asset,
};

const WORKS: [(&str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/works/w01_black_pen_circles.json"),
    ),
    (
        "w02",
        include_str!("fixtures/works/w02_one_red_circle.json"),
    ),
    ("w03", include_str!("fixtures/works/w03_many_marks.json")),
    (
        "w04",
        include_str!("fixtures/works/w04_background_draw.json"),
    ),
    (
        "w05",
        include_str!("fixtures/works/w05_composition_plan.json"),
    ),
    (
        "w06",
        include_str!("fixtures/works/w06_color_sequence.json"),
    ),
    (
        "w07",
        include_str!("fixtures/works/w07_old_brush_thick.json"),
    ),
    ("w08", include_str!("fixtures/works/w08_reserved.json")),
    ("w09", include_str!("fixtures/works/w09_washi_pencil.json")),
    ("w10", include_str!("fixtures/works/w10_grid_computer.json")),
    (
        "w11",
        include_str!("fixtures/works/w11_canvas_yellow_triangles.json"),
    ),
    ("w12", include_str!("fixtures/works/w12_english_arcs.json")),
];

fn input(key: &str) -> OnpuFromWorkInput {
    let text = WORKS.iter().find(|(name, _)| *name == key).unwrap().1;
    read_input(text.as_bytes()).unwrap()
}

fn all() -> Vec<(&'static str, OnpuFromWorkInput, OnpuMaterial, Onpu)> {
    WORKS
        .iter()
        .map(|(key, text)| {
            let input = read_input(text.as_bytes()).unwrap();
            let material = onpu_material_from_work(&input).unwrap();
            let onpu = onpu_from_material(&material).unwrap();
            (*key, input, material, onpu)
        })
        .collect()
}

/// T-MAT-1: as many instructions as the Score, every position on the grid,
/// no achromatic colour in the pitch set, a reserve marked `reserved`, at
/// most 64 marks an instruction, the tools of the older words renamed.
#[test]
fn t_mat_1_material_invariants() {
    let mapping = mapping_asset();
    for (key, input, material, _) in all() {
        let score = &input.request.score;
        assert_eq!(
            material.instructions.len(),
            score.instructions.len(),
            "{key}"
        );
        for (instruction, source) in material.instructions.iter().zip(&score.instructions) {
            assert!(instruction.marks.len() <= 64, "{key}");
            for mark in &instruction.marks {
                assert!(
                    mark.x_q <= 1024 && mark.y_q <= 1024 && mark.size_q <= 4096,
                    "{key}"
                );
            }
            let reserved = source.process == Some(inku_score::Process::Reserved);
            assert_eq!(instruction.geometry == "reserved", reserved, "{key}");
            if reserved {
                assert!(instruction.marks.is_empty(), "{key}");
            }
            assert!(
                ![
                    "rotring",
                    "crayon",
                    "brush_thin",
                    "brush_thick",
                    "burin",
                    "drypoint"
                ]
                .contains(&instruction.weight.as_str()),
                "{key}"
            );
        }
        let chromatic: BTreeSet<&str> = material
            .instructions
            .iter()
            .flat_map(|instruction| &instruction.marks)
            .map(|mark| mark.color.as_str())
            .filter(|color| !mapping.achromatic.iter().any(|name| name == color))
            .collect();
        if chromatic.is_empty() {
            assert!(material_pitches(&material, mapping).is_empty(), "{key}");
        }
    }
    // w07 was saved with the older brush_thick; w08 reserves its second shape.
    assert_eq!(material_of("w07").instructions[0].weight, "oil_paint");
    assert_eq!(material_of("w08").instructions[1].geometry, "reserved");
    // The title lines of w10 make two chunks.
    let w10 = material_of("w10");
    assert_eq!(w10.chunk_source, "ddl");
    assert_eq!(
        w10.instructions.iter().map(|i| i.chunk).collect::<Vec<_>>(),
        vec![Some(0), Some(1)]
    );
}

fn material_of(key: &str) -> OnpuMaterial {
    onpu_material_from_work(&input(key)).unwrap()
}

/// T-MAT-2: when the geometry export fails, the material is made from the
/// Score alone and says why.
#[test]
fn t_mat_2_failed_geometry_falls_back_to_the_score() {
    let material = material_from_work_with_limit(&input("w03"), mapping_asset(), 100).unwrap();
    assert!(
        material
            .diagnostics
            .contains(&"geometry_fallback:object_budget_exceeded".to_owned()),
        "{:?}",
        material.diagnostics
    );
    assert!(
        material
            .instructions
            .iter()
            .all(|i| i.geometry == "score_only")
    );
    assert!(material.instructions.iter().all(|i| !i.marks.is_empty()));
    onpu_from_material(&material).unwrap();
}

/// T-DET-1: the same input twice → the same material and Onpu bytes.
#[test]
fn t_det_1_same_input_same_bytes() {
    for (key, text) in WORKS {
        let first = onpu_from_work_bytes(text.as_bytes().to_vec());
        let second = onpu_from_work_bytes(text.as_bytes().to_vec());
        assert_eq!(first, second, "{key}");
        let input = read_input(text.as_bytes()).unwrap();
        assert_eq!(
            canonical_json_bytes(&onpu_material_from_work(&input).unwrap()).unwrap(),
            canonical_json_bytes(&onpu_material_from_work(&input).unwrap()).unwrap(),
            "{key}"
        );
    }
}

/// T-LOOP-1: every note inside the loop; every period L/k with k ≥ 1; grid
/// layers on a divisor of the bars; the swell closes; key changes return;
/// the ground sounds throughout and only the ground in the outer 10%.
#[test]
fn t_loop_1_loop_rules() {
    for (key, _, _, onpu) in all() {
        let length = onpu.cycle.length_samples;
        assert_eq!(
            length,
            u64::from(onpu.cycle.beat_samples)
                * u64::from(onpu.cycle.beats_per_bar)
                * u64::from(onpu.cycle.bars),
            "{key}"
        );
        let seconds = length as f64 / 48_000.0;
        assert!((165.0..=195.0).contains(&seconds), "{key}: {seconds}");
        for layer in &onpu.layers {
            assert!(layer.cycles_per_loop >= 1, "{key}");
            for event in &layer.events {
                assert!(event.at < length && event.dur > 0, "{key}");
            }
            if matches!(layer.role, LayerRole::Pulse | LayerRole::Ostinato) {
                assert_eq!(
                    u32::from(onpu.cycle.bars) % layer.cycles_per_loop,
                    0,
                    "{key}"
                );
            }
            let [enter, leave] = layer.window;
            if layer.origin.instruction_index.is_none() {
                assert_eq!(layer.window, [0, length], "{key}");
            } else {
                assert!(enter < leave, "{key}");
                assert!(
                    enter * 10 >= length && leave * 10 <= length * 9,
                    "{key}: {enter} {leave} {length}"
                );
                assert!(
                    u64::from(layer.window_fade_samples) * 2 <= leave - enter,
                    "{key}"
                );
            }
        }
        // The polymeter closes in the loop: its product divides the bars, so
        // both meters are at their start again at the seam.
        if let Some([a, b]) = onpu.form.polymeter {
            assert_eq!(
                u32::from(onpu.cycle.bars) % (u32::from(a) * u32::from(b)),
                0,
                "{key}"
            );
        }
        assert!(
            onpu.diagnostics
                .iter()
                .all(|diagnostic| diagnostic.code != "polymeter_bars_unaligned"),
            "{key}"
        );
        // Every repeating layer is the same one period later, across the seam
        // too (a note of the last period continues as one of the first). In
        // a rest layer's window (`process.reserved`, S2b) the hocket takes
        // out every second note on purpose; those positions are not checked.
        // The rest windows keep off the seam margins, so the seam is checked.
        let rests: Vec<[u64; 2]> = onpu
            .layers
            .iter()
            .filter(|layer| layer.role == LayerRole::Rest)
            .map(|layer| layer.window)
            .collect();
        let in_rest = |at: u64| {
            rests
                .iter()
                .any(|&[enter, leave]| (enter..=leave).contains(&at))
        };
        for layer in &onpu.layers {
            if layer.cycles_per_loop < 2 || layer.events.is_empty() {
                continue;
            }
            let period = length as f64 / f64::from(layer.cycles_per_loop);
            for event in &layer.events {
                let next = (event.at as f64 + period).round() as u64 % length;
                if in_rest(event.at) || in_rest(next) {
                    continue;
                }
                assert!(
                    layer.events.iter().any(|other| {
                        let gap = next.abs_diff(other.at);
                        gap.min(length - gap) <= 1 && other.degree == event.degree
                    }),
                    "{key}: layer {} at {}",
                    layer.id,
                    event.at
                );
            }
        }
        let swell = &onpu.swell;
        assert_eq!(swell.first().unwrap().at_milli, 0, "{key}");
        assert_eq!(swell.last().unwrap().at_milli, 1000, "{key}");
        assert_eq!(
            swell.first().unwrap().gain_milli,
            swell.last().unwrap().gain_milli,
            "{key}"
        );
        if let Some(last) = onpu.tonic_shifts.last() {
            assert_eq!(last.cents_x100, 0, "{key}");
        }
    }
}

/// The parent's ruling on the polymeter: golden (8:5) and vertical (4:7)
/// keep their polymeter by moving the tempo, and the loop closes it.
#[test]
fn t_loop_1_polymeter_closes_by_the_tempo() {
    for (key, product) in [("w06", 40), ("w12", 28), ("w09", 6), ("w11", 21)] {
        let onpu = onpu_from_material(&material_of(key)).unwrap();
        let [a, b] = onpu
            .form
            .polymeter
            .unwrap_or_else(|| panic!("{key} dropped its polymeter"));
        assert_eq!(u32::from(a) * u32::from(b), product, "{key}");
        assert_eq!(u32::from(onpu.cycle.bars) % product, 0, "{key}");
        let seconds = onpu.cycle.length_samples as f64 / 48_000.0;
        assert!((165.0..=195.0).contains(&seconds), "{key}: {seconds}");
    }
}

/// A polymeter no candidate tempo can close in 165–195 s (9:7: 63 bars of
/// seven beats need 136–160 BPM) is dropped, never left unaligned.
#[test]
fn t_loop_1_a_polymeter_that_cannot_close_is_dropped() {
    let form = inku_onpu_compose::form::loop_form([1.0 / 3.0; 3], Some([9, 7]));
    assert!(form.polymeter_dropped);
    assert_eq!(form.polymeter, None);
    assert_eq!(form.cycle.beats_per_bar, 4);
    let seconds = form.cycle.length_samples as f64 / 48_000.0;
    assert!((165.0..=195.0).contains(&seconds), "{seconds}");
}

/// T-MINL-1: a work of one instruction still has four layers besides the ground.
#[test]
fn t_minl_1_one_instruction_has_four_layers() {
    let material = material_of("w01");
    assert_eq!(material.instructions.len(), 1);
    let onpu = onpu_from_material(&material).unwrap();
    let besides_ground = onpu
        .layers
        .iter()
        .filter(|layer| layer.origin.instruction_index.is_some())
        .count();
    assert!(besides_ground >= 4, "{besides_ground}");
}

/// T-SEL-1: a black-only work chooses among many traditions as its seed
/// changes (12 seeds, four traditions or more).
#[test]
fn t_sel_1_seeds_spread_the_traditions_of_a_black_work() {
    let material = material_of("w01");
    assert!(material_pitches(&material, mapping_asset()).is_empty());
    let traditions: BTreeSet<String> = (0..12_u64)
        .map(|seed| {
            let mut varied = material.clone();
            varied.seed = inku_onpu::DecimalSeed(inku_onpu_compose::digest::onpu_seed(
                &material.score_digest,
                Some(i128::from(seed)),
                None,
            ));
            onpu_from_material(&varied).unwrap().tuning.tradition
        })
        .collect();
    assert!(traditions.len() >= 4, "{traditions:?}");
    assert!(scales_asset().scales.len() >= traditions.len());
}

/// T-LIM-1: the work with 515 marks stays within the event limit, and the
/// thinning is reported.
#[test]
fn t_lim_1_many_marks_stay_within_the_limits() {
    let material = material_of("w03");
    assert!(
        material
            .diagnostics
            .iter()
            .any(|detail| detail.starts_with("marks_thinned:")),
        "{:?}",
        material.diagnostics
    );
    let onpu = onpu_from_material(&material).unwrap();
    let events: usize = onpu.layers.iter().map(|layer| layer.events.len()).sum();
    assert!(events <= inku_onpu::MAX_EVENTS, "{events}");
    assert!(onpu.layers.len() <= inku_onpu::MAX_LAYERS);
}

/// The Onpu and the material read back as written; the Onpu's provenance
/// names its material.
#[test]
fn onpu_and_material_read_back() {
    for (key, _, material, onpu) in all() {
        let text = serde_json::to_vec(&onpu).unwrap();
        assert_eq!(
            serde_json::from_slice::<Onpu>(&text).unwrap(),
            onpu,
            "{key}"
        );
        let text = serde_json::to_vec(&material).unwrap();
        assert_eq!(
            serde_json::from_slice::<OnpuMaterial>(&text).unwrap(),
            material,
            "{key}"
        );
        assert_eq!(
            onpu.provenance.material_digest,
            inku_onpu_compose::digest::material_digest(&material).unwrap(),
            "{key}"
        );
        assert_eq!(onpu.seed, material.seed, "{key}");
        assert!(!onpu_digest(&onpu).unwrap().is_empty());
    }
}

/// The boundary answers a broken input with its code, never a panic.
#[test]
fn the_boundary_names_what_failed() {
    let code = |bytes: &[u8]| -> String {
        let answer: serde_json::Value =
            serde_json::from_slice(&onpu_from_work_bytes(bytes.to_vec())).unwrap();
        answer["error"].as_str().unwrap_or("").to_owned()
    };
    assert_eq!(code(b"not json"), "invalid_onpu_input");
    assert_eq!(code(br#"{"request":{}}"#), "invalid_onpu_input");
    let mut work: serde_json::Value = serde_json::from_str(WORKS[0].1).unwrap();
    work["request"]["score"]["instructions"] = serde_json::json!("three circles");
    assert_eq!(code(work.to_string().as_bytes()), "score_unreadable");
    let mut work: serde_json::Value = serde_json::from_str(WORKS[0].1).unwrap();
    work["surplus"] = serde_json::json!(1);
    assert_eq!(code(work.to_string().as_bytes()), "invalid_onpu_input");
}

/// S4: the input's nesting and its number of tokens are bounded before it is
/// parsed (`input_budget_exceeded`); a saved work is far inside both.
#[test]
fn the_boundary_bounds_the_nesting_and_the_tokens() {
    use inku_onpu_compose::{MAX_INPUT_DEPTH, MAX_INPUT_TOKENS};
    let code = |bytes: Vec<u8>| -> String {
        let answer: serde_json::Value =
            serde_json::from_slice(&onpu_from_work_bytes(bytes)).unwrap();
        answer["error"].as_str().unwrap_or("").to_owned()
    };
    let mut work: serde_json::Value = serde_json::from_str(WORKS[0].1).unwrap();
    let mut deep = serde_json::json!(0);
    for _ in 0..MAX_INPUT_DEPTH {
        deep = serde_json::json!([deep]);
    }
    work["surplus"] = deep;
    assert_eq!(code(work.to_string().into_bytes()), "input_budget_exceeded");
    // A bracket inside a string is not nesting.
    let mut work: serde_json::Value = serde_json::from_str(WORKS[0].1).unwrap();
    work["ddl"] = serde_json::json!("[".repeat(MAX_INPUT_DEPTH * 2));
    assert!(code(work.to_string().into_bytes()).is_empty());
    let mut work: serde_json::Value = serde_json::from_str(WORKS[0].1).unwrap();
    work["surplus"] = serde_json::json!(vec![0; MAX_INPUT_TOKENS]);
    assert_eq!(code(work.to_string().into_bytes()), "input_budget_exceeded");
}
