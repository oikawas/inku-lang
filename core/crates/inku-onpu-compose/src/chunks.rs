//! The chunks of a saved work (PLAN §4.2, §6.5 `form.chunks`, R11).
//!
//! A chunk is a run of sentences under one title line of the DDL (DDL 27).
//! The Score keeps no titles, so the DDL is compiled again, as the drawing
//! compiled it: with the work's palette and canvas, and with its Macro
//! definitions and locks. The chunks are used only when the saved Score's
//! instructions are met in that compile, one to one and in order:
//!
//! - `no_ddl`: the work has no DDL.
//! - `no_title`: the DDL has no named title line; it is not compiled.
//! - `ddl`: the compile has as many instructions as the Score, and where it
//!   left something out (a hole), the instructions it made match the saved
//!   ones in order, so the left-out sentence stands for none of them. Or it
//!   has more, because today's DDL reads a sentence the drawing left out: the
//!   saved ones are then met in order among them.
//! - `ddl_mismatch`: anything else; each instruction is its own part (R11).
//!   The reason is kept in the material's diagnostics (`chunk_mismatch:…`).

use std::collections::BTreeSet;

use inku_ddl::{
    MacroDefinition, MacroExpansionLimits, MacroLock, NormalizedDdlDocument,
    ResolvedInstructionLanguage, ScoreErrorPolicy, ScoreInstructionOrigin, ScoreLoweringContext,
    ScoreLoweringOutcome,
};
use inku_score::{Color, Instruction};

use crate::material::OnpuFromWorkInput;

/// The Macro expansion limits of the compile (generous: the saved work was
/// already expanded once within its own).
const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 4096,
    max_depth: 32,
    max_evaluation_steps: 1_000_000,
    max_nodes_per_invocation: 4096,
    max_total_nodes: 65_536,
};

/// The chunks of a work's instructions and where they came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkChunks {
    /// One chunk number per Score instruction, in order of first appearance;
    /// `None` outside every chunk (and for every instruction unless `ddl`).
    pub chunks: Vec<Option<u16>>,
    /// `ddl`, `no_title`, `ddl_mismatch` or `no_ddl`.
    pub source: &'static str,
    /// Why the chunks could not be used (`ddl_mismatch` only).
    pub mismatch: Option<&'static str>,
}

impl WorkChunks {
    fn none(count: usize, source: &'static str, mismatch: Option<&'static str>) -> Self {
        Self {
            chunks: vec![None; count],
            source,
            mismatch,
        }
    }
}

/// Whether a DDL has a title line that names a chunk (an empty title only
/// ends one).
#[must_use]
pub fn has_named_title(ddl: &str) -> bool {
    inku_ddl::ddl_title_lines(ddl)
        .iter()
        .any(|title| !title.name.is_empty())
}

/// The language of the DDL: the input's, else Japanese when its sentences
/// (without the titles, which may quote another script) have kana or kanji.
fn ddl_language(ddl: &str, language: Option<&str>) -> ResolvedInstructionLanguage {
    match language {
        Some("ja") => ResolvedInstructionLanguage::Ja,
        Some("en") => ResolvedInstructionLanguage::En,
        _ if inku_ddl::without_ddl_title_lines(ddl)
            .chars()
            .any(|c| ('\u{3040}'..='\u{9fff}').contains(&c)) =>
        {
            ResolvedInstructionLanguage::Ja
        }
        _ => ResolvedInstructionLanguage::En,
    }
}

/// The lowering context the drawing used: the work's canvas and palette
/// (the hosts' background is white, as `compile-score` and the pipeline's
/// host options give it).
fn lowering_context(input: &OnpuFromWorkInput) -> Option<ScoreLoweringContext> {
    let options = &input.request.options;
    let palette = inku_render::palette::work_palette_context(
        &options.resolved_color_map,
        options.render_seed,
        options.catalog_id.as_deref(),
        Color::White,
    )
    .ok()?;
    ScoreLoweringContext::resolve_with_palette(&options.canvas_aspect_id, Color::White, palette)
        .ok()
}

