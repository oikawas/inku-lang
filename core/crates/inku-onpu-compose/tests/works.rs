//! The S2a tests over the twelve saved works of `tests/fixtures/works/`
//! (layer A: what depends on the drawing is checked by invariants only).

mod common;

use std::collections::BTreeSet;

use inku_onpu::Onpu;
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

/// T-LOOP-1 over the twelve works ([`common::check_loop`]).
#[test]
fn t_loop_1_loop_rules() {
    for (key, _, _, onpu) in all() {
        common::check_loop(key, &onpu);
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
            let mut work = input("w01");
            work.request.options.render_seed = Some(i128::from(seed));
            let varied = onpu_material_from_work(&work).unwrap();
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

#[test]
fn a_path_is_one_material_instruction_like_a_segment() {
    use inku_ddl::{
        MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage,
        ScoreLoweringContext, compile_ddl_to_score_with_resources,
    };
    for via in ["", "から横0.7、縦0.3"] {
        let source =
            format!("「角」（横0.3、縦0.3{via}から横0.7、縦0.7まで）に、黒い点を8つ並べる。");
        let mut work = input("w01");
        let doc =
            NormalizedDdlDocument::new(source.clone(), ResolvedInstructionLanguage::Ja, vec![])
                .unwrap();
        let result = compile_ddl_to_score_with_resources(
            doc,
            &[],
            Some(23),
            MacroExpansionLimits {
                max_invocations: 8,
                max_depth: 8,
                max_evaluation_steps: 64,
                max_nodes_per_invocation: 32,
                max_total_nodes: 64,
            },
            ScoreLoweringContext::resolve("square", inku_score::Color::White).unwrap(),
            inku_score::ScoreErrorPolicy::Stop,
            work.hard_policy.clone(),
            work.operational_budget,
        );
        work.request.score = result
            .score()
            .unwrap_or_else(|| panic!("{result:?}"))
            .clone();
        work.ddl = Some(source);
        work.language = Some("ja".into());
        let material = onpu_material_from_work(&work).unwrap();
        assert_eq!(material.instructions.len(), 1);
        assert_eq!(material.instructions[0].geometry, "performed");
        assert_eq!(material.instructions[0].marks.len(), 8);
    }
}

#[test]
fn a_titled_scene_in_a_range_has_performed_music() {
    use inku_ddl::{
        MacroDefinition, MacroExpansionLimits, MacroLock, NormalizedDdlDocument,
        ResolvedInstructionLanguage, ScoreLoweringContext, compile_ddl_to_score_with_resources,
    };
    let def=MacroDefinition::from_json(r#"{"schema":"inku.macro-definition.v2","namespace":"Test","id":"Boat","names":{"ja":["舟"],"en":["boat"]},"kind":"scene","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"color":{"expr":"semantic_ref","category":"color","id":"black"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"count":{"expr":"integer","value":1}}}]}"#).unwrap();
    let id = def.identity().unwrap();
    let lock = MacroLock::new(
        id.qualified_name(),
        id.version(),
        format!("sha256:{}", id.full_digest_hex()),
    )
    .unwrap()
    .with_aliases(def.alias_qualified_names())
    .unwrap();
    let source = "「舟の朝」\n「沖」（横0〜1、縦0〜1/3）に、｛舟｝を置く。";
    let doc =
        NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, vec![lock]).unwrap();
    let mut work = input("w01");
    let result = compile_ddl_to_score_with_resources(
        doc,
        &[def],
        Some(23),
        MacroExpansionLimits {
            max_invocations: 8,
            max_depth: 8,
            max_evaluation_steps: 64,
            max_nodes_per_invocation: 32,
            max_total_nodes: 64,
        },
        ScoreLoweringContext::resolve("square", inku_score::Color::White).unwrap(),
        inku_score::ScoreErrorPolicy::Stop,
        work.hard_policy.clone(),
        work.operational_budget,
    );
    work.request.score = result.score().expect("scene").clone();
    assert_eq!(work.request.score.placement_groups.len(), 1);
    work.ddl = Some(source.to_owned());
    work.language = Some("ja".into());
    let material = onpu_material_from_work(&work).unwrap();
    assert_eq!(material.instructions[0].geometry, "performed");
    onpu_from_material(&material).unwrap();
}

#[test]
fn saved_portrait_uses_the_rounded_down_canvas() {
    let mut w = input("w12");
    w.request.options.canvas.width = 562.;
    let m = onpu_material_from_work(&w).unwrap();
    assert_eq!(m.canvas_ratio, [5, 9]);
    let score = onpu_from_material(&m).unwrap();
    assert_eq!(
        (score.seed.0, onpu_digest(&score).unwrap()),
        (
            14315741823210067899,
            "a154eba57a6b10ced54107f30eac875897fbce90b077d3ef4c1061c7c050eed4".to_owned()
        )
    );
}

fn circles(xs: &[f64], radius: f64, color: &str, weight: &str) -> OnpuMaterial {
    use serde_json::{Value, json};
    let mut work: Value = serde_json::from_str(WORKS[1].1).unwrap();
    work["request"]["options"]["canvas"]["width"] = json!(1600.0);
    let source = &work["request"]["score"]["instructions"][0];
    let instructions: Vec<_> = xs
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let mut c = source.clone();
            let point = json!([x, 0.5, x, 0.5]);
            c["at"]["region"] = point.clone();
            c["arrangement"]["resolved"]["anchor"]["region"] = point;
            c["arrangement"]["resolved"]["owner"]["instruction_index"] = json!(i);
            c["color"] = json!(color);
            c["weight"] = json!(weight);
            c["radius"] = json!(radius);
            c
        })
        .collect();
    work["request"]["score"]["instructions"] = json!(instructions);
    let m = onpu_material_from_work(&serde_json::from_value(work).unwrap()).unwrap();
    assert!(
        m.instructions.iter().all(|i| i.geometry == "performed"),
        "{:?}",
        m.diagnostics
    );
    m
}

