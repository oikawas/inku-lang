//! Deliver admitted symbolic templates to a replayable Score, without sampling.

use std::collections::HashSet;

use serde::Serialize;

use inku_score::{
    Arrangement, ArrangementPath, CountOrigin, Density, Fade, FillBoundary, FillGroup,
    FillGroupOwner, FillRecipe, FillTarget, FillTargetAnchor, FillTargetGeometry, FillTargetOwner,
    InstanceOrdinalScheme, Layout, PlacementGroupOwner, PlacementMember, Point, Relation,
    RepetitionGroup, ResolvedArrangement, ResolvedPlacementAnchor, ResolvedPlacementGroup,
    ResolvedPlacementRecipe, ResolvedShapeDimensions, RhythmSpacing, Score, ScoreResourcePolicy,
    ScoreSourceOwner, ScoreSourceSite, SymbolicMember, SymbolicMemberKind, TransformGroup,
};

use crate::{
    FillCountResolution, FillPlanOwner, FillRegionGeometry, FillRegionOwner, MirrorBodyPlanRef,
    ObjectAnchor, PlacementAction, PlacementMemberKind, PlacementMemberPlan, PlacementRecipe,
    Rational, ResolvedFillRegion, ResolvedGeometryDimensions, ScoreAnchorOrigin, ScoreFieldGap,
    ScoreInstructionOrigin, ScoreLoweringDiagnostic, SelectedCompositionPlan,
    plan_resources::PlanResourceOmission,
    score_lowering::{
        lower_resolved_object_template, placement_recipe, segment_row_recipe, segment_span,
    },
};

