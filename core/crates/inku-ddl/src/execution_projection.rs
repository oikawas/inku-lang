//! Compiler-private recovery projection over one source-owned compilation.

use std::collections::BTreeSet;

use crate::sha256_hex;

use crate::{
    CompilerExecutionDiagnostic, CompilerExecutionDisposition, CompilerExecutionIssueKind,
    CompilerExecutionOmissionUnit, ExpandedMacroInvocation, MacroDefinition, MacroExpansionLimits,
    MacroInvocation, SemanticDocumentAst, SemanticHead, SemanticPreviousReference,
    TypedDdlCompilation,
    compiler_lock::{
        SemanticMacroExecutionOwners, compiler_seed_identity,
        expanded_meaning_canonical_bytes_with_owners, semantic_macro_execution_owners,
        semantic_macro_execution_owners_for_projection, validate_execution_projection_boundary,
    },
    derive_macro_seed, geometry_resolution_policy_digest,
    macro_expansion::{exact_successful_expansion_subset, expand_selected_macros},
    semantic_document::canonical_ast_bytes,
};

pub(crate) struct ExecutionProjection {
    pub(crate) semantic_document: SemanticDocumentAst,
    pub(crate) expanded_invocations: Vec<ExpandedMacroInvocation>,
    pub(crate) pre_expansion_digest: String,
    pub(crate) expanded_meaning_digest: String,
    pub(crate) composition_seed: Option<u64>,
    pub(crate) geometry_policy_id: &'static str,
    pub(crate) geometry_policy_digest: String,
    pub(crate) execution_owners: SemanticMacroExecutionOwners,
    pub(crate) source_instruction_indices: Vec<usize>,
    pub(crate) source_group_indices: Vec<usize>,
}

pub(crate) struct ReadyExecutionProjection {
    pub(crate) projection: ExecutionProjection,
    pub(crate) diagnostics: Vec<CompilerExecutionDiagnostic>,
}

pub(crate) enum ExecutionProjectionResult {
    // Boxed: a ready projection is far larger than the stop diagnostics.
    Ready(Box<ReadyExecutionProjection>),
    Stopped(Vec<CompilerExecutionDiagnostic>),
}

