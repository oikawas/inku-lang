//! Serializable compile-once delivery and checked pure-core rendering boundary.

use std::fmt;

use inku_ddl::{
    CompilerResourceExecutionResult, MacroDefinition, MacroExpansionLimits, NormalizedDdlDocument,
    RESOURCE_COMPILER_EXECUTION_SCHEMA_ID, ScoreInstructionOrigin, ScoreLoweringContext,
    ScoreLoweringOutcome, SourceSpan, TYPED_DDL_COMPILATION_SCHEMA_ID,
    compile_ddl_to_score_with_resources,
};
use inku_render::{
    compat_clip::ClipLimits,
    ground::shown_background,
    palette::work_palette_context,
    render::{
        CompatFillClipPolicy, RenderError, render_instruction_prefix_with_resources,
        render_with_resources, render_with_resources_and_svg_limit,
    },
    types::{RenderOptions, RenderOutput, RenderRequest},
};
use inku_score::{
    CANVAS_FORMAT_REGISTRY_ID, Canvas, CanvasFit, Color, GroundMaterial, HardResourcePolicy,
    InstructionMode, OperationalResourceBudget, ResolvedPaletteColor, ResolvedPaletteContext,
    ResourceDemand, Score, ScoreErrorPolicy, canonical_score_digest, canvas_format_registry_digest,
    lookup_canvas_format, oklab_difference, shown_support, validate_canvas_format_id,
};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::protocol::DecimalU64;

pub const COMPILED_DELIVERY_SCHEMA_ID: &str = "inku.pipeline-compiled-delivery.v1";

/// How the concrete catalog snapshot was selected before compilation.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogMode {
    Explicit,
    Default,
    AutoSelected,
    AutoFallbackDefault,
    Saved,
}

/// One exact concrete observation from the catalog selected by the host.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedPaletteColorDto {
    pub abstract_color: Color,
    pub concrete_rgb: [u8; 3],
    pub oklch_lightness: f64,
}

impl ResolvedPaletteColorDto {
    const fn resolved(self) -> ResolvedPaletteColor {
        ResolvedPaletteColor::new(self.abstract_color, self.concrete_rgb, self.oklch_lightness)
    }
}

/// Complete role observations used by Score lowering; this contains no catalog lookup.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedPaletteDto {
    pub background: ResolvedPaletteColorDto,
    pub black: ResolvedPaletteColorDto,
    pub white: ResolvedPaletteColorDto,
    pub observations: Option<[ResolvedPaletteColorDto; 9]>,
    /// The catalog's names of the observed paints, in the observations' order
    /// (a paint the catalog does not name is null). Only the color stage reads
    /// them, to show the paints by name; Score lowering does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paints: Option<Vec<Option<String>>>,
}

impl ResolvedPaletteDto {
    fn resolved(&self) -> ResolvedPaletteContext {
        let context = ResolvedPaletteContext::new(
            self.background.resolved(),
            self.black.resolved(),
            self.white.resolved(),
        );
        match self.observations {
            Some(observations) => {
                context.with_observations(observations.map(|item| item.resolved()))
            }
            None => context,
        }
    }
}

/// Validated host selections carried beside, and excluded from, visible DDL.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResolvedHostOptions {
    canvas_format_id: String,
    canvas_format_registry_id: String,
    canvas_format_registry_digest: String,
    resolved_catalog_id: String,
    catalog_mode: CatalogMode,
    background: Color,
    palette: ResolvedPaletteDto,
    /// The user's choice to fit a DDL that declares another ratio into this
    /// paper (DDL engine 70). Absent, it is not written.
    #[serde(skip_serializing_if = "Option::is_none")]
    canvas_fit: Option<CanvasFit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnvalidatedResolvedHostOptions {
    canvas_format_id: String,
    canvas_format_registry_id: String,
    canvas_format_registry_digest: String,
    resolved_catalog_id: String,
    catalog_mode: CatalogMode,
    background: Color,
    palette: ResolvedPaletteDto,
    #[serde(default)]
    canvas_fit: Option<CanvasFit>,
}

