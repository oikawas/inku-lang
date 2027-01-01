//! Document-global semantic ownership over the accepted instruction association.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::{
    AttachmentMarkerKind, ClauseAtom, ClauseStreamError, CoreRoleKind, EnglishDeterminerKind,
    JapaneseAttachmentMarkerKind, MacroParameterBindingResult, MarkerId, NormalizedDdlDocument,
    OwnedSemanticOccurrence, ResolvedInstructionLanguage, SemanticAssociationIssueKind,
    SemanticCoordinationIssue, SemanticCoordinationIssueKind, SemanticHead, SemanticIdentity,
    SemanticInstruction, SemanticInstructionAssociationResult, SemanticInstructionIssueKind,
    SemanticInstructionOccurrence, SemanticInstructionOccurrenceRole,
    SemanticIssueCausalProvenance, SemanticTerm, SemanticUpstreamCausalRelation, SourceOccurrence,
    SourceSpan, associate_semantic_instructions,
    associate_semantic_instructions_with_macro_binding,
    semantic_association::{
        causal_provenance, diagnostic_causes_in_source_range, project_semantic_term,
        semantic_identity_value, semantic_macro_parameters_have_same_meaning,
        sentence_region_index,
    },
    semantic_instruction::{
        semantic_coordinated_head_group_value, semantic_group_predicate_value,
        semantic_instruction_value,
    },
};

/// Stable identity for the semantic document root.
pub const SEMANTIC_DOCUMENT_SCHEMA_ID: &str = "inku.semantic-document.v21";

/// A document background declaration, distinct from a drawable surface or Ground.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticBackground {
    pub color: SemanticTerm,
    pub action: SemanticTerm,
    pub head: SourceOccurrence,
    pub markers: Vec<SourceOccurrence>,
    pub(crate) omitted_fades: Vec<SourceOccurrence>,
}

impl SemanticBackground {
    pub(crate) fn sources(&self) -> impl Iterator<Item = &SourceOccurrence> {
        [
            &self.head,
            &self.color.provenance.source,
            &self.action.provenance.source,
        ]
        .into_iter()
        .chain(&self.markers)
        .chain(&self.omitted_fades)
    }
}

/// Source-independent identity of one continuation target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SemanticContinuationTarget {
    Primitive(SemanticIdentity),
    MacroInvocation {
        qualified_name: String,
        definition_version: String,
        definition_digest: String,
    },
}

/// One source-owned marked-subject continuation into a unique prior instruction.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticContinuationEdge {
    pub target: SemanticContinuationTarget,
    pub target_instruction_index: usize,
    pub reintroduced_head: SemanticHead,
    pub marker: SourceOccurrence,
    pub predicate_span: SourceSpan,
    pub consumed_upstream_spans: Vec<SourceSpan>,
}

/// Document-global semantic AST with accepted drawable instructions and optional support material.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticDocumentAst {
    pub background: Option<SemanticBackground>,
    pub ground: Option<SemanticTerm>,
    /// The declared canvas ratio (DDL 26). It is kept out of the canonical
    /// bytes, so declaring a ratio moves no seed.
    pub canvas_ratio: Option<inku_score::CanvasRatio>,
    /// The chunks the title lines name (DDL 27). Kept out of the canonical
    /// bytes like the ratio, so titling a DDL moves no seed.
    pub chunks: Vec<crate::DdlChunk>,
    pub instructions: Vec<SemanticInstruction>,
    pub coordinated_head_groups: Vec<crate::SemanticCoordinatedHeadGroup>,
    pub group_predicates: Vec<crate::SemanticGroupPredicateEdge>,
    pub continuations: Vec<SemanticContinuationEdge>,
    pub complete: bool,
}

impl SemanticDocumentAst {
    /// Compare document meanings independently of source word offsets.
    /// This uses the same representation as the document stage's canonical bytes.
    #[must_use]
    pub fn same_canonical_meaning(&self, other: &Self) -> bool {
        self.complete == other.complete && canonical_ast_bytes(self) == canonical_ast_bytes(other)
    }
}

/// Stable document-root issue classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SemanticDocumentIssueKind {
    ConflictingGrounds,
    ConflictingBackgrounds,
}

impl SemanticDocumentIssueKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConflictingGrounds => "conflicting_grounds",
            Self::ConflictingBackgrounds => "conflicting_backgrounds",
        }
    }
}

/// One document-root issue owning every conflicting Ground occurrence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticDocumentIssue {
    pub kind: SemanticDocumentIssueKind,
    pub occurrences: Vec<SemanticTerm>,
}

/// Stable fail-closed continuation issue classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SemanticContinuationIssueKind {
    MissingTarget,
    AmbiguousTarget,
    ConflictingPredicate,
    UnsupportedPredicate,
    BlockedBoundary,
}

impl SemanticContinuationIssueKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingTarget => "missing_continuation_target",
            Self::AmbiguousTarget => "ambiguous_continuation_target",
            Self::ConflictingPredicate => "conflicting_continuation_predicate",
            Self::UnsupportedPredicate => "unsupported_continuation_predicate",
            Self::BlockedBoundary => "blocked_continuation_boundary",
        }
    }
}

/// One unresolved marked-subject continuation with all source-owned evidence retained.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticContinuationIssue {
    pub kind: SemanticContinuationIssueKind,
    pub instruction: SemanticInstruction,
    pub marker: SourceOccurrence,
    pub predicate_span: SourceSpan,
    pub candidate_targets: Vec<SemanticContinuationTarget>,
    pub consumed_upstream_spans: Vec<SourceSpan>,
    pub causal_provenance: SemanticIssueCausalProvenance,
}

/// Source-preserving document semantic result over the accepted instruction chain.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticDocumentResult {
    pub schema_id: &'static str,
    pub instruction_association: SemanticInstructionAssociationResult,
    pub ast: SemanticDocumentAst,
    /// All declarations, including conflicting candidates, retain their source ownership.
    pub background_candidates: Vec<SemanticBackground>,
    pub issues: Vec<SemanticDocumentIssue>,
    pub continuation_issues: Vec<SemanticContinuationIssue>,
    pub canonical_bytes: Option<Vec<u8>>,
    pub owned_ground_occurrence_count: usize,
    pub delivered_ground_occurrence_count: usize,
    pub owned_continuation_occurrence_count: usize,
    pub delivered_continuation_occurrence_count: usize,
}

/// Associate document-global Ground and typed marked-subject continuation without reparsing.
pub fn associate_semantic_document(
    document: &NormalizedDdlDocument,
) -> Result<SemanticDocumentResult, ClauseStreamError> {
    let instruction_association = associate_semantic_instructions(document)?;
    Ok(build_semantic_document(document, instruction_association))
}

/// Associate a document from one caller-owned accepted I-581 result without rerunning it.
pub fn associate_semantic_document_with_macro_binding(
    document: &NormalizedDdlDocument,
    macro_parameter_binding: MacroParameterBindingResult,
) -> SemanticDocumentResult {
    let instruction_association =
        associate_semantic_instructions_with_macro_binding(document, macro_parameter_binding);
    build_semantic_document(document, instruction_association)
}

/// [`associate_semantic_document_with_macro_binding`] for a compile, which reads
/// only the document stage's canonical bytes: the entity and instruction
/// stages do not write theirs, which would serialize the whole tree twice more.
pub(crate) fn associate_semantic_document_for_compile(
    document: &NormalizedDdlDocument,
    macro_parameter_binding: MacroParameterBindingResult,
) -> SemanticDocumentResult {
    let instruction_association = crate::semantic_instruction::instructions_with_macro_binding(
        document,
        macro_parameter_binding,
        false,
    );
    build_semantic_document(document, instruction_association)
}

