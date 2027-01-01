//! Typed ownership and execution dispositions for Score lowering diagnostics.

use serde::Serialize;

use crate::{ExpansionPathSegment, SemanticPreviousReference, SemanticRelationKind, SourceSpan};

/// Closed gaps that preserve unsupported source meaning without a fallback or clamp.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ScoreFieldGap {
    FillRegionHasNoArea,
    InvalidFillTarget,
    FillCountExceedsScoreRange,
    /// The resolved fill is symbolic until Step 11 supplies Score clip delivery.
    FillRequiresRegionMaterialization,
    ConflictingSizeSpecifications {
        candidate_extents: Vec<crate::score_lowering::Rational>,
        effective_extent: crate::score_lowering::Rational,
    },
    UnsupportedPrimitiveIdentity {
        category: String,
        id: String,
    },
    MacroInvocationHead,
    ExactCountZero {
        value: u64,
    },
    ExactCountExceedsScoreRange {
        value: u64,
    },
    UnsupportedRelativeScalePrimitive {
        primitive: inku_score::Primitive,
    },
    UnsupportedRelativeScaleValue {
        value: crate::CoreModifierValue,
    },
    MissingExactCount,
    RepeatedCountUnsupported {
        value: u32,
    },
    MissingExplicitGeometry,
    MissingNumericPosition,
    MissingColor,
    MissingResolvedPaletteContext,
    MissingTouch,
    MissingContinuity,
    MissingEmptySurface,
    MissingPlaceAction,
    UnsupportedPrimitiveForExplicitGeometry {
        primitive: inku_score::Primitive,
    },
    GeometryDimensionMismatch {
        primitive: inku_score::Primitive,
    },
    ShapeConstraintMismatch {
        primitive: inku_score::Primitive,
    },
    UnsupportedColorIdentity {
        category: String,
        id: String,
    },
    UnsupportedTouchIdentity {
        category: String,
        id: String,
    },
    UnsupportedContinuityIdentity {
        category: String,
        id: String,
    },
    UnsupportedSurfaceIdentity {
        category: String,
        id: String,
    },
    UnsupportedSurfaceIntensity {
        category: String,
        id: String,
    },
    /// A fineness word (きめ, DDL 24) where it says nothing: it says how a
    /// named texture of a closed shape is laid, and the mark has none.
    UnsupportedSurfaceFineness {
        category: String,
        id: String,
    },
    /// An underlayer word (したじ, DDL 24) where it says nothing: it lays the
    /// tool's paint under a named texture of a closed shape, and the mark has
    /// none.
    UnsupportedSurfaceUnderlayer {
        category: String,
        id: String,
    },
    /// A process word (こうてい: 削り跡・塗り残し・重ね描き) where it says nothing:
    /// 塗り残し on a line, an open arc or a free line (which has no shape to leave
    /// unpainted), or any of the three on the box of an object type. Only the
    /// word is left out and the mark is drawn as written.
    UnsupportedProcess {
        category: String,
        id: String,
    },
    /// The brushmarks word (刷毛目, DDL 25) on a mark without a face: it lays
    /// the bands of a closed shape's face one by one, and a line, an open arc
    /// or a free line has no face to lay them in.
    UnsupportedSurfaceBrushmarks {
        category: String,
        id: String,
    },
    /// A surface word that lays a face (点描・平行線・交差線・メゾチント, and 塗り) on a
    /// line, an open arc or a free line, which has no face (Saijiki v4, I-741). Only the
    /// word is left out and the mark is drawn as written; before v4 the textures were kept
    /// in the Score and not drawn, and the flat on a line was dropped without a word.
    UnsupportedSurfaceWithoutFace {
        category: String,
        id: String,
    },
    /// A sway word (揺れる・波打つ, and the amplitude and spacing words with it) on a point,
    /// which does not sway (Saijiki v4). Only the sway words are left out and the point is
    /// drawn; before v4 the whole sentence was left undrawn.
    UnsupportedFluctuationOnPoint {
        category: String,
        id: String,
    },
    /// A handling word (濃い・程よい・薄い) on a mark of the digital tool with neither a fill
    /// nor a textured face (Saijiki v4): its lines and outlines are grid cells whose tone
    /// does not follow the handling. Only the word is left out.
    UnsupportedSurfaceIntensityForDigital {
        category: String,
        id: String,
    },
    /// Ink spread has no effect on the precise technical-pen mark.
    UnsupportedInkSpreadForTechnicalPen {
        category: String,
        id: String,
    },
    /// A dashed or dotted word (破線・点線) on an arc or a closed shape (Saijiki v4): every
    /// tool draws them as one hand contour without dashes, and only a line and a free line
    /// lay a dashed line. Only the word is left out.
    UnsupportedContinuityWithoutLine {
        category: String,
        id: String,
    },
    /// An amplitude word (細かく・大きく) without a sway word (揺れる・波打つ)
    /// to say what sways (DDL 24). It was read as a sway of its own before.
    FluctuationAmplitudeWithoutQuality {
        category: String,
        id: String,
    },
    UnsupportedActionIdentity {
        category: String,
        id: String,
    },
    UnsupportedAngleIdentity {
        category: String,
        id: String,
    },
    UnsupportedAngleForPrimitive {
        primitive: inku_score::Primitive,
    },
    NamedAndNumericPositionConflict,
    UnsupportedNamedPosition,
    /// A range written in numbers where no shared range path delivers it yet:
    /// a Macro caller, or a member of a coordinated group.
    UnsupportedNumericRange,
    /// Two points written in numbers where they set neither a row's ends nor
    /// a line's ends: one mark, a scatter, tile or fill, or a group member.
    UnsupportedNumericSegment,
    /// Two points written in numbers together with a word they already
    /// decide: a line's length, size or direction, or a row's direction.
    NumericSegmentConflict,
    /// A fade on marks that cannot fade so (DDL 23): a direction needs a row of
    /// two or more marks, and outward a row or a scatter of two or more; one
    /// mark, a bundle at one place, a tile or a fill takes none.
    UnsupportedFade,
    /// A fade whose direction does not run along its row: left or right on a
    /// vertical row, up or down on a horizontal row (DDL 23).
    FadeDirectionOffAxis,
    /// Colors shifting through in order on marks that are not a row or a tile
    /// (DDL 23).
    UnsupportedColorShift,
    /// Colors shifting through in order on fewer marks than colors (DDL 23).
    ColorShiftLongerThanCount,
    UnsupportedInstructionMeaning,
    UnsupportedRelation {
        kind: SemanticRelationKind,
        reference: SemanticPreviousReference,
        dependency_instruction_indices: Vec<usize>,
    },
    UnavailableRelationReference {
        kind: SemanticRelationKind,
        reference: SemanticPreviousReference,
        dependency_instruction_indices: Vec<usize>,
    },
    UnsupportedGround,
    UnsupportedCoordinatedGroup,
    UnsupportedDocumentMeaning,
    UnboundMacroCallerMeaning,
    UnsupportedLayoutDirection {
        category: String,
        id: String,
    },
    MissingMacroExpansionOwner {
        invocation_ordinal: u64,
    },
    DuplicateMacroExpansionOwner {
        invocation_ordinal: u64,
    },
    UnsupportedMacroStructure,
    UnsupportedMacroRelation,
    UnavailableMacroRelationReference,
    MissingMacroEmitField {
        key: String,
    },
    UnknownMacroEmitField {
        key: String,
    },
    MacroEmitFieldTypeMismatch {
        key: String,
    },
    MacroEmitIntegerOutOfRange {
        key: String,
        value: i64,
    },
    MacroEmitFieldCategoryMismatch {
        key: String,
        expected: String,
        actual: String,
    },
    UnsupportedMacroEmitIdentity {
        key: String,
        category: String,
        id: String,
    },
    NonPositiveDimension,
    PositionOutOfRange,
    GeometryExtentOutOfBounds,
    GeometryRepresentationLimit,
}