impl ResolvedHostOptions {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        canvas_format_id: impl Into<String>,
        canvas_format_registry_id: impl Into<String>,
        canvas_format_registry_digest: impl Into<String>,
        resolved_catalog_id: impl Into<String>,
        catalog_mode: CatalogMode,
        background: Color,
        palette: ResolvedPaletteDto,
    ) -> Result<Self, BoundaryError> {
        let result = Self {
            canvas_format_id: canvas_format_id.into(),
            canvas_format_registry_id: canvas_format_registry_id.into(),
            canvas_format_registry_digest: canvas_format_registry_digest.into(),
            resolved_catalog_id: resolved_catalog_id.into(),
            catalog_mode,
            background,
            palette,
            canvas_fit: None,
        };
        result.validate()?;
        Ok(result)
    }

    /// These options with the user's fit choice.
    #[must_use]
    pub const fn with_canvas_fit(mut self, canvas_fit: Option<CanvasFit>) -> Self {
        self.canvas_fit = canvas_fit;
        self
    }

    pub const fn canvas_fit(&self) -> Option<CanvasFit> {
        self.canvas_fit
    }

    pub fn validate(&self) -> Result<(), BoundaryError> {
        if self.canvas_format_registry_id != CANVAS_FORMAT_REGISTRY_ID {
            return Err(BoundaryError::HostOptions(
                HostOptionsError::CanvasRegistryIdMismatch,
            ));
        }
        static REGISTRY_DIGEST: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        let current_digest = REGISTRY_DIGEST
            .get_or_init(|| canvas_format_registry_digest().ok())
            .as_ref()
            .ok_or(BoundaryError::HostOptions(
                HostOptionsError::CanvasRegistryUnavailable,
            ))?;
        if self.canvas_format_registry_digest != *current_digest {
            return Err(BoundaryError::HostOptions(
                HostOptionsError::CanvasRegistryDigestMismatch,
            ));
        }
        validate_canvas_format_id(&self.canvas_format_id)
            .map_err(|_| BoundaryError::HostOptions(HostOptionsError::UnknownCanvasFormat))?;
        if self.resolved_catalog_id.trim().is_empty() {
            return Err(BoundaryError::HostOptions(
                HostOptionsError::EmptyResolvedCatalogId,
            ));
        }
        if matches!(
            self.catalog_mode,
            CatalogMode::Default | CatalogMode::AutoFallbackDefault
        ) && self.resolved_catalog_id != "default"
        {
            return Err(BoundaryError::HostOptions(
                HostOptionsError::CatalogModeMismatch,
            ));
        }
        self.lowering_context()?;
        Ok(())
    }

    pub fn lowering_context(&self) -> Result<ScoreLoweringContext, BoundaryError> {
        ScoreLoweringContext::resolve_with_palette(
            &self.canvas_format_id,
            self.background,
            self.palette.resolved(),
        )
        .map(|context| context.with_canvas_fit(self.canvas_fit))
        .map_err(|_| BoundaryError::HostOptions(HostOptionsError::InvalidResolvedPalette))
    }

    pub fn with_catalog_mode(mut self, catalog_mode: CatalogMode) -> Result<Self, BoundaryError> {
        self.catalog_mode = catalog_mode;
        self.validate()?;
        Ok(self)
    }

    pub fn canvas_format_id(&self) -> &str {
        &self.canvas_format_id
    }

    pub fn canvas_format_registry_id(&self) -> &str {
        &self.canvas_format_registry_id
    }

    pub fn canvas_format_registry_digest(&self) -> &str {
        &self.canvas_format_registry_digest
    }

    pub fn resolved_catalog_id(&self) -> &str {
        &self.resolved_catalog_id
    }

    pub const fn catalog_mode(&self) -> CatalogMode {
        self.catalog_mode
    }

    pub const fn background(&self) -> Color {
        self.background
    }

    pub const fn palette(&self) -> &ResolvedPaletteDto {
        &self.palette
    }
}

impl<'de> Deserialize<'de> for ResolvedHostOptions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let options = UnvalidatedResolvedHostOptions::deserialize(deserializer)?;
        Self::new(
            options.canvas_format_id,
            options.canvas_format_registry_id,
            options.canvas_format_registry_digest,
            options.resolved_catalog_id,
            options.catalog_mode,
            options.background,
            options.palette,
        )
        .map(|result| result.with_canvas_fit(options.canvas_fit))
        .map_err(de::Error::custom)
    }
}

/// Explicit bounded macro expansion values, encoded safely across JS hosts.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MacroExpansionLimitsDto {
    pub max_invocations: DecimalU64,
    pub max_depth: DecimalU64,
    pub max_evaluation_steps: DecimalU64,
    pub max_nodes_per_invocation: DecimalU64,
    pub max_total_nodes: DecimalU64,
}

impl MacroExpansionLimitsDto {
    fn checked(self) -> Result<MacroExpansionLimits, BoundaryError> {
        let result = MacroExpansionLimits {
            max_invocations: self.max_invocations.get(),
            max_depth: self.max_depth.get(),
            max_evaluation_steps: self.max_evaluation_steps.get(),
            max_nodes_per_invocation: self.max_nodes_per_invocation.get(),
            max_total_nodes: self.max_total_nodes.get(),
        };
        if result.max_invocations == 0
            || result.max_depth == 0
            || result.max_evaluation_steps == 0
            || result.max_nodes_per_invocation == 0
            || result.max_total_nodes == 0
        {
            return Err(BoundaryError::InvalidMacroExpansionLimits);
        }
        Ok(result)
    }
}

/// Every compile authority is supplied by the caller. This type defines no defaults.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CompilerOptions {
    pub host: ResolvedHostOptions,
    pub composition_seed: Option<DecimalU64>,
    pub macro_expansion_limits: MacroExpansionLimitsDto,
    pub error_policy: ScoreErrorPolicy,
    pub hard_resource_policy: HardResourcePolicy,
    pub operational_resource_budget: OperationalResourceBudget,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnvalidatedCompilerOptions {
    host: ResolvedHostOptions,
    composition_seed: Option<DecimalU64>,
    macro_expansion_limits: MacroExpansionLimitsDto,
    /// The explicit Stage 1.5 variation was retired on 2026-10-04. Saved and
    /// older host configurations still carry this key, as null or as an
    /// amplitude and seed pair, so it is read and ignored, and never written.
    #[serde(default, rename = "stage15_variation")]
    _retired_stage15_variation: Option<de::IgnoredAny>,
    error_policy: ScoreErrorPolicy,
    hard_resource_policy: HardResourcePolicy,
    operational_resource_budget: OperationalResourceBudget,
}

impl CompilerOptions {
    pub fn validate(&self) -> Result<(), BoundaryError> {
        self.host.validate()?;
        self.macro_expansion_limits.checked()?;
        Ok(())
    }

    pub fn macro_limits(&self) -> Result<MacroExpansionLimits, BoundaryError> {
        self.validate()?;
        self.macro_expansion_limits.checked()
    }

    pub fn composition_seed(&self) -> Result<Option<u64>, BoundaryError> {
        self.validate()?;
        Ok(self.composition_seed.map(DecimalU64::get))
    }
}

