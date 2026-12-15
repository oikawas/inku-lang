//! The overlapping group layout remains available after joint words retire.

use inku_ddl::{
    MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage, ScoreErrorPolicy,
    ScoreLoweringContext, ScoreLoweringOutcome, compile_ddl_to_score,
};
use inku_render::types::Color;
use inku_score::Score;

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 8,
    max_depth: 8,
    max_evaluation_steps: 64,
    max_nodes_per_invocation: 32,
    max_total_nodes: 64,
};

fn compile(
    source: &str,
    language: ResolvedInstructionLanguage,
) -> (ScoreLoweringOutcome, Option<Score>) {
    let execution = compile_ddl_to_score(
        NormalizedDdlDocument::new(source.to_owned(), language, Vec::new()).unwrap(),
        &[],
        Some(23),
        LIMITS,
        ScoreLoweringContext::resolve("wide", Color::White).unwrap(),
        ScoreErrorPolicy::Stop,
    );
    (execution.outcome(), execution.score().cloned())
}

#[test]
fn the_group_layout_word_overlapping_keeps_its_meaning() {
    let (outcome, score) = compile(
        "place a red circle and a blue square overlapping.",
        ResolvedInstructionLanguage::En,
    );
    assert_eq!(outcome, ScoreLoweringOutcome::Complete);
    let score = score.expect("Score");
    assert!(
        score
            .instructions
            .iter()
            .all(|instruction| instruction.relation.is_none())
    );
    assert!(
        score
            .placement_groups
            .iter()
            .any(|group| group.layout == inku_score::GroupLayout::Overlap)
    );
    assert_ne!(score.version, "0.20.0");
}