fn build_semantic_document(
    document: &NormalizedDdlDocument,
    mut instruction_association: SemanticInstructionAssociationResult,
) -> SemanticDocumentResult {
    let background_candidates = associate_backgrounds(document, &instruction_association);
    let background_spans = background_candidates
        .iter()
        .flat_map(SemanticBackground::sources)
        .map(|source| source.span)
        .collect::<Vec<_>>();
    let mut grounds = Vec::new();
    let sentence_ends = crate::semantic_association::sentence_end_positions(
        &instruction_association.association.clause_stream,
    );

    for (clause_index, clause) in instruction_association
        .association
        .clause_stream
        .clauses
        .iter()
        .enumerate()
    {
        for (atom_index, atom) in clause.atoms.iter().enumerate() {
            let ClauseAtom::CoreRole(term) = atom else {
                continue;
            };
            if term.role != CoreRoleKind::Ground {
                continue;
            }
            if instruction_association
                .association
                .macro_parameter_owns_span(term.span)
            {
                continue;
            }
            let region_index =
                crate::semantic_association::indexed_sentence_region(&sentence_ends, term.span);
            grounds.push(project_semantic_term(
                document,
                &term.asset_id,
                &term.category_key,
                &term.canonical_surface_ja,
                term.span,
                region_index,
                clause_index,
                atom_index,
            ));
        }
    }

    let owned_ground_occurrence_count = grounds.len();
    let (ground, mut issues) = match grounds.len() {
        0 => (None, Vec::new()),
        1 => (grounds.pop(), Vec::new()),
        _ => (
            None,
            vec![SemanticDocumentIssue {
                kind: SemanticDocumentIssueKind::ConflictingGrounds,
                occurrences: grounds,
            }],
        ),
    };
    let delivered_ground_occurrence_count = usize::from(ground.is_some())
        + issues
            .iter()
            .map(|issue| issue.occurrences.len())
            .sum::<usize>();
    debug_assert_eq!(
        delivered_ground_occurrence_count, owned_ground_occurrence_count,
        "semantic document must deliver every Ground occurrence exactly once"
    );

    let background = match background_candidates.as_slice() {
        [background] => Some(background.clone()),
        [] => None,
        candidates => {
            issues.push(SemanticDocumentIssue {
                kind: SemanticDocumentIssueKind::ConflictingBackgrounds,
                occurrences: candidates
                    .iter()
                    .map(|candidate| candidate.color.clone())
                    .collect(),
            });
            None
        }
    };

    let coordination_continuation_occurrence_count =
        arbitrate_coordination_continuation_claims(document, &mut instruction_association);
    let (
        mut instructions,
        continuations,
        continuation_issues,
        mut owned_continuation_occurrence_count,
        instruction_index_map,
    ) = associate_continuations(document, &instruction_association);
    for issue in &mut instruction_association.relation_issues {
        if let Some(crate::SemanticRelationIssueOwner::Instruction { instruction_index }) =
            issue.current_owner
        {
            issue.current_owner =
                instruction_index_map[instruction_index].map(|instruction_index| {
                    crate::SemanticRelationIssueOwner::Instruction { instruction_index }
                });
        }
    }
    remap_fill_targets(&mut instructions, &instruction_index_map);
    remap_sequence_units(&mut instructions, &instruction_index_map);
    owned_continuation_occurrence_count += coordination_continuation_occurrence_count;
    let coordinated_head_groups = instruction_association
        .ast
        .coordinated_head_groups
        .iter()
        .map(|group| crate::SemanticCoordinatedHeadGroup {
            member_instruction_indices: group
                .member_instruction_indices
                .iter()
                .map(|index| {
                    instruction_index_map[*index]
                        .expect("coordinated member is retained by document ownership")
                })
                .collect(),
            markers: group.markers.clone(),
        })
        .collect();
    let mut delivered_continuation_owners = continuations
        .iter()
        .map(|edge| {
            (
                edge.reintroduced_head.source().span.start_byte,
                edge.reintroduced_head.source().span.end_byte,
                edge.marker.span.start_byte,
                edge.marker.span.end_byte,
            )
        })
        .chain(continuation_issues.iter().map(|issue| {
            (
                issue.instruction.entity.head.source().span.start_byte,
                issue.instruction.entity.head.source().span.end_byte,
                issue.marker.span.start_byte,
                issue.marker.span.end_byte,
            )
        }))
        .collect::<Vec<_>>();
    delivered_continuation_owners.sort_unstable();
    delivered_continuation_owners.dedup();
    let delivered_coordination_continuation_occurrence_count = instruction_association
        .coordination_issues
        .iter()
        .filter(|issue| issue.kind == SemanticCoordinationIssueKind::ContinuationOwnershipConflict)
        .map(|issue| 2 * issue.continuation_markers.len())
        .sum::<usize>();
    let delivered_continuation_occurrence_count = 2 * delivered_continuation_owners.len()
        + delivered_coordination_continuation_occurrence_count;
    debug_assert_eq!(
        delivered_continuation_occurrence_count, owned_continuation_occurrence_count,
        "semantic document must deliver every continuation head and marker exactly once"
    );

    let consumed_upstream_spans = continuations
        .iter()
        .flat_map(|edge| &edge.consumed_upstream_spans)
        .chain(
            continuation_issues
                .iter()
                .flat_map(|issue| &issue.consumed_upstream_spans),
        )
        .copied()
        .collect::<Vec<_>>();
    let upstream_complete = instruction_association
        .association
        .issues
        .iter()
        .all(|issue| {
            (issue.kind == SemanticAssociationIssueKind::AmbiguousEntityOwnership
                && issue.upstream_diagnostic.is_none()
                && !issue.occurrences.is_empty()
                && issue
                    .occurrences
                    .iter()
                    .all(|occurrence| consumed_upstream_spans.contains(&occurrence.source().span)))
                || (issue.kind == SemanticAssociationIssueKind::MissingEntityHead
                    && issue.upstream_diagnostic.is_none()
                    && !issue.occurrences.is_empty()
                    && issue
                        .occurrences
                        .iter()
                        .all(|occurrence| background_spans.contains(&occurrence.source().span)))
        })
        && instruction_association.issues.iter().all(|issue| {
            (issue.kind == SemanticInstructionIssueKind::AmbiguousActionOwnership
                && !issue.occurrences.is_empty()
                && issue.occurrences.iter().all(|occurrence| {
                    consumed_upstream_spans.contains(&occurrence.term.provenance.source.span)
                }))
                || (issue.kind == SemanticInstructionIssueKind::MissingActionEntity
                    && !issue.occurrences.is_empty()
                    && issue.occurrences.iter().all(|occurrence| {
                        background_spans.contains(&occurrence.term.provenance.source.span)
                    }))
        })
        && instruction_association.coordination_issues.is_empty()
        && instruction_association.relation_issues.is_empty();
    let mut group_predicates = instruction_association.ast.group_predicates.clone();
    for edge in &mut group_predicates {
        remap_fill_target(&mut edge.fill_target, &instruction_index_map);
    }
    let canvas_ratio = instruction_association
        .association
        .clause_stream
        .canvas_ratio_declaration
        .map(|declaration| declaration.ratio);
    let chunks = crate::chunk_title::instruction_chunks(
        &instruction_association
            .association
            .clause_stream
            .title_lines,
        &instructions,
    );
    let ast = SemanticDocumentAst {
        background,
        ground,
        canvas_ratio,
        chunks,
        instructions,
        coordinated_head_groups,
        group_predicates,
        continuations,
        complete: (instruction_association.ast.complete || upstream_complete)
            && issues.is_empty()
            && continuation_issues.is_empty(),
    };
    let canonical_bytes = ast.complete.then(|| canonical_ast_bytes(&ast));

    SemanticDocumentResult {
        schema_id: SEMANTIC_DOCUMENT_SCHEMA_ID,
        instruction_association,
        ast,
        background_candidates,
        issues,
        continuation_issues,
        canonical_bytes,
        owned_ground_occurrence_count,
        delivered_ground_occurrence_count,
        owned_continuation_occurrence_count,
        delivered_continuation_occurrence_count,
    }
}