pub(crate) fn project_compilation_for_execution(
    compilation: &TypedDdlCompilation,
    definitions: &[MacroDefinition],
    composition_seed: Option<u64>,
    limits: MacroExpansionLimits,
) -> ExecutionProjectionResult {
    let Some(lock) = compilation.compiler_lock.as_ref() else {
        return ExecutionProjectionResult::Stopped(stopped_diagnostics(
            compilation,
            "no_compiler_lock",
        ));
    };
    if sha256_hex(&crate::compiler_lock_hash_input(lock)) != lock.full_digest
        || lock.geometry_policy_id != crate::GEOMETRY_RESOLUTION_POLICY_ID
        || lock.geometry_policy_digest != geometry_resolution_policy_digest()
        || compilation
            .blocking_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.stops_all_execution())
    {
        return ExecutionProjectionResult::Stopped(stopped_diagnostics(
            compilation,
            "stopping_diagnostic",
        ));
    }
    let Some(semantic) = compilation.semantic_document.as_ref() else {
        return ExecutionProjectionResult::Stopped(stopped_diagnostics(
            compilation,
            "no_semantic_document",
        ));
    };
    if semantic
        .instruction_association
        .relation_issues
        .iter()
        .any(|issue| match issue.current_owner {
            None => false,
            Some(crate::SemanticRelationIssueOwner::Instruction { instruction_index }) => {
                instruction_index >= semantic.ast.instructions.len()
            }
            Some(crate::SemanticRelationIssueOwner::CoordinatedGroup { group_index }) => semantic
                .ast
                .coordinated_head_groups
                .get(group_index)
                .is_none_or(|group| {
                    group.member_instruction_indices.is_empty()
                        || group
                            .member_instruction_indices
                            .iter()
                            .any(|index| *index >= semantic.ast.instructions.len())
                }),
        })
    {
        return ExecutionProjectionResult::Stopped(stopped_diagnostics(
            compilation,
            "omission_unit_out_of_range",
        ));
    }

    let mut keep = vec![true; semantic.ast.instructions.len()];
    let mut omitted_spans = Vec::new();
    let mut omitted_relation_indices = BTreeSet::new();
    let mut omitted_group_relations = BTreeSet::new();
    let mut diagnostics = Vec::new();
    for (issue_kind, issue_id, reason, span) in compiler_issues(compilation) {
        if let Some((issue, occurrence)) = semantic
            .instruction_association
            .relation_issues
            .iter()
            .filter(|issue| issue.kind.as_str() == reason)
            .find_map(|issue| {
                issue
                    .occurrences
                    .iter()
                    .find(|occurrence| Some(occurrence.provenance.span) == span)
                    .map(|occurrence| (issue, occurrence))
            })
        {
            // An unowned relation is already separate from every drawable. Its
            // exact source clause identifies the omitted relation, not an owner.
            let unit = relation_omission_unit(semantic, issue).unwrap_or(
                CompilerExecutionOmissionUnit::Clause {
                    clause_index: occurrence.provenance.clause_index,
                },
            );
            if let CompilerExecutionOmissionUnit::RelationInstruction {
                instruction_index, ..
            } = &unit
            {
                omitted_relation_indices.insert(*instruction_index);
            } else if let CompilerExecutionOmissionUnit::CoordinatedGroup { group_index, .. } =
                &unit
            {
                omitted_group_relations.insert(*group_index);
            }
            diagnostics.push(CompilerExecutionDiagnostic {
                issue_kind,
                issue_id,
                reason,
                span,
                disposition: CompilerExecutionDisposition::RelationOmitted { unit },
            });
            continue;
        }
        let unit = if reason == "conflicting_grounds" {
            CompilerExecutionOmissionUnit::GroundCandidates
        } else if reason == "conflicting_backgrounds" {
            CompilerExecutionOmissionUnit::BackgroundCandidates
        } else if let Some(span) = span {
            omitted_spans.push(span);
            // Dropping only a bad measurement or phrase would silently draw at
            // the default position. Recover other sentences independently.
            let invalid_phrase = crate::numeric_range::placement_phrase::at(
                compilation.document.source(),
                span.start_byte,
                compilation.document.language(),
            )
            .is_some_and(|p| {
                p.span == span
                    && matches!(
                        reason.as_str(),
                        "unsupported_numeric_position"
                            | "invalid_numeric_range"
                            | "invalid_numeric_segment"
                    )
            });
            let invalid_region = (invalid_phrase
                || matches!(
                    reason.as_str(),
                    "invalid_exact_decimal" | "invalid_numeric_position"
                ))
            .then(|| {
                semantic
                    .instruction_association
                    .association
                    .issues
                    .iter()
                    .find(|i| {
                        i.upstream_diagnostic
                            .as_ref()
                            .is_some_and(|d| d.span == span)
                    })
            })
            .flatten()
            .map(|i| i.region_index);
            let indices = semantic
                .ast
                .instructions
                .iter()
                .enumerate()
                .filter_map(|(index, instruction)| {
                    let owner = instruction.entity.head.source();
                    (owner.span == span || invalid_region == Some(owner.region_index))
                        .then_some(index)
                })
                .collect::<Vec<_>>();
            if indices.is_empty() {
                // Association has already kept unresolved fields and grammar
                // occurrences out of the accepted AST. Sharing their clause
                // does not make an otherwise accepted head their owner.
                CompilerExecutionOmissionUnit::SourceOccurrence { span }
            } else {
                for index in &indices {
                    keep[*index] = false;
                }
                macro_or_instruction_unit(&semantic.ast, &indices)
            }
        } else {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "omission_without_unit",
            ));
        };
        diagnostics.push(CompilerExecutionDiagnostic {
            issue_kind,
            issue_id,
            reason,
            span,
            disposition: CompilerExecutionDisposition::Omitted { unit },
        });
    }

    omit_unplaced_sentences(
        compilation.document.source(),
        semantic,
        &omitted_relation_indices,
        &mut keep,
        &mut diagnostics,
    );
    omit_typed_dependencies(
        semantic,
        &omitted_spans,
        &mut keep,
        &mut omitted_relation_indices,
        &mut diagnostics,
    );
    omitted_group_relations.extend(missing_group_relation_indices(&semantic.ast, &keep));
    let (mut projected_ast, mut source_instruction_indices, mut source_group_indices) =
        retain_ast(&semantic.ast, &keep);
    omit_retained_relations(
        &mut projected_ast,
        &source_instruction_indices,
        &omitted_relation_indices,
    );
    omit_group_relations(
        &mut projected_ast,
        &source_instruction_indices,
        &source_group_indices,
        &omitted_group_relations,
        &mut diagnostics,
    );
    projected_ast.ground = if !semantic
        .issues
        .iter()
        .any(|issue| issue.kind == crate::SemanticDocumentIssueKind::ConflictingGrounds)
    {
        semantic.ast.ground.clone()
    } else {
        None
    };
    projected_ast.complete = true;

    let Some(binding) = compilation.accepted_parameter_binding().cloned() else {
        return ExecutionProjectionResult::Stopped(stopped_diagnostics(
            compilation,
            "no_parameter_binding",
        ));
    };
    let original_owners = semantic
        .canonical_bytes
        .as_ref()
        .map(|_| semantic_macro_execution_owners(&semantic.ast, &binding))
        .transpose();
    let original_ordinals = match original_owners {
        Ok(Some(owners)) => Some(owners.source_semantic_ordinals()),
        Ok(None) => None,
        Err(_) => {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "original_owners",
            ));
        }
    };
    let mut omitted_binding_indices = omitted_bindings(&projected_ast, &binding);
    let mut owners = match semantic_macro_execution_owners_for_projection(
        &projected_ast,
        &binding,
        original_ordinals.as_ref(),
        &omitted_binding_indices,
    ) {
        Ok(owners) => owners,
        Err(_) => {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "retained_owners",
            ));
        }
    };
    let projection_ordinals = owners.source_semantic_ordinals();

    let projected_bytes = canonical_ast_bytes(&projected_ast);
    // Whether the tree changed after `projected_bytes` (only when an expansion
    // failed and its sentences were left out); otherwise those bytes are the
    // projection's own.
    let mut reprojected = false;
    let seed_bytes = semantic
        .canonical_bytes
        .as_deref()
        .unwrap_or(projected_bytes.as_slice());
    let seed_text = match std::str::from_utf8(seed_bytes) {
        Ok(value) => value,
        Err(_) => {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "seed_not_utf8",
            ));
        }
    };

    let (mut expansion, seed_identities) = if semantic.canonical_bytes.is_some() {
        let Some(existing) = compilation.macro_expansion.as_ref() else {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "no_macro_expansion",
            ));
        };
        if existing
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind.stops_all_execution())
        {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "expansion_stops_all_execution",
            ));
        }
        let retained = owners
            .owners()
            .iter()
            .map(|owner| owner.source_ordinal)
            .collect::<BTreeSet<_>>();
        let subset = match exact_successful_expansion_subset(existing, &retained) {
            Ok(value) => value,
            Err(_) => {
                return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                    compilation,
                    "expansion_subset",
                ));
            }
        };
        let selected_seeds = owners
            .owners()
            .iter()
            .filter_map(|owner| {
                compilation
                    .derived_seeds
                    .iter()
                    .find(|seed| seed.ordinal() == owner.semantic_ordinal)
                    .cloned()
            })
            .collect::<Vec<_>>();
        if selected_seeds.len() != owners.owners().len() {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "seed_count_mismatch",
            ));
        }
        let identities = selected_seeds
            .iter()
            .map(compiler_seed_identity)
            .collect::<Vec<_>>();
        (subset, identities)
    } else {
        let selected_seeds =
            match derive_projection_seeds(seed_text, &binding, &owners, composition_seed) {
                Ok(value) => value,
                Err(_) => {
                    return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                        compilation,
                        "projection_seeds",
                    ));
                }
            };
        let expanded = expand_selected_macros(
            binding.clone(),
            definitions,
            &selected_seeds,
            limits,
            owners.expansion_selection(),
        );
        if expanded
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind.stops_all_execution())
        {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "reexpansion_stops_all_execution",
            ));
        }
        let failed_ordinals = expanded
            .diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic.invocation_ordinal)
            .collect::<BTreeSet<_>>();
        if !failed_ordinals.is_empty() {
            for (projected_index, instruction) in projected_ast.instructions.iter().enumerate() {
                let SemanticHead::MacroInvocation(head) = &instruction.entity.head else {
                    continue;
                };
                if failed_ordinals.contains(&head.provenance.ordinal) {
                    let source_index = source_instruction_indices[projected_index];
                    diagnostics.push(CompilerExecutionDiagnostic {
                        issue_kind: CompilerExecutionIssueKind::Hole,
                        issue_id: format!("macro-expansion:{}", head.provenance.ordinal),
                        reason: "local_macro_expansion_failure".to_owned(),
                        span: Some(head.provenance.source.span),
                        disposition: CompilerExecutionDisposition::Omitted {
                            unit: CompilerExecutionOmissionUnit::MacroInvocation {
                                source_instruction_index: source_index,
                                invocation_ordinal: head.provenance.ordinal,
                            },
                        },
                    });
                }
            }
            let mut second_keep = projected_ast
                .instructions
                .iter()
                .map(|instruction| match &instruction.entity.head {
                    SemanticHead::MacroInvocation(head) => {
                        !failed_ordinals.contains(&head.provenance.ordinal)
                    }
                    SemanticHead::Primitive(_) => true,
                })
                .collect::<Vec<_>>();
            omit_projected_dependencies(
                &mut projected_ast,
                &mut second_keep,
                &source_instruction_indices,
                &source_group_indices,
                &mut diagnostics,
            );
            let (filtered, retained_projected_indices, retained_projected_groups) =
                retain_ast(&projected_ast, &second_keep);
            source_instruction_indices = retained_projected_indices
                .iter()
                .map(|index| source_instruction_indices[*index])
                .collect();
            source_group_indices = retained_projected_groups
                .iter()
                .map(|index| source_group_indices[*index])
                .collect();
            projected_ast = filtered;
            projected_ast.complete = true;
            reprojected = true;
            omitted_binding_indices = omitted_bindings(&projected_ast, &binding);
            owners = match semantic_macro_execution_owners_for_projection(
                &projected_ast,
                &binding,
                Some(&projection_ordinals),
                &omitted_binding_indices,
            ) {
                Ok(value) => value,
                Err(_) => {
                    return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                        compilation,
                        "reexpansion",
                    ));
                }
            };
        }
        let retained = owners
            .owners()
            .iter()
            .map(|owner| owner.source_ordinal)
            .collect::<BTreeSet<_>>();
        let subset = match exact_successful_expansion_subset(&expanded, &retained) {
            Ok(value) => value,
            Err(_) => {
                return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                    compilation,
                    "expansion_subset_of_reexpansion",
                ));
            }
        };
        let selected = selected_seeds
            .into_iter()
            .filter(|seed| {
                owners
                    .owners()
                    .iter()
                    .any(|owner| owner.semantic_ordinal == seed.ordinal())
            })
            .collect::<Vec<_>>();
        let identities = selected.iter().map(compiler_seed_identity).collect();
        (subset, identities)
    };

    if validate_execution_projection_boundary(
        &compilation.document,
        &projected_ast,
        lock,
        &expansion.parameter_binding,
        &owners,
        definitions,
    )
    .is_err()
        || owners
            .validate_seed_identities(seed_bytes, &expansion, &seed_identities, composition_seed)
            .is_err()
    {
        return ExecutionProjectionResult::Stopped(stopped_diagnostics(
            compilation,
            "seed_identities",
        ));
    }
    let expanded_bytes = match expanded_meaning_canonical_bytes_with_owners(&owners, &expansion) {
        Ok(value) => value,
        Err(_) => {
            return ExecutionProjectionResult::Stopped(stopped_diagnostics(
                compilation,
                "expanded_bytes",
            ));
        }
    };
    let projection_bytes = if reprojected {
        canonical_ast_bytes(&projected_ast)
    } else {
        projected_bytes
    };
    let projection = ExecutionProjection {
        semantic_document: projected_ast,
        expanded_invocations: std::mem::take(&mut expansion.expanded),
        pre_expansion_digest: sha256_hex(&projection_bytes),
        expanded_meaning_digest: sha256_hex(&expanded_bytes),
        composition_seed,
        geometry_policy_id: lock.geometry_policy_id,
        geometry_policy_digest: lock.geometry_policy_digest.clone(),
        execution_owners: owners,
        source_instruction_indices,
        source_group_indices,
    };
    ExecutionProjectionResult::Ready(Box::new(ReadyExecutionProjection {
        projection,
        diagnostics,
    }))
}

