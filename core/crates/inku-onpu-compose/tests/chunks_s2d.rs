//! T-CHK-1 (S2d, layers A and B): the chunks of the title lines.
//!
//! A work's chunks are read by compiling its DDL again as the drawing did:
//! with the work's palette and canvas and with its Macro definitions and
//! locks (the author's ruling A, 2026-12-11). A DDL without a title line is
//! not compiled (`no_title`); a compile with a hole is used only when its
//! instructions agree with the saved ones (else `ddl_mismatch`). The parts of
//! one chunk share the chunk's window; without chunks each part has its own.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use inku_ddl::{
    MacroDefinition, MacroExpansionLimits, MacroLock, NormalizedDdlDocument,
    ResolvedInstructionLanguage, ScoreErrorPolicy, ScoreLoweringContext,
};
use inku_onpu::Onpu;
use inku_onpu_compose::{
    OnpuMaterial, onpu_from_material, onpu_from_work, onpu_material_from_work, read_input,
};
use inku_score::{Color, Score};
use serde_json::{Value, json};

const W01: &str = include_str!("fixtures/works/w01_black_pen_circles.json");
const W10: &str = include_str!("fixtures/works/w10_grid_computer.json");
const W05: &str = include_str!("fixtures/materials/w05.json");

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 4096,
    max_depth: 32,
    max_evaluation_steps: 1_000_000,
    max_nodes_per_invocation: 4096,
    max_total_nodes: 65_536,
};

/// The bundled leaves package: its definitions (JSON) and their locks.
fn leaves() -> (Vec<Value>, Vec<Value>) {
    let package: Value = serde_json::from_str(inku_ddl::NATURE_LEAVES_V2_JSON).unwrap();
    let definitions: Vec<Value> = package["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word["definition"].clone())
        .collect();
    let locks = definitions
        .iter()
        .map(|definition| {
            let identity = MacroDefinition::from_json(&definition.to_string())
                .unwrap()
                .identity()
                .unwrap();
            json!({"qualified_name": identity.qualified_name(), "version": identity.version(),
                   "digest": format!("sha256:{}", identity.full_digest_hex())})
        })
        .collect();
    (definitions, locks)
}

/// The Score the drawing makes of `ddl` for w10's options (its palette and
/// canvas), with `definitions` and `locks`, or without the palette.
fn drawn_score(ddl: &str, definitions: &[Value], locks: &[Value], palette: bool) -> Score {
    let input = read_input(W10.as_bytes()).unwrap();
    let options = &input.request.options;
    let context = if palette {
        let palette = inku_render::palette::work_palette_context(
            &options.resolved_color_map,
            options.render_seed,
            options.catalog_id.as_deref(),
            Color::White,
        )
        .unwrap();
        ScoreLoweringContext::resolve_with_palette(&options.canvas_aspect_id, Color::White, palette)
            .unwrap()
    } else {
        ScoreLoweringContext::resolve(&options.canvas_aspect_id, Color::White).unwrap()
    };
    let definitions: Vec<MacroDefinition> = definitions
        .iter()
        .map(|definition| MacroDefinition::from_json(&definition.to_string()).unwrap())
        .collect();
    let locks = locks
        .iter()
        .map(|lock| {
            MacroLock::new(
                lock["qualified_name"].as_str().unwrap(),
                lock["version"].as_str().unwrap(),
                lock["digest"].as_str().unwrap(),
            )
            .unwrap()
        })
        .collect();
    let result = inku_ddl::compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(ddl, ResolvedInstructionLanguage::Ja, locks).unwrap(),
        &definitions,
        options
            .composition_seed
            .and_then(|seed| u64::try_from(seed).ok()),
        LIMITS,
        context,
        ScoreErrorPolicy::OmitAndContinue,
        input.hard_policy.clone(),
        input.operational_budget,
    );
    result.score().unwrap().clone()
}

/// w10's saved-work input with another Score, DDL and Macro catalog.
fn work(score: &Score, ddl: Option<&str>, definitions: &[Value], locks: &[Value]) -> Value {
    let mut work: Value = serde_json::from_str(W10).unwrap();
    work["request"]["score"] = serde_json::to_value(score).unwrap();
    work["ddl"] = ddl.map_or(Value::Null, |ddl| json!(ddl));
    work["language"] = json!("ja");
    work["macro_definitions"] = json!(definitions);
    work["macro_locks"] = json!(locks);
    work
}

fn material(work: &Value) -> OnpuMaterial {
    onpu_material_from_work(&read_input(work.to_string().as_bytes()).unwrap()).unwrap()
}

fn chunks(material: &OnpuMaterial) -> Vec<Option<u16>> {
    material
        .instructions
        .iter()
        .map(|instruction| instruction.chunk)
        .collect()
}