pub(crate) fn remap_fill_targets(
    instructions: &mut [SemanticInstruction],
    index_map: &[Option<usize>],
) {
    for instruction in instructions {
        remap_fill_target(&mut instruction.fill_target, index_map);
    }
}

/// Source-unit sequence members name instructions by their index before the
/// renumbering, like fill targets. A unit naming an instruction that is not
/// retained loses its sequence.
pub(crate) fn remap_sequence_units(
    instructions: &mut [SemanticInstruction],
    index_map: &[Option<usize>],
) {
    for instruction in instructions {
        let Some(sequence) = &mut instruction.sequence else {
            continue;
        };
        if !matches!(sequence.kind, crate::SemanticSequenceKind::Units) {
            continue;
        }
        let remapped = sequence
            .units
            .iter()
            .map(|unit| {
                unit.member_entity_indices
                    .iter()
                    .map(|index| index_map[*index])
                    .collect::<Option<Vec<_>>>()
                    .map(|member_entity_indices| crate::SemanticSequenceUnit {
                        member_entity_indices,
                        source_span: unit.source_span,
                    })
            })
            .collect::<Option<Vec<_>>>();
        if let Some(units) = remapped {
            sequence.units = units;
        } else {
            instruction.sequence = None;
        }
    }
}

pub(crate) fn remap_fill_target(
    target: &mut Option<crate::SemanticFillTarget>,
    index_map: &[Option<usize>],
) {
    if let Some(crate::SemanticFillTarget::InlineShape {
        target_instruction_index,
        ..
    }) = target
    {
        *target_instruction_index = index_map[*target_instruction_index]
            .expect("a retained fill keeps its original target operand");
    }
}

fn associate_backgrounds(
    document: &NormalizedDdlDocument,
    association: &SemanticInstructionAssociationResult,
) -> Vec<SemanticBackground> {
    #[derive(Clone, Copy, Eq, PartialEq)]
    enum BackgroundGrammarPart {
        Head,
        Color,
        Fill,
        Marker(MarkerId),
    }

    let stream = &association.association.clause_stream;
    let sentence_ends = crate::semantic_association::sentence_end_positions(stream);
    stream
        .clauses
        .iter()
        .enumerate()
        .filter_map(|(clause_index, clause)| {
            // This finite grammar consumes typed atoms, never rewrites the source or
            // treats a Ground, drawable head, or surface texture as a background.
            let mut tokens = Vec::new();
            let mut color = None;
            let mut action = None;
            let mut head = None;
            let mut markers = Vec::new();
            let mut omitted_fades = Vec::new();
            for (atom_index, atom) in clause.atoms.iter().enumerate() {
                if association
                    .association
                    .macro_parameter_owns_span(atom.span())
                {
                    return None;
                }
                let region_index = crate::semantic_association::indexed_sentence_region(
                    &sentence_ends,
                    atom.span(),
                );
                let source = || SourceOccurrence {
                    span: atom.span(),
                    surface: document.source()[atom.span().start_byte..atom.span().end_byte]
                        .to_owned(),
                    language: document.language(),
                    region_index,
                    clause_index,
                    atom_index,
                };
                match atom {
                    ClauseAtom::FunctionWord {
                        geometry_keyword: Some(crate::GeometryKeyword::Fade),
                        ..
                    } => omitted_fades.push(source()),
                    ClauseAtom::CoreRole(term)
                        if term.role == CoreRoleKind::Color && color.is_none() =>
                    {
                        color = Some(project_semantic_term(
                            document,
                            &term.asset_id,
                            &term.category_key,
                            &term.canonical_surface_ja,
                            term.span,
                            region_index,
                            clause_index,
                            atom_index,
                        ));
                        tokens.push(BackgroundGrammarPart::Color);
                    }
                    ClauseAtom::RemainingRole(term)
                        if term.role == crate::RemainingRoleKind::Motion && action.is_none() =>
                    {
                        let term = project_semantic_term(
                            document,
                            &term.asset_id,
                            &term.category_key,
                            &term.canonical_surface_ja,
                            term.span,
                            region_index,
                            clause_index,
                            atom_index,
                        );
                        if term.identity.category != "movement" || term.identity.id != "fill" {
                            return None;
                        }
                        action = Some(term);
                        tokens.push(BackgroundGrammarPart::Fill);
                    }
                    ClauseAtom::GrammarMarker { marker_id, .. } => {
                        if matches!(marker_id, MarkerId::JaBackground | MarkerId::EnBackground)
                            && head.is_none()
                        {
                            head = Some(source());
                            tokens.push(BackgroundGrammarPart::Head);
                        } else {
                            markers.push(source());
                            tokens.push(BackgroundGrammarPart::Marker(*marker_id));
                        }
                    }
                    _ => return None,
                }
            }
            let accepted = match document.language() {
                ResolvedInstructionLanguage::Ja => {
                    tokens
                        == [
                            BackgroundGrammarPart::Head,
                            BackgroundGrammarPart::Marker(MarkerId::JaWo),
                            BackgroundGrammarPart::Color,
                            BackgroundGrammarPart::Marker(MarkerId::JaDe),
                            BackgroundGrammarPart::Fill,
                        ]
                }
                ResolvedInstructionLanguage::En => {
                    tokens
                        == [
                            BackgroundGrammarPart::Fill,
                            BackgroundGrammarPart::Marker(MarkerId::EnThe),
                            BackgroundGrammarPart::Head,
                            BackgroundGrammarPart::Marker(MarkerId::EnWith),
                            BackgroundGrammarPart::Color,
                        ]
                        || tokens
                            == [
                                BackgroundGrammarPart::Fill,
                                BackgroundGrammarPart::Head,
                                BackgroundGrammarPart::Marker(MarkerId::EnWith),
                                BackgroundGrammarPart::Color,
                            ]
                }
            };
            accepted.then(|| SemanticBackground {
                color: color.unwrap(),
                action: action.unwrap(),
                head: head.unwrap(),
                markers,
                omitted_fades,
            })
        })
        .collect()
}