/// Recover by sentence, not by clause: a placement may precede several heads.
fn omit_unplaced_sentences(
    source: &str,
    semantic: &crate::SemanticDocumentResult,
    omitted_relations: &BTreeSet<usize>,
    keep: &mut [bool],
    diagnostics: &mut [CompilerExecutionDiagnostic],
) {
    let ast = &semantic.ast;
    let stream = &semantic.instruction_association.association.clause_stream;
    let mut candidates = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for (i, diagnostic) in diagnostics.iter().enumerate() {
        if let Some(span) = diagnostic.span {
            candidates
                .entry(crate::semantic_association::sentence_region_index(
                    stream, span,
                ))
                .or_default()
                .push(i);
        }
    }
    if candidates.is_empty() {
        return;
    }
    let mut placed = BTreeSet::new();
    for group in &ast.group_predicates {
        if group.position.is_some() || group.relation.is_some() || group.fill_target.is_some() {
            for &i in &ast.coordinated_head_groups[group.group_index].member_instruction_indices {
                placed.insert(ast.instructions[i].entity.head.source().region_index);
            }
        }
    }
    let mut heads = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for (i, instruction) in ast.instructions.iter().enumerate() {
        let entity = &instruction.entity;
        let region = entity.head.source().region_index;
        if entity.numeric_position.is_some()
            || entity.numeric_range.is_some()
            || entity.numeric_segment.is_some()
            || instruction.position.is_some()
            || instruction.fill_target.is_some()
            || (instruction.relation.is_some() && !omitted_relations.contains(&i))
        {
            placed.insert(region);
        }
        heads.entry(region).or_default().push(i);
    }
    for clause in &stream.clauses {
        let span = clause.span;
        let text = &source[span.start_byte..span.end_byte];
        if !writes_coordinate(text) {
            continue;
        }
        let region = crate::semantic_association::sentence_region_index(stream, span);
        if placed.contains(&region) {
            continue;
        }
        let Some(indices) = heads.remove(&region) else {
            continue;
        };
        let Some(issues) = candidates.get(&region) else {
            continue;
        };
        if !indices.iter().any(|&i| keep[i]) {
            continue;
        }
        for &i in &indices {
            keep[i] = false;
        }
        let unit = macro_or_instruction_unit(ast, &indices);
        for &i in issues {
            diagnostics[i].disposition =
                CompilerExecutionDisposition::Omitted { unit: unit.clone() };
        }
    }
}