impl ScoreFieldGap {
    pub const fn is_integrity_failure(&self) -> bool {
        matches!(
            self,
            Self::MissingMacroExpansionOwner { .. } | Self::DuplicateMacroExpansionOwner { .. }
        )
    }
}

/// One independently omittable appearance dimension.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreAppearanceField {
    Color,
    Touch,
    Continuity,
    SurfaceQuality,
    SurfaceIntensity,
    SurfaceFineness,
    SurfaceDensity,
    SurfaceUnderlayer,
    Process,
}

/// One non-appearance instruction field that can be omitted without removing geometry.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreInstructionField {
    FadeWithin,
    LayoutDirection,
    FluctuationAmplitude,
    InkSpread,
    /// Every sway word of the mark (振れ幅・波の間隔・揺れの質).
    Fluctuation,
}

/// One outer macro-invocation field whose meaning is not bound into the exact body.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreMacroCallerField {
    Action,
    Thinness,
    RelativeScale,
    ExplicitGeometry,
    NumericPosition,
    NumericRange,
    NumericSegment,
    Angle,
    NumericAngle,
    Fade,
    FluctuationAmplitude,
    FluctuationFrequency,
    FluctuationQuality,
    FluctuationSpread,
    ShapeConstraint,
    Aspect,
    WidthExtent,
    ArcForm,
    LayoutDirection,
    Position,
}