fn arbitrate_coordination_continuation_claims(
    document: &NormalizedDdlDocument,
    association: &mut SemanticInstructionAssociationResult,
) -> usize {
    let mut conflicts = Vec::new();
    let mut owned_continuation_occurrences = 0;
    // Arbitration only clears the action or position of a non-fill edge (a fill
    // group's members always own their head), so the fill heads read by the
    // lookup are the same at every point of this loop.
    let lookup = ContinuationLookup::new(association);

    for (group_index, group) in association.ast.coordinated_head_groups.iter().enumerate() {
        let Some(edge_index) = association
            .ast
            .group_predicates
            .iter()
            .position(|edge| edge.group_index == group_index)
        else {
            continue;
        };
        let edge = association.ast.group_predicates[edge_index].clone();
        if edge.action.is_none() && edge.position.is_none() {
            continue;
        }

        let group_members = group
            .member_instruction_indices
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        let mut continuation_markers = Vec::new();
        let mut candidate_instruction_indices = Vec::new();
        for &member_index in &group.member_instruction_indices {
            let mut claimant = association.ast.instructions[member_index].clone();
            claimant.action = edge.action.clone();
            claimant.position = edge.position.clone();
            let Some(admission) =
                continuation_marker(document, association, &claimant, true, Some(&lookup))
            else {
                continue;
            };
            if !has_continuation_predicate(&claimant) {
                continue;
            }
            let member_candidates = association
                .ast
                .instructions
                .iter()
                .enumerate()
                .take(member_index)
                .filter(|(candidate_index, candidate)| {
                    !group_members.contains(candidate_index)
                        && same_head_identity(&candidate.entity.head, &claimant.entity.head)
                })
                .map(|(candidate_index, _)| candidate_index)
                .collect::<Vec<_>>();
            if admission.role != ContinuationPhraseRole::UnsupportedDefiniteObject
                && member_candidates.is_empty()
            {
                continue;
            }
            continuation_markers.push(admission.marker);
            candidate_instruction_indices.extend(member_candidates);
        }
        if continuation_markers.is_empty() {
            continue;
        }
        candidate_instruction_indices.sort_unstable();
        candidate_instruction_indices.dedup();

        let mut predicates = Vec::new();
        if let Some(action) = edge.action {
            predicates.push(SemanticInstructionOccurrence {
                role: SemanticInstructionOccurrenceRole::Action,
                term: action,
            });
            association.ast.group_predicates[edge_index].action = None;
        }
        if let Some(position) = edge.position {
            predicates.push(SemanticInstructionOccurrence {
                role: SemanticInstructionOccurrenceRole::Position,
                term: position,
            });
            association.ast.group_predicates[edge_index].position = None;
        }
        let mut claim_spans = group
            .markers
            .iter()
            .map(|marker| marker.span)
            .chain(continuation_markers.iter().map(|marker| marker.span))
            .chain(
                predicates
                    .iter()
                    .map(|predicate| predicate.term.provenance.source.span),
            )
            .collect::<Vec<_>>();
        claim_spans.sort_by_key(|span| (span.start_byte, span.end_byte));
        claim_spans.dedup();
        owned_continuation_occurrences += 2 * continuation_markers.len();
        conflicts.push(SemanticCoordinationIssue {
            kind: SemanticCoordinationIssueKind::ContinuationOwnershipConflict,
            member_instruction_indices: group.member_instruction_indices.clone(),
            candidate_instruction_indices,
            markers: Vec::new(),
            continuation_markers,
            predicates,
            claim_spans,
            causal_provenance: SemanticIssueCausalProvenance::Unattributed,
        });
    }

    association
        .ast
        .group_predicates
        .retain(|edge| edge.action.is_some() || edge.position.is_some() || edge.relation.is_some());
    if !conflicts.is_empty() {
        association.ast.complete = false;
        association.canonical_bytes = None;
        association.coordination_issues.extend(conflicts);
    }
    owned_continuation_occurrences
}

struct PendingContinuation {
    instruction: SemanticInstruction,
    marker: SourceOccurrence,
    predicate_span: SourceSpan,
    target_instruction_index: usize,
    target: SemanticContinuationTarget,
    consumed_upstream_spans: Vec<SourceSpan>,
    claims: Vec<SourceSpan>,
}

/// Instructions, continuations, continuation issues, the owned continuation
/// occurrence count and the instruction index map, in that order.
type ContinuationAssociation = (
    Vec<SemanticInstruction>,
    Vec<SemanticContinuationEdge>,
    Vec<SemanticContinuationIssue>,
    usize,
    Vec<Option<usize>>,
);