fn writes_coordinate(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["横", "縦", "horizontal", "vertical"].iter().any(|&axis| {
        lower.match_indices(axis).any(|(i, _)| {
            let number = lower[i + axis.len()..].trim_start();
            let number = number.strip_prefix('.').unwrap_or(number);
            number.starts_with(|c: char| c.is_ascii_digit() || ('０'..='９').contains(&c))
        })
    })
}

fn relation_omission_unit(
    semantic: &crate::SemanticDocumentResult,
    issue: &crate::SemanticRelationIssue,
) -> Option<CompilerExecutionOmissionUnit> {
    Some(match issue.current_owner? {
        crate::SemanticRelationIssueOwner::Instruction { instruction_index } => {
            CompilerExecutionOmissionUnit::RelationInstruction {
                instruction_index,
                dependency_instruction_indices: Vec::new(),
            }
        }
        crate::SemanticRelationIssueOwner::CoordinatedGroup { group_index } => {
            CompilerExecutionOmissionUnit::CoordinatedGroup {
                group_index,
                member_instruction_indices: semantic.ast.coordinated_head_groups[group_index]
                    .member_instruction_indices
                    .clone(),
            }
        }
    })
}

fn omit_projected_dependencies(
    ast: &mut SemanticDocumentAst,
    keep: &mut [bool],
    source_instruction_indices: &[usize],
    source_group_indices: &[usize],
    diagnostics: &mut Vec<CompilerExecutionDiagnostic>,
) {
    loop {
        let before = keep.to_vec();
        for (group_index, group) in ast.coordinated_head_groups.iter().enumerate() {
            if group
                .member_instruction_indices
                .iter()
                .any(|index| !keep[*index])
            {
                for index in &group.member_instruction_indices {
                    keep[*index] = false;
                }
                let issue_id = format!("group-dependency:{}", source_group_indices[group_index]);
                if !diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.issue_id == issue_id)
                {
                    diagnostics.push(CompilerExecutionDiagnostic {
                        issue_kind: CompilerExecutionIssueKind::Dependency,
                        issue_id,
                        reason: "coordinated_group_dependency".to_owned(),
                        span: group.markers.first().map(|marker| marker.span),
                        disposition: CompilerExecutionDisposition::Omitted {
                            unit: CompilerExecutionOmissionUnit::CoordinatedGroup {
                                group_index: source_group_indices[group_index],
                                member_instruction_indices: group
                                    .member_instruction_indices
                                    .iter()
                                    .map(|index| source_instruction_indices[*index])
                                    .collect(),
                            },
                        },
                    });
                }
            }
        }
        for index in 0..ast.instructions.len() {
            if !keep[index] {
                continue;
            }
            let Some((required, span)) =
                ast.instructions[index].relation.as_ref().map(|relation| {
                    (
                        match relation.reference {
                            SemanticPreviousReference::PreviousOne => 1,
                            SemanticPreviousReference::PreviousTwo => 2,
                        },
                        relation.provenance.span,
                    )
                })
            else {
                continue;
            };
            let dependencies = (index.saturating_sub(required)..index).collect::<Vec<_>>();
            if index < required || dependencies.iter().any(|dependency| !keep[*dependency]) {
                ast.instructions[index].relation = None;
                diagnostics.push(CompilerExecutionDiagnostic {
                    issue_kind: CompilerExecutionIssueKind::Dependency,
                    issue_id: format!("relation-dependency:{}", source_instruction_indices[index]),
                    reason: "relation_dependency".to_owned(),
                    span: Some(span),
                    disposition: CompilerExecutionDisposition::RelationOmitted {
                        unit: CompilerExecutionOmissionUnit::RelationInstruction {
                            instruction_index: source_instruction_indices[index],
                            dependency_instruction_indices: dependencies
                                .iter()
                                .map(|dependency| source_instruction_indices[*dependency])
                                .collect(),
                        },
                    },
                });
            }
        }
        if before == keep {
            break;
        }
    }
    let omitted_group_relations = missing_group_relation_indices(ast, keep)
        .into_iter()
        .map(|group_index| source_group_indices[group_index])
        .collect();
    omit_group_relations(
        ast,
        source_instruction_indices,
        source_group_indices,
        &omitted_group_relations,
        diagnostics,
    );
}