fn mismatch(material: &OnpuMaterial) -> Vec<&str> {
    material
        .diagnostics
        .iter()
        .filter_map(|detail| detail.strip_prefix("chunk_mismatch:"))
        .collect()
}

/// The four ways (`ddl`, `no_title`, `ddl_mismatch`, `no_ddl`) of the
/// twelve works' kind: w10's titles make its chunks; w01 has no title and is
/// not compiled; w01 without its DDL; w10 with an instruction more in its
/// Score than its DDL compiles to.
#[test]
fn t_chk_1_the_four_ways() {
    let w10 = material(&serde_json::from_str(W10).unwrap());
    assert_eq!(w10.chunk_source, "ddl");
    assert_eq!(chunks(&w10), vec![Some(0), Some(1)]);
    assert!(mismatch(&w10).is_empty());

    let w01 = material(&serde_json::from_str(W01).unwrap());
    assert_eq!(w01.chunk_source, "no_title");
    assert!(chunks(&w01).iter().all(Option::is_none));
    assert!(mismatch(&w01).is_empty());

    let mut no_ddl: Value = serde_json::from_str(W01).unwrap();
    no_ddl.as_object_mut().unwrap().remove("ddl");
    let no_ddl = material(&no_ddl);
    assert_eq!(no_ddl.chunk_source, "no_ddl");
    assert!(chunks(&no_ddl).iter().all(Option::is_none));

    let mut more: Value = serde_json::from_str(W10).unwrap();
    let instructions = more["request"]["score"]["instructions"]
        .as_array_mut()
        .unwrap();
    instructions.push(instructions[0].clone());
    let more = material(&more);
    assert_eq!(more.chunk_source, "ddl_mismatch");
    assert_eq!(chunks(&more), vec![None, None, None]);
    assert_eq!(mismatch(&more), vec!["count"]);
}

/// A sentence without a colour takes it from the work's palette: without the
/// palette the compile leaves that sentence out (the old count of
/// CHUNK-FINDINGS' type A); with it, the chunks are read.
#[test]
fn t_chk_1_the_palette_is_given() {
    let ddl = "「円」\n円を三つ並べる。\n「線」\n赤い線を二本引く。";
    let score = drawn_score(ddl, &[], &[], true);
    assert_eq!(score.instructions.len(), 2);
    assert_eq!(drawn_score(ddl, &[], &[], false).instructions.len(), 1);
    let material = material(&work(&score, Some(ddl), &[], &[]));
    assert_eq!(material.chunk_source, "ddl");
    assert_eq!(chunks(&material), vec![Some(0), Some(1)]);
}

/// A work drawn with a Macro (the bundled leaves' 青葉) reads its chunks with
/// its definitions and locks; without them the Macro cannot be expanded and
/// the chunks are not used.
#[test]
fn t_chk_1_the_macro_definitions_and_locks_are_given() {
    let (definitions, locks) = leaves();
    let ddl = "「葉」\n｛青葉｝。\n「円」\n黒い円を三つ並べる。";
    let score = drawn_score(ddl, &definitions, &locks, true);
    let count = score.instructions.len();
    assert!(count > 2, "{count}");

    let with = material(&work(&score, Some(ddl), &definitions, &locks));
    assert_eq!(with.chunk_source, "ddl");
    let mut expected = vec![Some(0); count - 1];
    expected.push(Some(1));
    assert_eq!(chunks(&with), expected);

    let without = material(&work(&score, Some(ddl), &[], &[]));
    assert_eq!(without.chunk_source, "ddl_mismatch");
    assert_eq!(mismatch(&without), vec!["count"]);

    // A definition the core cannot read is a mismatch, not a failure.
    let broken = material(&work(&score, Some(ddl), &[json!({"schema": "x"})], &locks));
    assert_eq!(broken.chunk_source, "ddl_mismatch");
    assert_eq!(mismatch(&broken), vec!["definitions"]);

    // The chunks shape the windows: the leaves share one, the circles
    // another (S6e: a layer the cap on layers at once ends early keeps its
    // chunk's start).
    let onpu = onpu_from_work(
        &read_input(
            work(&score, Some(ddl), &definitions, &locks)
                .to_string()
                .as_bytes(),
        )
        .unwrap(),
    )
    .unwrap();
    common::check_loop("macro", &onpu);
    let windows = windows_by_chunk(&onpu);
    assert_eq!(windows.len(), 2, "{windows:?}");
    let starts: BTreeMap<u16, BTreeSet<u64>> = windows
        .iter()
        .map(|(chunk, set)| (*chunk, set.iter().map(|window| window[0]).collect()))
        .collect();
    assert!(starts.values().all(|set| set.len() == 1), "{windows:?}");
    assert_ne!(starts[&0], starts[&1]);
}