impl<'de> Deserialize<'de> for CompilerOptions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = UnvalidatedCompilerOptions::deserialize(deserializer)?;
        let options = Self {
            host: wire.host,
            composition_seed: wire.composition_seed,
            macro_expansion_limits: wire.macro_expansion_limits,
            error_policy: wire.error_policy,
            hard_resource_policy: wire.hard_resource_policy,
            operational_resource_budget: wire.operational_resource_budget,
        };
        options.validate().map_err(de::Error::custom)?;
        Ok(options)
    }
}

/// Restorable compiler result; diagnostic payloads retain their full typed structure.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompiledDelivery {
    pub schema_id: String,
    pub compiler_execution_schema_id: String,
    pub compiler_options: CompilerOptions,
    pub compilation_schema_id: String,
    pub source_digest: String,
    pub semantic_digest: Option<String>,
    pub compiler_lock_digest: Option<String>,
    pub compiler_lock: Option<Value>,
    pub execution_pre_expansion_digest: Option<String>,
    pub effective_stage15_digest: Option<String>,
    pub score_digest: Option<String>,
    pub demand: Option<ResourceDemand>,
    pub outcome: ScoreLoweringOutcome,
    pub score: Option<Score>,
    pub upstream_diagnostics: Vec<Value>,
    pub downstream_diagnostics: Vec<Value>,
    pub resource_omissions: Vec<Value>,
    pub relation_omissions: Vec<Value>,
    pub resource_failure: Option<Value>,
    pub instruction_origins: Vec<Value>,
    pub anchor_origins: Vec<Value>,
}

impl CompiledDelivery {
    /// Whether a sealed noncanonical execution may be proposed for visible ACK.
    ///
    /// This is intentionally narrower than normal delivery: residual adoption never promotes a
    /// background color alone, but preserves an accepted ground as drawable
    /// content. The Score's compact groups describe ranges of `instructions`,
    /// so an instruction remains the common positive evidence for those forms.
    pub fn residual_execution_is_deliverable(&self) -> bool {
        self.semantic_digest.is_none()
            && self.outcome == ScoreLoweringOutcome::CompleteWithOmissions
            && self.resource_failure.is_none()
            && self.execution_pre_expansion_digest.is_some()
            && self.effective_stage15_digest.is_some()
            && !self.upstream_diagnostics.is_empty()
            && self.score.as_ref().is_some_and(|score| {
                !score.instructions.is_empty()
                    || matches!(&score.canvas, Canvas::Spec(spec) if spec.ground.is_some())
            })
    }

    pub fn validate(&self) -> Result<(), BoundaryError> {
        self.validate_with_score_digest(None)
    }

    fn validate_with_score_digest(
        &self,
        computed_digest: Option<&str>,
    ) -> Result<(), BoundaryError> {
        if self.schema_id != COMPILED_DELIVERY_SCHEMA_ID
            || self.compiler_execution_schema_id != RESOURCE_COMPILER_EXECUTION_SCHEMA_ID
            || self.compilation_schema_id != TYPED_DDL_COMPILATION_SCHEMA_ID
        {
            return Err(BoundaryError::InvalidCompiledDelivery);
        }
        self.compiler_options.validate()?;

        match &self.compiler_lock {
            Some(Value::Object(lock)) => {
                if lock.get("visible_source_digest").and_then(Value::as_str)
                    != Some(self.source_digest.as_str())
                    || lock.get("full_digest").and_then(Value::as_str)
                        != self.compiler_lock_digest.as_deref()
                    || lock
                        .get("canonical_pre_expansion_digest")
                        .and_then(Value::as_str)
                        != self.semantic_digest.as_deref()
                {
                    return Err(BoundaryError::InvalidCompiledDelivery);
                }
            }
            None if self.compiler_lock_digest.is_none() && self.semantic_digest.is_none() => {}
            Some(_) | None => return Err(BoundaryError::InvalidCompiledDelivery),
        }

        match (&self.score, self.score_digest.as_deref(), self.outcome) {
            (Some(score), Some(expected), outcome) if outcome != ScoreLoweringOutcome::Stopped => {
                let computed;
                let actual = if let Some(digest) = computed_digest {
                    digest
                } else {
                    computed = canonical_score_digest(score)
                        .map_err(|_| BoundaryError::ScoreSerialization)?;
                    &computed
                };
                if actual != expected {
                    return Err(BoundaryError::ScoreIdentityMismatch);
                }
            }
            (None, None, ScoreLoweringOutcome::Stopped) => {}
            _ => return Err(BoundaryError::InvalidCompiledDelivery),
        }
        Ok(())
    }
}

/// Compile a document as [`compile_committed`] compiles it, keeping the typed
/// result.
pub(crate) fn compile_with_resources(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    options: &CompilerOptions,
) -> Result<CompilerResourceExecutionResult, BoundaryError> {
    options.validate()?;
    Ok(compile_ddl_to_score_with_resources(
        document,
        definitions,
        options.composition_seed()?,
        options.macro_limits()?,
        options.host.lowering_context()?,
        options.error_policy,
        options.hard_resource_policy.clone(),
        options.operational_resource_budget,
    ))
}

/// One set of inclusive, one-based line ranges per Score instruction.
pub type InstructionLineRanges = Vec<Vec<(usize, usize)>>;

/// Line ranges for the owners of the compiled Score's instructions.
/// Line numbers are one-based and inclusive. Continuation predicates belong
/// to the same instruction as the head they modify.
#[doc(hidden)] // observed by tests/tools_v3_contract.rs only
pub fn instruction_line_ranges(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    options: &CompilerOptions,
) -> Result<InstructionLineRanges, BoundaryError> {
    let source = document.source().to_owned();
    let result = compile_with_resources(document, definitions, options)?;
    instruction_line_ranges_from_result(&result, &source)
}