fn missing_group_relation_indices(ast: &SemanticDocumentAst, keep: &[bool]) -> BTreeSet<usize> {
    ast.group_predicates
        .iter()
        .filter_map(|edge| {
            let relation = edge.relation.as_ref()?;
            let group = &ast.coordinated_head_groups[edge.group_index];
            let &first_member = group.member_instruction_indices.first()?;
            if group
                .member_instruction_indices
                .iter()
                .any(|index| !keep[*index])
            {
                return None;
            }
            let required = match relation.reference {
                SemanticPreviousReference::PreviousOne => 1,
                SemanticPreviousReference::PreviousTwo => 2,
            };
            (first_member < required
                || (first_member.saturating_sub(required)..first_member).any(|index| !keep[index]))
            .then_some(edge.group_index)
        })
        .collect()
}

fn omit_group_relations(
    ast: &mut SemanticDocumentAst,
    source_instruction_indices: &[usize],
    source_group_indices: &[usize],
    omitted_group_relations: &BTreeSet<usize>,
    diagnostics: &mut Vec<CompilerExecutionDiagnostic>,
) {
    for edge in &mut ast.group_predicates {
        let group_index = source_group_indices[edge.group_index];
        if !omitted_group_relations.contains(&group_index) {
            continue;
        }
        let Some(relation) = edge.relation.take() else {
            continue;
        };
        diagnostics.push(CompilerExecutionDiagnostic {
            issue_kind: CompilerExecutionIssueKind::Dependency,
            issue_id: format!("group-relation-dependency:{group_index}"),
            reason: "relation_dependency".to_owned(),
            span: Some(relation.provenance.span),
            disposition: CompilerExecutionDisposition::RelationOmitted {
                unit: CompilerExecutionOmissionUnit::CoordinatedGroup {
                    group_index,
                    member_instruction_indices: ast.coordinated_head_groups[edge.group_index]
                        .member_instruction_indices
                        .iter()
                        .map(|index| source_instruction_indices[*index])
                        .collect(),
                },
            },
        });
    }
}