fn associate_continuations(
    document: &NormalizedDdlDocument,
    association: &SemanticInstructionAssociationResult,
) -> ContinuationAssociation {
    let mut instructions = Vec::new();
    let mut continuations = Vec::new();
    let mut issues = Vec::new();
    let mut pending = Vec::new();
    let mut owned = 0;
    let mut instruction_index_map = vec![None; association.ast.instructions.len()];
    let lookup = ContinuationLookup::new(association);
    let coordinated_members = association
        .ast
        .coordinated_head_groups
        .iter()
        .flat_map(|group| group.member_instruction_indices.iter().copied())
        .collect::<BTreeSet<_>>();

    for (original_index, original_instruction) in association.ast.instructions.iter().enumerate() {
        if coordinated_members.contains(&original_index) {
            instruction_index_map[original_index] = Some(instructions.len());
            instructions.push(original_instruction.clone());
            continue;
        }
        let Some(mut admission) = continuation_marker(
            document,
            association,
            original_instruction,
            false,
            Some(&lookup),
        ) else {
            instruction_index_map[original_index] = Some(instructions.len());
            instructions.push(original_instruction.clone());
            continue;
        };
        let (instruction, consumed_upstream_spans) =
            continuation_predicate(association, original_instruction);
        if document.language() == ResolvedInstructionLanguage::En {
            admission.role = if instruction.action.as_ref().is_some_and(|action| {
                action.provenance.source.span.end_byte <= admission.marker.span.start_byte
            }) {
                ContinuationPhraseRole::UnsupportedDefiniteObject
            } else {
                ContinuationPhraseRole::SupportedMarkedSubject
            };
        }
        if !has_continuation_predicate(&instruction) {
            instruction_index_map[original_index] = Some(instructions.len());
            instructions.push(original_instruction.clone());
            continue;
        }
        let ContinuationAdmission { marker, role } = admission;

        owned += 2;
        let clause = &association.association.clause_stream.clauses[marker.clause_index];
        let predicate_span = SourceSpan {
            start_byte: marker.span.end_byte,
            end_byte: clause.span.end_byte,
        };
        let targets = instructions
            .iter()
            .enumerate()
            .filter(|(_, candidate)| {
                same_head_identity(&candidate.entity.head, &instruction.entity.head)
            })
            .map(|(index, candidate)| (index, continuation_target(&candidate.entity.head)))
            .collect::<Vec<_>>();

        let issue_kind = if role == ContinuationPhraseRole::UnsupportedDefiniteObject
            || instruction.entity.quantity.is_some()
            || instruction.position.is_some()
            || instruction.relation.is_some()
        {
            Some(SemanticContinuationIssueKind::UnsupportedPredicate)
        } else if targets.is_empty() {
            Some(SemanticContinuationIssueKind::MissingTarget)
        } else if targets.len() != 1 {
            Some(SemanticContinuationIssueKind::AmbiguousTarget)
        } else if continuation_boundary_is_blocked(
            association,
            instructions[targets[0].0]
                .entity
                .head
                .source()
                .span
                .end_byte,
            marker.span.start_byte,
            &consumed_upstream_spans,
        ) {
            Some(SemanticContinuationIssueKind::BlockedBoundary)
        } else {
            None
        };

        if let Some(kind) = issue_kind {
            let causal_provenance = if kind == SemanticContinuationIssueKind::BlockedBoundary {
                let target_index = targets[0].0;
                causal_provenance(diagnostic_causes_in_source_range(
                    &association.association.clause_stream,
                    instructions[target_index]
                        .entity
                        .head
                        .source()
                        .span
                        .end_byte,
                    marker.span.start_byte,
                    &consumed_upstream_spans,
                    SemanticUpstreamCausalRelation::ContinuationBoundary,
                ))
            } else {
                SemanticIssueCausalProvenance::Unattributed
            };
            issues.push(SemanticContinuationIssue {
                kind,
                instruction,
                marker,
                predicate_span,
                candidate_targets: targets.into_iter().map(|(_, target)| target).collect(),
                consumed_upstream_spans,
                causal_provenance,
            });
            continue;
        }

        let (target_index, target) = targets.into_iter().next().expect("exact one target");
        let claims = consumed_upstream_spans.clone();
        pending.push(PendingContinuation {
            instruction,
            marker,
            predicate_span,
            target_instruction_index: target_index,
            target,
            consumed_upstream_spans,
            claims,
        });
    }

    let mut claimants = BTreeMap::<(usize, usize), Vec<usize>>::new();
    for (pending_index, candidate) in pending.iter().enumerate() {
        for claim in &candidate.claims {
            let claimants = claimants
                .entry((claim.start_byte, claim.end_byte))
                .or_default();
            if !claimants.contains(&pending_index) {
                claimants.push(pending_index);
            }
        }
    }
    let pending_targets = pending
        .iter()
        .map(|candidate| candidate.target.clone())
        .collect::<Vec<_>>();

    for candidate in pending {
        let duplicate_claims = candidate
            .claims
            .iter()
            .filter(|claim| claimants[&(claim.start_byte, claim.end_byte)].len() > 1)
            .copied()
            .collect::<Vec<_>>();
        if !duplicate_claims.is_empty() {
            let mut candidate_targets = Vec::new();
            for claim in &duplicate_claims {
                for pending_index in &claimants[&(claim.start_byte, claim.end_byte)] {
                    let target = pending_targets[*pending_index].clone();
                    if !candidate_targets.contains(&target) {
                        candidate_targets.push(target);
                    }
                }
            }
            issues.push(SemanticContinuationIssue {
                kind: SemanticContinuationIssueKind::AmbiguousTarget,
                instruction: candidate.instruction,
                marker: candidate.marker,
                predicate_span: duplicate_claims[0],
                candidate_targets,
                consumed_upstream_spans: duplicate_claims,
                causal_provenance: SemanticIssueCausalProvenance::Unattributed,
            });
            continue;
        }

        if !heads_have_same_parameter_meaning(
            &instructions[candidate.target_instruction_index].entity.head,
            &candidate.instruction.entity.head,
        ) || !predicate_is_compatible(
            &instructions[candidate.target_instruction_index],
            &candidate.instruction,
        ) {
            issues.push(SemanticContinuationIssue {
                kind: SemanticContinuationIssueKind::ConflictingPredicate,
                instruction: candidate.instruction,
                marker: candidate.marker,
                predicate_span: candidate.predicate_span,
                candidate_targets: vec![candidate.target],
                consumed_upstream_spans: candidate.consumed_upstream_spans,
                causal_provenance: SemanticIssueCausalProvenance::Unattributed,
            });
            continue;
        }

        merge_predicate(
            &mut instructions[candidate.target_instruction_index],
            &candidate.instruction,
        );
        continuations.push(SemanticContinuationEdge {
            target: candidate.target,
            target_instruction_index: candidate.target_instruction_index,
            reintroduced_head: candidate.instruction.entity.head,
            marker: candidate.marker,
            predicate_span: candidate.predicate_span,
            consumed_upstream_spans: candidate.consumed_upstream_spans,
        });
    }

    (
        instructions,
        continuations,
        issues,
        owned,
        instruction_index_map,
    )
}

fn continuation_boundary_is_blocked(
    result: &SemanticInstructionAssociationResult,
    start_byte: usize,
    end_byte: usize,
    consumed: &[SourceSpan],
) -> bool {
    let in_path = |span: SourceSpan| {
        start_byte <= span.start_byte && span.end_byte <= end_byte && !consumed.contains(&span)
    };
    result
        .association
        .clause_stream
        .clauses
        .iter()
        .flat_map(|clause| &clause.atoms)
        .any(|atom| matches!(atom, ClauseAtom::UnresolvedDiagnostic(_)) && in_path(atom.span()))
        || result.association.issues.iter().any(|issue| {
            issue
                .upstream_diagnostic
                .as_ref()
                .is_some_and(|diagnostic| in_path(diagnostic.span))
                || issue
                    .occurrences
                    .iter()
                    .any(|occurrence| in_path(occurrence.source().span))
        })
        || result.issues.iter().any(|issue| {
            issue
                .occurrences
                .iter()
                .any(|occurrence| in_path(occurrence.term.provenance.source.span))
        })
        || result.relation_issues.iter().any(|issue| {
            issue
                .occurrences
                .iter()
                .any(|occurrence| in_path(occurrence.provenance.span))
        })
}

fn continuation_predicate(
    result: &SemanticInstructionAssociationResult,
    instruction: &SemanticInstruction,
) -> (SemanticInstruction, Vec<SourceSpan>) {
    let mut enriched = instruction.clone();
    let region_index = instruction.entity.head.source().region_index;
    let mut consumed = Vec::new();
    for issue in result.association.issues.iter().filter(|issue| {
        issue.kind == SemanticAssociationIssueKind::AmbiguousEntityOwnership
            && issue.region_index == region_index
            && issue.upstream_diagnostic.is_none()
    }) {
        for occurrence in &issue.occurrences {
            if apply_continuation_occurrence(&mut enriched, occurrence) {
                consumed.push(occurrence.source().span);
            }
        }
    }
    for issue in result.issues.iter().filter(|issue| {
        issue.kind == SemanticInstructionIssueKind::AmbiguousActionOwnership
            && issue.region_index == region_index
            && issue.occurrences.len() == 1
    }) {
        let action = &issue.occurrences[0].term;
        if set_if_empty(&mut enriched.action, action) {
            consumed.push(action.provenance.source.span);
        }
    }
    consumed.sort_by_key(|span| (span.start_byte, span.end_byte));
    consumed.dedup();
    (enriched, consumed)
}