fn instruction_line_ranges_from_result(
    result: &CompilerResourceExecutionResult,
    source: &str,
) -> Result<InstructionLineRanges, BoundaryError> {
    let semantic = result
        .compilation()
        .semantic_document
        .as_ref()
        .ok_or(BoundaryError::CompilationHasNoScore)?;
    let score = result.score().ok_or(BoundaryError::CompilationHasNoScore)?;
    if result.instruction_origins().len() != score.instructions.len() {
        return Err(BoundaryError::InvalidCompiledDelivery);
    }
    let clauses = &semantic
        .instruction_association
        .association
        .clause_stream
        .clauses;
    let lines = |span: SourceSpan| {
        let start = span.start_byte.min(source.len());
        let mut end = span.end_byte.min(source.len()).max(start);
        while end > start && matches!(source.as_bytes()[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        let first = 1 + source.as_bytes()[..start]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        let last = first
            + source.as_bytes()[start..end]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
        (first, last)
    };
    result
        .instruction_origins()
        .iter()
        .map(|origin| {
            let index = match origin {
                ScoreInstructionOrigin::SourceInstruction { instruction_index } => {
                    *instruction_index
                }
                ScoreInstructionOrigin::MacroEmit {
                    source_instruction_index,
                    ..
                } => *source_instruction_index,
            };
            let instruction = semantic
                .ast
                .instructions
                .get(index)
                .ok_or(BoundaryError::InvalidCompiledDelivery)?;
            let head = instruction.entity.head.source().span;
            let span = clauses
                .iter()
                .find(|clause| {
                    clause.span.start_byte <= head.start_byte
                        && head.end_byte <= clause.span.end_byte
                })
                .map_or(head, |clause| clause.span);
            let mut ranges = vec![lines(span)];
            for edge in &semantic.ast.continuations {
                if edge.target_instruction_index == index {
                    let range = lines(edge.predicate_span);
                    if !ranges.contains(&range) {
                        ranges.push(range);
                    }
                }
            }
            Ok(ranges)
        })
        .collect()
}

/// Compile the exact committed document once and retain all observable evidence.
pub fn compile_committed(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    options: &CompilerOptions,
) -> Result<CompiledDelivery, BoundaryError> {
    let source_digest = sha256_hex(document.source().as_bytes());
    let result = compile_with_resources(document, definitions, options)?;
    delivery_from_result(&result, options, source_digest)
}

/// Compile once as [`compile_committed`] does, keeping the typed compilation
/// the resource stage ran over (unchanged by it) beside the delivery.
pub(crate) fn compile_committed_keeping_typed(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    options: &CompilerOptions,
) -> Result<(CompiledDelivery, inku_ddl::TypedDdlCompilation), BoundaryError> {
    let source_digest = sha256_hex(document.source().as_bytes());
    let result = compile_with_resources(document, definitions, options)?;
    let delivery = delivery_from_result(&result, options, source_digest)?;
    Ok((delivery, result.compilation().clone()))
}

/// Compile once, retaining both the checked delivery and line provenance.
pub fn compile_committed_with_line_ranges(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    options: &CompilerOptions,
) -> Result<(CompiledDelivery, InstructionLineRanges), BoundaryError> {
    let source = document.source().to_owned();
    let result = compile_with_resources(document, definitions, options)?;
    let ranges = instruction_line_ranges_from_result(&result, &source)?;
    let delivery = delivery_from_result(&result, options, sha256_hex(source.as_bytes()))?;
    Ok((delivery, ranges))
}

fn delivery_from_result(
    result: &CompilerResourceExecutionResult,
    options: &CompilerOptions,
    source_digest: String,
) -> Result<CompiledDelivery, BoundaryError> {
    let compilation = result.compilation();
    let semantic_digest = compilation
        .compiler_lock
        .as_ref()
        .and_then(|lock| lock.canonical_pre_expansion_digest.clone());
    let compiler_lock_digest = compilation
        .compiler_lock
        .as_ref()
        .map(|lock| lock.full_digest.clone());
    let compiler_lock = compilation
        .compiler_lock
        .as_ref()
        .map(serialize_exact_value)
        .transpose()?;
    let score = result.score().cloned();
    let score_digest = score
        .as_ref()
        .map(canonical_score_digest)
        .transpose()
        .map_err(|_| BoundaryError::ScoreSerialization)?;

    let delivery = CompiledDelivery {
        schema_id: COMPILED_DELIVERY_SCHEMA_ID.to_owned(),
        compiler_execution_schema_id: result.schema_id().to_owned(),
        compiler_options: options.clone(),
        compilation_schema_id: compilation.schema_id.to_owned(),
        source_digest,
        semantic_digest,
        compiler_lock_digest,
        compiler_lock,
        execution_pre_expansion_digest: result.execution_pre_expansion_digest().map(str::to_owned),
        effective_stage15_digest: result.effective_stage15_digest().map(str::to_owned),
        score_digest,
        demand: result.demand(),
        outcome: result.outcome(),
        score,
        upstream_diagnostics: serialize_exact_values(result.upstream_diagnostics())?,
        downstream_diagnostics: serialize_exact_values(result.downstream_diagnostics())?,
        resource_omissions: serialize_exact_values(result.resource_omissions())?,
        relation_omissions: serialize_exact_values(result.relation_omissions())?,
        resource_failure: result.failure().map(serialize_exact_value).transpose()?,
        instruction_origins: serialize_exact_values(result.instruction_origins())?,
        anchor_origins: serialize_exact_values(result.anchor_origins())?,
    };
    delivery.validate_with_score_digest(delivery.score_digest.as_deref())?;
    Ok(delivery)
}

/// The candidate's background, the support when it covers the background, the
/// source sentences drawn only in colours lost in what the canvas shows under
/// them, and every colour its additive marks use.
pub(crate) struct GroundColouredSentences {
    pub background: Color,
    pub ground: Option<GroundMaterial>,
    pub sentences: Vec<SourceSpan>,
    pub mark_colours: Vec<Color>,
}

/// How near (OKLab colour difference) a mark's actual colour may lie to what a
/// covering support shows before the mark is lost in it. The nearest two of the
/// nine colours a catalog sets apart lie 0.042 to 0.121 apart (0.092 at the
/// median), so a mark this near the support is harder to tell from it than a
/// catalog's neighbouring colours are from each other (DDL engine 61).
const LOST_IN_THE_SUPPORT: f64 = 0.08;

/// The actual colour (sRGB channels 0 to 1) the host's palette observes for
/// `colour`, if it observes one.
fn observed_colour(palette: &ResolvedPaletteContext, colour: Color) -> Option<[f64; 3]> {
    [palette.background(), palette.black(), palette.white()]
        .into_iter()
        .chain(palette.observations().into_iter().flatten().copied())
        .find(|observation| observation.abstract_color() == colour)
        .map(|observation| {
            observation
                .concrete_rgb()
                .map(|channel| f64::from(channel) / 255.0)
        })
}

/// Find, from one compile of the exact document, the source sentences whose
/// marks are drawn only in colours lost in what the canvas shows under them.
///
/// Where the background shows, that is a mark in the background's colour.
/// Where a support covers it (the mezzotint plate, the charcoal), it is a mark
/// whose actual colour lies within [`LOST_IN_THE_SUPPORT`] of the colour the
/// support shows over the background (DDL engine 61); a colour the palette does
/// not observe is not counted as lost. Such a mark is not seen where no mark of
/// another colour lies beneath it. Only additive marks the source asks for
/// itself count, not a Macro's. The colours of every additive mark, a Macro's
/// too, come along for the new background.
pub(crate) fn ground_coloured_sentences(
    document: NormalizedDdlDocument,
    definitions: &[MacroDefinition],
    options: &CompilerOptions,
) -> Result<Option<GroundColouredSentences>, BoundaryError> {
    options.validate()?;
    let result = compile_ddl_to_score_with_resources(
        document,
        definitions,
        options.composition_seed()?,
        options.macro_limits()?,
        options.host.lowering_context()?,
        options.error_policy,
        options.hard_resource_policy.clone(),
        options.operational_resource_budget,
    );
    let (Some(score), Some(semantic)) = (result.score(), &result.compilation().semantic_document)
    else {
        return Ok(None);
    };
    let palette = options.host.palette().resolved();
    let covering = match &score.canvas {
        Canvas::Spec(canvas) => canvas
            .ground
            .as_ref()
            .map(|ground| ground.material)
            .filter(|material| material.covers_the_background()),
        Canvas::Id(_) => None,
    };
    let (background, ground, support) = match (shown_background(score), covering) {
        (Some(background), _) => (background, None, None),
        (None, Some(material)) => {
            let Some(tone) = observed_colour(&palette, score.background) else {
                return Ok(None);
            };
            (
                score.background,
                Some(material),
                Some(shown_support(material, tone)),
            )
        }
        (None, None) => return Ok(None),
    };
    let lost = |colour: &Color| match support {
        None => *colour == background,
        Some(shown) => observed_colour(&palette, *colour)
            .is_some_and(|actual| oklab_difference(actual, shown) < LOST_IN_THE_SUPPORT),
    };
    if result.instruction_origins().len() != score.instructions.len() {
        return Ok(None);
    }
    let clauses = &semantic
        .instruction_association
        .association
        .clause_stream
        .clauses;
    let mut sentences = Vec::new();
    let mut mark_colours = Vec::new();
    for (instruction, origin) in score.instructions.iter().zip(result.instruction_origins()) {
        if instruction.mode_ != InstructionMode::Additive {
            continue;
        }
        let cycle = instruction
            .arrangement
            .as_ref()
            .map_or(&[][..], |arrangement| arrangement.color_cycle.as_slice());
        let colours = if cycle.is_empty() {
            std::slice::from_ref(&instruction.color)
        } else {
            cycle
        };
        for colour in colours {
            if !mark_colours.contains(colour) {
                mark_colours.push(*colour);
            }
        }
        let ScoreInstructionOrigin::SourceInstruction { instruction_index } = origin else {
            continue;
        };
        if !colours.iter().all(lost) {
            continue;
        }
        let Some(head) = semantic
            .ast
            .instructions
            .get(*instruction_index)
            .map(|source| source.entity.head.source().span)
        else {
            continue;
        };
        if let Some(clause) = clauses.iter().find(|clause| {
            clause.span.start_byte <= head.start_byte && head.end_byte <= clause.span.end_byte
        }) && !sentences.contains(&clause.span)
        {
            sentences.push(clause.span);
        }
    }
    Ok((!sentences.is_empty()).then_some(GroundColouredSentences {
        background,
        ground,
        sentences,
        mark_colours,
    }))
}

/// Serializable caller-owned Compat clipping policy with no implicit limits.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClipPolicy {
    pub tolerance_pixels: f64,
    pub max_nodes: DecimalU64,
    pub max_path_elements: DecimalU64,
    pub max_flattened_points: DecimalU64,
    pub max_work: DecimalU64,
    pub max_output_vertices: DecimalU64,
}

/// Descriptive public name used by the orchestration snapshot.
pub type SerializableClipPolicy = ClipPolicy;

impl ClipPolicy {
    fn resolved(self) -> Result<CompatFillClipPolicy, BoundaryError> {
        if !self.tolerance_pixels.is_finite() || self.tolerance_pixels <= 0.0 {
            return Err(BoundaryError::InvalidClipTolerance);
        }
        let limit = |value: DecimalU64| {
            usize::try_from(value.get()).map_err(|_| BoundaryError::InvalidClipLimit)
        };
        Ok(CompatFillClipPolicy {
            tolerance_pixels: self.tolerance_pixels,
            limits: ClipLimits {
                max_nodes: limit(self.max_nodes)?,
                max_path_elements: limit(self.max_path_elements)?,
                max_flattened_points: limit(self.max_flattened_points)?,
                max_work: limit(self.max_work)?,
                max_output_vertices: limit(self.max_output_vertices)?,
            },
        })
    }
}

/// Replay without changing the saved Score, under independent host policies.
pub fn render_saved_score(
    request: RenderRequest,
    hard_policy: &HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
    clip: ClipPolicy,
) -> Result<RenderOutput, BoundaryError> {
    render_saved_score_impl(request, hard_policy, operational_budget, clip, None, None)
}

/// Replay with a host-only runtime allowance, outside the saved Score policy.
pub fn render_saved_score_with_svg_limit(
    request: RenderRequest,
    hard_policy: &HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
    clip: ClipPolicy,
    max_svg_bytes: usize,
) -> Result<RenderOutput, BoundaryError> {
    render_saved_score_impl(
        request,
        hard_policy,
        operational_budget,
        clip,
        Some(max_svg_bytes),
        None,
    )
}

/// Replay a saved Score without drawing the instructions in `hidden` (the ones
/// its reader could not read and left as placeholders), under the same host
/// policies. `max_svg_bytes` is the host's SVG ceiling, when it has one.
pub fn render_saved_score_hiding(
    request: RenderRequest,
    hard_policy: &HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
    clip: ClipPolicy,
    max_svg_bytes: Option<usize>,
    hidden: &[usize],
) -> Result<RenderOutput, BoundaryError> {
    let clip = clip.resolved()?;
    inku_render::render::render_with_resources_hiding(
        request,
        hard_policy,
        operational_budget,
        clip,
        max_svg_bytes,
        hidden,
    )
    .map_err(BoundaryError::Render)
}

/// Replay one part of a saved Score's picture, split at the instructions in
/// `held`, or `None` when the part draws nothing. `hidden` and `max_svg_bytes`
/// are as in [`render_saved_score_hiding`].
#[allow(clippy::too_many_arguments)]
pub fn render_saved_score_layer(
    request: RenderRequest,
    hard_policy: &HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
    clip: ClipPolicy,
    max_svg_bytes: Option<usize>,
    hidden: &[usize],
    held: &[usize],
    part: inku_render::render::LayerPart,
) -> Result<Option<RenderOutput>, BoundaryError> {
    let clip = clip.resolved()?;
    inku_render::render::render_layer_with_resources(
        request,
        hard_policy,
        operational_budget,
        clip,
        max_svg_bytes,
        hidden,
        held,
        part,
    )
    .map_err(BoundaryError::Render)
}

fn render_saved_score_impl(
    request: RenderRequest,
    hard_policy: &HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
    clip: ClipPolicy,
    max_svg_bytes: Option<usize>,
    instruction_limit: Option<usize>,
) -> Result<RenderOutput, BoundaryError> {
    let clip = clip.resolved()?;
    if let Some(limit) = instruction_limit {
        return render_instruction_prefix_with_resources(
            request,
            hard_policy,
            operational_budget,
            clip,
            limit,
        )
        .map_err(BoundaryError::Render);
    }
    match max_svg_bytes {
        Some(maximum) => render_with_resources_and_svg_limit(
            request,
            hard_policy,
            operational_budget,
            clip,
            maximum,
        ),
        None => render_with_resources(request, hard_policy, operational_budget, clip),
    }
    .map_err(BoundaryError::Render)
}

/// Render only the Score and identities produced by the matching compiler options.
pub fn render_delivery(
    delivery: &CompiledDelivery,
    options: RenderOptions,
    compiler: &CompilerOptions,
    clip: ClipPolicy,
) -> Result<RenderOutput, BoundaryError> {
    render_delivery_impl(delivery, options, compiler, clip, None, None)
}

/// Preserve delivery identity while applying a host-only output allowance.
pub fn render_delivery_with_svg_limit(
    delivery: &CompiledDelivery,
    options: RenderOptions,
    compiler: &CompilerOptions,
    clip: ClipPolicy,
    max_svg_bytes: usize,
) -> Result<RenderOutput, BoundaryError> {
    render_delivery_impl(delivery, options, compiler, clip, Some(max_svg_bytes), None)
}

/// Apply the final ceiling to a limited render without changing other errors.
pub fn finish_limited_render(
    result: Result<RenderOutput, BoundaryError>,
    limit: usize,
) -> Result<RenderOutput, BoundaryError> {
    match result {
        Ok(output) => {
            inku_render::render::finish_svg_limit(Ok(output), limit).map_err(BoundaryError::Render)
        }
        Err(BoundaryError::Render(error)) => {
            inku_render::render::finish_svg_limit(Err(error), limit).map_err(BoundaryError::Render)
        }
        Err(error) => Err(error),
    }
}

pub fn render_delivery_instruction_prefix(
    delivery: &CompiledDelivery,
    options: RenderOptions,
    compiler: &CompilerOptions,
    clip: ClipPolicy,
    limit: usize,
) -> Result<RenderOutput, BoundaryError> {
    render_delivery_impl(delivery, options, compiler, clip, None, Some(limit))
}

fn render_delivery_impl(
    delivery: &CompiledDelivery,
    options: RenderOptions,
    compiler: &CompilerOptions,
    clip: ClipPolicy,
    max_svg_bytes: Option<usize>,
    instruction_limit: Option<usize>,
) -> Result<RenderOutput, BoundaryError> {
    let request = checked_delivery_request(delivery, options, compiler)?;
    render_saved_score_impl(
        request,
        &compiler.hard_resource_policy,
        compiler.operational_resource_budget,
        clip,
        max_svg_bytes,
        instruction_limit,
    )
}

/// A delivery checked once against its compiler and render options, then drawn
/// as many times as a caller needs: the line animation draws every prefix of
/// one delivery (I-732, 2026-11-07). Each drawing is the one
/// [`render_delivery`] or [`render_delivery_instruction_prefix`] makes.
pub struct CheckedDeliveryRender<'a> {
    request: RenderRequest,
    compiler: &'a CompilerOptions,
    clip: ClipPolicy,
}