fn derive_projection_seeds(
    canonical: &str,
    binding: &crate::MacroParameterBindingResult,
    owners: &SemanticMacroExecutionOwners,
    composition_seed: Option<u64>,
) -> Result<Vec<crate::MacroSeed>, ()> {
    owners
        .owners()
        .iter()
        .map(|owner| {
            let complete = binding.complete.get(owner.binding_index).ok_or(())?;
            let resolved = binding
                .macro_resolution
                .resolved
                .get(complete.invocation_index)
                .ok_or(())?;
            let invocation = MacroInvocation::new(
                resolved.invocation.namespace(),
                resolved.invocation.heading(),
                owner.semantic_ordinal,
            )
            .map_err(|_| ())?;
            Ok(derive_macro_seed(canonical, &invocation, composition_seed))
        })
        .collect()
}

fn compiler_issues(
    compilation: &TypedDdlCompilation,
) -> Vec<(
    CompilerExecutionIssueKind,
    String,
    String,
    Option<crate::SourceSpan>,
)> {
    compilation
        .holes
        .iter()
        .map(|issue| {
            (
                CompilerExecutionIssueKind::Hole,
                issue.id.clone(),
                issue.kind.clone(),
                Some(issue.span),
            )
        })
        .chain(compilation.conflicts.iter().map(|issue| {
            (
                CompilerExecutionIssueKind::Conflict,
                issue.id.clone(),
                issue.kind.clone(),
                issue.span,
            )
        }))
        .chain(compilation.blocking_diagnostics.iter().map(|issue| {
            (
                CompilerExecutionIssueKind::BlockingDiagnostic,
                issue.id.clone(),
                issue.kind.clone(),
                issue.span,
            )
        }))
        .collect()
}

/// The diagnostics of a compilation the execution stops on. When the
/// compilation names no issue, the stop is an integrity failure of the
/// projection and `cause` names the check that failed.
pub(crate) fn stopped_diagnostics(
    compilation: &TypedDdlCompilation,
    cause: impl std::fmt::Display,
) -> Vec<CompilerExecutionDiagnostic> {
    let mut diagnostics = compiler_issues(compilation)
        .into_iter()
        .map(
            |(issue_kind, issue_id, reason, span)| CompilerExecutionDiagnostic {
                issue_kind,
                issue_id,
                reason,
                span,
                disposition: CompilerExecutionDisposition::Stopped,
            },
        )
        .collect::<Vec<_>>();
    if diagnostics.is_empty() {
        diagnostics.push(CompilerExecutionDiagnostic {
            issue_kind: CompilerExecutionIssueKind::BlockingDiagnostic,
            issue_id: "execution_projection_integrity".to_owned(),
            reason: format!("execution_projection_integrity: {cause}"),
            span: None,
            disposition: CompilerExecutionDisposition::Stopped,
        });
    }
    diagnostics
}

fn macro_or_instruction_unit(
    ast: &SemanticDocumentAst,
    indices: &[usize],
) -> CompilerExecutionOmissionUnit {
    if indices.len() == 1
        && let SemanticHead::MacroInvocation(head) = &ast.instructions[indices[0]].entity.head
    {
        return CompilerExecutionOmissionUnit::MacroInvocation {
            source_instruction_index: indices[0],
            invocation_ordinal: head.provenance.ordinal,
        };
    }
    CompilerExecutionOmissionUnit::SourceInstructions {
        instruction_indices: indices.to_vec(),
    }
}