/// Actual default or retained value used after one appearance omission.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreAppearanceResolution {
    ContrastColor,
    Pen,
    Solid,
    Filled,
    PreserveExplicitSurfaceQuality,
    PreserveGeneratedValue,
    /// Nothing takes the omitted word's place: the mark is lowered as written
    /// without it (a fineness or underlayer word on a mark without a named
    /// texture, DDL 24; the brushmarks word on a mark without a face, DDL 25).
    Unchanged,
}

/// Exact source or generated owner for one lowering diagnostic.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoreDiagnosticOwner {
    SourceInstruction {
        instruction_index: usize,
        field: Option<ScoreAppearanceField>,
        spans: Vec<SourceSpan>,
    },
    MacroInvocation {
        source_instruction_index: usize,
        invocation_ordinal: u64,
        field: Option<ScoreAppearanceField>,
        spans: Vec<SourceSpan>,
    },
    GeneratedNode {
        source_instruction_index: usize,
        invocation_ordinal: u64,
        expansion_path: Vec<ExpansionPathSegment>,
        generated_ordinal: u64,
        key: Option<String>,
        spans: Vec<SourceSpan>,
    },
    Ground {
        spans: Vec<SourceSpan>,
    },
    CoordinatedGroup {
        group_index: usize,
        member_instruction_indices: Vec<usize>,
        spans: Vec<SourceSpan>,
    },
}

/// The smallest execution projection removed by OmitAndContinue.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoreOmissionUnit {
    AppearanceField {
        field: ScoreAppearanceField,
    },
    InstructionField {
        field: ScoreInstructionField,
    },
    MacroCallerField {
        source_instruction_index: usize,
        invocation_ordinal: u64,
        field: ScoreMacroCallerField,
    },
    SourceInstruction {
        instruction_index: usize,
    },
    MacroEmit {
        source_instruction_index: usize,
        invocation_ordinal: u64,
        expansion_path: Vec<ExpansionPathSegment>,
        generated_ordinal: u64,
    },
    MacroStructuralSubtree {
        source_instruction_index: usize,
        invocation_ordinal: u64,
        expansion_path: Vec<ExpansionPathSegment>,
        generated_ordinal: u64,
    },
    MacroInvocation {
        source_instruction_index: usize,
        invocation_ordinal: u64,
    },
    Ground,
    CoordinatedGroup {
        group_index: usize,
        member_instruction_indices: Vec<usize>,
    },
    RelationInstruction {
        instruction_index: usize,
    },
}

/// Actual treatment of a diagnostic under the selected mode.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScoreDiagnosticDisposition {
    /// The error is reported while the authorized smaller geometry is rendered.
    Recovered,
    /// The source geometry remains while its unsupported relation is removed.
    RelationOmitted,
    Stopped,
    Omitted {
        unit: ScoreOmissionUnit,
        appearance_resolution: Option<ScoreAppearanceResolution>,
    },
}

/// Stable reason, exact owner, and actual execution treatment.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ScoreLoweringDiagnostic {
    pub reason: ScoreFieldGap,
    pub owner: ScoreDiagnosticOwner,
    pub disposition: ScoreDiagnosticDisposition,
}
