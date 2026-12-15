use inku_ddl::{
    CompilerResourceExecutionResult, MacroDefinition, MacroExpansionLimits, MacroLock,
    NormalizedDdlDocument, ResolvedInstructionLanguage, ScoreErrorPolicy, ScoreLoweringContext,
    ScoreLoweringOutcome, SemanticSequenceIssueKind, associate_semantic_document,
    compile_ddl_to_score_with_resources,
};
use inku_score::{
    Color, HardResourcePolicy, OperationalResourceBudget, Primitive, ResolvedPaletteColor,
    ResolvedPaletteContext, ResourceBudget, ResourceDemand, ResourceDimension, ScoreSourceOwner,
    SymbolicMemberKind, Weight,
};
use serde_json::{Value, json};

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 8,
    max_depth: 8,
    max_evaluation_steps: 128,
    max_nodes_per_invocation: 64,
    max_total_nodes: 128,
};

#[test]
fn ordinary_sequences_deliver_field_shape_group_and_bilingual_identity() {
    let field = execute(
        "鉛筆とガッシュを交互にして、線を五本並べる。",
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    let field_score = complete_score(&field);
    let field_group = &field_score.placement_groups[0];
    assert_eq!(field_score.version, "0.24.0");
    assert_eq!(
        field_group.cycle_members.as_ref().unwrap().occurrence_count,
        5
    );
    assert_eq!(
        field_score
            .instructions
            .iter()
            .map(|instruction| instruction.weight)
            .collect::<Vec<_>>(),
        [Weight::Pencil, Weight::Gouache]
    );
    assert_eq!(field_group.members.len(), 2);
    assert!(field_group.members.iter().all(|member| {
        matches!(
            member.symbolic.as_ref(),
            Some(symbolic)
                if symbolic.kind == SymbolicMemberKind::Primitive
                    && symbolic.owner
                        == ScoreSourceOwner::SourceInstruction { instruction_index: 0 }
        )
    }));

    let shapes = execute(
        "赤い直径0.12の円・青い長さ0.12の線・灰の弦長0.12、矢高0.03の弧の順に繰り返して、八つ並べる。",
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    let shape_score = complete_score(&shapes);
    assert_eq!(
        shape_score
            .instructions
            .iter()
            .map(|instruction| instruction.primitive)
            .collect::<Vec<_>>(),
        [Primitive::Circle, Primitive::Line, Primitive::Arc]
    );
    assert_eq!(
        shape_score.placement_groups[0]
            .cycle_members
            .as_ref()
            .unwrap()
            .occurrence_count,
        8
    );

    let group_ja = "赤い円と青い線の組を、灰の弧と交互に5つ並べる。";
    let group_en =
        "Line up five, alternating a group of a red circle and a blue line with a gray arc.";
    assert_eq!(
        canonical(group_ja, ResolvedInstructionLanguage::Ja),
        canonical(group_en, ResolvedInstructionLanguage::En)
    );
    let grouped = execute(
        group_ja,
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    let grouped_score = complete_score(&grouped);
    assert_eq!(grouped_score.instructions.len(), 3);
    let group = &grouped_score.placement_groups[0];
    assert_eq!(group.cycle_members.as_ref().unwrap().occurrence_count, 5);
    assert_eq!(group.members.len(), 2);
    let symbolic = group.members[0].symbolic.as_ref().unwrap();
    assert_eq!(symbolic.kind, SymbolicMemberKind::OrdinaryGroup);
    assert_eq!(
        symbolic.owner,
        ScoreSourceOwner::OrdinaryGroup {
            source_instruction_indices: vec![0, 1],
        }
    );
    assert_eq!((group.members[0].start, group.members[0].end), (0, 2));
    grouped_score.validate_schema_edition().unwrap();
}

#[test]
fn alternation_and_a_mirror_compile_in_one_description() {
    // A mirror and cyclic members remain valid when the new tool raises the Score edition.
    let result = execute(
        "鉛筆とガッシュを交互にして、線を五本並べる。画面の横0〜0.1、縦0〜1の範囲に、回転45度の赤い弧を置く。画面の横0.9〜1、縦0〜1の範囲に、前の形と鏡写しの青い弧を置く。",
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    let score = complete_score(&result);
    assert_eq!(score.version, "0.24.0");
    assert_eq!(score.mirror_relations.len(), 1);
    assert!(
        score
            .placement_groups
            .iter()
            .any(|group| group.cycle_members.is_some())
    );
}

#[test]
fn natural_japanese_count_boundaries_reach_the_outer_occurrence_count() {
    for (source, count) in [
        ("赤い円と青い線を交互にして、1個並べる。", 1),
        ("赤い円と青い線を交互にして、９つ並べる。", 9),
        ("赤い円と青い線を交互にして、10並べる。", 10),
        ("赤い円と青い線を交互にして、11個並べる。", 11),
    ] {
        let result = execute(
            source,
            ResolvedInstructionLanguage::Ja,
            &[],
            Vec::new(),
            standard_budget(),
            ScoreErrorPolicy::Stop,
        );
        assert_eq!(
            complete_score(&result).placement_groups[0]
                .cycle_members
                .as_ref()
                .unwrap()
                .occurrence_count,
            count,
            "{source}"
        );
    }
    let unnatural = execute(
        "赤い円と青い線を交互にして、10つ並べる。",
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    // The unnatural counter 「10つ」 is never read as a count of ten: the
    // clause stops, or the count is diagnosed and dropped.
    if let Some(score) = unnatural.score() {
        assert!(
            !unnatural.upstream_diagnostics().is_empty()
                || !unnatural.downstream_diagnostics().is_empty()
        );
        assert!(score.placement_groups.iter().all(|group| {
            group
                .cycle_members
                .as_ref()
                .is_none_or(|cycle| cycle.occurrence_count != 10)
        }));
    }
}

#[test]
fn macro_inside_anonymous_group_keeps_real_source_ownership() {
    let definition = pair_definition();
    let identity = definition.identity().unwrap();
    let lock = MacroLock::new(
        identity.qualified_name(),
        identity.version(),
        format!("sha256:{}", identity.full_digest_hex()),
    )
    .unwrap();
    let result = execute(
        "Line up five, alternating a group of ｛Pair｝ and a red circle with a gray arc.",
        ResolvedInstructionLanguage::En,
        std::slice::from_ref(&definition),
        vec![lock],
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    let score = complete_score(&result);
    let group = &score.placement_groups[0];
    assert_eq!(group.cycle_members.as_ref().unwrap().occurrence_count, 5);
    assert_eq!(group.members.len(), 2);
    assert_eq!(
        group.members[0].symbolic.as_ref().unwrap().owner,
        ScoreSourceOwner::OrdinaryGroup {
            source_instruction_indices: vec![0, 1],
        }
    );
    assert!(group.members[0].end - group.members[0].start >= 3);
    score.validate_schema_edition().unwrap();
}

#[test]
fn invalid_and_over_budget_member_cycles_omit_only_their_placement() {
    let invalid_source = "赤い円・青い線・灰の弧を交互にして、五つ並べる。緑の正方形を中心に置く。";
    let document =
        NormalizedDdlDocument::new(invalid_source, ResolvedInstructionLanguage::Ja, Vec::new())
            .unwrap();
    let semantic = associate_semantic_document(&document).unwrap();
    assert_eq!(
        semantic.instruction_association.association.sequence_issues[0].kind,
        SemanticSequenceIssueKind::InvalidAlternatingCardinality
    );
    let invalid = execute(
        invalid_source,
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::OmitAndContinue,
    );
    let invalid_score = invalid.score().expect("later instruction survives");
    assert_eq!(
        invalid.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions
    );
    assert_eq!(invalid_score.instructions.len(), 1);
    assert_eq!(invalid_score.instructions[0].primitive, Primitive::Square);

    let budgeted = execute(
        "赤い円と青い線の組を、灰の弧と交互に5つ並べる。緑の正方形を中心に置く。",
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        budget_with_primitive_marks(7),
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert!(budgeted.failure().is_none(), "{:?}", budgeted.failure());
    assert_eq!(budgeted.resource_omissions().len(), 1);
    let exceeded = match &budgeted.resource_omissions()[0].cause.reason {
        inku_ddl::PlanResourceFailure::BudgetExceeded(exceeded) => exceeded,
        reason => panic!("unexpected resource omission: {reason:?}"),
    };
    assert_eq!(exceeded.dimension, ResourceDimension::PrimitiveMarks);
    assert_eq!((exceeded.required, exceeded.maximum), (8, 7));
    let score = budgeted.score().expect("independent sibling survives");
    assert_eq!(score.instructions.len(), 1);
    assert_eq!(score.instructions[0].primitive, Primitive::Square);
}

#[test]
fn fill_cycle_delivers_and_u64_count_reaches_local_resource_omission() {
    let fill = execute(
        "赤い円と青い線を交互にして、五つで埋める。",
        ResolvedInstructionLanguage::Ja,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::Stop,
    );
    let fill_score = complete_score(&fill);
    assert!(fill_score.placement_groups.is_empty());
    assert_eq!(fill_score.fill_groups.len(), 1);
    let fill_group = &fill_score.fill_groups[0];
    assert_eq!(fill_group.logical_count, 5);
    assert_eq!(fill_group.members.len(), 2);
    assert_eq!(
        fill_group.cycle_members.as_ref().unwrap().occurrence_count,
        5
    );

    let huge = execute(
        "Line up 4294967296, alternating a red circle and a blue line. Place one green square at center.",
        ResolvedInstructionLanguage::En,
        &[],
        Vec::new(),
        standard_budget(),
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert!(huge.failure().is_none(), "{:?}", huge.failure());
    assert_eq!(huge.resource_omissions().len(), 1);
    assert!(matches!(
        huge.resource_omissions()[0].cause.reason,
        inku_ddl::PlanResourceFailure::BudgetExceeded(_)
    ));
    let score = huge.score().expect("independent sibling survives");
    assert_eq!(score.instructions.len(), 1);
    assert_eq!(score.instructions[0].primitive, Primitive::Square);
}

#[test]
fn a_sequence_closing_the_document_after_a_continuation_lines_up_its_own_members() {
    assert_a_continuation_leaves_the_sequence_alone(
        "中心に、黒の線を1個引く。\n円の周囲に灰色のガッシュの円を三つ、半径を順に大きくして並べる。",
        "中心に、黒の線を1個引く。線は波打つ。\n円の周囲に灰色のガッシュの円を三つ、半径を順に大きくして並べる。",
    );
}

#[test]
fn a_sequence_after_a_continuation_lines_up_the_members_it_names_without_it() {
    assert_a_continuation_leaves_the_sequence_alone(
        "中心に、黒の線を1個引く。\n円の周囲に灰色のガッシュの円を三つ、半径を順に大きくして並べる。\n中心に、黒の四角を1個置く。",
        "中心に、黒の線を1個引く。線は波打つ。\n円の周囲に灰色のガッシュの円を三つ、半径を順に大きくして並べる。\n中心に、黒の四角を1個置く。",
    );
}

/// The continuation only adds the line's sway; a later sequence keeps the members it
/// names in the description without the continuation sentence.
fn assert_a_continuation_leaves_the_sequence_alone(without: &str, with: &str) {
    let [without, with] = [without, with].map(|source| {
        execute(
            source,
            ResolvedInstructionLanguage::Ja,
            &[],
            Vec::new(),
            standard_budget(),
            ScoreErrorPolicy::OmitAndContinue,
        )
    });
    let reasons = |result: &CompilerResourceExecutionResult| {
        (
            result.outcome(),
            result
                .upstream_diagnostics()
                .iter()
                .map(|diagnostic| format!("{:?}", diagnostic.reason))
                .collect::<Vec<_>>(),
            result
                .downstream_diagnostics()
                .iter()
                .map(|diagnostic| format!("{:?}", diagnostic.reason))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(reasons(&with), reasons(&without));
    let score = |result: &CompilerResourceExecutionResult| {
        let mut score =
            serde_json::to_value(result.score().expect("the sequence keeps a Score")).unwrap();
        score["instructions"][0]
            .as_object_mut()
            .unwrap()
            .remove("variation");
        score
    };
    let without = score(&without);
    assert!(
        without["placement_groups"]
            .as_array()
            .is_some_and(|groups| !groups.is_empty())
    );
    assert_eq!(score(&with), without);
}

fn execute(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    locks: Vec<MacroLock>,
    operational: ResourceBudget,
    policy: ScoreErrorPolicy,
) -> CompilerResourceExecutionResult {
    compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(source, language, locks).unwrap(),
        definitions,
        Some(37),
        LIMITS,
        ScoreLoweringContext::resolve_with_palette(
            "wide",
            Color::White,
            ResolvedPaletteContext::new(
                ResolvedPaletteColor::new(Color::White, [255; 3], 1.0),
                ResolvedPaletteColor::new(Color::Black, [0; 3], 0.0),
                ResolvedPaletteColor::new(Color::White, [255; 3], 1.0),
            ),
        )
        .unwrap(),
        policy,
        HardResourcePolicy {
            identity: "ordinary-member-sequence-test.v1".into(),
            budget: standard_budget(),
        },
        OperationalResourceBudget(operational),
    )
}

fn complete_score(result: &CompilerResourceExecutionResult) -> &inku_score::Score {
    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::Complete,
        "upstream={:?} downstream={:?} failure={:?}",
        result.upstream_diagnostics(),
        result.downstream_diagnostics(),
        result.failure()
    );
    result.score().expect("complete result has Score")
}

fn canonical(source: &str, language: ResolvedInstructionLanguage) -> Vec<u8> {
    let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
    let result = associate_semantic_document(&document).unwrap();
    result.canonical_bytes.unwrap_or_else(|| {
        panic!(
            "{source}: {:?} {:?}",
            result.instruction_association.association.sequence_issues,
            result.instruction_association.issues
        )
    })
}

fn standard_budget() -> ResourceBudget {
    budget_with_primitive_marks(400)
}

fn budget_with_primitive_marks(primitive_marks: u64) -> ResourceBudget {
    ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: 400,
            primitive_marks,
            object_templates: 64,
            maximum_per_template_primitive_marks: 240,
            maximum_resolved_count: 2000,
            template_nodes: 512,
            anchor_instances: 400,
            transform_instances: 400,
            placement_instances: 400,
            fill_instances: 400,
        },
    }
}

fn pair_definition() -> MacroDefinition {
    MacroDefinition::from_json(
        &json!({
            "schema": "inku.macro-definition.v1",
            "namespace": "Draw",
            "heading": "Pair",
            "version": "1.0.0",
            "parameters": {},
            "components": {},
            "body": [
                emit("circle", "red", "0.35"),
                emit("line", "blue", "0.65")
            ]
        })
        .to_string(),
    )
    .unwrap()
}

fn emit(shape: &str, color: &str, x: &str) -> Value {
    json!({
        "op": "emit",
        "binding": null,
        "fields": {
            "shape": {"expr": "semantic_ref", "category": "shape", "id": shape},
            "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
            "color": {"expr": "semantic_ref", "category": "color", "id": color},
            "position_x": {"expr": "exact_decimal", "value": x},
            "position_y": {"expr": "exact_decimal", "value": "0.5"},
            "count": {"expr": "integer", "value": 1}
        }
    })
}