impl<'a> CheckedDeliveryRender<'a> {
    /// Replay a saved Score whose identity matches the compiled line mapping.
    pub fn for_saved_score(
        delivery: &CompiledDelivery,
        score: Score,
        options: RenderOptions,
        compiler: &'a CompilerOptions,
        clip: ClipPolicy,
    ) -> Result<Self, BoundaryError> {
        compiler.validate()?;
        delivery.validate()?;
        if &delivery.compiler_options != compiler {
            return Err(BoundaryError::CompilerOptionsMismatch);
        }
        let compiled = delivery
            .score
            .as_ref()
            .ok_or(BoundaryError::CompilationHasNoScore)?;
        let compiled_digest =
            canonical_score_digest(compiled).map_err(|_| BoundaryError::ScoreSerialization)?;
        let saved_digest =
            canonical_score_digest(&score).map_err(|_| BoundaryError::ScoreSerialization)?;
        if compiled_digest != saved_digest
            || compiled.instructions.len() != score.instructions.len()
        {
            return Err(BoundaryError::SavedScoreMismatch {
                compiled_digest,
                saved_digest,
                compiled_count: compiled.instructions.len(),
                saved_count: score.instructions.len(),
            });
        }
        check_render_canvas(&options, compiler)?;
        clip.resolved()?;
        Ok(Self {
            request: RenderRequest { score, options },
            compiler,
            clip,
        })
    }