/// A compile with a hole (a sentence whose conflicting words are left out)
/// is used when its instructions agree with the saved ones in order, and not
/// when the saved Score has the same count by chance.
#[test]
fn t_chk_1_a_hole_is_checked_against_the_score() {
    let ddl = "「線」\n鉛筆の線を引く。赤い青い鉛筆の線を引く。\n「円」\n黒い円を三つ並べる。";
    let score = drawn_score(ddl, &[], &[], true);
    assert_eq!(score.instructions.len(), 3);
    let agreed = material(&work(&score, Some(ddl), &[], &[]));
    assert_eq!(agreed.chunk_source, "ddl");
    assert_eq!(chunks(&agreed), vec![Some(0), Some(0), Some(1)]);

    // The same count, the instructions in another order: the hole cannot
    // be told to stand for none of them.
    let mut shuffled = score.clone();
    shuffled.instructions.swap(1, 2);
    let shuffled = material(&work(&shuffled, Some(ddl), &[], &[]));
    assert_eq!(shuffled.chunk_source, "ddl_mismatch");
    assert_eq!(mismatch(&shuffled), vec!["hole"]);
    assert!(chunks(&shuffled).iter().all(Option::is_none));
}

/// Failure: a work drawn when the DDL left a sentence out lost every chunk
/// once a later DDL read it. The saved instructions are met past the new one;
/// a Score in another order has no chunks.
#[test]
fn t_chk_1_a_sentence_only_todays_ddl_reads_is_passed_over() {
    let circle = "「月」\n黒い円を三つ並べる。\n";
    let line = "「道」\n赤い線を二本引く。\n";
    let square = "「家」\n青い四角を一つ置く。";
    let ddl = format!("{circle}{line}{square}");
    let mut score = drawn_score(&format!("{circle}{square}"), &[], &[], true);
    assert_eq!(score.instructions.len(), 2);
    let past = material(&work(&score, Some(&ddl), &[], &[]));
    assert_eq!(past.chunk_source, "ddl");
    assert_eq!(chunks(&past), vec![Some(0), Some(1)]);

    score.instructions.swap(0, 1);
    let swapped = material(&work(&score, Some(&ddl), &[], &[]));
    assert_eq!(swapped.chunk_source, "ddl_mismatch");
    assert_eq!(mismatch(&swapped), vec!["count"]);
}

/// The windows of each chunk's layers (instruction layers only).
fn windows_by_chunk(onpu: &Onpu) -> BTreeMap<u16, BTreeSet<[u64; 2]>> {
    let mut windows: BTreeMap<u16, BTreeSet<[u64; 2]>> = BTreeMap::new();
    for layer in &onpu.layers {
        if let Some(chunk) = layer.origin.chunk {
            windows.entry(chunk).or_default().insert(layer.window);
        }
    }
    windows
}

/// `form.chunks` (layer B): the parts of one chunk share its window; the
/// same material without chunks gives each part its own.
#[test]
fn t_chk_1_the_parts_of_a_chunk_share_its_window() {
    let mut material: Value = serde_json::from_str(W05).unwrap();
    let first = material["instructions"][0].clone();
    let instructions: Vec<Value> = [(0, 0), (1, 0), (2, 1)]
        .iter()
        .map(|&(index, chunk)| {
            let mut instruction = first.clone();
            instruction["index"] = json!(index);
            instruction["chunk"] = json!(chunk);
            instruction
        })
        .collect();
    material["instructions"] = json!(instructions);
    material["chunk_source"] = json!("ddl");
    let chunked: OnpuMaterial = serde_json::from_value(material.clone()).unwrap();
    let onpu = onpu_from_material(&chunked).unwrap();
    common::check_loop("chunked", &onpu);
    let by_instruction = |onpu: &Onpu| {
        let mut windows: BTreeMap<u32, BTreeSet<[u64; 2]>> = BTreeMap::new();
        for layer in &onpu.layers {
            if let Some(index) = layer.origin.instruction_index
                && layer.origin.rule.starts_with("motif.")
            {
                windows.entry(index).or_default().insert(layer.window);
            }
        }
        windows
    };
    let windows = by_instruction(&onpu);
    assert_eq!(windows[&0], windows[&1]);
    assert_ne!(windows[&0], windows[&2]);
    assert!(
        onpu.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "form.chunks" && diagnostic.detail == "2")
    );

    // Without chunks (R11): every part has its own window.
    for (index, source) in ["ddl_mismatch", "no_title"].iter().enumerate() {
        let mut unchunked = material.clone();
        unchunked["chunk_source"] = json!(source);
        for instruction in unchunked["instructions"].as_array_mut().unwrap() {
            instruction["chunk"] = Value::Null;
        }
        let unchunked: OnpuMaterial = serde_json::from_value(unchunked).unwrap();
        let windows = by_instruction(&onpu_from_material(&unchunked).unwrap());
        assert_ne!(windows[&0], windows[&1], "{index}");
        assert_ne!(windows[&1], windows[&2], "{index}");
    }
}