/// What decides whether a compiled instruction stands for a saved one: its
/// shape, colour, fill, sides, carving and process. The tool is left out: a
/// saved Score keeps the tool words of its day, the DDL the current ones.
fn same_instruction(saved: &Instruction, compiled: &Instruction) -> bool {
    saved.primitive == compiled.primitive
        && saved.color == compiled.color
        && saved.filled == compiled.filled
        && saved.sides == compiled.sides
        && saved.mode_ == compiled.mode_
        && saved.process == compiled.process
}

/// Chunk names → chunk numbers in order of first appearance; no title → `None`.
fn chunk_numbers(names: &[Option<String>]) -> Vec<Option<u16>> {
    let mut seen: Vec<&str> = Vec::new();
    names
        .iter()
        .map(|name| {
            let name = name.as_deref()?;
            let number = seen
                .iter()
                .position(|known| *known == name)
                .unwrap_or_else(|| {
                    seen.push(name);
                    seen.len() - 1
                });
            u16::try_from(number).ok()
        })
        .collect()
}

/// PLAN §4.2 and the author's ruling A (2026-12-11): the chunks of a work.
#[must_use]
pub fn work_chunks(input: &OnpuFromWorkInput) -> WorkChunks {
    let saved = &input.request.score.instructions;
    let count = saved.len();
    let Some(ddl) = input.ddl.as_deref() else {
        return WorkChunks::none(count, "no_ddl", None);
    };
    if !has_named_title(ddl) {
        return WorkChunks::none(count, "no_title", None);
    }
    let mismatch = |reason| WorkChunks::none(count, "ddl_mismatch", Some(reason));
    let Some(context) = lowering_context(input) else {
        return mismatch("context");
    };
    let Ok(definitions) = input
        .macro_definitions
        .iter()
        .map(|definition| MacroDefinition::from_json(&definition.to_string()))
        .collect::<Result<Vec<_>, _>>()
    else {
        return mismatch("definitions");
    };
    let Ok(locks) = input
        .macro_locks
        .iter()
        .map(|lock| {
            MacroLock::new(
                lock.qualified_name.clone(),
                lock.version.clone(),
                lock.digest.clone(),
            )
        })
        .collect::<Result<Vec<_>, _>>()
    else {
        return mismatch("locks");
    };
    let Ok(document) =
        NormalizedDdlDocument::new(ddl, ddl_language(ddl, input.language.as_deref()), locks)
    else {
        return mismatch("document");
    };
    let result = inku_ddl::compile_ddl_to_score_with_resources(
        document,
        &definitions,
        input
            .request
            .options
            .composition_seed
            .and_then(|seed| u64::try_from(seed).ok()),
        LIMITS,
        context,
        ScoreErrorPolicy::OmitAndContinue,
        input.hard_policy.clone(),
        input.operational_budget,
    );
    let Some(names) = inku_ddl::saved_instruction_chunks(&result, saved) else {
        return mismatch("count");
    };
    let as_many = result
        .score()
        .is_some_and(|score| score.instructions.len() == count);
    // A hole: the compile left something out, or a sentence made no
    // instruction. The counts may then agree by chance (CHUNK-FINDINGS);
    // the chunks are used only when the instructions agree in order.
    let sentences = result
        .compilation()
        .semantic_document
        .as_ref()
        .map_or(0, |document| document.ast.instructions.len());
    let covered: BTreeSet<usize> = result
        .instruction_origins()
        .iter()
        .map(|origin| match origin {
            ScoreInstructionOrigin::SourceInstruction { instruction_index } => *instruction_index,
            ScoreInstructionOrigin::MacroEmit {
                source_instruction_index,
                ..
            } => *source_instruction_index,
        })
        .collect();
    let hole = result.outcome() != ScoreLoweringOutcome::Complete
        || (0..sentences).any(|sentence| !covered.contains(&sentence));
    // Of a longer compile each saved instruction has been met already.
    if hole && as_many {
        let agrees = result.score().is_some_and(|score| {
            saved
                .iter()
                .zip(&score.instructions)
                .all(|(saved, compiled)| same_instruction(saved, compiled))
        });
        if !agrees {
            return mismatch("hole");
        }
    }
    WorkChunks {
        chunks: chunk_numbers(&names),
        source: "ddl",
        mismatch: None,
    }
}