fn apply_continuation_occurrence(
    instruction: &mut SemanticInstruction,
    occurrence: &OwnedSemanticOccurrence,
) -> bool {
    match occurrence {
        OwnedSemanticOccurrence::ShapeConstraint(value) => {
            if let Some(existing) = &mut instruction.entity.shape_constraint {
                if existing.value.sides.is_some()
                    && value.value.sides.is_some()
                    && existing.value.sides != value.value.sides
                {
                    return false;
                }
                existing.value.regular |= value.value.regular;
                existing.value.sides = existing.value.sides.or(value.value.sides);
                existing
                    .additional_provenance
                    .push(value.provenance.clone());
                existing
                    .additional_provenance
                    .extend(value.additional_provenance.clone());
                true
            } else {
                set_if_empty(&mut instruction.entity.shape_constraint, value)
            }
        }
        OwnedSemanticOccurrence::Color(term) => set_if_empty(&mut instruction.entity.color, term),
        OwnedSemanticOccurrence::Thinness(value) => {
            set_if_empty(&mut instruction.entity.thinness, value)
        }
        OwnedSemanticOccurrence::RelativeScale(value) => append_size_candidate(
            &mut instruction.entity.relative_scale,
            &mut instruction.entity.additional_relative_scales,
            value,
        ),
        OwnedSemanticOccurrence::ExplicitGeometry(value) => append_size_candidate(
            &mut instruction.entity.explicit_geometry,
            &mut instruction.entity.additional_explicit_geometries,
            value,
        ),
        OwnedSemanticOccurrence::NumericPosition(value) => {
            set_if_empty(&mut instruction.entity.numeric_position, value)
        }
        OwnedSemanticOccurrence::NumericRange(value) => {
            set_if_empty(&mut instruction.entity.numeric_range, value)
        }
        OwnedSemanticOccurrence::NumericSegment(value) => {
            set_if_empty(&mut instruction.entity.numeric_segment, value)
        }
        OwnedSemanticOccurrence::Touch(term) => set_if_empty(&mut instruction.entity.touch, term),
        OwnedSemanticOccurrence::Continuity(term) => {
            set_if_empty(&mut instruction.entity.continuity, term)
        }
        // An angle word and a numeric angle each turn the marks; one never joins the other.
        OwnedSemanticOccurrence::Angle(term) => {
            instruction.entity.numeric_angle.is_none()
                && set_if_empty(&mut instruction.entity.angle, term)
        }
        OwnedSemanticOccurrence::NumericAngle(value) => {
            instruction.entity.angle.is_none()
                && set_if_empty(&mut instruction.entity.numeric_angle, value)
        }
        OwnedSemanticOccurrence::Fade(value) => set_if_empty(&mut instruction.entity.fade, value),
        OwnedSemanticOccurrence::Surface(term) => {
            match (term.identity.category.as_str(), term.identity.id.as_str()) {
                (
                    "surface",
                    "none" | "solid" | "sweep" | "brushmarks" | "grain" | "stipple" | "hatch"
                    | "crosshatch" | "bleed" | "aquatint",
                ) => set_if_empty(&mut instruction.entity.surface.quality, term),
                ("handling", "dense" | "temperate" | "faint") => {
                    set_if_empty(&mut instruction.entity.surface.intensity, term)
                }
                ("fineness", "fine_grained" | "coarse_grained") => {
                    set_if_empty(&mut instruction.entity.surface.fineness, term)
                }
                ("fineness", "packed" | "sparse") => {
                    set_if_empty(&mut instruction.entity.surface.density, term)
                }
                ("underlayer", "underpainted") => {
                    set_if_empty(&mut instruction.entity.surface.underlayer, term)
                }
                ("process", "scraped" | "reserved" | "restated") => {
                    set_if_empty(&mut instruction.entity.surface.process, term)
                }
                _ => false,
            }
        }
        OwnedSemanticOccurrence::Fluctuation(term) => match term.identity.id.as_str() {
            "narrowly" | "broadly" => {
                set_if_empty(&mut instruction.entity.fluctuation.amplitude, term)
            }
            "loosely" | "tightly" => {
                set_if_empty(&mut instruction.entity.fluctuation.frequency, term)
            }
            "bleeding" => set_if_empty(&mut instruction.entity.fluctuation.spread, term),
            "swaying" | "undulating" => {
                set_if_empty(&mut instruction.entity.fluctuation.quality, term)
            }
            _ => false,
        },
        OwnedSemanticOccurrence::Proportion(term) => match term.identity.id.as_str() {
            "tall" | "wide" => set_if_empty(&mut instruction.entity.proportion.aspect, term),
            "full_width" | "half_width" => append_size_candidate(
                &mut instruction.entity.proportion.width_extent,
                &mut instruction.entity.additional_width_extents,
                term,
            ),
            "semicircle" | "waxing" | "waning" | "crescent" => {
                set_if_empty(&mut instruction.entity.proportion.arc_form, term)
            }
            _ => false,
        },
        OwnedSemanticOccurrence::Head(_)
        | OwnedSemanticOccurrence::MacroDiagnostic(_)
        | OwnedSemanticOccurrence::Quantity(_) => false,
    }
}

fn append_size_candidate<T: Clone>(
    target: &mut Option<T>,
    additional: &mut Vec<T>,
    value: &T,
) -> bool {
    if target.is_some() {
        additional.push(value.clone());
    } else {
        *target = Some(value.clone());
    }
    true
}

fn set_if_empty<T: Clone>(target: &mut Option<T>, value: &T) -> bool {
    if target.is_some() {
        return false;
    }
    *target = Some(value.clone());
    true
}

