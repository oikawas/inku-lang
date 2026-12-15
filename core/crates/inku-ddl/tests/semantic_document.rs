use std::collections::{HashMap, HashSet};

use inku_ddl::{
    ClauseAtom, ClauseStream, CoreRoleKind, MacroDefinition, MacroLock, NormalizedDdlDocument,
    ResolvedInstructionLanguage, SEMANTIC_DOCUMENT_SCHEMA_ID,
    SEMANTIC_ENTITY_ASSOCIATION_SCHEMA_ID, SEMANTIC_INSTRUCTION_ASSOCIATION_SCHEMA_ID,
    SemanticContinuationIssueKind, SemanticDocumentResult, SemanticHead,
    SemanticInstructionAssociationResult, SemanticIssueCausalProvenance,
    SemanticUpstreamCausalRelation, SourceOccurrence, associate_semantic_document,
    associate_semantic_document_with_macro_binding, bind_macro_parameters,
    project_macro_semantic_ref, saijiki_asset,
};
use serde::Deserialize;

const FIXTURE: &str = include_str!("fixtures/semantic-document-v14.json");

#[test]
fn shape_constraints_keep_base_head_continuation_and_canonical_meaning() {
    for (inline, continuation, primitive, sides) in [
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤い正三角形を置く。",
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、正三角形を置く。三角は赤い。",
            "triangle",
            None,
        ),
        (
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、赤い六角形を置く。",
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に、六角形を置く。多角形は赤い。",
            "polygon",
            Some(6),
        ),
    ] {
        let build = |source| {
            associate_semantic_document(
                &NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, vec![])
                    .unwrap(),
            )
            .unwrap()
        };
        let inline = build(inline);
        let continuation = build(continuation);
        assert!(inline.ast.complete && continuation.ast.complete);
        assert_eq!(inline.canonical_bytes, continuation.canonical_bytes);
        let entity = &continuation.ast.instructions[0].entity;
        let SemanticHead::Primitive(head) = &entity.head else {
            panic!("primitive")
        };
        assert_eq!(head.identity.id, primitive);
        assert_eq!(entity.shape_constraint.as_ref().unwrap().value.sides, sides);
    }
}

#[test]
fn explicit_polygon_sides_and_named_polygon_share_regular_meaning() {
    let build = |source| {
        associate_semantic_document(
            &NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, vec![]).unwrap(),
        )
        .unwrap()
    };
    let named =
        build("place one red hexagon in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.");
    let counted = build(
        "place one red sides 6 polygon in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
    );
    assert!(named.ast.complete && counted.ast.complete);
    assert_eq!(named.canonical_bytes, counted.canonical_bytes);
    let conflict = build(
        "place one red hexagon in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3. the polygon sides 7.",
    );
    assert!(!conflict.ast.complete);
}

#[test]
fn layout_direction_continuation_has_same_meaning_and_distinct_source() {
    for (language, inline, continuation) in [
        (
            ResolvedInstructionLanguage::Ja,
            "中心に、横線を縦に三本並べる。",
            "中心に、横線を三本並べる。線は縦に。",
        ),
        (
            ResolvedInstructionLanguage::En,
            "arrange three horizontal lines vertically at center.",
            "arrange three horizontal lines at center. the line vertically.",
        ),
    ] {
        let build = |source| {
            associate_semantic_document(
                &NormalizedDdlDocument::new(source, language, vec![]).unwrap(),
            )
            .unwrap()
        };
        let left = build(inline);
        let right = build(continuation);
        assert!(
            right.ast.complete,
            "{continuation}: {:?} {:?}",
            right.issues, right.continuation_issues
        );
        assert_eq!(left.canonical_bytes, right.canonical_bytes);
        assert_ne!(
            left.ast.instructions[0]
                .layout_direction
                .as_ref()
                .unwrap()
                .provenance
                .source
                .span,
            right.ast.instructions[0]
                .layout_direction
                .as_ref()
                .unwrap()
                .provenance
                .source
                .span
        );
    }
}

#[test]
fn coordinated_head_group_and_predicate_reach_document_canonical_once() {
    let mut canonical = Vec::new();
    for (language, source) in [
        (ResolvedInstructionLanguage::Ja, "円と線を中心に置く。"),
        (
            ResolvedInstructionLanguage::En,
            "place a circle and a line at the center.",
        ),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = associate_semantic_document(&document).unwrap();
        assert!(result.ast.complete, "{source}");
        assert!(result.issues.is_empty(), "{source}");
        assert!(result.continuation_issues.is_empty(), "{source}");
        assert_eq!(result.ast.instructions.len(), 2, "{source}");
        assert_eq!(result.ast.coordinated_head_groups.len(), 1, "{source}");
        assert_eq!(
            result.ast.coordinated_head_groups[0].member_instruction_indices,
            [0, 1],
            "{source}"
        );
        assert_eq!(result.ast.group_predicates.len(), 1, "{source}");
        let edge = &result.ast.group_predicates[0];
        assert_eq!(edge.group_index, 0, "{source}");
        assert_eq!(
            edge.action.as_ref().map(|term| term.identity.id.as_str()),
            Some("place"),
            "{source}"
        );
        assert_eq!(
            edge.position.as_ref().map(|term| term.identity.id.as_str()),
            Some("center"),
            "{source}"
        );
        canonical.push(result.canonical_bytes.expect("complete group document"));
    }
    assert_eq!(canonical[0], canonical[1]);

    let source = "circle. the circle red. place a line and a square at the center.";
    let document =
        NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new()).unwrap();
    let remapped = associate_semantic_document(&document).unwrap();
    assert!(remapped.ast.complete);
    assert_eq!(remapped.ast.continuations.len(), 1);
    assert_eq!(remapped.ast.instructions.len(), 3);
    assert_eq!(remapped.ast.coordinated_head_groups.len(), 1);
    assert_eq!(
        remapped.ast.coordinated_head_groups[0].member_instruction_indices,
        [1, 2]
    );
    assert!(
        remapped.ast.coordinated_head_groups[0]
            .member_instruction_indices
            .iter()
            .all(|index| *index < remapped.ast.instructions.len())
    );

    let modified_source = "place a red circle and a thin line at the center.";
    let modified_document =
        NormalizedDdlDocument::new(modified_source, ResolvedInstructionLanguage::En, Vec::new())
            .unwrap();
    let modified = associate_semantic_document(&modified_document).unwrap();
    assert!(modified.ast.complete);
    assert!(modified.ast.continuations.is_empty());
    assert!(modified.continuation_issues.is_empty());
    assert_eq!(modified.ast.coordinated_head_groups.len(), 1);
    assert_eq!(modified.ast.group_predicates.len(), 1);
}