const ORDINAL_SCHEME: InstanceOrdinalScheme = InstanceOrdinalScheme::SourceMemberThenInstanceV1;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MaterializedRelationOmission {
    pub owner: ScoreInstructionOrigin,
    pub target_object_index: Option<usize>,
    pub target_anchor_index: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct MaterializedComposition {
    pub score: Score,
    pub instruction_origins: Vec<ScoreInstructionOrigin>,
    pub anchor_origins: Vec<ScoreAnchorOrigin>,
    pub diagnostics: Vec<ScoreLoweringDiagnostic>,
    pub resource_omissions: Vec<PlanResourceOmission>,
    pub relation_omissions: Vec<MaterializedRelationOmission>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ScoreMaterializationError {
    Geometry {
        /// Boxed so that every Result that can carry this error stays small.
        owner: Box<ScoreInstructionOrigin>,
        reason: ScoreFieldGap,
    },
    InvalidContract(&'static str),
}

struct IndexMap {
    values: Vec<Option<usize>>,
    boundaries: Vec<usize>,
}

impl IndexMap {
    fn new(length: usize, retained: &[usize]) -> Self {
        let mut values = vec![None; length];
        for (new, &old) in retained.iter().enumerate() {
            values[old] = Some(new);
        }
        let mut boundaries = Vec::with_capacity(length + 1);
        boundaries.push(0);
        for value in &values {
            boundaries.push(boundaries.last().copied().unwrap() + usize::from(value.is_some()));
        }
        Self { values, boundaries }
    }

    fn get(&self, old: usize) -> Option<usize> {
        self.values.get(old).copied().flatten()
    }

    fn indices(&self, original: &[usize]) -> Vec<usize> {
        original
            .iter()
            .filter_map(|&index| self.get(index))
            .collect()
    }
}

/// A selection can contain no drawable instructions after recoverable omissions.
/// It still produces its canvas/background Score and diagnostics, not a global abort.
pub fn materialize_selected_composition(
    admitted: &SelectedCompositionPlan<'_, '_>,
) -> Result<MaterializedComposition, ScoreMaterializationError> {
    let plan = admitted.plan();
    let objects = plan
        .objects()
        .ok_or(ScoreMaterializationError::InvalidContract("stopped plan"))?;
    let object_map = IndexMap::new(objects.len(), admitted.object_indices());
    let anchor_map = IndexMap::new(plan.anchors().len(), admitted.anchor_indices());
    let transform_map = IndexMap::new(plan.transform_groups().len(), admitted.transform_indices());
    let placement_group_map = IndexMap::new(
        plan.placement_groups().len(),
        admitted.placement_group_indices(),
    );
    let repetition_group_map = IndexMap::new(
        plan.standalone_macro_repetitions().len(),
        admitted.standalone_macro_indices(),
    );
    let mut managed_primitives = HashSet::new();
    for members in admitted
        .placement_group_indices()
        .iter()
        .map(|&i| plan.placement_groups()[i].members())
        .chain(
            admitted
                .fill_group_indices()
                .iter()
                .map(|&i| plan.fill_groups()[i].members.as_slice()),
        )
    {
        for member in members {
            if member.kind() == PlacementMemberKind::Primitive {
                managed_primitives.insert(member.member().start);
            }
        }
    }
    let mut instructions = Vec::with_capacity(admitted.object_indices().len());
    let mut instruction_origins = Vec::with_capacity(instructions.capacity());
    let mut relation_omissions = Vec::new();
    for &old in admitted.object_indices() {
        let object = &objects[old];
        let mut instruction =
            lower_resolved_object_template(object, plan.context()).map_err(|reason| {
                ScoreMaterializationError::Geometry {
                    owner: Box::new(object.origin().clone()),
                    reason,
                }
            })?;
        let owned_elsewhere = managed_primitives.contains(&old)
            || matches!(
                object.recipe(),
                PlacementRecipe::FillUniformInRegionAndClip { .. }
            );
        let count = if owned_elsewhere {
            1
        } else {
            admitted
                .object_count_override(old)
                .unwrap_or_else(|| object.count())
        };
        let recipe = if owned_elsewhere {
            ResolvedPlacementRecipe::Place
        } else if matches!(object.recipe(), PlacementRecipe::Polyline { .. }) {
            saved_recipe(object.recipe())?
        } else if admitted.object_count_override(old).is_some() {
            let action = match object.recipe() {
                PlacementRecipe::Place => PlacementAction::Place,
                PlacementRecipe::HorizontalLine { .. }
                | PlacementRecipe::VerticalLine { .. }
                | PlacementRecipe::Polyline { .. }
                | PlacementRecipe::DiagonalLine { .. } => PlacementAction::LineUp,
                PlacementRecipe::Grid { .. } => PlacementAction::Tile,
                PlacementRecipe::ScatterUniformWithCentroidTranslation => PlacementAction::Scatter,
                PlacementRecipe::FillUniformInRegionAndClip { .. } => {
                    return Err(ScoreMaterializationError::InvalidContract(
                        "fill count cannot be partially executed",
                    ));
                }
                PlacementRecipe::Cells => {
                    return Err(ScoreMaterializationError::InvalidContract(
                        "cells recipes belong to placement groups",
                    ));
                }
            };
            let translate_to_numeric_anchor = matches!(
                object.recipe(),
                PlacementRecipe::Grid {
                    translate_to_numeric_anchor: true,
                    ..
                }
            );
            // A row between two points keeps its ends with fewer marks.
            let adjusted = match object.segment() {
                Some(ends) if action == PlacementAction::LineUp => {
                    segment_span(ends, plan.context().canvas_format())
                        .and_then(|span| segment_row_recipe(span, u64::from(count)))
                }
                _ => placement_recipe(
                    action,
                    u64::from(count),
                    object.domain(),
                    object.line_axis(),
                    translate_to_numeric_anchor,
                ),
            }
            .map_err(|_| {
                ScoreMaterializationError::InvalidContract(
                    "partial count recipe cannot be represented",
                )
            })?;
            saved_recipe(&adjusted)?
        } else {
            saved_recipe(object.recipe())?
        };
        // A fade runs the way its words say (DDL 23): a row numbered from its
        // other end keeps its marks' places, and its colors stay where the
        // row's own order puts them.
        let reversed = object.reversed() && !owned_elsewhere;
        let recipe = if reversed {
            reversed_row(recipe)
        } else {
            recipe
        };
        let color_cycle = if owned_elsewhere {
            object.color_cycle().to_vec()
        } else {
            marks_color_cycle(object.color_cycle(), object.color_shift(), count, reversed)
        };
        let fade = if owned_elsewhere {
            Fade::None
        } else {
            object.fade()
        };
        instruction.arrangement = Some(arrangement(
            count,
            &color_cycle,
            fade,
            ResolvedArrangement {
                owner: saved_owner(object.origin()),
                first_instance_ordinal: 0,
                count_origin: if owned_elsewhere {
                    CountOrigin::TemplateSingle
                } else {
                    ordinary_count_origin(object.count_was_omitted())
                },
                domain: saved_point(object.domain())?,
                anchor: if owned_elsewhere {
                    ResolvedPlacementAnchor::EnclosingGroup
                } else {
                    if let (Some(_), Some(a), Some(b)) =
                        (&instruction.path, instruction.from_, instruction.to)
                    {
                        let (x, y) = ((a.x + b.x) / 2., (a.y + b.y) / 2.);
                        ResolvedPlacementAnchor::Named {
                            region: [x, y, x, y],
                        }
                    } else {
                        saved_placement_anchor(object.anchor())?
                    }
                },
                recipe,
                ordinal_scheme: ORDINAL_SCHEME,
            },
        ));
        if object.follow_path && count > 1 {
            instruction.arrangement.as_mut().unwrap().follow_path = Some(true);
        }
        if object.fixed_length && count > 1 {
            instruction.arrangement.as_mut().unwrap().fixed_length = Some(true);
        }
        if let Some(relation) = object.relation() {
            let object_target = relation
                .target_object_index()
                .and_then(|i| object_map.get(i));
            let anchor_target = relation
                .target_anchor_index()
                .and_then(|i| anchor_map.get(i));
            let lost = relation.target_object_index().is_some() && object_target.is_none()
                || relation.target_anchor_index().is_some() && anchor_target.is_none();
            if lost {
                relation_omissions.push(MaterializedRelationOmission {
                    owner: object.origin().clone(),
                    target_object_index: relation.target_object_index(),
                    target_anchor_index: relation.target_anchor_index(),
                });
            } else {
                instruction.relation = Some(Relation {
                    kind: relation.kind(),
                    gap: relation.gap(),
                    target_instruction_index: object_target,
                    target_anchor_index: anchor_target,
                    position_authority: relation.position_authority(),
                    touching_constraints: relation.touching_constraints(),
                    target_path_position: relation.target_path_position(),
                    target_endpoint: relation.target_endpoint(),
                });
            }
        }
        instructions.push(instruction);
        instruction_origins.push(object.origin().clone());
    }
    let anchors = admitted
        .anchor_indices()
        .iter()
        .map(|&i| plan.anchors()[i].clone())
        .collect();
    let anchor_origins = admitted
        .anchor_indices()
        .iter()
        .map(|&i| plan.anchor_origins()[i].clone())
        .collect();
    let transform_groups = admitted
        .transform_indices()
        .iter()
        .map(|&index| {
            let group = &plan.transform_groups()[index];
            TransformGroup {
                start: object_map.boundaries[group.start()],
                end: object_map.boundaries[group.end()],
                rotation_degrees: group.rotation_degrees(),
                scale_x: group.scale_x(),
                scale_y: group.scale_y(),
                translate_x: group.translate_x(),
                translate_y: group.translate_y(),
                fixed_position_indices: object_map.indices(group.fixed_position_indices()),
                anchor_indices: anchor_map.indices(group.anchor_indices()),
            }
        })
        .collect();
    let mut placement_groups = Vec::new();
    for &index in admitted.placement_group_indices() {
        let planned = &plan.placement_groups()[index];
        let mut group = planned.placement().clone();
        group.start = object_map.boundaries[group.start];
        group.end = object_map.boundaries[group.end];
        group.members = saved_members(
            planned.members(),
            &object_map,
            &anchor_map,
            &transform_map,
            None,
            planned.cycle_occurrence_count().is_some(),
        )?;
        group.cycle_members = planned
            .cycle_occurrence_count()
            .map(|occurrence_count| inku_score::CycleMembersV1 { occurrence_count });
        group.resolved = Some(ResolvedPlacementGroup {
            owner: PlacementGroupOwner::CoordinatedGroup {
                group_index: planned.group_index(),
            },
            logical_count: planned.logical_count(),
            domain: saved_point(planned.domain())?,
            anchor: ResolvedPlacementAnchor::Named {
                region: group.at.region,
            },
            recipe: saved_recipe(planned.recipe())?,
            ordinal_scheme: ORDINAL_SCHEME,
        });
        placement_groups.push(group);
    }
    let mut fill_groups = Vec::new();
    for &index in admitted.fill_group_indices() {
        let group = &plan.fill_groups()[index];
        let (region, origin) = fill_parts(&group.recipe)?;
        let members = saved_members(
            &group.members,
            &object_map,
            &anchor_map,
            &transform_map,
            Some(origin),
            group.cycle_occurrence_count.is_some(),
        )?;
        let first = members
            .first()
            .ok_or(ScoreMaterializationError::InvalidContract(
                "empty fill group",
            ))?;
        let last = members.last().unwrap();
        fill_groups.push(FillGroup {
            start: first.start,
            end: last.end,
            owner: saved_fill_owner(group.owner),
            logical_count: group.logical_count,
            recipe: FillRecipe::UniformInRegion,
            target: saved_target(region)?,
            boundary: FillBoundary::ClipToTarget,
            ordinal_scheme: ORDINAL_SCHEME,
            members,
            cycle_members: group
                .cycle_occurrence_count
                .map(|occurrence_count| inku_score::CycleMembersV1 { occurrence_count }),
        });
    }
    for &old in admitted.object_indices() {
        let object = &objects[old];
        if let PlacementRecipe::FillUniformInRegionAndClip {
            region,
            count_resolution,
        } = object.recipe()
        {
            let start = object_map.get(old).unwrap();
            fill_groups.push(FillGroup {
                start,
                end: start + 1,
                owner: FillGroupOwner::Instruction {
                    source_instruction_index: source_index(object.origin()),
                },
                logical_count: u64::from(object.count()),
                recipe: FillRecipe::UniformInRegion,
                target: saved_target(region)?,
                boundary: FillBoundary::ClipToTarget,
                ordinal_scheme: ORDINAL_SCHEME,
                cycle_members: None,
                members: vec![PlacementMember {
                    start,
                    end: start + 1,
                    anchor_indices: Vec::new(),
                    transform_group_indices: Vec::new(),
                    symbolic: Some(SymbolicMember {
                        owner: saved_owner(object.origin()),
                        kind: SymbolicMemberKind::Primitive,
                        member_ordinal: 0,
                        first_instance_ordinal: 0,
                        instance_count: u64::from(object.count()),
                        count_origin: saved_count_origin(count_resolution)?,
                    }),
                }],
            });
        }
    }
    fill_groups.sort_by_key(|group| group.start);
    let repetition_groups = admitted
        .standalone_macro_indices()
        .iter()
        .map(|&index| {
            let member = &plan.standalone_macro_repetitions()[index];
            let mut members = saved_members(
                std::slice::from_ref(member),
                &object_map,
                &anchor_map,
                &transform_map,
                None,
                false,
            )?;
            Ok(RepetitionGroup {
                member: members.remove(0),
                ordinal_scheme: ORDINAL_SCHEME,
            })
        })
        .collect::<Result<Vec<_>, ScoreMaterializationError>>()?;
    let mut mirror_relations = Vec::new();
    for planned in plan.mirror_relations() {
        let target = saved_mirror_body_ref(
            planned.target(),
            &object_map,
            &placement_group_map,
            &repetition_group_map,
        );
        let follower = saved_mirror_body_ref(
            planned.follower(),
            &object_map,
            &placement_group_map,
            &repetition_group_map,
        );
        if let (Some(target), Some(follower)) = (target, follower) {
            mirror_relations.push(inku_score::MirrorRelationV1 {
                target,
                follower,
                follower_facts: planned.follower_facts().clone(),
            });
        } else {
            relation_omissions.push(MaterializedRelationOmission {
                owner: planned.owner().clone(),
                target_object_index: match planned.target() {
                    MirrorBodyPlanRef::Object { object_index } => Some(*object_index),
                    _ => None,
                },
                target_anchor_index: None,
            });
        }
    }
    let object_templates = admitted
        .object_indices()
        .iter()
        .enumerate()
        .filter_map(|(instruction_index, &index)| {
            objects[index]
                .plugin_template
                .as_ref()
                .map(|(width, height, body)| inku_score::ObjectTemplate {
                    instruction_index,
                    aspect: [*width, *height],
                    body: body.clone(),
                })
        })
        .collect::<Vec<_>>();
    let score = Score {
        version: if instructions
            .iter()
            .chain(object_templates.iter().flat_map(|t| &t.body.instructions))
            .any(inku_score::Instruction::uses_stated_measures)
        {
            inku_score::ScoreEdition::V0_31
        } else if instructions
            .iter()
            .chain(object_templates.iter().flat_map(|t| &t.body.instructions))
            .any(inku_score::Instruction::is_outline_face)
        {
            inku_score::ScoreEdition::V0_30
        } else if instructions
            .iter()
            .chain(object_templates.iter().flat_map(|t| &t.body.instructions))
            .any(|i| i.fade_within.is_some())
        {
            inku_score::ScoreEdition::V0_29
        } else if instructions
            .iter()
            .any(inku_score::Instruction::uses_path_geometry)
            || object_templates.iter().any(|t| {
                t.body
                    .instructions
                    .iter()
                    .any(inku_score::Instruction::uses_path_geometry)
            })
        {
            inku_score::ScoreEdition::V0_28
        } else if instructions
            .iter()
            .any(|i| i.weight == inku_score::Weight::TechnicalPen)
            || object_templates.iter().any(|template| {
                template
                    .body
                    .instructions
                    .iter()
                    .any(|i| i.weight == inku_score::Weight::TechnicalPen)
            })
        {
            inku_score::ScoreEdition::V0_27
        } else if instructions.iter().any(|i| {
            i.arrangement
                .as_ref()
                .and_then(|a| a.resolved.as_ref())
                .is_some_and(|r| {
                    matches!(
                        r.recipe,
                        inku_score::ResolvedPlacementRecipe::Polyline { .. }
                    )
                })
        }) {
            inku_score::ScoreEdition::V0_26
        } else if inku_score::instructions_use_process(&instructions) {
            inku_score::ScoreEdition::V0_25
        } else if inku_score::instructions_use_tools_of_edition_0_24(&instructions) {
            inku_score::ScoreEdition::V0_24
        } else if !object_templates.is_empty() {
            inku_score::ScoreEdition::V0_23
        } else if inku_score::instructions_use_brushmarks(&instructions) {
            inku_score::ScoreEdition::V0_22
        } else if inku_score::instructions_use_free_line(&instructions) {
            inku_score::ScoreEdition::V0_21
        } else if inku_score::instructions_use_joint_relations(&instructions) {
            inku_score::ScoreEdition::V0_20
        } else if placement_groups
            .iter()
            .any(|group| group.layout == inku_score::GroupLayout::Cells)
        {
            inku_score::ScoreEdition::V0_19
        } else if fill_groups
            .iter()
            .any(|group| group.target.requires_edition_0_18())
        {
            inku_score::ScoreEdition::V0_18
        } else if instructions
            .iter()
            .any(inku_score::Instruction::requires_edition_0_17)
        {
            inku_score::ScoreEdition::V0_17
        } else if instructions.iter().any(|instruction| {
            matches!(
                instruction.thinness,
                Some(inku_score::Thinness::Thick | inku_score::Thinness::ExtraThick)
            )
        }) {
            inku_score::ScoreEdition::V0_16
        } else if !mirror_relations.is_empty() {
            inku_score::ScoreEdition::V0_15
        } else if placement_groups
            .iter()
            .any(|group| group.cycle_members.is_some())
            || fill_groups
                .iter()
                .any(|group| group.cycle_members.is_some())
        {
            inku_score::ScoreEdition::V0_14
        } else if instructions.iter().any(|instruction| {
            instruction.relation.as_ref().is_some_and(|relation| {
                matches!(
                    relation.target_path_position,
                    Some(inku_score::TargetPathPosition::Selection(
                        inku_score::TargetPathSelection::Interior
                    ))
                )
            })
        }) {
            inku_score::ScoreEdition::V0_13
        } else if instructions.iter().any(|instruction| {
            instruction.ink_spread.is_some()
                || instruction
                    .relation
                    .as_ref()
                    .is_some_and(|relation| relation.target_endpoint.is_some())
        }) {
            inku_score::ScoreEdition::V0_12
        } else if instructions.iter().any(|instruction| {
            instruction.relation.as_ref().is_some_and(|relation| {
                matches!(
                    relation.target_path_position,
                    Some(inku_score::TargetPathPosition::Exact(_))
                )
            })
        }) {
            inku_score::ScoreEdition::V0_11
        } else {
            inku_score::ScoreEdition::V0_10
        }
        .as_str()
        .to_owned(),
        canvas: plan.context().score_canvas(plan.ground().cloned()),
        background: plan.context().background(),
        presence: None,
        instructions,
        object_templates,
        anchors,
        transform_groups,
        placement_groups,
        fill_groups,
        repetition_groups,
        mirror_relations,
        resource_policy: Some(ScoreResourcePolicy {
            accounting_id: inku_score::RESOURCE_ACCOUNTING_ID.to_owned(),
            hard_policy: admitted.hard_policy().clone(),
            operational_budget: admitted.operational_budget(),
        }),
    };
    let mut score = score;
    // A Score that the count of one for each instruction would have refused is
    // one only a reader of the sentence count draws whole (Score 0.32.0).
    let folded = score.folded_instructions().len() as u64;
    let demand = admitted.demand();
    let hard = admitted.hard_policy().budget.maximum;
    let operational = admitted.operational_budget().0.maximum;
    if folded > 0
        && (demand.object_templates + folded
            > hard.object_templates.min(operational.object_templates)
            || demand.template_nodes + folded > hard.template_nodes.min(operational.template_nodes))
    {
        inku_score::ScoreEdition::V0_32
            .as_str()
            .clone_into(&mut score.version);
    }
    score
        .validate_schema_edition()
        .map_err(ScoreMaterializationError::InvalidContract)?;
    Ok(MaterializedComposition {
        score,
        instruction_origins,
        anchor_origins,
        diagnostics: plan.diagnostics().to_vec(),
        resource_omissions: admitted.omissions().to_vec(),
        relation_omissions,
    })
}

fn saved_mirror_body_ref(
    reference: &MirrorBodyPlanRef,
    objects: &IndexMap,
    placement_groups: &IndexMap,
    repetition_groups: &IndexMap,
) -> Option<inku_score::MirrorBodyRef> {
    match *reference {
        MirrorBodyPlanRef::Object { object_index } => objects
            .get(object_index)
            .map(|instruction_index| inku_score::MirrorBodyRef::Instruction { instruction_index }),
        MirrorBodyPlanRef::StandaloneMacro { member_index } => repetition_groups
            .get(member_index)
            .map(
                |repetition_group_index| inku_score::MirrorBodyRef::RepetitionGroup {
                    repetition_group_index,
                },
            ),
        MirrorBodyPlanRef::PlacementMember {
            group_index,
            member_index,
        } => placement_groups
            .get(group_index)
            .map(
                |placement_group_index| inku_score::MirrorBodyRef::PlacementMember {
                    placement_group_index,
                    member_index,
                },
            ),
        MirrorBodyPlanRef::PlacementGroup { group_index } => {
            placement_groups
                .get(group_index)
                .map(
                    |placement_group_index| inku_score::MirrorBodyRef::PlacementGroup {
                        placement_group_index,
                    },
                )
        }
    }
}

fn saved_members(
    members: &[PlacementMemberPlan],
    objects: &IndexMap,
    anchors: &IndexMap,
    transforms: &IndexMap,
    fill_origin: Option<&FillCountResolution>,
    cycle: bool,
) -> Result<Vec<PlacementMember>, ScoreMaterializationError> {
    let mut ordinal = 0_u64;
    members
        .iter()
        .enumerate()
        .map(|(member_ordinal, planned)| {
            let original = planned.member();
            let count = if cycle {
                1
            } else {
                u64::from(planned.logical_count())
            };
            let member = PlacementMember {
                start: objects.boundaries[original.start],
                end: objects.boundaries[original.end],
                anchor_indices: anchors.indices(&original.anchor_indices),
                transform_group_indices: transforms.indices(&original.transform_group_indices),
                symbolic: Some(SymbolicMember {
                    owner: if planned.kind() == PlacementMemberKind::OrdinaryGroup {
                        ScoreSourceOwner::OrdinaryGroup {
                            source_instruction_indices: planned
                                .source_instruction_indices()
                                .to_vec(),
                        }
                    } else {
                        ScoreSourceOwner::SourceInstruction {
                            instruction_index: planned.source_instruction_index(),
                        }
                    },
                    kind: match planned.kind() {
                        PlacementMemberKind::Primitive => SymbolicMemberKind::Primitive,
                        PlacementMemberKind::Macro => SymbolicMemberKind::Macro,
                        PlacementMemberKind::OrdinaryGroup => SymbolicMemberKind::OrdinaryGroup,
                    },
                    member_ordinal: member_ordinal as u64,
                    first_instance_ordinal: ordinal,
                    instance_count: count,
                    count_origin: if !planned.count_was_omitted() {
                        CountOrigin::Explicit
                    } else if cycle {
                        CountOrigin::OmittedDefault
                    } else if let Some(origin) = fill_origin {
                        saved_count_origin(origin)?
                    } else {
                        CountOrigin::OmittedDefault
                    },
                }),
            };
            ordinal =
                ordinal
                    .checked_add(count)
                    .ok_or(ScoreMaterializationError::InvalidContract(
                        "ordinal overflow",
                    ))?;
            Ok(member)
        })
        .collect()
}

fn source_index(owner: &ScoreInstructionOrigin) -> usize {
    match owner {
        ScoreInstructionOrigin::SourceInstruction { instruction_index } => *instruction_index,
        ScoreInstructionOrigin::MacroEmit {
            source_instruction_index,
            ..
        } => *source_instruction_index,
    }
}

fn saved_owner(owner: &ScoreInstructionOrigin) -> ScoreSourceOwner {
    match owner {
        ScoreInstructionOrigin::SourceInstruction { instruction_index } => {
            ScoreSourceOwner::SourceInstruction {
                instruction_index: *instruction_index,
            }
        }
        ScoreInstructionOrigin::MacroEmit {
            source_instruction_index,
            provenance,
            ..
        } => ScoreSourceOwner::MacroEmit {
            source_instruction_index: *source_instruction_index,
            invocation_ordinal: provenance.invocation.invocation_ordinal,
            generated_ordinal: provenance.generated_ordinal,
        },
    }
}

fn saved_placement_anchor(
    anchor: &ObjectAnchor,
) -> Result<ResolvedPlacementAnchor, ScoreMaterializationError> {
    Ok(match anchor {
        ObjectAnchor::Named(region) => ResolvedPlacementAnchor::Named { region: *region },
        ObjectAnchor::Numeric(position) => ResolvedPlacementAnchor::Numeric {
            point: exact_position(position.as_ref().into())?,
        },
        ObjectAnchor::GeneratedNumeric(position) => ResolvedPlacementAnchor::GeneratedNumeric {
            point: exact_position(*position)?,
        },
    })
}

fn saved_fill_owner(owner: FillPlanOwner) -> FillGroupOwner {
    match owner {
        FillPlanOwner::CoordinatedGroup { group_index } => {
            FillGroupOwner::CoordinatedGroup { group_index }
        }
        FillPlanOwner::Instruction {
            source_instruction_index,
        } => FillGroupOwner::Instruction {
            source_instruction_index,
        },
    }
}

fn scalar(value: Rational) -> Result<f64, ScoreMaterializationError> {
    value.to_f64().map_err(|_| {
        ScoreMaterializationError::InvalidContract("resolved rational cannot enter Score")
    })
}

fn saved_point(value: [Rational; 2]) -> Result<Point, ScoreMaterializationError> {
    Ok(Point::new(scalar(value[0])?, scalar(value[1])?))
}

fn saved_recipe(
    recipe: &PlacementRecipe,
) -> Result<ResolvedPlacementRecipe, ScoreMaterializationError> {
    Ok(match recipe {
        PlacementRecipe::Place => ResolvedPlacementRecipe::Place,
        PlacementRecipe::Polyline { points } => ResolvedPlacementRecipe::Polyline {
            points: points
                .iter()
                .copied()
                .map(saved_point)
                .collect::<Result<_, _>>()?,
        },
        PlacementRecipe::HorizontalLine { cell_width } => ResolvedPlacementRecipe::HorizontalLine {
            cell_width: scalar(*cell_width)?,
        },
        PlacementRecipe::VerticalLine { cell_height } => ResolvedPlacementRecipe::VerticalLine {
            cell_height: scalar(*cell_height)?,
        },
        PlacementRecipe::DiagonalLine { step } => ResolvedPlacementRecipe::DiagonalLine {
            step: saved_point(*step)?,
        },
        PlacementRecipe::Grid {
            columns,
            rows,
            filled_count,
            cell_width,
            cell_height,
            centroid,
            translate_to_numeric_anchor,
        } => ResolvedPlacementRecipe::Grid {
            columns: *columns,
            rows: *rows,
            filled_count: *filled_count,
            cell_width: scalar(*cell_width)?,
            cell_height: scalar(*cell_height)?,
            centroid: saved_point(*centroid)?,
            translate_to_numeric_anchor: *translate_to_numeric_anchor,
        },
        PlacementRecipe::ScatterUniformWithCentroidTranslation => {
            ResolvedPlacementRecipe::ScatterUniformWithCentroidTranslation
        }
        PlacementRecipe::Cells => ResolvedPlacementRecipe::Cells,
        PlacementRecipe::FillUniformInRegionAndClip { .. } => {
            return Err(ScoreMaterializationError::InvalidContract(
                "fill requires target group",
            ));
        }
    })
}

fn ordinary_count_origin(omitted: bool) -> CountOrigin {
    if omitted {
        CountOrigin::OmittedDefault
    } else {
        CountOrigin::Explicit
    }
}

fn saved_count_origin(
    origin: &FillCountResolution,
) -> Result<CountOrigin, ScoreMaterializationError> {
    Ok(match origin {
        FillCountResolution::Explicit => CountOrigin::Explicit,
        FillCountResolution::FromRegionAndExtent { reference_extent } => {
            CountOrigin::OmittedRegionExtent {
                reference_extent: scalar(*reference_extent)?,
            }
        }
        FillCountResolution::BalancedGroup {
            reference_extents,
            explicit_counts,
        } => CountOrigin::OmittedBalancedGroup {
            reference_extents: reference_extents
                .iter()
                .copied()
                .map(scalar)
                .collect::<Result<_, _>>()?,
            explicit_counts: explicit_counts.clone(),
        },
    })
}

fn fill_parts(
    recipe: &PlacementRecipe,
) -> Result<(&ResolvedFillRegion, &FillCountResolution), ScoreMaterializationError> {
    match recipe {
        PlacementRecipe::FillUniformInRegionAndClip {
            region,
            count_resolution,
        } => Ok((region, count_resolution)),
        _ => Err(ScoreMaterializationError::InvalidContract(
            "fill group has no fill recipe",
        )),
    }
}

fn saved_site(source: &crate::SourceOccurrence) -> ScoreSourceSite {
    ScoreSourceSite {
        region_index: source.region_index,
        clause_index: source.clause_index,
    }
}

fn saved_target(region: &ResolvedFillRegion) -> Result<FillTarget, ScoreMaterializationError> {
    let owner = match &region.owner {
        FillRegionOwner::OmittedCanvas => FillTargetOwner::OmittedCanvas,
        FillRegionOwner::ExplicitCanvas(source) => FillTargetOwner::ExplicitCanvas {
            source: saved_site(source),
        },
        FillRegionOwner::Named(identity) => FillTargetOwner::Named {
            category: identity.category.clone(),
            id: identity.id.clone(),
        },
        FillRegionOwner::InlineShape {
            source_instruction_index,
            source,
        } => FillTargetOwner::InlineShape {
            source_instruction_index: *source_instruction_index,
            source: saved_site(source),
        },
        FillRegionOwner::NumericRange(source) => FillTargetOwner::NumericRange {
            source: saved_site(source),
        },
    };
    let geometry = match &region.geometry {
        FillRegionGeometry::Rectangle { bounds } => FillTargetGeometry::Rectangle {
            bounds: [
                scalar(bounds[0])?,
                scalar(bounds[1])?,
                scalar(bounds[2])?,
                scalar(bounds[3])?,
            ],
        },
        FillRegionGeometry::Shape {
            primitive,
            dimensions,
            arc_form,
            anchor,
            rotation_degrees,
            contour_variation,
        } => FillTargetGeometry::Shape {
            primitive: *primitive,
            dimensions: saved_dimensions(*dimensions)?,
            arc_form: *arc_form,
            anchor: match anchor {
                ObjectAnchor::Named(region) => FillTargetAnchor::Named { region: *region },
                ObjectAnchor::Numeric(position) => FillTargetAnchor::Numeric {
                    point: exact_position(position.as_ref().into())?,
                },
                ObjectAnchor::GeneratedNumeric(position) => FillTargetAnchor::GeneratedNumeric {
                    point: exact_position(*position)?,
                },
            },
            rotation_degrees: *rotation_degrees,
            contour_variation: contour_variation.clone(),
        },
    };
    Ok(FillTarget {
        owner,
        geometry,
        reference_area: scalar(region.reference_area)?,
    })
}

fn exact_position(
    position: crate::geometry::ExactPosition,
) -> Result<Point, ScoreMaterializationError> {
    let convert = |value| {
        Rational::from_decimal(value)
            .map_err(|_| ScoreMaterializationError::InvalidContract("invalid resolved position"))
            .and_then(scalar)
    };
    Ok(Point::new(convert(position.x)?, convert(position.y)?))
}

fn saved_dimensions(
    dimensions: ResolvedGeometryDimensions,
) -> Result<ResolvedShapeDimensions, ScoreMaterializationError> {
    Ok(match dimensions {
        ResolvedGeometryDimensions::Bbox { width, height } => ResolvedShapeDimensions::Bbox {
            width: scalar(width)?,
            height: scalar(height)?,
        },
        ResolvedGeometryDimensions::RegularTriangle { side } => {
            ResolvedShapeDimensions::RegularTriangle {
                side: scalar(side)?,
            }
        }
        ResolvedGeometryDimensions::Polygon { radius, sides } => ResolvedShapeDimensions::Polygon {
            radius: scalar(radius)?,
            sides,
        },
        ResolvedGeometryDimensions::Line { length } => ResolvedShapeDimensions::Line {
            length: scalar(length)?,
        },
        ResolvedGeometryDimensions::Circle { radius } => ResolvedShapeDimensions::Circle {
            radius: scalar(radius)?,
        },
        ResolvedGeometryDimensions::Arc { chord, sagitta } => ResolvedShapeDimensions::Arc {
            chord: scalar(chord)?,
            sagitta: scalar(sagitta)?,
        },
        ResolvedGeometryDimensions::Point { radius } => ResolvedShapeDimensions::Point {
            radius: scalar(radius)?,
        },
        ResolvedGeometryDimensions::CenteredSize { width, height } => {
            ResolvedShapeDimensions::CenteredSize {
                width: scalar(width)?,
                height: scalar(height)?,
            }
        }
        ResolvedGeometryDimensions::Square { side } => ResolvedShapeDimensions::Square {
            side: scalar(side)?,
        },
    })
}

/// The same row numbered from its other end. Its marks keep their places,
/// because a row's marks are centered on its anchor (DDL 23).
fn reversed_row(recipe: ResolvedPlacementRecipe) -> ResolvedPlacementRecipe {
    // `0.0 - value` never writes a negative zero.
    match recipe {
        ResolvedPlacementRecipe::Polyline { mut points } => {
            points.reverse();
            ResolvedPlacementRecipe::Polyline { points }
        }
        ResolvedPlacementRecipe::HorizontalLine { cell_width } => {
            ResolvedPlacementRecipe::DiagonalLine {
                step: Point::new(0.0 - cell_width, 0.0),
            }
        }
        ResolvedPlacementRecipe::VerticalLine { cell_height } => {
            ResolvedPlacementRecipe::DiagonalLine {
                step: Point::new(0.0, 0.0 - cell_height),
            }
        }
        ResolvedPlacementRecipe::DiagonalLine { step } => ResolvedPlacementRecipe::DiagonalLine {
            step: Point::new(0.0 - step.x, 0.0 - step.y),
        },
        other => other,
    }
}

/// The Score's color cycle for the marks (DDL 23). Colors that shift give each
/// run of marks one color, in the written order from the first mark; a row
/// numbered from its other end takes its colors as the unreversed row has them.
fn marks_color_cycle(
    colors: &[inku_score::Color],
    shift: bool,
    count: u32,
    reversed: bool,
) -> Vec<inku_score::Color> {
    if colors.is_empty() || !(shift || reversed) {
        return colors.to_vec();
    }
    let marks = count as usize;
    let mut per_mark = (0..marks)
        .map(|mark| {
            if shift {
                // In 64 bits: on a 32-bit host the product of a large count and
                // several colors would wrap.
                let run = (mark as u64 * colors.len() as u64 / marks as u64) as usize;
                colors[run.min(colors.len() - 1)]
            } else {
                colors[mark % colors.len()]
            }
        })
        .collect::<Vec<_>>();
    if reversed {
        per_mark.reverse();
    }
    per_mark
}

fn arrangement(
    count: u32,
    color_cycle: &[inku_score::Color],
    fade: Fade,
    resolved: ResolvedArrangement,
) -> Arrangement {
    Arrangement {
        count,
        group_size: 1,
        follow_path: None,
        fixed_length: None,
        layout: Layout::Horizontal,
        rows: None,
        cols: None,
        jitter: 0.0,
        path: ArrangementPath::None,
        color_cycle: color_cycle.to_vec(),
        margin: 0.0,
        center: None,
        radius: None,
        density: Density::None,
        cluster_count: None,
        fade,
        preserve_space: false,
        rhythm_spacing: RhythmSpacing::None,
        resolved: Some(resolved),
    }
}