pub(crate) fn exclusive_continuation_issue_claim_spans(
    issue: &SemanticContinuationIssue,
) -> Option<&[SourceSpan]> {
    if issue.kind != SemanticContinuationIssueKind::AmbiguousTarget
        || issue.consumed_upstream_spans.first() != Some(&issue.predicate_span)
    {
        return None;
    }
    Some(&issue.consumed_upstream_spans)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ContinuationPhraseRole {
    SupportedMarkedSubject,
    UnsupportedDefiniteObject,
}

struct ContinuationAdmission {
    marker: SourceOccurrence,
    role: ContinuationPhraseRole,
}

struct ContinuationLookup {
    fill_heads: BTreeSet<(usize, usize)>,
    japanese_markers: BTreeMap<(usize, usize, usize), SourceSpan>,
    sentence_ends: Vec<usize>,
}

impl ContinuationLookup {
    fn new(result: &SemanticInstructionAssociationResult) -> Self {
        let mut fill_heads = BTreeSet::new();
        let mut add_head = |index: usize| {
            let span = result.ast.instructions[index].entity.head.source().span;
            fill_heads.insert((span.start_byte, span.end_byte));
        };
        for edge in &result.ast.group_predicates {
            if edge
                .action
                .as_ref()
                .is_some_and(|action| action.identity.id == "fill")
            {
                for &index in
                    &result.ast.coordinated_head_groups[edge.group_index].member_instruction_indices
                {
                    add_head(index);
                }
            }
            if let Some(crate::SemanticFillTarget::InlineShape {
                target_instruction_index,
                ..
            }) = &edge.fill_target
            {
                add_head(*target_instruction_index);
            }
        }
        for candidate in &result.ast.instructions {
            if let Some(crate::SemanticFillTarget::InlineShape {
                target_instruction_index,
                ..
            }) = &candidate.fill_target
            {
                add_head(*target_instruction_index);
            }
        }
        let mut japanese_markers = BTreeMap::new();
        for marker in &result.association.clause_topology.attachment_markers {
            if matches!(
                marker.marker,
                AttachmentMarkerKind::Japanese(
                    JapaneseAttachmentMarkerKind::Wa | JapaneseAttachmentMarkerKind::Ga
                )
            ) && let Some(head) = marker.left_atom_spans.last()
            {
                japanese_markers
                    .entry((marker.clause_index, head.start_byte, head.end_byte))
                    .or_insert(marker.span);
            }
        }
        Self {
            fill_heads,
            japanese_markers,
            sentence_ends: crate::semantic_association::sentence_end_positions(
                &result.association.clause_stream,
            ),
        }
    }
}

fn continuation_marker(
    document: &NormalizedDdlDocument,
    result: &SemanticInstructionAssociationResult,
    instruction: &SemanticInstruction,
    allow_shared_determiner_candidate: bool,
    lookup: Option<&ContinuationLookup>,
) -> Option<ContinuationAdmission> {
    let head = instruction.entity.head.source();
    // Explicit imperative fill grammar owns both its motif and inline operand.
    // Its article must not be reused as a marked-subject continuation claim.
    let fill_owns_head = lookup.map_or_else(|| result.ast.group_predicates.iter().any(|edge| {
        (edge.action.as_ref().is_some_and(|action| action.identity.id == "fill")
            && result.ast.coordinated_head_groups[edge.group_index].member_instruction_indices.iter()
                .any(|index| result.ast.instructions[*index].entity.head.source().span == head.span))
        || matches!(&edge.fill_target, Some(crate::SemanticFillTarget::InlineShape {target_instruction_index, ..})
            if result.ast.instructions[*target_instruction_index].entity.head.source().span == head.span)
    }) || result.ast.instructions.iter().any(|candidate| {
        matches!(&candidate.fill_target, Some(crate::SemanticFillTarget::InlineShape { target_instruction_index, .. })
            if result.ast.instructions[*target_instruction_index].entity.head.source().span == head.span)
    }), |lookup| lookup.fill_heads.contains(&(head.span.start_byte, head.span.end_byte)));
    if instruction.fill_target.is_some() || fill_owns_head {
        return None;
    }
    let clause = result
        .association
        .clause_stream
        .clauses
        .get(head.clause_index)?;
    let (marker_span, role) = match document.language() {
        ResolvedInstructionLanguage::Ja => (
            if let Some(lookup) = lookup {
                *lookup.japanese_markers.get(&(
                    head.clause_index,
                    head.span.start_byte,
                    head.span.end_byte,
                ))?
            } else {
                result
                    .association
                    .clause_topology
                    .attachment_markers
                    .iter()
                    .filter(|marker| {
                        marker.clause_index == head.clause_index
                            && matches!(
                                marker.marker,
                                AttachmentMarkerKind::Japanese(
                                    JapaneseAttachmentMarkerKind::Wa
                                        | JapaneseAttachmentMarkerKind::Ga
                                )
                            )
                            && marker.left_atom_spans.last() == Some(&head.span)
                    })
                    .map(|marker| marker.span)
                    .next()?
            },
            ContinuationPhraseRole::SupportedMarkedSubject,
        ),
        ResolvedInstructionLanguage::En => {
            let phrase = result
                .association
                .clause_topology
                .english_determiner_phrases
                .iter()
                .find(|phrase| {
                    phrase.kind == EnglishDeterminerKind::The
                        && phrase.clause_index == head.clause_index
                        && (phrase.head_candidate_span == Some(head.span)
                            || (allow_shared_determiner_candidate
                                && phrase.canonical_candidate_spans.contains(&head.span))
                            || (matches!(
                                instruction.entity.head,
                                SemanticHead::MacroInvocation(_)
                            ) && phrase.determiner_span.end_byte <= head.span.start_byte
                                && head.span.end_byte <= phrase.candidate_region_span.end_byte))
                })?;
            let role = if instruction.action.as_ref().is_some_and(|action| {
                action.provenance.source.span.end_byte <= phrase.determiner_span.start_byte
            }) {
                ContinuationPhraseRole::UnsupportedDefiniteObject
            } else {
                ContinuationPhraseRole::SupportedMarkedSubject
            };
            (phrase.determiner_span, role)
        }
    };
    let atom_index = clause
        .atoms
        .iter()
        .position(|atom| atom.span() == marker_span)?;
    Some(ContinuationAdmission {
        marker: SourceOccurrence {
            span: marker_span,
            surface: document.source()[marker_span.start_byte..marker_span.end_byte].to_owned(),
            language: document.language(),
            region_index: lookup.map_or_else(
                || sentence_region_index(&result.association.clause_stream, marker_span),
                |lookup| {
                    crate::semantic_association::indexed_sentence_region(
                        &lookup.sentence_ends,
                        marker_span,
                    )
                },
            ),
            clause_index: head.clause_index,
            atom_index,
        },
        role,
    })
}

fn has_continuation_predicate(instruction: &SemanticInstruction) -> bool {
    let entity = &instruction.entity;
    entity.color.is_some()
        || entity.shape_constraint.is_some()
        || entity.thinness.is_some()
        || entity.relative_scale.is_some()
        || entity.touch.is_some()
        || entity.continuity.is_some()
        || entity.angle.is_some()
        || entity.surface.quality.is_some()
        || entity.surface.intensity.is_some()
        || entity.surface.fineness.is_some()
        || entity.surface.density.is_some()
        || entity.surface.underlayer.is_some()
        || entity.surface.process.is_some()
        || entity.fluctuation.amplitude.is_some()
        || entity.fluctuation.frequency.is_some()
        || entity.fluctuation.quality.is_some()
        || entity.explicit_geometry.is_some()
        || entity.numeric_position.is_some()
        || entity.numeric_range.is_some()
        || entity.numeric_segment.is_some()
        || entity.numeric_angle.is_some()
        || entity.fade.is_some()
        || entity.proportion.aspect.is_some()
        || entity.proportion.width_extent.is_some()
        || entity.proportion.arc_form.is_some()
        || instruction.action.is_some()
        || instruction.layout_direction.is_some()
        || instruction.position.is_some()
        || instruction.relation.is_some()
}

fn same_head_identity(left: &SemanticHead, right: &SemanticHead) -> bool {
    continuation_target(left) == continuation_target(right)
}

fn heads_have_same_parameter_meaning(left: &SemanticHead, right: &SemanticHead) -> bool {
    match (left, right) {
        (SemanticHead::Primitive(_), SemanticHead::Primitive(_)) => true,
        (SemanticHead::MacroInvocation(left), SemanticHead::MacroInvocation(right)) => {
            semantic_macro_parameters_have_same_meaning(&left.parameters, &right.parameters)
        }
        _ => false,
    }
}

fn continuation_target(head: &SemanticHead) -> SemanticContinuationTarget {
    match head {
        SemanticHead::Primitive(term) => {
            SemanticContinuationTarget::Primitive(term.identity.clone())
        }
        SemanticHead::MacroInvocation(head) => SemanticContinuationTarget::MacroInvocation {
            qualified_name: head.qualified_name.clone(),
            definition_version: head.definition_version.clone(),
            definition_digest: head.definition_digest.clone(),
        },
    }
}

fn predicate_is_compatible(
    target: &SemanticInstruction,
    continuation: &SemanticInstruction,
) -> bool {
    let left = &target.entity;
    let right = &continuation.entity;
    option_is_mergeable(&left.color, &right.color)
        && match (&left.shape_constraint, &right.shape_constraint) {
            (Some(left), Some(right)) => left.compatible(right),
            _ => true,
        }
        && option_is_mergeable(&left.thinness, &right.thinness)
        && option_is_mergeable(&left.numeric_position, &right.numeric_position)
        && option_is_mergeable(&left.numeric_range, &right.numeric_range)
        && option_is_mergeable(&left.numeric_segment, &right.numeric_segment)
        // A point, a range and a segment cannot place the same mark together.
        && !(left.numeric_position.is_some() && right.numeric_range.is_some())
        && !(left.numeric_range.is_some() && right.numeric_position.is_some())
        && !(left.numeric_segment.is_some()
            && (right.numeric_position.is_some() || right.numeric_range.is_some()))
        && !(right.numeric_segment.is_some()
            && (left.numeric_position.is_some() || left.numeric_range.is_some()))
        && option_is_mergeable(&left.touch, &right.touch)
        && option_is_mergeable(&left.continuity, &right.continuity)
        && option_is_mergeable(&left.angle, &right.angle)
        && option_is_mergeable(&left.numeric_angle, &right.numeric_angle)
        // An angle word and a numeric angle cannot turn the same mark together.
        && !(left.angle.is_some() && right.numeric_angle.is_some())
        && !(left.numeric_angle.is_some() && right.angle.is_some())
        && option_is_mergeable(&left.fade, &right.fade)
        && option_is_mergeable(&left.surface.quality, &right.surface.quality)
        && option_is_mergeable(&left.surface.intensity, &right.surface.intensity)
        && option_is_mergeable(&left.surface.fineness, &right.surface.fineness)
        && option_is_mergeable(&left.surface.density, &right.surface.density)
        && option_is_mergeable(&left.surface.underlayer, &right.surface.underlayer)
        && option_is_mergeable(&left.surface.process, &right.surface.process)
        && option_is_mergeable(&left.fluctuation.amplitude, &right.fluctuation.amplitude)
        && option_is_mergeable(&left.fluctuation.frequency, &right.fluctuation.frequency)
        && option_is_mergeable(&left.fluctuation.quality, &right.fluctuation.quality)
        && option_is_mergeable(&left.proportion.aspect, &right.proportion.aspect)
        && option_is_mergeable(&left.proportion.arc_form, &right.proportion.arc_form)
        && option_is_mergeable(&target.action, &continuation.action)
        && option_is_mergeable(&target.layout_direction, &continuation.layout_direction)
}

fn option_is_mergeable<T>(left: &Option<T>, right: &Option<T>) -> bool {
    left.is_none() || right.is_none()
}

fn merge_predicate(target: &mut SemanticInstruction, continuation: &SemanticInstruction) {
    if let Some(right) = &continuation.entity.shape_constraint {
        if let Some(left) = &mut target.entity.shape_constraint {
            left.merge(right);
        } else {
            target.entity.shape_constraint = Some(right.clone());
        }
    }
    merge_option(&mut target.entity.color, &continuation.entity.color);
    merge_option(&mut target.entity.thinness, &continuation.entity.thinness);
    for value in continuation
        .entity
        .relative_scale
        .iter()
        .chain(&continuation.entity.additional_relative_scales)
    {
        append_size_candidate(
            &mut target.entity.relative_scale,
            &mut target.entity.additional_relative_scales,
            value,
        );
    }
    for value in continuation
        .entity
        .explicit_geometry
        .iter()
        .chain(&continuation.entity.additional_explicit_geometries)
    {
        append_size_candidate(
            &mut target.entity.explicit_geometry,
            &mut target.entity.additional_explicit_geometries,
            value,
        );
    }
    merge_option(
        &mut target.entity.numeric_position,
        &continuation.entity.numeric_position,
    );
    merge_option(
        &mut target.entity.numeric_range,
        &continuation.entity.numeric_range,
    );
    merge_option(
        &mut target.entity.numeric_segment,
        &continuation.entity.numeric_segment,
    );
    merge_option(&mut target.entity.touch, &continuation.entity.touch);
    merge_option(
        &mut target.entity.continuity,
        &continuation.entity.continuity,
    );
    merge_option(&mut target.entity.angle, &continuation.entity.angle);
    merge_option(
        &mut target.entity.numeric_angle,
        &continuation.entity.numeric_angle,
    );
    merge_option(&mut target.entity.fade, &continuation.entity.fade);
    merge_option(
        &mut target.entity.surface.quality,
        &continuation.entity.surface.quality,
    );
    merge_option(
        &mut target.entity.surface.intensity,
        &continuation.entity.surface.intensity,
    );
    merge_option(
        &mut target.entity.surface.fineness,
        &continuation.entity.surface.fineness,
    );
    merge_option(
        &mut target.entity.surface.density,
        &continuation.entity.surface.density,
    );
    merge_option(
        &mut target.entity.surface.underlayer,
        &continuation.entity.surface.underlayer,
    );
    merge_option(
        &mut target.entity.surface.process,
        &continuation.entity.surface.process,
    );
    merge_option(
        &mut target.entity.fluctuation.amplitude,
        &continuation.entity.fluctuation.amplitude,
    );
    merge_option(
        &mut target.entity.fluctuation.frequency,
        &continuation.entity.fluctuation.frequency,
    );
    merge_option(
        &mut target.entity.fluctuation.quality,
        &continuation.entity.fluctuation.quality,
    );
    merge_option(
        &mut target.entity.proportion.aspect,
        &continuation.entity.proportion.aspect,
    );
    for value in continuation
        .entity
        .proportion
        .width_extent
        .iter()
        .chain(&continuation.entity.additional_width_extents)
    {
        append_size_candidate(
            &mut target.entity.proportion.width_extent,
            &mut target.entity.additional_width_extents,
            value,
        );
    }
    merge_option(
        &mut target.entity.proportion.arc_form,
        &continuation.entity.proportion.arc_form,
    );
    merge_option(&mut target.action, &continuation.action);
    merge_option(&mut target.layout_direction, &continuation.layout_direction);
    merge_option(&mut target.sequence, &continuation.sequence);
}

fn merge_option<T: Clone>(target: &mut Option<T>, continuation: &Option<T>) {
    if target.is_none() {
        *target = continuation.clone();
    }
}

pub(crate) fn canonical_ast_bytes(ast: &SemanticDocumentAst) -> Vec<u8> {
    let mut root = BTreeMap::new();
    root.insert(
        "background".to_owned(),
        ast.background
            .as_ref()
            .map(|background| {
                serde_json::json!({
                    "color": semantic_identity_value(&background.color.identity),
                    "action": semantic_identity_value(&background.action.identity)
                })
            })
            .unwrap_or(Value::Null),
    );
    root.insert(
        "coordinated_head_groups".to_owned(),
        Value::Array(
            ast.coordinated_head_groups
                .iter()
                .map(semantic_coordinated_head_group_value)
                .collect(),
        ),
    );
    root.insert(
        "ground".to_owned(),
        ast.ground
            .as_ref()
            .map(|ground| semantic_identity_value(&ground.identity))
            .unwrap_or(Value::Null),
    );
    root.insert(
        "group_predicates".to_owned(),
        Value::Array(
            ast.group_predicates
                .iter()
                .map(semantic_group_predicate_value)
                .collect(),
        ),
    );
    root.insert(
        "instructions".to_owned(),
        Value::Array(
            ast.instructions
                .iter()
                .map(semantic_instruction_value)
                .collect(),
        ),
    );
    root.insert(
        "schema".to_owned(),
        Value::String(SEMANTIC_DOCUMENT_SCHEMA_ID.to_owned()),
    );
    serde_json::to_vec(&root).expect("closed semantic document AST serializes")
}

pub(crate) fn continuation_target_value(target: &SemanticContinuationTarget) -> Value {
    match target {
        SemanticContinuationTarget::Primitive(identity) => semantic_identity_value(identity),
        SemanticContinuationTarget::MacroInvocation {
            qualified_name,
            definition_version,
            definition_digest,
        } => {
            let mut value = BTreeMap::new();
            value.insert(
                "definition_digest".to_owned(),
                Value::String(definition_digest.clone()),
            );
            value.insert(
                "definition_version".to_owned(),
                Value::String(definition_version.clone()),
            );
            value.insert(
                "kind".to_owned(),
                Value::String("macro_invocation".to_owned()),
            );
            value.insert(
                "qualified_name".to_owned(),
                Value::String(qualified_name.clone()),
            );
            Value::Object(value.into_iter().collect())
        }
    }
}