#[test]
fn position_and_size_do_not_choose_the_scale_but_colour_and_tool_seed_it() {
    let a = circles(&[0.25, 0.75], 0.1, "red", "pen");
    let b = circles(&[0.25, 0.62], 0.1, "red", "pen");
    let g = a.gaze_structure.as_ref().unwrap();
    assert_eq!((g.width_q, g.height_q), (1638, 1024));
    assert_eq!(g.sym_pairs, [[0, 1]]);
    assert!(b.gaze_structure.as_ref().unwrap().sym_pairs.is_empty());
    let before = onpu_from_material(&a).unwrap();
    for changed in [b, circles(&[0.25, 0.75], 0.16, "red", "pen")] {
        assert_ne!(a.score_digest, changed.score_digest);
        assert_eq!(a.seed, changed.seed);
        let after = onpu_from_material(&changed).unwrap();
        assert_eq!(before.tuning.scale_id, after.tuning.scale_id);
        assert_eq!(before.tuning.tonic_millihz, after.tuning.tonic_millihz);
    }
    assert_ne!(a.seed, circles(&[0.25, 0.75], 0.1, "blue", "pen").seed);
    assert_ne!(
        a.seed,
        circles(&[0.25, 0.75], 0.1, "red", "watercolor").seed
    );
}

#[test]
fn octave_rests_start_at_the_window_and_leave_the_main_and_gliss_alone() {
    use inku_onpu_compose::{focus::MAIN_SEND_MILLI, gaze, rules::RuleContext};
    let m = circles(&[0.25, 0.75], 0.1, "red", "pen");
    let c = RuleContext {
        seed: 7,
        length: 320000,
        degrees: 7,
        beat_samples: 10000,
        beats_per_bar: 4,
        bars: 8,
        scale_cents_x100: vec![0, 20000, 40000, 50000, 70000, 90000, 110000],
        question_class: 4,
        color_degrees: vec![2],
        cadence_degree: 6,
    };
    let mut l = onpu_from_material(&m)
        .unwrap()
        .layers
        .into_iter()
        .find(|l| l.origin.instruction_index == Some(0) && !l.events.is_empty())
        .unwrap();
    l.origin.rule = "form.min_layers.octave".into();
    l.voice_id = "pluck.bright".into();
    l.window = [40000, 320000];
    l.cycles_per_loop = 1;
    l.events = (0..4)
        .map(|i| inku_onpu::Event {
            at: 40000 + i * 80000,
            degree: i as i16,
            dur: 10000,
            velocity_milli: 500,
            detune_cents_x100: 0,
        })
        .collect();
    let mut layers = [l.clone(), l.clone()];
    layers[1].origin.instruction_index = Some(1);
    let (n, main, flags) = gaze::apply_ostinato_relief(&c, &m.instructions, &mut layers, Some(0));
    assert_eq!((n, main, flags), (1, true, vec![false, true]));
    assert_eq!(layers[0], l);
    assert_eq!(layers[1].voice_id, "pluck.soft");
    assert_eq!(layers[1].gain_cdb, l.gain_cdb - 200);
    assert_eq!(layers[1].events, [l.events[0].clone(), l.events[2].clone()]);
    layers[0].send_milli = MAIN_SEND_MILLI;
    layers[1].origin.rule = "motif.gliss".into();
    layers[1].send_milli = 900;
    let original = layers.clone();
    gaze::apply_canon_and_symmetry(
        m.gaze_structure.as_ref().unwrap(),
        &c,
        &scales_asset().scales[0],
        None,
        &mut layers,
        MAIN_SEND_MILLI,
        &[],
        &BTreeSet::new(),
    );
    assert_eq!(layers, original);
}