fn omit_typed_dependencies(
    semantic: &crate::SemanticDocumentResult,
    omitted_spans: &[crate::SourceSpan],
    keep: &mut [bool],
    omitted_relation_indices: &mut BTreeSet<usize>,
    diagnostics: &mut Vec<CompilerExecutionDiagnostic>,
) {
    for issue in &semantic.instruction_association.coordination_issues {
        let member_spans = issue
            .member_instruction_indices
            .iter()
            .filter_map(|index| {
                semantic
                    .instruction_association
                    .ast
                    .instructions
                    .get(*index)
            })
            .map(|instruction| instruction.entity.head.source().span)
            .collect::<Vec<_>>();
        let members = semantic
            .ast
            .instructions
            .iter()
            .enumerate()
            .filter_map(|(index, instruction)| {
                member_spans
                    .contains(&instruction.entity.head.source().span)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        for index in &members {
            keep[*index] = false;
        }
        if !members.is_empty() {
            diagnostics.push(CompilerExecutionDiagnostic {
                issue_kind: CompilerExecutionIssueKind::Dependency,
                issue_id: format!("coordination:{}", issue.kind.as_str()),
                reason: issue.kind.as_str().to_owned(),
                span: issue.markers.first().map(|marker| marker.span),
                disposition: CompilerExecutionDisposition::Omitted {
                    unit: CompilerExecutionOmissionUnit::CoordinatedGroup {
                        group_index: issue
                            .member_instruction_indices
                            .first()
                            .copied()
                            .unwrap_or(0),
                        member_instruction_indices: members,
                    },
                },
            });
        }
    }
    for edge in &semantic.ast.continuations {
        if omitted_spans.contains(&edge.reintroduced_head.source().span)
            || omitted_spans.contains(&edge.marker.span)
            || edge
                .consumed_upstream_spans
                .iter()
                .any(|span| omitted_spans.contains(span))
        {
            keep[edge.target_instruction_index] = false;
            diagnostics.push(CompilerExecutionDiagnostic {
                issue_kind: CompilerExecutionIssueKind::Dependency,
                issue_id: format!("continuation-target:{}", edge.target_instruction_index),
                reason: "accepted_continuation_dependency".to_owned(),
                span: Some(edge.predicate_span),
                disposition: CompilerExecutionDisposition::Omitted {
                    unit: CompilerExecutionOmissionUnit::AcceptedContinuationTarget {
                        target_instruction_index: edge.target_instruction_index,
                    },
                },
            });
        }
    }
    loop {
        let before = keep.to_vec();
        for (group_index, group) in semantic.ast.coordinated_head_groups.iter().enumerate() {
            let target_missing = semantic.ast.group_predicates.iter().any(|edge| edge.group_index == group_index
                && matches!(&edge.fill_target, Some(crate::SemanticFillTarget::InlineShape {target_instruction_index, ..}) if !keep[*target_instruction_index]));
            if group
                .member_instruction_indices
                .iter()
                .any(|index| !keep[*index])
                || target_missing
            {
                for index in &group.member_instruction_indices {
                    keep[*index] = false;
                }
                if !diagnostics.iter().any(|diagnostic| {
                    matches!(
                        &diagnostic.disposition,
                        CompilerExecutionDisposition::Omitted {
                            unit: CompilerExecutionOmissionUnit::CoordinatedGroup {
                                group_index: existing,
                                ..
                            }
                        } if *existing == group_index
                    )
                }) {
                    diagnostics.push(CompilerExecutionDiagnostic {
                        issue_kind: CompilerExecutionIssueKind::Dependency,
                        issue_id: format!("group-dependency:{group_index}"),
                        reason: "coordinated_group_dependency".to_owned(),
                        span: group.markers.first().map(|marker| marker.span),
                        disposition: CompilerExecutionDisposition::Omitted {
                            unit: CompilerExecutionOmissionUnit::CoordinatedGroup {
                                group_index,
                                member_instruction_indices: group
                                    .member_instruction_indices
                                    .clone(),
                            },
                        },
                    });
                }
            }
        }
        for (index, instruction) in semantic.ast.instructions.iter().enumerate() {
            if !keep[index] {
                continue;
            }
            // Losing an inline operand cannot rebind a fill after compaction.
            if let Some(crate::SemanticFillTarget::InlineShape {
                target_instruction_index,
                ..
            }) = &instruction.fill_target
                && !keep[*target_instruction_index]
            {
                keep[index] = false;
                diagnostics.push(CompilerExecutionDiagnostic {
                    issue_kind: CompilerExecutionIssueKind::Dependency,
                    issue_id: format!("fill-target:{index}:{target_instruction_index}"),
                    reason: "fill_target_dependency".to_owned(),
                    span: Some(instruction.entity.head.source().span),
                    disposition: CompilerExecutionDisposition::Omitted {
                        unit: CompilerExecutionOmissionUnit::SourceInstructions {
                            instruction_indices: vec![index],
                        },
                    },
                });
                continue;
            }
            if omitted_relation_indices.contains(&index) {
                continue;
            }
            let Some(relation) = &instruction.relation else {
                continue;
            };
            let required = match relation.reference {
                SemanticPreviousReference::PreviousOne => 1,
                SemanticPreviousReference::PreviousTwo => 2,
            };
            let dependencies = (index.saturating_sub(required)..index).collect::<Vec<_>>();
            if index < required || dependencies.iter().any(|dependency| !keep[*dependency]) {
                omitted_relation_indices.insert(index);
                diagnostics.push(CompilerExecutionDiagnostic {
                    issue_kind: CompilerExecutionIssueKind::Dependency,
                    issue_id: format!("relation-dependency:{index}"),
                    reason: "relation_dependency".to_owned(),
                    span: Some(relation.provenance.span),
                    disposition: CompilerExecutionDisposition::RelationOmitted {
                        unit: CompilerExecutionOmissionUnit::RelationInstruction {
                            instruction_index: index,
                            dependency_instruction_indices: dependencies,
                        },
                    },
                });
            }
        }
        if before == keep {
            break;
        }
    }
}

fn omit_retained_relations(
    ast: &mut SemanticDocumentAst,
    source_instruction_indices: &[usize],
    omitted_relation_indices: &BTreeSet<usize>,
) {
    for (projected_index, source_index) in source_instruction_indices.iter().enumerate() {
        if omitted_relation_indices.contains(source_index) {
            ast.instructions[projected_index].relation = None;
        }
    }
}

fn retain_ast(
    ast: &SemanticDocumentAst,
    keep: &[bool],
) -> (SemanticDocumentAst, Vec<usize>, Vec<usize>) {
    let mut index_map = vec![None; ast.instructions.len()];
    let mut source_instruction_indices = Vec::new();
    let mut instructions = ast
        .instructions
        .iter()
        .enumerate()
        .filter(|&(index, _)| keep[index])
        .map(|(index, instruction)| {
            index_map[index] = Some(source_instruction_indices.len());
            source_instruction_indices.push(index);
            instruction.clone()
        })
        .collect::<Vec<_>>();
    crate::semantic_document::remap_sequence_units(&mut instructions, &index_map);
    crate::semantic_document::remap_fill_targets(&mut instructions, &index_map);
    let mut group_map = vec![None; ast.coordinated_head_groups.len()];
    let mut source_group_indices = Vec::new();
    let coordinated_head_groups = ast
        .coordinated_head_groups
        .iter()
        .enumerate()
        .filter_map(|(group_index, group)| {
            group
                .member_instruction_indices
                .iter()
                .map(|index| index_map[*index])
                .collect::<Option<Vec<_>>>()
                .map(|member_instruction_indices| {
                    group_map[group_index] = Some(source_group_indices.len());
                    source_group_indices.push(group_index);
                    crate::SemanticCoordinatedHeadGroup {
                        member_instruction_indices,
                        markers: group.markers.clone(),
                    }
                })
        })
        .collect();
    let group_predicates = ast
        .group_predicates
        .iter()
        .filter_map(|edge| {
            group_map[edge.group_index].map(|group_index| {
                let mut fill_target = edge.fill_target.clone();
                crate::semantic_document::remap_fill_target(&mut fill_target, &index_map);
                crate::SemanticGroupPredicateEdge {
                    group_index,
                    action: edge.action.clone(),
                    position: edge.position.clone(),
                    relation: edge.relation.clone(),
                    layout: edge.layout,
                    fill_target,
                }
            })
        })
        .collect();
    let continuations = ast
        .continuations
        .iter()
        .filter_map(|edge| {
            index_map[edge.target_instruction_index].map(|target_instruction_index| {
                let mut edge = edge.clone();
                edge.target_instruction_index = target_instruction_index;
                edge
            })
        })
        .collect();
    (
        SemanticDocumentAst {
            background: ast.background.clone(),
            ground: ast.ground.clone(),
            canvas_ratio: ast.canvas_ratio,
            chunks: crate::chunk_title::remap_chunks(&ast.chunks, &index_map),
            instructions,
            coordinated_head_groups,
            group_predicates,
            continuations,
            complete: true,
        },
        source_instruction_indices,
        source_group_indices,
    )
}

fn omitted_bindings(
    ast: &SemanticDocumentAst,
    binding: &crate::MacroParameterBindingResult,
) -> BTreeSet<usize> {
    let retained = ast
        .instructions
        .iter()
        .filter_map(|instruction| match &instruction.entity.head {
            SemanticHead::MacroInvocation(head) => Some(head.provenance.ordinal),
            SemanticHead::Primitive(_) => None,
        })
        .chain(
            ast.continuations
                .iter()
                .filter_map(|edge| match &edge.reintroduced_head {
                    SemanticHead::MacroInvocation(head) => Some(head.provenance.ordinal),
                    SemanticHead::Primitive(_) => None,
                }),
        )
        .collect::<BTreeSet<_>>();
    binding
        .complete
        .iter()
        .enumerate()
        .filter_map(|(index, complete)| {
            (!retained.contains(&complete.invocation_ordinal)).then_some(index)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop with no issue to report names the check that failed in its
    /// reason, so it can be traced (S7, 01:D-13); the issue id is unchanged.
    #[test]
    fn a_stop_without_an_issue_names_the_failed_check() {
        let document = crate::NormalizedDdlDocument::new(
            "place one red circle at center.",
            crate::ResolvedInstructionLanguage::En,
            Vec::new(),
        )
        .unwrap();
        let mut compilation = crate::compile_typed_ddl(
            document,
            &[],
            Some(1),
            crate::MacroExpansionLimits {
                max_invocations: 16,
                max_depth: 16,
                max_evaluation_steps: 1_000,
                max_nodes_per_invocation: 100,
                max_total_nodes: 500,
            },
        );
        compilation.holes.clear();
        compilation.conflicts.clear();
        compilation.blocking_diagnostics.clear();
        let diagnostics = stopped_diagnostics(&compilation, "seed_identities");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].issue_id, "execution_projection_integrity");
        assert_eq!(
            diagnostics[0].reason,
            "execution_projection_integrity: seed_identities"
        );
    }

    #[test]
    fn omitted_relation_does_not_skip_an_inline_fill_dependency() {
        let document = crate::NormalizedDdlDocument::new(
            "fill a circle with one red point. place one blue square at center.",
            crate::ResolvedInstructionLanguage::En,
            Vec::new(),
        )
        .unwrap();
        let semantic = crate::associate_semantic_document(&document).unwrap();
        assert!(matches!(
            semantic.ast.instructions[1].fill_target,
            Some(crate::SemanticFillTarget::InlineShape {
                target_instruction_index: 0,
                ..
            })
        ));
        let mut keep = vec![false, true, true];
        let mut diagnostics = Vec::new();
        omit_typed_dependencies(
            &semantic,
            &[],
            &mut keep,
            &mut BTreeSet::from([1]),
            &mut diagnostics,
        );
        assert_eq!(keep, [false, false, true]);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.reason == "fill_target_dependency"
                && matches!(&diagnostic.disposition,
                    CompilerExecutionDisposition::Omitted {
                        unit: CompilerExecutionOmissionUnit::SourceInstructions {
                            instruction_indices
                        }
                    } if instruction_indices == &[1])
        }));
    }
}