    pub fn new(
        delivery: &CompiledDelivery,
        options: RenderOptions,
        compiler: &'a CompilerOptions,
        clip: ClipPolicy,
    ) -> Result<Self, BoundaryError> {
        Ok(Self {
            request: checked_delivery_request(delivery, options, compiler)?,
            compiler,
            clip,
        })
    }

    /// The first `limit` instructions, or the whole Score for `None`.
    pub fn render(&self, limit: Option<usize>) -> Result<RenderOutput, BoundaryError> {
        render_saved_score_impl(
            self.request.clone(),
            &self.compiler.hard_resource_policy,
            self.compiler.operational_resource_budget,
            self.clip,
            None,
            limit,
        )
    }
}

fn checked_delivery_request(
    delivery: &CompiledDelivery,
    options: RenderOptions,
    compiler: &CompilerOptions,
) -> Result<RenderRequest, BoundaryError> {
    compiler.validate()?;
    delivery.validate()?;
    if &delivery.compiler_options != compiler {
        return Err(BoundaryError::CompilerOptionsMismatch);
    }
    check_render_canvas(&options, compiler)?;
    if options.catalog_id.as_deref() != Some(compiler.host.resolved_catalog_id()) {
        return Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::ResolvedCatalog,
        ));
    }
    let expected_composition_seed = compiler.composition_seed()?.map(i128::from);
    if options.composition_seed != expected_composition_seed {
        return Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::CompositionSeed,
        ));
    }
    if options.error_policy != compiler.error_policy {
        return Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::ErrorPolicy,
        ));
    }
    let rendered_palette = work_palette_context(
        &options.resolved_color_map,
        options.render_seed,
        options.catalog_id.as_deref(),
        compiler.host.background(),
    )
    .map_err(|_| BoundaryError::RenderIdentityMismatch(RenderIdentityField::ResolvedPalette))?;
    if !palette_rgb_matches(compiler.host.palette(), &rendered_palette) {
        return Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::ResolvedPalette,
        ));
    }
    let score = delivery
        .score
        .clone()
        .ok_or(BoundaryError::CompilationHasNoScore)?;
    let actual_score_digest =
        canonical_score_digest(&score).map_err(|_| BoundaryError::ScoreSerialization)?;
    if delivery.score_digest.as_deref() != Some(actual_score_digest.as_str()) {
        return Err(BoundaryError::ScoreIdentityMismatch);
    }
    Ok(RenderRequest { score, options })
}