#[test]
fn coordination_and_continuation_predicate_overlap_fails_closed() {
    {
        let (language, source) = (
            ResolvedInstructionLanguage::En,
            "line. place the line and a circle.",
        );
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = associate_semantic_document(&document).unwrap();
        assert!(result.ast.continuations.is_empty(), "{source}");
        assert!(!result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_none(), "{source}");
        let conflicts = result
            .instruction_association
            .coordination_issues
            .iter()
            .filter(|issue| issue.kind.as_str() == "coordination_continuation_ownership_conflict")
            .collect::<Vec<_>>();
        assert_eq!(
            conflicts.len(),
            1,
            "{source}: groups={:?} edges={:?} actions={:?} instruction_issues={:?} continuation={:?}",
            result.ast.coordinated_head_groups,
            result.ast.group_predicates,
            result
                .ast
                .instructions
                .iter()
                .map(|instruction| instruction
                    .action
                    .as_ref()
                    .map(|term| term.identity.id.as_str()))
                .collect::<Vec<_>>(),
            result
                .instruction_association
                .issues
                .iter()
                .map(|issue| issue.kind.as_str())
                .collect::<Vec<_>>(),
            result
                .continuation_issues
                .iter()
                .map(|issue| issue.kind.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(conflicts[0].predicates.len(), 1, "{source}");
        assert!(
            conflicts[0].member_instruction_indices.len() >= 2,
            "{source}: conflict retains every group candidate"
        );
    }
}

const ARBITRATION_LIMITS: inku_ddl::MacroExpansionLimits = inku_ddl::MacroExpansionLimits {
    max_invocations: 8,
    max_depth: 8,
    max_evaluation_steps: 64,
    max_nodes_per_invocation: 32,
    max_total_nodes: 64,
};

/// Summary of the coordination and continuation arbitration of a document and
/// of its compile: the ownership-conflict issues, group edge actions, the
/// lock state, and the compile's conflict and diagnostic counts.
fn arbitration_summary(language: ResolvedInstructionLanguage, source: &str) -> String {
    let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
    let result = associate_semantic_document(&document).unwrap();
    let compilation = inku_ddl::compile_typed_ddl(
        NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        &[],
        Some(23),
        ARBITRATION_LIMITS,
    );
    let lock_state = compilation.compiler_lock.as_ref().map(|lock| lock.state);
    format!(
        "complete={} canonical={} instructions={} coordination={:?} continuation={:?} edges={:?} lock={:?} conflicts={} blocking={}",
        result.ast.complete,
        result.canonical_bytes.is_some(),
        result.ast.instructions.len(),
        result
            .instruction_association
            .coordination_issues
            .iter()
            .map(|issue| (
                issue.kind.as_str().to_owned(),
                issue.member_instruction_indices.clone(),
                issue.predicates.len()
            ))
            .collect::<Vec<_>>(),
        result
            .continuation_issues
            .iter()
            .map(|issue| issue.kind.as_str().to_owned())
            .collect::<Vec<_>>(),
        result
            .ast
            .group_predicates
            .iter()
            .map(|edge| (
                edge.group_index,
                edge.action.as_ref().map(|term| term.identity.id.clone()),
                edge.position.is_some()
            ))
            .collect::<Vec<_>>(),
        lock_state,
        compilation.conflicts.len(),
        compilation.blocking_diagnostics.len()
    )
}

#[test]
fn coordination_arbitration_is_unchanged_when_a_fill_group_follows_a_plain_group() {
    // Expected values were recorded before the continuation lookup was built
    // once for the whole arbitration.
    let en_conflict = r#"("coordination_continuation_ownership_conflict", [1, 2], 1)"#;
    for (language, source, instructions, expected) in [
        (
            ResolvedInstructionLanguage::En,
            "line. place the line and a circle. fill with red circles and blue points.",
            5,
            format!(
                "complete=false canonical=false instructions=5 coordination=[{en_conflict}] continuation=[] edges=[(1, Some(\"fill\"), false)] lock=Some(BlockedConflict) conflicts=1 blocking=0"
            ),
        ),
        (
            ResolvedInstructionLanguage::En,
            "line. place the line and a circle. fill a circle with red points and blue squares.",
            6,
            format!(
                "complete=false canonical=false instructions=6 coordination=[{en_conflict}] continuation=[] edges=[(1, Some(\"fill\"), false)] lock=Some(BlockedConflict) conflicts=1 blocking=0"
            ),
        ),
        (
            ResolvedInstructionLanguage::Ja,
            "線。線と円を置く。赤い円と青い点で埋める。",
            5,
            "complete=true canonical=true instructions=5 coordination=[] continuation=[] edges=[(0, Some(\"place\"), false), (1, Some(\"fill\"), false)] lock=Some(CanonicalReady) conflicts=0 blocking=0".to_owned(),
        ),
        (
            ResolvedInstructionLanguage::Ja,
            "線。線と円を置く。円を赤い点と青い四角で埋める。",
            6,
            "complete=true canonical=true instructions=6 coordination=[] continuation=[] edges=[(0, Some(\"place\"), false), (1, Some(\"fill\"), false)] lock=Some(CanonicalReady) conflicts=0 blocking=0".to_owned(),
        ),
    ] {
        let summary = arbitration_summary(language, source);
        assert!(
            summary.contains(&format!("instructions={instructions}")),
            "{source}: {summary}"
        );
        assert_eq!(summary, expected, "{source}");
    }
}

#[test]
fn coordinated_definite_imperative_object_is_blocked_without_prior_target() {
    for (source, expected_instruction_count, expected_continuation_markers) in [
        ("place the circle and a line.", 2, 1),
        ("ellipse. place the circle and a line.", 3, 1),
        ("circle. place the circle and a line.", 3, 1),
        ("place the circle and line.", 2, 2),
        ("circle. place the circle and line.", 3, 2),
    ] {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert_eq!(
            result.ast.instructions.len(),
            expected_instruction_count,
            "{source}"
        );
        assert!(!result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_none(), "{source}");
        assert!(result.ast.continuations.is_empty(), "{source}");
        let conflicts = result
            .instruction_association
            .coordination_issues
            .iter()
            .filter(|issue| issue.kind.as_str() == "coordination_continuation_ownership_conflict")
            .collect::<Vec<_>>();
        assert_eq!(conflicts.len(), 1, "{source}");
        let conflict = conflicts[0];
        assert_eq!(
            conflict.continuation_markers.len(),
            expected_continuation_markers,
            "{source}"
        );
        assert!(
            conflict
                .continuation_markers
                .iter()
                .all(|marker| marker.surface == "the"),
            "{source}"
        );
        assert_eq!(conflict.member_instruction_indices.len(), 2, "{source}");
        let member_surfaces = conflict
            .member_instruction_indices
            .iter()
            .map(|index| {
                result.instruction_association.ast.instructions[*index]
                    .entity
                    .head
                    .source()
                    .surface
                    .as_str()
            })
            .collect::<Vec<_>>();
        assert_eq!(member_surfaces, ["circle", "line"], "{source}");
        assert_eq!(conflict.predicates.len(), 1, "{source}");
        assert_eq!(conflict.predicates[0].term.identity.id, "place", "{source}");
        assert!(
            conflict
                .claim_spans
                .iter()
                .any(|span| { &source[span.start_byte..span.end_byte] == "place" }),
            "{source}"
        );
    }
}

#[test]
fn indefinite_article_introduces_a_distinct_entity() {
    for (source, expected_action) in [
        ("circle. a red circle.", None),
        ("circle. place a red circle.", Some("place")),
    ] {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert_eq!(
            result.ast.instructions.len(),
            2,
            "an indefinite noun phrase introduces a new entity: {source}"
        );
        assert!(
            result.ast.instructions[0].entity.color.is_none(),
            "{source}"
        );
        assert_eq!(
            result.ast.instructions[1]
                .entity
                .color
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("red"),
            "{source}"
        );
        assert_eq!(
            result.ast.instructions[1]
                .action
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            expected_action,
            "{source}"
        );
        for instruction in &result.ast.instructions {
            let occurrence = instruction.entity.head.source();
            assert_eq!(
                &source[occurrence.span.start_byte..occurrence.span.end_byte],
                occurrence.surface,
                "{source}"
            );
        }
        assert!(result.ast.continuations.is_empty(), "{source}");
        assert!(result.continuation_issues.is_empty(), "{source}");
        assert!(result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_some(), "{source}");
    }
}

#[test]
fn indefinite_articles_keep_single_introductions_and_ja_meaning_parity() {
    for (en, ja, expected_head, expected_position) in [
        ("place a circle.", "円を置く。", "circle", None),
        ("place an ellipse.", "楕円を置く。", "ellipse", None),
        (
            "place a circle at the center.",
            "円を中心に置く。",
            "circle",
            Some("center"),
        ),
    ] {
        let results = [
            (ResolvedInstructionLanguage::En, en),
            (ResolvedInstructionLanguage::Ja, ja),
        ]
        .map(|(language, source)| {
            let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
            associate_semantic_document(&document).unwrap()
        });

        for result in &results {
            assert_eq!(result.ast.instructions.len(), 1, "{en}");
            assert_eq!(
                match &result.ast.instructions[0].entity.head {
                    SemanticHead::Primitive(term) => term.identity.id.as_str(),
                    SemanticHead::MacroInvocation(_) => "macro",
                },
                expected_head,
                "{en}"
            );
            assert_eq!(
                result.ast.instructions[0]
                    .action
                    .as_ref()
                    .map(|term| term.identity.id.as_str()),
                Some("place"),
                "{en}"
            );
            assert_eq!(
                result.ast.instructions[0]
                    .position
                    .as_ref()
                    .map(|term| term.identity.id.as_str()),
                expected_position,
                "{en}"
            );
            assert!(result.ast.continuations.is_empty(), "{en}");
            assert!(result.continuation_issues.is_empty(), "{en}");
            assert!(result.ast.complete, "{en}");
        }
        assert_eq!(
            results[0].canonical_bytes, results[1].canonical_bytes,
            "{en}"
        );
    }
}

#[test]
fn definite_imperative_object_is_blocked_as_an_unsupported_role() {
    for (source, expected_instruction_count, expected_candidate_count) in [
        ("place the circle.", 0, 0),
        ("ellipse. place the circle.", 1, 0),
        ("circle. place the circle.", 1, 1),
    ] {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert_eq!(
            result.ast.instructions.len(),
            expected_instruction_count,
            "{source}"
        );
        assert!(result.ast.continuations.is_empty(), "{source}");
        assert_eq!(result.continuation_issues.len(), 1, "{source}");
        let issue = &result.continuation_issues[0];
        assert_eq!(
            issue.kind,
            SemanticContinuationIssueKind::UnsupportedPredicate,
            "{source}"
        );
        assert_eq!(issue.marker.surface, "the", "{source}");
        assert_eq!(
            issue
                .instruction
                .action
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("place"),
            "{source}"
        );
        let head = issue.instruction.entity.head.source();
        assert_eq!(
            &source[head.span.start_byte..head.span.end_byte],
            "circle",
            "{source}"
        );
        assert_eq!(
            issue.candidate_targets.len(),
            expected_candidate_count,
            "{source}"
        );
        assert!(!result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_none(), "{source}");
    }
}

#[test]
fn multi_head_continuation_predicate_occurrences_have_one_exclusive_owner() {
    for (language, source, expected_claims) in [
        (
            ResolvedInstructionLanguage::Ja,
            "線 円。線は 円は 小さく 揺れる。",
            2,
        ),
        (
            ResolvedInstructionLanguage::En,
            "line circle. the line the circle swaying narrowly.",
            2,
        ),
        (
            ResolvedInstructionLanguage::Ja,
            "線 円。線は 円は 置く。",
            1,
        ),
        (
            ResolvedInstructionLanguage::En,
            "line circle. the line the circle place.",
            1,
        ),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = associate_semantic_document(&document).unwrap();
        assert!(result.ast.continuations.is_empty(), "{source}");
        assert_eq!(result.continuation_issues.len(), 2, "{source}");
        assert!(result.continuation_issues.iter().all(|issue| {
            issue.kind == SemanticContinuationIssueKind::AmbiguousTarget
                && issue.candidate_targets.len() == 2
                && issue.consumed_upstream_spans.len() == expected_claims
                && issue.consumed_upstream_spans.first() == Some(&issue.predicate_span)
        }));
        let mut claims_by_span = HashMap::<(usize, usize), usize>::new();
        for issue in &result.continuation_issues {
            for claim in &issue.consumed_upstream_spans {
                *claims_by_span
                    .entry((claim.start_byte, claim.end_byte))
                    .or_default() += 1;
            }
        }
        assert_eq!(claims_by_span.len(), expected_claims, "{source}");
        assert!(claims_by_span.values().all(|claims| *claims == 2));
        let retained_upstream_occurrences = result
            .instruction_association
            .association
            .issues
            .iter()
            .map(|issue| issue.occurrences.len())
            .sum::<usize>()
            + result
                .instruction_association
                .issues
                .iter()
                .map(|issue| issue.occurrences.len())
                .sum::<usize>();
        assert_eq!(retained_upstream_occurrences, expected_claims, "{source}");
        assert_eq!(result.owned_continuation_occurrence_count, 4, "{source}");
        assert_eq!(
            result.delivered_continuation_occurrence_count,
            result.owned_continuation_occurrence_count,
            "{source}"
        );
        assert!(!result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_none(), "{source}");
        let claimed_spans = result
            .ast
            .continuations
            .iter()
            .flat_map(|edge| edge.consumed_upstream_spans.iter().copied())
            .collect::<Vec<_>>();
        assert_eq!(
            claimed_spans
                .iter()
                .map(|span| (span.start_byte, span.end_byte))
                .collect::<HashSet<_>>()
                .len(),
            claimed_spans.len(),
            "one predicate source occurrence cannot be cloned into multiple edges: {source}"
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    schema: String,
    version: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    language: String,
    source: String,
    ground: Option<String>,
    instruction_count: usize,
    document_issue_kinds: Vec<String>,
    association_issue_kinds: Vec<String>,
    instruction_issue_kinds: Vec<String>,
    canonical: Option<String>,
    instruction_canonical: Option<String>,
    ground_occurrence_count: usize,
    #[serde(default)]
    instruction_proportion_aspects: Vec<Option<String>>,
    #[serde(default)]
    instruction_proportion_width_extents: Vec<Option<String>>,
    #[serde(default)]
    instruction_proportion_arc_forms: Vec<Option<String>>,
    #[serde(default)]
    instruction_thinnesses: Vec<Option<String>>,
}

#[test]
fn fixture_associates_document_global_ground_without_reparsing_instruction_ownership() {
    let fixture = load_fixture();
    let mut canonical_by_case = HashMap::new();

    for case in &fixture.cases {
        let document = NormalizedDdlDocument::new(
            case.source.clone(),
            parse_language(&case.language, &case.id),
            Vec::new(),
        )
        .unwrap_or_else(|error| panic!("{}: unexpected document diagnostic: {error}", case.id));
        let result = associate_semantic_document(&document)
            .unwrap_or_else(|error| panic!("{}: unexpected clause-stream error: {error}", case.id));

        assert_eq!(result.schema_id, SEMANTIC_DOCUMENT_SCHEMA_ID, "{}", case.id);
        assert_eq!(
            result.instruction_association.schema_id, SEMANTIC_INSTRUCTION_ASSOCIATION_SCHEMA_ID,
            "{}: accepted instruction schema remains unchanged",
            case.id
        );
        assert_eq!(
            result.instruction_association.association.schema_id,
            SEMANTIC_ENTITY_ASSOCIATION_SCHEMA_ID,
            "{}: accepted entity schema remains unchanged",
            case.id
        );
        assert_eq!(
            result
                .ast
                .ground
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            case.ground.as_deref(),
            "{}",
            case.id
        );
        assert_eq!(
            result.ast.instructions.len(),
            case.instruction_count,
            "{}",
            case.id
        );
        if !case.instruction_thinnesses.is_empty() {
            assert_eq!(
                result
                    .ast
                    .instructions
                    .iter()
                    .map(|instruction| {
                        instruction
                            .entity
                            .thinness
                            .as_ref()
                            .map(|thinness| thinness.value.as_str())
                    })
                    .collect::<Vec<_>>(),
                case.instruction_thinnesses
                    .iter()
                    .map(|value| value.as_deref())
                    .collect::<Vec<_>>(),
                "{}: document nested core Thinness",
                case.id
            );
        }
        assert_eq!(
            result.ast.instructions, result.instruction_association.ast.instructions,
            "{}: accepted instruction AST is retained unchanged",
            case.id
        );
        if !case.instruction_proportion_aspects.is_empty() {
            assert_eq!(
                result
                    .ast
                    .instructions
                    .iter()
                    .map(|instruction| {
                        instruction
                            .entity
                            .proportion
                            .aspect
                            .as_ref()
                            .map(|term| term.identity.id.as_str())
                    })
                    .collect::<Vec<_>>(),
                case.instruction_proportion_aspects
                    .iter()
                    .map(|value| value.as_deref())
                    .collect::<Vec<_>>(),
                "{}: document retains Proportion aspect",
                case.id
            );
            assert_eq!(
                result
                    .ast
                    .instructions
                    .iter()
                    .map(|instruction| {
                        instruction
                            .entity
                            .proportion
                            .width_extent
                            .as_ref()
                            .map(|term| term.identity.id.as_str())
                    })
                    .collect::<Vec<_>>(),
                case.instruction_proportion_width_extents
                    .iter()
                    .map(|value| value.as_deref())
                    .collect::<Vec<_>>(),
                "{}: document retains Proportion width extent",
                case.id
            );
            assert_eq!(
                result
                    .ast
                    .instructions
                    .iter()
                    .map(|instruction| {
                        instruction
                            .entity
                            .proportion
                            .arc_form
                            .as_ref()
                            .map(|term| term.identity.id.as_str())
                    })
                    .collect::<Vec<_>>(),
                case.instruction_proportion_arc_forms
                    .iter()
                    .map(|value| value.as_deref())
                    .collect::<Vec<_>>(),
                "{}: document retains Proportion arc form",
                case.id
            );
        }
        assert_eq!(
            result
                .issues
                .iter()
                .map(|issue| issue.kind.as_str())
                .collect::<Vec<_>>(),
            case.document_issue_kinds
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            "{}",
            case.id
        );
        assert_eq!(
            result
                .instruction_association
                .association
                .issues
                .iter()
                .map(|issue| issue.kind.as_str())
                .collect::<Vec<_>>(),
            case.association_issue_kinds
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            "{}",
            case.id
        );
        assert_eq!(
            instruction_issue_kinds(&result.instruction_association),
            case.instruction_issue_kinds,
            "{}",
            case.id
        );
        assert_eq!(
            result.canonical_bytes.as_deref(),
            case.canonical.as_ref().map(String::as_bytes),
            "{}",
            case.id
        );
        assert_eq!(
            result.instruction_association.canonical_bytes.as_deref(),
            case.instruction_canonical.as_ref().map(String::as_bytes),
            "{}: accepted instruction canonical bytes remain unchanged",
            case.id
        );
        assert_eq!(
            result.ast.complete,
            result.instruction_association.ast.complete && result.issues.is_empty(),
            "{}: only instruction-complete, document-issue-free AST is complete",
            case.id
        );
        assert_eq!(
            result.owned_ground_occurrence_count, case.ground_occurrence_count,
            "{}",
            case.id
        );
        assert_eq!(
            result.delivered_ground_occurrence_count, result.owned_ground_occurrence_count,
            "{}: every Ground occurrence is delivered exactly once",
            case.id
        );
        assert_ground_provenance(case, &result);
        assert_ground_occurrence_join(case, &result);

        if let Some(canonical) = &case.canonical {
            canonical_by_case.insert(case.id.as_str(), canonical.as_str());
        }
    }

    let equivalent = [
        "ja-paper-leading",
        "en-paper-trailing",
        "paper-soft-line-break",
    ]
    .map(|id| canonical_by_case[id]);
    assert!(equivalent.windows(2).all(|pair| pair[0] == pair[1]));
    assert_ne!(
        canonical_by_case["ground-only-washi"],
        canonical_by_case["ground-only-canvas"]
    );
}

#[test]
fn marked_subject_predicate_continues_the_unique_prior_entity() {
    let mut canonical = Vec::new();
    for (language, source) in [
        (
            ResolvedInstructionLanguage::Ja,
            "画面の横1/3〜2/3、縦1/3〜2/3の範囲に鉛筆の細い線をひとつ置く。線は小さく揺れる。",
        ),
        (
            ResolvedInstructionLanguage::En,
            "place one thin pencil line in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3. the line swaying narrowly.",
        ),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert_eq!(
            result.ast.instructions.len(),
            1,
            "marked subject predicate must continue one prior entity: {source}"
        );
        assert_eq!(result.ast.continuations.len(), 1, "{source}");
        assert!(result.continuation_issues.is_empty(), "{source}");
        assert_eq!(result.owned_continuation_occurrence_count, 2, "{source}");
        assert_eq!(
            result.delivered_continuation_occurrence_count,
            result.owned_continuation_occurrence_count,
            "{source}"
        );
        assert_eq!(
            result.ast.instructions[0]
                .entity
                .fluctuation
                .amplitude
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("narrowly"),
            "{source}"
        );
        assert_eq!(
            result.ast.instructions[0]
                .entity
                .fluctuation
                .quality
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("swaying"),
            "{source}"
        );
        assert!(result.ast.complete, "{source}");
        canonical.push(result.canonical_bytes.unwrap());
    }
    assert_eq!(canonical[0], canonical[1]);
}

#[test]
fn inline_and_continuation_forms_share_primitive_canonical_meaning() {
    let sources = ["赤い円を中心に置く。", "円を中心に置く。円は赤い。"];
    let results = sources.map(|source| {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new())
                .unwrap();
        associate_semantic_document(&document).unwrap()
    });

    for result in &results {
        assert!(result.ast.complete);
        assert_eq!(result.ast.instructions.len(), 1);
        assert_eq!(
            result.ast.instructions[0]
                .entity
                .color
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("red")
        );
        assert_eq!(
            result.ast.instructions[0]
                .position
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("center")
        );
    }

    assert!(results[0].ast.continuations.is_empty());
    let continuation = &results[1].ast.continuations[0];
    assert_eq!(continuation.target_instruction_index, 0);
    assert_eq!(continuation.reintroduced_head.source().surface, "円");
    assert_eq!(continuation.marker.surface, "は");
    assert_eq!(
        &sources[1][continuation.predicate_span.start_byte..continuation.predicate_span.end_byte],
        "赤い"
    );
    assert_eq!(
        results[0].canonical_bytes, results[1].canonical_bytes,
        "surface continuation syntax must not change resolved canonical meaning"
    );
}

#[test]
fn continuation_target_cardinality_and_boundary_fail_closed_without_order_fallback() {
    for (source, expected) in [
        (
            "circle. the line swaying narrowly.",
            SemanticContinuationIssueKind::MissingTarget,
        ),
        (
            "line. line. the line swaying narrowly.",
            SemanticContinuationIssueKind::AmbiguousTarget,
        ),
        (
            "line. mystery. the line swaying narrowly.",
            SemanticContinuationIssueKind::BlockedBoundary,
        ),
        (
            "line. mystery. orchard. the line swaying narrowly.",
            SemanticContinuationIssueKind::BlockedBoundary,
        ),
        (
            "narrowly line. the line broadly swaying.",
            SemanticContinuationIssueKind::ConflictingPredicate,
        ),
    ] {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert_eq!(result.continuation_issues.len(), 1, "{source}");
        assert_eq!(result.continuation_issues[0].kind, expected, "{source}");
        match expected {
            SemanticContinuationIssueKind::BlockedBoundary => {
                let SemanticIssueCausalProvenance::UpstreamDiagnostics(causes) =
                    &result.continuation_issues[0].causal_provenance
                else {
                    panic!("blocked continuation retains its diagnostic boundary: {source}");
                };
                let expected_count = if source.contains("orchard") { 2 } else { 1 };
                assert_eq!(causes.len(), expected_count, "{source}");
                assert!(causes.iter().all(|cause| {
                    cause.relation == SemanticUpstreamCausalRelation::ContinuationBoundary
                }));
                assert!(
                    causes
                        .windows(2)
                        .all(|pair| pair[0].span.start_byte < pair[1].span.start_byte),
                    "{source}"
                );
            }
            _ => assert_eq!(
                result.continuation_issues[0].causal_provenance,
                SemanticIssueCausalProvenance::Unattributed,
                "independent continuation issue stays explicitly unattributed: {source}"
            ),
        }
        assert!(!result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_none(), "{source}");
        assert_eq!(result.owned_continuation_occurrence_count, 2, "{source}");
        assert_eq!(
            result.delivered_continuation_occurrence_count,
            result.owned_continuation_occurrence_count,
            "{source}"
        );
    }
}

#[test]
fn leading_marked_predicate_is_missing_target_but_head_only_remains_independent() {
    for (language, source) in [
        (ResolvedInstructionLanguage::Ja, "線は小さく揺れる。"),
        (
            ResolvedInstructionLanguage::En,
            "the line swaying narrowly.",
        ),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert!(result.ast.instructions.is_empty(), "{source}");
        assert!(result.ast.continuations.is_empty(), "{source}");
        assert_eq!(result.continuation_issues.len(), 1, "{source}");
        assert_eq!(
            result.continuation_issues[0].kind,
            SemanticContinuationIssueKind::MissingTarget,
            "{source}"
        );
        assert!(!result.ast.complete, "{source}");
        assert!(result.canonical_bytes.is_none(), "{source}");
        assert_eq!(result.owned_continuation_occurrence_count, 2, "{source}");
        assert_eq!(
            result.delivered_continuation_occurrence_count,
            result.owned_continuation_occurrence_count,
            "{source}"
        );
    }

    for (language, source) in [
        (ResolvedInstructionLanguage::Ja, "線は。"),
        (ResolvedInstructionLanguage::En, "the line."),
    ] {
        let document = NormalizedDdlDocument::new(source, language, Vec::new()).unwrap();
        let result = associate_semantic_document(&document).unwrap();

        assert_eq!(result.ast.instructions.len(), 1, "{source}");
        assert!(result.ast.continuations.is_empty(), "{source}");
        assert!(result.continuation_issues.is_empty(), "{source}");
        assert_eq!(result.owned_continuation_occurrence_count, 0, "{source}");
    }
}

#[test]
fn continuation_preserves_original_fields_and_accepts_reordered_predicate_atoms() {
    let sources = [
        "place one thin pencil line at center. the line swaying narrowly.",
        "place one thin pencil line at center. the line narrowly swaying.",
    ];
    let results = sources.map(|source| {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        associate_semantic_document(&document).unwrap()
    });
    for result in &results {
        assert!(result.ast.complete);
        assert_eq!(result.ast.instructions.len(), 1);
        let instruction = &result.ast.instructions[0];
        assert_eq!(
            instruction
                .entity
                .quantity
                .as_ref()
                .map(|value| value.value),
            Some(1)
        );
        assert_eq!(
            instruction
                .entity
                .thinness
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("fine")
        );
        assert_eq!(
            instruction
                .entity
                .touch
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("pencil")
        );
        assert_eq!(
            instruction
                .action
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("place")
        );
        assert_eq!(
            instruction
                .position
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("center")
        );
    }
    assert_eq!(results[0].canonical_bytes, results[1].canonical_bytes);
}

#[test]
fn continuation_delivers_each_bounded_predicate_dimension_and_action_once() {
    let document = NormalizedDdlDocument::new(
        "line. the flat dense tall thin small line place.",
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    let result = associate_semantic_document(&document).unwrap();

    assert!(
        result.ast.complete,
        "association={:?} instruction={:?} continuation={:?}",
        result
            .instruction_association
            .association
            .issues
            .iter()
            .map(|issue| issue.kind.as_str())
            .collect::<Vec<_>>(),
        result
            .instruction_association
            .issues
            .iter()
            .map(|issue| issue.kind.as_str())
            .collect::<Vec<_>>(),
        result
            .continuation_issues
            .iter()
            .map(|issue| issue.kind.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(result.ast.instructions.len(), 1);
    assert_eq!(result.ast.continuations.len(), 1);
    let instruction = &result.ast.instructions[0];
    assert_eq!(
        instruction
            .entity
            .surface
            .quality
            .as_ref()
            .map(|term| term.identity.id.as_str()),
        Some("solid")
    );
    assert_eq!(
        instruction
            .entity
            .surface
            .intensity
            .as_ref()
            .map(|term| term.identity.id.as_str()),
        Some("dense")
    );
    assert_eq!(
        instruction
            .entity
            .proportion
            .aspect
            .as_ref()
            .map(|term| term.identity.id.as_str()),
        Some("tall")
    );
    assert_eq!(
        instruction
            .entity
            .thinness
            .as_ref()
            .map(|value| value.value.as_str()),
        Some("fine")
    );
    assert_eq!(
        instruction
            .entity
            .relative_scale
            .as_ref()
            .map(|value| value.value.as_str()),
        Some("small")
    );
    assert_eq!(
        instruction
            .action
            .as_ref()
            .map(|term| term.identity.id.as_str()),
        Some("place")
    );
    assert_eq!(result.owned_continuation_occurrence_count, 2);
    assert_eq!(
        result.delivered_continuation_occurrence_count,
        result.owned_continuation_occurrence_count
    );
}

#[test]
fn schema_fixture_and_required_document_boundaries_are_guarded() {
    let fixture = load_fixture();
    assert_eq!(SEMANTIC_DOCUMENT_SCHEMA_ID, "inku.semantic-document.v21");
    assert_eq!(
        SEMANTIC_ENTITY_ASSOCIATION_SCHEMA_ID,
        "inku.semantic-entity-association.v20"
    );
    assert_eq!(
        SEMANTIC_INSTRUCTION_ASSOCIATION_SCHEMA_ID,
        "inku.semantic-instruction-association.v24"
    );
    assert_eq!(fixture.schema, "inku.semantic-document-fixture.v17");
    assert_eq!(fixture.version, 17);
    assert_eq!(FIXTURE.as_bytes().last(), Some(&b'\n'));

    let ids = fixture
        .cases
        .iter()
        .map(|case| case.id.as_str())
        .collect::<HashSet<_>>();
    assert_eq!(ids.len(), fixture.cases.len());
    for required in [
        "no-ground-unspecified",
        "en-core-thinness",
        "ja-paper-leading",
        "en-paper-trailing",
        "paper-soft-line-break",
        "ground-with-multiple-instructions",
        "ground-only-washi",
        "ground-only-canvas",
        "conflicting-grounds",
        "surface-and-ground-coexist",
        "ground-preserves-i590-instruction",
        "ground-with-upstream-issue",
        "ground-with-instruction-issue",
    ] {
        assert!(
            ids.contains(required),
            "missing required fixture case: {required}"
        );
    }
}

#[test]
fn head_only_multi_head_document_preserves_order_and_is_canonical_ready() {
    let mut canonical = Vec::new();
    for source in ["paper circle line", "paper line circle"] {
        let document =
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                .unwrap();
        let result = associate_semantic_document(&document).unwrap();
        assert!(result.issues.is_empty());
        assert!(result.instruction_association.issues.is_empty());
        assert!(result.instruction_association.relation_issues.is_empty());
        assert!(result.ast.complete);
        assert_eq!(
            result
                .ast
                .ground
                .as_ref()
                .map(|term| term.identity.id.as_str()),
            Some("paper")
        );
        assert_eq!(result.ast.instructions.len(), 2);
        assert_eq!(
            result
                .ast
                .instructions
                .iter()
                .map(|instruction| match &instruction.entity.head {
                    SemanticHead::Primitive(term) => term.identity.id.as_str(),
                    SemanticHead::MacroInvocation(_) => "macro",
                })
                .collect::<Vec<_>>(),
            source.split_whitespace().skip(1).collect::<Vec<_>>()
        );
        canonical.push(result.canonical_bytes.unwrap());
    }
    assert_ne!(canonical[0], canonical[1]);
}

#[test]
fn document_preserves_ground_and_source_ordered_pre_head_modifier_ownership() {
    let document = NormalizedDdlDocument::new(
        "paper red circle blue line",
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    let result = associate_semantic_document(&document).unwrap();

    assert!(result.issues.is_empty());
    assert!(result.instruction_association.issues.is_empty());
    assert!(result.instruction_association.relation_issues.is_empty());
    assert!(result.ast.complete);
    assert_eq!(result.ast.ground.as_ref().unwrap().identity.id, "paper");
    assert_eq!(
        result
            .ast
            .instructions
            .iter()
            .map(|instruction| {
                instruction
                    .entity
                    .color
                    .as_ref()
                    .unwrap()
                    .identity
                    .id
                    .as_str()
            })
            .collect::<Vec<_>>(),
        ["red", "blue"]
    );
    assert!(result.canonical_bytes.is_some());
}

#[test]
fn every_accepted_ground_row_projects_to_one_document_global_identity() {
    let category = saijiki_asset()
        .categories
        .iter()
        .find(|category| category.key == "ji")
        .expect("accepted asset has the Ground category");
    assert_eq!(category.words.len(), 7);

    let mut ids = HashSet::new();
    for word in &category.words {
        let projection = project_macro_semantic_ref(&category.key, &word.surface_ja)
            .expect("accepted Ground row has canonical identity");
        let source = format!(
            "{}.",
            word.surface_en
                .as_deref()
                .expect("accepted Ground row has English source surface")
        );
        let document = NormalizedDdlDocument::new(
            source,
            inku_ddl::ResolvedInstructionLanguage::En,
            Vec::new(),
        )
        .expect("accepted Ground row forms a normalized document");
        let result = associate_semantic_document(&document)
            .expect("accepted Ground row forms a semantic document");
        assert!(result.issues.is_empty(), "{}", projection.canonical_id);
        assert!(
            result.ast.instructions.is_empty(),
            "{}",
            projection.canonical_id
        );
        let ground = result.ast.ground.as_ref().expect("one explicit Ground");
        assert_eq!(ground.identity.category, "ground");
        assert_eq!(ground.identity.id, projection.canonical_id);
        assert!(ids.insert(ground.identity.id.clone()));
        assert_eq!(result.owned_ground_occurrence_count, 1);
        assert_eq!(result.delivered_ground_occurrence_count, 1);
    }

    assert_eq!(
        ids,
        [
            "paper",
            "washi",
            "ink_wash",
            "charcoal_ground",
            "canvas",
            "drawing_paper",
            "mezzotint",
        ]
        .map(str::to_owned)
        .into_iter()
        .collect()
    );
}

#[test]
fn document_retains_ground_and_owned_relation_edge_without_reparse() {
    let asset = saijiki_asset();
    let shapes = asset
        .categories
        .iter()
        .find(|category| category.key == "katachi")
        .expect("accepted asset has Primitive rows");
    let english_shape = |name: &str| {
        shapes
            .words
            .iter()
            .find(|word| word.surface_en.as_deref() == Some(name))
            .and_then(|word| word.surface_en.as_deref())
            .expect("accepted English Primitive surface")
    };
    let ground = asset
        .categories
        .iter()
        .find(|category| category.key == "ji")
        .and_then(|category| category.words.first())
        .and_then(|word| word.surface_en.as_deref())
        .expect("accepted Ground English surface");
    let relation = asset
        .relations
        .iter()
        .find(|relation| relation.relation_type == "along")
        .expect("accepted along relation");
    let literal = relation
        .literals_en
        .first()
        .expect("accepted along EN literal");
    let source = format!(
        "{ground}. {}. {} {literal}.",
        english_shape("line"),
        english_shape("circle")
    );
    let document = NormalizedDdlDocument::new(
        source,
        inku_ddl::ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .expect("Ground and relation source forms a document");
    let result = associate_semantic_document(&document)
        .expect("Ground and relation source forms a semantic document");

    assert!(result.issues.is_empty());
    assert!(result.instruction_association.relation_issues.is_empty());
    assert_eq!(
        result.ast.instructions,
        result.instruction_association.ast.instructions
    );
    assert!(result.ast.ground.is_some());
    assert_eq!(result.ast.instructions.len(), 2);
    let relation = result.ast.instructions[1]
        .relation
        .as_ref()
        .expect("current instruction retains relation");
    assert_eq!(relation.kind.as_str(), "along");
    assert_eq!(relation.reference.as_str(), "previous_one");
    assert_eq!(relation.provenance.surface, *literal);

    let canonical: serde_json::Value = serde_json::from_slice(
        result
            .canonical_bytes
            .as_deref()
            .expect("issue-free document canonical"),
    )
    .expect("document canonical JSON");
    assert_eq!(canonical["schema"], "inku.semantic-document.v21");
    assert_eq!(canonical["instructions"][1]["relation"]["kind"], "along");
    assert_eq!(
        canonical["instructions"][1]["relation"]["reference"],
        "previous_one"
    );
    assert_eq!(
        canonical["instructions"][1]["relation"]
            .as_object()
            .map(|object| object.len()),
        Some(2)
    );
}

fn load_fixture() -> Fixture {
    serde_json::from_str(FIXTURE).expect("fixture must be valid JSON")
}

fn parse_language(value: &str, case_id: &str) -> inku_ddl::ResolvedInstructionLanguage {
    match value {
        "ja" => inku_ddl::ResolvedInstructionLanguage::Ja,
        "en" => inku_ddl::ResolvedInstructionLanguage::En,
        _ => panic!("{case_id}: invalid fixture language"),
    }
}

fn instruction_issue_kinds(result: &SemanticInstructionAssociationResult) -> Vec<String> {
    result
        .issues
        .iter()
        .map(|issue| {
            let role = issue
                .occurrences
                .first()
                .expect("instruction issue owns occurrences")
                .role
                .as_str();
            format!("{role}:{}", issue.kind.as_str())
        })
        .collect()
}

fn assert_ground_provenance(case: &Case, result: &SemanticDocumentResult) {
    if let Some(ground) = &result.ast.ground {
        assert_source_occurrence(
            case,
            &ground.provenance.source,
            &result.instruction_association.association.clause_stream,
        );
    }
    for issue in &result.issues {
        for occurrence in &issue.occurrences {
            assert_source_occurrence(
                case,
                &occurrence.provenance.source,
                &result.instruction_association.association.clause_stream,
            );
        }
    }
}

fn assert_source_occurrence(case: &Case, occurrence: &SourceOccurrence, stream: &ClauseStream) {
    let span = occurrence.span;
    assert!(
        span.start_byte < span.end_byte && span.end_byte <= case.source.len(),
        "{}: invalid occurrence span",
        case.id
    );
    assert_eq!(
        occurrence.surface,
        case.source[span.start_byte..span.end_byte],
        "{}: source slice mismatch",
        case.id
    );
    let atom = stream
        .clauses
        .get(occurrence.clause_index)
        .and_then(|clause| clause.atoms.get(occurrence.atom_index))
        .unwrap_or_else(|| panic!("{}: invalid clause / atom provenance", case.id));
    assert_eq!(atom.span(), occurrence.span, "{}: atom provenance", case.id);
}

fn assert_ground_occurrence_join(case: &Case, result: &SemanticDocumentResult) {
    let input = result
        .instruction_association
        .association
        .clause_stream
        .clauses
        .iter()
        .flat_map(|clause| &clause.atoms)
        .filter_map(|atom| match atom {
            ClauseAtom::CoreRole(term) if term.role == CoreRoleKind::Ground => Some(term.span),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut output = result
        .ast
        .ground
        .iter()
        .map(|ground| ground.provenance.source.span)
        .chain(result.issues.iter().flat_map(|issue| {
            issue
                .occurrences
                .iter()
                .map(|term| term.provenance.source.span)
        }))
        .collect::<Vec<_>>();
    output.sort_by_key(|span| span.start_byte);
    assert_eq!(output, input, "{}: Ground occurrence join", case.id);
}

#[test]
fn core_thinness_reaches_the_document_root_without_reparse_or_default() {
    let document = NormalizedDdlDocument::new(
        "thin circle paper",
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    let result = associate_semantic_document(&document).unwrap();

    assert!(result.issues.is_empty());
    assert_eq!(result.ast.instructions.len(), 1);
    assert_eq!(result.ast.ground.as_ref().unwrap().identity.id, "paper");
    let thinness = result.ast.instructions[0]
        .entity
        .thinness
        .as_ref()
        .expect("document retains nested explicit thinness");
    assert_eq!(thinness.value.as_str(), "fine");
    assert_eq!(thinness.provenance.surface, "thin");
    let canonical = std::str::from_utf8(result.canonical_bytes.as_deref().unwrap()).unwrap();
    assert!(canonical.contains("\"thinness\":\"fine\""));
}

#[test]
fn core_relative_scale_reaches_the_document_root_without_reparse_or_default() {
    let document = NormalizedDdlDocument::new(
        "small circle paper",
        ResolvedInstructionLanguage::En,
        Vec::new(),
    )
    .unwrap();
    let result = associate_semantic_document(&document).unwrap();
    assert!(result.issues.is_empty());
    let relative_scale = result.ast.instructions[0]
        .entity
        .relative_scale
        .as_ref()
        .expect("document retains nested explicit relative scale");
    assert_eq!(relative_scale.value.as_str(), "small");
    assert_eq!(relative_scale.provenance.surface, "small");
    assert!(result.ast.instructions[0].entity.thinness.is_none());
    let canonical = std::str::from_utf8(result.canonical_bytes.as_deref().unwrap()).unwrap();
    assert!(canonical.contains("\"relative_scale\":\"small\""));
}

#[test]
fn macro_parameter_ground_is_not_redelivered_but_unbound_ground_reaches_document_owner() {
    let ground_surface = saijiki_asset()
        .categories
        .iter()
        .find(|category| category.key == "ji")
        .and_then(|category| category.words.first())
        .and_then(|word| word.surface_en.as_deref())
        .expect("accepted Ground has English surface");
    let bound_definition = document_macro_definition(
        "Bound",
        serde_json::json!({
            "ground": {"type": "semantic_ref", "category": "ground"}
        }),
    );
    let bound_source = format!("｛Bound｝ {ground_surface}");
    let bound_document =
        document_macro_document(&bound_source, std::slice::from_ref(&bound_definition));
    let bound_binding =
        bind_macro_parameters(&bound_document, std::slice::from_ref(&bound_definition)).unwrap();
    let bound = associate_semantic_document_with_macro_binding(&bound_document, bound_binding);

    assert!(bound.issues.is_empty());
    assert!(bound.ast.ground.is_none());
    assert_eq!(bound.owned_ground_occurrence_count, 0);
    assert_eq!(bound.delivered_ground_occurrence_count, 0);
    assert_eq!(bound.ast.instructions.len(), 1);
    let SemanticHead::MacroInvocation(head) = &bound.ast.instructions[0].entity.head else {
        panic!("expected MacroInvocation head");
    };
    assert_eq!(head.parameters.len(), 1);
    assert_eq!(head.parameters[0].name, "ground");
    assert!(
        bound
            .instruction_association
            .association
            .macro_parameter_binding
            .is_some()
    );
    let bound_canonical: serde_json::Value = serde_json::from_slice(
        bound
            .canonical_bytes
            .as_deref()
            .expect("complete canonical"),
    )
    .unwrap();
    assert_eq!(bound_canonical["schema"], "inku.semantic-document.v21");
    assert!(bound_canonical["ground"].is_null());

    let outer_definition = document_macro_definition("Outer", serde_json::json!({}));
    let outer_source = format!("｛Outer｝ {ground_surface}");
    let outer_document =
        document_macro_document(&outer_source, std::slice::from_ref(&outer_definition));
    let outer_binding =
        bind_macro_parameters(&outer_document, std::slice::from_ref(&outer_definition)).unwrap();
    let outer = associate_semantic_document_with_macro_binding(&outer_document, outer_binding);
    assert_eq!(
        outer
            .ast
            .ground
            .as_ref()
            .map(|term| term.identity.category.as_str()),
        Some("ground")
    );
    assert_eq!(outer.owned_ground_occurrence_count, 1);
    assert_eq!(outer.delivered_ground_occurrence_count, 1);
}

fn document_macro_definition(heading: &str, parameters: serde_json::Value) -> MacroDefinition {
    MacroDefinition::from_json(
        &serde_json::json!({
            "schema": "inku.macro-definition.v1",
            "namespace": "Nature",
            "heading": heading,
            "version": "1.0.0",
            "parameters": parameters,
            "components": {},
            "body": []
        })
        .to_string(),
    )
    .expect("synthetic document macro definition parses")
}

#[test]
fn declared_core_values_keep_exact_non_asset_owner_and_ordinary_modifiers() {
    let definition = document_macro_definition(
        "Core",
        serde_json::json!({
            "width":{"type":"semantic_ref","category":"thinness"},
            "scale":{"type":"semantic_ref","category":"relative_scale"}
        }),
    );
    for source in [
        "thin small ｛Core｝! very thin large circle.",
        "small ｛Core｝ thin. very thin large circle.",
    ] {
        let document = document_macro_document(source, std::slice::from_ref(&definition));
        let binding = bind_macro_parameters(&document, std::slice::from_ref(&definition)).unwrap();
        assert!(
            binding.diagnostics.is_empty(),
            "{source}: {:?}",
            binding.diagnostics
        );
        for parameter in &binding.complete[0].parameters {
            assert!(matches!(
                parameter.value,
                inku_ddl::BoundMacroParameterValue::CoreModifier { .. }
            ));
            assert_eq!(
                parameter.definition_identity,
                definition.identity().unwrap()
            );
            assert_eq!(
                &source[parameter.source_span.start_byte..parameter.source_span.end_byte],
                parameter.source_surface
            );
        }
        let result = associate_semantic_document_with_macro_binding(&document, binding);
        assert!(result.ast.complete, "{source}: {:?}", result.issues);
        assert_eq!(result.ast.instructions.len(), 2);
        let macro_entity = &result.ast.instructions[0].entity;
        assert!(macro_entity.thinness.is_none());
        assert!(macro_entity.relative_scale.is_none());
        let SemanticHead::MacroInvocation(head) = &macro_entity.head else {
            panic!("macro owner");
        };
        for parameter in &head.parameters {
            assert!(parameter.source_asset_id.is_none());
            assert!(parameter.canonical_surface_ja.is_none());
            let span = parameter.provenance.span;
            assert_eq!(
                &source[span.start_byte..span.end_byte],
                parameter.provenance.surface
            );
        }
        let ordinary = &result.ast.instructions[1].entity;
        assert_eq!(
            ordinary.thinness.as_ref().unwrap().value,
            inku_ddl::CoreModifierValue::ExtraFine
        );
        assert_eq!(
            ordinary.relative_scale.as_ref().unwrap().value,
            inku_ddl::CoreModifierValue::Large
        );
    }
}

fn document_macro_document(source: &str, definitions: &[MacroDefinition]) -> NormalizedDdlDocument {
    let locks = definitions
        .iter()
        .map(|definition| {
            let identity = definition
                .identity()
                .expect("synthetic definition is valid");
            MacroLock::new(
                identity.qualified_name(),
                identity.version(),
                format!("sha256:{}", identity.full_digest_hex()),
            )
            .expect("synthetic lock is valid")
        })
        .collect();
    NormalizedDdlDocument::new(source, inku_ddl::ResolvedInstructionLanguage::En, locks)
        .expect("synthetic document macro input is valid")
}
