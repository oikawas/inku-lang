//! Score candidates and eligible explicit lowering from verified Stage 1.5.

use crate::composition_plan::{
    CompositionPlanOutcome, CompositionPlanResult, FillCountResolution, FillGroupPlan,
    FillPlanOwner, FillRegionGeometry, FillRegionOwner, MirrorBodyPlanRef, MirrorRelationPlan,
    ObjectAnchor, ObjectPlacementPlan, PlacementAction, PlacementGroupPlan, PlacementMemberKind,
    PlacementMemberPlan, PlacementRecipe, PlanRelation, ResolvedFillRegion,
    ResolvedObjectAppearance, TransformGroupPlan,
};
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use inku_score::math::DetFloat;
use inku_score::{
    AnchorPoint, AtRegion, Canvas, CanvasFit, CanvasFormat, CanvasGroundSpec, CanvasRatio,
    CanvasSpec, Color, ConnectedPositionAuthority, GroundMaterial, Instruction, InstructionMode,
    LineStyle, Point, Primitive, Process, Relation, RelationGap, RelationType,
    ResolvedPaletteContext, Score, SurfaceIntensity, SurfaceSpec, SurfaceTexture, Thinness,
    TouchingConstraints, TransformGroup, Weight, lookup_canvas_format, oklab_from_srgb,
    shown_support,
};

use crate::geometry::{
    NORMAL_ELLIPTICAL_ASPECT_RATIO, NORMAL_FREE_LINE_LENGTH_RATIO, NORMAL_SHORT_EDGE_RATIO,
    named_region_bounds, relative_scale_factor,
};
use crate::score_angle::{ScoreAngleContext, ScoreAngleOccurrence, resolve_score_angle};
use crate::{
    CoreModifierValue, ExactDecimal, ExactDecimalError, ExpandedMacroInvocation, ExpandedMacroNode,
    ExpandedMacroValue, GEOMETRY_RESOLUTION_POLICY_ID, GeneratedNodeProvenance, GeneratedTargetId,
    ScoreAppearanceField, ScoreAppearanceResolution, ScoreDiagnosticDisposition,
    ScoreDiagnosticOwner, ScoreErrorPolicy, ScoreFieldGap, ScoreInstructionField,
    ScoreLoweringDiagnostic, ScoreLoweringOutcome, ScoreMacroCallerField, ScoreOmissionUnit,
    SemanticExplicitGeometry, SemanticHead, SemanticIdentity, SemanticInstruction,
    SemanticMacroInvocationHead, SemanticNumericPosition, SemanticPreviousReference,
    SemanticRelation, SemanticRelationKind, SourceSpan, VerifiedStage15EffectiveView,
    geometry_resolution_policy_digest,
};

/// Stable identity for the non-serializable Score-field candidate boundary.
pub const SCORE_FIELD_CANDIDATE_SCHEMA_ID: &str = "inku.score-field-candidate.v2";
pub const EXPLICIT_SCORE_LOWERING_SCHEMA_ID: &str = "inku.explicit-score-lowering.v7";

/// A canonical semantic primitive identity that cannot be represented by Score.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScorePrimitiveMappingError {
    category: String,
    id: String,
}

impl ScorePrimitiveMappingError {
    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Map only the closed canonical nine-shape identity into the shared Score type.
pub fn score_primitive_from_semantic_identity(
    identity: &SemanticIdentity,
) -> Result<Primitive, ScorePrimitiveMappingError> {
    score_primitive_from_identity(identity.into())
}

fn score_primitive_from_identity(
    identity: SemanticInputIdentity<'_>,
) -> Result<Primitive, ScorePrimitiveMappingError> {
    let primitive = match (identity.category, identity.id) {
        ("shape", "line") => Primitive::Line,
        ("shape", "circle") => Primitive::Circle,
        ("shape", "ellipse") => Primitive::Ellipse,
        ("shape", "triangle") => Primitive::Triangle,
        ("shape", "square") => Primitive::Square,
        ("shape", "polygon") => Primitive::Polygon,
        ("shape", "arc") => Primitive::Arc,
        ("shape", "point") => Primitive::Point,
        ("shape", "cloudform") => Primitive::Cloudform,
        ("shape", "free_line") => Primitive::FreeLine,
        _ => {
            return Err(ScorePrimitiveMappingError {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
        }
    };
    Ok(primitive)
}

/// Lossless exact-count intent before layout and final limits are selected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExactCountFieldCandidate {
    Single,
    Repeated(u32),
}

impl ExactCountFieldCandidate {
    pub const fn value(self) -> u32 {
        match self {
            Self::Single => 1,
            Self::Repeated(value) => value,
        }
    }
}

/// Explicit host-owned context. Canvas identity is resolved through the shared registry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScoreLoweringContext {
    canvas_format: CanvasFormat,
    background: Color,
    resolved_palette: Option<ResolvedPaletteContext>,
    /// The document's support, once its ground is read: a support that covers
    /// the background decides an omitted color (DDL engine 61).
    ground: Option<GroundMaterial>,
    /// The host asks that a declared ratio other than the paper's be fitted
    /// into the paper (DDL engine 70).
    canvas_fit: Option<CanvasFit>,
    /// The document's declared ratio, once read.
    declared_ratio: Option<CanvasRatio>,
}

impl ScoreLoweringContext {
    pub fn resolve(
        canvas_format_id: &str,
        background: Color,
    ) -> Result<Self, ScoreLoweringContextError> {
        let canvas_format = lookup_canvas_format(canvas_format_id)
            .map_err(|_| ScoreLoweringContextError::UnknownCanvasFormat)?;
        Ok(Self {
            canvas_format: *canvas_format,
            background,
            resolved_palette: None,
            ground: None,
            canvas_fit: None,
            declared_ratio: None,
        })
    }

    /// The host's request to fit a declared ratio into the paper.
    #[must_use]
    pub const fn with_canvas_fit(mut self, canvas_fit: Option<CanvasFit>) -> Self {
        self.canvas_fit = canvas_fit;
        self
    }

    /// The context once the document's declaration is read. When the host
    /// asks for a fit and the declared ratio differs from the paper's, the
    /// composition is laid out in the declared ratio; the paper keeps its id.
    /// Otherwise the fit request falls away and nothing but the recorded
    /// ratio changes.
    #[must_use]
    fn with_declared_ratio(mut self, declared_ratio: Option<CanvasRatio>) -> Self {
        self.declared_ratio = declared_ratio;
        match declared_ratio {
            Some(ratio)
                if self.canvas_fit.is_some()
                    && (ratio.width_units, ratio.height_units)
                        != self.canvas_format.integer_ratio() =>
            {
                self.canvas_format = CanvasFormat {
                    width_units: ratio.width_units,
                    height_units: ratio.height_units,
                    ..self.canvas_format
                };
            }
            _ => self.canvas_fit = None,
        }
        self
    }

    /// The Score canvas for this context and the document's ground. Without a
    /// declaration it is the form older Scores have.
    pub(crate) fn score_canvas(self, ground: Option<CanvasGroundSpec>) -> Canvas {
        let aspect = self.canvas_format.id.to_owned();
        match (self.declared_ratio, ground) {
            (None, None) => Canvas::Id(aspect),
            (declared_ratio, ground) => Canvas::Spec(CanvasSpec {
                aspect,
                ground,
                declared_ratio,
                fit: self.canvas_fit,
            }),
        }
    }

    pub fn resolve_with_palette(
        canvas_format_id: &str,
        background: Color,
        resolved_palette: ResolvedPaletteContext,
    ) -> Result<Self, ScoreLoweringContextError> {
        let mut context = Self::resolve(canvas_format_id, background)?;
        if resolved_palette.background().abstract_color() != background
            || resolved_palette.black().abstract_color() != Color::Black
            || resolved_palette.white().abstract_color() != Color::White
        {
            return Err(ScoreLoweringContextError::ResolvedPaletteRoleMismatch);
        }
        if [
            resolved_palette.background().oklch_lightness(),
            resolved_palette.black().oklch_lightness(),
            resolved_palette.white().oklch_lightness(),
        ]
        .into_iter()
        .chain(
            resolved_palette
                .observations()
                .into_iter()
                .flatten()
                .map(|color| color.oklch_lightness()),
        )
        .any(|lightness| !lightness.is_finite() || !(0.0..=1.0).contains(&lightness))
        {
            return Err(ScoreLoweringContextError::InvalidResolvedPaletteLightness);
        }
        context.resolved_palette = Some(resolved_palette);
        Ok(context)
    }

    pub const fn canvas_format(self) -> CanvasFormat {
        self.canvas_format
    }

    pub const fn background(self) -> Color {
        self.background
    }

    pub const fn resolved_palette(self) -> Option<ResolvedPaletteContext> {
        self.resolved_palette
    }
}

fn project_source_instruction<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    instruction_index: usize,
    instruction: &'a SemanticInstruction,
) -> Option<ScoreLoweringInput<'a>> {
    project_fields(
        instruction,
        project_fill_target(view, instruction.fill_target.as_ref()),
        Some(ScoreAngleContext {
            composition_seed: view.composition_seed(),
            original_pre_expansion_digest: view.original_pre_expansion_digest(),
            original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
            occurrence: ScoreAngleOccurrence::Direct {
                logical_ordinal: instruction_index as u64,
            },
        }),
    )
}

/// Use the same competition between written dimensions, scale and paper width
/// for the retired source as for a performance. No placement is sampled here.
pub(crate) fn migration_dimensions(
    instruction: &SemanticInstruction,
    context: ScoreLoweringContext,
    ratio: Option<CanvasRatio>,
) -> Option<ResolvedGeometryDimensions> {
    let input = project_fields(instruction, None, None)?;
    let primitive = score_primitive_from_identity(input.primitive).ok()?;
    let (dimensions, _) =
        resolve_size_candidates(input, context.with_declared_ratio(ratio), primitive).ok()?;
    Some(dimensions)
}

fn project_fields<'a>(
    instruction: &'a SemanticInstruction,
    fill_target: Option<FillTargetInput<'a>>,
    angle_context: Option<ScoreAngleContext<'a>>,
) -> Option<ScoreLoweringInput<'a>> {
    let (primitive, object_aspect) = match &instruction.entity.head {
        SemanticHead::Primitive(term) => ((&term.identity).into(), None),
        SemanticHead::MacroInvocation(head) if head.object_aspect.is_some() => (
            SemanticInputIdentity {
                category: "shape",
                id: "square",
            },
            head.object_aspect,
        ),
        SemanticHead::MacroInvocation(_) => return None,
    };
    Some(ScoreLoweringInput {
        fill_target,
        group_region: None,
        proportion_width_extent: instruction
            .entity
            .proportion
            .width_extent
            .as_ref()
            .map(|term| (&term.identity).into()),
        proportion_arc_form: instruction
            .entity
            .proportion
            .arc_form
            .as_ref()
            .map(|term| (&term.identity).into()),
        additional_relative_scales: &instruction.entity.additional_relative_scales,
        additional_explicit_geometries: &instruction.entity.additional_explicit_geometries,
        additional_width_extents: &instruction.entity.additional_width_extents,
        shape_constraint: instruction
            .entity
            .shape_constraint
            .as_ref()
            .map(|value| value.value),
        proportion_aspect: instruction
            .entity
            .proportion
            .aspect
            .as_ref()
            .map(|term| (&term.identity).into()),
        primitive,
        object_aspect,
        count: instruction
            .entity
            .quantity
            .as_ref()
            .map(|value| value.value),
        color: instruction
            .entity
            .color
            .as_ref()
            .map(|term| (&term.identity).into()),
        color_cycle: instruction
            .sequence
            .as_ref()
            .filter(|sequence| matches!(sequence.kind, crate::SemanticSequenceKind::Color))
            .map_or(&[], |sequence| sequence.items.as_slice()),
        touch: instruction
            .entity
            .touch
            .as_ref()
            .map(|term| (&term.identity).into()),
        continuity: instruction
            .entity
            .continuity
            .as_ref()
            .map(|term| (&term.identity).into()),
        surface: instruction
            .entity
            .surface
            .quality
            .as_ref()
            .map(|term| (&term.identity).into()),
        surface_intensity: instruction
            .entity
            .surface
            .intensity
            .as_ref()
            .map(|term| (&term.identity).into()),
        surface_fineness: instruction
            .entity
            .surface
            .fineness
            .as_ref()
            .map(|term| (&term.identity).into()),
        surface_density: instruction
            .entity
            .surface
            .density
            .as_ref()
            .map(|term| (&term.identity).into()),
        surface_underlayer: instruction
            .entity
            .surface
            .underlayer
            .as_ref()
            .map(|term| (&term.identity).into()),
        surface_process: instruction
            .entity
            .surface
            .process
            .as_ref()
            .map(|term| (&term.identity).into()),
        thinness: instruction
            .entity
            .thinness
            .as_ref()
            .map(|thinness| thinness.value),
        action: instruction
            .action
            .as_ref()
            .map(|term| (&term.identity).into()),
        numeric_position: instruction.entity.numeric_position.as_ref(),
        numeric_range: instruction.entity.numeric_range.as_ref(),
        stroke_width: instruction.entity.stroke_width,
        follow_path: instruction.entity.follow_path,
        numeric_segment: instruction.entity.numeric_segment.as_ref(),
        generated_position: None,
        generated_geometries: [None; 6],
        has_named_position: instruction.position.is_some(),
        named_position: instruction
            .position
            .as_ref()
            .map(|term| (&term.identity).into()),
        explicit_geometry: instruction.entity.explicit_geometry.as_ref(),
        relative_scale: instruction
            .entity
            .relative_scale
            .as_ref()
            .map(|scale| scale.value),
        angle: instruction
            .entity
            .angle
            .as_ref()
            .map(|term| (&term.identity).into()),
        numeric_angle: instruction.entity.numeric_angle.as_ref(),
        fade: instruction.entity.fade.as_ref().map(|fade| fade.direction),
        color_shift: instruction.sequence.as_ref().is_some_and(|sequence| {
            matches!(sequence.kind, crate::SemanticSequenceKind::Color)
                && sequence.progression == crate::SemanticSequenceProgression::Shift
        }),
        angle_context,
        layout_direction: instruction
            .layout_direction
            .as_ref()
            .map(|term| (&term.identity).into()),
        ink_spread: instruction
            .entity
            .fluctuation
            .spread
            .as_ref()
            .map(|term| (&term.identity).into()),
        fluctuation: [
            instruction
                .entity
                .fluctuation
                .amplitude
                .as_ref()
                .map(|term| (&term.identity).into()),
            instruction
                .entity
                .fluctuation
                .frequency
                .as_ref()
                .map(|term| (&term.identity).into()),
            instruction
                .entity
                .fluctuation
                .quality
                .as_ref()
                .map(|term| (&term.identity).into()),
        ],
        has_unsupported_meaning: false,
    })
}

#[derive(Clone, Copy)]
struct MacroTransformScope<'a> {
    transform: &'a crate::ExpandedTransform,
    provenance: &'a GeneratedNodeProvenance,
}

#[derive(Clone)]
struct MacroDeliveryNode<'a> {
    node: &'a ExpandedMacroNode,
    transform_stack: Vec<MacroTransformScope<'a>>,
}

/// Visit pure containers while retaining every containing Transform in lexical order.
fn collect_macro_delivery_nodes<'a>(
    nodes: &'a [ExpandedMacroNode],
    transform_stack: &mut Vec<MacroTransformScope<'a>>,
    output: &mut Vec<MacroDeliveryNode<'a>>,
    transforms: &mut Vec<MacroTransformScope<'a>>,
) {
    for node in nodes {
        match node {
            ExpandedMacroNode::Group { body, .. } => {
                collect_macro_delivery_nodes(body, transform_stack, output, transforms)
            }
            ExpandedMacroNode::Transform {
                transform,
                body,
                provenance,
            } => {
                let scope = MacroTransformScope {
                    transform,
                    provenance,
                };
                transforms.push(scope);
                transform_stack.push(scope);
                collect_macro_delivery_nodes(body, transform_stack, output, transforms);
                transform_stack.pop();
            }
            _ => output.push(MacroDeliveryNode {
                node,
                transform_stack: transform_stack.clone(),
            }),
        }
    }
}

#[derive(Clone, Copy)]
struct MacroTransformValues {
    rotation_degrees: f64,
    scale_x: f64,
    scale_y: f64,
    translate_x: f64,
    translate_y: f64,
}

fn macro_transform_values(scope: MacroTransformScope<'_>) -> Option<MacroTransformValues> {
    let transform = scope.transform;
    let values = MacroTransformValues {
        rotation_degrees: transform.rotate_degrees.unwrap_or(0.0),
        scale_x: transform.scale_x.unwrap_or(1.0),
        scale_y: transform.scale_y.unwrap_or(1.0),
        translate_x: transform.translate_x.unwrap_or(0.0),
        translate_y: transform.translate_y.unwrap_or(0.0),
    };
    (values.rotation_degrees.is_finite()
        && values.scale_x.is_finite()
        && values.scale_y.is_finite()
        && values.translate_x.is_finite()
        && values.translate_y.is_finite())
    .then_some(values)
}

fn scope_contains(scope: MacroTransformScope<'_>, child: MacroTransformScope<'_>) -> bool {
    scope.provenance.expansion_path.len() < child.provenance.expansion_path.len()
        && child
            .provenance
            .expansion_path
            .starts_with(&scope.provenance.expansion_path)
}

fn is_in_invalid_transform(
    delivery: &MacroDeliveryNode<'_>,
    invalid_transforms: &[MacroTransformScope<'_>],
) -> bool {
    delivery.transform_stack.iter().any(|scope| {
        invalid_transforms.iter().any(|invalid| {
            invalid.provenance.generated_ordinal == scope.provenance.generated_ordinal
        })
    })
}

#[derive(Clone)]
struct MacroTransformRange {
    scope: GeneratedNodeProvenance,
    rotation_degrees: f64,
    scale_x: f64,
    scale_y: f64,
    translate_x: f64,
    translate_y: f64,
    start: usize,
    end: usize,
    fixed_position_indices: Vec<usize>,
    anchor_indices: Vec<usize>,
}

impl MacroTransformRange {
    fn record_cursor(&mut self, cursor: usize) {
        self.start = self.start.min(cursor);
        self.end = self.end.max(cursor);
    }

    fn record(&mut self, index: usize, numeric_anchor: bool) {
        self.start = self.start.min(index);
        self.end = self.end.max(index + 1);
        if numeric_anchor && !self.fixed_position_indices.contains(&index) {
            self.fixed_position_indices.push(index);
        }
    }

    fn record_anchor(&mut self, index: usize) {
        if !self.anchor_indices.contains(&index) {
            self.anchor_indices.push(index);
        }
    }
}

fn record_macro_transform_anchors(
    ranges: &mut BTreeMap<u64, MacroTransformRange>,
    transform_stack: &[MacroTransformScope<'_>],
    index: usize,
) {
    for scope in transform_stack {
        if let Some(range) = ranges.get_mut(&scope.provenance.generated_ordinal) {
            range.record_anchor(index);
        }
    }
}

fn record_macro_transform_ranges(
    ranges: &mut BTreeMap<u64, MacroTransformRange>,
    transform_stack: &[MacroTransformScope<'_>],
    index: usize,
    numeric_anchor: bool,
) {
    for scope in transform_stack {
        if let Some(range) = ranges.get_mut(&scope.provenance.generated_ordinal) {
            range.record(index, numeric_anchor);
        }
    }
}

fn checked_object_relation(
    kind: RelationType,
    input: ScoreLoweringInput<'_>,
    target_instruction_index: usize,
    prior: Option<(Primitive, Option<inku_score::ArcForm>)>,
) -> Option<Relation> {
    let touching = kind == RelationType::Touching;
    // The joint relations are placed from performed bounds; the performer
    // decides whether the shapes admit them, as for not touching.
    let bounds_relation =
        matches!(kind, RelationType::NotTouching | RelationType::Between) || kind.is_joint();
    // A free line joins another mark only at its ends (I-715): it takes a
    // connection or a touch on either side and drops every other relation.
    let free_line = score_primitive_from_identity(input.primitive).ok()
        == Some(Primitive::FreeLine)
        || prior.is_some_and(|(primitive, _)| primitive == Primitive::FreeLine);
    if free_line && !matches!(kind, RelationType::Connected | RelationType::Touching) {
        return None;
    }
    if !bounds_relation {
        let line_relation = matches!(kind, RelationType::Along | RelationType::Cutting);
        let supported = |primitive, arc_form: Option<inku_score::ArcForm>| {
            if line_relation {
                primitive == Primitive::Line
            } else {
                (matches!(
                    primitive,
                    Primitive::Line | Primitive::Arc | Primitive::FreeLine
                ) && arc_form.is_none())
                    || (!touching && primitive == Primitive::Point)
            }
        };
        // A connection may also start from a closed shape's outline (Score 0.20.0).
        let closed_target = |primitive, arc_form: Option<inku_score::ArcForm>| {
            kind == RelationType::Connected
                && arc_form.is_none()
                && matches!(
                    primitive,
                    Primitive::Circle
                        | Primitive::Ellipse
                        | Primitive::Square
                        | Primitive::Triangle
                        | Primitive::Polygon
                )
        };
        let primitive = score_primitive_from_identity(input.primitive).ok()?;
        let arc_form = input
            .proportion_arc_form
            .filter(|form| form.id == "crescent")
            .map(|_| inku_score::ArcForm::Crescent);
        if !supported(primitive, arc_form)
            || !prior.is_some_and(|(primitive, arc_form)| {
                supported(primitive, arc_form) || closed_target(primitive, arc_form)
            })
        {
            return None;
        }
    }
    // Geometry resolution validates the position. Every admitted named region
    // remains movable; an explicit numeric anchor is never changed by a relation.
    Some(Relation {
        kind,
        gap: RelationGap::Medium,
        target_instruction_index: Some(target_instruction_index),
        target_anchor_index: None,
        target_path_position: None,
        target_endpoint: None,
        position_authority: Some(input.position_authority()),
        touching_constraints: touching.then_some(TouchingConstraints {
            dimensions_fixed: input.exact_geometry().is_some()
                || input.relative_scale.is_some()
                || input.proportion_width_extent.is_some()
                || input.numeric_segment.is_some(),
            direction_fixed: input.angle.is_some()
                || input.numeric_angle.is_some()
                || input.proportion_arc_form.is_some()
                || input.numeric_segment.is_some(),
        }),
    })
}

fn checked_macro_relation(
    kind: &str,
    input: ScoreLoweringInput<'_>,
    target_instruction_index: Option<usize>,
    prior: Option<(Primitive, Option<inku_score::ArcForm>)>,
    target_path_position: Option<inku_score::TargetPathPosition>,
    target_endpoint: Option<inku_score::Endpoint>,
) -> Result<Relation, ScoreFieldGap> {
    let target =
        target_instruction_index.ok_or(ScoreFieldGap::UnavailableMacroRelationReference)?;
    let kind = match kind {
        "along" => RelationType::Along,
        "cutting" => RelationType::Cutting,
        "touching" => RelationType::Touching,
        "connected" => RelationType::Connected,
        "not_touching" => RelationType::NotTouching,
        "between" => RelationType::Between,
        _ => return Err(ScoreFieldGap::UnsupportedMacroRelation),
    };
    if target_endpoint.is_some()
        && (kind != RelationType::Connected
            || target_path_position.is_some()
            || !prior.is_some_and(|(primitive, _)| {
                matches!(primitive, Primitive::Line | Primitive::Arc)
            }))
    {
        return Err(ScoreFieldGap::UnsupportedMacroRelation);
    }
    if let Some(position) = &target_path_position {
        let valid_target = match position {
            inku_score::TargetPathPosition::Exact(position) => {
                position.is_finite()
                    && (0.0..=1.0).contains(position)
                    && prior.is_some_and(|(primitive, _)| primitive == Primitive::Line)
            }
            inku_score::TargetPathPosition::Selection(
                inku_score::TargetPathSelection::Interior,
            ) => prior.is_some_and(|(primitive, _)| {
                matches!(primitive, Primitive::Line | Primitive::Arc)
            }),
        };
        if kind != RelationType::Connected || !valid_target {
            return Err(ScoreFieldGap::UnsupportedMacroRelation);
        }
    }
    let mut relation = checked_object_relation(kind, input, target, prior)
        .ok_or(ScoreFieldGap::UnsupportedMacroRelation)?;
    relation.target_path_position = target_path_position;
    relation.target_endpoint = target_endpoint;
    Ok(relation)
}

fn checked_macro_anchor_relation(
    kind: &str,
    input: ScoreLoweringInput<'_>,
    target_anchor_index: usize,
    current_primitive: Primitive,
    current_arc_form: Option<inku_score::ArcForm>,
) -> Result<Relation, ScoreFieldGap> {
    let current_supported = (matches!(current_primitive, Primitive::Line | Primitive::Arc)
        && current_arc_form.is_none())
        || current_primitive == Primitive::Point;
    if kind != "connected" || !current_supported {
        return Err(ScoreFieldGap::UnsupportedMacroRelation);
    }
    Ok(Relation {
        kind: RelationType::Connected,
        gap: RelationGap::Medium,
        target_instruction_index: None,
        target_anchor_index: Some(target_anchor_index),
        target_path_position: None,
        target_endpoint: None,
        position_authority: Some(input.position_authority()),
        touching_constraints: None,
    })
}

fn plan_relation(relation: Relation) -> PlanRelation {
    PlanRelation {
        kind: relation.kind,
        gap: relation.gap,
        target_object_index: relation.target_instruction_index,
        target_anchor_index: relation.target_anchor_index,
        target_path_position: relation.target_path_position,
        target_endpoint: relation.target_endpoint,
        position_authority: relation.position_authority,
        touching_constraints: relation.touching_constraints,
    }
}

#[allow(clippy::too_many_arguments)]
fn lower_macro_instruction(
    view: VerifiedStage15EffectiveView<'_>,
    source_instruction_index: usize,
    instruction: &SemanticInstruction,
    head: &SemanticMacroInvocationHead,
    group_count: Option<u64>,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
    instructions: &mut Vec<Instruction>,
    anchors: &mut Vec<AnchorPoint>,
    anchor_origins: &mut Vec<ScoreAnchorOrigin>,
    instruction_origins: &mut Vec<ScoreInstructionOrigin>,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
    mut objects: Option<&mut Vec<ObjectPlacementPlan>>,
    transform_groups: Option<&mut Vec<TransformGroupPlan>>,
    score_transform_groups: &mut Vec<TransformGroup>,
) {
    let caller_invalid = append_macro_caller_diagnostics(
        source_instruction_index,
        instruction,
        head,
        group_count,
        objects.is_some(),
        error_policy,
        diagnostics,
    );
    if caller_invalid {
        return;
    }
    let expansion = match exact_macro_expansion(view, head) {
        Ok(expansion) => expansion,
        Err(reason) => {
            diagnostics.push(ScoreLoweringDiagnostic {
                owner: macro_invocation_owner(source_instruction_index, head, None),
                disposition: diagnostic_disposition(
                    error_policy,
                    &reason,
                    macro_invocation_unit(source_instruction_index, head),
                    None,
                ),
                reason,
            });
            return;
        }
    };

    let mut delivery_nodes = Vec::new();
    let mut transform_stack = Vec::new();
    let mut transforms = Vec::new();
    collect_macro_delivery_nodes(
        &expansion.nodes,
        &mut transform_stack,
        &mut delivery_nodes,
        &mut transforms,
    );
    let invalid_transforms = transforms
        .iter()
        .copied()
        .filter(|scope| macro_transform_values(*scope).is_none())
        .collect::<Vec<_>>();
    for scope in invalid_transforms.iter().copied().filter(|scope| {
        !invalid_transforms
            .iter()
            .copied()
            .any(|ancestor| scope_contains(ancestor, *scope))
    }) {
        let reason = ScoreFieldGap::UnsupportedMacroStructure;
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: generated_owner(source_instruction_index, scope.provenance, None),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                ScoreOmissionUnit::MacroStructuralSubtree {
                    source_instruction_index,
                    invocation_ordinal: scope.provenance.invocation.invocation_ordinal,
                    expansion_path: scope.provenance.expansion_path.clone(),
                    generated_ordinal: scope.provenance.generated_ordinal,
                },
                None,
            ),
            reason,
        });
    }
    let mut transform_ranges = transforms
        .iter()
        .copied()
        .filter_map(|scope| {
            macro_transform_values(scope).and_then(|transform| {
                (!invalid_transforms
                    .iter()
                    .copied()
                    .any(|ancestor| scope_contains(ancestor, scope)))
                .then_some((
                    scope.provenance.generated_ordinal,
                    MacroTransformRange {
                        scope: scope.provenance.clone(),
                        rotation_degrees: transform.rotation_degrees,
                        scale_x: transform.scale_x,
                        scale_y: transform.scale_y,
                        translate_x: transform.translate_x,
                        translate_y: transform.translate_y,
                        start: usize::MAX,
                        end: 0,
                        fixed_position_indices: Vec::new(),
                        anchor_indices: Vec::new(),
                    },
                ))
            })
        })
        .collect::<BTreeMap<_, _>>();
    let emit_nodes = delivery_nodes
        .iter()
        .enumerate()
        .filter_map(|(index, delivery)| match delivery.node {
            ExpandedMacroNode::Emit {
                binding,
                provenance,
                ..
            } => Some((binding.as_ref(), provenance, index)),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut emit_positions = BTreeMap::new();
    for (index, (binding, _, _)) in emit_nodes.iter().enumerate() {
        if let Some(binding) = binding {
            emit_positions.entry(*binding).or_insert(index);
        }
    }
    let mut successful_anchors: BTreeMap<GeneratedTargetId, usize> = BTreeMap::new();
    let mut unavailable_anchor_targets = BTreeSet::new();
    let excluded: Vec<bool> = delivery_nodes
        .iter()
        .map(|delivery| is_in_invalid_transform(delivery, &invalid_transforms))
        .collect();
    for (delivery, excluded) in delivery_nodes.iter().zip(&excluded) {
        if *excluded {
            continue;
        }
        let ExpandedMacroNode::Anchor {
            target,
            fields,
            provenance,
        } = delivery.node
        else {
            continue;
        };
        let angle_context = ScoreAngleContext {
            composition_seed: view.composition_seed(),
            original_pre_expansion_digest: view.original_pre_expansion_digest(),
            original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
            occurrence: ScoreAngleOccurrence::MacroEmit {
                macro_semantic_ordinal: view
                    .macro_semantic_ordinal(provenance.invocation.invocation_ordinal)
                    .expect("verified Stage 1.5 view preserves every Macro semantic ordinal"),
                expansion_path: &provenance.expansion_path,
                generated_ordinal: provenance.generated_ordinal,
            },
        };
        match project_macro_anchor(fields, angle_context) {
            Ok(anchor) => {
                let anchor_index = anchors.len();
                anchors.push(anchor);
                anchor_origins.push(ScoreAnchorOrigin::MacroAnchor {
                    source_instruction_index,
                    target: target.clone(),
                    provenance: provenance.clone(),
                });
                record_macro_transform_anchors(
                    &mut transform_ranges,
                    &delivery.transform_stack,
                    anchor_index,
                );
                successful_anchors.insert(target.clone(), anchor_index);
            }
            Err(gaps) => {
                unavailable_anchor_targets.insert(target.clone());
                for reason in gaps {
                    diagnostics.push(ScoreLoweringDiagnostic {
                        owner: generated_owner(source_instruction_index, provenance, None),
                        disposition: diagnostic_disposition(
                            error_policy,
                            &reason,
                            ScoreOmissionUnit::MacroStructuralSubtree {
                                source_instruction_index,
                                invocation_ordinal: provenance.invocation.invocation_ordinal,
                                expansion_path: provenance.expansion_path.clone(),
                                generated_ordinal: provenance.generated_ordinal,
                            },
                            None,
                        ),
                        reason,
                    });
                }
            }
        }
    }
    let mut relation_by_to = BTreeMap::new();
    let mut anchor_relation_by_to = BTreeMap::new();
    for (delivery, excluded) in delivery_nodes.iter().zip(&excluded) {
        if *excluded {
            continue;
        }
        let node = delivery.node;
        let ExpandedMacroNode::Relation {
            kind,
            from,
            to,
            target_path_position,
            target_endpoint,
            provenance,
        } = node
        else {
            continue;
        };
        if !matches!(
            kind.as_str(),
            "along" | "cutting" | "connected" | "touching" | "not_touching" | "between"
        ) {
            continue;
        }
        if let Some(anchor_index) = successful_anchors.get(from) {
            let to_position = emit_positions.get(to).copied();
            if to_position.is_some()
                && kind == "connected"
                && target_path_position.is_none()
                && target_endpoint.is_none()
                && anchor_relation_by_to
                    .insert(to.clone(), (*anchor_index, kind.as_str()))
                    .is_none()
            {
                continue;
            }
        }
        let from_position = emit_positions.get(from).copied();
        let to_position = emit_positions.get(to).copied();
        let secondary = (kind == "between")
            .then(|| {
                from_position
                    .and_then(|from| from.checked_sub(1))
                    .map(|position| emit_nodes[position].1.generated_ordinal)
            })
            .flatten();
        let path_connected = kind == "connected" && target_path_position.is_some();
        if from_position.zip(to_position).is_some_and(|(from, to)| {
            from < to
                && (path_connected
                    || (to == from + 1
                        && (kind != "between" || secondary.is_some())
                        && delivery_nodes[emit_nodes[if kind == "between" {
                            from.saturating_sub(1)
                        } else {
                            from
                        }]
                        .2 + 1..emit_nodes[to].2]
                            .iter()
                            .all(|node| !matches!(node.node, ExpandedMacroNode::Anchor { .. }))))
        }) && relation_by_to
            .insert(
                to.clone(),
                (
                    from.clone(),
                    kind.as_str(),
                    secondary,
                    target_path_position.clone(),
                    *target_endpoint,
                ),
            )
            .is_none()
        {
            continue;
        }
        let reason = ScoreFieldGap::UnsupportedMacroRelation;
        let target_provenance = to_position.map(|position| emit_nodes[position].1);
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: generated_owner(
                source_instruction_index,
                target_provenance.unwrap_or(provenance),
                None,
            ),
            disposition: relation_diagnostic_disposition(),
            reason,
        });
    }
    let mut successful_bindings: BTreeMap<GeneratedTargetId, usize> = BTreeMap::new();
    let mut successful_emits = BTreeMap::new();

    for (delivery, excluded) in delivery_nodes.iter().zip(&excluded) {
        let node = delivery.node;
        if *excluded {
            continue;
        }
        let ExpandedMacroNode::Emit {
            binding,
            fields,
            provenance,
        } = node
        else {
            if let ExpandedMacroNode::Anchor { target, .. } = node
                && successful_anchors.contains_key(target)
            {
                // Anchors were resolved before Emits for reference lookup, but
                // their empty drawable range belongs at this source-body cursor.
                let cursor = objects
                    .as_ref()
                    .map_or(instructions.len(), |objects| objects.len());
                for scope in &delivery.transform_stack {
                    if let Some(range) =
                        transform_ranges.get_mut(&scope.provenance.generated_ordinal)
                    {
                        range.record_cursor(cursor);
                    }
                }
            }
            if matches!(node, ExpandedMacroNode::Anchor { .. })
                || matches!(node, ExpandedMacroNode::Relation { kind, .. } if matches!(kind.as_str(), "along" | "cutting" | "connected" | "touching" | "not_touching" | "between"))
            {
                continue;
            }
            let provenance = node.provenance();
            let reason = ScoreFieldGap::UnsupportedMacroStructure;
            diagnostics.push(ScoreLoweringDiagnostic {
                owner: generated_owner(source_instruction_index, provenance, None),
                disposition: diagnostic_disposition(
                    error_policy,
                    &reason,
                    ScoreOmissionUnit::MacroStructuralSubtree {
                        source_instruction_index,
                        invocation_ordinal: provenance.invocation.invocation_ordinal,
                        expansion_path: provenance.expansion_path.clone(),
                        generated_ordinal: provenance.generated_ordinal,
                    },
                    None,
                ),
                reason,
            });
            continue;
        };
        let mut relation_dependency = binding
            .as_ref()
            .and_then(|binding| relation_by_to.get(binding));
        let anchor_relation_dependency = binding
            .as_ref()
            .and_then(|binding| anchor_relation_by_to.get(binding));
        if let Some((dependency, _, secondary, _, _)) = relation_dependency
            && (!successful_bindings.contains_key(dependency)
                || secondary.is_some_and(|ordinal| !successful_emits.contains_key(&ordinal)))
        {
            let reason = ScoreFieldGap::UnavailableMacroRelationReference;
            diagnostics.push(ScoreLoweringDiagnostic {
                owner: generated_owner(source_instruction_index, provenance, None),
                disposition: relation_diagnostic_disposition(),
                reason,
            });
            relation_dependency = None;
        }
        let mut input = match project_macro_emit(fields, &[], objects.is_some()) {
            Ok(input) => input,
            Err(emit_gaps) => {
                let recoverable = emit_gaps
                    .iter()
                    .filter_map(|gap| {
                        appearance_field_for_macro_projection_gap(gap)
                            .map(|field| (gap.clone(), field))
                    })
                    .collect::<Vec<_>>();
                let remaining = emit_gaps
                    .iter()
                    .filter(|gap| appearance_field_for_macro_projection_gap(gap).is_none())
                    .cloned()
                    .collect::<Vec<_>>();
                for (reason, field) in &recoverable {
                    diagnostics.push(ScoreLoweringDiagnostic {
                        owner: generated_owner(
                            source_instruction_index,
                            provenance,
                            macro_key_for_appearance(*field).map(str::to_owned),
                        ),
                        disposition: diagnostic_disposition(
                            error_policy,
                            reason,
                            ScoreOmissionUnit::AppearanceField { field: *field },
                            Some(default_resolution(*field, false)),
                        ),
                        reason: reason.clone(),
                    });
                }
                for reason in &remaining {
                    diagnostics.push(ScoreLoweringDiagnostic {
                        owner: generated_owner(
                            source_instruction_index,
                            provenance,
                            macro_key_for_gap(reason),
                        ),
                        disposition: diagnostic_disposition(
                            error_policy,
                            reason,
                            macro_emit_unit(source_instruction_index, provenance),
                            None,
                        ),
                        reason: reason.clone(),
                    });
                }
                if !remaining.is_empty() {
                    continue;
                }
                let omitted = recoverable
                    .iter()
                    .map(|(_, field)| *field)
                    .collect::<Vec<_>>();
                match project_macro_emit(fields, &omitted, objects.is_some()) {
                    Ok(input) => input,
                    Err(_) => unreachable!("removing only optional appearance fields is complete"),
                }
            }
        };
        input.angle_context = Some(ScoreAngleContext {
            composition_seed: view.composition_seed(),
            original_pre_expansion_digest: view.original_pre_expansion_digest(),
            original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
            occurrence: ScoreAngleOccurrence::MacroEmit {
                macro_semantic_ordinal: view
                    .macro_semantic_ordinal(provenance.invocation.invocation_ordinal)
                    .expect("verified Stage 1.5 view preserves every Macro semantic ordinal"),
                expansion_path: &provenance.expansion_path,
                generated_ordinal: provenance.generated_ordinal,
            },
        });
        if let Some(objects) = objects.as_deref_mut() {
            let origin = ScoreInstructionOrigin::MacroEmit {
                source_instruction_index,
                binding: binding.clone(),
                provenance: provenance.clone(),
            };
            let attempt = resolve_projected_instruction(input, context, |input, context| {
                resolve_object_plan(input, context, origin.clone())
            });
            let object_index = append_plan_attempt(
                attempt,
                |reason| {
                    generated_owner(
                        source_instruction_index,
                        provenance,
                        macro_key_for_gap(reason),
                    )
                },
                macro_emit_unit(source_instruction_index, provenance),
                error_policy,
                objects,
                diagnostics,
            );
            let Some(object_index) = object_index else {
                continue;
            };
            if let Some((dependency, kind, _, target_path_position, target_endpoint)) =
                relation_dependency
            {
                let target_object_index = successful_bindings[dependency];
                let prior = &objects[target_object_index];
                let relation = checked_macro_relation(
                    kind,
                    input,
                    Some(target_object_index),
                    Some((prior.primitive(), prior.arc_form())),
                    target_path_position.clone(),
                    *target_endpoint,
                );
                match relation {
                    Ok(relation) => objects[object_index].relation = Some(plan_relation(relation)),
                    Err(reason) => {
                        diagnostics.push(ScoreLoweringDiagnostic {
                            owner: generated_owner(source_instruction_index, provenance, None),
                            disposition: relation_diagnostic_disposition(),
                            reason,
                        });
                    }
                }
            } else if let Some((target_anchor_index, kind)) = anchor_relation_dependency {
                let current = &objects[object_index];
                match checked_macro_anchor_relation(
                    kind,
                    input,
                    *target_anchor_index,
                    current.primitive(),
                    current.arc_form(),
                ) {
                    Ok(relation) => objects[object_index].relation = Some(plan_relation(relation)),
                    Err(reason) => {
                        diagnostics.push(ScoreLoweringDiagnostic {
                            owner: generated_owner(source_instruction_index, provenance, None),
                            disposition: relation_diagnostic_disposition(),
                            reason,
                        });
                    }
                }
            }
            record_macro_transform_ranges(
                &mut transform_ranges,
                &delivery.transform_stack,
                object_index,
                input.exact_position().is_some(),
            );
            successful_emits.insert(provenance.generated_ordinal, object_index);
            if let Some(binding) = binding {
                successful_bindings.insert(binding.clone(), object_index);
            }
            continue;
        }
        let attempt = lower_projected_instruction(input, context);
        for omission in attempt.appearance_omissions {
            diagnostics.push(ScoreLoweringDiagnostic {
                owner: generated_owner(
                    source_instruction_index,
                    provenance,
                    macro_key_for_appearance(omission.field).map(str::to_owned),
                ),
                disposition: diagnostic_disposition(
                    error_policy,
                    &omission.reason,
                    ScoreOmissionUnit::AppearanceField {
                        field: omission.field,
                    },
                    Some(omission.resolution),
                ),
                reason: omission.reason,
            });
        }
        for omission in attempt.instruction_field_omissions {
            diagnostics.push(ScoreLoweringDiagnostic {
                owner: generated_owner(
                    source_instruction_index,
                    provenance,
                    macro_key_for_gap(&omission.reason),
                ),
                disposition: diagnostic_disposition(
                    error_policy,
                    &omission.reason,
                    ScoreOmissionUnit::InstructionField {
                        field: omission.field,
                    },
                    None,
                ),
                reason: omission.reason,
            });
        }
        for reason in attempt.remaining_gaps {
            diagnostics.push(ScoreLoweringDiagnostic {
                owner: generated_owner(
                    source_instruction_index,
                    provenance,
                    macro_key_for_gap(&reason),
                ),
                disposition: diagnostic_disposition(
                    error_policy,
                    &reason,
                    macro_emit_unit(source_instruction_index, provenance),
                    None,
                ),
                reason,
            });
        }
        if let Some(mut score_instruction) = attempt.instruction {
            if let Some((dependency, kind, _, target_path_position, target_endpoint)) =
                relation_dependency
            {
                let target_instruction_index = successful_bindings.get(dependency).copied();
                let prior = target_instruction_index.and_then(|index| instructions.get(index));
                match checked_macro_relation(
                    kind,
                    input,
                    target_instruction_index,
                    prior.map(|instruction| (instruction.primitive, instruction.arc_form)),
                    target_path_position.clone(),
                    *target_endpoint,
                ) {
                    Ok(relation) => score_instruction.relation = Some(relation),
                    Err(reason) => {
                        diagnostics.push(ScoreLoweringDiagnostic {
                            owner: generated_owner(source_instruction_index, provenance, None),
                            disposition: relation_diagnostic_disposition(),
                            reason,
                        });
                    }
                }
            } else if let Some((target_anchor_index, kind)) = anchor_relation_dependency {
                match checked_macro_anchor_relation(
                    kind,
                    input,
                    *target_anchor_index,
                    score_instruction.primitive,
                    score_instruction.arc_form,
                ) {
                    Ok(relation) => score_instruction.relation = Some(relation),
                    Err(reason) => {
                        diagnostics.push(ScoreLoweringDiagnostic {
                            owner: generated_owner(source_instruction_index, provenance, None),
                            disposition: relation_diagnostic_disposition(),
                            reason,
                        });
                    }
                }
            }
            let score_index = instructions.len();
            instructions.push(score_instruction);
            record_macro_transform_ranges(
                &mut transform_ranges,
                &delivery.transform_stack,
                score_index,
                input.exact_position().is_some(),
            );
            successful_emits.insert(provenance.generated_ordinal, score_index);
            if let Some(binding) = binding {
                successful_bindings.insert(binding.clone(), score_index);
            }
            instruction_origins.push(ScoreInstructionOrigin::MacroEmit {
                source_instruction_index,
                binding: binding.clone(),
                provenance: provenance.clone(),
            });
        }
    }
    let mut completed_ranges = transform_ranges
        .into_values()
        .filter(|range| range.end > range.start || !range.anchor_indices.is_empty())
        .collect::<Vec<_>>();
    completed_ranges.sort_by(|left, right| {
        let left_path = &left.scope.expansion_path;
        let right_path = &right.scope.expansion_path;
        if left_path.len() < right_path.len() && right_path.starts_with(left_path) {
            std::cmp::Ordering::Greater
        } else if right_path.len() < left_path.len() && left_path.starts_with(right_path) {
            std::cmp::Ordering::Less
        } else {
            left_path.cmp(right_path)
        }
    });
    if let Some(groups) = transform_groups {
        groups.extend(
            completed_ranges
                .into_iter()
                .map(|range| TransformGroupPlan {
                    start: range.start,
                    end: range.end,
                    rotation_degrees: range.rotation_degrees,
                    scale_x: range.scale_x,
                    scale_y: range.scale_y,
                    translate_x: range.translate_x,
                    translate_y: range.translate_y,
                    fixed_position_indices: range.fixed_position_indices,
                    anchor_indices: range.anchor_indices,
                    provenance: range.scope,
                }),
        );
    } else {
        score_transform_groups.extend(completed_ranges.into_iter().map(|range| TransformGroup {
            start: range.start,
            end: range.end,
            rotation_degrees: range.rotation_degrees,
            scale_x: range.scale_x,
            scale_y: range.scale_y,
            translate_x: range.translate_x,
            translate_y: range.translate_y,
            fixed_position_indices: range.fixed_position_indices,
            anchor_indices: range.anchor_indices,
        }));
    }
}

/// Lower a plugin body once in local box coordinates. Caller placement and
/// geometry belong to the square; only unbound appearance is diagnosed here.
fn lower_object_plugin_template(
    view: VerifiedStage15EffectiveView<'_>,
    source_instruction_index: usize,
    instruction: &SemanticInstruction,
    head: &SemanticMacroInvocationHead,
    mut context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) -> Option<(u8, u8, Box<Score>)> {
    let (width, height) = head.object_aspect?;
    context.canvas_format.width_units = u32::from(width);
    context.canvas_format.height_units = u32::from(height);
    // Explicit width and height may override the definition's aspect. Lower
    // offsets (line ends, arc centers, rectangle corners) in that same box;
    // otherwise their normalized coordinates would retain the old ratio.
    if let Some(SemanticExplicitGeometry::WidthHeight { width, height }) =
        &instruction.entity.explicit_geometry
        && let Ok(w) = Rational::from_decimal(width.decimal.value)
        && let Ok(h) = Rational::from_decimal(height.decimal.value)
        && let Ok(ratio) = w.div(h)
    {
        let ratio = reduced_ratio(ratio);
        if let (Ok(w), Ok(h)) = (
            u32::try_from(ratio.numerator()),
            u32::try_from(ratio.denominator()),
        ) && w > 0
            && h > 0
        {
            context.canvas_format.width_units = w;
            context.canvas_format.height_units = h;
        } else if let (Ok(w), Ok(h)) = (w.to_f64(), h.to_f64())
            && w > 0.0
            && h > 0.0
        {
            // CanvasFormat uses a u32 ratio; keep as much precision as that
            // representation permits for longer exact decimal spellings.
            let scale = f64::from(u32::MAX) / w.max(h);
            context.canvas_format.width_units = (w * scale).round().max(1.0) as u32;
            context.canvas_format.height_units = (h * scale).round().max(1.0) as u32;
        }
    }
    context.declared_ratio = None;
    context.canvas_fit = None;
    let has_color_parameter = head.parameters.iter().any(|parameter| matches!(
        &parameter.schema, crate::ParameterSchema::SemanticRef { category, .. } if category == "color"
    ));
    let replacement = if has_color_parameter {
        None
    } else {
        exact_macro_expansion(view, head)
            .ok()
            .and_then(|expansion| expansion.primary_literal_color.as_deref())
            .and_then(|primary| {
                let caller = instruction.entity.color.as_ref()?;
                let from =
                    serde_json::from_value::<Color>(serde_json::Value::String(primary.to_owned()))
                        .ok()?;
                let to = serde_json::from_value::<Color>(serde_json::Value::String(
                    caller.identity.id.clone(),
                ))
                .ok()?;
                Some((from, to))
            })
    };
    let mut caller = instruction.clone();
    if replacement.is_some() {
        caller.entity.color = None;
    }
    caller.action = None;
    caller.position = None;
    caller.layout_direction = None;
    caller.relation = None;
    caller.fill_target = None;
    caller.sequence = None;
    caller.entity.quantity = None;
    caller.entity.relative_scale = None;
    caller.entity.explicit_geometry = None;
    caller.entity.additional_relative_scales.clear();
    caller.entity.additional_explicit_geometries.clear();
    caller.entity.additional_width_extents.clear();
    caller.entity.numeric_position = None;
    caller.entity.numeric_range = None;
    caller.entity.numeric_segment = None;
    caller.entity.angle = None;
    caller.entity.numeric_angle = None;
    caller.entity.shape_constraint = None;
    caller.entity.proportion = Default::default();
    caller.entity.fade = None;
    let mut instructions = Vec::new();
    let mut anchors = Vec::new();
    let mut anchor_origins = Vec::new();
    let mut instruction_origins = Vec::new();
    let mut transform_groups = Vec::new();
    let mut objects = Vec::new();
    let mut planned_transforms = Vec::new();
    lower_macro_instruction(
        view,
        source_instruction_index,
        &caller,
        head,
        None,
        context,
        error_policy,
        &mut instructions,
        &mut anchors,
        &mut anchor_origins,
        &mut instruction_origins,
        diagnostics,
        Some(&mut objects),
        Some(&mut planned_transforms),
        &mut transform_groups,
    );
    let repetitions = if objects.is_empty() && anchors.is_empty() {
        Vec::new()
    } else {
        vec![PlacementMemberPlan {
            source_instruction_index,
            source_instruction_indices: vec![source_instruction_index],
            member: inku_score::PlacementMember {
                start: 0,
                end: objects.len(),
                anchor_indices: (0..anchors.len()).collect(),
                transform_group_indices: (0..planned_transforms.len()).collect(),
                symbolic: None,
            },
            kind: PlacementMemberKind::Macro,
            source_count: 1,
            count_was_omitted: true,
        }]
    };
    let plan = crate::CompositionPlanResult {
        view,
        context,
        policy_digest: String::new(),
        error_policy,
        outcome: crate::CompositionPlanOutcome::Ready,
        objects,
        anchors,
        anchor_origins,
        transform_groups: planned_transforms,
        placement_groups: Vec::new(),
        fill_groups: Vec::new(),
        standalone_macro_repetitions: repetitions,
        mirror_relations: Vec::new(),
        ground: None,
        diagnostics: Vec::new(),
    };
    // The containing work's policy accounts the body multiplied by its box
    // count. This local policy is used only after that outer admission to
    // replay the body's recipes; its maximum remains exactly representable by
    // JSON consumers that use IEEE-754 numbers.
    const LOCAL_POLICY_MAX: u64 = (1_u64 << 53) - 1;
    let maximum = inku_score::ResourceDemand {
        logical_objects: LOCAL_POLICY_MAX,
        primitive_marks: LOCAL_POLICY_MAX,
        object_templates: LOCAL_POLICY_MAX,
        maximum_per_template_primitive_marks: LOCAL_POLICY_MAX,
        maximum_resolved_count: LOCAL_POLICY_MAX,
        template_nodes: LOCAL_POLICY_MAX,
        anchor_instances: LOCAL_POLICY_MAX,
        transform_instances: LOCAL_POLICY_MAX,
        placement_instances: LOCAL_POLICY_MAX,
        fill_instances: LOCAL_POLICY_MAX,
    };
    let budget = inku_score::ResourceBudget { maximum };
    let selected = crate::select_composition_plan_resources(
        &plan,
        inku_score::HardResourcePolicy {
            identity: "inku.object-template.v1".into(),
            budget,
        },
        inku_score::OperationalResourceBudget(budget),
    );
    let body = selected
        .ok()
        .and_then(|selected| crate::materialize_selected_composition(&selected).ok())
        .map(|materialized| materialized.score);
    let Some(mut body) = body else {
        let reason = ScoreFieldGap::UnsupportedMacroStructure;
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: macro_invocation_owner(source_instruction_index, head, None),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                macro_invocation_unit(source_instruction_index, head),
                None,
            ),
            reason,
        });
        return None;
    };
    if let Some((from, to)) = replacement {
        for mark in &mut body.instructions {
            if mark.color == from {
                mark.color = to;
            }
        }
    }
    Some((width, height, Box::new(body)))
}

fn exact_macro_expansion<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    head: &SemanticMacroInvocationHead,
) -> Result<&'a ExpandedMacroInvocation, ScoreFieldGap> {
    let mut matches = view
        .original_expanded_invocations()
        .iter()
        .filter(|invocation| {
            invocation.provenance.invocation_ordinal == head.provenance.ordinal
                && invocation.provenance.source_span == head.provenance.source.span
                && invocation.provenance.definition_qualified_name == head.qualified_name
                && invocation.provenance.definition_version == head.definition_version
                && invocation.provenance.definition_full_digest == head.definition_digest
        });
    let Some(expansion) = matches.next() else {
        return Err(ScoreFieldGap::MissingMacroExpansionOwner {
            invocation_ordinal: head.provenance.ordinal,
        });
    };
    if matches.next().is_some() {
        return Err(ScoreFieldGap::DuplicateMacroExpansionOwner {
            invocation_ordinal: head.provenance.ordinal,
        });
    }
    Ok(expansion)
}

fn append_macro_caller_diagnostics(
    source_instruction_index: usize,
    instruction: &SemanticInstruction,
    head: &SemanticMacroInvocationHead,
    group_count: Option<u64>,
    planning: bool,
    error_policy: ScoreErrorPolicy,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) -> bool {
    let mut invalid = false;
    match group_count.or_else(|| {
        instruction
            .entity
            .quantity
            .as_ref()
            .map(|value| value.value)
    }) {
        None | Some(1) => {}
        Some(value) if planning && (1..=u64::from(u32::MAX)).contains(&value) => {}
        Some(0) => {
            invalid = true;
            append_macro_invocation_diagnostic(
                source_instruction_index,
                head,
                ScoreFieldGap::ExactCountZero { value: 0 },
                error_policy,
                diagnostics,
            );
        }
        Some(value) if value <= u64::from(u32::MAX) => {
            invalid = true;
            append_macro_invocation_diagnostic(
                source_instruction_index,
                head,
                ScoreFieldGap::RepeatedCountUnsupported {
                    value: value as u32,
                },
                error_policy,
                diagnostics,
            );
        }
        Some(value) => {
            invalid = true;
            append_macro_invocation_diagnostic(
                source_instruction_index,
                head,
                ScoreFieldGap::ExactCountExceedsScoreRange { value },
                error_policy,
                diagnostics,
            );
        }
    }
    for (field, present) in [
        (
            ScoreAppearanceField::Color,
            instruction.entity.color.is_some(),
        ),
        (
            ScoreAppearanceField::Touch,
            instruction.entity.touch.is_some(),
        ),
        (
            ScoreAppearanceField::Continuity,
            instruction.entity.continuity.is_some(),
        ),
        (
            ScoreAppearanceField::SurfaceQuality,
            instruction.entity.surface.quality.is_some(),
        ),
        (
            ScoreAppearanceField::SurfaceIntensity,
            instruction.entity.surface.intensity.is_some(),
        ),
        (
            ScoreAppearanceField::SurfaceFineness,
            instruction.entity.surface.fineness.is_some(),
        ),
        (
            ScoreAppearanceField::SurfaceDensity,
            instruction.entity.surface.density.is_some(),
        ),
        (
            ScoreAppearanceField::SurfaceUnderlayer,
            instruction.entity.surface.underlayer.is_some(),
        ),
        (
            ScoreAppearanceField::Process,
            instruction.entity.surface.process.is_some(),
        ),
    ] {
        if !present {
            continue;
        }
        let reason = ScoreFieldGap::UnboundMacroCallerMeaning;
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: macro_caller_owner(source_instruction_index, instruction, head, field),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                ScoreOmissionUnit::AppearanceField { field },
                Some(ScoreAppearanceResolution::PreserveGeneratedValue),
            ),
            reason,
        });
    }
    if instruction.action.is_some() {
        let reason = ScoreFieldGap::UnboundMacroCallerMeaning;
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: macro_caller_field_owner(
                source_instruction_index,
                instruction,
                head,
                ScoreMacroCallerField::Action,
            ),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                macro_caller_field_unit(
                    source_instruction_index,
                    head,
                    ScoreMacroCallerField::Action,
                ),
                None,
            ),
            reason,
        });
    }
    let entity = &instruction.entity;
    let fields = [
        (
            ScoreMacroCallerField::Thinness,
            entity.thinness.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::RelativeScale,
            entity.relative_scale.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::ExplicitGeometry,
            entity.explicit_geometry.as_ref().map(|v| v.source().span),
        ),
        (
            ScoreMacroCallerField::NumericPosition,
            entity
                .numeric_position
                .as_ref()
                .map(|v| v.x.keyword_provenance.span),
        ),
        (
            ScoreMacroCallerField::NumericRange,
            entity.numeric_range.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::NumericSegment,
            entity.numeric_segment.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::Angle,
            entity.angle.as_ref().map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::NumericAngle,
            entity.numeric_angle.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::Fade,
            entity.fade.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::FluctuationAmplitude,
            entity
                .fluctuation
                .amplitude
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::FluctuationFrequency,
            entity
                .fluctuation
                .frequency
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::FluctuationQuality,
            entity
                .fluctuation
                .quality
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::FluctuationSpread,
            entity
                .fluctuation
                .spread
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::ShapeConstraint,
            entity.shape_constraint.as_ref().map(|v| v.provenance.span),
        ),
        (
            ScoreMacroCallerField::Aspect,
            entity
                .proportion
                .aspect
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::WidthExtent,
            entity
                .proportion
                .width_extent
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::ArcForm,
            entity
                .proportion
                .arc_form
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::LayoutDirection,
            instruction
                .layout_direction
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
        (
            ScoreMacroCallerField::Position,
            instruction
                .position
                .as_ref()
                .map(|v| v.provenance.source.span),
        ),
    ];
    for (field, span) in fields {
        let Some(span) = span else { continue };
        let reason = ScoreFieldGap::UnboundMacroCallerMeaning;
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: ScoreDiagnosticOwner::MacroInvocation {
                source_instruction_index,
                invocation_ordinal: head.provenance.ordinal,
                field: None,
                spans: vec![span],
            },
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                macro_caller_field_unit(source_instruction_index, head, field),
                None,
            ),
            reason,
        });
    }
    invalid
}

/// Whether a mirror takes this instruction's body as its target: a mirror
/// relation on the next instruction, or on the group that starts there.
fn mirror_takes_body_of(document: &crate::SemanticDocumentAst, projected_index: usize) -> bool {
    let mirrored = |relation: Option<&SemanticRelation>| {
        relation.is_some_and(|relation| relation.kind == SemanticRelationKind::Mirrored)
    };
    let next = projected_index + 1;
    document
        .instructions
        .get(next)
        .is_some_and(|instruction| mirrored(instruction.relation.as_ref()))
        || document.group_predicates.iter().any(|predicate| {
            mirrored(predicate.relation.as_ref())
                && document
                    .coordinated_head_groups
                    .get(predicate.group_index)
                    .and_then(|group| group.member_instruction_indices.first())
                    == Some(&next)
        })
}

const MACRO_SCORE_FIELD_KEYS: [&str; 32] = [
    "radius",
    "diameter",
    "length",
    "side",
    "width",
    "height",
    "chord",
    "sagitta",
    "position_x",
    "position_y",
    "proportion_width_extent",
    "proportion_arc_form",
    "proportion_aspect",
    "shape_form",
    "sides",
    "layout_direction",
    "shape",
    "movement",
    "place",
    "color",
    "touch",
    "continuity",
    "surface",
    "surface_intensity",
    "count",
    "angle",
    "thinness",
    "relative_scale",
    "fluctuation_amplitude",
    "fluctuation_frequency",
    "fluctuation_quality",
    "ink_spread",
];

fn project_macro_emit<'a>(
    fields: &'a BTreeMap<String, ExpandedMacroValue>,
    omitted_appearance: &[ScoreAppearanceField],
    planning: bool,
) -> Result<ScoreLoweringInput<'a>, Vec<ScoreFieldGap>> {
    let mut gaps = fields
        .keys()
        .filter(|key| !MACRO_SCORE_FIELD_KEYS.contains(&key.as_str()))
        .map(|key| ScoreFieldGap::UnknownMacroEmitField { key: key.clone() })
        .collect::<Vec<_>>();
    let primitive = macro_semantic_field(fields, "shape", "shape", true, &mut gaps);
    let proportion_aspect =
        macro_semantic_field(fields, "proportion_aspect", "ratio", false, &mut gaps);
    let proportion_width_extent =
        macro_semantic_field(fields, "proportion_width_extent", "ratio", false, &mut gaps);
    let proportion_arc_form =
        macro_semantic_field(fields, "proportion_arc_form", "ratio", false, &mut gaps);
    let form = macro_semantic_field(fields, "shape_form", "shape_form", false, &mut gaps);
    if let Some(form) = form
        && form.id != "regular"
    {
        gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
            key: "shape_form".to_owned(),
            category: form.category.to_owned(),
            id: form.id.to_owned(),
        });
    }
    let sides = match fields.get("sides") {
        None => None,
        Some(ExpandedMacroValue::Integer(value)) if (5..=8).contains(value) => Some(*value as u64),
        Some(ExpandedMacroValue::Integer(value)) => {
            gaps.push(ScoreFieldGap::MacroEmitIntegerOutOfRange {
                key: "sides".to_owned(),
                value: *value,
            });
            None
        }
        Some(_) => {
            gaps.push(ScoreFieldGap::MacroEmitFieldTypeMismatch {
                key: "sides".to_owned(),
            });
            None
        }
    };
    let shape_constraint = (form.is_some() || sides.is_some()).then_some(crate::ShapeConstraint {
        regular: form.is_some() || sides.is_some(),
        sides,
    });
    let action = macro_semantic_field(fields, "movement", "movement", true, &mut gaps);
    let place = macro_semantic_field(fields, "place", "place", false, &mut gaps);
    use crate::geometry::{ExactGeometry as G, ExactPosition};
    let radius = macro_exact_field(fields, "radius", &mut gaps);
    let diameter = macro_exact_field(fields, "diameter", &mut gaps);
    let length = macro_exact_field(fields, "length", &mut gaps);
    let side = macro_exact_field(fields, "side", &mut gaps);
    let size = macro_exact_pair(fields, "width", "height", &mut gaps);
    let arc = macro_exact_pair(fields, "chord", "sagitta", &mut gaps);
    let generated_position = macro_exact_pair(fields, "position_x", "position_y", &mut gaps)
        .map(|(x, y)| ExactPosition { x, y });
    let generated_geometries = [
        radius.map(G::Radius),
        diameter.map(G::Diameter),
        length.map(G::Length),
        side.map(G::Side),
        size.map(|(width, height)| G::WidthHeight { width, height }),
        arc.map(|(chord, sagitta)| G::ChordSagitta { chord, sagitta }),
    ];
    let color = (!omitted_appearance.contains(&ScoreAppearanceField::Color))
        .then(|| macro_semantic_field(fields, "color", "color", false, &mut gaps))
        .flatten();
    let touch = (!omitted_appearance.contains(&ScoreAppearanceField::Touch))
        .then(|| macro_semantic_field(fields, "touch", "touch", false, &mut gaps))
        .flatten();
    let continuity = (!omitted_appearance.contains(&ScoreAppearanceField::Continuity))
        .then(|| macro_semantic_field(fields, "continuity", "continuity", false, &mut gaps))
        .flatten();
    let surface = (!omitted_appearance.contains(&ScoreAppearanceField::SurfaceQuality))
        .then(|| macro_semantic_field(fields, "surface", "surface", false, &mut gaps))
        .flatten();
    let surface_intensity = (!omitted_appearance.contains(&ScoreAppearanceField::SurfaceIntensity))
        .then(|| macro_semantic_field(fields, "surface_intensity", "handling", false, &mut gaps))
        .flatten();
    let angle = macro_semantic_field(fields, "angle", "angle", false, &mut gaps);
    let layout_direction =
        macro_semantic_field(fields, "layout_direction", "angle", false, &mut gaps);
    let ink_spread = macro_semantic_field(fields, "ink_spread", "variation", false, &mut gaps);
    let fluctuation = [
        "fluctuation_amplitude",
        "fluctuation_frequency",
        "fluctuation_quality",
    ]
    .map(|key| {
        let value = macro_semantic_field(fields, key, "variation", false, &mut gaps);
        if let Some(identity) = value
            && !crate::fluctuation::matches_dimension(
                identity.category,
                identity.id,
                crate::fluctuation::FluctuationDimension::from_field(key),
            )
        {
            gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
                key: key.to_owned(),
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
        }
        value
    });
    let thinness = macro_semantic_field(fields, "thinness", "thinness", false, &mut gaps);
    let relative_scale =
        macro_semantic_field(fields, "relative_scale", "relative_scale", false, &mut gaps);
    let count = match fields.get("count") {
        None => None,
        Some(ExpandedMacroValue::Integer(value)) if *value >= 0 => Some(*value as u64),
        Some(ExpandedMacroValue::Integer(value)) => {
            gaps.push(ScoreFieldGap::MacroEmitIntegerOutOfRange {
                key: "count".to_owned(),
                value: *value,
            });
            None
        }
        Some(_) => {
            gaps.push(ScoreFieldGap::MacroEmitFieldTypeMismatch {
                key: "count".to_owned(),
            });
            None
        }
    };

    if let Some(identity) = primitive
        && !matches!(
            identity.id,
            "line"
                | "circle"
                | "ellipse"
                | "cloudform"
                | "square"
                | "triangle"
                | "polygon"
                | "arc"
                | "point"
        )
    {
        gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
            key: "shape".to_owned(),
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    if let Some(identity) = action
        && identity.id != "place"
        && identity.id != "draw"
        && identity.id != "fill"
        && !(planning && matches!(identity.id, "line_up" | "scatter" | "tile" | "fill"))
    {
        gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
            key: "movement".to_owned(),
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    if let Some(identity) = place
        && !crate::geometry::supports_named_position(identity.id)
    {
        gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
            key: "place".to_owned(),
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    if let Some(identity) = thinness
        && !matches!(identity.id, "fine" | "extra_fine" | "thick" | "extra_thick")
    {
        gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
            key: "thinness".to_owned(),
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    if let Some(identity) = relative_scale
        && CoreModifierValue::from_semantic_ref(identity.category, identity.id).is_none()
    {
        gaps.push(ScoreFieldGap::UnsupportedMacroEmitIdentity {
            key: "relative_scale".to_owned(),
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    if !gaps.is_empty() {
        return Err(gaps);
    }

    Ok(ScoreLoweringInput {
        fill_target: None,
        group_region: None,
        generated_position,
        generated_geometries,
        proportion_width_extent,
        proportion_arc_form,
        additional_relative_scales: &[],
        additional_explicit_geometries: &[],
        additional_width_extents: &[],
        shape_constraint,
        proportion_aspect,
        primitive: primitive.expect("required macro shape field checked"),
        object_aspect: None,
        count,
        color,
        color_cycle: &[],
        touch,
        continuity,
        surface,
        surface_intensity,
        // A Macro emits no fineness or underlayer (DDL 24).
        surface_fineness: None,
        surface_density: None,
        surface_underlayer: None,
        // Nor a process (Score 0.25.0).
        surface_process: None,
        thinness: thinness.map(|identity| match identity.id {
            "fine" => CoreModifierValue::Fine,
            "extra_fine" => CoreModifierValue::ExtraFine,
            "thick" => CoreModifierValue::Thick,
            "extra_thick" => CoreModifierValue::ExtraThick,
            _ => unreachable!("unsupported thinness identity checked"),
        }),
        action,
        numeric_position: None,
        numeric_range: None,
        stroke_width: None,
        follow_path: false,
        numeric_segment: None,
        has_named_position: place.is_some(),
        named_position: place,
        explicit_geometry: None,
        relative_scale: relative_scale.and_then(|identity| {
            CoreModifierValue::from_semantic_ref(identity.category, identity.id)
        }),
        angle,
        numeric_angle: None,
        fade: None,
        color_shift: false,
        angle_context: None,
        layout_direction,
        fluctuation,
        ink_spread,
        has_unsupported_meaning: false,
    })
}

fn project_macro_anchor(
    fields: &BTreeMap<String, ExpandedMacroValue>,
    context: ScoreAngleContext<'_>,
) -> Result<AnchorPoint, Vec<ScoreFieldGap>> {
    if fields.is_empty() {
        return Err(vec![ScoreFieldGap::UnsupportedMacroStructure]);
    }
    let mut gaps = fields
        .keys()
        .filter(|key| !matches!(key.as_str(), "place" | "position_x" | "position_y"))
        .map(|key| ScoreFieldGap::UnknownMacroEmitField { key: key.clone() })
        .collect::<Vec<_>>();
    let place = macro_semantic_field(fields, "place", "place", false, &mut gaps);
    let numeric = macro_exact_pair(fields, "position_x", "position_y", &mut gaps);
    if place.is_some() == numeric.is_some() {
        gaps.push(ScoreFieldGap::NamedAndNumericPositionConflict);
    }
    if !gaps.is_empty() {
        return Err(gaps);
    }
    if let Some((x, y)) = numeric {
        let x = Rational::from_decimal(x).map_err(|gap| vec![gap])?;
        let y = Rational::from_decimal(y).map_err(|gap| vec![gap])?;
        if !x.in_unit_interval() || !y.in_unit_interval() {
            return Err(vec![ScoreFieldGap::PositionOutOfRange]);
        }
        return Ok(AnchorPoint {
            position: Some(Point::new(
                x.to_f64().map_err(|gap| vec![gap])?,
                y.to_f64().map_err(|gap| vec![gap])?,
            )),
            at: None,
        });
    }
    let place = place.expect("one explicit Anchor position was checked");
    // An Anchor is a point, so its center is the exact canvas center rather
    // than the center region a drawn shape is placed in.
    let region = if place.id == "center" {
        [0.5, 0.5, 0.5, 0.5]
    } else {
        named_region_bounds(place.id, context)
            .ok_or_else(|| vec![ScoreFieldGap::UnsupportedNamedPosition])?
    };
    Ok(AnchorPoint {
        position: None,
        at: Some(AtRegion { region }),
    })
}

fn macro_exact_field(
    fields: &BTreeMap<String, ExpandedMacroValue>,
    key: &str,
    gaps: &mut Vec<ScoreFieldGap>,
) -> Option<ExactDecimal> {
    match fields.get(key) {
        None => None,
        Some(ExpandedMacroValue::ExactDecimal(value)) => Some(*value),
        Some(_) => {
            gaps.push(ScoreFieldGap::MacroEmitFieldTypeMismatch {
                key: key.to_owned(),
            });
            None
        }
    }
}

fn macro_exact_pair(
    fields: &BTreeMap<String, ExpandedMacroValue>,
    first: &str,
    second: &str,
    gaps: &mut Vec<ScoreFieldGap>,
) -> Option<(ExactDecimal, ExactDecimal)> {
    let a = macro_exact_field(fields, first, gaps);
    let b = macro_exact_field(fields, second, gaps);
    if fields.contains_key(first) != fields.contains_key(second) {
        gaps.push(ScoreFieldGap::MissingMacroEmitField {
            key: if fields.contains_key(first) {
                second
            } else {
                first
            }
            .to_owned(),
        });
    }
    a.zip(b)
}

fn macro_semantic_field<'a>(
    fields: &'a BTreeMap<String, ExpandedMacroValue>,
    key: &str,
    expected_category: &str,
    required: bool,
    gaps: &mut Vec<ScoreFieldGap>,
) -> Option<SemanticInputIdentity<'a>> {
    let Some(value) = fields.get(key) else {
        if required {
            gaps.push(ScoreFieldGap::MissingMacroEmitField {
                key: key.to_owned(),
            });
        }
        return None;
    };
    let ExpandedMacroValue::SemanticRef { category, id } = value else {
        gaps.push(ScoreFieldGap::MacroEmitFieldTypeMismatch {
            key: key.to_owned(),
        });
        return None;
    };
    if category != expected_category {
        gaps.push(ScoreFieldGap::MacroEmitFieldCategoryMismatch {
            key: key.to_owned(),
            expected: expected_category.to_owned(),
            actual: category.clone(),
        });
        return None;
    }
    Some(SemanticInputIdentity { category, id })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreLoweringContextError {
    UnknownCanvasFormat,
    ResolvedPaletteRoleMismatch,
    InvalidResolvedPaletteLightness,
}

/// Candidate evidence plus the selected policy, diagnostics, and actual Score outcome.
#[derive(Clone, Debug)]
pub struct ExplicitScoreLoweringResult<'a> {
    candidate: ScoreLoweringCandidate<'a>,
    context: ScoreLoweringContext,
    policy_digest: String,
    resolved_ground: Option<CanvasGroundSpec>,
    error_policy: ScoreErrorPolicy,
    outcome: ScoreLoweringOutcome,
    score: Option<Score>,
    anchors: Vec<AnchorPoint>,
    anchor_origins: Vec<ScoreAnchorOrigin>,
    instruction_origins: Vec<ScoreInstructionOrigin>,
    gaps: Vec<ScoreFieldGap>,
    diagnostics: Vec<ScoreLoweringDiagnostic>,
    placement_groups: Vec<PlacementGroupPlan>,
    fill_groups: Vec<FillGroupPlan>,
    standalone_macro_repetitions: Vec<PlacementMemberPlan>,
    mirror_relations: Vec<MirrorRelationPlan>,
}

impl<'a> ExplicitScoreLoweringResult<'a> {
    pub const fn schema_id(&self) -> &'static str {
        EXPLICIT_SCORE_LOWERING_SCHEMA_ID
    }

    pub const fn candidate(&self) -> &ScoreLoweringCandidate<'a> {
        &self.candidate
    }

    pub const fn context(&self) -> ScoreLoweringContext {
        self.context
    }

    pub const fn policy_id(&self) -> &'static str {
        GEOMETRY_RESOLUTION_POLICY_ID
    }

    pub fn policy_digest(&self) -> &str {
        &self.policy_digest
    }

    pub const fn error_policy(&self) -> ScoreErrorPolicy {
        self.error_policy
    }

    pub const fn outcome(&self) -> ScoreLoweringOutcome {
        self.outcome
    }

    pub const fn score(&self) -> Option<&Score> {
        self.score.as_ref()
    }

    pub fn instruction_origins(&self) -> &[ScoreInstructionOrigin] {
        &self.instruction_origins
    }

    pub fn anchors(&self) -> &[AnchorPoint] {
        &self.anchors
    }

    pub fn anchor_origins(&self) -> &[ScoreAnchorOrigin] {
        &self.anchor_origins
    }

    pub fn gaps(&self) -> &[ScoreFieldGap] {
        &self.gaps
    }

    pub fn diagnostics(&self) -> &[ScoreLoweringDiagnostic] {
        &self.diagnostics
    }
}

/// Exact source or generated owner for one instruction in a successful Score.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoreInstructionOrigin {
    SourceInstruction {
        instruction_index: usize,
    },
    MacroEmit {
        source_instruction_index: usize,
        binding: Option<GeneratedTargetId>,
        provenance: GeneratedNodeProvenance,
    },
}

/// Exact generated owner for one non-drawing Anchor in a successful Score.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoreAnchorOrigin {
    MacroAnchor {
        source_instruction_index: usize,
        target: GeneratedTargetId,
        provenance: GeneratedNodeProvenance,
    },
}

/// Score fields owned by one source instruction; all other Score fields remain absent.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreInstructionFieldCandidate {
    source_instruction_index: usize,
    primitive: Option<Primitive>,
    exact_count: Option<ExactCountFieldCandidate>,
    relative_scale: Option<CoreModifierValue>,
    gaps: Vec<ScoreFieldGap>,
}

impl ScoreInstructionFieldCandidate {
    pub const fn source_instruction_index(&self) -> usize {
        self.source_instruction_index
    }

    pub const fn primitive(&self) -> Option<Primitive> {
        self.primitive
    }

    pub const fn exact_count(&self) -> Option<ExactCountFieldCandidate> {
        self.exact_count
    }

    pub const fn relative_scale(&self) -> Option<CoreModifierValue> {
        self.relative_scale
    }

    pub fn gaps(&self) -> &[ScoreFieldGap] {
        &self.gaps
    }
}

/// Non-serializable candidate that keeps the verified view intact.
#[derive(Clone, Debug)]
pub struct ScoreLoweringCandidate<'a> {
    verified_effective_view: VerifiedStage15EffectiveView<'a>,
    instructions: Vec<ScoreInstructionFieldCandidate>,
}

impl<'a> ScoreLoweringCandidate<'a> {
    pub const fn schema_id(&self) -> &'static str {
        SCORE_FIELD_CANDIDATE_SCHEMA_ID
    }

    pub const fn verified_effective_view(&self) -> VerifiedStage15EffectiveView<'a> {
        self.verified_effective_view
    }

    pub fn instructions(&self) -> &[ScoreInstructionFieldCandidate] {
        &self.instructions
    }
}

/// Lower only primitive, exact count, and authoritatively explicit-small fields.
pub fn lower_verified_stage15_view<'a>(
    view: VerifiedStage15EffectiveView<'a>,
) -> ScoreLoweringCandidate<'a> {
    let instructions = view
        .original_semantic_document()
        .instructions
        .iter()
        .enumerate()
        .map(|(projected_index, instruction)| {
            let instruction_index = view
                .source_instruction_index(projected_index)
                .expect("verified Stage 1.5 view maps every projected instruction");
            lower_source_instruction(instruction_index, instruction)
        })
        .collect();
    ScoreLoweringCandidate {
        verified_effective_view: view,
        instructions,
    }
}

/// Lower with the default recoverable-error policy.
pub fn lower_verified_stage15_score<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    context: ScoreLoweringContext,
) -> ExplicitScoreLoweringResult<'a> {
    lower_verified_stage15_score_with_policy(view, context, ScoreErrorPolicy::default())
}

/// Lower with an explicit shared policy for ordinary instructions and macro expansions.
///
/// The legacy `Stop` value remains accepted, but recoverable failures retain
/// every independently drawable unit.
pub fn lower_verified_stage15_score_with_policy<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
) -> ExplicitScoreLoweringResult<'a> {
    lower_verified_stage15_shared(view, context, error_policy, None, None)
}

pub(crate) fn resolve_composition_plan<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
) -> CompositionPlanResult<'a> {
    let mut objects = Vec::new();
    let mut transform_groups = Vec::new();
    let result = lower_verified_stage15_shared(
        view,
        context,
        error_policy,
        Some(&mut objects),
        Some(&mut transform_groups),
    );
    let outcome = match result.outcome {
        ScoreLoweringOutcome::Stopped => CompositionPlanOutcome::Stopped,
        _ if !has_resolved_drawable_content(
            objects.len() + result.anchors.len(),
            result.resolved_ground.as_ref(),
            view.original_semantic_document().background.is_some(),
        ) =>
        {
            CompositionPlanOutcome::Stopped
        }
        ScoreLoweringOutcome::Complete => CompositionPlanOutcome::Ready,
        ScoreLoweringOutcome::CompleteWithOmissions => CompositionPlanOutcome::ReadyWithOmissions,
    };
    if outcome == CompositionPlanOutcome::Stopped {
        objects.clear();
        transform_groups.clear();
    }
    CompositionPlanResult {
        view,
        context: result.context,
        error_policy,
        policy_digest: result.policy_digest,
        outcome,
        objects,
        anchors: result.anchors,
        anchor_origins: result.anchor_origins,
        transform_groups,
        placement_groups: result.placement_groups,
        fill_groups: result.fill_groups,
        standalone_macro_repetitions: result.standalone_macro_repetitions,
        mirror_relations: result.mirror_relations,
        ground: result.resolved_ground,
        diagnostics: result.diagnostics,
    }
}

fn has_resolved_drawable_content(
    drawable_count: usize,
    resolved_ground: Option<&CanvasGroundSpec>,
    has_background: bool,
) -> bool {
    drawable_count != 0 || resolved_ground.is_some() || has_background
}

fn lower_verified_stage15_shared<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
    mut objects: Option<&mut Vec<ObjectPlacementPlan>>,
    mut transform_groups: Option<&mut Vec<TransformGroupPlan>>,
) -> ExplicitScoreLoweringResult<'a> {
    let candidate = lower_verified_stage15_view(view);
    let document = candidate
        .verified_effective_view()
        .original_semantic_document();
    let context = if let Some(background) = &document.background {
        let color: Color = serde_json::from_value(serde_json::Value::String(
            background.color.identity.id.clone(),
        ))
        .expect("typed background contains an accepted abstract color");
        ScoreLoweringContext {
            background: color,
            resolved_palette: context
                .resolved_palette
                .and_then(|palette| palette.select_background(color)),
            ..context
        }
    } else {
        context
    };
    let mut diagnostics = Vec::new();
    let mut score_transform_groups = Vec::new();
    let mut omitted_group_members = BTreeSet::new();
    let mut group_members = BTreeMap::new();
    let mut supported_groups = Vec::new();
    let mut supported_fill_groups = Vec::new();
    let mut standalone_fill_members = BTreeSet::new();
    let mut fill_groups = Vec::new();
    let mut fill_checkpoints = BTreeMap::new();
    let mut lowered_members = BTreeMap::new();
    let mut field_cycle_members = BTreeMap::new();
    let mut standalone_macro_repetitions = Vec::new();
    let mut supported_member_cycles = Vec::new();
    // The members whose leading range, point or two points places their group.
    let mut place_owners: BTreeSet<usize> = BTreeSet::new();
    let mut mirror_relations = Vec::new();

    let ground =
        document.ground.as_ref().and_then(|ground| {
            match canvas_ground_spec_from_identity(&ground.identity) {
                Ok(spec) => Some(spec),
                Err(reason) => {
                    diagnostics.push(ScoreLoweringDiagnostic {
                        owner: ScoreDiagnosticOwner::Ground {
                            spans: vec![ground.provenance.source.span],
                        },
                        disposition: diagnostic_disposition(
                            error_policy,
                            &reason,
                            ScoreOmissionUnit::Ground,
                            None,
                        ),
                        reason,
                    });
                    None
                }
            }
        });
    // An omitted color is told from what the canvas shows under the marks,
    // which a covering support decides (DDL engine 61).
    let context = ScoreLoweringContext {
        ground: ground.as_ref().map(|ground| ground.material),
        ..context
    }
    .with_declared_ratio(document.canvas_ratio);
    let mut predicates_by_group = BTreeMap::new();
    for predicate in &document.group_predicates {
        predicates_by_group
            .entry(predicate.group_index)
            .or_insert(predicate);
    }
    for (projected_group_index, group) in document.coordinated_head_groups.iter().enumerate() {
        let group_index = candidate
            .verified_effective_view()
            .source_group_index(projected_group_index)
            .expect("verified Stage 1.5 view maps every projected group");
        let source_member_instruction_indices = group
            .member_instruction_indices
            .iter()
            .map(|index| {
                candidate
                    .verified_effective_view()
                    .source_instruction_index(*index)
                    .expect("verified Stage 1.5 view maps every group member")
            })
            .collect::<Vec<_>>();
        let mut spans = group
            .member_instruction_indices
            .iter()
            .filter_map(|index| document.instructions.get(*index))
            .map(|instruction| instruction.entity.head.source().span)
            .collect::<Vec<_>>();
        spans.extend(group.markers.iter().map(|marker| marker.span));
        if let Some(predicate) = predicates_by_group.get(&projected_group_index) {
            let action = predicate
                .action
                .as_ref()
                .map(|action| action.identity.id.as_str());
            if action == Some("fill") {
                let allocation = resolve_fill_group(view, group, predicate, context);
                let reason = match allocation {
                    Ok(allocation) if objects.is_some() => {
                        for (&member, &count) in group
                            .member_instruction_indices
                            .iter()
                            .zip(&allocation.counts)
                        {
                            group_members.insert(member, ([0.5; 4], u64::from(count)));
                        }
                        supported_fill_groups.push((
                            FillPlanOwner::CoordinatedGroup { group_index },
                            source_member_instruction_indices,
                            allocation,
                        ));
                        continue;
                    }
                    Ok(_) => ScoreFieldGap::FillRequiresRegionMaterialization,
                    Err(reason) => reason,
                };
                omitted_group_members.extend(group.member_instruction_indices.iter().copied());
                diagnostics.push(ScoreLoweringDiagnostic {
                    owner: ScoreDiagnosticOwner::CoordinatedGroup {
                        group_index,
                        member_instruction_indices: source_member_instruction_indices.clone(),
                        spans,
                    },
                    disposition: diagnostic_disposition(
                        error_policy,
                        &reason,
                        ScoreOmissionUnit::CoordinatedGroup {
                            group_index,
                            member_instruction_indices: source_member_instruction_indices,
                        },
                        None,
                    ),
                    reason,
                });
                continue;
            }
            let counts = action.and_then(|action| {
                crate::group_quantity::coordinated_counts(
                    action,
                    &group
                        .member_instruction_indices
                        .iter()
                        .map(|&member| {
                            document.instructions[member]
                                .entity
                                .quantity
                                .as_ref()
                                .map(|quantity| quantity.value)
                        })
                        .collect::<Vec<_>>(),
                )
            });
            let layout = action.map(|action| match action {
                "line_up" => inku_score::GroupLayout::HorizontalSourceOrder,
                "scatter" => inku_score::GroupLayout::Scatter,
                "tile" => inku_score::GroupLayout::Tile,
                _ => match predicate.layout {
                    crate::GroupLayout::Overlap => inku_score::GroupLayout::Overlap,
                    crate::GroupLayout::HorizontalSourceOrder => {
                        inku_score::GroupLayout::HorizontalSourceOrder
                    }
                },
            });
            let owner = group.member_instruction_indices[0];
            if let (Some(counts), Some(layout)) = (&counts, layout)
                && let Some(action) = group_layout_action(layout)
                && let Some(spot) = group_spot(
                    &document.instructions[owner].entity,
                    action,
                    counts
                        .iter()
                        .fold(0, |total: u64, count| total.saturating_add(*count)),
                    context.canvas_format,
                )
                .transpose()
            {
                match spot {
                    Ok(spot) => {
                        for (&member, &count) in group.member_instruction_indices.iter().zip(counts)
                        {
                            group_members.insert(member, (spot.region, count));
                        }
                        place_owners.insert(owner);
                        supported_groups.push((
                            group_index,
                            source_member_instruction_indices,
                            layout,
                            GroupPlace::Spot(spot),
                        ));
                    }
                    Err(reason) => {
                        omitted_group_members
                            .extend(group.member_instruction_indices.iter().copied());
                        diagnostics.push(ScoreLoweringDiagnostic {
                            owner: ScoreDiagnosticOwner::CoordinatedGroup {
                                group_index,
                                member_instruction_indices: source_member_instruction_indices
                                    .clone(),
                                spans,
                            },
                            disposition: diagnostic_disposition(
                                error_policy,
                                &reason,
                                ScoreOmissionUnit::CoordinatedGroup {
                                    group_index,
                                    member_instruction_indices: source_member_instruction_indices,
                                },
                                None,
                            ),
                            reason,
                        });
                    }
                }
                continue;
            }
            let bounds = layout.and_then(|layout| {
                let range = document.instructions[group.member_instruction_indices[0]]
                    .entity
                    .numeric_range
                    .as_ref();
                crate::geometry::position_range(
                    match range {
                        Some(range) => crate::geometry::RangeSource::Numeric(range),
                        None => crate::geometry::RangeSource::from_named(
                            predicate
                                .position
                                .as_ref()
                                .map(|position| position.identity.id.as_str()),
                        ),
                    },
                    group_range_use(layout),
                    ScoreAngleContext {
                        composition_seed: view.composition_seed(),
                        original_pre_expansion_digest: view.original_pre_expansion_digest(),
                        original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
                        occurrence: ScoreAngleOccurrence::Direct {
                            logical_ordinal: source_member_instruction_indices[0] as u64,
                        },
                    },
                )
            });
            if let (Some(counts), Some(bounds), Some(layout)) = (counts, bounds, layout)
                && let Some(region) = group_anchor_region(layout, bounds)
            {
                for (&member, count) in group.member_instruction_indices.iter().zip(counts) {
                    group_members.insert(member, (region, count));
                }
                place_owners.insert(owner);
                supported_groups.push((
                    group_index,
                    source_member_instruction_indices,
                    layout,
                    GroupPlace::Range { region, bounds },
                ));
                continue;
            }
            spans.extend(
                predicate
                    .action
                    .iter()
                    .chain(predicate.position.iter())
                    .map(|term| term.provenance.source.span),
            );
        }
        omitted_group_members.extend(group.member_instruction_indices.iter().copied());
        let reason = ScoreFieldGap::UnsupportedCoordinatedGroup;
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: ScoreDiagnosticOwner::CoordinatedGroup {
                group_index,
                member_instruction_indices: source_member_instruction_indices.clone(),
                spans,
            },
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                ScoreOmissionUnit::CoordinatedGroup {
                    group_index,
                    member_instruction_indices: source_member_instruction_indices,
                },
                None,
            ),
            reason,
        });
    }

    for (owner_projected_index, instruction) in document.instructions.iter().enumerate() {
        let Some(sequence) = instruction.sequence.as_ref() else {
            continue;
        };
        let (members, member_count) = match sequence.kind {
            crate::SemanticSequenceKind::Color => continue,
            crate::SemanticSequenceKind::Field(_) => (
                SupportedCycleMembers::Field {
                    owner_projected_index,
                },
                sequence.items.len(),
            ),
            crate::SemanticSequenceKind::Units => (
                SupportedCycleMembers::Units(
                    sequence
                        .units
                        .iter()
                        .map(|unit| unit.member_entity_indices.clone())
                        .collect(),
                ),
                sequence.units.len(),
            ),
        };
        let Some(action_term) = instruction.action.as_ref() else {
            continue;
        };
        let action = match action_term.identity.id.as_str() {
            "place" => PlacementAction::Place,
            "line_up" => PlacementAction::LineUp,
            "scatter" => PlacementAction::Scatter,
            "tile" => PlacementAction::Tile,
            "fill" => PlacementAction::Fill,
            _ => continue,
        };
        let first_projected_index = match &members {
            SupportedCycleMembers::Field { .. } => owner_projected_index,
            SupportedCycleMembers::Units(units) => units
                .first()
                .and_then(|unit| unit.first())
                .copied()
                .unwrap_or(owner_projected_index),
        };
        let Some(first_source_index) = view.source_instruction_index(first_projected_index) else {
            continue;
        };
        let fill_region = if action == PlacementAction::Fill {
            let input = ScoreLoweringInput {
                fill_target: project_fill_target(view, instruction.fill_target.as_ref()),
                numeric_range: instruction.entity.numeric_range.as_ref(),
                has_named_position: instruction.position.is_some(),
                named_position: instruction
                    .position
                    .as_ref()
                    .map(|term| (&term.identity).into()),
                angle_context: Some(ScoreAngleContext {
                    composition_seed: view.composition_seed(),
                    original_pre_expansion_digest: view.original_pre_expansion_digest(),
                    original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
                    occurrence: ScoreAngleOccurrence::Direct {
                        logical_ordinal: first_source_index as u64,
                    },
                }),
                ..ScoreLoweringInput::default()
            };
            let Ok(region) = resolve_fill_region(input, context) else {
                continue;
            };
            Some(region)
        } else {
            None
        };
        let cycle_range_use = if action == PlacementAction::Place {
            crate::geometry::RangeUse::Place
        } else {
            crate::geometry::RangeUse::Distribute
        };
        let bounds = if action == PlacementAction::Fill {
            None
        } else {
            let Some(bounds) = crate::geometry::position_range(
                match &instruction.entity.numeric_range {
                    Some(range) => crate::geometry::RangeSource::Numeric(range),
                    None => crate::geometry::RangeSource::from_named(
                        instruction
                            .position
                            .as_ref()
                            .map(|position| position.identity.id.as_str()),
                    ),
                },
                cycle_range_use,
                ScoreAngleContext {
                    composition_seed: view.composition_seed(),
                    original_pre_expansion_digest: view.original_pre_expansion_digest(),
                    original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
                    occurrence: ScoreAngleOccurrence::Direct {
                        logical_ordinal: first_source_index as u64,
                    },
                },
            ) else {
                continue;
            };
            Some(bounds)
        };
        let count = sequence
            .quantity
            .as_ref()
            .map(|quantity| quantity.value)
            .or(match action {
                PlacementAction::Scatter | PlacementAction::Tile => Some(8),
                PlacementAction::Place | PlacementAction::LineUp => Some(member_count as u64),
                PlacementAction::Fill => None,
            });
        if count == Some(0) {
            continue;
        }
        let layout = match action {
            PlacementAction::Place => inku_score::GroupLayout::Overlap,
            PlacementAction::LineUp => inku_score::GroupLayout::HorizontalSourceOrder,
            PlacementAction::Scatter => inku_score::GroupLayout::Scatter,
            PlacementAction::Tile => inku_score::GroupLayout::Tile,
            PlacementAction::Fill => inku_score::GroupLayout::Overlap,
        };
        let mut region = bounds
            .and_then(|bounds| group_anchor_region(layout, bounds))
            .unwrap_or([0.5; 4]);
        let spot = match group_spot(
            &instruction.entity,
            action,
            count.unwrap_or(1),
            context.canvas_format,
        ) {
            Ok(spot) => spot,
            Err(reason) => {
                match &members {
                    SupportedCycleMembers::Field { .. } => {
                        omitted_group_members.insert(owner_projected_index);
                    }
                    SupportedCycleMembers::Units(units) => {
                        omitted_group_members.extend(units.iter().flatten().copied());
                    }
                }
                diagnostics.push(ScoreLoweringDiagnostic {
                    owner: source_owner_for_gap(first_source_index, instruction, &reason),
                    disposition: diagnostic_disposition(
                        error_policy,
                        &reason,
                        ScoreOmissionUnit::SourceInstruction {
                            instruction_index: first_source_index,
                        },
                        None,
                    ),
                    reason,
                });
                continue;
            }
        };
        if let Some(spot) = &spot {
            region = spot.region;
        }
        place_owners.insert(owner_projected_index);
        match &members {
            SupportedCycleMembers::Field {
                owner_projected_index,
                ..
            } => {
                group_members.insert(*owner_projected_index, ([0.5; 4], 1));
            }
            SupportedCycleMembers::Units(units) => {
                for projected_index in units.iter().flatten().copied() {
                    group_members.insert(projected_index, ([0.5; 4], 1));
                }
            }
        }
        let mut domain = canvas_domain(context).expect("valid canvas ratio");
        if let Some(bounds) = bounds
            && matches!(action, PlacementAction::Scatter | PlacementAction::Tile)
        {
            scale_domain_to_range(&mut domain, bounds).expect("a closed range scales exactly");
        }
        let line_axis = match (action, bounds) {
            (PlacementAction::LineUp, Some(bounds)) => range_long_axis(bounds),
            _ => [1, 0],
        };
        supported_member_cycles.push(SupportedMemberCycle {
            owner_projected_index,
            members,
            count,
            action,
            layout,
            region,
            domain,
            line_axis,
            spot,
            fill_region,
        });
    }

    // Consume the standalone Macro caller's placement once, outside its intact
    // body. The body keeps its own actions, quantities, anchors and transforms.
    for (projected_index, instruction) in document.instructions.iter().enumerate() {
        if !matches!(instruction.entity.head, SemanticHead::MacroInvocation(_))
            || matches!(&instruction.entity.head, SemanticHead::MacroInvocation(head) if head.object_aspect.is_some())
            || instruction
                .action
                .as_ref()
                .map(|term| term.identity.id.as_str())
                != Some("fill")
            || group_members.contains_key(&projected_index)
            || omitted_group_members.contains(&projected_index)
        {
            continue;
        }
        let source_index = view
            .source_instruction_index(projected_index)
            .expect("verified source");
        let prepared = prepare_single_macro_fill(view, source_index, instruction, context);
        let reason = match prepared {
            Ok(prepared) if objects.is_some() => {
                group_members.insert(projected_index, ([0.5; 4], u64::from(prepared.counts[0])));
                standalone_fill_members.insert(projected_index);
                supported_fill_groups.push((
                    FillPlanOwner::Instruction {
                        source_instruction_index: source_index,
                    },
                    vec![source_index],
                    prepared,
                ));
                continue;
            }
            Ok(_) => ScoreFieldGap::FillRequiresRegionMaterialization,
            Err(reason) => reason,
        };
        omitted_group_members.insert(projected_index);
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(source_index, instruction, &reason),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                ScoreOmissionUnit::SourceInstruction {
                    instruction_index: source_index,
                },
                None,
            ),
            reason,
        });
    }

    // A word that receives no count repeats as a whole. Its copies become a
    // one-member group that the caller's action lays out once: one copy per
    // cell for no action, placing, scattering or drawing, and the action's
    // own layout for a line-up or a tile. Performance sizes the cells from
    // the drawn copies. Unbound caller position is omitted before placement.
    // A caller with a fill, an order, a
    // relation, or a mirror after it keeps the outer repetition in place.
    if objects.is_some() {
        for (projected_index, instruction) in document.instructions.iter().enumerate() {
            if !matches!(instruction.entity.head, SemanticHead::MacroInvocation(_)) {
                continue;
            }
            if matches!(&instruction.entity.head, SemanticHead::MacroInvocation(head) if head.object_aspect.is_some())
            {
                continue;
            }
            let range = instruction.entity.numeric_range.as_ref();
            let count = instruction.entity.quantity.as_ref().map_or(1, |q| q.value);
            // A numeric range owns a whole scene, including a single copy.
            // Without it preserve the old standalone and mirror representations.
            if !(1..=u64::from(u32::MAX)).contains(&count)
                || instruction.fill_target.is_some()
                || instruction.sequence.is_some()
                || instruction
                    .relation
                    .as_ref()
                    .is_some_and(|r| r.kind != SemanticRelationKind::Mirrored)
                || (range.is_none()
                    && (count == 1
                        || instruction.relation.is_some()
                        || mirror_takes_body_of(document, projected_index)))
                || group_members.contains_key(&projected_index)
                || omitted_group_members.contains(&projected_index)
            {
                continue;
            }
            let layout = match instruction
                .action
                .as_ref()
                .map(|term| term.identity.id.as_str())
            {
                None | Some("place" | "scatter" | "draw" | "line_up" | "tile") if count == 1 => {
                    inku_score::GroupLayout::Overlap
                }
                None | Some("place" | "scatter" | "draw") => inku_score::GroupLayout::Cells,
                Some("line_up") => inku_score::GroupLayout::HorizontalSourceOrder,
                Some("tile") => inku_score::GroupLayout::Tile,
                Some(_) => continue,
            };
            let source_index = view
                .source_instruction_index(projected_index)
                .expect("verified source");
            let Some(bounds) = crate::geometry::position_range(
                range.map_or(
                    crate::geometry::RangeSource::Omitted,
                    crate::geometry::RangeSource::Numeric,
                ),
                group_range_use(layout),
                ScoreAngleContext {
                    composition_seed: view.composition_seed(),
                    original_pre_expansion_digest: view.original_pre_expansion_digest(),
                    original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
                    occurrence: ScoreAngleOccurrence::Direct {
                        logical_ordinal: source_index as u64,
                    },
                },
            ) else {
                continue;
            };
            let Some(region) = group_anchor_region(layout, bounds) else {
                continue;
            };
            group_members.insert(projected_index, (region, count));
            supported_groups.push((
                document.coordinated_head_groups.len() + projected_index,
                vec![source_index],
                layout,
                GroupPlace::Range { region, bounds },
            ));
        }
    }

    let mut instructions = Vec::new();
    let mut object_templates = Vec::new();
    let mut anchors = Vec::new();
    let mut anchor_origins = Vec::new();
    let mut instruction_origins = Vec::new();
    let inline_region_operands: BTreeSet<usize> = document
        .instructions
        .iter()
        .filter_map(|owner| match &owner.fill_target {
            Some(crate::SemanticFillTarget::InlineShape {
                target_instruction_index,
                ..
            }) => Some(*target_instruction_index),
            _ => None,
        })
        .chain(
            document
                .group_predicates
                .iter()
                .filter_map(|owner| match &owner.fill_target {
                    Some(crate::SemanticFillTarget::InlineShape {
                        target_instruction_index,
                        ..
                    }) => Some(*target_instruction_index),
                    _ => None,
                }),
        )
        .collect();
    // Gates for the per-instruction searches below. A fill group is only
    // removed from the list inside the loop, so a stale entry can only let the
    // exact search run and find nothing.
    let coordinated_members: BTreeSet<usize> = document
        .coordinated_head_groups
        .iter()
        .flat_map(|group| group.member_instruction_indices.iter().copied())
        .collect();
    let fill_first_sources: BTreeSet<usize> = supported_fill_groups
        .iter()
        .filter_map(|(_, sources, _)| sources.first().copied())
        .collect();
    let fill_last_sources: BTreeSet<usize> = supported_fill_groups
        .iter()
        .filter_map(|(_, sources, _)| sources.last().copied())
        .collect();
    for (projected_index, instruction) in document.instructions.iter().enumerate() {
        // An inline region operand supplies geometry; it is not an extra drawing.
        if inline_region_operands.contains(&projected_index) {
            let source_index = view
                .source_instruction_index(projected_index)
                .expect("verified view maps each region operand");
            if let Some(target_input) = project_source_instruction(view, source_index, instruction)
                && let Some(reason) = size_recovery_diagnostic(target_input, context)
            {
                diagnostics.push(ScoreLoweringDiagnostic {
                    owner: source_owner_for_gap(source_index, instruction, &reason),
                    disposition: ScoreDiagnosticDisposition::Recovered,
                    reason,
                });
            }
            continue;
        }
        if omitted_group_members.contains(&projected_index) {
            continue;
        }
        let instruction_index = candidate
            .verified_effective_view()
            .source_instruction_index(projected_index)
            .expect("verified Stage 1.5 view maps every projected instruction");
        let body_start = objects
            .as_ref()
            .map_or(instructions.len(), |objects| objects.len());
        let anchor_start = anchors.len();
        let transform_start = transform_groups
            .as_ref()
            .map_or(score_transform_groups.len(), |groups| groups.len());
        if fill_first_sources.contains(&instruction_index)
            && let Some((group_index, _, _)) = supported_fill_groups
                .iter()
                .find(|(_, sources, _)| sources.first() == Some(&instruction_index))
        {
            fill_checkpoints.insert(*group_index, (body_start, anchor_start, transform_start));
        }
        if let Some(sequence) = instruction.sequence.as_ref()
            && let crate::SemanticSequenceKind::Field(field) = sequence.kind
            && let Some((region, _)) = group_members.get(&projected_index)
        {
            let mut members = Vec::new();
            let plan_relation = if let Some(objects) = objects.as_deref() {
                instruction
                    .relation
                    .as_ref()
                    .filter(|relation| relation.kind != SemanticRelationKind::Mirrored)
                    .and_then(|relation| {
                        match direct_score_relation(
                            instruction_index,
                            project_source_instruction(
                                candidate.verified_effective_view(),
                                instruction_index,
                                instruction,
                            )
                            .expect("field cycle has a primitive source"),
                            relation,
                            objects
                                .last()
                                .map(|object| (object.primitive(), object.arc_form())),
                            objects.iter().map(|object| &object.origin),
                            objects.len().checked_sub(1),
                        ) {
                            Ok(relation) => Some(plan_relation(relation)),
                            Err(reason) => {
                                diagnostics.push(ScoreLoweringDiagnostic {
                                    owner: source_owner_for_gap(
                                        instruction_index,
                                        instruction,
                                        &reason,
                                    ),
                                    disposition: relation_diagnostic_disposition(),
                                    reason,
                                });
                                None
                            }
                        }
                    })
            } else {
                None
            };
            let score_relation = if objects.is_none() {
                instruction
                    .relation
                    .as_ref()
                    .filter(|relation| relation.kind != SemanticRelationKind::Mirrored)
                    .and_then(|relation| {
                        match direct_score_relation(
                            instruction_index,
                            project_source_instruction(
                                candidate.verified_effective_view(),
                                instruction_index,
                                instruction,
                            )
                            .expect("field cycle has a primitive source"),
                            relation,
                            instructions
                                .last()
                                .map(|prior: &Instruction| (prior.primitive, prior.arc_form)),
                            instruction_origins.iter(),
                            instructions.len().checked_sub(1),
                        ) {
                            Ok(relation) => Some(relation),
                            Err(reason) => {
                                diagnostics.push(ScoreLoweringDiagnostic {
                                    owner: source_owner_for_gap(
                                        instruction_index,
                                        instruction,
                                        &reason,
                                    ),
                                    disposition: relation_diagnostic_disposition(),
                                    reason,
                                });
                                None
                            }
                        }
                    })
            } else {
                None
            };
            let mut complete = true;
            for item in &sequence.items {
                let member_start = objects
                    .as_ref()
                    .map_or(instructions.len(), |objects| objects.len());
                let mut member_instruction = instruction.clone();
                member_instruction.sequence = None;
                apply_sequence_field(&mut member_instruction, field, item.clone());
                let mut input = project_source_instruction(
                    candidate.verified_effective_view(),
                    instruction_index,
                    &member_instruction,
                )
                .expect("field cycle has a primitive source");
                input.action = Some(SemanticInputIdentity {
                    category: "movement",
                    id: "place",
                });
                input.count = Some(1);
                input.has_named_position = true;
                input.group_region = Some(*region);
                // The cycle's region already came from the source's range.
                input.numeric_range = None;
                if place_owners.contains(&projected_index) {
                    input.numeric_position = None;
                    input.numeric_segment = None;
                }
                if let Some(objects) = objects.as_deref_mut() {
                    let attempt =
                        resolve_projected_instruction(input, context, |input, context| {
                            resolve_object_plan(
                                input,
                                context,
                                ScoreInstructionOrigin::SourceInstruction { instruction_index },
                            )
                        });
                    let object_index = append_plan_attempt(
                        attempt,
                        |reason| {
                            source_owner_for_gap(instruction_index, &member_instruction, reason)
                        },
                        ScoreOmissionUnit::SourceInstruction { instruction_index },
                        error_policy,
                        objects,
                        &mut diagnostics,
                    );
                    let Some(index) = object_index else {
                        complete = false;
                        break;
                    };
                    objects[index].relation = plan_relation.clone();
                    objects[index].count_was_omitted = true;
                } else {
                    let before = instructions.len();
                    if let Some(relation) = score_relation.clone() {
                        lower_source_relation_instruction_with_policy(
                            instruction_index,
                            &member_instruction,
                            input,
                            relation,
                            context,
                            error_policy,
                            &mut instructions,
                            &mut instruction_origins,
                            &mut diagnostics,
                        );
                    } else {
                        lower_source_instruction_with_policy(
                            instruction_index,
                            &member_instruction,
                            input,
                            context,
                            error_policy,
                            &mut instructions,
                            &mut instruction_origins,
                            &mut diagnostics,
                        );
                    }
                    if instructions.len() == before {
                        complete = false;
                        break;
                    }
                }
                let member_end = objects
                    .as_ref()
                    .map_or(instructions.len(), |objects| objects.len());
                members.push(PlacementMemberPlan {
                    source_instruction_index: instruction_index,
                    source_instruction_indices: vec![instruction_index],
                    member: inku_score::PlacementMember {
                        start: member_start,
                        end: member_end,
                        anchor_indices: Vec::new(),
                        transform_group_indices: Vec::new(),
                        symbolic: None,
                    },
                    kind: PlacementMemberKind::Primitive,
                    source_count: 1,
                    count_was_omitted: true,
                });
            }
            if complete && members.len() == sequence.items.len() {
                field_cycle_members.insert(instruction_index, members);
            } else if let Some(objects) = objects.as_deref_mut() {
                objects.truncate(body_start);
            } else {
                instructions.truncate(body_start);
                instruction_origins.truncate(body_start);
            }
            continue;
        }
        match &instruction.entity.head {
            SemanticHead::Primitive(_)
            | SemanticHead::MacroInvocation(SemanticMacroInvocationHead {
                object_aspect: Some(_),
                ..
            }) => {
                let mut plugin_template =
                    if let SemanticHead::MacroInvocation(head) = &instruction.entity.head {
                        let Some(template) = lower_object_plugin_template(
                            candidate.verified_effective_view(),
                            instruction_index,
                            instruction,
                            head,
                            context,
                            error_policy,
                            &mut diagnostics,
                        ) else {
                            continue;
                        };
                        Some(template)
                    } else {
                        None
                    };
                let mut input = project_source_instruction(
                    candidate.verified_effective_view(),
                    instruction_index,
                    instruction,
                )
                .expect("source projection is called only for primitive heads");
                if plugin_template.is_some() {
                    // The box is invisible, so this finite placeholder has
                    // no effect on the plugin body's own appearance.
                    input.color = Some(SemanticInputIdentity {
                        category: "color",
                        id: "black",
                    });
                    input.color_cycle = &[];
                    input.touch = None;
                    input.continuity = None;
                    input.surface = None;
                    input.surface_intensity = None;
                    input.surface_fineness = None;
                    input.surface_density = None;
                    input.surface_underlayer = None;
                    // The plugin body's caller diagnostics already turn the word away.
                    input.surface_process = None;
                    input.thinness = None;
                    input.fluctuation = [None; 3];
                    input.ink_spread = None;
                }
                if let Some((region, count)) = group_members.get(&projected_index) {
                    // The group alone owns action and target; members retain appearance
                    // and quantities while resolving geometry in a local Place recipe.
                    input.action = Some(SemanticInputIdentity {
                        category: "movement",
                        id: "place",
                    });
                    input.count = Some(*count);
                    input.has_named_position = true;
                    input.group_region = Some(*region);
                    input.numeric_range = None;
                    if place_owners.contains(&projected_index) {
                        input.numeric_position = None;
                        input.numeric_segment = None;
                    }
                }
                if let Some(objects) = objects.as_deref_mut() {
                    let relation = instruction
                        .relation
                        .as_ref()
                        .filter(|relation| relation.kind != SemanticRelationKind::Mirrored)
                        .and_then(|relation| {
                            let resolved = direct_score_relation(
                                instruction_index,
                                input,
                                relation,
                                objects
                                    .last()
                                    .map(|object| (object.primitive(), object.arc_form())),
                                objects.iter().map(|object| &object.origin),
                                objects.len().checked_sub(1),
                            );
                            match resolved {
                                Ok(relation) => Some(plan_relation(relation)),
                                Err(reason) => {
                                    diagnostics.push(ScoreLoweringDiagnostic {
                                        owner: source_owner_for_gap(
                                            instruction_index,
                                            instruction,
                                            &reason,
                                        ),
                                        disposition: relation_diagnostic_disposition(),
                                        reason,
                                    });
                                    None
                                }
                            }
                        });
                    let attempt =
                        resolve_projected_instruction(input, context, |input, context| {
                            resolve_object_plan(
                                input,
                                context,
                                ScoreInstructionOrigin::SourceInstruction { instruction_index },
                            )
                        });
                    let object_index = append_plan_attempt(
                        attempt,
                        |reason| source_owner_for_gap(instruction_index, instruction, reason),
                        ScoreOmissionUnit::SourceInstruction { instruction_index },
                        error_policy,
                        objects,
                        &mut diagnostics,
                    );
                    if let Some(index) = object_index {
                        objects[index].relation = relation;
                        objects[index].count_was_omitted = instruction.entity.quantity.is_none();
                        objects[index].plugin_template = plugin_template.take();
                    }
                } else if let Some(relation) = instruction
                    .relation
                    .as_ref()
                    .filter(|relation| relation.kind != SemanticRelationKind::Mirrored)
                {
                    match direct_score_relation(
                        instruction_index,
                        input,
                        relation,
                        instructions
                            .last()
                            .map(|prior: &Instruction| (prior.primitive, prior.arc_form)),
                        instruction_origins.iter(),
                        instructions.len().checked_sub(1),
                    ) {
                        Ok(score_relation) => lower_source_relation_instruction_with_policy(
                            instruction_index,
                            instruction,
                            input,
                            score_relation,
                            context,
                            error_policy,
                            &mut instructions,
                            &mut instruction_origins,
                            &mut diagnostics,
                        ),
                        Err(reason) => {
                            diagnostics.push(ScoreLoweringDiagnostic {
                                owner: ScoreDiagnosticOwner::SourceInstruction {
                                    instruction_index,
                                    field: None,
                                    spans: vec![relation.provenance.span],
                                },
                                disposition: relation_diagnostic_disposition(),
                                reason,
                            });
                            lower_source_instruction_with_policy(
                                instruction_index,
                                instruction,
                                input,
                                context,
                                error_policy,
                                &mut instructions,
                                &mut instruction_origins,
                                &mut diagnostics,
                            );
                        }
                    }
                } else {
                    lower_source_instruction_with_policy(
                        instruction_index,
                        instruction,
                        input,
                        context,
                        error_policy,
                        &mut instructions,
                        &mut instruction_origins,
                        &mut diagnostics,
                    );
                }
                if let Some((width, height, body)) = plugin_template
                    && instructions.len() > body_start
                {
                    object_templates.push(inku_score::ObjectTemplate {
                        instruction_index: body_start,
                        aspect: [width, height],
                        body,
                    });
                }
            }
            SemanticHead::MacroInvocation(head) => {
                if let Some(relation) = instruction
                    .relation
                    .as_ref()
                    .filter(|relation| relation.kind != SemanticRelationKind::Mirrored)
                {
                    let reason = unsupported_relation_reason(instruction_index, relation);
                    diagnostics.push(ScoreLoweringDiagnostic {
                        owner: ScoreDiagnosticOwner::MacroInvocation {
                            source_instruction_index: instruction_index,
                            invocation_ordinal: head.provenance.ordinal,
                            field: None,
                            spans: vec![relation.provenance.span, head.provenance.source.span],
                        },
                        disposition: relation_diagnostic_disposition(),
                        reason,
                    });
                }
                let mut body_caller;
                let body_instruction = if standalone_fill_members.contains(&projected_index)
                    || group_members.contains_key(&projected_index)
                {
                    body_caller = instruction.clone();
                    body_caller.action = None;
                    let implicit_repetition = group_members.contains_key(&projected_index)
                        && !coordinated_members.contains(&projected_index);
                    if implicit_repetition || standalone_fill_members.contains(&projected_index) {
                        body_caller.entity.numeric_range = None;
                    }
                    if place_owners.contains(&projected_index) {
                        body_caller.entity.numeric_range = None;
                        body_caller.entity.numeric_position = None;
                        body_caller.entity.numeric_segment = None;
                    }
                    if !implicit_repetition {
                        body_caller.position = None;
                    }
                    body_caller.fill_target = None;
                    body_caller.sequence = None;
                    &body_caller
                } else {
                    instruction
                };
                lower_macro_instruction(
                    candidate.verified_effective_view(),
                    instruction_index,
                    body_instruction,
                    head,
                    group_members.get(&projected_index).map(|(_, count)| *count),
                    context,
                    error_policy,
                    &mut instructions,
                    &mut anchors,
                    &mut anchor_origins,
                    &mut instruction_origins,
                    &mut diagnostics,
                    objects.as_deref_mut(),
                    transform_groups.as_deref_mut(),
                    &mut score_transform_groups,
                );
            }
        }
        let body_end = objects
            .as_ref()
            .map_or(instructions.len(), |objects| objects.len());
        let transform_end = transform_groups
            .as_ref()
            .map_or(score_transform_groups.len(), |groups| groups.len());
        if let Some((_, count)) = group_members.get(&projected_index)
            && (body_start < body_end || anchor_start < anchors.len())
        {
            lowered_members.insert(
                instruction_index,
                PlacementMemberPlan {
                    source_instruction_index: instruction_index,
                    source_instruction_indices: vec![instruction_index],
                    member: inku_score::PlacementMember {
                        start: body_start,
                        end: body_end,
                        anchor_indices: (anchor_start..anchors.len()).collect(),
                        transform_group_indices: (transform_start..transform_end).collect(),
                        symbolic: None,
                    },
                    kind: match instruction.entity.head {
                        SemanticHead::Primitive(_) => PlacementMemberKind::Primitive,
                        SemanticHead::MacroInvocation(SemanticMacroInvocationHead {
                            object_aspect: Some(_),
                            ..
                        }) => PlacementMemberKind::Primitive,
                        SemanticHead::MacroInvocation(_) => PlacementMemberKind::Macro,
                    },
                    source_count: u32::try_from(*count)
                        .expect("successful source count was validated"),
                    count_was_omitted: instruction.entity.quantity.is_none(),
                },
            );
        } else if objects.is_some()
            && matches!(&instruction.entity.head, SemanticHead::MacroInvocation(head) if head.object_aspect.is_none())
            && (body_start < body_end || anchor_start < anchors.len())
        {
            // Count one still owns a complete body, including Anchor-only macros.
            // Preserve that envelope for saved-Score resource accounting and replay.
            let quantity = instruction.entity.quantity.as_ref();
            standalone_macro_repetitions.push(PlacementMemberPlan {
                source_instruction_index: instruction_index,
                source_instruction_indices: vec![instruction_index],
                member: inku_score::PlacementMember {
                    start: body_start,
                    end: body_end,
                    anchor_indices: (anchor_start..anchors.len()).collect(),
                    transform_group_indices: (transform_start..transform_end).collect(),
                    symbolic: None,
                },
                kind: PlacementMemberKind::Macro,
                source_count: u32::try_from(quantity.map_or(1, |value| value.value))
                    .expect("successful source count was validated"),
                count_was_omitted: quantity.is_none(),
            });
        }
        if fill_last_sources.contains(&instruction_index)
            && let Some(group_slot) = supported_fill_groups
                .iter()
                .position(|(_, sources, _)| sources.last() == Some(&instruction_index))
        {
            let (group_index, sources, prepared) = supported_fill_groups.remove(group_slot);
            let checkpoint = fill_checkpoints
                .remove(&group_index)
                .expect("source-ordered fill group has a start checkpoint");
            let members = sources
                .iter()
                .filter_map(|source| lowered_members.remove(source))
                .collect();
            let planned = finalize_fill_group(
                group_index,
                prepared,
                members,
                objects.as_deref_mut().expect("fill groups are symbolic"),
                transform_groups
                    .as_ref()
                    .map_or(&[][..], |groups| groups.as_slice()),
                &anchors,
                context.canvas_format,
            );
            match planned {
                Ok(group) => fill_groups.push(group),
                Err(reason) => {
                    // This group is still the tail: recover before the next source
                    // instruction, so previous owners/indices never need rewriting.
                    objects.as_deref_mut().unwrap().truncate(checkpoint.0);
                    anchors.truncate(checkpoint.1);
                    anchor_origins.truncate(checkpoint.1);
                    if let Some(transforms) = transform_groups.as_deref_mut() {
                        transforms.truncate(checkpoint.2);
                    }
                    let spans = document
                        .instructions
                        .iter()
                        .enumerate()
                        .filter_map(|(index, instruction)| {
                            sources
                                .contains(&view.source_instruction_index(index)?)
                                .then_some(instruction.entity.head.source().span)
                        })
                        .collect();
                    let (owner, unit) = match group_index {
                        FillPlanOwner::CoordinatedGroup { group_index } => (
                            ScoreDiagnosticOwner::CoordinatedGroup {
                                group_index,
                                member_instruction_indices: sources.clone(),
                                spans,
                            },
                            ScoreOmissionUnit::CoordinatedGroup {
                                group_index,
                                member_instruction_indices: sources,
                            },
                        ),
                        FillPlanOwner::Instruction {
                            source_instruction_index,
                        } => (
                            ScoreDiagnosticOwner::SourceInstruction {
                                instruction_index: source_instruction_index,
                                field: None,
                                spans,
                            },
                            ScoreOmissionUnit::SourceInstruction {
                                instruction_index: source_instruction_index,
                            },
                        ),
                    };
                    diagnostics.push(ScoreLoweringDiagnostic {
                        owner,
                        disposition: diagnostic_disposition(error_policy, &reason, unit, None),
                        reason,
                    });
                }
            }
        }
    }

    let mut placement_groups = Vec::new();
    for cycle in supported_member_cycles {
        let mut members = Vec::new();
        let mut complete = true;
        let cycle_units = match cycle.members {
            SupportedCycleMembers::Units(units) => units,
            SupportedCycleMembers::Field {
                owner_projected_index,
                ..
            } => {
                let Some(source_index) = view.source_instruction_index(owner_projected_index)
                else {
                    continue;
                };
                let Some(field_members) = field_cycle_members.remove(&source_index) else {
                    continue;
                };
                members.extend(field_members);
                Vec::new()
            }
        };
        for unit in &cycle_units {
            let mut parts = Vec::new();
            for &projected_index in unit {
                let Some(source_index) = view.source_instruction_index(projected_index) else {
                    complete = false;
                    break;
                };
                let Some(member) = lowered_members.remove(&source_index) else {
                    complete = false;
                    break;
                };
                parts.push(member);
            }
            if !complete || parts.is_empty() {
                break;
            }
            for part in &parts {
                if part.kind == PlacementMemberKind::Primitive {
                    if let Some(objects) = objects.as_deref_mut() {
                        objects[part.member.start].anchor = ObjectAnchor::Named([0.5; 4]);
                    } else {
                        instructions[part.member.start].at = Some(AtRegion { region: [0.5; 4] });
                    }
                }
            }
            if parts.len() == 1 {
                members.push(parts.remove(0));
                continue;
            }
            let source_instruction_indices = parts
                .iter()
                .flat_map(|member| member.source_instruction_indices.iter().copied())
                .collect::<Vec<_>>();
            members.push(PlacementMemberPlan {
                source_instruction_index: source_instruction_indices[0],
                source_instruction_indices,
                member: inku_score::PlacementMember {
                    start: parts[0].member.start,
                    end: parts.last().expect("ordinary group has members").member.end,
                    anchor_indices: parts
                        .iter()
                        .flat_map(|member| member.member.anchor_indices.iter().copied())
                        .collect(),
                    transform_group_indices: parts
                        .iter()
                        .flat_map(|member| member.member.transform_group_indices.iter().copied())
                        .collect(),
                    symbolic: None,
                },
                kind: PlacementMemberKind::OrdinaryGroup,
                source_count: 1,
                count_was_omitted: true,
            });
        }
        if !complete || members.is_empty() {
            continue;
        }
        let start = members[0].member.start;
        let end = members.last().expect("member cycle is nonempty").member.end;
        let group_index = document.coordinated_head_groups.len() + cycle.owner_projected_index;
        if cycle.action == PlacementAction::Fill {
            let Some(region) = cycle.fill_region else {
                continue;
            };
            let (occurrence_count, count_resolution) = if let Some(count) = cycle.count {
                (count, FillCountResolution::Explicit)
            } else {
                let Some(plan_objects) = objects.as_deref() else {
                    continue;
                };
                let plan_transforms = transform_groups
                    .as_ref()
                    .map_or(&[][..], |groups| groups.as_slice());
                let extents = members
                    .iter()
                    .map(|member| match member.kind {
                        PlacementMemberKind::Primitive => {
                            reference_extent(plan_objects[member.member.start].dimensions)
                        }
                        PlacementMemberKind::Macro | PlacementMemberKind::OrdinaryGroup => {
                            crate::plan_reference_extent::reference_member_extent(
                                plan_objects,
                                plan_transforms,
                                &anchors,
                                member,
                                context.canvas_format,
                            )
                        }
                    })
                    .collect::<Result<Vec<_>, _>>();
                let Ok(extents) = extents else {
                    continue;
                };
                let explicit_counts = vec![None; members.len()];
                let Ok(counts) =
                    balanced_fill_counts(region.reference_area, &extents, &explicit_counts)
                else {
                    continue;
                };
                let occurrence_count = counts.iter().map(|count| u64::from(*count)).sum();
                (
                    occurrence_count,
                    FillCountResolution::BalancedGroup {
                        reference_extents: extents,
                        explicit_counts,
                    },
                )
            };
            fill_groups.push(FillGroupPlan {
                owner: FillPlanOwner::CoordinatedGroup { group_index },
                logical_count: occurrence_count,
                members,
                recipe: PlacementRecipe::FillUniformInRegionAndClip {
                    region: Box::new(region),
                    count_resolution,
                },
                cycle_occurrence_count: Some(occurrence_count),
            });
            continue;
        }
        let count = cycle.count.expect("non-fill cycles resolve an outer count");
        let mut domain = cycle.domain;
        let recipe = match &cycle.spot {
            Some(spot) => spot.recipe(cycle.action, count, &mut domain, context.canvas_format),
            None => placement_recipe(cycle.action, count, domain, cycle.line_axis, false),
        }
        .expect("bounded member cycle recipe");
        placement_groups.push(PlacementGroupPlan {
            group_index,
            placement: inku_score::PlacementGroup {
                start,
                end,
                layout: cycle.layout,
                at: AtRegion {
                    region: cycle.region,
                },
                members: members.iter().map(|member| member.member.clone()).collect(),
                resolved: None,
                cycle_members: None,
            },
            logical_count: count,
            domain,
            recipe,
            members,
            cycle_occurrence_count: Some(count),
        });
    }
    for (group_index, members, layout, place) in supported_groups {
        let members = members
            .iter()
            .filter_map(|source| lowered_members.remove(source))
            .collect::<Vec<_>>();
        let (Some(first), Some(last)) = (members.first(), members.last()) else {
            continue;
        };
        let start = first.member.start;
        let end = last.member.end;
        let logical_count = members
            .iter()
            .map(|member| u64::from(member.logical_count()))
            .sum();
        let mut domain = canvas_domain(context).expect("valid canvas ratio");
        let action = group_layout_action(layout);
        let (region, recipe) = match place {
            GroupPlace::Spot(spot) => (
                spot.region,
                match action {
                    Some(action) => spot
                        .recipe(action, logical_count, &mut domain, context.canvas_format)
                        .expect("validated group spot"),
                    None => PlacementRecipe::Cells,
                },
            ),
            GroupPlace::Range { region, bounds } => {
                if matches!(
                    layout,
                    inku_score::GroupLayout::Scatter
                        | inku_score::GroupLayout::Tile
                        | inku_score::GroupLayout::Cells
                ) {
                    scale_domain_to_range(&mut domain, bounds)
                        .expect("a closed range scales exactly");
                }
                // Like a shape, a scene row crosses the canvas through the range's
                // center. Keep the group's other layouts and unranged rows unchanged.
                let (axis, region) = if layout == inku_score::GroupLayout::HorizontalSourceOrder
                    && group_index >= document.coordinated_head_groups.len()
                    && document.instructions[group_index - document.coordinated_head_groups.len()]
                        .entity
                        .numeric_range
                        .is_some()
                {
                    let axis = range_long_axis(bounds);
                    let region = match line_up_chord(bounds, axis, &mut domain)
                        .expect("validated axis-aligned scene row")
                    {
                        Some([x, y]) => {
                            let x = x.to_f64().expect("bounded chord center");
                            let y = y.to_f64().expect("bounded chord center");
                            [x, y, x, y]
                        }
                        None => region,
                    };
                    (axis, region)
                } else {
                    ([1, 0], region)
                };
                let recipe = match action {
                    Some(action) => placement_recipe(action, logical_count, domain, axis, false)
                        .expect("bounded validated group recipe"),
                    None => PlacementRecipe::Cells,
                };
                (region, recipe)
            }
        };
        // These are local coordinates; only the group carries the semantic placement.
        for member in &members {
            if member.kind == PlacementMemberKind::Primitive {
                if let Some(objects) = objects.as_deref_mut() {
                    objects[member.member.start].anchor = ObjectAnchor::Named([0.5; 4]);
                } else {
                    instructions[member.member.start].at = Some(AtRegion { region: [0.5; 4] });
                }
            }
        }
        let score_members = if members
            .iter()
            .any(|member| member.kind == PlacementMemberKind::Macro)
        {
            members.iter().map(|member| member.member.clone()).collect()
        } else {
            Vec::new()
        };
        placement_groups.push(PlacementGroupPlan {
            group_index,
            logical_count,
            domain,
            recipe,
            members,
            cycle_occurrence_count: None,
            placement: inku_score::PlacementGroup {
                start,
                end,
                layout,
                at: AtRegion { region },
                members: score_members,
                cycle_members: None,
                resolved: None,
            },
        });
    }
    // Groups made by different paths are pushed path by path; the Score keeps
    // them in source order.
    placement_groups.sort_by_key(|group| group.placement.start);
    if let Some(plan_objects) = objects.as_deref() {
        mirror_relations = collect_mirror_relation_plans(
            view,
            document,
            plan_objects,
            &placement_groups,
            &standalone_macro_repetitions,
            &mut diagnostics,
        );
    } else {
        append_unmaterialized_mirror_diagnostics(view, document, &mut diagnostics);
    }
    let stopped = diagnostics
        .iter()
        .any(|diagnostic| matches!(diagnostic.disposition, ScoreDiagnosticDisposition::Stopped));
    let omitted = diagnostics.iter().any(|diagnostic| {
        matches!(
            diagnostic.disposition,
            ScoreDiagnosticDisposition::Omitted { .. }
                | ScoreDiagnosticDisposition::RelationOmitted
        )
    });
    let has_drawable_content = has_resolved_drawable_content(
        objects
            .as_ref()
            .map_or(instructions.len(), |objects| objects.len()),
        ground.as_ref(),
        document.background.is_some(),
    );
    let outcome = if stopped || (omitted && !has_drawable_content) {
        ScoreLoweringOutcome::Stopped
    } else if omitted {
        ScoreLoweringOutcome::CompleteWithOmissions
    } else {
        ScoreLoweringOutcome::Complete
    };
    let score = (objects.is_none() && outcome != ScoreLoweringOutcome::Stopped).then(|| Score {
        version: if instructions
            .iter()
            .chain(object_templates.iter().flat_map(|t| &t.body.instructions))
            .any(inku_score::Instruction::uses_stated_measures)
        {
            inku_score::ScoreEdition::V0_31.as_str().to_owned()
        } else if instructions
            .iter()
            .chain(object_templates.iter().flat_map(|t| &t.body.instructions))
            .any(inku_score::Instruction::is_outline_face)
        {
            inku_score::ScoreEdition::V0_30.as_str().to_owned()
        } else if instructions
            .iter()
            .chain(object_templates.iter().flat_map(|t| &t.body.instructions))
            .any(|i| i.fade_within.is_some())
        {
            inku_score::ScoreEdition::V0_29.as_str().to_owned()
        } else if instructions.iter().any(Instruction::uses_path_geometry)
            || object_templates.iter().any(|t| {
                t.body
                    .instructions
                    .iter()
                    .any(Instruction::uses_path_geometry)
            })
        {
            inku_score::ScoreEdition::V0_28.as_str().to_owned()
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
            inku_score::ScoreEdition::V0_27.as_str().to_owned()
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
            inku_score::ScoreEdition::V0_26.as_str().to_owned()
        } else if inku_score::instructions_use_process(&instructions) {
            inku_score::ScoreEdition::V0_25.as_str().to_owned()
        } else if inku_score::instructions_use_tools_of_edition_0_24(&instructions) {
            inku_score::ScoreEdition::V0_24.as_str().to_owned()
        } else if !object_templates.is_empty() {
            inku_score::ScoreEdition::V0_23.as_str().to_owned()
        } else if inku_score::instructions_use_brushmarks(&instructions) {
            inku_score::ScoreEdition::V0_22.as_str().to_owned()
        } else if inku_score::instructions_use_free_line(&instructions) {
            inku_score::ScoreEdition::V0_21.as_str().to_owned()
        } else if inku_score::instructions_use_joint_relations(&instructions) {
            inku_score::ScoreEdition::V0_20.as_str().to_owned()
        } else if instructions
            .iter()
            .any(inku_score::Instruction::requires_edition_0_17)
        {
            inku_score::ScoreEdition::V0_17.as_str().to_owned()
        } else if instructions.iter().any(|instruction| {
            matches!(
                instruction.thinness,
                Some(Thinness::Thick | Thinness::ExtraThick)
            )
        }) {
            inku_score::ScoreEdition::V0_16.as_str().to_owned()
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
            inku_score::ScoreEdition::V0_13.as_str().to_owned()
        } else if instructions.iter().any(|instruction| {
            instruction.ink_spread.is_some()
                || instruction
                    .relation
                    .as_ref()
                    .is_some_and(|relation| relation.target_endpoint.is_some())
        }) {
            inku_score::ScoreEdition::V0_12.as_str().to_owned()
        } else if instructions.iter().any(|instruction| {
            instruction
                .relation
                .as_ref()
                .is_some_and(|relation| relation.target_path_position.is_some())
        }) {
            inku_score::ScoreEdition::V0_11.as_str().to_owned()
        } else {
            score_wire_version()
        },
        canvas: context.score_canvas(ground.clone()),
        background: context.background,
        presence: None,
        instructions,
        object_templates,
        anchors: anchors.clone(),
        transform_groups: score_transform_groups,
        placement_groups: placement_groups
            .iter()
            .map(|group| group.placement.clone())
            .collect(),
        repetition_groups: Vec::new(),
        fill_groups: Vec::new(),
        mirror_relations: Vec::new(),
        resource_policy: None,
    });
    if score.is_none() {
        instruction_origins.clear();
    }
    let gaps = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.reason.clone())
        .collect();
    ExplicitScoreLoweringResult {
        candidate,
        context,
        policy_digest: geometry_resolution_policy_digest(),
        resolved_ground: ground,
        error_policy,
        outcome,
        score,
        anchors,
        anchor_origins,
        instruction_origins,
        gaps,
        diagnostics,
        placement_groups,
        fill_groups,
        standalone_macro_repetitions,
        mirror_relations,
    }
}

#[derive(Clone)]
struct PlannedMirrorBody {
    source_instruction_indices: Vec<usize>,
    object_indices: Vec<usize>,
    reference: MirrorBodyPlanRef,
}

impl PlannedMirrorBody {
    fn first_source_index(&self) -> usize {
        self.source_instruction_indices[0]
    }
}

struct PendingMirrorRelation<'a> {
    follower_source_index: usize,
    expected_target_source_index: usize,
    follower_group_index: Option<usize>,
    relation: &'a SemanticRelation,
}

fn collect_mirror_relation_plans(
    view: VerifiedStage15EffectiveView<'_>,
    document: &crate::SemanticDocumentAst,
    objects: &[ObjectPlacementPlan],
    placement_groups: &[PlacementGroupPlan],
    standalone_macros: &[PlacementMemberPlan],
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) -> Vec<MirrorRelationPlan> {
    let bodies = planned_mirror_bodies(objects, placement_groups, standalone_macros);
    let mut pending = Vec::new();
    for (projected_index, instruction) in document.instructions.iter().enumerate() {
        let Some(relation) = instruction
            .relation
            .as_ref()
            .filter(|relation| relation.kind == SemanticRelationKind::Mirrored)
        else {
            continue;
        };
        let Some(target_projected_index) = projected_index.checked_sub(1) else {
            continue;
        };
        let Some(follower_source_index) = view.source_instruction_index(projected_index) else {
            continue;
        };
        let Some(expected_target_source_index) =
            view.source_instruction_index(target_projected_index)
        else {
            continue;
        };
        pending.push(PendingMirrorRelation {
            follower_source_index,
            expected_target_source_index,
            follower_group_index: None,
            relation,
        });
    }
    for predicate in &document.group_predicates {
        let Some(relation) = predicate
            .relation
            .as_ref()
            .filter(|relation| relation.kind == SemanticRelationKind::Mirrored)
        else {
            continue;
        };
        let group = &document.coordinated_head_groups[predicate.group_index];
        let Some(&first_projected_index) = group.member_instruction_indices.first() else {
            continue;
        };
        let Some(target_projected_index) = first_projected_index.checked_sub(1) else {
            continue;
        };
        let Some(follower_source_index) = group
            .member_instruction_indices
            .last()
            .and_then(|index| view.source_instruction_index(*index))
        else {
            continue;
        };
        let Some(expected_target_source_index) =
            view.source_instruction_index(target_projected_index)
        else {
            continue;
        };
        let Some(follower_group_index) = view.source_group_index(predicate.group_index) else {
            continue;
        };
        pending.push(PendingMirrorRelation {
            follower_source_index,
            expected_target_source_index,
            follower_group_index: Some(follower_group_index),
            relation,
        });
    }

    let mut plans = Vec::new();
    for pending in pending {
        let follower = if let Some(group_index) = pending.follower_group_index {
            bodies.iter().find(|body| {
                matches!(
                    body.reference,
                    MirrorBodyPlanRef::PlacementGroup { group_index: candidate }
                        if placement_groups[candidate].group_index() == group_index
                )
            })
        } else {
            bodies.iter().find(|body| {
                body.source_instruction_indices
                    .contains(&pending.follower_source_index)
            })
        };
        let target = bodies.iter().find(|body| {
            body.source_instruction_indices
                .contains(&pending.expected_target_source_index)
        });
        let (Some(target), Some(follower)) = (target, follower) else {
            diagnostics.push(mirror_relation_diagnostic(
                pending.follower_source_index,
                pending.expected_target_source_index,
                pending.relation,
            ));
            continue;
        };
        let target_primitives = target
            .object_indices
            .iter()
            .map(|&index| objects[index].primitive())
            .collect::<Vec<_>>();
        let follower_primitives = follower
            .object_indices
            .iter()
            .map(|&index| objects[index].primitive())
            .collect::<Vec<_>>();
        if target_primitives != follower_primitives || target_primitives.is_empty() {
            diagnostics.push(mirror_relation_diagnostic(
                pending.follower_source_index,
                pending.expected_target_source_index,
                pending.relation,
            ));
            continue;
        }
        let whole_body_fixed = !matches!(follower.reference, MirrorBodyPlanRef::Object { .. });
        let dimensions_fixed = follower
            .object_indices
            .iter()
            .any(|&index| mirror_dimensions_fixed(&objects[index], whole_body_fixed));
        let direction_degrees =
            if matches!(follower.reference, MirrorBodyPlanRef::PlacementGroup { .. }) {
                None
            } else {
                resolved_mirror_follower_direction(
                    view,
                    document,
                    pending.follower_source_index,
                    follower,
                    objects,
                )
            };
        plans.push(MirrorRelationPlan {
            owner: ScoreInstructionOrigin::SourceInstruction {
                instruction_index: pending.follower_source_index,
            },
            target: target.reference.clone(),
            follower: follower.reference.clone(),
            follower_facts: inku_score::MirrorFollowerFactsV1 {
                dimensions_fixed,
                direction_degrees,
            },
        });
    }
    plans
}

fn planned_mirror_bodies(
    objects: &[ObjectPlacementPlan],
    placement_groups: &[PlacementGroupPlan],
    standalone_macros: &[PlacementMemberPlan],
) -> Vec<PlannedMirrorBody> {
    let mut covered_objects = BTreeSet::new();
    let mut bodies = Vec::new();
    for (group_index, group) in placement_groups.iter().enumerate() {
        let mut sources = group
            .members()
            .iter()
            .flat_map(|member| member.source_instruction_indices().iter().copied())
            .collect::<Vec<_>>();
        sources.sort_unstable();
        sources.dedup();
        let object_indices = (group.placement().start..group.placement().end).collect::<Vec<_>>();
        covered_objects.extend(object_indices.iter().copied());
        if !sources.is_empty() && !object_indices.is_empty() {
            bodies.push(PlannedMirrorBody {
                source_instruction_indices: sources,
                object_indices,
                reference: MirrorBodyPlanRef::PlacementGroup { group_index },
            });
        }
    }
    for (member_index, member) in standalone_macros.iter().enumerate() {
        let object_indices = (member.member().start..member.member().end).collect::<Vec<_>>();
        covered_objects.extend(object_indices.iter().copied());
        if !object_indices.is_empty() {
            bodies.push(PlannedMirrorBody {
                source_instruction_indices: member.source_instruction_indices().to_vec(),
                object_indices,
                reference: MirrorBodyPlanRef::StandaloneMacro { member_index },
            });
        }
    }
    for (object_index, object) in objects.iter().enumerate() {
        if covered_objects.contains(&object_index) {
            continue;
        }
        let source_instruction_index = match object.origin() {
            ScoreInstructionOrigin::SourceInstruction { instruction_index } => *instruction_index,
            ScoreInstructionOrigin::MacroEmit {
                source_instruction_index,
                ..
            } => *source_instruction_index,
        };
        bodies.push(PlannedMirrorBody {
            source_instruction_indices: vec![source_instruction_index],
            object_indices: vec![object_index],
            reference: MirrorBodyPlanRef::Object { object_index },
        });
    }
    bodies.sort_by_key(PlannedMirrorBody::first_source_index);
    bodies
}

fn mirror_dimensions_fixed(object: &ObjectPlacementPlan, whole_body_fixed: bool) -> bool {
    whole_body_fixed
        || matches!(object.origin(), ScoreInstructionOrigin::MacroEmit { .. })
        || !object.generated_geometries().is_empty()
        || object.explicit_geometry().is_some()
        || object.relative_scale().is_some()
        || object.proportion_width_extent().is_some()
        || !object.additional_relative_scales().is_empty()
        || !object.additional_explicit_geometries().is_empty()
        || !object.additional_width_extents().is_empty()
        || object.shape_constraint().is_some()
        || object.proportion_aspect().is_some()
}

fn resolved_mirror_follower_direction(
    view: VerifiedStage15EffectiveView<'_>,
    document: &crate::SemanticDocumentAst,
    source_instruction_index: usize,
    follower: &PlannedMirrorBody,
    objects: &[ObjectPlacementPlan],
) -> Option<f64> {
    if let MirrorBodyPlanRef::Object { object_index } = follower.reference {
        return objects[object_index].angle();
    }
    let (_, instruction) =
        document
            .instructions
            .iter()
            .enumerate()
            .find(|(projected_index, _)| {
                view.source_instruction_index(*projected_index) == Some(source_instruction_index)
            })?;
    // An angle written in numbers is the direction as an angle word's choice is.
    if let Some(angle) = &instruction.entity.numeric_angle {
        let (numerator, denominator) = angle.rational_degrees();
        return Some(numerator as f64 / denominator as f64);
    }
    let angle = instruction.entity.angle.as_ref()?;
    resolve_score_angle(
        &angle.identity.id,
        ScoreAngleContext {
            composition_seed: view.composition_seed(),
            original_pre_expansion_digest: view.original_pre_expansion_digest(),
            original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
            occurrence: ScoreAngleOccurrence::Direct {
                logical_ordinal: source_instruction_index as u64,
            },
        },
    )
    .filter(|value| value.is_finite())
}

fn mirror_relation_diagnostic(
    follower_source_index: usize,
    target_source_index: usize,
    relation: &SemanticRelation,
) -> ScoreLoweringDiagnostic {
    let reason = ScoreFieldGap::UnsupportedRelation {
        kind: relation.kind,
        reference: relation.reference,
        dependency_instruction_indices: vec![target_source_index],
    };
    ScoreLoweringDiagnostic {
        owner: ScoreDiagnosticOwner::SourceInstruction {
            instruction_index: follower_source_index,
            field: None,
            spans: vec![relation.provenance.span],
        },
        disposition: relation_diagnostic_disposition(),
        reason,
    }
}

fn append_unmaterialized_mirror_diagnostics(
    view: VerifiedStage15EffectiveView<'_>,
    document: &crate::SemanticDocumentAst,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) {
    for (projected_index, instruction) in document.instructions.iter().enumerate() {
        let Some(relation) = instruction
            .relation
            .as_ref()
            .filter(|relation| relation.kind == SemanticRelationKind::Mirrored)
        else {
            continue;
        };
        let Some(follower) = view.source_instruction_index(projected_index) else {
            continue;
        };
        let target = projected_index
            .checked_sub(1)
            .and_then(|index| view.source_instruction_index(index))
            .unwrap_or(follower);
        diagnostics.push(mirror_relation_diagnostic(follower, target, relation));
    }
    // A coordinated group owns its mirror through a group predicate; it is
    // diagnosed with the same follower and target as the materialized path.
    for predicate in &document.group_predicates {
        let Some(relation) = predicate
            .relation
            .as_ref()
            .filter(|relation| relation.kind == SemanticRelationKind::Mirrored)
        else {
            continue;
        };
        let members =
            &document.coordinated_head_groups[predicate.group_index].member_instruction_indices;
        let Some(follower) = members
            .last()
            .and_then(|index| view.source_instruction_index(*index))
        else {
            continue;
        };
        let target = members
            .first()
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| view.source_instruction_index(index))
            .unwrap_or(follower);
        diagnostics.push(mirror_relation_diagnostic(follower, target, relation));
    }
}

fn relation_dependency_instruction_indices(
    instruction_index: usize,
    reference: SemanticPreviousReference,
) -> Vec<usize> {
    let required = match reference {
        SemanticPreviousReference::PreviousOne => 1,
        SemanticPreviousReference::PreviousTwo => 2,
    };
    instruction_index
        .checked_sub(required)
        .map_or_else(Vec::new, |first| (first..instruction_index).collect())
}

fn unsupported_relation_reason(
    instruction_index: usize,
    relation: &SemanticRelation,
) -> ScoreFieldGap {
    ScoreFieldGap::UnsupportedRelation {
        kind: relation.kind,
        reference: relation.reference,
        dependency_instruction_indices: relation_dependency_instruction_indices(
            instruction_index,
            relation.reference,
        ),
    }
}

fn direct_score_relation<'a>(
    instruction_index: usize,
    input: ScoreLoweringInput<'_>,
    relation: &SemanticRelation,
    prior: Option<(Primitive, Option<inku_score::ArcForm>)>,
    instruction_origins: impl DoubleEndedIterator<Item = &'a ScoreInstructionOrigin>,
    target_instruction_index: Option<usize>,
) -> Result<Relation, ScoreFieldGap> {
    let expected_reference = if relation.kind == SemanticRelationKind::Between {
        SemanticPreviousReference::PreviousTwo
    } else {
        SemanticPreviousReference::PreviousOne
    };
    if relation.reference != expected_reference {
        return Err(unsupported_relation_reason(instruction_index, relation));
    }

    let required = match relation.reference {
        SemanticPreviousReference::PreviousOne => 1,
        SemanticPreviousReference::PreviousTwo => 2,
    };
    let dependency_instruction_indices =
        relation_dependency_instruction_indices(instruction_index, relation.reference);
    if dependency_instruction_indices.len() != required {
        return Err(ScoreFieldGap::UnavailableRelationReference {
            kind: relation.kind,
            reference: relation.reference,
            dependency_instruction_indices: Vec::new(),
        });
    }
    let prior_origins = instruction_origins.rev().take(required).collect::<Vec<_>>();
    let actual_dependencies_match = {
        let origins = &prior_origins;
        origins.len() == required
            && origins
                .iter()
                .rev()
                .zip(&dependency_instruction_indices)
                .all(|(origin, expected_index)| {
                    matches!(
                        origin,
                        ScoreInstructionOrigin::SourceInstruction { instruction_index }
                            if instruction_index == expected_index
                    )
                })
    };
    if !actual_dependencies_match {
        return Err(ScoreFieldGap::UnavailableRelationReference {
            kind: relation.kind,
            reference: relation.reference,
            dependency_instruction_indices,
        });
    }
    let kind = match relation.kind {
        SemanticRelationKind::NotTouching => RelationType::NotTouching,
        SemanticRelationKind::Between => RelationType::Between,
        SemanticRelationKind::Connected => RelationType::Connected,
        SemanticRelationKind::Touching => RelationType::Touching,
        SemanticRelationKind::Along => RelationType::Along,
        SemanticRelationKind::Cutting => RelationType::Cutting,
        SemanticRelationKind::RestingOn => RelationType::RestingOn,
        SemanticRelationKind::Inside => RelationType::Inside,
        SemanticRelationKind::Overlapping => RelationType::Overlapping,
        SemanticRelationKind::Crossing => RelationType::Crossing,
        SemanticRelationKind::Mirrored => {
            return Err(unsupported_relation_reason(instruction_index, relation));
        }
    };
    let mut checked = checked_object_relation(
        kind,
        input,
        target_instruction_index.expect("verified original dependency has a delivered target"),
        prior,
    )
    .ok_or_else(|| unsupported_relation_reason(instruction_index, relation))?;
    if (relation.target_endpoint.is_some() || relation.target_path_selection.is_some())
        && (relation.target_endpoint.is_some() && relation.target_path_selection.is_some()
            || kind != RelationType::Connected
            || !prior.is_some_and(|(primitive, _)| {
                matches!(primitive, Primitive::Line | Primitive::Arc)
                    // A free line's ends are in the Score; its middle is not.
                    || (primitive == Primitive::FreeLine
                        && relation.target_path_selection.is_none())
            }))
    {
        return Err(unsupported_relation_reason(instruction_index, relation));
    }
    checked.target_endpoint = relation.target_endpoint;
    checked.target_path_position = relation
        .target_path_selection
        .map(inku_score::TargetPathPosition::Selection);
    Ok(checked)
}

#[derive(Clone, Debug)]
struct AppearanceOmission {
    reason: ScoreFieldGap,
    field: ScoreAppearanceField,
    resolution: ScoreAppearanceResolution,
}

#[derive(Clone, Debug)]
struct InstructionFieldOmission {
    reason: ScoreFieldGap,
    field: ScoreInstructionField,
}

#[derive(Clone, Debug)]
struct InstructionLoweringAttempt<T = Instruction> {
    instruction: Option<T>,
    appearance_omissions: Vec<AppearanceOmission>,
    instruction_field_omissions: Vec<InstructionFieldOmission>,
    remaining_gaps: Vec<ScoreFieldGap>,
}

fn lower_projected_instruction(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
) -> InstructionLoweringAttempt {
    resolve_projected_instruction(input, context, lower_complete_instruction)
}

fn resolve_projected_instruction<'a, T>(
    input: ScoreLoweringInput<'a>,
    context: ScoreLoweringContext,
    mut resolve: impl FnMut(
        ScoreLoweringInput<'a>,
        ScoreLoweringContext,
    ) -> Result<T, Vec<ScoreFieldGap>>,
) -> InstructionLoweringAttempt<T> {
    let first_gaps = match resolve(input, context) {
        Ok(instruction) => {
            return InstructionLoweringAttempt {
                instruction: Some(instruction),
                appearance_omissions: Vec::new(),
                instruction_field_omissions: Vec::new(),
                remaining_gaps: size_recovery_diagnostic(input, context)
                    .into_iter()
                    .collect(),
            };
        }
        Err(gaps) => gaps,
    };
    let appearance_fields = first_gaps
        .iter()
        .filter_map(appearance_field_for_gap)
        .collect::<Vec<_>>();
    let surface_quality_survives = input.surface.is_some()
        && !appearance_fields.contains(&ScoreAppearanceField::SurfaceQuality);
    let mut projected = input;
    let mut appearance_omissions = Vec::new();
    let mut instruction_field_omissions = Vec::new();
    let mut remaining_gaps = Vec::new();
    for reason in first_gaps {
        if let Some(field) = appearance_field_for_gap(&reason) {
            omit_appearance_field(&mut projected, field);
            let resolution = resolution_for_gap(&reason, field, surface_quality_survives);
            appearance_omissions.push(AppearanceOmission {
                reason,
                field,
                resolution,
            });
        } else if matches!(
            reason,
            ScoreFieldGap::UnsupportedFade | ScoreFieldGap::FadeDirectionOffAxis
        ) && single_fade_candidate(input)
        {
            projected.fade = None;
            instruction_field_omissions.push(InstructionFieldOmission {
                reason,
                field: ScoreInstructionField::FadeWithin,
            });
        } else if let Some(field) = instruction_field_for_gap(&reason) {
            omit_instruction_field(&mut projected, field);
            instruction_field_omissions.push(InstructionFieldOmission { reason, field });
        } else {
            remaining_gaps.push(reason);
        }
    }
    if !remaining_gaps.is_empty() {
        return InstructionLoweringAttempt {
            instruction: None,
            appearance_omissions,
            instruction_field_omissions,
            remaining_gaps,
        };
    }
    match resolve(projected, context) {
        Ok(instruction) => InstructionLoweringAttempt {
            instruction: Some(instruction),
            appearance_omissions,
            instruction_field_omissions,
            remaining_gaps: size_recovery_diagnostic(projected, context)
                .into_iter()
                .collect(),
        },
        Err(gaps) => InstructionLoweringAttempt {
            instruction: None,
            appearance_omissions,
            instruction_field_omissions,
            remaining_gaps: gaps,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn lower_source_instruction_with_policy(
    instruction_index: usize,
    instruction: &SemanticInstruction,
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
    instructions: &mut Vec<Instruction>,
    instruction_origins: &mut Vec<ScoreInstructionOrigin>,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) {
    let attempt = lower_projected_instruction(input, context);
    for omission in attempt.appearance_omissions {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(instruction_index, instruction, &omission.reason),
            disposition: diagnostic_disposition(
                error_policy,
                &omission.reason,
                ScoreOmissionUnit::AppearanceField {
                    field: omission.field,
                },
                Some(omission.resolution),
            ),
            reason: omission.reason,
        });
    }
    for omission in attempt.instruction_field_omissions {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(instruction_index, instruction, &omission.reason),
            disposition: diagnostic_disposition(
                error_policy,
                &omission.reason,
                ScoreOmissionUnit::InstructionField {
                    field: omission.field,
                },
                None,
            ),
            reason: omission.reason,
        });
    }
    for reason in attempt.remaining_gaps {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(instruction_index, instruction, &reason),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                ScoreOmissionUnit::SourceInstruction { instruction_index },
                None,
            ),
            reason,
        });
    }
    if let Some(score_instruction) = attempt.instruction {
        instructions.push(score_instruction);
        instruction_origins.push(ScoreInstructionOrigin::SourceInstruction { instruction_index });
    }
}

#[allow(clippy::too_many_arguments)]
fn lower_source_relation_instruction_with_policy(
    instruction_index: usize,
    instruction: &SemanticInstruction,
    input: ScoreLoweringInput<'_>,
    relation: Relation,
    context: ScoreLoweringContext,
    error_policy: ScoreErrorPolicy,
    instructions: &mut Vec<Instruction>,
    instruction_origins: &mut Vec<ScoreInstructionOrigin>,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) {
    let attempt = lower_projected_instruction(input, context);
    for omission in attempt.appearance_omissions {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(instruction_index, instruction, &omission.reason),
            disposition: diagnostic_disposition(
                error_policy,
                &omission.reason,
                ScoreOmissionUnit::AppearanceField {
                    field: omission.field,
                },
                Some(omission.resolution),
            ),
            reason: omission.reason,
        });
    }
    for omission in attempt.instruction_field_omissions {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(instruction_index, instruction, &omission.reason),
            disposition: diagnostic_disposition(
                error_policy,
                &omission.reason,
                ScoreOmissionUnit::InstructionField {
                    field: omission.field,
                },
                None,
            ),
            reason: omission.reason,
        });
    }
    for reason in attempt.remaining_gaps {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: source_owner_for_gap(instruction_index, instruction, &reason),
            disposition: diagnostic_disposition(
                error_policy,
                &reason,
                ScoreOmissionUnit::RelationInstruction { instruction_index },
                None,
            ),
            reason,
        });
    }
    if let Some(mut score_instruction) = attempt.instruction {
        score_instruction.relation = Some(relation);
        instructions.push(score_instruction);
        instruction_origins.push(ScoreInstructionOrigin::SourceInstruction { instruction_index });
    }
}

fn diagnostic_disposition(
    _error_policy: ScoreErrorPolicy,
    reason: &ScoreFieldGap,
    unit: ScoreOmissionUnit,
    appearance_resolution: Option<ScoreAppearanceResolution>,
) -> ScoreDiagnosticDisposition {
    if matches!(reason, ScoreFieldGap::ConflictingSizeSpecifications { .. }) {
        return ScoreDiagnosticDisposition::Recovered;
    }
    if !reason.is_integrity_failure() {
        ScoreDiagnosticDisposition::Omitted {
            unit,
            appearance_resolution,
        }
    } else {
        ScoreDiagnosticDisposition::Stopped
    }
}

const fn relation_diagnostic_disposition() -> ScoreDiagnosticDisposition {
    ScoreDiagnosticDisposition::RelationOmitted
}

fn appearance_field_for_gap(gap: &ScoreFieldGap) -> Option<ScoreAppearanceField> {
    match gap {
        ScoreFieldGap::UnsupportedColorIdentity { .. } => Some(ScoreAppearanceField::Color),
        ScoreFieldGap::UnsupportedTouchIdentity { .. } => Some(ScoreAppearanceField::Touch),
        ScoreFieldGap::UnsupportedContinuityIdentity { .. }
        | ScoreFieldGap::UnsupportedContinuityWithoutLine { .. } => {
            Some(ScoreAppearanceField::Continuity)
        }
        ScoreFieldGap::UnsupportedSurfaceIdentity { .. }
        | ScoreFieldGap::UnsupportedSurfaceBrushmarks { .. }
        | ScoreFieldGap::UnsupportedSurfaceWithoutFace { .. } => {
            Some(ScoreAppearanceField::SurfaceQuality)
        }
        ScoreFieldGap::UnsupportedSurfaceIntensity { .. }
        | ScoreFieldGap::UnsupportedSurfaceIntensityForDigital { .. } => {
            Some(ScoreAppearanceField::SurfaceIntensity)
        }
        // One diagnostic serves both fields; the word's id says which one.
        ScoreFieldGap::UnsupportedSurfaceFineness { id, .. }
            if matches!(id.as_str(), "packed" | "sparse") =>
        {
            Some(ScoreAppearanceField::SurfaceDensity)
        }
        ScoreFieldGap::UnsupportedSurfaceFineness { .. } => {
            Some(ScoreAppearanceField::SurfaceFineness)
        }
        ScoreFieldGap::UnsupportedSurfaceUnderlayer { .. } => {
            Some(ScoreAppearanceField::SurfaceUnderlayer)
        }
        ScoreFieldGap::UnsupportedProcess { .. } => Some(ScoreAppearanceField::Process),
        _ => None,
    }
}

fn instruction_field_for_gap(gap: &ScoreFieldGap) -> Option<ScoreInstructionField> {
    match gap {
        ScoreFieldGap::UnsupportedLayoutDirection { .. } => {
            Some(ScoreInstructionField::LayoutDirection)
        }
        ScoreFieldGap::FluctuationAmplitudeWithoutQuality { .. } => {
            Some(ScoreInstructionField::FluctuationAmplitude)
        }
        ScoreFieldGap::UnsupportedFluctuationOnPoint { .. } => {
            Some(ScoreInstructionField::Fluctuation)
        }
        ScoreFieldGap::UnsupportedInkSpreadForTechnicalPen { .. } => {
            Some(ScoreInstructionField::InkSpread)
        }
        _ => None,
    }
}

fn omit_appearance_field(input: &mut ScoreLoweringInput<'_>, field: ScoreAppearanceField) {
    match field {
        ScoreAppearanceField::Color => input.color = None,
        ScoreAppearanceField::Touch => input.touch = None,
        ScoreAppearanceField::Continuity => input.continuity = None,
        ScoreAppearanceField::SurfaceQuality => input.surface = None,
        ScoreAppearanceField::SurfaceIntensity => input.surface_intensity = None,
        ScoreAppearanceField::SurfaceFineness => input.surface_fineness = None,
        ScoreAppearanceField::SurfaceDensity => input.surface_density = None,
        ScoreAppearanceField::SurfaceUnderlayer => input.surface_underlayer = None,
        ScoreAppearanceField::Process => input.surface_process = None,
    }
}

fn omit_instruction_field(input: &mut ScoreLoweringInput<'_>, field: ScoreInstructionField) {
    match field {
        ScoreInstructionField::FadeWithin => input.fade = None,
        ScoreInstructionField::LayoutDirection => input.layout_direction = None,
        ScoreInstructionField::FluctuationAmplitude => input.fluctuation[0] = None,
        ScoreInstructionField::InkSpread => input.ink_spread = None,
        ScoreInstructionField::Fluctuation => input.fluctuation = [None; 3],
    }
}

fn default_resolution(
    field: ScoreAppearanceField,
    surface_quality_survives: bool,
) -> ScoreAppearanceResolution {
    match field {
        ScoreAppearanceField::Color => ScoreAppearanceResolution::ContrastColor,
        ScoreAppearanceField::Touch => ScoreAppearanceResolution::Pen,
        ScoreAppearanceField::Continuity => ScoreAppearanceResolution::Solid,
        ScoreAppearanceField::SurfaceQuality => ScoreAppearanceResolution::Filled,
        ScoreAppearanceField::SurfaceIntensity if surface_quality_survives => {
            ScoreAppearanceResolution::PreserveExplicitSurfaceQuality
        }
        ScoreAppearanceField::SurfaceIntensity => ScoreAppearanceResolution::Filled,
        ScoreAppearanceField::SurfaceFineness
        | ScoreAppearanceField::SurfaceDensity
        | ScoreAppearanceField::SurfaceUnderlayer
            if surface_quality_survives =>
        {
            ScoreAppearanceResolution::PreserveExplicitSurfaceQuality
        }
        ScoreAppearanceField::SurfaceFineness
        | ScoreAppearanceField::SurfaceDensity
        | ScoreAppearanceField::SurfaceUnderlayer
        | ScoreAppearanceField::Process => ScoreAppearanceResolution::Unchanged,
    }
}

/// What takes an omitted word's place. The brushmarks word on a mark without a
/// face (DDL 25) leaves the mark as written, without a surface, where another
/// omitted surface quality fills a closed shape.
fn resolution_for_gap(
    reason: &ScoreFieldGap,
    field: ScoreAppearanceField,
    surface_quality_survives: bool,
) -> ScoreAppearanceResolution {
    if matches!(
        reason,
        ScoreFieldGap::UnsupportedSurfaceBrushmarks { .. }
            | ScoreFieldGap::UnsupportedSurfaceWithoutFace { .. }
    ) {
        ScoreAppearanceResolution::Unchanged
    } else {
        default_resolution(field, surface_quality_survives)
    }
}

fn source_owner_for_gap(
    instruction_index: usize,
    instruction: &SemanticInstruction,
    gap: &ScoreFieldGap,
) -> ScoreDiagnosticOwner {
    let field = appearance_field_for_gap(gap);
    let spans = if matches!(gap, ScoreFieldGap::ConflictingSizeSpecifications { .. }) {
        let entity = &instruction.entity;
        let mut spans = entity
            .explicit_geometry
            .iter()
            .chain(&entity.additional_explicit_geometries)
            .map(|geometry| geometry.source().span)
            .chain(
                entity
                    .relative_scale
                    .iter()
                    .chain(&entity.additional_relative_scales)
                    .map(|scale| scale.provenance.span),
            )
            .chain(
                entity
                    .proportion
                    .width_extent
                    .iter()
                    .chain(&entity.additional_width_extents)
                    .map(|term| term.provenance.source.span),
            )
            .collect::<Vec<_>>();
        spans.sort_by_key(|span| (span.start_byte, span.end_byte));
        spans
    } else {
        vec![source_span_for_gap(instruction, gap, field)]
    };
    ScoreDiagnosticOwner::SourceInstruction {
        instruction_index,
        field,
        spans,
    }
}

fn source_span_for_gap(
    instruction: &SemanticInstruction,
    gap: &ScoreFieldGap,
    field: Option<ScoreAppearanceField>,
) -> SourceSpan {
    if let Some(field) = field {
        return source_span_for_appearance(instruction, field)
            .unwrap_or(instruction.entity.head.source().span);
    }
    match gap {
        ScoreFieldGap::ExactCountZero { .. }
        | ScoreFieldGap::ExactCountExceedsScoreRange { .. }
        | ScoreFieldGap::RepeatedCountUnsupported { .. } => instruction
            .entity
            .quantity
            .as_ref()
            .map(|quantity| quantity.provenance.span),
        ScoreFieldGap::UnsupportedActionIdentity { .. } | ScoreFieldGap::MissingPlaceAction => {
            instruction
                .action
                .as_ref()
                .map(|action| action.provenance.source.span)
        }
        ScoreFieldGap::UnsupportedNumericSegment | ScoreFieldGap::NumericSegmentConflict => {
            instruction
                .entity
                .numeric_segment
                .as_ref()
                .map(|segment| segment.source().span)
        }
        ScoreFieldGap::UnsupportedFade | ScoreFieldGap::FadeDirectionOffAxis => instruction
            .entity
            .fade
            .as_ref()
            .map(|fade| fade.source().span),
        ScoreFieldGap::UnsupportedColorShift | ScoreFieldGap::ColorShiftLongerThanCount => {
            instruction
                .sequence
                .as_ref()
                .map(|sequence| sequence.operator.provenance.source.span)
        }
        ScoreFieldGap::NamedAndNumericPositionConflict
        | ScoreFieldGap::UnsupportedNamedPosition
        | ScoreFieldGap::UnsupportedNumericRange
        | ScoreFieldGap::MissingNumericPosition
        | ScoreFieldGap::PositionOutOfRange
        | ScoreFieldGap::GeometryExtentOutOfBounds => instruction
            .position
            .as_ref()
            .map(|position| position.provenance.source.span)
            .or_else(|| {
                instruction
                    .entity
                    .numeric_position
                    .as_ref()
                    .map(|position| position.source().span)
            })
            .or_else(|| {
                instruction
                    .entity
                    .numeric_range
                    .as_ref()
                    .map(|range| range.source().span)
            })
            .or_else(|| {
                instruction
                    .entity
                    .numeric_segment
                    .as_ref()
                    .map(|segment| segment.source().span)
            }),
        ScoreFieldGap::NonPositiveDimension
        | ScoreFieldGap::GeometryRepresentationLimit
        | ScoreFieldGap::GeometryDimensionMismatch { .. }
        | ScoreFieldGap::ShapeConstraintMismatch { .. }
        | ScoreFieldGap::UnsupportedPrimitiveForExplicitGeometry { .. } => instruction
            .entity
            .explicit_geometry
            .as_ref()
            .map(|geometry| geometry.source().span),
        ScoreFieldGap::UnsupportedAngleIdentity { .. }
        | ScoreFieldGap::UnsupportedAngleForPrimitive { .. } => instruction
            .entity
            .angle
            .as_ref()
            .map(|angle| angle.provenance.source.span)
            .or_else(|| {
                instruction
                    .entity
                    .numeric_angle
                    .as_ref()
                    .map(|angle| angle.source().span)
            }),
        ScoreFieldGap::UnsupportedLayoutDirection { .. } => instruction
            .layout_direction
            .as_ref()
            .map(|term| term.provenance.source.span),
        ScoreFieldGap::FluctuationAmplitudeWithoutQuality { .. } => instruction
            .entity
            .fluctuation
            .amplitude
            .as_ref()
            .map(|term| term.provenance.source.span),
        ScoreFieldGap::UnsupportedFluctuationOnPoint { .. } => {
            let fluctuation = &instruction.entity.fluctuation;
            fluctuation
                .quality
                .as_ref()
                .or(fluctuation.amplitude.as_ref())
                .or(fluctuation.frequency.as_ref())
                .map(|term| term.provenance.source.span)
        }
        ScoreFieldGap::UnsupportedInkSpreadForTechnicalPen { .. } => instruction
            .entity
            .fluctuation
            .spread
            .as_ref()
            .map(|term| term.provenance.source.span),
        _ => None,
    }
    .unwrap_or(instruction.entity.head.source().span)
}

fn source_span_for_appearance(
    instruction: &SemanticInstruction,
    field: ScoreAppearanceField,
) -> Option<SourceSpan> {
    match field {
        ScoreAppearanceField::Color => instruction.entity.color.as_ref(),
        ScoreAppearanceField::Touch => instruction.entity.touch.as_ref(),
        ScoreAppearanceField::Continuity => instruction.entity.continuity.as_ref(),
        ScoreAppearanceField::SurfaceQuality => instruction.entity.surface.quality.as_ref(),
        ScoreAppearanceField::SurfaceIntensity => instruction.entity.surface.intensity.as_ref(),
        ScoreAppearanceField::SurfaceFineness => instruction.entity.surface.fineness.as_ref(),
        ScoreAppearanceField::SurfaceDensity => instruction.entity.surface.density.as_ref(),
        ScoreAppearanceField::SurfaceUnderlayer => instruction.entity.surface.underlayer.as_ref(),
        ScoreAppearanceField::Process => instruction.entity.surface.process.as_ref(),
    }
    .map(|term| term.provenance.source.span)
}

fn macro_invocation_owner(
    source_instruction_index: usize,
    head: &SemanticMacroInvocationHead,
    field: Option<ScoreAppearanceField>,
) -> ScoreDiagnosticOwner {
    ScoreDiagnosticOwner::MacroInvocation {
        source_instruction_index,
        invocation_ordinal: head.provenance.ordinal,
        field,
        spans: vec![head.provenance.source.span],
    }
}

fn macro_caller_owner(
    source_instruction_index: usize,
    instruction: &SemanticInstruction,
    head: &SemanticMacroInvocationHead,
    field: ScoreAppearanceField,
) -> ScoreDiagnosticOwner {
    ScoreDiagnosticOwner::MacroInvocation {
        source_instruction_index,
        invocation_ordinal: head.provenance.ordinal,
        field: Some(field),
        spans: vec![
            source_span_for_appearance(instruction, field).unwrap_or(head.provenance.source.span),
        ],
    }
}

fn macro_caller_field_owner(
    source_instruction_index: usize,
    instruction: &SemanticInstruction,
    head: &SemanticMacroInvocationHead,
    field: ScoreMacroCallerField,
) -> ScoreDiagnosticOwner {
    let span = match field {
        ScoreMacroCallerField::Action => instruction
            .action
            .as_ref()
            .map(|term| term.provenance.source.span),
        _ => None,
    }
    .unwrap_or(head.provenance.source.span);
    ScoreDiagnosticOwner::MacroInvocation {
        source_instruction_index,
        invocation_ordinal: head.provenance.ordinal,
        field: None,
        spans: vec![span],
    }
}

fn macro_invocation_unit(
    source_instruction_index: usize,
    head: &SemanticMacroInvocationHead,
) -> ScoreOmissionUnit {
    ScoreOmissionUnit::MacroInvocation {
        source_instruction_index,
        invocation_ordinal: head.provenance.ordinal,
    }
}

fn macro_caller_field_unit(
    source_instruction_index: usize,
    head: &SemanticMacroInvocationHead,
    field: ScoreMacroCallerField,
) -> ScoreOmissionUnit {
    ScoreOmissionUnit::MacroCallerField {
        source_instruction_index,
        invocation_ordinal: head.provenance.ordinal,
        field,
    }
}

fn append_macro_invocation_diagnostic(
    source_instruction_index: usize,
    head: &SemanticMacroInvocationHead,
    reason: ScoreFieldGap,
    error_policy: ScoreErrorPolicy,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) {
    diagnostics.push(ScoreLoweringDiagnostic {
        owner: macro_invocation_owner(source_instruction_index, head, None),
        disposition: diagnostic_disposition(
            error_policy,
            &reason,
            macro_invocation_unit(source_instruction_index, head),
            None,
        ),
        reason,
    });
}

fn generated_owner(
    source_instruction_index: usize,
    provenance: &GeneratedNodeProvenance,
    key: Option<String>,
) -> ScoreDiagnosticOwner {
    ScoreDiagnosticOwner::GeneratedNode {
        source_instruction_index,
        invocation_ordinal: provenance.invocation.invocation_ordinal,
        expansion_path: provenance.expansion_path.clone(),
        generated_ordinal: provenance.generated_ordinal,
        key,
        spans: vec![provenance.invocation.source_span],
    }
}

fn macro_emit_unit(
    source_instruction_index: usize,
    provenance: &GeneratedNodeProvenance,
) -> ScoreOmissionUnit {
    ScoreOmissionUnit::MacroEmit {
        source_instruction_index,
        invocation_ordinal: provenance.invocation.invocation_ordinal,
        expansion_path: provenance.expansion_path.clone(),
        generated_ordinal: provenance.generated_ordinal,
    }
}

fn macro_key_for_appearance(field: ScoreAppearanceField) -> Option<&'static str> {
    match field {
        ScoreAppearanceField::Color => Some("color"),
        ScoreAppearanceField::Touch => Some("touch"),
        ScoreAppearanceField::Continuity => Some("continuity"),
        ScoreAppearanceField::SurfaceQuality => Some("surface"),
        ScoreAppearanceField::SurfaceIntensity => Some("surface_intensity"),
        // A Macro emits no fineness or underlayer (DDL 24).
        ScoreAppearanceField::SurfaceFineness
        | ScoreAppearanceField::SurfaceDensity
        | ScoreAppearanceField::SurfaceUnderlayer
        | ScoreAppearanceField::Process => None,
    }
}

fn macro_key_for_gap(gap: &ScoreFieldGap) -> Option<String> {
    match gap {
        ScoreFieldGap::MissingMacroEmitField { key }
        | ScoreFieldGap::UnknownMacroEmitField { key }
        | ScoreFieldGap::MacroEmitFieldTypeMismatch { key }
        | ScoreFieldGap::MacroEmitIntegerOutOfRange { key, .. }
        | ScoreFieldGap::MacroEmitFieldCategoryMismatch { key, .. }
        | ScoreFieldGap::UnsupportedMacroEmitIdentity { key, .. } => Some(key.clone()),
        ScoreFieldGap::UnsupportedPrimitiveIdentity { .. }
        | ScoreFieldGap::UnsupportedPrimitiveForExplicitGeometry { .. } => Some("shape".to_owned()),
        ScoreFieldGap::UnsupportedColorIdentity { .. }
        | ScoreFieldGap::MissingColor
        | ScoreFieldGap::MissingResolvedPaletteContext => Some("color".to_owned()),
        ScoreFieldGap::UnsupportedTouchIdentity { .. } | ScoreFieldGap::MissingTouch => {
            Some("touch".to_owned())
        }
        ScoreFieldGap::UnsupportedContinuityIdentity { .. }
        | ScoreFieldGap::UnsupportedContinuityWithoutLine { .. }
        | ScoreFieldGap::MissingContinuity => Some("continuity".to_owned()),
        ScoreFieldGap::UnsupportedSurfaceIdentity { .. }
        | ScoreFieldGap::UnsupportedSurfaceBrushmarks { .. }
        | ScoreFieldGap::UnsupportedSurfaceWithoutFace { .. }
        | ScoreFieldGap::MissingEmptySurface => Some("surface".to_owned()),
        ScoreFieldGap::UnsupportedSurfaceIntensity { .. }
        | ScoreFieldGap::UnsupportedSurfaceIntensityForDigital { .. } => {
            Some("surface_intensity".to_owned())
        }
        ScoreFieldGap::UnsupportedInkSpreadForTechnicalPen { .. } => Some("ink_spread".to_owned()),
        ScoreFieldGap::UnsupportedActionIdentity { .. } | ScoreFieldGap::MissingPlaceAction => {
            Some("movement".to_owned())
        }
        ScoreFieldGap::UnsupportedAngleIdentity { .. }
        | ScoreFieldGap::UnsupportedAngleForPrimitive { .. } => Some("angle".to_owned()),
        ScoreFieldGap::UnsupportedLayoutDirection { .. } => Some("layout_direction".to_owned()),
        ScoreFieldGap::MissingNumericPosition
        | ScoreFieldGap::UnsupportedNamedPosition
        | ScoreFieldGap::UnsupportedNumericRange
        | ScoreFieldGap::UnsupportedNumericSegment => Some("place".to_owned()),
        ScoreFieldGap::ExactCountZero { .. }
        | ScoreFieldGap::ExactCountExceedsScoreRange { .. }
        | ScoreFieldGap::RepeatedCountUnsupported { .. }
        | ScoreFieldGap::MissingExactCount => Some("count".to_owned()),
        _ => None,
    }
}

fn appearance_field_for_macro_projection_gap(gap: &ScoreFieldGap) -> Option<ScoreAppearanceField> {
    let key = match gap {
        ScoreFieldGap::MacroEmitFieldTypeMismatch { key }
        | ScoreFieldGap::MacroEmitFieldCategoryMismatch { key, .. }
        | ScoreFieldGap::UnsupportedMacroEmitIdentity { key, .. } => key.as_str(),
        _ => return None,
    };
    match key {
        "color" => Some(ScoreAppearanceField::Color),
        "touch" => Some(ScoreAppearanceField::Touch),
        "continuity" => Some(ScoreAppearanceField::Continuity),
        "surface" => Some(ScoreAppearanceField::SurfaceQuality),
        "surface_intensity" => Some(ScoreAppearanceField::SurfaceIntensity),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SemanticInputIdentity<'a> {
    category: &'a str,
    id: &'a str,
}

impl<'a> From<&'a SemanticIdentity> for SemanticInputIdentity<'a> {
    fn from(identity: &'a SemanticIdentity) -> Self {
        Self {
            category: &identity.category,
            id: &identity.id,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum FillTargetInput<'a> {
    Canvas(&'a crate::SourceOccurrence),
    Shape {
        instruction: &'a SemanticInstruction,
        source_instruction_index: usize,
    },
    Invalid,
}

#[derive(Clone, Copy, Debug, Default)]
struct ScoreLoweringInput<'a> {
    stroke_width: Option<[crate::ExactFraction; 2]>,
    follow_path: bool,
    fill_target: Option<FillTargetInput<'a>>,
    group_region: Option<[f64; 4]>,
    generated_position: Option<crate::geometry::ExactPosition>,
    generated_geometries: [Option<crate::geometry::ExactGeometry>; 6],
    proportion_width_extent: Option<SemanticInputIdentity<'a>>,
    proportion_arc_form: Option<SemanticInputIdentity<'a>>,
    additional_relative_scales: &'a [crate::SemanticRelativeScale],
    additional_explicit_geometries: &'a [SemanticExplicitGeometry],
    additional_width_extents: &'a [crate::SemanticTerm],
    shape_constraint: Option<crate::ShapeConstraint>,
    proportion_aspect: Option<SemanticInputIdentity<'a>>,
    primitive: SemanticInputIdentity<'a>,
    object_aspect: Option<(u8, u8)>,
    count: Option<u64>,
    color: Option<SemanticInputIdentity<'a>>,
    color_cycle: &'a [crate::SemanticTerm],
    touch: Option<SemanticInputIdentity<'a>>,
    continuity: Option<SemanticInputIdentity<'a>>,
    surface: Option<SemanticInputIdentity<'a>>,
    surface_intensity: Option<SemanticInputIdentity<'a>>,
    /// A fineness word (きめ, DDL 24): the size or the spacing of a named
    /// texture's units on a closed shape.
    surface_fineness: Option<SemanticInputIdentity<'a>>,
    /// A packing word (密な・疎な, DDL 24): how many units a named texture lays
    /// on a closed shape, apart from their size.
    surface_density: Option<SemanticInputIdentity<'a>>,
    /// An underlayer word (したじ, DDL 24): the tool's paint under a named
    /// texture on a closed shape.
    surface_underlayer: Option<SemanticInputIdentity<'a>>,
    /// A process word (こうてい: 削り跡・塗り残し・重ね描き): how the mark's
    /// making shows (Score 0.25.0).
    surface_process: Option<SemanticInputIdentity<'a>>,
    thinness: Option<CoreModifierValue>,
    action: Option<SemanticInputIdentity<'a>>,
    numeric_position: Option<&'a SemanticNumericPosition>,
    numeric_range: Option<&'a crate::SemanticNumericRange>,
    numeric_segment: Option<&'a crate::SemanticNumericSegment>,
    has_named_position: bool,
    named_position: Option<SemanticInputIdentity<'a>>,
    explicit_geometry: Option<&'a SemanticExplicitGeometry>,
    relative_scale: Option<CoreModifierValue>,
    angle: Option<SemanticInputIdentity<'a>>,
    /// The degrees written in numbers (stage B-4a); exclusive with `angle`.
    numeric_angle: Option<&'a crate::SemanticNumericAngle>,
    /// The way the marks fade, written in words (DDL 23).
    fade: Option<crate::FadeDirection>,
    /// The color sequence shifts once through its items instead of repeating
    /// them (DDL 23).
    color_shift: bool,
    angle_context: Option<ScoreAngleContext<'a>>,
    layout_direction: Option<SemanticInputIdentity<'a>>,
    fluctuation: [Option<SemanticInputIdentity<'a>>; 3],
    ink_spread: Option<SemanticInputIdentity<'a>>,
    has_unsupported_meaning: bool,
}

impl<'a> ScoreLoweringInput<'a> {
    fn position_authority(self) -> ConnectedPositionAuthority {
        if self.exact_position().is_some() || self.numeric_segment.is_some() {
            ConnectedPositionAuthority::NumericFixed
        } else {
            ConnectedPositionAuthority::NamedMovable
        }
    }

    /// The range this input's position denotes: numbers written by the
    /// author, a position word, or nothing.
    fn range_source(self) -> crate::geometry::RangeSource<'a> {
        match self.numeric_range {
            Some(range) => crate::geometry::RangeSource::Numeric(range),
            None => crate::geometry::RangeSource::from_named(
                self.named_position.map(|position| position.id),
            ),
        }
    }

    fn exact_position(self) -> Option<crate::geometry::ExactPosition> {
        self.numeric_position
            .map(Into::into)
            .or(self.generated_position)
    }
    fn exact_geometry(self) -> Option<crate::geometry::ExactGeometry> {
        self.explicit_geometry
            .map(Into::into)
            .or_else(|| self.generated_geometries.into_iter().flatten().next())
    }
}

fn lower_complete_instruction(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
) -> Result<Instruction, Vec<ScoreFieldGap>> {
    if input
        .action
        .is_some_and(|action| action.category == "movement" && action.id == "fill")
    {
        // Even count one needs the region clip contract. Validate the same plan
        // without pretending that the current un-clipped Score can carry it.
        resolve_fill_plan(input, context)?;
        return Err(vec![ScoreFieldGap::FillRequiresRegionMaterialization]);
    }
    let resolved = resolve_complete_object(input, context, false)?;
    let geometric = match resolved.placement {
        ScorePlacement::Numeric(position) => lower_numeric_geometry(
            resolved.primitive,
            resolved.dimensions,
            position,
            context.canvas_format,
            resolved.rotation,
        ),
        ScorePlacement::Named(region) => {
            lower_named_geometry(resolved.dimensions, region, context.canvas_format)
        }
        ScorePlacement::Segment(ends) => lower_segment_geometry(ends),
    }
    .map_err(|gap| vec![gap])?;
    let mut instruction = instruction_from_resolved_geometry(
        resolved.primitive,
        resolved.dimensions,
        resolved.arc_form,
        resolved.rotation,
        resolved.appearance,
        geometric,
    );
    instruction.fade_within = resolved.fade_within;
    set_width(
        &mut instruction,
        input.stroke_width.map(|w| w.map(fraction_value)),
    );
    if let Some(seg) = input.numeric_segment.filter(|s| !s.via.is_empty()) {
        let mut points = vec![instruction.from_.unwrap()];
        points.extend(
            seg.via
                .iter()
                .map(|[x, y]| Point::new(fraction_value(*x), fraction_value(*y))),
        );
        points.push(instruction.to.unwrap());
        attach_path(
            &mut instruction,
            points,
            canvas_domain(context).map_err(|e| vec![e])?,
        )
        .map_err(|e| vec![e])?;
    }
    Ok(instruction)
}

/// Lower one already-resolved body template without reading or resolving source again.
/// A fill's region owns its placement; the neutral local anchor is translated by
/// the performer, and is never promoted to an explicit source position.
pub(crate) fn lower_resolved_object_template(
    object: &ObjectPlacementPlan,
    context: ScoreLoweringContext,
) -> Result<Instruction, ScoreFieldGap> {
    let geometric = if matches!(
        object.recipe,
        PlacementRecipe::FillUniformInRegionAndClip { .. }
    ) {
        lower_named_geometry(object.dimensions, [0.5; 4], context.canvas_format)?
    } else if let (Some(ends), PlacementRecipe::Place) = (object.segment, &object.recipe) {
        // One line between two points; its anchor is their middle, so the
        // performer leaves it where it is.
        lower_segment_geometry(ends)?
    } else {
        match &object.anchor {
            ObjectAnchor::Numeric(position) => lower_numeric_geometry(
                object.primitive,
                object.dimensions,
                position.as_ref().into(),
                context.canvas_format,
                object.angle,
            )?,
            ObjectAnchor::GeneratedNumeric(position) => lower_numeric_geometry(
                object.primitive,
                object.dimensions,
                *position,
                context.canvas_format,
                object.angle,
            )?,
            ObjectAnchor::Named(region) => {
                lower_named_geometry(object.dimensions, *region, context.canvas_format)?
            }
        }
    };
    let mut instruction = instruction_from_resolved_geometry(
        object.primitive,
        object.dimensions,
        object.arc_form,
        object.angle,
        object.appearance.clone(),
        geometric,
    );
    set_width(&mut instruction, object.stroke_width);
    instruction.fade_within = object.fade_within;
    if let Some(points) = &object.stroke_path {
        attach_path(&mut instruction, points.clone(), object.domain)?;
    }
    Ok(instruction)
}

/// A written width is a line's own width, or the width of the ring a circle, an
/// ellipse or an arc is painted as (I-875).
fn set_width(instruction: &mut Instruction, width: Option<[f64; 2]>) {
    if matches!(instruction.primitive, Primitive::Line | Primitive::FreeLine) {
        instruction.stroke_width = width;
    } else {
        instruction.outline_width = width.map(|[width, _]| width);
    }
}

fn fraction_value(v: crate::ExactFraction) -> f64 {
    v.numerator() as f64 / v.denominator() as f64
}

fn attach_path(
    instruction: &mut Instruction,
    points: Vec<Point>,
    domain: [Rational; 2],
) -> Result<(), ScoreFieldGap> {
    if points.first() == points.last() {
        let (x, y) = (domain[0].to_f64()?, domain[1].to_f64()?);
        let physical: Vec<_> = points
            .iter()
            .map(|p| Point::new(p.x * x, p.y * y))
            .collect();
        let mid = inku_score::polyline::centers(&physical, 1)[0];
        let fallback = Point::new(mid.x / x, mid.y / y);
        instruction.to = Some(if fallback == points[0] {
            points[1]
        } else {
            fallback
        });
    }
    instruction.path = Some(points);
    Ok(())
}

fn instruction_from_resolved_geometry(
    primitive: Primitive,
    dimensions: ResolvedGeometryDimensions,
    arc_form: Option<inku_score::ArcForm>,
    rotation: Option<f64>,
    appearance: ResolvedObjectAppearance,
    geometric: LoweredGeometry,
) -> Instruction {
    Instruction {
        arc_form,
        primitive,
        note: None,
        path: None,
        stroke_width: None,
        outline_width: None,
        from_: geometric.from,
        to: geometric.to,
        center: geometric.center,
        radius: geometric.radius,
        sides: match dimensions {
            ResolvedGeometryDimensions::Polygon { sides, .. } => Some(sides),
            _ => None,
        },
        position: geometric.position,
        size: geometric.size,
        angle_start: geometric.angle_start,
        angle_end: geometric.angle_end,
        rotation,
        filled: appearance.filled,
        style: appearance.continuity,
        weight: appearance.touch,
        mode_: InstructionMode::Additive,
        carve_depth: None,
        color: appearance.color,
        color_hint: None,
        variation: appearance.fluctuation,
        ink_spread: appearance.ink_spread,
        arrangement: None,
        at: geometric.at,
        relation: None,
        surface_intensity: appearance.surface_intensity,
        thinness: appearance.thinness,
        surface: appearance.surface,
        fade_within: None,
        process: appearance.process,
    }
}

struct ResolvedObject {
    fade_within: Option<inku_score::FadeWithin>,
    arc_form: Option<inku_score::ArcForm>,
    primitive: Primitive,
    count: u32,
    action: PlacementAction,
    dimensions: ResolvedGeometryDimensions,
    appearance: ResolvedObjectAppearance,
    color_cycle: Vec<Color>,
    /// The colors shift once through the marks instead of repeating (DDL 23).
    color_shift: bool,
    rotation: Option<f64>,
    layout_direction: Option<crate::composition_plan::ResolvedLayoutDirection>,
    placement: ScorePlacement,
}

fn resolve_object_plan(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
    origin: ScoreInstructionOrigin,
) -> Result<ObjectPlacementPlan, Vec<ScoreFieldGap>> {
    let resolved = resolve_complete_object(input, context, true)?;
    let build = || -> Result<ObjectPlacementPlan, ScoreFieldGap> {
        let mut domain = canvas_domain(context)?;
        let mut default_line_axis = [1, 0];
        let mut line_up_range = None;
        let mut segment = None;
        let mut path = Vec::new();
        let anchor = match resolved.placement {
            ScorePlacement::Numeric(position) => input
                .numeric_position
                .map(|source| ObjectAnchor::Numeric(Box::new(source.clone())))
                .unwrap_or(ObjectAnchor::GeneratedNumeric(position)),
            ScorePlacement::Segment(ends) => {
                // The middle of the two points, as one point of a range: the
                // centroid of a row or of a line goes there (stage B-2a).
                if let Some(seg) = input.numeric_segment.filter(|seg| !seg.via.is_empty()) {
                    path.push([ends[0], ends[1]]);
                    for [x, y] in &seg.via {
                        path.push([
                            Rational::from_ratio(x.numerator().into(), x.denominator().into())?,
                            Rational::from_ratio(y.numerator().into(), y.denominator().into())?,
                        ]);
                    }
                    path.push([ends[2], ends[3]]);
                    let [sx, sy] = [domain[0].to_f64()?, domain[1].to_f64()?];
                    let mut physical = Vec::new();
                    for p in &path {
                        physical.push(inku_score::Point::new(
                            p[0].to_f64()? * sx,
                            p[1].to_f64()? * sy,
                        ));
                    }
                    let mid = inku_score::polyline::centers(&physical, 1)[0];
                    ObjectAnchor::Named([mid.x / sx, mid.y / sy, mid.x / sx, mid.y / sy])
                } else {
                    segment = Some(ends);
                    let x = reduced_ratio(ends[0].add(ends[2])?.div_i128(2)?).to_f64()?;
                    let y = reduced_ratio(ends[1].add(ends[3])?.div_i128(2)?).to_f64()?;
                    ObjectAnchor::Named([x, y, x, y])
                }
            }
            ScorePlacement::Named(region) => {
                // A group member keeps the group's placement; only the group
                // distributes over the range.
                if input.group_region.is_none()
                    && range_use_for(resolved.action, resolved.count)
                        == crate::geometry::RangeUse::Distribute
                {
                    let range = crate::geometry::position_range(
                        input.range_source(),
                        crate::geometry::RangeUse::Distribute,
                        input.angle_context.expect("verified occurrence"),
                    )
                    .expect("the shared range was already resolved");
                    if resolved.action == PlacementAction::LineUp {
                        default_line_axis = range_long_axis(range);
                        line_up_range = Some(range);
                    } else {
                        scale_domain_to_range(&mut domain, range)?;
                    }
                    ObjectAnchor::Named(distribution_anchor(resolved.action, region))
                } else {
                    ObjectAnchor::Named(region)
                }
            }
        };
        let (n, fill_recipe) = if resolved.action == PlacementAction::Fill {
            let (count, recipe) = resolve_fill_plan_with_object(input, context, &resolved)?;
            (count, Some(recipe))
        } else {
            (resolved.count, None)
        };
        let layout_direction = resolved.layout_direction;
        let line_axis = layout_direction
            .as_ref()
            .map_or(default_line_axis, |direction| direction.axis);
        let anchor = match line_up_range {
            Some(range) => match line_up_chord(range, line_axis, &mut domain)? {
                Some([x, y]) => {
                    let (x, y) = (x.to_f64()?, y.to_f64()?);
                    ObjectAnchor::Named([x, y, x, y])
                }
                None => anchor,
            },
            None => anchor,
        };
        let stroke_path = if !path.is_empty() && resolved.action == PlacementAction::Place {
            let points = path
                .drain(..)
                .map(|[x, y]| Ok(Point::new(x.to_f64()?, y.to_f64()?)))
                .collect::<Result<Vec<_>, ScoreFieldGap>>()?;
            segment = Some(segment_ends(input.numeric_segment.unwrap())?);
            Some(points)
        } else {
            None
        };
        let recipe = if let Some(recipe) = fill_recipe {
            recipe
        } else if !path.is_empty() {
            PlacementRecipe::Polyline { points: path }
        } else if let Some(ends) = segment.filter(|_| resolved.action == PlacementAction::LineUp) {
            segment_row(ends, u64::from(n), &mut domain, context.canvas_format)?
        } else {
            placement_recipe(
                resolved.action,
                u64::from(n),
                domain,
                line_axis,
                matches!(
                    anchor,
                    ObjectAnchor::Numeric(_) | ObjectAnchor::GeneratedNumeric(_)
                ),
            )?
        };
        // Only unturned, overlapping straight lines stand across a horizontal row.
        let mut angle = resolved.rotation;
        if let (
            PlacementRecipe::HorizontalLine { cell_width },
            Primitive::Line,
            None,
            ResolvedGeometryDimensions::Line { length },
        ) = (&recipe, resolved.primitive, angle, &resolved.dimensions)
            && n >= 2
            && !input.follow_path
            && !length.le(cell_width.mul_ratio(3, 2)?)?
        {
            angle = Some(90.0);
        }
        let (fade, reversed) = match input.fade.filter(|_| resolved.fade_within.is_none()) {
            Some(direction) => planned_fade(direction, &recipe, n)?,
            None => (inku_score::Fade::None, false),
        };
        // A row of lines whose sentence states their length keeps it.
        let fixed_length = matches!(
            resolved.action,
            PlacementAction::LineUp | PlacementAction::Scatter
        ) && matches!(resolved.primitive, Primitive::Line | Primitive::FreeLine)
            && matches!(
                input.explicit_geometry,
                Some(SemanticExplicitGeometry::Length(_))
            );
        Ok(ObjectPlacementPlan {
            fixed_length,
            fade_within: resolved.fade_within,
            stroke_path,
            follow_path: input.follow_path,
            stroke_width: input.stroke_width.map(|w| w.map(fraction_value)),
            plugin_template: None,
            arc_form: resolved.arc_form,
            proportion_width_extent: input.proportion_width_extent.map(|identity| {
                crate::SemanticIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                }
            }),
            additional_relative_scales: input.additional_relative_scales.to_vec(),
            additional_explicit_geometries: input.additional_explicit_geometries.to_vec(),
            additional_width_extents: input.additional_width_extents.to_vec(),
            shape_constraint: input.shape_constraint,
            proportion_aspect: input
                .proportion_aspect
                .map(|identity| crate::SemanticIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                }),
            origin,
            primitive: resolved.primitive,
            count: n,
            count_was_omitted: input.count.is_none(),
            dimensions: resolved.dimensions,
            explicit_geometry: input.explicit_geometry.cloned(),
            generated_geometries: input.generated_geometries.into_iter().flatten().collect(),
            relative_scale: input.relative_scale,
            appearance: resolved.appearance,
            color_cycle: resolved.color_cycle,
            color_shift: resolved.color_shift,
            fade,
            reversed,
            angle,
            layout_direction,
            line_axis,
            anchor,
            domain,
            recipe,
            segment,
            relation: None,
        })
    };
    let object = build().map_err(|gap| vec![gap])?;
    // Reject invalid template geometry while its source owner can still be
    // omitted locally. Resource materialization must not turn that recoverable
    // failure into a global stop. This checks one template, never its copies.
    lower_resolved_object_template(&object, context).map_err(|gap| vec![gap])?;
    Ok(object)
}

// Decide from the written quantity, before any resource limit reduces it.
fn single_fade_candidate(input: ScoreLoweringInput<'_>) -> bool {
    input.count.unwrap_or(1) == 1
        && input.group_region.is_none()
        && input.object_aspect.is_none()
        && input
            .action
            .is_some_and(|a| matches!(a.id, "place" | "draw" | "line_up" | "scatter"))
}

fn within_mark(
    input: ScoreLoweringInput<'_>,
    primitive: Primitive,
    has_face: bool,
) -> Result<Option<inku_score::FadeWithin>, ScoreFieldGap> {
    use crate::FadeDirection::*;
    use inku_score::FadeWithin as F;
    let Some(direction) = input.fade.filter(|_| single_fade_candidate(input)) else {
        return Ok(None);
    };
    if primitive == Primitive::Point
        || (direction == Outward
            && !has_face
            && !matches!(
                primitive,
                Primitive::Line | Primitive::FreeLine | Primitive::Arc
            ))
    {
        return Err(ScoreFieldGap::UnsupportedFade);
    }
    if input.stroke_width.is_none()
        && matches!(primitive, Primitive::Line | Primitive::FreeLine)
        && let Some(seg) = input.numeric_segment.filter(|s| s.via.is_empty())
    {
        let [x, y, u, v] = segment_ends(seg)?;
        if (matches!(direction, LeftToRight | RightToLeft) && x == u)
            || (matches!(direction, TopToBottom | BottomToTop) && y == v)
        {
            return Err(ScoreFieldGap::FadeDirectionOffAxis);
        }
    }
    Ok(Some(match direction {
        LeftToRight => F::LeftToRight,
        RightToLeft => F::RightToLeft,
        TopToBottom => F::TopToBottom,
        BottomToTop => F::BottomToTop,
        Outward => F::Outward,
    }))
}

/// The fade a row or a scatter takes for a fade written in words, and whether
/// the row's marks are numbered from its other end so that the named end is
/// the first and darkest (DDL 23). A horizontal row is numbered from the left,
/// a vertical row from the top, and any other row from its first point.
fn planned_fade(
    direction: crate::FadeDirection,
    recipe: &PlacementRecipe,
    count: u32,
) -> Result<(inku_score::Fade, bool), ScoreFieldGap> {
    use crate::FadeDirection::{BottomToTop, LeftToRight, Outward, RightToLeft, TopToBottom};
    if count < 2 {
        return Err(ScoreFieldGap::UnsupportedFade);
    }
    // The sign of the step from one mark to the next, across and down.
    let step = match recipe {
        PlacementRecipe::Polyline { points } => {
            let last = points[points.len() - 1];
            Some([
                last[0].sub(points[0][0])?.numerator().signum(),
                last[1].sub(points[0][1])?.numerator().signum(),
            ])
        }
        PlacementRecipe::HorizontalLine { .. } => Some([1, 0]),
        PlacementRecipe::VerticalLine { .. } => Some([0, 1]),
        PlacementRecipe::DiagonalLine { step } => {
            Some([step[0].numerator().signum(), step[1].numerator().signum()])
        }
        PlacementRecipe::ScatterUniformWithCentroidTranslation => None,
        _ => return Err(ScoreFieldGap::UnsupportedFade),
    };
    let Some([across, down]) = step else {
        return match direction {
            Outward => Ok((inku_score::Fade::Outward, false)),
            _ => Err(ScoreFieldGap::UnsupportedFade),
        };
    };
    let reversed = match direction {
        Outward => return Ok((inku_score::Fade::Outward, false)),
        LeftToRight | RightToLeft if across == 0 => {
            return Err(ScoreFieldGap::FadeDirectionOffAxis);
        }
        TopToBottom | BottomToTop if down == 0 => {
            return Err(ScoreFieldGap::FadeDirectionOffAxis);
        }
        LeftToRight => across < 0,
        RightToLeft => across > 0,
        TopToBottom => down < 0,
        BottomToTop => down > 0,
    };
    Ok((inku_score::Fade::Directional, reversed))
}

struct PreparedFillGroup {
    region: ResolvedFillRegion,
    /// Provisional source-head counts; omitted counts are resolved after each
    /// member body has produced its symbolic geometry, without repeating it.
    counts: Vec<u32>,
}

struct SupportedMemberCycle {
    owner_projected_index: usize,
    members: SupportedCycleMembers,
    count: Option<u64>,
    action: PlacementAction,
    layout: inku_score::GroupLayout,
    region: [f64; 4],
    domain: [Rational; 2],
    line_axis: [i8; 2],
    /// The point or two points that place the cycle instead of its region.
    spot: Option<GroupSpot>,
    fill_region: Option<ResolvedFillRegion>,
}

enum SupportedCycleMembers {
    Units(Vec<Vec<usize>>),
    Field { owner_projected_index: usize },
}

fn apply_sequence_field(
    instruction: &mut SemanticInstruction,
    field: crate::SemanticSequenceField,
    item: crate::SemanticTerm,
) {
    match field {
        crate::SemanticSequenceField::Touch => instruction.entity.touch = Some(item),
        crate::SemanticSequenceField::Continuity => instruction.entity.continuity = Some(item),
        crate::SemanticSequenceField::Angle => instruction.entity.angle = Some(item),
        crate::SemanticSequenceField::SurfaceQuality => {
            instruction.entity.surface.quality = Some(item)
        }
        crate::SemanticSequenceField::SurfaceIntensity => {
            instruction.entity.surface.intensity = Some(item)
        }
        crate::SemanticSequenceField::FluctuationAmplitude => {
            instruction.entity.fluctuation.amplitude = Some(item)
        }
        crate::SemanticSequenceField::FluctuationFrequency => {
            instruction.entity.fluctuation.frequency = Some(item)
        }
        crate::SemanticSequenceField::FluctuationQuality => {
            instruction.entity.fluctuation.quality = Some(item)
        }
        crate::SemanticSequenceField::FluctuationSpread => {
            instruction.entity.fluctuation.spread = Some(item)
        }
        crate::SemanticSequenceField::ProportionAspect => {
            instruction.entity.proportion.aspect = Some(item)
        }
        crate::SemanticSequenceField::ProportionWidthExtent => {
            instruction.entity.proportion.width_extent = Some(item)
        }
        crate::SemanticSequenceField::ProportionArcForm => {
            instruction.entity.proportion.arc_form = Some(item)
        }
    }
}

fn project_fill_target<'a>(
    view: VerifiedStage15EffectiveView<'a>,
    target: Option<&'a crate::SemanticFillTarget>,
) -> Option<FillTargetInput<'a>> {
    match target {
        Some(crate::SemanticFillTarget::Canvas { source, .. }) => {
            Some(FillTargetInput::Canvas(source))
        }
        Some(crate::SemanticFillTarget::InlineShape {
            target_instruction_index,
            ..
        }) => Some(
            match view
                .original_semantic_document()
                .instructions
                .get(*target_instruction_index)
            {
                Some(instruction) => {
                    let source_instruction_index = view
                        .source_instruction_index(*target_instruction_index)
                        .expect("verified view maps every inline target");
                    FillTargetInput::Shape {
                        instruction,
                        source_instruction_index,
                    }
                }
                None => FillTargetInput::Invalid,
            },
        ),
        None => None,
    }
}

fn resolve_fill_group(
    view: VerifiedStage15EffectiveView<'_>,
    group: &crate::SemanticCoordinatedHeadGroup,
    predicate: &crate::SemanticGroupPredicateEdge,
    context: ScoreLoweringContext,
) -> Result<PreparedFillGroup, ScoreFieldGap> {
    let mut counts = Vec::new();
    for &index in &group.member_instruction_indices {
        let instruction = &view.original_semantic_document().instructions[index];
        if instruction.entity.numeric_position.is_some() || instruction.position.is_some() {
            return Err(ScoreFieldGap::InvalidFillTarget);
        }
        if instruction.entity.numeric_range.is_some()
            && Some(&index) != group.member_instruction_indices.first()
        {
            return Err(ScoreFieldGap::UnsupportedNumericRange);
        }
        if instruction.entity.numeric_segment.is_some() {
            return Err(ScoreFieldGap::UnsupportedNumericSegment);
        }
        let count = instruction
            .entity
            .quantity
            .as_ref()
            .map_or(1, |quantity| quantity.value);
        if count == 0 {
            return Err(ScoreFieldGap::ExactCountZero { value: count });
        }
        counts.push(
            u32::try_from(count)
                .map_err(|_| ScoreFieldGap::ExactCountExceedsScoreRange { value: count })?,
        );
    }
    let first = *group
        .member_instruction_indices
        .first()
        .ok_or(ScoreFieldGap::InvalidFillTarget)?;
    // This empty structural input supplies only region authority. It does not
    // insert drawing defaults or use any member's size/appearance as the target.
    let input = ScoreLoweringInput {
        numeric_range: view.original_semantic_document().instructions[first]
            .entity
            .numeric_range
            .as_ref(),
        fill_target: project_fill_target(view, predicate.fill_target.as_ref()),
        has_named_position: predicate.position.is_some(),
        named_position: predicate
            .position
            .as_ref()
            .map(|term| (&term.identity).into()),
        angle_context: Some(ScoreAngleContext {
            composition_seed: view.composition_seed(),
            original_pre_expansion_digest: view.original_pre_expansion_digest(),
            original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
            occurrence: ScoreAngleOccurrence::Direct {
                logical_ordinal: view
                    .source_instruction_index(first)
                    .expect("verified group source member") as u64,
            },
        }),
        ..ScoreLoweringInput::default()
    };
    Ok(PreparedFillGroup {
        region: resolve_fill_region(input, context)?,
        counts,
    })
}

fn prepare_single_macro_fill(
    view: VerifiedStage15EffectiveView<'_>,
    source_index: usize,
    instruction: &SemanticInstruction,
    context: ScoreLoweringContext,
) -> Result<PreparedFillGroup, ScoreFieldGap> {
    if instruction.entity.numeric_position.is_some() {
        return Err(ScoreFieldGap::InvalidFillTarget);
    }
    if instruction.entity.numeric_segment.is_some() {
        return Err(ScoreFieldGap::UnsupportedNumericSegment);
    }
    let count = instruction
        .entity
        .quantity
        .as_ref()
        .map_or(1, |quantity| quantity.value);
    if count == 0 {
        return Err(ScoreFieldGap::ExactCountZero { value: count });
    }
    let count = u32::try_from(count)
        .map_err(|_| ScoreFieldGap::ExactCountExceedsScoreRange { value: count })?;
    let input = ScoreLoweringInput {
        numeric_range: instruction.entity.numeric_range.as_ref(),
        fill_target: project_fill_target(view, instruction.fill_target.as_ref()),
        has_named_position: instruction.position.is_some(),
        named_position: instruction
            .position
            .as_ref()
            .map(|term| (&term.identity).into()),
        angle_context: Some(ScoreAngleContext {
            composition_seed: view.composition_seed(),
            original_pre_expansion_digest: view.original_pre_expansion_digest(),
            original_expanded_meaning_digest: view.original_expanded_meaning_digest(),
            occurrence: ScoreAngleOccurrence::Direct {
                logical_ordinal: source_index as u64,
            },
        }),
        ..ScoreLoweringInput::default()
    };
    Ok(PreparedFillGroup {
        region: resolve_fill_region(input, context)?,
        counts: vec![count],
    })
}

fn balanced_fill_counts(
    area: Rational,
    extents: &[Rational],
    explicit_counts: &[Option<u32>],
) -> Result<Vec<u32>, ScoreFieldGap> {
    // Explicit quantities need no density arithmetic, even for large extents.
    if let Some(counts) = explicit_counts.iter().copied().collect::<Option<Vec<_>>>() {
        return Ok(counts);
    }
    let mut explicit_area = Rational::from_ratio(0, 1)?;
    let mut omitted_footprints = Rational::from_ratio(0, 1)?;
    let mut omitted = 0_i128;
    for (&extent, count) in extents.iter().zip(explicit_counts) {
        let footprint = fill_product(extent, extent)?;
        if footprint.numerator <= 0 {
            return Err(ScoreFieldGap::FillRegionHasNoArea);
        }
        if let Some(count) = count {
            explicit_area = fill_sum(
                explicit_area,
                fill_product(footprint, Rational::from_ratio((*count).into(), 1)?)?,
            )?;
        } else {
            omitted += 1;
            omitted_footprints = fill_sum(omitted_footprints, footprint)?;
        }
    }
    let difference = fill_sum(
        area,
        Rational::from_ratio(-explicit_area.numerator, explicit_area.denominator)?,
    )?;
    let remaining = if difference.numerator <= 0 {
        Rational::from_ratio(0, 1)?
    } else {
        difference
    };
    let budget = fill_quotient(
        fill_product(remaining, Rational::from_ratio(omitted, 1)?)?,
        omitted_footprints,
    )?;
    let total = (budget.numerator / budget.denominator
        + i128::from(budget.numerator % budget.denominator != 0))
    .max(omitted);
    let base = total / omitted;
    let remainder = total % omitted;
    let mut ordinal = 0;
    explicit_counts
        .iter()
        .map(|count| match count {
            Some(count) => Ok(*count),
            None => {
                let count = base + i128::from(ordinal < remainder);
                ordinal += 1;
                u32::try_from(count).map_err(|_| ScoreFieldGap::FillCountExceedsScoreRange)
            }
        })
        .collect()
}

fn finalize_fill_group(
    owner: FillPlanOwner,
    prepared: PreparedFillGroup,
    mut members: Vec<PlacementMemberPlan>,
    objects: &mut [ObjectPlacementPlan],
    transforms: &[TransformGroupPlan],
    anchors: &[AnchorPoint],
    canvas: CanvasFormat,
) -> Result<FillGroupPlan, ScoreFieldGap> {
    if members.is_empty() {
        return Err(ScoreFieldGap::InvalidFillTarget);
    }
    let extents = members
        .iter()
        .map(|member| match member.kind {
            PlacementMemberKind::Primitive => {
                reference_extent(objects[member.member.start].dimensions)
            }
            PlacementMemberKind::Macro => crate::plan_reference_extent::reference_member_extent(
                objects, transforms, anchors, member, canvas,
            ),
            PlacementMemberKind::OrdinaryGroup => {
                crate::plan_reference_extent::reference_member_extent(
                    objects, transforms, anchors, member, canvas,
                )
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let explicit_counts = members
        .iter()
        .map(|member| (!member.count_was_omitted).then_some(member.source_count))
        .collect::<Vec<_>>();
    let counts = balanced_fill_counts(prepared.region.reference_area, &extents, &explicit_counts)?;
    let mut logical_count = 0_u64;
    for (member, count) in members.iter_mut().zip(counts) {
        logical_count = logical_count
            .checked_add(u64::from(count))
            .ok_or(ScoreFieldGap::FillCountExceedsScoreRange)?;
        member.source_count = count;
        if member.kind == PlacementMemberKind::Primitive {
            let object = &mut objects[member.member.start];
            object.count = count;
            object.anchor = ObjectAnchor::Named([0.5; 4]);
        }
    }
    Ok(FillGroupPlan {
        owner,
        logical_count,
        members,
        recipe: PlacementRecipe::FillUniformInRegionAndClip {
            region: Box::new(prepared.region),
            count_resolution: FillCountResolution::BalancedGroup {
                reference_extents: extents,
                explicit_counts,
            },
        },
        cycle_occurrence_count: None,
    })
}

// Cross-cancel before checked arithmetic. Geometry's finite decimal reference
// extents may have large denominators, even for ordinary mixed polygons.
fn fill_gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    a.max(1)
}

fn fill_product(a: Rational, b: Rational) -> Result<Rational, ScoreFieldGap> {
    let a = reduced_ratio(a);
    let b = reduced_ratio(b);
    let g1 = fill_gcd(a.numerator.abs(), b.denominator);
    let g2 = fill_gcd(b.numerator.abs(), a.denominator);
    Ok(reduced_ratio(Rational::from_ratio(
        (a.numerator / g1)
            .checked_mul(b.numerator / g2)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
        (a.denominator / g2)
            .checked_mul(b.denominator / g1)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
    )?))
}

fn fill_sum(a: Rational, b: Rational) -> Result<Rational, ScoreFieldGap> {
    let a = reduced_ratio(a);
    let b = reduced_ratio(b);
    let common = fill_gcd(a.denominator, b.denominator);
    let left = a
        .numerator
        .checked_mul(b.denominator / common)
        .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?;
    let right = b
        .numerator
        .checked_mul(a.denominator / common)
        .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?;
    Ok(reduced_ratio(Rational::from_ratio(
        left.checked_add(right)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
        a.denominator
            .checked_mul(b.denominator / common)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
    )?))
}

fn fill_quotient(a: Rational, b: Rational) -> Result<Rational, ScoreFieldGap> {
    if b.numerator <= 0 {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    fill_product(a, Rational::from_ratio(b.denominator, b.numerator)?)
}

fn resolve_fill_plan(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
) -> Result<(u32, PlacementRecipe), Vec<ScoreFieldGap>> {
    let object = resolve_complete_object(input, context, true)?;
    resolve_fill_plan_with_object(input, context, &object).map_err(|gap| vec![gap])
}

fn resolve_fill_plan_with_object(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
    object: &ResolvedObject,
) -> Result<(u32, PlacementRecipe), ScoreFieldGap> {
    // A fixed center is not an area. The position of an inline target is a
    // separate authority and is preserved below.
    if input.exact_position().is_some() {
        return Err(ScoreFieldGap::InvalidFillTarget);
    }
    let region = resolve_fill_region(input, context)?;
    let extent = reduced_ratio(reference_extent(object.dimensions)?);
    if extent.numerator <= 0 || region.reference_area.numerator <= 0 {
        return Err(ScoreFieldGap::FillRegionHasNoArea);
    }
    let (count, count_resolution) = if input.count.is_some() {
        (object.count, FillCountResolution::Explicit)
    } else {
        let footprint = fill_product(extent, extent)?;
        let ratio = fill_quotient(region.reference_area, footprint)?;
        let count = ratio.numerator / ratio.denominator
            + i128::from(ratio.numerator % ratio.denominator != 0);
        let count =
            u32::try_from(count.max(1)).map_err(|_| ScoreFieldGap::FillCountExceedsScoreRange)?;
        (
            count,
            FillCountResolution::FromRegionAndExtent {
                reference_extent: extent,
            },
        )
    };
    Ok((
        count,
        PlacementRecipe::FillUniformInRegionAndClip {
            region: Box::new(region),
            count_resolution,
        },
    ))
}

fn resolve_fill_region(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
) -> Result<ResolvedFillRegion, ScoreFieldGap> {
    let (cw, ch) = context.canvas_format.integer_ratio();
    let short = cw.min(ch);
    let canvas_area =
        Rational::from_ratio(i128::from(cw) * i128::from(ch), i128::from(short).pow(2))?;
    match input.fill_target {
        Some(FillTargetInput::Invalid) => Err(ScoreFieldGap::InvalidFillTarget),
        Some(FillTargetInput::Shape {
            instruction,
            source_instruction_index,
        }) => {
            if input.has_named_position
                || input.numeric_range.is_some()
                || instruction
                    .entity
                    .quantity
                    .as_ref()
                    .is_some_and(|q| q.value != 1)
            {
                return Err(ScoreFieldGap::InvalidFillTarget);
            }
            let entity = &instruction.entity;
            if entity.numeric_segment.is_some() {
                return Err(ScoreFieldGap::UnsupportedNumericSegment);
            }
            let SemanticHead::Primitive(term) = &entity.head else {
                return Err(ScoreFieldGap::InvalidFillTarget);
            };
            let primitive = score_primitive_from_semantic_identity(&term.identity)
                .map_err(|_| ScoreFieldGap::InvalidFillTarget)?;
            let arc_form = entity
                .proportion
                .arc_form
                .as_ref()
                .filter(|form| form.identity.id == "crescent")
                .map(|_| inku_score::ArcForm::Crescent);
            if matches!(primitive, Primitive::Line | Primitive::FreeLine)
                || (primitive == Primitive::Arc && arc_form.is_none())
            {
                return Err(ScoreFieldGap::FillRegionHasNoArea);
            }
            let target_input = ScoreLoweringInput {
                fill_target: None,
                primitive: (&term.identity).into(),
                explicit_geometry: entity.explicit_geometry.as_ref(),
                generated_geometries: [None; 6],
                relative_scale: entity.relative_scale.as_ref().map(|scale| scale.value),
                additional_relative_scales: &entity.additional_relative_scales,
                additional_explicit_geometries: &entity.additional_explicit_geometries,
                additional_width_extents: &entity.additional_width_extents,
                shape_constraint: entity.shape_constraint.as_ref().map(|shape| shape.value),
                proportion_aspect: entity
                    .proportion
                    .aspect
                    .as_ref()
                    .map(|term| (&term.identity).into()),
                proportion_arc_form: entity
                    .proportion
                    .arc_form
                    .as_ref()
                    .map(|term| (&term.identity).into()),
                proportion_width_extent: entity
                    .proportion
                    .width_extent
                    .as_ref()
                    .map(|term| (&term.identity).into()),
                ..input
            };
            let (dimensions, _) = resolve_size_candidates(target_input, context, primitive)?;
            let mut angle_context = input
                .angle_context
                .ok_or(ScoreFieldGap::InvalidFillTarget)?;
            angle_context.occurrence = ScoreAngleOccurrence::Direct {
                logical_ordinal: source_instruction_index as u64,
            };
            let anchor = match (
                entity.numeric_position.as_ref(),
                instruction.position.as_ref(),
                entity.numeric_range.as_ref(),
            ) {
                // A range written in numbers anchors the target as the whole
                // range of a position word does.
                (None, None, Some(range)) => {
                    ObjectAnchor::Named(crate::geometry::numeric_range_bounds(range))
                }
                (Some(_), Some(_), _) | (_, _, Some(_)) => {
                    return Err(ScoreFieldGap::NamedAndNumericPositionConflict);
                }
                (Some(position), None, None) => {
                    let exact: crate::geometry::ExactPosition = position.into();
                    if !Rational::from_decimal(exact.x)?.in_unit_interval()
                        || !Rational::from_decimal(exact.y)?.in_unit_interval()
                    {
                        return Err(ScoreFieldGap::PositionOutOfRange);
                    }
                    ObjectAnchor::Numeric(Box::new(position.clone()))
                }
                (None, Some(position), None) => ObjectAnchor::Named(
                    named_region_bounds(&position.identity.id, angle_context)
                        .ok_or(ScoreFieldGap::UnsupportedNamedPosition)?,
                ),
                (None, None, None) => {
                    ObjectAnchor::Named(crate::geometry::omitted_position_bounds())
                }
            };
            let rotation_degrees = instruction
                .entity
                .angle
                .as_ref()
                .map(|angle| {
                    if primitive == Primitive::Point {
                        return Err(ScoreFieldGap::UnsupportedAngleForPrimitive { primitive });
                    }
                    resolve_score_angle(&angle.identity.id, angle_context).ok_or(
                        ScoreFieldGap::UnsupportedAngleIdentity {
                            category: angle.identity.category.clone(),
                            id: angle.identity.id.clone(),
                        },
                    )
                })
                .transpose()?;
            let reference_area = fill_shape_reference_area(primitive, dimensions, arc_form)?;
            let contour_variation = crate::fluctuation::resolve_fluctuation(
                entity
                    .fluctuation
                    .amplitude
                    .as_ref()
                    .map(|term| term.identity.id.as_str()),
                entity
                    .fluctuation
                    .frequency
                    .as_ref()
                    .map(|term| term.identity.id.as_str()),
                entity
                    .fluctuation
                    .quality
                    .as_ref()
                    .map(|term| term.identity.id.as_str()),
            )
            .map_err(|_| ScoreFieldGap::UnsupportedInstructionMeaning)?;
            Ok(ResolvedFillRegion {
                owner: FillRegionOwner::InlineShape {
                    source_instruction_index,
                    source: entity.head.source().clone(),
                },
                geometry: FillRegionGeometry::Shape {
                    primitive,
                    dimensions,
                    arc_form,
                    anchor,
                    rotation_degrees,
                    contour_variation,
                },
                reference_area,
            })
        }
        canvas_target => {
            let (owner, bounds) = if let Some(range) = input.numeric_range {
                if input.named_position.is_some() {
                    return Err(ScoreFieldGap::NamedAndNumericPositionConflict);
                }
                if canvas_target.is_some() {
                    return Err(ScoreFieldGap::InvalidFillTarget);
                }
                let mut bounds = [Rational::from_ratio(0, 1)?; 4];
                for (output, (n, d)) in bounds.iter_mut().zip(range.rational_bounds()) {
                    *output = Rational::from_ratio(i128::from(n), i128::from(d))?;
                }
                (
                    FillRegionOwner::NumericRange(range.source().clone()),
                    bounds,
                )
            } else if let Some(position) = input.named_position {
                if canvas_target.is_some() {
                    return Err(ScoreFieldGap::InvalidFillTarget);
                }
                let rational = crate::geometry::named_region_rational_bounds(
                    position.id,
                    input
                        .angle_context
                        .ok_or(ScoreFieldGap::InvalidFillTarget)?,
                )
                .ok_or(ScoreFieldGap::UnsupportedNamedPosition)?;
                let mut bounds = [Rational::from_ratio(0, 1)?; 4];
                for (output, (n, d)) in bounds.iter_mut().zip(rational) {
                    *output = Rational::from_ratio(n.into(), d.into())?;
                }
                (
                    FillRegionOwner::Named(SemanticIdentity {
                        category: position.category.to_owned(),
                        id: position.id.to_owned(),
                    }),
                    bounds,
                )
            } else {
                let owner = match canvas_target {
                    Some(FillTargetInput::Canvas(source)) => {
                        FillRegionOwner::ExplicitCanvas(source.clone())
                    }
                    None => FillRegionOwner::OmittedCanvas,
                    _ => unreachable!("shape and invalid handled above"),
                };
                (
                    owner,
                    [
                        Rational::from_ratio(0, 1)?,
                        Rational::from_ratio(0, 1)?,
                        Rational::from_ratio(1, 1)?,
                        Rational::from_ratio(1, 1)?,
                    ],
                )
            };
            let area = canvas_area
                .mul(reduced_ratio(bounds[2].sub(bounds[0])?))?
                .mul(reduced_ratio(bounds[3].sub(bounds[1])?))?;
            if area.numerator <= 0 {
                return Err(ScoreFieldGap::FillRegionHasNoArea);
            }
            Ok(ResolvedFillRegion {
                owner,
                geometry: FillRegionGeometry::Rectangle { bounds },
                reference_area: reduced_ratio(area),
            })
        }
    }
}

fn fill_shape_reference_area(
    primitive: Primitive,
    dimensions: ResolvedGeometryDimensions,
    arc_form: Option<inku_score::ArcForm>,
) -> Result<Rational, ScoreFieldGap> {
    let area = match dimensions {
        ResolvedGeometryDimensions::Circle { radius }
        | ResolvedGeometryDimensions::Point { radius } => radius
            .mul(radius)?
            .mul(finite_geometry_ratio(std::f64::consts::PI)?)?,
        ResolvedGeometryDimensions::Square { side } => side.mul(side)?,
        ResolvedGeometryDimensions::RegularTriangle { side } => side
            .mul(side)?
            .mul(finite_geometry_ratio(3.0_f64.sqrt() / 4.0)?)?,
        ResolvedGeometryDimensions::Polygon { radius, sides } => {
            radius.mul(radius)?.mul(finite_geometry_ratio(
                f64::from(sides) * (std::f64::consts::TAU / f64::from(sides)).dsin() / 2.0,
            )?)?
        }
        ResolvedGeometryDimensions::Bbox { width, height }
        | ResolvedGeometryDimensions::CenteredSize { width, height } => {
            let fraction = match primitive {
                Primitive::Ellipse => std::f64::consts::PI / 4.0,
                Primitive::Triangle => 0.5,
                // Declared envelope area keeps count independent of performance contours.
                Primitive::Cloudform | Primitive::Square => 1.0,
                Primitive::Arc if arc_form == Some(inku_score::ArcForm::Crescent) => {
                    inku_score::crescent_reference_area_ratio()
                }
                _ => return Err(ScoreFieldGap::FillRegionHasNoArea),
            };
            width.mul(height)?.mul(finite_geometry_ratio(fraction)?)?
        }
        ResolvedGeometryDimensions::Line { .. } | ResolvedGeometryDimensions::Arc { .. } => {
            return Err(ScoreFieldGap::FillRegionHasNoArea);
        }
    };
    if area.numerator <= 0 {
        return Err(ScoreFieldGap::FillRegionHasNoArea);
    }
    Ok(reduced_ratio(area))
}

/// Prefer an exact grid with cells within 5:4. Share the choice with the
/// law printer. Keep the existing grid on ties and for degenerate domains.
#[allow(clippy::cast_precision_loss)]
pub fn tile_counts(n: u64, fallback: u64, aspect: f64) -> (u64, u64) {
    let mut best = (fallback, n.div_ceil(fallback));
    if n.is_multiple_of(fallback) || !aspect.is_finite() {
        return best;
    }
    let mut limit = 1.25;
    for short in (1..=n.isqrt()).rev() {
        if !n.is_multiple_of(short) {
            continue;
        }
        let long = n / short;
        let ratio = aspect * short as f64 / long as f64;
        let distortion = ratio.max(ratio.recip());
        if distortion <= limit {
            best = (long, short);
            limit = distortion;
        }
    }
    best
}

pub(crate) fn placement_recipe(
    action: PlacementAction,
    n: u64,
    domain: [Rational; 2],
    line_axis: [i8; 2],
    translate_to_numeric_anchor: bool,
) -> Result<PlacementRecipe, ScoreFieldGap> {
    // A count of 0 stops earlier (`ExactCountZero`); a row or grid of none
    // has no cell to divide by, so it is refused here too.
    if n == 0 && matches!(action, PlacementAction::LineUp | PlacementAction::Tile) {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    Ok(match action {
        PlacementAction::Place => PlacementRecipe::Place,
        PlacementAction::LineUp => match line_axis {
            [1, 0] => PlacementRecipe::HorizontalLine {
                cell_width: domain[0].div_i128(n.into())?,
            },
            [0, 1] => PlacementRecipe::VerticalLine {
                cell_height: domain[1].div_i128(n.into())?,
            },
            [1, y] => {
                let short = if domain[0].le(domain[1])? {
                    domain[0]
                } else {
                    domain[1]
                };
                let step = short.div_i128(n.into())?;
                PlacementRecipe::DiagonalLine {
                    step: [step, step.mul_i128(y.into())?],
                }
            }
            _ => unreachable!("closed layout axes"),
        },
        PlacementAction::Scatter => PlacementRecipe::ScatterUniformWithCentroidTranslation,
        PlacementAction::Fill => return Err(ScoreFieldGap::InvalidFillTarget),
        PlacementAction::Tile => {
            let landscape = domain[1].le(domain[0])?;
            // Integer binary search of k² >= n * long/short. This is bounded
            // by 64 iterations and has no floating ceil boundary or count loop.
            // A flat domain is one row/column; a point domain collapses every cell.
            let degenerate = domain.iter().any(|axis| axis.numerator() == 0);
            let aspect = if degenerate {
                Rational::from_ratio(1, 1)?
            } else if landscape {
                domain[0].div(domain[1])?
            } else {
                domain[1].div(domain[0])?
            };
            let target = aspect.mul_i128(n.into())?;
            let mut low = if degenerate { n } else { 1_u64 };
            let mut high = n;
            while low < high {
                let middle = low + (high - low) / 2;
                if target.le(Rational::from_ratio(
                    i128::from(middle) * i128::from(middle),
                    1,
                )?)? {
                    high = middle;
                } else {
                    low = middle + 1;
                }
            }
            let (long_count, short_count) =
                tile_counts(n, low, aspect.to_f64().unwrap_or(f64::INFINITY));
            let (columns, rows) = if landscape {
                (long_count, short_count)
            } else {
                (short_count, long_count)
            };
            let cell_width = domain[0].div_i128(columns.into())?;
            let cell_height = domain[1].div_i128(rows.into())?;
            let c = i128::from(columns);
            let q = i128::from(n / columns);
            let remainder = i128::from(n % columns);
            let centroid = [
                cell_width.mul_ratio(q * c * c + remainder * remainder, 2 * i128::from(n))?,
                cell_height.mul_ratio(c * q * q + remainder * (2 * q + 1), 2 * i128::from(n))?,
            ];
            PlacementRecipe::Grid {
                columns,
                rows,
                filled_count: n,
                cell_width,
                cell_height,
                centroid,
                translate_to_numeric_anchor,
            }
        }
    })
}

fn append_plan_attempt(
    attempt: InstructionLoweringAttempt<ObjectPlacementPlan>,
    owner: impl Fn(&ScoreFieldGap) -> ScoreDiagnosticOwner,
    unit: ScoreOmissionUnit,
    error_policy: ScoreErrorPolicy,
    objects: &mut Vec<ObjectPlacementPlan>,
    diagnostics: &mut Vec<ScoreLoweringDiagnostic>,
) -> Option<usize> {
    for omission in attempt.appearance_omissions {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: owner(&omission.reason),
            disposition: diagnostic_disposition(
                error_policy,
                &omission.reason,
                ScoreOmissionUnit::AppearanceField {
                    field: omission.field,
                },
                Some(omission.resolution),
            ),
            reason: omission.reason,
        });
    }
    for omission in attempt.instruction_field_omissions {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: owner(&omission.reason),
            disposition: diagnostic_disposition(
                error_policy,
                &omission.reason,
                ScoreOmissionUnit::InstructionField {
                    field: omission.field,
                },
                None,
            ),
            reason: omission.reason,
        });
    }
    for reason in attempt.remaining_gaps {
        diagnostics.push(ScoreLoweringDiagnostic {
            owner: owner(&reason),
            disposition: diagnostic_disposition(error_policy, &reason, unit.clone(), None),
            reason,
        });
    }
    if let Some(object) = attempt.instruction {
        let index = objects.len();
        objects.push(object);
        Some(index)
    } else {
        None
    }
}

fn resolve_complete_object<'a>(
    input: ScoreLoweringInput<'a>,
    context: ScoreLoweringContext,
    planning: bool,
) -> Result<ResolvedObject, Vec<ScoreFieldGap>> {
    let mut gaps = Vec::new();
    let layout_direction = input.layout_direction.and_then(|direction| {
        let axis = (planning
            && input
                .action
                .is_some_and(|action| action.category == "movement" && action.id == "line_up")
            && direction.category == "angle")
            .then(|| {
                input.angle_context.and_then(|context| {
                    crate::score_angle::resolve_layout_direction(direction.id, context)
                })
            })
            .flatten();
        if let Some(axis) = axis {
            Some(crate::composition_plan::ResolvedLayoutDirection {
                identity: crate::SemanticIdentity {
                    category: direction.category.to_owned(),
                    id: direction.id.to_owned(),
                },
                axis,
            })
        } else {
            gaps.push(ScoreFieldGap::UnsupportedLayoutDirection {
                category: direction.category.to_owned(),
                id: direction.id.to_owned(),
            });
            None
        }
    });
    let primitive = match score_primitive_from_identity(input.primitive) {
        Ok(primitive) => primitive,
        Err(error) => {
            gaps.push(ScoreFieldGap::UnsupportedPrimitiveIdentity {
                category: error.category,
                id: error.id,
            });
            return Err(gaps);
        }
    };
    let mut rotation = if primitive == Primitive::Point
        && (input.angle.is_some() || input.numeric_angle.is_some())
    {
        gaps.push(ScoreFieldGap::UnsupportedAngleForPrimitive { primitive });
        None
    } else if let Some(angle) = input.numeric_angle {
        // The degrees written in numbers are the rotation itself (stage B-4a).
        let (numerator, denominator) = angle.rational_degrees();
        Some(numerator as f64 / denominator as f64)
    } else {
        match input.angle {
            None => None,
            Some(identity) if identity.category != "angle" => {
                gaps.push(ScoreFieldGap::UnsupportedAngleIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                });
                None
            }
            Some(identity) => match input
                .angle_context
                .and_then(|context| resolve_score_angle(identity.id, context))
            {
                Some(rotation) => Some(rotation),
                None => {
                    gaps.push(ScoreFieldGap::UnsupportedAngleIdentity {
                        category: identity.category.to_owned(),
                        id: identity.id.to_owned(),
                    });
                    None
                }
            },
        }
    };
    let count = match input.count {
        Some(0) => {
            gaps.push(ScoreFieldGap::ExactCountZero { value: 0 });
            0
        }
        Some(1) => 1,
        Some(value) if planning && value <= u64::from(u32::MAX) => value as u32,
        Some(value) if value <= u64::from(u32::MAX) => {
            gaps.push(ScoreFieldGap::RepeatedCountUnsupported {
                value: value as u32,
            });
            0
        }
        Some(value) => {
            gaps.push(ScoreFieldGap::ExactCountExceedsScoreRange { value });
            0
        }
        None if planning
            && input.action.is_some_and(|action| {
                action.category == "movement" && matches!(action.id, "line_up" | "scatter" | "tile")
            }) =>
        {
            8
        }
        None => 1,
    };
    debug_assert!(
        planning || count <= 1,
        "finite lowering never materializes repeated count"
    );

    let technical_pen = input
        .touch
        .is_some_and(|touch| touch.category == "touch" && touch.id == "technical_pen");
    let outline = matches!(primitive, Primitive::Line | Primitive::FreeLine)
        && count == 1
        && input.stroke_width.is_none()
        && input.action.is_some_and(|a| a.id == "draw")
        && input
            .surface
            .is_some_and(|s| s.category == "surface" && s.id != "none")
        && input.numeric_segment.is_some_and(|seg| {
            if seg.via.len() < 2 {
                return false;
            }
            let Ok([x, y, u, v]) = segment_ends(seg) else {
                return false;
            };
            if x != u || y != v {
                return false;
            }
            let (Ok(x), Ok(y)) = (x.to_f64(), y.to_f64()) else {
                return false;
            };
            let start = Point::new(x, y);
            let mut path = vec![start];
            path.extend(
                seg.via
                    .iter()
                    .map(|[x, y]| Point::new(fraction_value(*x), fraction_value(*y))),
            );
            path.push(start);
            Instruction::encloses_face(&path)
        });
    let process = lay_process_word(input, primitive, outline, &mut gaps);
    if technical_pen
        && let Some(identity) = input.surface_process
        && matches!(identity.id, "scraped" | "restated")
    {
        gaps.push(ScoreFieldGap::UnsupportedProcess {
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    let color_cycle = input
        .color_cycle
        .iter()
        .filter_map(|item| {
            map_score_enum::<Color>(Some((&item.identity).into()), "color", &mut gaps)
        })
        .collect::<Vec<_>>();
    let color = match input.color {
        Some(_) => map_score_enum::<Color>(input.color, "color", &mut gaps),
        None => color_cycle.first().copied().or_else(|| {
            if process == Some(Process::Reserved) {
                // A reserved mark is not drawn, so it needs no color of its own
                // and the palette is not read for it. The black is a placeholder.
                Some(Color::Black)
            } else {
                resolve_omitted_color(context, &mut gaps)
            }
        }),
    };
    let weight = match input.touch {
        Some(_) => map_score_enum::<Weight>(input.touch, "touch", &mut gaps),
        None => Some(Weight::Pen),
    };
    let style = match input.continuity {
        Some(_) => map_score_enum::<LineStyle>(input.continuity, "continuity", &mut gaps),
        None => Some(LineStyle::Solid),
    };
    // Every tool of Saijiki v4 draws an arc and an outline as one hand contour, which has
    // no dashes (inku-render marks.rs `hand_contour`); only a line and a free line lay a
    // dashed line over their stroke. A dashed or dotted arc or closed shape leaves out
    // only the word (the author's choice, 2026-11-17).
    if let Some(identity) = input.continuity
        && style.is_some_and(|style| style != LineStyle::Solid)
        && (outline || !matches!(primitive, Primitive::Line | Primitive::FreeLine))
    {
        gaps.push(ScoreFieldGap::UnsupportedContinuityWithoutLine {
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    let arc_form = match input.proportion_arc_form {
        Some(identity)
            if primitive != Primitive::Arc
                || identity.category != "ratio"
                || !matches!(identity.id, "semicircle" | "waxing" | "waning" | "crescent") =>
        {
            gaps.push(ScoreFieldGap::ShapeConstraintMismatch { primitive });
            None
        }
        Some(identity) if identity.id == "crescent" => Some(inku_score::ArcForm::Crescent),
        Some(identity) => {
            let offset = match identity.id {
                "waxing" => 90.0,
                "waning" => 270.0,
                _ => 0.0,
            };
            if offset != 0.0 {
                rotation = Some((rotation.unwrap_or(0.0) + offset).rem_euclid(360.0));
            }
            None
        }
        None => None,
    };
    if technical_pen
        && primitive != Primitive::Point
        && let Some(identity) = input.surface
        && matches!(
            identity.id,
            "sweep" | "brushmarks" | "grain" | "stipple" | "aquatint" | "bleed"
        )
    {
        gaps.push(ScoreFieldGap::UnsupportedSurfaceIdentity {
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    let (filled, surface) = if primitive == Primitive::Point
        && let Some(identity) = input.surface
    {
        gaps.push(ScoreFieldGap::UnsupportedSurfaceIdentity {
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
        (true, None)
    } else {
        let closes_area = outline
            || arc_form.is_some()
            || matches!(
                primitive,
                Primitive::Circle
                    | Primitive::Ellipse
                    | Primitive::Square
                    | Primitive::Triangle
                    | Primitive::Polygon
                    | Primitive::Point
                    | Primitive::Cloudform
            );
        match input.surface {
            Some(identity)
                if arc_form.is_some()
                    && (identity.category != "surface" || identity.id != "solid") =>
            {
                gaps.push(ScoreFieldGap::UnsupportedSurfaceIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                });
                (true, None)
            }
            Some(identity) if identity.category == "surface" && identity.id == "none" => {
                (false, None)
            }
            Some(identity) if identity.category == "surface" && identity.id == "solid" => {
                if !closes_area && primitive != Primitive::Arc {
                    // A line or a free line has no face to fill (Saijiki v4).
                    gaps.push(ScoreFieldGap::UnsupportedSurfaceWithoutFace {
                        category: identity.category.to_owned(),
                        id: identity.id.to_owned(),
                    });
                    (false, None)
                } else {
                    // An explicit fill can belong to the closed contour formed by
                    // two checked Touching arcs. Keep that intent for performance.
                    (closes_area || primitive == Primitive::Arc, None)
                }
            }
            // 点描・平行線・交差線・メゾチント lay a face (I-741, Saijiki v4). A line, an
            // open arc or a free line has none: only the word is left out, as 刷毛目 is.
            Some(identity)
                if !closes_area
                    && identity.category == "surface"
                    && matches!(identity.id, "stipple" | "hatch" | "crosshatch" | "aquatint") =>
            {
                gaps.push(ScoreFieldGap::UnsupportedSurfaceWithoutFace {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                });
                (false, None)
            }
            // 刷毛目 lays the bands of a closed shape's face one by one (DDL
            // 25). A line, an open arc or a free line has no face, so only the
            // word is left out and the mark is drawn as written.
            Some(identity)
                if !closes_area
                    && identity.category == "surface"
                    && identity.id == "brushmarks" =>
            {
                gaps.push(ScoreFieldGap::UnsupportedSurfaceBrushmarks {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                });
                (false, None)
            }
            Some(identity) if input.stroke_width.is_some() => {
                gaps.push(ScoreFieldGap::UnsupportedSurfaceWithoutFace {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                });
                (false, None)
            }
            // A named surface texture is itself the area's performance. A flat
            // base fill under it would hide the texture entirely.
            Some(identity) => match surface_spec_from_identity(identity) {
                Ok(spec) => (false, Some(spec)),
                Err(gap) => {
                    gaps.push(gap);
                    (false, None)
                }
            },
            None => (closes_area, None),
        }
    };
    let (filled, surface) = lay_texture_words(
        input, primitive, arc_form, filled, surface, outline, &mut gaps,
    );
    if technical_pen && surface.is_some() {
        for identity in [input.surface_fineness, input.surface_density]
            .into_iter()
            .flatten()
        {
            if !gaps.iter().any(|gap| matches!(gap, ScoreFieldGap::UnsupportedSurfaceFineness { id, .. } if id == identity.id)) {
                gaps.push(ScoreFieldGap::UnsupportedSurfaceFineness { category: identity.category.to_owned(), id: identity.id.to_owned() });
            }
        }
        if let Some(identity) = input.surface_underlayer
            && !gaps
                .iter()
                .any(|gap| matches!(gap, ScoreFieldGap::UnsupportedSurfaceUnderlayer { .. }))
        {
            gaps.push(ScoreFieldGap::UnsupportedSurfaceUnderlayer {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
        }
    }
    let surface_intensity = match input.surface_intensity {
        None => SurfaceIntensity::Normal,
        Some(identity)
            if identity.category == "handling"
                && matches!(identity.id, "dense" | "temperate" | "faint") =>
        {
            // Temperate lays the medium at the tool's own density, as a mark
            // without a handling word is drawn.
            match identity.id {
                "dense" => SurfaceIntensity::Dense,
                "temperate" => SurfaceIntensity::Normal,
                _ => SurfaceIntensity::Faint,
            }
        }
        Some(identity) => {
            gaps.push(ScoreFieldGap::UnsupportedSurfaceIntensity {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
            SurfaceIntensity::Normal
        }
    };
    if technical_pen
        && let Some(identity) = input.surface_intensity
        && identity.category == "handling"
        && identity.id == "dense"
    {
        gaps.push(ScoreFieldGap::UnsupportedSurfaceIntensity {
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    // The digital tool draws a line, an arc, a free line and an outline from grid cells
    // whose tone does not follow the handling (inku-render mark_paths.rs); only its fills
    // and the textured faces read it. On a mark with neither the word says nothing, so it
    // is left out with its reason (Saijiki v4).
    if let Some(identity) = input.surface_intensity
        && input
            .touch
            .is_some_and(|touch| touch.category == "touch" && touch.id == "computer")
        && identity.category == "handling"
        && !filled
        && surface.is_none()
    {
        gaps.push(ScoreFieldGap::UnsupportedSurfaceIntensityForDigital {
            category: identity.category.to_owned(),
            id: identity.id.to_owned(),
        });
    }
    let thinness = match input.thinness {
        None => None,
        Some(CoreModifierValue::Fine) => Some(Thinness::Fine),
        Some(CoreModifierValue::ExtraFine) => Some(Thinness::ExtraFine),
        Some(CoreModifierValue::Thick) => Some(Thinness::Thick),
        Some(CoreModifierValue::ExtraThick) => Some(Thinness::ExtraThick),
        Some(_) => {
            gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
            None
        }
    };
    let action = match input.action {
        Some(identity)
            if identity.category == "movement"
                && identity.id == "draw"
                && matches!(
                    primitive,
                    Primitive::Line | Primitive::Arc | Primitive::FreeLine
                ) =>
        {
            PlacementAction::Place
        }
        Some(identity) if identity.category == "movement" && identity.id == "place" => {
            PlacementAction::Place
        }
        Some(identity)
            if planning && identity.category == "movement" && identity.id == "line_up" =>
        {
            PlacementAction::LineUp
        }
        Some(identity) if planning && identity.category == "movement" && identity.id == "tile" => {
            PlacementAction::Tile
        }
        Some(identity)
            if planning && identity.category == "movement" && identity.id == "scatter" =>
        {
            PlacementAction::Scatter
        }
        Some(identity) if planning && identity.category == "movement" && identity.id == "fill" => {
            PlacementAction::Fill
        }
        Some(identity) => {
            gaps.push(ScoreFieldGap::UnsupportedActionIdentity {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
            PlacementAction::Place
        }
        None => {
            gaps.push(ScoreFieldGap::MissingPlaceAction);
            PlacementAction::Place
        }
    };
    if !color_cycle.is_empty()
        && !matches!(
            action,
            PlacementAction::LineUp
                | PlacementAction::Tile
                | PlacementAction::Scatter
                | PlacementAction::Fill
        )
    {
        gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
    } else if input.color_shift
        && !matches!(action, PlacementAction::LineUp | PlacementAction::Tile)
    {
        // A shift runs once from one end of a row or a tile to the other, which
        // the scattered or filling marks of a sentence have no order for (DDL 23).
        gaps.push(ScoreFieldGap::UnsupportedColorShift);
    } else if input.color_shift && (count as usize) < color_cycle.len() {
        gaps.push(ScoreFieldGap::ColorShiftLongerThanCount);
    }
    let ring = matches!(
        primitive,
        Primitive::Circle | Primitive::Ellipse | Primitive::Arc
    ) && !filled
        && surface.is_none()
        && arc_form.is_none()
        && input.stroke_width.is_none_or(|[a, b]| a == b);
    if input.stroke_width.is_some()
        && !matches!(primitive, Primitive::Line | Primitive::FreeLine)
        && !ring
        || input.follow_path
            && (input.numeric_segment.is_none()
                || action != PlacementAction::LineUp
                || input.angle.is_some()
                || input.numeric_angle.is_some())
    {
        gaps.push(ScoreFieldGap::NumericSegmentConflict);
    }
    let range_use = range_use_for(action, count);
    // A word, a point, a range, and two points each say where the mark goes;
    // two of them together are a conflict.
    let position_sources = usize::from(input.has_named_position)
        + usize::from(input.exact_position().is_some())
        + usize::from(input.numeric_range.is_some())
        + usize::from(input.numeric_segment.is_some());
    let named_region = if input.numeric_range.is_some() && input.group_region.is_some() {
        gaps.push(ScoreFieldGap::UnsupportedNumericRange);
        None
    } else if input.numeric_segment.is_some() && input.group_region.is_some() {
        gaps.push(ScoreFieldGap::UnsupportedNumericSegment);
        None
    } else if position_sources > 1 {
        gaps.push(ScoreFieldGap::NamedAndNumericPositionConflict);
        None
    } else if input.numeric_segment.is_some() {
        if let Some(gap) = numeric_segment_gap(input, primitive, action, count) {
            gaps.push(gap);
        }
        None
    } else if let Some(region) = input.group_region {
        Some(region)
    } else if let Some(range) = input.numeric_range {
        crate::geometry::anchor_bounds(
            crate::geometry::RangeSource::Numeric(range),
            range_use,
            input.angle_context.expect("verified occurrence"),
        )
    } else if input.has_named_position {
        if let Some(region) = input
            .named_position
            .filter(|place| place.category == "place")
            .and_then(|place| {
                crate::geometry::anchor_bounds(
                    crate::geometry::RangeSource::Named(place.id),
                    range_use,
                    input.angle_context.expect("verified occurrence"),
                )
            })
        {
            Some(region)
        } else {
            gaps.push(ScoreFieldGap::UnsupportedNamedPosition);
            None
        }
    } else if input.exact_position().is_none() && action == PlacementAction::Fill {
        Some([0.0, 0.0, 1.0, 1.0])
    } else if input.exact_position().is_none() {
        crate::geometry::anchor_bounds(
            crate::geometry::RangeSource::Omitted,
            range_use,
            input.angle_context.expect("verified occurrence"),
        )
    } else {
        None
    };
    if input.exact_geometry().is_none()
        && !matches!(
            primitive,
            Primitive::Line
                | Primitive::Circle
                | Primitive::Ellipse
                | Primitive::Cloudform
                | Primitive::Square
                | Primitive::Triangle
                | Primitive::Polygon
                | Primitive::Arc
                | Primitive::Point
                | Primitive::FreeLine
        )
    {
        if input.relative_scale.is_some() {
            gaps.push(ScoreFieldGap::UnsupportedRelativeScalePrimitive { primitive });
        } else {
            gaps.push(ScoreFieldGap::MissingExplicitGeometry);
        }
    }
    if input.has_unsupported_meaning {
        gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
    }
    let ink_spread = match input.ink_spread {
        None => None,
        Some(identity)
            if technical_pen && identity.category == "variation" && identity.id == "bleeding" =>
        {
            gaps.push(ScoreFieldGap::UnsupportedInkSpreadForTechnicalPen {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
            None
        }
        Some(identity) if identity.category == "variation" && identity.id == "bleeding" => {
            Some(inku_score::InkSpread::Bleed)
        }
        Some(_) => {
            gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
            None
        }
    };
    // An amplitude word without a sway word (DDL 24) is left out with its own
    // reason, and the rest of the mark is lowered again without it.
    if let Some(amplitude) = input.fluctuation[0]
        && input.fluctuation[2].is_none()
    {
        gaps.push(ScoreFieldGap::FluctuationAmplitudeWithoutQuality {
            category: amplitude.category.to_owned(),
            id: amplitude.id.to_owned(),
        });
    }
    let variation = if input
        .fluctuation
        .iter()
        .flatten()
        .any(|identity| identity.category != "variation")
    {
        gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
        None
    } else {
        match crate::fluctuation::resolve_fluctuation(
            input.fluctuation[0].map(|identity| identity.id),
            input.fluctuation[1].map(|identity| identity.id),
            input.fluctuation[2].map(|identity| identity.id),
        ) {
            Ok(variation) => variation,
            Err(()) => {
                gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
                None
            }
        }
    };
    if variation.is_some()
        && !matches!(
            primitive,
            Primitive::Line
                | Primitive::Arc
                | Primitive::Circle
                | Primitive::Ellipse
                | Primitive::Square
                | Primitive::Triangle
                | Primitive::Polygon
                | Primitive::Cloudform
                | Primitive::FreeLine
        )
    {
        if primitive == Primitive::Point {
            // A point does not sway (Saijiki v4): only the sway words are left out and
            // the point is drawn. Before v4 the whole sentence was left undrawn.
            let identity = input.fluctuation[2]
                .or(input.fluctuation[0])
                .or(input.fluctuation[1])
                .expect("a variation has a sway word");
            gaps.push(ScoreFieldGap::UnsupportedFluctuationOnPoint {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
        } else {
            gaps.push(ScoreFieldGap::UnsupportedInstructionMeaning);
        }
    }
    let fade_within = match within_mark(input, primitive, filled || surface.is_some()) {
        Ok(f) => f,
        Err(gap) => {
            gaps.push(gap);
            None
        }
    };
    if !gaps.is_empty() {
        return Err(gaps);
    }

    let placement = match (input.exact_position(), named_region, input.numeric_segment) {
        (Some(position), None, None) => ScorePlacement::Numeric(position),
        (None, Some(region), None) => ScorePlacement::Named(region),
        (None, None, Some(segment)) => {
            ScorePlacement::Segment(segment_ends(segment).map_err(|gap| vec![gap])?)
        }
        _ => unreachable!("checked position authority"),
    };
    let (mut dimensions, _) =
        resolve_size_candidates(input, context, primitive).map_err(|gap| vec![gap])?;
    if let Some(aspect) = input.object_aspect {
        let explicit_box = matches!(
            input.explicit_geometry,
            Some(crate::SemanticExplicitGeometry::WidthHeight { .. })
        );
        dimensions =
            object_box_dimensions(dimensions, aspect, explicit_box).map_err(|gap| vec![gap])?;
    }
    if let ScorePlacement::Numeric(position) = placement {
        let x = Rational::from_decimal(position.x).map_err(|gap| vec![gap])?;
        let y = Rational::from_decimal(position.y).map_err(|gap| vec![gap])?;
        if !x.in_unit_interval() || !y.in_unit_interval() {
            return Err(vec![ScoreFieldGap::PositionOutOfRange]);
        }
    }
    Ok(ResolvedObject {
        fade_within,
        arc_form,
        primitive,
        count,
        action,
        dimensions,
        placement,
        rotation,
        layout_direction,
        appearance: ResolvedObjectAppearance {
            filled,
            continuity: style.expect("checked continuity"),
            touch: weight.expect("checked touch"),
            color: color.expect("checked color"),
            fluctuation: variation,
            ink_spread,
            thinness,
            surface,
            surface_intensity,
            process,
        },
        color_cycle,
        color_shift: input.color_shift,
    })
}

/// Where a group of different shapes goes: over a range, or at the point or
/// between the two points its first member carries for it.
enum GroupPlace {
    Range {
        region: [f64; 4],
        bounds: crate::geometry::RationalRange,
    },
    Spot(GroupSpot),
}

/// A point, or two points, that place a group of different shapes as they
/// place copies of one shape (DDL 42).
#[derive(Clone, Copy)]
struct GroupSpot {
    /// The point, or the middle of the two points, as one point of a range.
    region: [f64; 4],
    /// The two points a row runs between.
    row: Option<[Rational; 4]>,
}

/// The point or two points `entity` carries for a group that lays out `count`
/// occurrences by `action`, or `None` when it carries neither. As for one
/// shape, a point off the canvas places nothing, two points are only the ends
/// of a row of two or more, and a fill takes a region rather than a point.
fn group_spot(
    entity: &crate::SemanticEntity,
    action: PlacementAction,
    count: u64,
    canvas: CanvasFormat,
) -> Result<Option<GroupSpot>, ScoreFieldGap> {
    if let Some(position) = &entity.numeric_position {
        if action == PlacementAction::Fill {
            return Err(ScoreFieldGap::InvalidFillTarget);
        }
        let exact: crate::geometry::ExactPosition = position.into();
        let x = Rational::from_decimal(exact.x)?;
        let y = Rational::from_decimal(exact.y)?;
        if !x.in_unit_interval() || !y.in_unit_interval() {
            return Err(ScoreFieldGap::PositionOutOfRange);
        }
        let (x, y) = (x.to_f64()?, y.to_f64()?);
        return Ok(Some(GroupSpot {
            region: [x, y, x, y],
            row: None,
        }));
    }
    let Some(segment) = entity
        .numeric_segment
        .as_ref()
        .filter(|segment| segment.via.is_empty())
    else {
        return Ok(None);
    };
    if action != PlacementAction::LineUp || count < 2 {
        return Err(ScoreFieldGap::UnsupportedNumericSegment);
    }
    let ends = segment_ends(segment)?;
    // The cells of any row up to `count` stay representable, so the recipe can
    // be built after a member that cannot be drawn has left the group.
    for extent in segment_span(ends, canvas)? {
        extent.mul_i128(count.into())?;
        extent.div_i128(count.max(1).into())?;
    }
    let x = reduced_ratio(ends[0].add(ends[2])?.div_i128(2)?).to_f64()?;
    let y = reduced_ratio(ends[1].add(ends[3])?.div_i128(2)?).to_f64()?;
    Ok(Some(GroupSpot {
        region: [x, y, x, y],
        row: Some(ends),
    }))
}

impl GroupSpot {
    /// The recipe of `n` occurrences; a row sets the domain its cells divide.
    fn recipe(
        self,
        action: PlacementAction,
        n: u64,
        domain: &mut [Rational; 2],
        canvas: CanvasFormat,
    ) -> Result<PlacementRecipe, ScoreFieldGap> {
        match self.row {
            None => placement_recipe(action, n, *domain, [1, 0], true),
            Some(ends) => segment_row(ends, n, domain, canvas),
        }
    }
}

/// The action a group's layout performs, or `None` for cells, which the
/// performance sizes from the drawn copies.
fn group_layout_action(layout: inku_score::GroupLayout) -> Option<PlacementAction> {
    match layout {
        inku_score::GroupLayout::Overlap => Some(PlacementAction::Place),
        inku_score::GroupLayout::HorizontalSourceOrder => Some(PlacementAction::LineUp),
        inku_score::GroupLayout::Scatter => Some(PlacementAction::Scatter),
        inku_score::GroupLayout::Tile => Some(PlacementAction::Tile),
        inku_score::GroupLayout::Cells => None,
    }
}

/// How a coordinated group uses the range of its position: overlapping members
/// place at one spot, and every other layout distributes over the range.
fn group_range_use(layout: inku_score::GroupLayout) -> crate::geometry::RangeUse {
    match layout {
        inku_score::GroupLayout::Overlap => crate::geometry::RangeUse::Place,
        inku_score::GroupLayout::HorizontalSourceOrder
        | inku_score::GroupLayout::Scatter
        | inku_score::GroupLayout::Tile
        | inku_score::GroupLayout::Cells => crate::geometry::RangeUse::Distribute,
    }
}

/// The group's anchor region over its range: the shrunk range for overlapping
/// members, the range itself for a tile or cells, and the range's center for a
/// line-up or scatter.
fn group_anchor_region(
    layout: inku_score::GroupLayout,
    range: crate::geometry::RationalRange,
) -> Option<[f64; 4]> {
    let as_f64 = |bounds: crate::geometry::RationalRange| bounds.map(|(n, d)| n as f64 / d as f64);
    Some(match layout {
        inku_score::GroupLayout::Overlap => as_f64(crate::geometry::place_anchor_bounds(range)?),
        inku_score::GroupLayout::Tile | inku_score::GroupLayout::Cells => as_f64(range),
        inku_score::GroupLayout::HorizontalSourceOrder | inku_score::GroupLayout::Scatter => {
            distribution_anchor(PlacementAction::Scatter, as_f64(range))
        }
    })
}

/// How a placement uses the range of its position. A tile always fills its
/// range; a scatter of more than one mark stays inside it; a line-up of more
/// than one mark runs across the canvas through its center, along its long
/// side unless a direction is written (`line_up_chord`); one mark, or several
/// placed at one spot, anchors in the shrunk range.
fn range_use_for(action: PlacementAction, count: u32) -> crate::geometry::RangeUse {
    match action {
        PlacementAction::Tile => crate::geometry::RangeUse::Distribute,
        PlacementAction::LineUp | PlacementAction::Scatter if count > 1 => {
            crate::geometry::RangeUse::Distribute
        }
        _ => crate::geometry::RangeUse::Place,
    }
}

/// The axis a line-up runs along when its direction is omitted: vertical for a
/// range taller than it is wide in canvas fractions (a left or right edge),
/// otherwise horizontal. The whole canvas and the middle cell stay horizontal.
pub(crate) fn range_long_axis(range: crate::geometry::RationalRange) -> [i8; 2] {
    let extent = |start: (u64, u64), end: (u64, u64)| {
        let (a, b) = (i128::from(start.0), i128::from(start.1));
        let (c, d) = (i128::from(end.0), i128::from(end.1));
        (c * b - a * d, b * d)
    };
    let (width_n, width_d) = extent(range[0], range[2]);
    let (height_n, height_d) = extent(range[1], range[3]);
    if height_n * width_d > width_n * height_d {
        [0, 1]
    } else {
        [1, 0]
    }
}

/// Where a line-up of more than one mark over a range runs: on the chord that
/// the line through the range's center, along the row's axis, cuts across the
/// canvas, in equal cells (the author's decision of 2026-10-19; a row as long
/// as the canvas around an off-center range put marks off the canvas). A
/// horizontal or vertical chord crosses the whole canvas, so the row only
/// moves to the canvas's center along itself and `domain` is kept. A diagonal
/// chord can be shorter than the canvas's short side, so `domain` (the canvas
/// measured on its short side) is scaled by the chord's share of that side:
/// the step is then the chord over the count, also when a count is reduced
/// for resources. Returns the chord's middle in canvas fractions when it is
/// not the range's center.
fn line_up_chord(
    range: crate::geometry::RationalRange,
    axis: [i8; 2],
    domain: &mut [Rational; 2],
) -> Result<Option<[Rational; 2]>, ScoreFieldGap> {
    let fraction = |(numerator, denominator): (u64, u64)| {
        Rational::from_ratio(numerator.into(), denominator.into())
    };
    let middle = |start: (u64, u64), end: (u64, u64)| -> Result<Rational, ScoreFieldGap> {
        Ok(reduced_ratio(
            fraction(start)?.add(fraction(end)?)?.div_i128(2)?,
        ))
    };
    let max = |a: Rational, b: Rational| -> Result<Rational, ScoreFieldGap> {
        Ok(if a.le(b)? { b } else { a })
    };
    let min = |a: Rational, b: Rational| -> Result<Rational, ScoreFieldGap> {
        Ok(if a.le(b)? { a } else { b })
    };
    let center = [middle(range[0], range[2])?, middle(range[1], range[3])?];
    let zero = Rational::from_ratio(0, 1)?;
    let half = Rational::from_ratio(1, 2)?;
    let shift = match axis {
        [1, 0] => [half.sub(center[0])?, zero],
        [0, 1] => [zero, half.sub(center[1])?],
        [1, sign] => {
            // In short-side units the canvas is `domain`, and the row's line
            // is (x + t, y + sign t) through the range's center (x, y).
            let [width, height] = *domain;
            let (x, y) = (center[0].mul(width)?, center[1].mul(height)?);
            let (low, high) = if sign > 0 {
                (zero.sub(y)?, height.sub(y)?)
            } else {
                (y.sub(height)?, y)
            };
            let start = max(zero.sub(x)?, low)?;
            let end = min(width.sub(x)?, high)?;
            let length = reduced_ratio(end.sub(start)?);
            *domain = [
                reduced_ratio(width.mul(length)?),
                reduced_ratio(height.mul(length)?),
            ];
            let along = reduced_ratio(start.add(end)?.div_i128(2)?);
            [along.div(width)?, along.mul_i128(sign.into())?.div(height)?]
        }
        _ => unreachable!("closed layout axes"),
    };
    if shift.iter().all(|value| value.numerator() == 0) {
        return Ok(None);
    }
    Ok(Some([
        reduced_ratio(center[0].add(shift[0])?),
        reduced_ratio(center[1].add(shift[1])?),
    ]))
}

/// Scale a canvas-sized domain to the range, axis by axis. The marks of a
/// scatter or tile then stay inside the range instead of spreading over a
/// canvas-sized area around it. A line-up runs its chord across the canvas
/// instead (`line_up_chord`).
/// The paper as a domain in units of its shorter side (a square is `[1, 1]`), which a group's
/// range then scales; each caller keeps its own condition for scaling.
fn canvas_domain(context: ScoreLoweringContext) -> Result<[Rational; 2], ScoreFieldGap> {
    let (width, height) = context.canvas_format.integer_ratio();
    let short = width.min(height);
    Ok([
        Rational::from_ratio(width.into(), short.into())?,
        Rational::from_ratio(height.into(), short.into())?,
    ])
}

fn scale_domain_to_range(
    domain: &mut [Rational; 2],
    range: crate::geometry::RationalRange,
) -> Result<(), ScoreFieldGap> {
    for axis in 0..2 {
        let (end_n, end_d) = range[axis + 2];
        let (start_n, start_d) = range[axis];
        let extent = Rational::from_ratio(end_n.into(), end_d.into())?
            .sub(Rational::from_ratio(start_n.into(), start_d.into())?)?;
        domain[axis] = domain[axis].mul(extent)?;
    }
    Ok(())
}

/// The anchor region of a distribution over `range`. A tile stays at the
/// range's origin (the renderer places a named grid there), while a line-up or
/// scatter centers its group on the range's center point; a line-up then moves
/// to the middle of its chord (`line_up_chord`).
fn distribution_anchor(action: PlacementAction, range: [f64; 4]) -> [f64; 4] {
    if action == PlacementAction::Tile {
        return range;
    }
    let x = (range[0] + range[2]) / 2.0;
    let y = (range[1] + range[3]) / 2.0;
    [x, y, x, y]
}

/// What two points written in numbers cannot do here (stage B-2a, the
/// author's decision of 2026-10-19). They set the ends of a row of two marks
/// or more, or of one line or free line drawn between them, so they leave no
/// room for a row's direction word, or for a line's length, size or direction.
fn numeric_segment_gap(
    input: ScoreLoweringInput<'_>,
    primitive: Primitive,
    action: PlacementAction,
    count: u32,
) -> Option<ScoreFieldGap> {
    match action {
        PlacementAction::LineUp
            if input
                .numeric_segment
                .is_some_and(|s| s.via.len() > crate::numeric_range::MAX_PATH_VIA_POINTS) =>
        {
            Some(ScoreFieldGap::UnsupportedNumericSegment)
        }
        PlacementAction::LineUp if count > 1 => input
            .layout_direction
            .is_some()
            .then_some(ScoreFieldGap::NumericSegmentConflict),
        PlacementAction::Place
            if count == 1
                && input.numeric_segment.is_some()
                && matches!(primitive, Primitive::Line | Primitive::FreeLine) =>
        {
            let sized = input.explicit_geometry.is_some()
                || !input.additional_explicit_geometries.is_empty()
                || input.relative_scale.is_some()
                || !input.additional_relative_scales.is_empty()
                || input.proportion_width_extent.is_some()
                || !input.additional_width_extents.is_empty();
            (sized || input.angle.is_some() || input.numeric_angle.is_some())
                .then_some(ScoreFieldGap::NumericSegmentConflict)
        }
        _ => Some(ScoreFieldGap::UnsupportedNumericSegment),
    }
}

/// The two points of a numeric segment as exact canvas fractions.
fn segment_ends(segment: &crate::SemanticNumericSegment) -> Result<[Rational; 4], ScoreFieldGap> {
    let mut ends = [Rational::from_ratio(0, 1)?; 4];
    for (output, (numerator, denominator)) in ends.iter_mut().zip(segment.rational_ends()) {
        *output = Rational::from_ratio(i128::from(numerator), i128::from(denominator))?;
    }
    Ok(ends)
}

/// From the first point of a segment to the second, in canvas-short-edge units.
pub(crate) fn segment_span(
    ends: [Rational; 4],
    canvas: CanvasFormat,
) -> Result<[Rational; 2], ScoreFieldGap> {
    let (width, height) = canvas.integer_ratio();
    let short = width.min(height);
    Ok([
        reduced_ratio(
            ends[2]
                .sub(ends[0])?
                .mul_ratio(width.into(), short.into())?,
        ),
        reduced_ratio(
            ends[3]
                .sub(ends[1])?
                .mul_ratio(height.into(), short.into())?,
        ),
    ])
}

/// The recipe of a row of `n` marks between two points written in numbers:
/// the first mark on the first point, the last on the second, and equal steps
/// between; a single mark is translated to the middle. A row along an axis,
/// written left to right or top to bottom, is a horizontal or vertical line;
/// any other row steps from the first point to the second.
pub(crate) fn segment_row_recipe(
    span: [Rational; 2],
    n: u64,
) -> Result<PlacementRecipe, ScoreFieldGap> {
    if n == 0 {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    let intervals = i128::from(n.max(2) - 1);
    let x = reduced_ratio(span[0].div_i128(intervals)?);
    let y = reduced_ratio(span[1].div_i128(intervals)?);
    Ok(match (x.numerator().signum(), y.numerator().signum()) {
        (1, 0) => PlacementRecipe::HorizontalLine { cell_width: x },
        (0, 1) => PlacementRecipe::VerticalLine { cell_height: y },
        _ => PlacementRecipe::DiagonalLine { step: [x, y] },
    })
}

/// The recipe of a row of `n` marks between two points, with the domain its
/// cells divide: n cells along a horizontal or vertical row, as a named row's
/// cells divide the canvas; the canvas for any other row.
fn segment_row(
    ends: [Rational; 4],
    n: u64,
    domain: &mut [Rational; 2],
    canvas: CanvasFormat,
) -> Result<PlacementRecipe, ScoreFieldGap> {
    let recipe = segment_row_recipe(segment_span(ends, canvas)?, n)?;
    match &recipe {
        PlacementRecipe::HorizontalLine { cell_width } => {
            domain[0] = reduced_ratio(cell_width.mul_i128(n.into())?);
        }
        PlacementRecipe::VerticalLine { cell_height } => {
            domain[1] = reduced_ratio(cell_height.mul_i128(n.into())?);
        }
        _ => {}
    }
    Ok(recipe)
}

/// A line drawn between two points written in numbers: from the first to the
/// second, with no rotation.
fn lower_segment_geometry(ends: [Rational; 4]) -> Result<LoweredGeometry, ScoreFieldGap> {
    Ok(LoweredGeometry {
        from: Some(Point::new(ends[0].to_f64()?, ends[1].to_f64()?)),
        to: Some(Point::new(ends[2].to_f64()?, ends[3].to_f64()?)),
        center: None,
        radius: None,
        position: None,
        size: None,
        angle_start: None,
        angle_end: None,
        at: None,
    })
}

/// Carry a process word (こうてい, Score 0.25.0) to the mark. The three words
/// say how the mark's making shows: 削り跡 and 重ね描き go on any mark, and 塗り残し
/// goes on a closed shape only, since a line, an open arc or a free line has no
/// shape to leave unpainted. Elsewhere only the word is left out and the mark is
/// drawn as written. (An object type's invisible box takes no process, and a
/// macro emits none: the caller's word is turned away as unbound.)
fn lay_process_word(
    input: ScoreLoweringInput<'_>,
    primitive: Primitive,
    outline: bool,
    gaps: &mut Vec<ScoreFieldGap>,
) -> Option<Process> {
    let identity = input.surface_process?;
    let process = match (identity.category, identity.id) {
        ("process", "scraped") => Some(Process::Scraped),
        ("process", "reserved") => Some(Process::Reserved),
        ("process", "restated") => Some(Process::Restated),
        _ => None,
    };
    let closed = outline
        || matches!(
            primitive,
            Primitive::Circle
                | Primitive::Ellipse
                | Primitive::Square
                | Primitive::Triangle
                | Primitive::Polygon
                | Primitive::Point
                | Primitive::Cloudform
        )
        || (primitive == Primitive::Arc
            && input
                .proportion_arc_form
                .is_some_and(|form| form.id == "crescent"));
    match process {
        Some(process) if closed || process != Process::Reserved => Some(process),
        _ => {
            gaps.push(ScoreFieldGap::UnsupportedProcess {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
            None
        }
    }
}

/// What a fineness word (きめ, DDL 24) sets on a named texture: its scale (the
/// size of each unit, the area it covers kept) or its density (how many units).
/// The values are the strengths the author chose from the second trial
/// (2026-10-22).
enum TextureFineness {
    Scale(f64),
    Density(f64),
}

fn texture_fineness(id: &str) -> Option<TextureFineness> {
    match id {
        "fine_grained" => Some(TextureFineness::Scale(0.05)),
        "coarse_grained" => Some(TextureFineness::Scale(0.90)),
        "packed" => Some(TextureFineness::Density(0.85)),
        "sparse" => Some(TextureFineness::Density(0.05)),
        _ => None,
    }
}

/// Lay the fineness and underlayer words (DDL 24) on a named texture of a
/// closed shape: a fineness sets the texture's scale or density, and an
/// underlayer lays the tool's paint under it. On any other mark the word says
/// nothing, so only that word is left out and the mark is drawn as written.
fn lay_texture_words(
    input: ScoreLoweringInput<'_>,
    primitive: Primitive,
    arc_form: Option<inku_score::ArcForm>,
    filled: bool,
    mut surface: Option<SurfaceSpec>,
    outline: bool,
    gaps: &mut Vec<ScoreFieldGap>,
) -> (bool, Option<SurfaceSpec>) {
    let lays_texture = arc_form.is_none()
        && (outline
            || matches!(
                primitive,
                Primitive::Circle
                    | Primitive::Ellipse
                    | Primitive::Square
                    | Primitive::Triangle
                    | Primitive::Polygon
                    | Primitive::Cloudform
            ))
        && surface.as_ref().is_some_and(|spec| {
            matches!(
                spec.texture,
                SurfaceTexture::Sweep
                    | SurfaceTexture::Brushmarks
                    | SurfaceTexture::Grain
                    | SurfaceTexture::Stipple
                    | SurfaceTexture::Hatch
                    | SurfaceTexture::Crosshatch
                    | SurfaceTexture::Aquatint
            )
        });
    for identity in [input.surface_fineness, input.surface_density]
        .into_iter()
        .flatten()
    {
        match (
            identity.category,
            texture_fineness(identity.id),
            surface.as_mut(),
        ) {
            ("fineness", Some(fineness), Some(spec)) if lays_texture => match fineness {
                TextureFineness::Scale(scale) => spec.scale = scale,
                TextureFineness::Density(density) => spec.density = density,
            },
            _ => gaps.push(ScoreFieldGap::UnsupportedSurfaceFineness {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            }),
        }
    }
    let mut filled = filled;
    if let Some(identity) = input.surface_underlayer {
        if lays_texture && identity.category == "underlayer" && identity.id == "underpainted" {
            filled = true;
        } else {
            gaps.push(ScoreFieldGap::UnsupportedSurfaceUnderlayer {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
        }
    }
    (filled, surface)
}

fn surface_spec_from_identity(
    identity: SemanticInputIdentity<'_>,
) -> Result<SurfaceSpec, ScoreFieldGap> {
    let texture: SurfaceTexture = match (identity.category, identity.id) {
        (
            "surface",
            "sweep" | "brushmarks" | "grain" | "stipple" | "hatch" | "crosshatch" | "bleed"
            | "aquatint",
        ) => serde_json::from_value(serde_json::Value::String(identity.id.to_owned())).map_err(
            |_| ScoreFieldGap::UnsupportedSurfaceIdentity {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            },
        )?,
        _ => {
            return Err(ScoreFieldGap::UnsupportedSurfaceIdentity {
                category: identity.category.to_owned(),
                id: identity.id.to_owned(),
            });
        }
    };
    Ok(
        serde_json::from_value(serde_json::json!({ "texture": texture }))
            .expect("shared SurfaceSpec defaults accept a supported texture"),
    )
}

fn canvas_ground_spec_from_identity(
    identity: &SemanticIdentity,
) -> Result<CanvasGroundSpec, ScoreFieldGap> {
    let material: GroundMaterial = match (identity.category.as_str(), identity.id.as_str()) {
        (
            "ground",
            "paper" | "washi" | "ink_wash" | "charcoal_ground" | "canvas" | "drawing_paper"
            | "mezzotint",
        ) => serde_json::from_value(serde_json::Value::String(identity.id.clone()))
            .map_err(|_| ScoreFieldGap::UnsupportedGround)?,
        _ => return Err(ScoreFieldGap::UnsupportedGround),
    };
    Ok(
        serde_json::from_value(serde_json::json!({ "material": material }))
            .expect("shared CanvasGroundSpec defaults accept a supported material"),
    )
}

fn resolve_omitted_color(
    context: ScoreLoweringContext,
    gaps: &mut Vec<ScoreFieldGap>,
) -> Option<Color> {
    let Some(resolved_palette) = context.resolved_palette else {
        gaps.push(ScoreFieldGap::MissingResolvedPaletteContext);
        return None;
    };
    // A support that covers the background (the mezzotint plate, the charcoal)
    // lays its own body over it, so the mark is told from what the support
    // shows there (DDL engine 61). The DDL writes no tone, so the tone under the
    // body is the background itself.
    let background = context
        .ground
        .filter(|material| material.covers_the_background())
        .map_or_else(
            || resolved_palette.background().oklch_lightness(),
            |material| {
                let tone = resolved_palette
                    .background()
                    .concrete_rgb()
                    .map(|channel| f64::from(channel) / 255.0);
                oklab_from_srgb(shown_support(material, tone))[0]
            },
        );
    let black_distance = (background - resolved_palette.black().oklch_lightness()).abs();
    let white_distance = (background - resolved_palette.white().oklch_lightness()).abs();
    Some(if black_distance >= white_distance {
        Color::Black
    } else {
        Color::White
    })
}

fn map_score_enum<T: serde::de::DeserializeOwned>(
    identity: Option<SemanticInputIdentity<'_>>,
    owner: &str,
    gaps: &mut Vec<ScoreFieldGap>,
) -> Option<T> {
    let Some(identity) = identity else {
        gaps.push(match owner {
            "color" => ScoreFieldGap::MissingColor,
            "touch" => ScoreFieldGap::MissingTouch,
            "continuity" => ScoreFieldGap::MissingContinuity,
            _ => unreachable!(),
        });
        return None;
    };
    match serde_json::from_value(serde_json::Value::String(identity.id.to_owned())) {
        Ok(value) => Some(value),
        Err(_) => {
            gaps.push(match owner {
                "color" => ScoreFieldGap::UnsupportedColorIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                },
                "touch" => ScoreFieldGap::UnsupportedTouchIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                },
                "continuity" => ScoreFieldGap::UnsupportedContinuityIdentity {
                    category: identity.category.to_owned(),
                    id: identity.id.to_owned(),
                },
                _ => unreachable!(),
            });
            None
        }
    }
}

#[derive(Clone)]
struct LoweredGeometry {
    from: Option<Point>,
    to: Option<Point>,
    center: Option<Point>,
    radius: Option<f64>,
    position: Option<Point>,
    size: Option<Point>,
    angle_start: Option<f64>,
    angle_end: Option<f64>,
    at: Option<AtRegion>,
}

#[derive(Clone, Copy)]
enum ScorePlacement {
    Numeric(crate::geometry::ExactPosition),
    Named([f64; 4]),
    /// Two points written in numbers, in canvas fractions: horizontal and
    /// vertical of the first point, then of the second.
    Segment([Rational; 4]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResolvedGeometryDimensions {
    Bbox { width: Rational, height: Rational },
    RegularTriangle { side: Rational },
    Polygon { radius: Rational, sides: u8 },
    Line { length: Rational },
    Circle { radius: Rational },
    Arc { chord: Rational, sagitta: Rational },
    Point { radius: Rational },
    CenteredSize { width: Rational, height: Rational },
    Square { side: Rational },
}

/// A word's ordinary or side-sized box keeps the long side resolved for a
/// square. Explicit width and height instead retain the author's dimensions.
fn object_box_dimensions(
    dimensions: ResolvedGeometryDimensions,
    aspect: (u8, u8),
    explicit_box: bool,
) -> Result<ResolvedGeometryDimensions, ScoreFieldGap> {
    if explicit_box {
        return Ok(dimensions);
    }
    let long = match dimensions {
        ResolvedGeometryDimensions::Square { side } => side,
        ResolvedGeometryDimensions::Bbox { width, height } => {
            if width.le(height)? {
                height
            } else {
                width
            }
        }
        _ => {
            return Err(ScoreFieldGap::GeometryDimensionMismatch {
                primitive: Primitive::Square,
            });
        }
    };
    let (width, height) = (i128::from(aspect.0), i128::from(aspect.1));
    let longest = width.max(height);
    if width == 0 || height == 0 {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    Ok(ResolvedGeometryDimensions::Bbox {
        width: reduced_ratio(long.mul_ratio(width, longest)?),
        height: reduced_ratio(long.mul_ratio(height, longest)?),
    })
}

#[cfg(test)]
mod object_box_tests {
    use super::*;

    #[test]
    fn a_box_uses_the_square_long_side_unless_width_and_height_are_explicit() {
        let side = Rational::from_ratio(6, 25).unwrap();
        let short = Rational::from_ratio(3, 25).unwrap();
        assert_eq!(
            object_box_dimensions(ResolvedGeometryDimensions::Square { side }, (2, 1), false)
                .unwrap(),
            ResolvedGeometryDimensions::Bbox {
                width: side,
                height: short
            }
        );
        assert_eq!(
            object_box_dimensions(ResolvedGeometryDimensions::Square { side }, (1, 2), false)
                .unwrap(),
            ResolvedGeometryDimensions::Bbox {
                width: short,
                height: side
            }
        );
        let written = ResolvedGeometryDimensions::Bbox {
            width: short,
            height: side,
        };
        assert_eq!(
            object_box_dimensions(written, (2, 1), true).unwrap(),
            written
        );
    }
}

/// The reference extent is measured before any instruction rotation or ink variation.
pub(crate) fn reference_extent(
    dimensions: ResolvedGeometryDimensions,
) -> Result<Rational, ScoreFieldGap> {
    match dimensions {
        ResolvedGeometryDimensions::Bbox { width, .. }
        | ResolvedGeometryDimensions::CenteredSize { width, .. } => Ok(width),
        ResolvedGeometryDimensions::RegularTriangle { side }
        | ResolvedGeometryDimensions::Square { side } => Ok(side),
        ResolvedGeometryDimensions::Line { length } => Ok(length),
        ResolvedGeometryDimensions::Arc { chord, .. } => Ok(chord),
        ResolvedGeometryDimensions::Circle { radius }
        | ResolvedGeometryDimensions::Point { radius } => radius.mul_i128(2),
        ResolvedGeometryDimensions::Polygon { radius, sides } => {
            let mut minimum = f64::INFINITY;
            let mut maximum = f64::NEG_INFINITY;
            for vertex in 0..sides {
                let angle = -std::f64::consts::FRAC_PI_2
                    + std::f64::consts::TAU * f64::from(vertex) / f64::from(sides);
                minimum = minimum.min(angle.dcos());
                maximum = maximum.max(angle.dcos());
            }
            radius.mul(finite_geometry_ratio(maximum - minimum)?)
        }
    }
}

// Curved reference bounds and regular polygon trigonometry have one finite precision boundary.
fn finite_geometry_ratio(value: f64) -> Result<Rational, ScoreFieldGap> {
    if !value.is_finite() || value <= 0.0 || value > 1_000_000.0 {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    Rational::from_ratio(
        (value * 1_000_000_000_000.0).round() as i128,
        1_000_000_000_000,
    )
}

fn scale_dimensions(
    dimensions: ResolvedGeometryDimensions,
    factor: Rational,
) -> Result<ResolvedGeometryDimensions, ScoreFieldGap> {
    let factor = reduced_ratio(factor);
    Ok(match dimensions {
        ResolvedGeometryDimensions::Bbox { width, height } => ResolvedGeometryDimensions::Bbox {
            width: width.mul(factor)?,
            height: height.mul(factor)?,
        },
        ResolvedGeometryDimensions::CenteredSize { width, height } => {
            ResolvedGeometryDimensions::CenteredSize {
                width: width.mul(factor)?,
                height: height.mul(factor)?,
            }
        }
        ResolvedGeometryDimensions::RegularTriangle { side } => {
            ResolvedGeometryDimensions::RegularTriangle {
                side: side.mul(factor)?,
            }
        }
        ResolvedGeometryDimensions::Square { side } => ResolvedGeometryDimensions::Square {
            side: side.mul(factor)?,
        },
        ResolvedGeometryDimensions::Line { length } => ResolvedGeometryDimensions::Line {
            length: length.mul(factor)?,
        },
        ResolvedGeometryDimensions::Arc { chord, sagitta } => ResolvedGeometryDimensions::Arc {
            chord: chord.mul(factor)?,
            sagitta: sagitta.mul(factor)?,
        },
        ResolvedGeometryDimensions::Circle { radius } => ResolvedGeometryDimensions::Circle {
            radius: radius.mul(factor)?,
        },
        ResolvedGeometryDimensions::Point { radius } => ResolvedGeometryDimensions::Point {
            radius: radius.mul(factor)?,
        },
        ResolvedGeometryDimensions::Polygon { radius, sides } => {
            ResolvedGeometryDimensions::Polygon {
                radius: radius.mul(factor)?,
                sides,
            }
        }
    })
}

fn reduced_ratio(value: Rational) -> Rational {
    let mut a = value.numerator.unsigned_abs();
    let mut b = value.denominator as u128;
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let divisor = a.max(1) as i128;
    Rational {
        numerator: value.numerator / divisor,
        denominator: value.denominator / divisor,
    }
}

fn resolve_size_candidates(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
    primitive: Primitive,
) -> Result<(ResolvedGeometryDimensions, Vec<Rational>), ScoreFieldGap> {
    let resolve = |geometry: Option<crate::geometry::ExactGeometry>,
                   scale: Option<CoreModifierValue>|
     -> Result<ResolvedGeometryDimensions, ScoreFieldGap> {
        if let Some(form) = input.proportion_arc_form {
            if primitive != Primitive::Arc || form.category != "ratio" {
                return Err(ScoreFieldGap::ShapeConstraintMismatch { primitive });
            }
            if form.id == "crescent" {
                if input.proportion_aspect.is_some()
                    || input
                        .shape_constraint
                        .is_some_and(|constraint| constraint.regular || constraint.sides.is_some())
                {
                    return Err(ScoreFieldGap::ShapeConstraintMismatch { primitive });
                }
                let normal =
                    Rational::from_ratio(NORMAL_SHORT_EDGE_RATIO.0, NORMAL_SHORT_EDGE_RATIO.1)?;
                let width = match geometry {
                    None => {
                        let (n, d) =
                            relative_scale_factor(scale.unwrap_or(CoreModifierValue::Normal))
                                .ok_or(ScoreFieldGap::ShapeConstraintMismatch { primitive })?;
                        normal.mul_ratio(n, d)?
                    }
                    Some(crate::geometry::ExactGeometry::CrescentWidth(width)) => positive(width)?,
                    Some(crate::geometry::ExactGeometry::WidthHeight { width, height }) => {
                        let width = positive(width)?;
                        let height = positive(height)?;
                        if (width.div(height)?.to_f64()?
                            - inku_score::crescent_reference_aspect_ratio())
                        .abs()
                            > 1e-9
                        {
                            return Err(ScoreFieldGap::ShapeConstraintMismatch { primitive });
                        }
                        width
                    }
                    _ => return Err(ScoreFieldGap::GeometryDimensionMismatch { primitive }),
                };
                return Ok(ResolvedGeometryDimensions::CenteredSize {
                    width,
                    height: width.mul(finite_geometry_ratio(
                        1.0 / inku_score::crescent_reference_aspect_ratio(),
                    )?)?,
                });
            }
            if !matches!(form.id, "semicircle" | "waxing" | "waning") {
                return Err(ScoreFieldGap::ShapeConstraintMismatch { primitive });
            }
            let dimensions = resolve_shape_dimensions(
                primitive,
                geometry,
                scale,
                input.shape_constraint,
                input.proportion_aspect,
            )?;
            let ResolvedGeometryDimensions::Arc { chord, sagitta } = dimensions else {
                return Err(ScoreFieldGap::GeometryDimensionMismatch { primitive });
            };
            let half = chord.div_i128(2)?;
            if geometry.is_some() && !(sagitta.le(half)? && half.le(sagitta)?) {
                return Err(ScoreFieldGap::ShapeConstraintMismatch { primitive });
            }
            return Ok(ResolvedGeometryDimensions::Arc {
                chord,
                sagitta: chord.div_i128(2)?,
            });
        }
        resolve_shape_dimensions(
            primitive,
            geometry,
            scale,
            input.shape_constraint,
            input.proportion_aspect,
        )
    };
    // Every size is an independent proposal. Relative size is never applied to an explicit size.
    let base = resolve(input.exact_geometry(), None)?;
    let mut candidates = Vec::new();
    for geometry in input
        .explicit_geometry
        .into_iter()
        .chain(input.additional_explicit_geometries.iter())
        .map(crate::geometry::ExactGeometry::from)
        .chain(input.generated_geometries.into_iter().flatten())
    {
        candidates.push(reference_extent(resolve(Some(geometry), None)?)?);
    }
    for scale in input.relative_scale.into_iter().chain(
        input
            .additional_relative_scales
            .iter()
            .map(|value| value.value),
    ) {
        candidates.push(reference_extent(resolve(None, Some(scale))?)?);
    }
    let (width, height) = context.canvas_format.integer_ratio();
    let canvas_width = Rational::from_ratio(width.into(), width.min(height).into())?;
    for extent in input.proportion_width_extent.into_iter().chain(
        input
            .additional_width_extents
            .iter()
            .map(|term| (&term.identity).into()),
    ) {
        let factor = match (extent.category, extent.id) {
            ("ratio", "full_width") => 1,
            ("ratio", "half_width") => 2,
            _ => return Err(ScoreFieldGap::ShapeConstraintMismatch { primitive }),
        };
        candidates.push(canvas_width.div_i128(factor)?);
    }
    let Some(mut effective) = candidates.first().copied() else {
        return Ok((base, candidates));
    };
    for candidate in &candidates[1..] {
        if candidate.le(effective)? {
            effective = *candidate;
        }
    }
    let base_extent = reference_extent(base)?;
    if effective.le(base_extent)? && base_extent.le(effective)? {
        return Ok((base, candidates));
    }
    Ok((
        scale_dimensions(base, effective.div(base_extent)?)?,
        candidates,
    ))
}

fn size_recovery_diagnostic(
    input: ScoreLoweringInput<'_>,
    context: ScoreLoweringContext,
) -> Option<ScoreFieldGap> {
    let primitive = score_primitive_from_identity(input.primitive).ok()?;
    let (dimensions, candidate_extents) =
        resolve_size_candidates(input, context, primitive).ok()?;
    (candidate_extents.len() > 1).then(|| ScoreFieldGap::ConflictingSizeSpecifications {
        candidate_extents,
        effective_extent: reference_extent(dimensions).expect("validated effective extent"),
    })
}

fn resolve_shape_dimensions(
    primitive: Primitive,
    geometry: Option<crate::geometry::ExactGeometry>,
    scale: Option<CoreModifierValue>,
    constraint: Option<crate::ShapeConstraint>,
    aspect: Option<SemanticInputIdentity<'_>>,
) -> Result<ResolvedGeometryDimensions, ScoreFieldGap> {
    let constraint = constraint.unwrap_or_default();
    let invalid = || ScoreFieldGap::ShapeConstraintMismatch { primitive };
    if constraint.sides.is_some() && primitive != Primitive::Polygon
        || constraint.regular
            && !matches!(
                primitive,
                Primitive::Triangle | Primitive::Square | Primitive::Polygon
            )
    {
        return Err(invalid());
    }
    if let Some(aspect) = aspect
        && (aspect.category != "ratio"
            || !matches!(aspect.id, "tall" | "wide")
            || !matches!(
                primitive,
                Primitive::Triangle | Primitive::Square | Primitive::Ellipse | Primitive::Cloudform
            )
            || constraint.regular)
    {
        return Err(invalid());
    }
    let normal = || -> Result<Rational, ScoreFieldGap> {
        let (n, d) = relative_scale_factor(scale.unwrap_or(CoreModifierValue::Normal))
            .ok_or_else(invalid)?;
        Rational::from_ratio(NORMAL_SHORT_EDGE_RATIO.0, NORMAL_SHORT_EDGE_RATIO.1)?.mul_ratio(n, d)
    };
    if primitive == Primitive::Polygon {
        let sides = constraint.sides.unwrap_or(5);
        if !(5..=8).contains(&sides) {
            return Err(invalid());
        }
        let radius = match geometry {
            None => normal()?.div_i128(2)?,
            Some(crate::geometry::ExactGeometry::Radius(value)) => positive(value)?,
            Some(crate::geometry::ExactGeometry::Diameter(value)) => {
                positive(value)?.div_i128(2)?
            }
            _ => return Err(invalid()),
        };
        return Ok(ResolvedGeometryDimensions::Polygon {
            radius,
            sides: sides as u8,
        });
    }
    if primitive == Primitive::Triangle && constraint.regular {
        let side = match geometry {
            None => normal()?,
            Some(crate::geometry::ExactGeometry::Side(value)) => positive(value)?,
            _ => return Err(invalid()),
        };
        return Ok(ResolvedGeometryDimensions::RegularTriangle { side });
    }
    if matches!(primitive, Primitive::Triangle | Primitive::Square) || aspect.is_some() {
        let (width, height) = match geometry {
            Some(crate::geometry::ExactGeometry::WidthHeight { width, height }) => {
                (positive(width)?, positive(height)?)
            }
            Some(crate::geometry::ExactGeometry::Side(value)) if primitive == Primitive::Square => {
                let side = positive(value)?;
                (side, side)
            }
            None => {
                let long = normal()?;
                match aspect.map(|value| value.id) {
                    Some("tall") => (long.div_i128(2)?, long),
                    Some("wide") => (long, long.div_i128(2)?),
                    _ => (long, long),
                }
            }
            _ => return Err(invalid()),
        };
        if constraint.regular && width != height {
            return Err(invalid());
        }
        if let Some(aspect) = aspect
            && (aspect.id == "tall" && height.le(width)?
                || aspect.id == "wide" && width.le(height)?)
        {
            return Err(invalid());
        }
        return Ok(
            if matches!(primitive, Primitive::Triangle | Primitive::Square) {
                if primitive == Primitive::Square && width == height {
                    ResolvedGeometryDimensions::Square { side: width }
                } else {
                    ResolvedGeometryDimensions::Bbox { width, height }
                }
            } else {
                ResolvedGeometryDimensions::CenteredSize { width, height }
            },
        );
    }
    resolve_geometry_dimensions(primitive, geometry, scale)
}

/// At six input places (independent of internal precision), rounding chord and sagitta separately
/// can exceed half the chord by at most 0.75 millionths (0.5 + 0.25).
const ARC_SAGITTA_ROUNDING_TOLERANCE: Rational = Rational {
    numerator: 1,
    denominator: 1_000_000,
};

fn resolve_geometry_dimensions(
    primitive: Primitive,
    geometry: Option<crate::geometry::ExactGeometry>,
    relative_scale: Option<CoreModifierValue>,
) -> Result<ResolvedGeometryDimensions, ScoreFieldGap> {
    let Some(geometry) = geometry else {
        return resolve_normal_dimensions(
            primitive,
            relative_scale.unwrap_or(CoreModifierValue::Normal),
        );
    };

    match (primitive, geometry) {
        (Primitive::Line | Primitive::FreeLine, crate::geometry::ExactGeometry::Length(value)) => {
            Ok(ResolvedGeometryDimensions::Line {
                length: positive(value)?,
            })
        }
        (Primitive::Circle, crate::geometry::ExactGeometry::Radius(value))
        | (Primitive::Circle, crate::geometry::ExactGeometry::Diameter(value))
        | (Primitive::Point, crate::geometry::ExactGeometry::Radius(value))
        | (Primitive::Point, crate::geometry::ExactGeometry::Diameter(value)) => {
            let mut radius = positive(value)?;
            if matches!(geometry, crate::geometry::ExactGeometry::Diameter(_)) {
                radius = radius.div_i128(2)?;
            }
            Ok(if primitive == Primitive::Point {
                ResolvedGeometryDimensions::Point { radius }
            } else {
                ResolvedGeometryDimensions::Circle { radius }
            })
        }
        (Primitive::Arc, crate::geometry::ExactGeometry::ChordSagitta { chord, sagitta }) => {
            let chord = positive(chord)?;
            let mut sagitta = positive(sagitta)?;
            let half_chord = chord.div_i128(2)?;
            if !sagitta.le(half_chord)? {
                if !sagitta
                    .sub(half_chord)?
                    .le(ARC_SAGITTA_ROUNDING_TOLERANCE)?
                {
                    return Err(ScoreFieldGap::GeometryDimensionMismatch { primitive });
                }
                sagitta = half_chord;
            }
            Ok(ResolvedGeometryDimensions::Arc { chord, sagitta })
        }
        (
            Primitive::Ellipse | Primitive::Cloudform,
            crate::geometry::ExactGeometry::WidthHeight { width, height },
        ) => Ok(ResolvedGeometryDimensions::CenteredSize {
            width: positive(width)?,
            height: positive(height)?,
        }),
        (Primitive::Square, crate::geometry::ExactGeometry::Side(value)) => {
            Ok(ResolvedGeometryDimensions::Square {
                side: positive(value)?,
            })
        }
        (
            Primitive::Line
            | Primitive::FreeLine
            | Primitive::Circle
            | Primitive::Ellipse
            | Primitive::Cloudform
            | Primitive::Square
            | Primitive::Arc
            | Primitive::Point,
            _,
        ) => Err(ScoreFieldGap::GeometryDimensionMismatch { primitive }),
        _ => Err(ScoreFieldGap::UnsupportedPrimitiveForExplicitGeometry { primitive }),
    }
}

fn resolve_normal_dimensions(
    primitive: Primitive,
    relative_scale: CoreModifierValue,
) -> Result<ResolvedGeometryDimensions, ScoreFieldGap> {
    let (factor_numerator, factor_denominator) = relative_scale_factor(relative_scale).ok_or(
        ScoreFieldGap::UnsupportedRelativeScaleValue {
            value: relative_scale,
        },
    )?;
    let normal = Rational::from_ratio(NORMAL_SHORT_EDGE_RATIO.0, NORMAL_SHORT_EDGE_RATIO.1)?;
    let width = normal.mul_ratio(factor_numerator, factor_denominator)?;
    match primitive {
        Primitive::Line => Ok(ResolvedGeometryDimensions::Line { length: width }),
        // A free line is long by default: the stage A chord (I-715).
        Primitive::FreeLine => Ok(ResolvedGeometryDimensions::Line {
            length: Rational::from_ratio(
                NORMAL_FREE_LINE_LENGTH_RATIO.0,
                NORMAL_FREE_LINE_LENGTH_RATIO.1,
            )?
            .mul_ratio(factor_numerator, factor_denominator)?,
        }),
        Primitive::Circle => Ok(ResolvedGeometryDimensions::Circle {
            radius: width.div_i128(2)?,
        }),
        Primitive::Arc => Ok(ResolvedGeometryDimensions::Arc {
            chord: width,
            sagitta: width.div_i128(4)?,
        }),
        Primitive::Point => Ok(ResolvedGeometryDimensions::Point {
            radius: Rational::from_ratio(3, 500)?
                .mul_ratio(factor_numerator, factor_denominator)?,
        }),
        Primitive::Ellipse | Primitive::Cloudform => Ok(ResolvedGeometryDimensions::CenteredSize {
            width,
            height: width.mul_ratio(
                NORMAL_ELLIPTICAL_ASPECT_RATIO.0,
                NORMAL_ELLIPTICAL_ASPECT_RATIO.1,
            )?,
        }),
        Primitive::Square => Ok(ResolvedGeometryDimensions::Square { side: width }),
        _ => Err(ScoreFieldGap::UnsupportedRelativeScalePrimitive { primitive }),
    }
}

fn lower_numeric_geometry(
    primitive: Primitive,
    dimensions: ResolvedGeometryDimensions,
    position: crate::geometry::ExactPosition,
    canvas: CanvasFormat,
    rotation: Option<f64>,
) -> Result<LoweredGeometry, ScoreFieldGap> {
    let x = Rational::from_decimal(position.x)?;
    let y = Rational::from_decimal(position.y)?;
    if !x.in_unit_interval() || !y.in_unit_interval() {
        return Err(ScoreFieldGap::PositionOutOfRange);
    }
    let center = Point::new(x.to_f64()?, y.to_f64()?);
    let (width_units, height_units) = canvas.integer_ratio();
    let short_units = width_units.min(height_units);

    match dimensions {
        ResolvedGeometryDimensions::Bbox { width, height } => lower_vertex_geometry(
            primitive,
            x,
            y,
            width.to_f64()?,
            height.to_f64()?,
            None,
            canvas,
            rotation,
        ),
        ResolvedGeometryDimensions::RegularTriangle { side } => {
            let side = side.to_f64()?;
            lower_vertex_geometry(
                primitive,
                x,
                y,
                side,
                side * 3.0_f64.sqrt() / 2.0,
                None,
                canvas,
                rotation,
            )
        }
        ResolvedGeometryDimensions::Polygon { radius, sides } => lower_vertex_geometry(
            primitive,
            x,
            y,
            0.0,
            0.0,
            Some((radius.to_f64()?, sides)),
            canvas,
            rotation,
        ),
        ResolvedGeometryDimensions::Line { length } => {
            ensure_rotated_centered_extent(
                Primitive::Line,
                x,
                y,
                length,
                Rational::from_ratio(0, 1)?,
                width_units,
                height_units,
                short_units,
                rotation,
            )?;
            let half_x = length
                .div_i128(2)?
                .mul_ratio(i128::from(short_units), i128::from(width_units))?;
            Ok(LoweredGeometry {
                from: Some(Point::new(x.sub(half_x)?.to_f64()?, y.to_f64()?)),
                to: Some(Point::new(x.add(half_x)?.to_f64()?, y.to_f64()?)),
                center: None,
                radius: None,
                position: None,
                size: None,
                angle_start: None,
                angle_end: None,
                at: None,
            })
        }
        ResolvedGeometryDimensions::Circle { radius } => {
            ensure_centered_extent(x, y, radius, radius, width_units, height_units, short_units)?;
            Ok(LoweredGeometry {
                from: None,
                to: None,
                center: Some(center),
                radius: Some(radius.to_f64()?),
                position: None,
                size: None,
                angle_start: None,
                angle_end: None,
                at: None,
            })
        }
        ResolvedGeometryDimensions::Arc { chord, sagitta } => {
            let (radius, start, end) = arc_parameters(chord, sagitta)?;
            ensure_arc_extent(
                x,
                y,
                radius,
                start,
                end,
                rotation,
                width_units,
                height_units,
                short_units,
            )?;
            let offset_y = radius
                .sub(sagitta)?
                .mul_ratio(i128::from(short_units), i128::from(height_units))?;
            Ok(LoweredGeometry {
                from: None,
                to: None,
                center: Some(Point::new(x.to_f64()?, y.add(offset_y)?.to_f64()?)),
                radius: Some(radius.to_f64()?),
                position: Some(center),
                size: None,
                angle_start: Some(start),
                angle_end: Some(end),
                at: None,
            })
        }
        ResolvedGeometryDimensions::Point { radius } => {
            ensure_centered_extent(x, y, radius, radius, width_units, height_units, short_units)?;
            Ok(LoweredGeometry {
                from: None,
                to: None,
                center: Some(center),
                radius: Some(radius.to_f64()?),
                position: None,
                size: None,
                angle_start: None,
                angle_end: None,
                at: None,
            })
        }
        ResolvedGeometryDimensions::CenteredSize { width, height } => {
            if primitive == Primitive::Arc {
                let scale_x = f64::from(width_units) / f64::from(short_units);
                let scale_y = f64::from(height_units) / f64::from(short_units);
                let (minimum, maximum) = inku_score::crescent_contour_bounds(
                    Point::new(center.x * scale_x, center.y * scale_y),
                    Point::new(width.to_f64()?, height.to_f64()?),
                    rotation.unwrap_or(0.0),
                );
                if ![minimum.x, minimum.y, maximum.x, maximum.y]
                    .iter()
                    .all(|v| v.is_finite())
                {
                    return Err(ScoreFieldGap::GeometryRepresentationLimit);
                }
            } else {
                ensure_rotated_centered_extent(
                    primitive,
                    x,
                    y,
                    width,
                    height,
                    width_units,
                    height_units,
                    short_units,
                    rotation,
                )?;
            }
            Ok(LoweredGeometry {
                from: None,
                to: None,
                center: Some(center),
                radius: None,
                position: None,
                size: Some(Point::new(width.to_f64()?, height.to_f64()?)),
                angle_start: None,
                angle_end: None,
                at: None,
            })
        }
        ResolvedGeometryDimensions::Square { side } => {
            ensure_rotated_centered_extent(
                Primitive::Square,
                x,
                y,
                side,
                side,
                width_units,
                height_units,
                short_units,
                rotation,
            )?;
            let half = side.div_i128(2)?;
            let extent_x = half.mul_ratio(i128::from(short_units), i128::from(width_units))?;
            let extent_y = half.mul_ratio(i128::from(short_units), i128::from(height_units))?;
            let top_left_x = x.sub(extent_x)?;
            let top_left_y = y.sub(extent_y)?;
            Ok(LoweredGeometry {
                from: None,
                to: None,
                center: None,
                radius: None,
                position: Some(Point::new(top_left_x.to_f64()?, top_left_y.to_f64()?)),
                size: Some(Point::new(side.to_f64()?, side.to_f64()?)),
                angle_start: None,
                angle_end: None,
                at: None,
            })
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ensure_rotated_centered_extent(
    primitive: Primitive,
    x: Rational,
    y: Rational,
    width: Rational,
    height: Rational,
    width_units: u32,
    height_units: u32,
    short_units: u32,
    rotation: Option<f64>,
) -> Result<(), ScoreFieldGap> {
    let normalized = rotation.unwrap_or(0.0).rem_euclid(360.0);
    if normalized == 0.0 || normalized == 180.0 {
        return ensure_centered_extent(
            x,
            y,
            width.div_i128(2)?,
            height.div_i128(2)?,
            width_units,
            height_units,
            short_units,
        );
    }
    if normalized == 90.0 || normalized == 270.0 {
        return ensure_centered_extent(
            x,
            y,
            height.div_i128(2)?,
            width.div_i128(2)?,
            width_units,
            height_units,
            short_units,
        );
    }

    let radians = normalized.to_radians();
    let cosine = radians.dcos().abs();
    let sine = radians.dsin().abs();
    let half_width = width.to_f64()? * f64::from(short_units) / 2.0;
    let half_height = height.to_f64()? * f64::from(short_units) / 2.0;
    let (physical_extent_x, physical_extent_y) = match primitive {
        Primitive::Ellipse => (
            (half_width * cosine).dhypot(half_height * sine),
            (half_width * sine).dhypot(half_height * cosine),
        ),
        Primitive::Line | Primitive::Cloudform | Primitive::Square | Primitive::Arc => (
            cosine * half_width + sine * half_height,
            sine * half_width + cosine * half_height,
        ),
        _ => {
            unreachable!("only line, ellipse, cloudform, and square dimensions use rotated extents")
        }
    };
    let extent_x = physical_extent_x / f64::from(width_units);
    let extent_y = physical_extent_y / f64::from(height_units);
    if !extent_x.is_finite() || !extent_y.is_finite() {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn lower_vertex_geometry(
    primitive: Primitive,
    x: Rational,
    y: Rational,
    width: f64,
    height: f64,
    polygon: Option<(f64, u8)>,
    canvas: CanvasFormat,
    rotation: Option<f64>,
) -> Result<LoweredGeometry, ScoreFieldGap> {
    let (cw, ch) = canvas.integer_ratio();
    let short = f64::from(cw.min(ch));
    let cx = x.to_f64()? * f64::from(cw) / short;
    let cy = y.to_f64()? * f64::from(ch) / short;
    let radians = rotation.unwrap_or(0.0).to_radians();
    let (sine, cosine) = radians.dsin_cos();
    let check = |dx: f64, dy: f64| -> Result<(), ScoreFieldGap> {
        let px = (cx + dx * cosine - dy * sine) * short / f64::from(cw);
        let py = (cy + dx * sine + dy * cosine) * short / f64::from(ch);
        if !px.is_finite() || !py.is_finite() {
            return Err(ScoreFieldGap::GeometryRepresentationLimit);
        }
        Ok(())
    };
    if let Some((radius, sides)) = polygon {
        for vertex in 0..sides {
            let angle = -std::f64::consts::FRAC_PI_2
                + std::f64::consts::TAU * f64::from(vertex) / f64::from(sides);
            check(radius * angle.dcos(), radius * angle.dsin())?;
        }
    } else if primitive == Primitive::Triangle {
        for (dx, dy) in [
            (0.0, -height / 2.0),
            (-width / 2.0, height / 2.0),
            (width / 2.0, height / 2.0),
        ] {
            check(dx, dy)?;
        }
    } else {
        for (dx, dy) in [
            (-width / 2.0, -height / 2.0),
            (width / 2.0, -height / 2.0),
            (-width / 2.0, height / 2.0),
            (width / 2.0, height / 2.0),
        ] {
            check(dx, dy)?;
        }
    }
    Ok(LoweredGeometry {
        from: None,
        to: None,
        center: polygon.map(|_| {
            Point::new(
                x.to_f64().expect("checked x"),
                y.to_f64().expect("checked y"),
            )
        }),
        radius: polygon.map(|value| value.0),
        position: polygon.is_none().then_some(Point::new(
            (cx - width / 2.0) * short / f64::from(cw),
            (cy - height / 2.0) * short / f64::from(ch),
        )),
        size: polygon.is_none().then_some(Point::new(width, height)),
        angle_start: None,
        angle_end: None,
        at: None,
    })
}

fn lower_named_geometry(
    dimensions: ResolvedGeometryDimensions,
    region: [f64; 4],
    canvas: CanvasFormat,
) -> Result<LoweredGeometry, ScoreFieldGap> {
    let (width_units, height_units) = canvas.integer_ratio();
    let short_units = width_units.min(height_units);
    let mut lowered = LoweredGeometry {
        from: None,
        to: None,
        center: None,
        radius: None,
        position: None,
        size: None,
        angle_start: None,
        angle_end: None,
        at: Some(AtRegion { region }),
    };
    match dimensions {
        ResolvedGeometryDimensions::Bbox { width, height } => {
            lowered.size = Some(Point::new(width.to_f64()?, height.to_f64()?));
        }
        ResolvedGeometryDimensions::RegularTriangle { side } => {
            let side = side.to_f64()?;
            lowered.size = Some(Point::new(side, side * 3.0_f64.sqrt() / 2.0));
        }
        ResolvedGeometryDimensions::Polygon { radius, .. } => {
            lowered.radius = Some(radius.to_f64()?);
        }
        ResolvedGeometryDimensions::Line { length } => {
            let half_x = length.to_f64()? * f64::from(short_units) / (2.0 * f64::from(width_units));
            lowered.from = Some(Point::new(0.5 - half_x, 0.5));
            lowered.to = Some(Point::new(0.5 + half_x, 0.5));
        }
        ResolvedGeometryDimensions::Circle { radius }
        | ResolvedGeometryDimensions::Point { radius } => {
            lowered.radius = Some(radius.to_f64()?);
        }
        ResolvedGeometryDimensions::Arc { chord, sagitta } => {
            let (radius, start, end) = arc_parameters(chord, sagitta)?;
            let offset_y =
                radius.sub(sagitta)?.to_f64()? * f64::from(short_units) / f64::from(height_units);
            lowered.center = Some(Point::new(0.5, 0.5 + offset_y));
            lowered.position = Some(Point::new(0.5, 0.5));
            lowered.radius = Some(radius.to_f64()?);
            lowered.angle_start = Some(start);
            lowered.angle_end = Some(end);
        }
        ResolvedGeometryDimensions::CenteredSize { width, height } => {
            lowered.size = Some(Point::new(width.to_f64()?, height.to_f64()?));
        }
        ResolvedGeometryDimensions::Square { side } => {
            lowered.size = Some(Point::new(side.to_f64()?, side.to_f64()?));
        }
    }
    Ok(lowered)
}

fn arc_parameters(
    chord: Rational,
    sagitta: Rational,
) -> Result<(Rational, f64, f64), ScoreFieldGap> {
    let radius = chord
        .mul(chord)?
        .div(sagitta.mul_i128(8)?)?
        .add(sagitta.div_i128(2)?)?;
    let ratio = chord.div(radius.mul_i128(2)?)?.to_f64()?;
    if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return Err(ScoreFieldGap::GeometryRepresentationLimit);
    }
    let half_angle = ratio.dasin().to_degrees();
    Ok((radius, 90.0 + half_angle, 90.0 - half_angle))
}

#[allow(clippy::too_many_arguments)]
fn ensure_arc_extent(
    x: Rational,
    y: Rational,
    radius: Rational,
    start: f64,
    end: f64,
    rotation: Option<f64>,
    width_units: u32,
    height_units: u32,
    short_units: u32,
) -> Result<(), ScoreFieldGap> {
    let anchor_x = x.to_f64()? * f64::from(width_units);
    let anchor_y = y.to_f64()? * f64::from(height_units);
    let radius = radius.to_f64()? * f64::from(short_units);
    let center_y = anchor_y + radius * start.to_radians().dsin();
    let rotation = rotation.unwrap_or(0.0).to_radians();
    for step in 0..=64 {
        let t = f64::from(step) / 64.0;
        let angle = (start + (end - start) * t).to_radians();
        let point_x = anchor_x + radius * angle.dcos();
        let point_y = center_y - radius * angle.dsin();
        let delta_x = point_x - anchor_x;
        let delta_y = point_y - anchor_y;
        let rotated_x = anchor_x + delta_x * rotation.dcos() - delta_y * rotation.dsin();
        let rotated_y = anchor_y + delta_x * rotation.dsin() + delta_y * rotation.dcos();
        if !rotated_x.is_finite() || !rotated_y.is_finite() {
            return Err(ScoreFieldGap::GeometryRepresentationLimit);
        }
    }
    Ok(())
}

fn positive(value: ExactDecimal) -> Result<Rational, ScoreFieldGap> {
    if !value.is_positive() {
        return Err(ScoreFieldGap::NonPositiveDimension);
    }
    Rational::from_decimal(value)
}

fn ensure_centered_extent(
    x: Rational,
    y: Rational,
    half_width: Rational,
    half_height: Rational,
    width_units: u32,
    height_units: u32,
    short_units: u32,
) -> Result<(), ScoreFieldGap> {
    let x_extent = half_width.mul_ratio(i128::from(short_units), i128::from(width_units))?;
    let y_extent = half_height.mul_ratio(i128::from(short_units), i128::from(height_units))?;
    x.sub(x_extent)?;
    x.add(x_extent)?;
    y.sub(y_extent)?;
    y.add(y_extent)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Rational {
    numerator: i128,
    denominator: i128,
}

impl Rational {
    pub const fn numerator(self) -> i128 {
        self.numerator
    }

    pub const fn denominator(self) -> i128 {
        self.denominator
    }

    pub(crate) fn from_ratio(numerator: i128, denominator: i128) -> Result<Self, ScoreFieldGap> {
        if denominator <= 0 {
            return Err(ScoreFieldGap::GeometryRepresentationLimit);
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub(crate) fn from_decimal(value: ExactDecimal) -> Result<Self, ScoreFieldGap> {
        Ok(Self {
            numerator: value.coefficient(),
            denominator: value.denominator().map_err(map_decimal_error)?,
        })
    }

    const fn in_unit_interval(self) -> bool {
        0 <= self.numerator && self.numerator <= self.denominator
    }

    pub(crate) fn mul_ratio(
        self,
        numerator: i128,
        denominator: i128,
    ) -> Result<Self, ScoreFieldGap> {
        let product = Self {
            numerator: self
                .numerator
                .checked_mul(numerator)
                .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
            denominator: self
                .denominator
                .checked_mul(denominator)
                .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
        };
        // A zero or negative denominator is no ratio; `from_ratio` refuses it too.
        Self::from_ratio(product.numerator, product.denominator)
    }

    pub(crate) fn mul_i128(self, value: i128) -> Result<Self, ScoreFieldGap> {
        self.mul_ratio(value, 1)
    }

    pub(crate) fn mul(self, other: Self) -> Result<Self, ScoreFieldGap> {
        self.mul_ratio(other.numerator, other.denominator)
    }

    pub(crate) fn div(self, other: Self) -> Result<Self, ScoreFieldGap> {
        if other.numerator <= 0 {
            return Err(ScoreFieldGap::GeometryRepresentationLimit);
        }
        self.mul_ratio(other.denominator, other.numerator)
    }

    pub(crate) fn le(self, other: Self) -> Result<bool, ScoreFieldGap> {
        let left = self
            .numerator
            .checked_mul(other.denominator)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?;
        let right = other
            .numerator
            .checked_mul(self.denominator)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?;
        Ok(left <= right)
    }

    pub(crate) fn div_i128(self, value: i128) -> Result<Self, ScoreFieldGap> {
        self.mul_ratio(1, value)
    }

    pub(crate) fn add(self, other: Self) -> Result<Self, ScoreFieldGap> {
        Ok(Self {
            numerator: self
                .numerator
                .checked_mul(other.denominator)
                .and_then(|left| {
                    other
                        .numerator
                        .checked_mul(self.denominator)
                        .and_then(|right| left.checked_add(right))
                })
                .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
            denominator: self
                .denominator
                .checked_mul(other.denominator)
                .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
        })
    }

    pub(crate) fn sub(self, other: Self) -> Result<Self, ScoreFieldGap> {
        Ok(Self {
            numerator: self
                .numerator
                .checked_mul(other.denominator)
                .and_then(|left| {
                    other
                        .numerator
                        .checked_mul(self.denominator)
                        .and_then(|right| left.checked_sub(right))
                })
                .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
            denominator: self
                .denominator
                .checked_mul(other.denominator)
                .ok_or(ScoreFieldGap::GeometryRepresentationLimit)?,
        })
    }

    pub(crate) fn to_f64(self) -> Result<f64, ScoreFieldGap> {
        let value = self.numerator as f64 / self.denominator as f64;
        value
            .is_finite()
            .then_some(value)
            .ok_or(ScoreFieldGap::GeometryRepresentationLimit)
    }
}

fn map_decimal_error(_: ExactDecimalError) -> ScoreFieldGap {
    ScoreFieldGap::GeometryRepresentationLimit
}

fn score_wire_version() -> String {
    serde_json::from_value::<Score>(serde_json::json!({
        "canvas": "square",
        "background": "white",
        "instructions": []
    }))
    .expect("shared Score defaults supply only technical wire metadata")
    .version
}

fn lower_source_instruction(
    source_instruction_index: usize,
    instruction: &SemanticInstruction,
) -> ScoreInstructionFieldCandidate {
    let mut gaps = Vec::new();
    let primitive = match &instruction.entity.head {
        SemanticHead::Primitive(term) => {
            match score_primitive_from_semantic_identity(&term.identity) {
                Ok(primitive) => Some(primitive),
                Err(error) => {
                    gaps.push(ScoreFieldGap::UnsupportedPrimitiveIdentity {
                        category: error.category,
                        id: error.id,
                    });
                    None
                }
            }
        }
        SemanticHead::MacroInvocation(_) => {
            gaps.push(ScoreFieldGap::MacroInvocationHead);
            return ScoreInstructionFieldCandidate {
                source_instruction_index,
                primitive: None,
                exact_count: None,
                relative_scale: None,
                gaps,
            };
        }
    };

    let exact_count =
        instruction
            .entity
            .quantity
            .as_ref()
            .and_then(|quantity| match quantity.value {
                0 => {
                    gaps.push(ScoreFieldGap::ExactCountZero { value: 0 });
                    None
                }
                1 => Some(ExactCountFieldCandidate::Single),
                value if value <= u64::from(u32::MAX) => {
                    Some(ExactCountFieldCandidate::Repeated(value as u32))
                }
                value => {
                    gaps.push(ScoreFieldGap::ExactCountExceedsScoreRange { value });
                    None
                }
            });

    let relative_scale = instruction
        .entity
        .relative_scale
        .as_ref()
        .and_then(|scale| {
            if relative_scale_factor(scale.value).is_none() {
                gaps.push(ScoreFieldGap::UnsupportedRelativeScaleValue { value: scale.value });
                return None;
            }
            match primitive {
                Some(
                    Primitive::Line
                    | Primitive::Circle
                    | Primitive::Ellipse
                    | Primitive::Cloudform
                    | Primitive::Square
                    | Primitive::Arc
                    | Primitive::Point
                    | Primitive::FreeLine,
                ) => Some(scale.value),
                Some(primitive) => {
                    gaps.push(ScoreFieldGap::UnsupportedRelativeScalePrimitive { primitive });
                    None
                }
                None => None,
            }
        });

    ScoreInstructionFieldCandidate {
        source_instruction_index,
        primitive,
        exact_count,
        relative_scale,
        gaps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_square_tile_uses_every_cell_without_cross_multiplying_large_ratios() {
        // Comparing two candidate aspect ratios by their cross-products would
        // overflow i128, even though the original grid is representable.
        let scale = 10_i128.pow(15);
        let domain = [scale - 1, scale - 2].map(|v| Rational::from_ratio(v, scale).unwrap());
        let grid = placement_recipe(PlacementAction::Tile, 25, domain, [1, 0], false).unwrap();
        assert!(matches!(
            grid,
            PlacementRecipe::Grid {
                columns: 5,
                rows: 5,
                ..
            }
        ));
        for (w, h, expected) in [(250, 248, (5, 5)), (248, 250, (5, 5)), (250, 190, (6, 5))] {
            let domain = [w, h].map(|v| Rational::from_ratio(v, 1000).unwrap());
            let PlacementRecipe::Grid { columns, rows, .. } =
                placement_recipe(PlacementAction::Tile, 25, domain, [1, 0], false).unwrap()
            else {
                panic!()
            };
            assert_eq!((columns, rows), expected);
        }
    }

    /// A count of 0 never reaches a recipe today (`ExactCountZero` stops it).
    /// If a caller ever lets it through, a portrait Tile used to divide by a
    /// column count of 0; the recipe refuses instead.
    #[test]
    fn a_zero_count_is_refused_by_the_recipes_and_a_zero_divisor_by_the_arithmetic() {
        let half = Rational::from_ratio(1, 2).unwrap();
        let one = Rational::from_ratio(1, 1).unwrap();
        for action in [PlacementAction::LineUp, PlacementAction::Tile] {
            for domain in [[half, one], [one, half]] {
                let outcome =
                    std::panic::catch_unwind(|| placement_recipe(action, 0, domain, [1, 0], false))
                        .unwrap_or_else(|_| panic!("{action:?} panicked on a count of 0"));
                assert!(outcome.is_err(), "{action:?}");
            }
        }
        assert!(
            std::panic::catch_unwind(|| segment_row_recipe([half, one], 0))
                .expect("segment_row_recipe must not panic")
                .is_err()
        );
        assert!(one.div_i128(0).is_err());
        assert!(one.div_i128(-2).is_err());
        assert!(one.mul_ratio(1, 0).is_err());
        assert!(one.mul_ratio(1, -3).is_err());
        assert!(one.mul(Rational::from_ratio(1, 1).unwrap()).is_ok());
    }

    #[test]
    fn composition_plan_recovery_preserves_original_source_slot_and_integrity() {
        let limits = crate::MacroExpansionLimits {
            max_invocations: 16,
            max_depth: 16,
            max_evaluation_steps: 1000,
            max_nodes_per_invocation: 100,
            max_total_nodes: 500,
        };
        let mut compilation = crate::compile_typed_ddl(
            crate::NormalizedDdlDocument::new(
                "place many red circle. arrange eight red square.",
                crate::ResolvedInstructionLanguage::En,
                vec![],
            )
            .unwrap(),
            &[],
            None,
            limits,
        );
        assert!(crate::stage15_transformation_input(&compilation).is_err());
        let context = ScoreLoweringContext::resolve("square", Color::White).unwrap();
        let crate::execution_projection::ExecutionProjectionResult::Ready(ready) =
            crate::execution_projection::project_compilation_for_execution(
                &compilation,
                &[],
                None,
                limits,
            )
        else {
            panic!("expected typed independent survivor")
        };
        assert!(!ready.diagnostics.is_empty());
        let transformed = crate::transform_stage15(
            crate::stage15_transform::stage15_execution_projection_input(ready.projection),
        )
        .unwrap();
        let plan = resolve_composition_plan(
            transformed.verified_effective_view(),
            context,
            ScoreErrorPolicy::OmitAndContinue,
        );
        assert_eq!(plan.objects().unwrap().len(), 1);
        assert_eq!(
            plan.objects().unwrap()[0].origin(),
            &ScoreInstructionOrigin::SourceInstruction {
                instruction_index: 1
            }
        );
        assert_eq!(plan.objects().unwrap()[0].count(), 8);
        assert!(plan.objects().unwrap()[0].layout_direction().is_none());
        compilation.compiler_lock.as_mut().unwrap().full_digest = "tampered".to_owned();
        assert!(matches!(
            crate::execution_projection::project_compilation_for_execution(
                &compilation,
                &[],
                None,
                limits
            ),
            crate::execution_projection::ExecutionProjectionResult::Stopped(_)
        ));
    }

    #[test]
    fn composition_plan_physical_aspect_and_exact_ceil_boundaries() {
        for (width, height, expected, spacing) in
            [(1200, 800, (4, 2), 300), (800, 1200, (2, 4), 200)]
        {
            let context = ScoreLoweringContext {
                canvas_format: CanvasFormat {
                    id: "physical-test",
                    width_units: width,
                    height_units: height,
                },
                background: Color::White,
                resolved_palette: None,
                ground: None,
                canvas_fit: None,
                declared_ratio: None,
            };
            for (action, count) in [("tile", 8), ("line_up", 4)] {
                let mut fields = complete_macro_fields();
                fields.insert(
                    "movement".to_owned(),
                    ExpandedMacroValue::SemanticRef {
                        category: "movement".to_owned(),
                        id: action.to_owned(),
                    },
                );
                fields.insert("count".to_owned(), ExpandedMacroValue::Integer(count));
                let mut input = project_macro_emit(&fields, &[], true).unwrap();
                input.color = Some(SemanticInputIdentity {
                    category: "color",
                    id: "red",
                });
                input.has_named_position = true;
                input.named_position = Some(SemanticInputIdentity {
                    category: "place",
                    id: "center",
                });
                input.angle_context = Some(ScoreAngleContext {
                    composition_seed: None,
                    original_pre_expansion_digest: "test",
                    original_expanded_meaning_digest: "test",
                    occurrence: ScoreAngleOccurrence::Direct { logical_ordinal: 0 },
                });
                // Numeric anchor allows the whole canvas domain and exact centroid.
                let source = "place one red circle at horizontal 0.5, vertical 0.5.";
                let compilation = crate::compile_typed_ddl(
                    crate::NormalizedDdlDocument::new(
                        source,
                        crate::ResolvedInstructionLanguage::En,
                        vec![],
                    )
                    .unwrap(),
                    &[],
                    None,
                    crate::MacroExpansionLimits {
                        max_invocations: 16,
                        max_depth: 16,
                        max_evaluation_steps: 1000,
                        max_nodes_per_invocation: 100,
                        max_total_nodes: 500,
                    },
                );
                input.numeric_position = compilation
                    .semantic_document
                    .as_ref()
                    .unwrap()
                    .ast
                    .instructions[0]
                    .entity
                    .numeric_position
                    .as_ref();
                input.has_named_position = false;
                input.named_position = None;
                let object = resolve_object_plan(
                    input,
                    context,
                    ScoreInstructionOrigin::SourceInstruction {
                        instruction_index: 0,
                    },
                )
                .unwrap();
                let ResolvedGeometryDimensions::Circle { radius } = object.dimensions else {
                    panic!()
                };
                assert_eq!(
                    radius.numerator * i128::from(width.min(height)) * 2,
                    192 * radius.denominator
                );
                match object.recipe {
                    PlacementRecipe::Grid { columns, rows, .. } => {
                        assert_eq!((columns, rows), expected)
                    }
                    PlacementRecipe::HorizontalLine { cell_width } => assert_eq!(
                        cell_width.numerator * i128::from(width.min(height)),
                        i128::from(spacing) * cell_width.denominator
                    ),
                    _ => panic!(),
                }
            }
        }
    }

    #[test]
    fn macro_count_requires_an_integer_without_reinterpreting_number() {
        let mut fields = complete_macro_fields();
        fields.insert("count".to_owned(), ExpandedMacroValue::Integer(1));
        assert_eq!(
            project_macro_emit(&fields, &[], false).unwrap().count,
            Some(1)
        );

        fields.insert("count".to_owned(), ExpandedMacroValue::Number(1.0));
        assert_eq!(
            project_macro_emit(&fields, &[], false).unwrap_err(),
            [ScoreFieldGap::MacroEmitFieldTypeMismatch {
                key: "count".to_owned(),
            }]
        );
    }

    #[test]
    fn owner_integrity_failures_stop_both_error_modes() {
        let failures = [
            ScoreFieldGap::MissingMacroExpansionOwner {
                invocation_ordinal: 3,
            },
            ScoreFieldGap::DuplicateMacroExpansionOwner {
                invocation_ordinal: 3,
            },
        ];
        for policy in [ScoreErrorPolicy::Stop, ScoreErrorPolicy::OmitAndContinue] {
            for reason in &failures {
                assert_eq!(
                    diagnostic_disposition(
                        policy,
                        reason,
                        ScoreOmissionUnit::MacroInvocation {
                            source_instruction_index: 0,
                            invocation_ordinal: 3,
                        },
                        None,
                    ),
                    ScoreDiagnosticDisposition::Stopped
                );
            }
        }
    }

    fn complete_macro_fields() -> BTreeMap<String, ExpandedMacroValue> {
        [
            ("shape", "shape", "circle"),
            ("movement", "movement", "place"),
            ("place", "place", "center"),
        ]
        .into_iter()
        .map(|(key, category, id)| {
            (
                key.to_owned(),
                ExpandedMacroValue::SemanticRef {
                    category: category.to_owned(),
                    id: id.to_owned(),
                },
            )
        })
        .collect()
    }
}