fn check_render_canvas(
    options: &RenderOptions,
    compiler: &CompilerOptions,
) -> Result<(), BoundaryError> {
    if options.canvas_aspect_id != compiler.host.canvas_format_id() {
        return Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::CanvasFormat,
        ));
    }
    if !render_canvas_matches_registry(options, compiler.host.canvas_format_id()) {
        return Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::CanvasGeometry,
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostOptionsError {
    CanvasRegistryIdMismatch,
    CanvasRegistryDigestMismatch,
    CanvasRegistryUnavailable,
    UnknownCanvasFormat,
    EmptyResolvedCatalogId,
    CatalogModeMismatch,
    InvalidResolvedPalette,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderIdentityField {
    CanvasFormat,
    CanvasGeometry,
    ResolvedCatalog,
    ResolvedPalette,
    CompositionSeed,
    ErrorPolicy,
}

#[derive(Debug)]
pub enum BoundaryError {
    HostOptions(HostOptionsError),
    InvalidMacroExpansionLimits,
    MetadataSerialization,
    ScoreSerialization,
    InvalidClipTolerance,
    InvalidClipLimit,
    InvalidCompiledDelivery,
    CompilerOptionsMismatch,
    RenderIdentityMismatch(RenderIdentityField),
    CompilationHasNoScore,
    ScoreIdentityMismatch,
    SavedScoreMismatch {
        compiled_digest: String,
        saved_digest: String,
        compiled_count: usize,
        saved_count: usize,
    },
    Render(RenderError),
}

/// The stable code of a render the core refused, shared by the saved-work and
/// pipeline answers. Other boundary failures have no render code.
pub fn render_refusal_code(error: &BoundaryError) -> Option<&'static str> {
    let BoundaryError::Render(error) = error else {
        return None;
    };
    Some(match error {
        RenderError::ResourceAuthority(_) => "resource_authority",
        RenderError::CheckedPerformance(_) => "performance_stopped",
        RenderError::Mark(_) | RenderError::InvalidCanvas | RenderError::InvalidScore(_) => {
            "invalid_score"
        }
        RenderError::MarkTooLarge { .. } => "mark_too_large",
        RenderError::OutputTooLarge { .. } => "output_too_large",
        RenderError::SvgOutputTooLarge { .. } => "svg_output_too_large",
        RenderError::NonFiniteSvg { .. } => "non_finite_value",
    })
}

impl fmt::Display for BoundaryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HostOptions(error) => write!(formatter, "invalid host options: {error:?}"),
            Self::InvalidMacroExpansionLimits => {
                formatter.write_str("invalid macro expansion limits")
            }
            Self::MetadataSerialization => {
                formatter.write_str("compiler metadata serialization failed")
            }
            Self::ScoreSerialization => formatter.write_str("Score serialization failed"),
            Self::InvalidClipTolerance => formatter.write_str("invalid clip tolerance"),
            Self::InvalidClipLimit => formatter.write_str("clip limit cannot fit this core target"),
            Self::InvalidCompiledDelivery => formatter.write_str("invalid compiled delivery"),
            Self::CompilerOptionsMismatch => formatter.write_str("compiler options mismatch"),
            Self::RenderIdentityMismatch(field) => {
                write!(formatter, "render identity mismatch: {field:?}")
            }
            Self::CompilationHasNoScore => formatter.write_str("compilation has no Score"),
            Self::ScoreIdentityMismatch => formatter.write_str("Score identity mismatch"),
            Self::SavedScoreMismatch {
                compiled_digest,
                saved_digest,
                compiled_count,
                saved_count,
            } => write!(
                formatter,
                "compiled Score {compiled_digest} ({compiled_count} instructions), saved Score {saved_digest} ({saved_count} instructions)"
            ),
            Self::Render(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for BoundaryError {}

fn serialize_exact_values<T: Serialize>(values: &[T]) -> Result<Vec<Value>, BoundaryError> {
    values.iter().map(serialize_exact_value).collect()
}

fn serialize_exact_value<T: Serialize>(value: &T) -> Result<Value, BoundaryError> {
    let mut value =
        serde_json::to_value(value).map_err(|_| BoundaryError::MetadataSerialization)?;
    stringify_exact_integer_fields(&mut value, None);
    Ok(value)
}

fn stringify_exact_integer_fields(value: &mut Value, field: Option<&str>) {
    match value {
        Value::Number(number) if field.is_some_and(is_exact_decimal_field) => {
            if let Some(exact) = number.as_u64() {
                *value = exact.to_string().into();
            }
        }
        Value::Array(values) => {
            for value in values {
                stringify_exact_integer_fields(value, field);
            }
        }
        Value::Object(fields) => {
            for (name, value) in fields {
                stringify_exact_integer_fields(value, Some(name));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn is_exact_decimal_field(field: &str) -> bool {
    field == "ordinal" || field.ends_with("_ordinal") || field == "seed" || field.ends_with("_seed")
}

pub(crate) fn render_canvas_matches_registry(
    options: &RenderOptions,
    canvas_format_id: &str,
) -> bool {
    let width = options.canvas.width;
    let height = options.canvas.height;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return false;
    }
    let Ok(format) = lookup_canvas_format(canvas_format_id) else {
        return false;
    };
    let width_units = f64::from(format.width_units);
    let height_units = f64::from(format.height_units);
    let cross_axis_error = (width * height_units - height * width_units).abs();
    cross_axis_error <= 0.5 * (width_units + height_units)
}

fn palette_rgb_matches(expected: &ResolvedPaletteDto, actual: &ResolvedPaletteContext) -> bool {
    let color_matches = |expected: ResolvedPaletteColorDto, actual: ResolvedPaletteColor| {
        expected.abstract_color == actual.abstract_color()
            && expected.concrete_rgb == actual.concrete_rgb()
    };
    if !color_matches(expected.background, actual.background())
        || !color_matches(expected.black, actual.black())
        || !color_matches(expected.white, actual.white())
    {
        return false;
    }
    match (&expected.observations, actual.observations()) {
        (Some(expected), Some(actual)) => expected
            .iter()
            .copied()
            .zip(actual.iter().copied())
            .all(|(expected, actual)| color_matches(expected, actual)),
        (None, _) => true,
        (Some(_), None) => false,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
