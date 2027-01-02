//! Pure effect orchestration around the shared compiler and durable visible DDL.

mod description;
mod image;
pub(crate) mod placer;
pub(crate) mod plan_places;
mod written;

use std::collections::{BTreeMap, BTreeSet};

use inku_ddl::work_plan::WorkPlan;
use inku_ddl::{
    CanvasRatioWriting, CompilerLockState, CompilerResourceExecutionResult, CompletionRangeRecord,
    MacroDefinition, MacroLock, NormalizedDdlDocument, ResolvedInstructionLanguage,
    SAIJIKI_ASSET_ID, SAIJIKI_V1_ASSET_ID, TypedDdlCompilation, compile_typed_ddl,
    migrate_macro_definition_from_saijiki_v1, record_after_patch, validate_visible_ddl_patch,
    validate_visible_ddl_patch_detailed, visible_ddl_patch_available,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::authority::{
    AuthorityTransitionOutcome, AuthorityTransitionProposal, AuthorityTransitionResult,
    VariationAuthorityState,
};
use crate::colors::{self, ColorsContext, LawsHandoff, PrintedPlan};
use crate::composition::{self, CheckedReading};
use crate::composition_reading::{
    build_composition_reading_prompt, parse_composition_reading_response,
};
use crate::core_boundary::CatalogMode;
use crate::core_boundary::{CompiledDelivery, CompilerOptions, ResolvedHostOptions};
use crate::description_ddl::{DescriptionReading, DrawnFigure, ReadingItem};
use crate::laws::{self, ComposedPlan, LawsContext};
use crate::laws_record::{LawsBasis, LawsLayerRecord};
use crate::prompts::{
    COMPOSITION_READING_WITH_STATED_PLACES_PROMPT_IDS, DescriptionCatalogEntry,
    HOLE_COMPLETION_PROMPT_ID, HoleCompletionResult, HolePatchEditResponse, HolePatchResponse,
    LEGACY_HOLE_COMPLETION_PROMPT_ID, LlmPrompt, LlmStage, MacroPromptEntry,
    PREVIOUS_HOLE_COMPLETION_PROMPT_IDS, PromptImage, PromptLimits, Stage1Context,
    TYPED_STAGE1_WITHOUT_PLACE_REPAIR_PROMPT_IDS, build_hole_completion_prompt,
    build_sketch_prompt, build_stage1_prompt_for_run, parse_catalog_selection_response,
    parse_hole_completion_response, parse_hole_patch_response, parse_sketch_response,
    parse_stage1_response_and_plan_with_plugins, with_hole_completion_feedback,
    with_stage1_background_feedback, with_stage1_compiler_feedback,
};
use crate::protocol::{
    ActionEcho, DecimalU64, EffectAction, EffectResult, Envelope, PROTOCOL_NAME, PROTOCOL_VERSION,
    PipelineEvent, ProtocolError, ProviderFailure, RetryPolicy, ThinkingMark, digest, value_digest,
};

/// The detail of a failure whose answer was cut at the output limit, and of
/// the last timeout of a stage that had one (2026-11-27).
const OUTPUT_LIMIT_REACHED: &str = "output_limit_reached";

/// Whether a host relayed the core's own `pipeline_response` answer of a cut.
fn read_is_cut(read: Option<&serde_json::Value>) -> bool {
    read.is_some_and(|read| {
        read.get("schema").and_then(serde_json::Value::as_str)
            == Some(crate::provider_wire::PROVIDER_WIRE_SCHEMA_ID)
            && read.get("outcome").and_then(serde_json::Value::as_str) == Some("cut")
    })
}

/// Why a color request could not be built, as its `colors_fallback` says it:
/// `nothing_to_choose` when no law can be the main one (the description
/// states every layer's color, so nothing is recolored), otherwise `prompt`
/// with the kind of the failure as `cause` (2026-12-07). `detail` is not
/// used: a composed work saves it as its fallback, which stays `prompt`.
fn colors_prompt_failure(error: &crate::prompts::PromptError) -> serde_json::Value {
    match error {
        crate::prompts::PromptError::EmptyField { field: "colors" } => {
            json!({"failure": "nothing_to_choose"})
        }
        error => json!({"failure": "prompt", "cause": error.variant_name()}),
    }
}

fn stage1_compiler_failure_detail(compiled: &TypedDdlCompilation) -> &str {
    let kind = compiled
        .holes
        .first()
        .map(|item| item.kind.as_str())
        .or_else(|| compiled.conflicts.first().map(|item| item.kind.as_str()))
        .or_else(|| {
            compiled
                .blocking_diagnostics
                .first()
                .map(|item| item.kind.as_str())
        });
    match kind {
        Some(kind)
            if kind.len() <= 64
                && !kind.is_empty()
                && kind.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                }) =>
        {
            kind
        }
        Some(_) => "compiler_diagnostic_unclassified",
        None => "compiler_lock_unavailable",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedDefinition {
    pub qualified_name: String,
    pub version: String,
    pub digest: String,
    /// Qualified aliases that also invoke this definition; omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

/// Exact visible source and its sidecar locks; no description or hidden reasoning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisibleDocument {
    pub source: String,
    pub language: ResolvedInstructionLanguage,
    pub macro_locks: Vec<LockedDefinition>,
    /// The Saijiki edition the source is written with (SPEC §3.3). A saved document without
    /// it was written with v1; it is kept without the field so its saved bytes still verify.
    #[serde(
        default = "retired_saijiki_edition",
        skip_serializing_if = "is_retired_saijiki_edition"
    )]
    pub saijiki: String,
}

fn retired_saijiki_edition() -> String {
    SAIJIKI_V1_ASSET_ID.to_owned()
}

fn is_retired_saijiki_edition(edition: &str) -> bool {
    edition == SAIJIKI_V1_ASSET_ID
}

/// Whether a definition that does not validate would validate once migrated from v1.
fn needs_saijiki_migration(definition: &MacroDefinition) -> bool {
    serde_json::to_value(definition)
        .ok()
        .and_then(|value| migrate_macro_definition_from_saijiki_v1(&value).ok())
        .is_some_and(|migration| migration.changed)
}

impl VisibleDocument {
    /// Refuse a document of another Saijiki edition; only the current one is read.
    pub fn require_current_saijiki(&self) -> Result<(), ProtocolError> {
        match inku_ddl::saijiki_edition_status(&self.saijiki) {
            Some(inku_ddl::SaijikiEditionStatus::Current) => Ok(()),
            Some(inku_ddl::SaijikiEditionStatus::Retired) => {
                Err(ProtocolError::SaijikiMigrationRequired)
            }
            None => Err(ProtocolError::SchemaViolation),
        }
    }

    pub fn document(&self) -> Result<NormalizedDdlDocument, ProtocolError> {
        self.require_current_saijiki()?;
        let locks = self
            .macro_locks
            .iter()
            .map(|lock| {
                MacroLock::new(&lock.qualified_name, &lock.version, &lock.digest)
                    .and_then(|macro_lock| macro_lock.with_aliases(lock.aliases.iter().cloned()))
                    .map_err(|_| ProtocolError::SchemaViolation)
            })
            .collect::<Result<Vec<_>, _>>()?;
        NormalizedDdlDocument::new(&self.source, self.language, locks)
            .map_err(|_| ProtocolError::SchemaViolation)
    }

    fn from_document(document: &NormalizedDdlDocument) -> Self {
        Self {
            source: document.source().to_owned(),
            language: document.language(),
            macro_locks: document
                .macro_locks()
                .iter()
                .map(|lock| LockedDefinition {
                    qualified_name: lock.qualified_name().to_owned(),
                    version: lock.version().to_owned(),
                    digest: lock.digest().to_owned(),
                    aliases: lock.aliases().to_vec(),
                })
                .collect(),
            saijiki: SAIJIKI_ASSET_ID.to_owned(),
        }
    }

    pub fn source_digest(&self) -> String {
        // This is the compiler's exact visible-source SHA, not a new source normalization.
        use sha2::{Digest, Sha256};
        Sha256::digest(self.source.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogCandidate {
    pub prompt: DescriptionCatalogEntry,
    pub resolved: ResolvedHostOptions,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineConfig {
    /// Offer decisions made by this run; the host saves the config in the
    /// immutable history fork context, including this optional record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugin_offers: Vec<crate::plugin_offer::OfferRecord>,
    pub envelope_limits: crate::byte_envelope::EnvelopeLimits,
    pub language: ResolvedInstructionLanguage,
    pub compiler: CompilerOptions,
    pub definitions: Vec<MacroDefinition>,
    pub macro_summaries: Vec<String>,
    pub catalogs: Vec<CatalogCandidate>,
    /// Optional render seed for the description catalog choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_seed: Option<DecimalU64>,
    pub prompt_limits: PromptLimits,
    pub catalog_retry: RetryPolicy,
    pub stage1_retry: RetryPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_retry: Option<RetryPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_reader: Option<String>,
    /// Known performance conditions for independent reference strokes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_render: Option<PipelineRenderOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reposition: Option<Vec<usize>>,
    pub hole_retry: RetryPolicy,
    /// Budget for the optional sketch; the catalog budget when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch_retry: Option<RetryPolicy>,
    /// The composition step after Stage 1. Absent, a run commits Stage 1 as it
    /// printed it (runs from before the step, and hosts that do not offer it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<CompositionConfig>,
    /// Budget for the composition reading; the catalog budget when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition_retry: Option<RetryPolicy>,
    /// The laws stage after the composition (stage B-2c of the laws port): a
    /// reader chooses laws for the composed plan, and the core prints what they
    /// change in numbers before the commit. Absent, the composed document is
    /// committed as the composition printed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laws: Option<LawsConfig>,
    /// Budget for the laws; the catalog budget when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laws_retry: Option<RetryPolicy>,
    /// The color stage after the laws (2026-10-20): a reader chooses color laws
    /// for the work, and the core prints the colors they change before the
    /// commit. Absent, the document the laws left is committed as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<ColorsConfig>,
    /// Budget for the colors; the catalog budget when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors_retry: Option<RetryPolicy>,
    /// The image stages (the image tab, 2026-10-24). Present, a host may
    /// start a work from an image; absent, such a run is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageConfig>,
    /// Budget for writing and reviewing a DDL from an image, or from a
    /// description that is read and drawn; Stage 1's budget when absent.
    /// Choosing the catalog from the image takes the catalog budget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_retry: Option<RetryPolicy>,
    /// The read-and-draw route (2026-10-25). Present, a host may draw a
    /// description by reading it and writing its DDL; absent, such a run is
    /// refused. The reading takes the sketch's budget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_ddl: Option<DescriptionDdlConfig>,
}

/// How a run writes a DDL from an image (2026-10-24).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageConfig {
    /// Show the written DDL's drawing beside the image and ask once more.
    pub review: bool,
}

/// How a run reads a description and writes its DDL (2026-10-25).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescriptionDdlConfig {
    // Absence runs like numbers but carries no historical position notation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementMode>,
    /// Show the written DDL's drawing to the model and ask once more. A host
    /// sets it when the model that writes reads images.
    pub review: bool,
    /// Choose a composed work's colors before its commit (2026-10-26), when
    /// the run has the color stage. A host sets it to draw with them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colors: bool,
    /// The kotei reader (2026-12-06): the writer's rule 9 names three words
    /// of the aspect tool and a section says what they mean. A host sets it
    /// only when the author chose it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kotei: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementMode {
    Numbers,
    Words,
}

/// The image a work is written from: the image the host sends, by
/// reference, and the size of the image it was made from, whose ratio the
/// DDL declares. The core never holds the image itself.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageInput {
    pub sent: PromptImage,
    pub original_width: u32,
    pub original_height: u32,
}

/// The record of a work written from an image, which a host keeps with the
/// work: what was sent and how the run went. It holds no image and no SVG.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageDdlRecord {
    pub image: ImageInput,
    /// The ratio the DDL declares, and the registered paper nearest it.
    pub declared_ratio: inku_score::CanvasRatio,
    pub nearest_format_id: String,
    /// Each answer the run read, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rounds: Vec<WrittenDdlRound>,
    /// The DDL shown beside the image, kept so that it can be compared with
    /// the one the review left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_review: Option<String>,
    /// The drawing of that DDL the host showed beside the image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<PromptImage>,
    /// Lines left out because each alone stopped the whole work.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<String>,
    /// The requests the run went on without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<WrittenDdlStop>,
}

/// One answer of a run that writes its DDL directly, from an image or from a
/// description: its stage, the request it answered, whether that request gave
/// the compiler's findings back, what its compile found, and the figures the
/// answer says it drew (a description's answers name them).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrittenDdlRound {
    pub stage: LlmStage,
    pub prompt_id: String,
    pub prompt_digest: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_again: bool,
    /// The lines the compile did not draw as written.
    pub problems: usize,
    /// The instructions the Score draws.
    pub instructions: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<DrawnFigure>,
}

/// Counts for a drawable first answer, only while its retry is pending.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WrittenCounts {
    pub problems: usize,
    pub instructions: usize,
}

/// A writing or review request whose answer was not used, while the run
/// went on with the DDL it had (I-797, 2026-12-26): its stage, whether it gave
/// the compiler's findings back, and why. The reason is the provider's
/// failure, a more specific detail, `undrawable` for an answer that drew
/// nothing, `more_problems` for a worse retry, `over_limit` for a review
/// that loses more sentences to the limits, or `undrawn` or `prompt` for a
/// review that could not be requested.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrittenDdlStop {
    pub stage: LlmStage,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_again: bool,
    pub reason: String,
}

/// How a description run draws (2026-10-25).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionRoute {
    /// Through Stage 1 and the stages after it.
    #[default]
    Stages,
    /// Read the description and write its DDL from that reading (read and
    /// draw): no work plan, composition, laws or colors.
    ReadAndDraw,
}

impl DescriptionRoute {
    fn is_stages(&self) -> bool {
        matches!(self, Self::Stages)
    }
}

/// What the reading did for a read-and-draw run. The run's sketch request
/// chooses it: on asks for a reading, off writes from the description alone,
/// and a supplied text is the author's reading.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingState {
    /// No reading: the writing request reads the description alone.
    Off,
    /// The reading is waiting to be asked for.
    Pending,
    /// The reader read the description.
    Read,
    /// The author's reading was used without a request.
    Supplied,
    /// The reading failed; the writing request read the description alone.
    Fallback,
}

/// The record of a read-and-draw run, which a host keeps with the work: the
/// description and its labels, the reading and what its check dropped, and
/// how the writing went. It holds no image and no SVG.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescriptionDdlRecord {
    /// The description as every request reads it, its labels cut.
    pub description: String,
    /// The source labels cut from it, which only the reader reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_labels: Vec<String>,
    pub reading_state: ReadingState,
    /// The reading the writing request read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<DescriptionReading>,
    /// The reading as the author sees and edits it; given back as a supplied
    /// sketch, it is the next run's reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading_text: Option<String>,
    /// The reader's items whose quote neither the description nor a label
    /// holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped_items: Vec<ReadingItem>,
    /// The viewpoint's quotes emptied for the same reason, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dropped_quotes: BTreeMap<String, String>,
    /// Each writing or review answer the run read, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rounds: Vec<WrittenDdlRound>,
    /// The DDL whose drawing the model saw, kept so that it can be compared
    /// with the one the review left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_review: Option<String>,
    /// The drawing of that DDL the host showed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<PromptImage>,
    /// Lines left out because each alone stopped the whole work.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<String>,
    /// The requests the run went on without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<WrittenDdlStop>,
    /// The composition and laws, when the run decides them (2026-10-26).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<DescriptionCompositionRecord>,
}

/// What became of a read-and-draw run's composition and laws.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositionState {
    /// The composition is waiting to be asked for.
    Pending,
    /// The composer's answer is the run's composition.
    Used,
    /// No answer was accepted: the DDL is written as without a composition.
    Fallback,
}

/// One answer of the composition stage: the request it answered, whether that
/// request gave the tool's check back, and what the check found.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionRound {
    pub prompt_id: String,
    pub prompt_digest: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_again: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<crate::description_composition::CompositionProblem>,
}

/// The measure of a composed DDL after a writing or review answer: each law
/// and thing as written, what the fit did, whether the fit was kept (it is
/// kept when it compiles with no more problems) and the measure the run was
/// left with after the fit and the cards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionMeasures {
    pub stage: LlmStage,
    pub written: Vec<crate::description_laws::LawMeasure>,
    pub fit: Vec<crate::description_laws::LawMeasure>,
    pub fit_kept: bool,
    pub after: Vec<crate::description_laws::LawMeasure>,
}

/// The record of a read-and-draw run's composition and laws (2026-10-26):
/// what the composer answered and the targets the drawer was given, how the
/// DDL measured and was fitted, the cards the tool built, and each sentence's
/// thing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescriptionCompositionRecord {
    pub state: CompositionState,
    /// The author's requested composition form, when specified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_form: Option<String>,
    /// The author's requested main law, when specified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_main_law: Option<String>,
    /// The author's fixed thesis, when specified (step 4, 2026-11-14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_thesis: Option<String>,
    /// The composer's own thesis when it differed from the fixed one; the
    /// tool kept the fixed one in the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered_thesis: Option<String>,
    /// Why the run wrote without its composition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<crate::description_composition::CompositionAnswer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rounds: Vec<CompositionRound>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<CompositionMeasures>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<crate::description_laws::CardRecord>,
    /// Each sentence of every writing and review answer, with its thing: what
    /// a sentence a document keeps draws.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<crate::description_laws::ThingSentence>,
    /// The sentences of the DDL whose drawing the model saw, with their
    /// things, as the tool fitted them and built its cards.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drawn: Vec<crate::description_laws::ThingSentence>,
    /// Each sentence's thing in the committed DDL, after its ratio sentence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<u64>,
    /// The colors chosen before the commit, when the run chose them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<DescriptionColorsRecord>,
}

/// What the colors did to a composed read-and-draw work (2026-10-26): the
/// laws they chose and the lines they wrote, or why the work was committed
/// without them.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescriptionColorsRecord {
    /// `used`, or `fallback` when the work was committed without its colors.
    pub state: CompositionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_law: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub laws: Vec<String>,
    /// The ground the colors chose, when they changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<inku_score::Color>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<crate::description_colors::ColorsChange>,
}

/// How a run chooses its colors: present, the run asks `choose_colors` once
/// the laws are printed. The render seed is the one the host draws the work
/// with, so that the stage's estimate of the drawing places a scatter's marks
/// where the picture will.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_seed: Option<DecimalU64>,
}

/// Why a document is committed: the reason its commit carries to the host and
/// to the steps after it. The wire strings are the names in snake case.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitReason {
    /// The Stage 1 result of a run through the stages.
    Stage1Generated,
    /// The Stage 1 result a retry budget left with residual execution.
    Stage1ResidualExecution,
    /// The DDL written from an image.
    ImageDdl,
    /// The DDL read and drawn from a description.
    DescriptionDdl,
    /// A DDL the author wrote.
    DirectDdl,
    /// A completion patch the author approved.
    UserApprovedPatch,
    /// A DDL the author changed on a committed work.
    UserDdlMutation,
    /// Position words placed on a committed DDL.
    WordsPlaced,
}

/// A document waiting for its colors: the plan it was printed from, the
/// document (committed as it is when the colors fail), the reason its commit
/// carries and what the laws handed on.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingColors {
    pub printed: PrintedPlan,
    pub document: VisibleDocument,
    pub reason: CommitReason,
    #[serde(default)]
    pub handoff: LawsHandoff,
}

/// How a run composes its Stage 1 plan: the layers whose place the description
/// does not state are placed on ranges of the thirds grid, from a reading of the
/// description or, without one, from the author's defaults.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionConfig {
    /// Send the composition reading. When false (an on-device model), the default
    /// reading places the layers without a request.
    pub read: bool,
}

/// A settled Stage 1 result waiting for its composition reading: the plan, the
/// document as Stage 1 printed it (committed when the plan cannot be composed),
/// and the reason its commit carries.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingComposition {
    pub plan: WorkPlan,
    pub document: VisibleDocument,
    pub reason: CommitReason,
}

/// How a run applies laws to its composed plan: present, the run asks
/// `choose_laws` once the composition is printed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawsConfig {}

/// A composed document waiting for its laws: the composed plan it was printed
/// from, the document (committed as it is when the laws fail) and the reason
/// its commit carries.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingLaws {
    pub composed: ComposedPlan,
    pub document: VisibleDocument,
    pub reason: CommitReason,
    /// The reasons the stage refused the run's answers with, in order, which a
    /// request from the third on lists after the latest (2026-10-21).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<laws::RefusedReason>,
    /// The layers the run's refused answers named with the description's own
    /// words, whose count the later answers keep (2026-10-21).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub counted: BTreeSet<usize>,
}

/// Whether a description run sketches before Stage 1. The sketch only
/// supplements place and light beside the description; it runs only when the
/// author asks for it, never waits for approval, and never stops a run.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum SketchRequest {
    /// No sketch (the default).
    #[default]
    Off,
    /// The author asked to draw with a sketch.
    On,
    /// A sketch the author edited, or a saved one being replayed. No request is made.
    Supplied { text: String },
}

impl SketchRequest {
    fn is_off(&self) -> bool {
        matches!(self, Self::Off)
    }
}

/// Whether a read-and-draw run decides its composition and laws before it
/// draws (2026-10-26): the author's choice, as the sketch is.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum CompositionRequest {
    /// The DDL is written from the description and its reading (the default).
    #[default]
    Off,
    /// A composer decides the composition and laws first, and the drawer
    /// draws by them.
    On {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        form: Option<String>,
        /// The main law the author chose (any law but B21).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main_law: Option<String>,
        /// The thesis the author fixed (1 to 400 characters, trimmed); it
        /// takes neither a form nor a main law with it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thesis: Option<String>,
    },
}

/// The longest thesis the author may fix, in characters.
pub const MAX_THESIS_CHARS: usize = 400;

impl CompositionRequest {
    fn is_off(&self) -> bool {
        matches!(self, Self::Off)
    }
}

/// What the sketch did for this run.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SketchState {
    /// The request is waiting to be made before Stage 1.
    Pending,
    /// The sketcher supplemented place or light.
    Supplemented,
    /// The sketcher found nothing to supplement.
    NotNeeded,
    /// The sketch request failed; Stage 1 read the description alone.
    Fallback,
    /// The author's or a saved sketch was used without a request.
    Supplied,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SketchRecord {
    pub state: SketchState,
    pub text: Option<String>,
}

impl SketchRecord {
    fn from_request(request: SketchRequest) -> Option<Self> {
        match request {
            SketchRequest::Off => None,
            SketchRequest::On => Some(Self {
                state: SketchState::Pending,
                text: None,
            }),
            SketchRequest::Supplied { text } => {
                let text = text.trim().to_owned();
                (!text.is_empty()).then_some(Self {
                    state: SketchState::Supplied,
                    text: Some(text),
                })
            }
        }
    }

    /// The text Stage 1 reads beside the description.
    fn stage1_text(&self) -> Option<&str> {
        match self.state {
            SketchState::Supplemented | SketchState::Supplied => self.text.as_deref(),
            _ => None,
        }
    }
}

/// What the automatic title did for this run (2026-11-28).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkTitleState {
    /// The request is waiting to be made before the drawing.
    Pending,
    /// The answer gave a title.
    Generated,
    /// The request failed or its answer gave no usable title; the work has
    /// no title.
    Fallback,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkTitleRecord {
    pub state: WorkTitleState,
    pub text: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "tag", rename_all = "snake_case", deny_unknown_fields)]
pub enum AuthoringInput {
    DirectDdl {
        source: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        allow_placement: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        migration_placement: Option<MigrationPlacement>,
        /// The record of the ranges completions wrote, kept with the work this
        /// DDL comes from (A3). A text alone, or a work without completions,
        /// has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        completion_ranges: Option<CompletionRangeRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placement_record: Option<serde_json::Value>,
        /// The record of the layers the laws placed, kept with the work this
        /// DDL comes from (2026-10-20). A text alone, or a work without laws,
        /// has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        laws_layers: Option<LawsLayerRecord>,
        /// What the laws of the work this DDL comes from were applied to
        /// (2026-10-20), kept with the work beside the record and given back
        /// unchanged with the snapshot.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        laws_basis: Option<LawsBasis>,
        /// A new work's DDL: the host asks that the paper's ratio be declared
        /// first unless the DDL declares one (DDL 26). A DDL from a saved work
        /// is drawn as written.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        declare_canvas: bool,
    },
    Description {
        description: String,
        auto_catalog: bool,
        #[serde(default, skip_serializing_if = "SketchRequest::is_off")]
        sketch: SketchRequest,
        /// Through the stages, or read and drawn (2026-10-25).
        #[serde(default, skip_serializing_if = "DescriptionRoute::is_stages")]
        route: DescriptionRoute,
        /// The source labels cut from the description, which only the reading
        /// of a read-and-draw run reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        source_labels: Vec<String>,
        /// Whether a read-and-draw run decides its composition and laws first
        /// (2026-10-26).
        #[serde(default, skip_serializing_if = "CompositionRequest::is_off")]
        composition: CompositionRequest,
        /// Whether the run names the work from its description first
        /// (2026-11-28): the author's setting, off by default.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        auto_title: bool,
    },
    /// A work written from an image (2026-10-24): a Vision model writes the
    /// DDL, which is committed as a DDL edit. The catalog is chosen from the
    /// image when `auto_catalog` is set.
    Image {
        image: ImageInput,
        auto_catalog: bool,
    },
}

/// Strict pipeline wire shape for render canvas dimensions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineRenderCanvas {
    pub width: f64,
    pub height: f64,
}

/// Strict I-523 render options. Seeds remain canonical unsigned decimal strings on the wire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineRenderOptions {
    pub resolved_color_map: BTreeMap<String, String>,
    pub catalog_id: Option<String>,
    pub canvas: PipelineRenderCanvas,
    pub canvas_aspect_id: String,
    pub svg_profile: inku_render::types::SvgProfile,
    pub render_seed: Option<DecimalU64>,
    pub composition_seed: Option<DecimalU64>,
    pub wild: bool,
    pub error_policy: inku_score::ScoreErrorPolicy,
}

impl From<PipelineRenderOptions> for inku_render::types::RenderOptions {
    fn from(value: PipelineRenderOptions) -> Self {
        Self {
            resolved_color_map: value.resolved_color_map,
            catalog_id: value.catalog_id,
            canvas: inku_render::types::CanvasSize::new(value.canvas.width, value.canvas.height),
            canvas_aspect_id: value.canvas_aspect_id,
            svg_profile: value.svg_profile,
            render_seed: value.render_seed.map(|seed| i128::from(seed.get())),
            composition_seed: value.composition_seed.map(|seed| i128::from(seed.get())),
            wild: value.wild,
            error_policy: value.error_policy,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "tag", rename_all = "snake_case", deny_unknown_fields)]
pub enum PipelineInput {
    Start {
        variation_id: String,
        authoring_nonce: String,
        config: Box<PipelineConfig>,
        authority: VariationAuthorityState,
        authoring: AuthoringInput,
    },
    EffectResult {
        result: EffectResult,
    },
    CommitUserDdl {
        expected_revision: DecimalU64,
        source: String,
    },
    GenerateFromDescription {
        expected_revision: DecimalU64,
        description: String,
        auto_catalog: bool,
        #[serde(default, skip_serializing_if = "SketchRequest::is_off")]
        sketch: SketchRequest,
        #[serde(default, skip_serializing_if = "DescriptionRoute::is_stages")]
        route: DescriptionRoute,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        source_labels: Vec<String>,
        #[serde(default, skip_serializing_if = "CompositionRequest::is_off")]
        composition: CompositionRequest,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        auto_title: bool,
    },
    CompleteHoles {
        expected_revision: DecimalU64,
        hole_ids: Vec<String>,
    },
    ApprovePatch {
        expected_revision: DecimalU64,
        proposal_digest: String,
    },
    DeclinePatch {
        proposal_digest: String,
    },
    Render {
        options: PipelineRenderOptions,
        clip: crate::core_boundary::SerializableClipPolicy,
    },
    Cancel,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnreadWordsNotKept {
    pub hole_id: String,
    pub words: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "tag", rename_all = "snake_case", deny_unknown_fields)]
pub enum PipelinePhase {
    AuthoringStarted,
    AwaitingLlm {
        stage: LlmStage,
        description: Option<String>,
        hole_ids: Vec<String>,
        elapsed_ms: DecimalU64,
    },
    AwaitingVisibleDdlCommit {
        document: VisibleDocument,
        authority: AuthorityTransitionProposal,
        reason: CommitReason,
        /// Only additions awaiting acknowledgment. Older hosts sent the full record.
        #[serde(
            default,
            rename = "approved_ranges",
            alias = "completion_ranges",
            skip_serializing_if = "Option::is_none"
        )]
        completion_ranges: Option<CompletionRangeRecord>,
    },
    AwaitingPatchApproval {
        patch: HolePatchResponse,
        candidate: VisibleDocument,
        proposal_digest: String,
        base_revision: DecimalU64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unread_words_not_kept: Vec<UnreadWordsNotKept>,
    },
    /// The host is drawing the written DDL to show beside the image
    /// (`draw_image_review`).
    AwaitingImageReviewDrawing,
    ScoreReady,
    Completed,
    NeedsUserEdit {
        reason: String,
    },
    Failed {
        reason: String,
    },
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineSnapshot {
    pub protocol: String,
    pub version: String,
    pub execution_id: String,
    pub variation_id: String,
    pub sequence: DecimalU64,
    pub event_sequence: DecimalU64,
    pub action_ordinal: DecimalU64,
    pub authority: VariationAuthorityState,
    pub config: PipelineConfig,
    pub document: Option<VisibleDocument>,
    pub phase: PipelinePhase,
    pub action: Option<EffectAction>,
    pub delivery: Option<CompiledDelivery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_completion_check: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<SketchRecord>,
    /// The automatic title of this run, when the author asked for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<WorkTitleRecord>,
    /// A compiled Stage 1 candidate kept while the reader is asked once about
    /// its layers drawn only in the colour the canvas shows under them. It is
    /// committed when that request fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage1_fallback: Option<VisibleDocument>,
    /// The plan of the kept candidate, composed when the candidate is committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage1_fallback_plan: Option<WorkPlan>,
    /// A settled Stage 1 result waiting for its composition reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<PendingComposition>,
    /// A composed document waiting for its laws.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laws: Option<PendingLaws>,
    /// A document waiting for its colors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<PendingColors>,
    /// Older snapshots may carry this until their next commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_ranges: Option<CompletionRangeRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_record: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_placement: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_placement: Option<MigrationPlacement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) placing: Option<placer::Pending>,
    /// The record of the layers the laws stage placed in this work's DDL
    /// (2026-10-20): a host keeps it with each saved work, brings it back with
    /// a direct DDL from that work, and gives it to "change the layout".
    /// Absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laws_layers: Option<LawsLayerRecord>,
    /// What this work's laws were applied to (2026-10-20): made when the laws
    /// stage applies its laws, its digest filled when the run commits, and
    /// given back as it came by a direct DDL run. A host keeps it with each
    /// saved work beside the layers record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laws_basis: Option<LawsBasis>,
    /// The mark of a run of the laws stage from a saved work, removed with the
    /// AI refinement (2026-11-13). The last snapshot of such a run still holds
    /// it, so a stored snapshot is read with it and gives it back byte for
    /// byte, which keeps its digest; no run writes it any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laws_move: Option<Box<serde_json::value::RawValue>>,
    /// The record of a work written from an image (2026-10-24): made when the
    /// run starts and kept after it commits, for the host to save with the
    /// work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_ddl: Option<ImageDdlRecord>,
    /// A drawable DDL of an image or read-and-draw run kept while a later
    /// request is out: it is used when that request fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_fallback: Option<VisibleDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_counts: Option<WrittenCounts>,
    /// The record of a read-and-draw run (2026-10-25): made when the run
    /// starts and kept after it commits, for the host to save with the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_ddl: Option<DescriptionDdlRecord>,
    /// Anchored light/color reading and the catalog choice for this execution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_reading: Option<crate::catalog_reading::CatalogReadingRecord>,
    /// Completed steps of this run, without prompts, prose, or usage counters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run_finished: Vec<RunFinished>,
    /// The identities of `config.definitions`, made once per step by `advance`
    /// (never serialized, never cloned, empty in every snapshot it returns).
    #[serde(skip)]
    identities: IdentityTable,
    pub snapshot_digest: String,
}

/// What `MacroDefinition::identity` answers for one definition.
type DefinitionIdentity =
    Result<inku_ddl::MacroDefinitionIdentity, inku_ddl::MacroDefinitionValidation>;

/// The identity of every definition, in the definitions' order, failures kept.
/// It is filled on first use and only inside one `advance` step; a clone starts
/// empty so a changed `definitions` list never meets an old table.
#[derive(Default)]
struct IdentityTable(std::sync::OnceLock<Vec<DefinitionIdentity>>);

impl IdentityTable {
    fn of(&self, definitions: &[MacroDefinition]) -> &[DefinitionIdentity] {
        self.0
            .get_or_init(|| definitions.iter().map(MacroDefinition::identity).collect())
    }
}

impl Clone for IdentityTable {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for IdentityTable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("IdentityTable")
    }
}

/// One completed step retained in the sealed snapshot for progress displays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunFinished {
    pub action: String,
    pub outcome: String,
    pub facts: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunProgress {
    pub current: Option<RunCurrent>,
    pub finished: Vec<RunFinished>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunCurrent {
    pub kind: &'static str,
    pub action: String,
}

/// The provider attempt a host is running, for showing retry progress.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProviderAttempt {
    /// The effect tag, such as `generate_normalized_ddl` for Stage 1.
    pub action: &'static str,
    /// One-based number of the running attempt.
    pub attempt: u32,
    /// The most attempts the stage's retry policy allows.
    pub max_attempts: u32,
    /// The wait before the attempt starts.
    pub delay_ms: DecimalU64,
    /// The time the attempt may take, already capped by the stage's total budget.
    pub timeout_ms: DecimalU64,
    /// Whether this attempt asks the completion once more because the check
    /// refused a proposal, rather than retrying after a failure (A1, 2026-10-06).
    /// Present only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_again: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepOutput {
    pub snapshot: PipelineSnapshot,
    pub events: Vec<PipelineEvent>,
    pub rendered: Option<inku_render::types::RenderOutput>,
}

impl PipelineSnapshot {
    /// Read progress only from this validated, sealed snapshot.
    pub fn run_progress(&self) -> Result<RunProgress, ProtocolError> {
        self.validate()?;
        Ok(self.sealed_run_progress())
    }

    /// Progress of a snapshot `advance` has just sealed, without reading it
    /// back: a step reports it with its output (I-732, 2026-11-07).
    pub(crate) fn sealed_run_progress(&self) -> RunProgress {
        let current = match (&self.phase, &self.action) {
            (PipelinePhase::AwaitingLlm { stage, .. }, Some(action))
                if action.tag == stage.action_name() =>
            {
                Some(RunCurrent {
                    kind: "provider",
                    action: action.tag.clone(),
                })
            }
            (
                PipelinePhase::AwaitingImageReviewDrawing
                | PipelinePhase::AwaitingVisibleDdlCommit { .. },
                Some(action),
            ) => Some(RunCurrent {
                kind: "local",
                action: action.tag.clone(),
            }),
            _ => None,
        };
        RunProgress {
            current,
            finished: self.run_finished.clone(),
        }
    }

    fn record_progress(&mut self, previous: Option<(LlmStage, u32)>, events: &[PipelineEvent]) {
        let has = |tag: &str| events.iter().any(|event| event.tag == tag);
        if (has("description_review_skipped")
            || has("image_review_skipped")
            || has("description_review_fallback")
            || has("image_review_fallback"))
            && let Some(written) = self.run_finished.iter_mut().rev().find(|entry| {
                matches!(
                    entry.action.as_str(),
                    "write_description_ddl" | "write_image_ddl"
                )
            })
        {
            written.facts.insert("review_skipped".into(), json!(true));
        }
        let Some((stage, attempt)) = previous else {
            return;
        };
        if matches!(&self.phase, PipelinePhase::AwaitingLlm { stage: next, .. } if *next == stage) {
            return;
        }
        if matches!(
            self.phase,
            PipelinePhase::Failed { .. } | PipelinePhase::Cancelled
        ) {
            return;
        }
        if matches!(
            stage,
            LlmStage::ReviewDescriptionDdl | LlmStage::ReviewImageDdl
        ) && (has("description_review_fallback") || has("image_review_fallback"))
        {
            return;
        }
        if matches!(self.phase, PipelinePhase::NeedsUserEdit { .. })
            && !has("visible_patch_proposed")
        {
            return;
        }
        let fallback = match stage {
            LlmStage::SelectDescriptionCatalog | LlmStage::SelectImageCatalog => {
                has("catalog_fallback")
            }
            LlmStage::GenerateSketch => events
                .iter()
                .any(|event| event.tag == "sketch_ready" && event.payload["state"] == "fallback"),
            LlmStage::ReadDescription => has("description_reading_fallback"),
            LlmStage::ComposeDescription => has("description_composition_fallback"),
            LlmStage::ReadComposition => has("composition_fallback"),
            LlmStage::ChooseLaws => has("laws_fallback"),
            LlmStage::ChooseColors => has("colors_fallback"),
            LlmStage::GenerateNormalizedDdl => has("stage1_fallback"),
            _ => false,
        };
        let outcome = if fallback {
            "fallback"
        } else if attempt > 1 {
            "retried"
        } else {
            "ready"
        };
        let mut facts = BTreeMap::new();
        match stage {
            LlmStage::SelectDescriptionCatalog | LlmStage::SelectImageCatalog => {
                facts.insert(
                    "catalog_id".into(),
                    json!(self.config.compiler.host.resolved_catalog_id()),
                );
            }
            LlmStage::ReadDescription => {
                if let Some(record) = &self.description_ddl {
                    facts.insert("dropped_items".into(), json!(record.dropped_items.len()));
                }
            }
            LlmStage::ComposeDescription => {
                if let Some(event) = events
                    .iter()
                    .find(|event| event.tag == "description_composition_ready")
                {
                    for key in ["things", "main_law"] {
                        if let Some(value) = event.payload.get(key) {
                            facts.insert(key.into(), value.clone());
                        }
                    }
                    if let Some(laws) = event.payload["laws"].as_array() {
                        facts.insert("laws".into(), json!(laws.len()));
                    }
                }
            }
            LlmStage::ChooseColors | LlmStage::ChooseLaws => {
                let tag = if stage == LlmStage::ChooseColors {
                    "colors_chosen"
                } else {
                    "laws_chosen"
                };
                if let Some(value) = events
                    .iter()
                    .find(|event| event.tag == tag)
                    .and_then(|event| event.payload.get("main_law"))
                    .filter(|value| value.is_string())
                {
                    facts.insert("main_law".into(), value.clone());
                }
            }
            LlmStage::WriteDescriptionDdl | LlmStage::WriteImageDdl
                if !matches!(
                    self.phase,
                    PipelinePhase::AwaitingImageReviewDrawing
                        | PipelinePhase::AwaitingLlm {
                            stage: LlmStage::ReviewDescriptionDdl | LlmStage::ReviewImageDdl,
                            ..
                        }
                ) =>
            {
                facts.insert("review_skipped".into(), json!(true));
            }
            _ => {}
        }
        self.run_finished.push(RunFinished {
            action: stage.action_name().into(),
            outcome: outcome.into(),
            facts,
        });
    }
    pub(crate) fn seal(&mut self) -> Result<(), ProtocolError> {
        self.snapshot_digest.clear();
        self.snapshot_digest = value_digest("inku.pipeline-snapshot.v1", self)?;
        Ok(())
    }

    fn validate(&self) -> Result<(), ProtocolError> {
        self.validate_using(&IdentityTable::default())
    }

    /// [`Self::validate`] with the identities of this step's table, which a
    /// step later reuses for its documents.
    fn validate_using(&self, identities: &IdentityTable) -> Result<(), ProtocolError> {
        if self.protocol != PROTOCOL_NAME || self.version != PROTOCOL_VERSION {
            return Err(ProtocolError::ProtocolMismatch);
        }
        // `snapshot_digest` is the final, always-present field of the derived
        // serializer. Replace only its serialized value, preserving field order
        // and every other byte produced by that serializer.
        let mut bytes = serde_json::to_vec(self).map_err(|_| ProtocolError::SchemaViolation)?;
        let encoded_digest = serde_json::to_vec(&self.snapshot_digest)
            .map_err(|_| ProtocolError::SchemaViolation)?;
        let mut suffix = b",\"snapshot_digest\":".to_vec();
        suffix.extend_from_slice(&encoded_digest);
        suffix.push(b'}');
        if !bytes.ends_with(&suffix) {
            return Err(ProtocolError::SchemaViolation);
        }
        bytes.truncate(bytes.len() - encoded_digest.len() - 1);
        bytes.extend_from_slice(b"\"\"}");
        if digest("inku.pipeline-snapshot.v1", &[&bytes]) != self.snapshot_digest {
            return Err(ProtocolError::StaleResult);
        }
        // A saved document of a retired edition is migrated by its host before anything else.
        let phase_document = match &self.phase {
            PipelinePhase::AwaitingVisibleDdlCommit { document, .. } => Some(document),
            PipelinePhase::AwaitingPatchApproval { candidate, .. } => Some(candidate),
            _ => None,
        };
        for document in [
            self.document.as_ref(),
            self.stage1_fallback.as_ref(),
            self.composition.as_ref().map(|pending| &pending.document),
            self.laws.as_ref().map(|pending| &pending.document),
            self.colors.as_ref().map(|pending| &pending.document),
            self.image_fallback.as_ref(),
            phase_document,
        ]
        .into_iter()
        .flatten()
        {
            document.require_current_saijiki()?;
        }
        self.config.validate_with(identities)?;
        if self.stage1_fallback_plan.is_some() && self.stage1_fallback.is_none() {
            return Err(ProtocolError::InvalidState);
        }
        if let Some(pending) = &self.composition {
            pending.document.document()?;
            if !matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::ReadComposition,
                    ..
                }
            ) {
                return Err(ProtocolError::InvalidState);
            }
        }
        if let Some(pending) = &self.laws {
            pending.document.document()?;
            if !matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::ChooseLaws,
                    ..
                }
            ) {
                return Err(ProtocolError::InvalidState);
            }
        }
        if let Some(pending) = &self.colors {
            pending.document.document()?;
            if !matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::ChooseColors,
                    ..
                }
            ) {
                return Err(ProtocolError::InvalidState);
            }
            // A description run asks for the colors of its composed work only.
            if self.description_ddl.is_some() && self.composed().is_none() {
                return Err(ProtocolError::InvalidState);
            }
        }
        if let Some(fallback) = &self.stage1_fallback {
            fallback.document()?;
            if !matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::GenerateNormalizedDdl,
                    ..
                }
            ) {
                return Err(ProtocolError::InvalidState);
            }
        }
        if let Some(fallback) = &self.image_fallback {
            fallback.document()?;
            if !matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::WriteImageDdl
                        | LlmStage::ReviewImageDdl
                        | LlmStage::WriteDescriptionDdl
                        | LlmStage::ReviewDescriptionDdl,
                    ..
                } | PipelinePhase::AwaitingImageReviewDrawing
            ) {
                return Err(ProtocolError::InvalidState);
            }
        }
        // Every image stage reads the run's image record, and every
        // description stage the run's description record; a run has one.
        if self.image_ddl.is_some() && self.description_ddl.is_some() {
            return Err(ProtocolError::InvalidState);
        }
        if self.image_ddl.is_none()
            && matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::SelectImageCatalog
                        | LlmStage::WriteImageDdl
                        | LlmStage::ReviewImageDdl,
                    ..
                }
            )
        {
            return Err(ProtocolError::InvalidState);
        }
        if self.description_ddl.is_none()
            && matches!(
                self.phase,
                PipelinePhase::AwaitingLlm {
                    stage: LlmStage::ReadDescription
                        | LlmStage::ComposeDescription
                        | LlmStage::WriteDescriptionDdl
                        | LlmStage::ReviewDescriptionDdl,
                    ..
                }
            )
        {
            return Err(ProtocolError::InvalidState);
        }
        // Only a run that decides its composition asks for one.
        if matches!(
            self.phase,
            PipelinePhase::AwaitingLlm {
                stage: LlmStage::ComposeDescription,
                ..
            }
        ) && self
            .description_ddl
            .as_ref()
            .and_then(|record| record.composition.as_ref())
            .is_none_or(|composition| composition.state != CompositionState::Pending)
        {
            return Err(ProtocolError::InvalidState);
        }
        if matches!(self.phase, PipelinePhase::AwaitingImageReviewDrawing)
            && self.image_ddl.is_none()
            && self.description_ddl.is_none()
        {
            return Err(ProtocolError::InvalidState);
        }
        if let Some(delivery) = &self.delivery {
            delivery
                .validate()
                .map_err(|_| ProtocolError::SemanticViolation)?;
            if delivery.compiler_options != self.config.compiler
                || self
                    .document
                    .as_ref()
                    .map(VisibleDocument::source_digest)
                    .as_deref()
                    != Some(delivery.source_digest.as_str())
                || !matches!(
                    self.phase,
                    PipelinePhase::AwaitingLlm {
                        stage: LlmStage::CompleteVisibleDdlHoles | LlmStage::PlaceWords,
                        ..
                    } | PipelinePhase::AwaitingVisibleDdlCommit { .. }
                        | PipelinePhase::AwaitingPatchApproval { .. }
                        | PipelinePhase::ScoreReady
                        | PipelinePhase::Completed
                        | PipelinePhase::NeedsUserEdit { .. }
                        | PipelinePhase::Failed { .. }
                )
            {
                return Err(ProtocolError::StaleResult);
            }
        }
        if matches!(
            self.phase,
            PipelinePhase::ScoreReady | PipelinePhase::Completed
        ) && self
            .delivery
            .as_ref()
            .is_none_or(|delivery| delivery.score.is_none())
        {
            return Err(ProtocolError::InvalidState);
        }
        match (&self.phase, &self.action) {
            (PipelinePhase::AwaitingLlm { stage, .. }, Some(action))
                if action.tag == stage.action_name()
                    && action.identity.attempt > 0
                    && action.identity.attempt <= self.retry_policy(*stage).max_attempts => {}
            (
                PipelinePhase::AwaitingVisibleDdlCommit {
                    authority,
                    document,
                    ..
                },
                Some(action),
            ) if action.tag == "commit_visible_normalized_ddl"
                && action.identity.attempt == 1
                && authority.expected_revision == self.authority.revision()
                && action
                    .payload
                    .get("ddl_digest")
                    .and_then(serde_json::Value::as_str)
                    == Some(document.source_digest().as_str()) => {}
            (PipelinePhase::AwaitingImageReviewDrawing, Some(action))
                if action.tag == written::DRAW_IMAGE_REVIEW && action.identity.attempt == 1 => {}
            (
                PipelinePhase::AwaitingLlm { .. }
                | PipelinePhase::AwaitingVisibleDdlCommit { .. }
                | PipelinePhase::AwaitingImageReviewDrawing,
                _,
            ) => return Err(ProtocolError::InvalidState),
            (_, None) => {}
            (_, Some(_)) => return Err(ProtocolError::InvalidState),
        }
        // Reduced thinking marks only a later attempt of a provider request.
        if let Some(action) = &self.action
            && action.thinking.is_some()
            && !(matches!(self.phase, PipelinePhase::AwaitingLlm { .. })
                && action.identity.attempt >= 2)
        {
            return Err(ProtocolError::InvalidState);
        }
        if let Some(action) = &self.action {
            let request_digest = value_digest("inku.pipeline-request.v1", &action.payload)?;
            let ordinal = self.action_ordinal.get().to_string();
            let action_id = digest(
                "inku.pipeline-action.v1",
                &[
                    self.execution_id.as_bytes(),
                    action.tag.as_bytes(),
                    ordinal.as_bytes(),
                    request_digest.as_bytes(),
                ],
            );
            if action.version != 1
                || action.identity.request_digest != request_digest
                || action.identity.action_id != action_id
            {
                return Err(ProtocolError::StaleResult);
            }
        }
        Ok(())
    }

    fn event(
        &mut self,
        events: &mut Vec<PipelineEvent>,
        tag: &str,
        payload: serde_json::Value,
    ) -> Result<(), ProtocolError> {
        self.event_sequence = self.event_sequence.checked_next()?;
        events.push(PipelineEvent {
            tag: tag.into(),
            version: 1,
            sequence: self.event_sequence,
            payload,
        });
        Ok(())
    }

    fn revision(&self, expected: DecimalU64) -> Result<(), ProtocolError> {
        if expected.get() == self.authority.revision() {
            Ok(())
        } else {
            Err(ProtocolError::AuthorityConflict)
        }
    }

    fn editable(&self) -> Result<(), ProtocolError> {
        match self.phase {
            PipelinePhase::AuthoringStarted
            | PipelinePhase::ScoreReady
            | PipelinePhase::Completed
            | PipelinePhase::NeedsUserEdit { .. }
            | PipelinePhase::Failed { .. } => Ok(()),
            _ => Err(ProtocolError::InvalidState),
        }
    }

    fn new_document(&self, source: String) -> Result<VisibleDocument, ProtocolError> {
        if source.len() > self.config.prompt_limits.max_source_bytes {
            return Err(ProtocolError::SchemaViolation);
        }
        let mut locks = Vec::new();
        for (definition, identity) in self
            .config
            .definitions
            .iter()
            .zip(self.identities.of(&self.config.definitions))
        {
            let identity = identity
                .as_ref()
                .map_err(|_| ProtocolError::SchemaViolation)?;
            locks.push(LockedDefinition {
                qualified_name: identity.qualified_name().to_owned(),
                version: identity.version().to_owned(),
                digest: format!("sha256:{}", identity.full_digest_hex()),
                aliases: definition.alias_qualified_names(),
            });
        }
        let wire = VisibleDocument {
            source,
            language: self.config.language,
            macro_locks: locks,
            saijiki: SAIJIKI_ASSET_ID.to_owned(),
        };
        Ok(VisibleDocument::from_document(&wire.document()?))
    }

    fn issue(
        &mut self,
        tag: &str,
        payload: serde_json::Value,
        timeout_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.issue_attempt(tag, payload, timeout_ms, 1, events)
    }

    fn issue_attempt(
        &mut self,
        tag: &str,
        payload: serde_json::Value,
        timeout_ms: u64,
        attempt: u32,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.action_ordinal = self.action_ordinal.checked_next()?;
        let request_digest = value_digest("inku.pipeline-request.v1", &payload)?;
        let ordinal = self.action_ordinal.get().to_string();
        let action_id = digest(
            "inku.pipeline-action.v1",
            &[
                self.execution_id.as_bytes(),
                tag.as_bytes(),
                ordinal.as_bytes(),
                request_digest.as_bytes(),
            ],
        );
        self.action = Some(EffectAction {
            tag: tag.into(),
            version: 1,
            identity: ActionEcho {
                action_id,
                attempt,
                request_digest,
            },
            timeout_ms: DecimalU64::new(timeout_ms),
            delay_ms: DecimalU64::new(0),
            payload,
            thinking: None,
        });
        self.event(
            events,
            "effect_requested",
            json!({"tag": tag, "identity": self.action.as_ref().unwrap().identity}),
        )
    }

    fn commit_document(
        &mut self,
        document: VisibleDocument,
        authority: AuthorityTransitionProposal,
        reason: CommitReason,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if reason != CommitReason::UserApprovedPatch {
            self.hole_completion_check = None;
        }
        self.stage1_fallback = None;
        self.stage1_fallback_plan = None;
        self.composition = None;
        self.laws = None;
        if let Some(pending) = self.colors.take() {
            ColorsContext::forget(&pending.printed, &pending.handoff);
        }
        self.image_fallback = None;
        self.written_counts = None;
        let payload = json!({
            "variation_id": self.variation_id,
            "document": document,
            "ddl_digest": document.source_digest(),
            "authority": authority,
            "authority_digest": value_digest("inku.variation-authority.v1", &authority.next_state)?,
            "reason": reason,
        });
        self.phase = PipelinePhase::AwaitingVisibleDdlCommit {
            document,
            authority,
            reason,
            completion_ranges: None,
        };
        // The proposed bytes are not authoritative until the host ACK. Keep
        // the last acknowledged delivery available if that compare-and-set
        // fails; the ACK branch replaces it from the newly committed source.
        self.event(events, "visible_ddl_ready", payload.clone())?;
        self.issue("commit_visible_normalized_ddl", payload, 0, events)
    }

    fn retry_policy(&self, stage: LlmStage) -> RetryPolicy {
        match stage {
            LlmStage::GenerateSketch => self
                .config
                .sketch_retry
                .unwrap_or(self.config.catalog_retry),
            LlmStage::SelectDescriptionCatalog => self.config.catalog_retry,
            LlmStage::PlaceWords => {
                let mut policy = self
                    .config
                    .placement_retry
                    .unwrap_or(self.config.stage1_retry);
                policy.max_attempts = policy.max_attempts.min(
                    if self.placing.as_ref().is_some_and(|p| p.migration) {
                        1
                    } else {
                        2
                    },
                );
                policy
            }
            LlmStage::GenerateNormalizedDdl => self.config.stage1_retry,
            LlmStage::CompleteVisibleDdlHoles => self.config.hole_retry,
            LlmStage::ReadComposition => self
                .config
                .composition_retry
                .unwrap_or(self.config.catalog_retry),
            LlmStage::ChooseLaws => self.config.laws_retry.unwrap_or(self.config.catalog_retry),
            LlmStage::ChooseColors => self
                .config
                .colors_retry
                .unwrap_or(self.config.catalog_retry),
            LlmStage::SelectImageCatalog => self.config.catalog_retry,
            LlmStage::WriteImageDdl
            | LlmStage::ReviewImageDdl
            | LlmStage::WriteDescriptionDdl
            | LlmStage::ReviewDescriptionDdl => {
                self.config.image_retry.unwrap_or(self.config.stage1_retry)
            }
            // The reading widens the sketch, and takes its budget.
            LlmStage::ReadDescription => self
                .config
                .sketch_retry
                .unwrap_or(self.config.catalog_retry),
            // The composition decides the laws, and takes their budget.
            LlmStage::ComposeDescription => {
                self.config.laws_retry.unwrap_or(self.config.catalog_retry)
            }
            // The title is as small a request as the sketch.
            LlmStage::GenerateTitle => self
                .config
                .sketch_retry
                .unwrap_or(self.config.catalog_retry),
        }
    }

    fn begin_llm(
        &mut self,
        prompt: LlmPrompt,
        description: Option<String>,
        hole_ids: Vec<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let stage = prompt.stage;
        self.record_plugin_offer(&prompt);
        let policy = self.retry_policy(stage);
        self.phase = PipelinePhase::AwaitingLlm {
            stage,
            description,
            hole_ids,
            elapsed_ms: DecimalU64::new(0),
        };
        if !matches!(
            stage,
            LlmStage::CompleteVisibleDdlHoles | LlmStage::PlaceWords
        ) {
            self.delivery = None;
        }
        self.issue(
            stage.action_name(),
            json!({"prompt": prompt, "policy": policy}),
            policy.remaining_attempt_timeout(0),
            events,
        )
    }

    fn record_plugin_offer(&mut self, prompt: &LlmPrompt) {
        if !matches!(
            prompt.stage,
            LlmStage::GenerateNormalizedDdl
                | LlmStage::WriteDescriptionDdl
                | LlmStage::ReviewDescriptionDdl
        ) {
            return;
        }
        let Ok(message) = serde_json::from_str::<serde_json::Value>(&prompt.message) else {
            return;
        };
        let Some(description) = message["description"].as_str() else {
            return;
        };
        let catalog: Vec<_> = self
            .config
            .definitions
            .iter()
            .zip(&self.config.macro_summaries)
            .zip(self.identities.of(&self.config.definitions))
            .map(|((definition, summary), identity)| MacroPromptEntry {
                definition,
                localized_summary: summary,
                identity,
            })
            .collect();
        let offer = crate::plugin_offer::offer_plugins(
            description,
            message["current_ddl"].as_str(),
            &catalog,
            self.config.prompt_limits.max_offered_plugins,
        );
        self.config
            .plugin_offers
            .retain(|record| record.stage != prompt.stage);
        self.config
            .plugin_offers
            .push(crate::plugin_offer::OfferRecord {
                stage: prompt.stage,
                offer,
            });
    }
}

fn proposal(
    outcome: AuthorityTransitionOutcome,
) -> Result<Option<AuthorityTransitionProposal>, ProtocolError> {
    match outcome.result {
        AuthorityTransitionResult::Proposed { proposal, .. } => Ok(Some(proposal)),
        AuthorityTransitionResult::NoChange { .. } => Ok(None),
        AuthorityTransitionResult::Conflict { .. } => Err(ProtocolError::AuthorityConflict),
        AuthorityTransitionResult::Forbidden { .. } => Err(ProtocolError::DescriptionLocked),
        AuthorityTransitionResult::CompatibilityRequired { .. } => {
            Err(ProtocolError::CompatibilityRequired)
        }
        AuthorityTransitionResult::RevisionExhausted { .. } => {
            Err(ProtocolError::SequenceExhausted)
        }
    }
}

/// How much a compile diagnosed or left out: the document the laws printed is
/// committed only when it adds none to the composed document's.
fn shortfalls(compiled: &CompilerResourceExecutionResult) -> usize {
    compiled.upstream_diagnostics().len()
        + compiled.downstream_diagnostics().len()
        + compiled.resource_omissions().len()
        + compiled.relation_omissions().len()
}

fn check_colors(matches: bool, after: usize, before: usize) -> Result<(), &'static str> {
    if !matches {
        Err("colors_differ")
    } else if after > before {
        Err("more_shortfalls")
    } else {
        Ok(())
    }
}

#[test]
fn color_check_distinguishes_a_mismatch_from_new_shortfalls() {
    assert_eq!(check_colors(false, 0, 0), Err("colors_differ"));
    assert_eq!(check_colors(true, 2, 1), Err("more_shortfalls"));
    assert_eq!(check_colors(true, 1, 1), Ok(()));
}

/// Whether an effect's prompt message carries `field`: the feedback a request
/// that asks once more adds.
fn message_names(payload: &serde_json::Value, field: &str) -> bool {
    payload["prompt"]["message"]
        .as_str()
        .and_then(|message| serde_json::from_str::<serde_json::Value>(message).ok())
        .is_some_and(|message| message.get(field).is_some())
}

/// Keep the model's proposal for each hole beside its check result, as data
/// only (2026-12-07). On a second request the first proposal and reason that
/// were refused stay too, read from the request's `completion_feedback`, whose
/// entry `h{n}` is the n-th result. A hole without a proposal gets no field.
/// The core keeps the full text; each host bounds what it persists.
fn record_hole_proposals(
    results: &mut [serde_json::Value],
    proposals: &[Option<String>],
    previous: Option<&serde_json::Value>,
) {
    for (index, result) in results.iter_mut().enumerate() {
        if let Some(Some(proposal)) = proposals.get(index) {
            result["replacement"] = json!(proposal);
        }
        let id = format!("h{}", index + 1);
        let Some(earlier) = previous
            .and_then(serde_json::Value::as_array)
            .and_then(|feedback| feedback.iter().find(|entry| entry["id"] == id.as_str()))
            .filter(|entry| entry["status"] != "validated")
        else {
            continue;
        };
        if let Some(replacement) = earlier["replacement"].as_str() {
            result["earlier_replacement"] = json!(replacement);
        }
        if let Some(reason) = earlier["reason"].as_str() {
            result["earlier_reason"] = json!(reason);
        }
    }
}

impl PipelineSnapshot {
    /// The provider attempt in flight, or `None` while no provider effect runs.
    ///
    /// The core keeps no wall clock, so a host turns `delay_ms` and
    /// `timeout_ms` into a deadline from the time it started the attempt. An
    /// answer the host delivers is read while the run's total budget holds,
    /// even when its measured time is a little past `timeout_ms` (I-733).
    pub fn provider_attempt(&self) -> Result<Option<ProviderAttempt>, ProtocolError> {
        self.validate()?;
        Ok(self.sealed_provider_attempt())
    }

    /// The attempt of a snapshot `advance` has just sealed, without reading it
    /// back: a step reports it with its output (I-732, 2026-11-07).
    pub(crate) fn sealed_provider_attempt(&self) -> Option<ProviderAttempt> {
        match (&self.phase, &self.action) {
            (PipelinePhase::AwaitingLlm { stage, .. }, Some(action))
                if action.tag == stage.action_name() =>
            {
                Some(ProviderAttempt {
                    action: stage.action_name(),
                    attempt: action.identity.attempt,
                    max_attempts: self.retry_policy(*stage).max_attempts,
                    delay_ms: action.delay_ms,
                    timeout_ms: action.timeout_ms,
                    asked_again: match stage {
                        LlmStage::CompleteVisibleDdlHoles => {
                            message_names(&action.payload, "completion_feedback")
                        }
                        LlmStage::WriteImageDdl
                        | LlmStage::ReviewImageDdl
                        | LlmStage::WriteDescriptionDdl
                        | LlmStage::ReviewDescriptionDdl => {
                            message_names(&action.payload, "compiler_feedback")
                        }
                        LlmStage::ComposeDescription => {
                            message_names(&action.payload, "composition_feedback")
                        }
                        _ => false,
                    },
                })
            }
            _ => None,
        }
    }
}

impl PipelineConfig {
    fn validate_with(&self, identities: &IdentityTable) -> Result<(), ProtocolError> {
        self.envelope_limits.validate()?;
        self.compiler
            .validate()
            .map_err(|_| ProtocolError::InvalidPolicy)?;
        self.catalog_retry.validate()?;
        if let Some(policy) = self.sketch_retry {
            policy.validate()?;
        }
        if let Some(policy) = self.composition_retry {
            policy.validate()?;
        }
        if let Some(policy) = self.laws_retry {
            policy.validate()?;
        }
        if let Some(policy) = self.colors_retry {
            policy.validate()?;
        }
        if let Some(policy) = self.image_retry {
            policy.validate()?;
        }
        self.stage1_retry.validate()?;
        if let Some(retry) = self.placement_retry {
            retry.validate()?;
        }
        self.hole_retry.validate()?;
        if self.definitions.len() != self.macro_summaries.len()
            || self.definitions.len() > self.prompt_limits.max_catalog_entries
            || self.catalogs.len() > self.prompt_limits.max_catalog_entries
        {
            return Err(ProtocolError::InvalidPolicy);
        }
        let mut names = std::collections::BTreeSet::new();
        for (definition, identity) in self
            .definitions
            .iter()
            .zip(identities.of(&self.definitions))
        {
            let identity = identity.as_ref().map_err(|_| {
                if needs_saijiki_migration(definition) {
                    ProtocolError::SaijikiMigrationRequired
                } else {
                    ProtocolError::SchemaViolation
                }
            })?;
            if !names.insert(identity.qualified_name().to_owned()) {
                return Err(ProtocolError::SchemaViolation);
            }
        }
        let mut catalog_ids = std::collections::BTreeSet::new();
        for candidate in &self.catalogs {
            if candidate.prompt.catalog_id != candidate.resolved.resolved_catalog_id()
                || candidate.resolved.canvas_format_id() != self.compiler.host.canvas_format_id()
                || !catalog_ids.insert(candidate.prompt.catalog_id.as_str())
            {
                return Err(ProtocolError::SchemaViolation);
            }
            candidate
                .resolved
                .lowering_context()
                .map_err(|_| ProtocolError::SchemaViolation)?;
        }
        Ok(())
    }
}

impl PipelineSnapshot {
    fn stage1(
        &mut self,
        description: String,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let _ = proposal(
            self.authority
                .propose_stage1_result_commit(self.authority.revision()),
        )?;
        if self
            .sketch
            .as_ref()
            .is_some_and(|record| record.state == SketchState::Pending)
        {
            let prompt = build_sketch_prompt(
                &description,
                self.config.language,
                self.config.prompt_limits,
            )
            .map_err(|_| ProtocolError::SchemaViolation)?;
            return self.begin_llm(prompt, Some(description), Vec::new(), events);
        }
        let prompt = self.stage1_prompt(&description)?;
        self.begin_llm(prompt, Some(description), Vec::new(), events)
    }

    /// Record what the sketch did and continue to Stage 1. A sketch never stops a run.
    fn finish_sketch(
        &mut self,
        state: SketchState,
        text: Option<String>,
        description: String,
        detail: serde_json::Value,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let record = self
            .sketch
            .as_mut()
            .ok_or(ProtocolError::InternalInvariant)?;
        record.state = state;
        record.text = text;
        let mut payload = json!({"state": state, "text": record.text});
        if !detail.is_null() {
            payload["detail"] = detail;
        }
        self.event(events, "sketch_ready", payload)?;
        self.stage1(description, events)
    }

    /// Record what the automatic title did and go on with the drawing. A
    /// title never stops a run.
    fn finish_title(
        &mut self,
        state: WorkTitleState,
        text: Option<String>,
        description: String,
        detail: serde_json::Value,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let record = self
            .title
            .as_mut()
            .ok_or(ProtocolError::InternalInvariant)?;
        record.state = state;
        record.text = text;
        let mut payload = json!({"state": state, "text": record.text});
        if !detail.is_null() {
            payload["detail"] = detail;
        }
        self.event(events, "title_ready", payload)?;
        self.after_description_catalog(description, events)
    }

    fn stage1_prompt(&self, description: &str) -> Result<LlmPrompt, ProtocolError> {
        let macros = self
            .config
            .definitions
            .iter()
            .zip(&self.config.macro_summaries)
            .zip(self.identities.of(&self.config.definitions))
            .map(|((definition, summary), identity)| MacroPromptEntry {
                definition,
                localized_summary: summary.as_str(),
                identity,
            })
            .collect::<Vec<_>>();
        let context = Stage1Context {
            canvas_format_id: self.config.compiler.host.canvas_format_id().to_owned(),
            canvas_format_registry_id: self
                .config
                .compiler
                .host
                .canvas_format_registry_id()
                .to_owned(),
            canvas_format_registry_digest: self
                .config
                .compiler
                .host
                .canvas_format_registry_digest()
                .to_owned(),
            catalog_id: self.config.compiler.host.resolved_catalog_id().to_owned(),
            catalog_mode: serde_json::from_value(
                serde_json::to_value(self.config.compiler.host.catalog_mode())
                    .map_err(|_| ProtocolError::SchemaViolation)?,
            )
            .map_err(|_| ProtocolError::SchemaViolation)?,
        };
        build_stage1_prompt_for_run(
            description,
            self.sketch.as_ref().and_then(SketchRecord::stage1_text),
            self.config.language,
            &context,
            &macros,
            self.config.prompt_limits,
            self.config.composition.is_some(),
        )
        .map_err(|_| ProtocolError::SchemaViolation)
    }

    fn correct_stage1(
        &mut self,
        compiled: &TypedDdlCompilation,
        description: String,
        elapsed_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<bool, ProtocolError> {
        let policy = self.config.stage1_retry;
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        let Some(next) = policy.next_budgeted_attempt(attempt, elapsed_ms) else {
            return Ok(false);
        };
        let Ok(prompt) = with_stage1_compiler_feedback(
            self.stage1_prompt(&description)?,
            compiled,
            self.config.prompt_limits,
        ) else {
            return Ok(false);
        };
        self.reissue_stage1(prompt, description, elapsed_ms, next, events)?;
        self.event(
            events,
            "retry_scheduled",
            json!({
                "identity": self.action.as_ref().unwrap().identity,
                "failure": ProviderFailure::SemanticViolation,
                "detail": stage1_compiler_failure_detail(compiled),
            }),
        )?;
        Ok(true)
    }

    /// Ask the reader once more when a compiled candidate draws layers only in
    /// the colour the canvas shows under them, which are not seen on the bare
    /// ground. The candidate is kept and committed if that request fails.
    fn return_ground_coloured_layers(
        &mut self,
        candidate: &VisibleDocument,
        plan: Option<&WorkPlan>,
        description: String,
        elapsed_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<bool, ProtocolError> {
        if self.stage1_fallback.is_some() {
            return Ok(false);
        }
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        let Some(next) = self
            .config
            .stage1_retry
            .next_budgeted_attempt(attempt, elapsed_ms)
        else {
            return Ok(false);
        };
        let Ok(Some(found)) = crate::core_boundary::ground_coloured_sentences(
            candidate.document()?,
            &self.config.definitions,
            &self.config.compiler,
        ) else {
            return Ok(false);
        };
        let Ok(prompt) = with_stage1_background_feedback(
            self.stage1_prompt(&description)?,
            &candidate.source,
            found.background,
            found.ground,
            &found.sentences,
            &found.mark_colours,
            self.config.compiler.host.background(),
            self.config.prompt_limits,
        ) else {
            return Ok(false);
        };
        self.reissue_stage1(prompt, description, elapsed_ms, next, events)?;
        self.stage1_fallback = Some(candidate.clone());
        self.stage1_fallback_plan = plan.cloned();
        let mut returned = json!({
            "identity": self.action.as_ref().unwrap().identity,
            "reason": "ground_coloured_layers",
            "background": found.background,
            "layers": found.sentences.len(),
        });
        // A support that covers the background is named; where the background
        // shows, the event is as before.
        if let Some(ground) = found.ground {
            returned["ground"] = json!(ground);
        }
        self.event(events, "stage1_returned", returned)?;
        Ok(true)
    }

    /// Send a changed Stage 1 request as the next attempt of the stage budget.
    fn reissue_stage1(
        &mut self,
        prompt: LlmPrompt,
        description: String,
        elapsed_ms: u64,
        attempt: u32,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.reissue(
            LlmStage::GenerateNormalizedDdl,
            prompt,
            Some(description),
            elapsed_ms,
            attempt,
            events,
        )
    }

    /// Send a changed request of a stage as the next attempt of its budget.
    /// An image stage has no description.
    fn reissue(
        &mut self,
        stage: LlmStage,
        prompt: LlmPrompt,
        description: Option<String>,
        elapsed_ms: u64,
        attempt: u32,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.record_plugin_offer(&prompt);
        let policy = self.retry_policy(stage);
        let total = elapsed_ms
            .checked_add(policy.retry_delay_ms.get())
            .ok_or(ProtocolError::InvalidPolicy)?;
        self.phase = PipelinePhase::AwaitingLlm {
            stage,
            description,
            hole_ids: Vec::new(),
            elapsed_ms: DecimalU64::new(total),
        };
        // A changed request gets a new action identity but keeps the stage
        // budget, and the reduced thinking an earlier cut answer of it set.
        let thinking = self.stage_thinking(stage);
        self.issue_attempt(
            stage.action_name(),
            json!({"prompt": prompt, "policy": policy}),
            policy.remaining_attempt_timeout(total),
            attempt,
            events,
        )?;
        let action = self.action.as_mut().unwrap();
        action.delay_ms = policy.retry_delay_ms;
        action.thinking = thinking;
        Ok(())
    }

    /// The thinking mark the current action of `stage` carries, for a changed
    /// request of the same stage budget to keep.
    fn stage_thinking(&self, stage: LlmStage) -> Option<ThinkingMark> {
        self.action
            .as_ref()
            .filter(|action| action.tag == stage.action_name())
            .and_then(|action| action.thinking)
    }

    /// Commit the kept candidate after the returned request failed.
    fn commit_stage1_fallback(
        &mut self,
        detail: serde_json::Value,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let document = self
            .stage1_fallback
            .take()
            .ok_or(ProtocolError::InternalInvariant)?;
        let plan = self.stage1_fallback_plan.take();
        let description = match &self.phase {
            PipelinePhase::AwaitingLlm { description, .. } => description.clone(),
            _ => None,
        };
        self.event(events, "stage1_fallback", detail)?;
        self.settle_stage1(
            document,
            plan,
            CommitReason::Stage1Generated,
            description,
            events,
        )
    }

    /// Commit a settled Stage 1 result. When the run composes, the plan's layers
    /// are placed first: from a composition reading when the run sends one,
    /// otherwise from the default reading.
    fn settle_stage1(
        &mut self,
        candidate: VisibleDocument,
        plan: Option<WorkPlan>,
        reason: CommitReason,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        // A kept candidate answers only a returned Stage 1 request; once Stage 1
        // settles it ends, also when the composition reading comes next.
        self.stage1_fallback = None;
        self.stage1_fallback_plan = None;
        if let Some(plan) = &plan {
            plan_places::remember(self, &candidate, plan, None);
        }
        let (Some(config), Some(plan)) = (
            self.config.composition,
            plan.filter(|plan| !plan.layers.is_empty()),
        ) else {
            return self.commit_stage1(candidate, reason, events);
        };
        if config.read
            && let Some(description) = description.clone()
        {
            let plugins = crate::prompts::work_plan_plugins(&self.config.definitions);
            match build_composition_reading_prompt(
                &description,
                &plan,
                &plugins,
                self.config.language,
                self.config.prompt_limits,
            ) {
                Ok(prompt) => {
                    self.composition = Some(PendingComposition {
                        plan,
                        document: candidate,
                        reason,
                    });
                    return self.begin_llm(prompt, Some(description), Vec::new(), events);
                }
                Err(_) => {
                    self.event(events, "composition_fallback", json!({"failure": "prompt"}))?;
                }
            }
        }
        let reading = composition::default_reading(&plan.layers);
        self.compose_and_commit(candidate, plan, reading, reason, description, events)
    }

    /// The document with the paper's ratio declared as its first sentence
    /// (DDL 26). The verified document keeps its language, locks and edition.
    fn with_paper_ratio(
        &self,
        document: VisibleDocument,
        writing: CanvasRatioWriting,
    ) -> Result<VisibleDocument, ProtocolError> {
        self.with_ratio(document, self.paper_ratio()?, writing)
    }

    /// The ratio of the run's paper.
    fn paper_ratio(&self) -> Result<inku_score::CanvasRatio, ProtocolError> {
        let format = inku_score::lookup_canvas_format(self.config.compiler.host.canvas_format_id())
            .map_err(|_| ProtocolError::InvalidPolicy)?;
        inku_score::CanvasRatio::reduced(format.width_units, format.height_units)
            .ok_or(ProtocolError::InternalInvariant)
    }

    /// The document with `ratio` declared as its first sentence.
    fn with_ratio(
        &self,
        document: VisibleDocument,
        ratio: inku_score::CanvasRatio,
        writing: CanvasRatioWriting,
    ) -> Result<VisibleDocument, ProtocolError> {
        let source =
            inku_ddl::declare_canvas_ratio(&document.source, ratio, document.language, writing);
        // A DDL the declaration would carry past the source limit is
        // committed without one, and drawn as an undeclared DDL is.
        if source == document.source || source.len() > self.config.prompt_limits.max_source_bytes {
            return Ok(document);
        }
        let wire = VisibleDocument { source, ..document };
        Ok(VisibleDocument::from_document(&wire.document()?))
    }

    fn commit_stage1(
        &mut self,
        document: VisibleDocument,
        reason: CommitReason,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        // A new DDL declares the paper it is written for (DDL 26).
        let document = self.with_paper_ratio(document, CanvasRatioWriting::ReplaceDeclared)?;
        if let Some(basis) = self
            .laws_basis
            .as_mut()
            .filter(|basis| basis.committed_digest.is_empty())
        {
            basis.committed_digest = document.source_digest();
        }
        let outcome = self
            .authority
            .propose_stage1_result_commit(self.authority.revision());
        let next = proposal(outcome)?.ok_or(ProtocolError::InternalInvariant)?;
        self.commit_document(document, next, reason, events)
    }

    /// Read the composition reply, check it against the plan and commit the
    /// composed document. A reply that cannot be read is a schema violation of
    /// the reading stage: retried within its budget, then the default reading.
    fn composition_response(
        &mut self,
        response: &str,
        spent_ms: u64,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let pending = self
            .composition
            .as_ref()
            .ok_or(ProtocolError::InternalInvariant)?;
        let Ok(mut parsed) = parse_composition_reading_response(
            response,
            pending.plan.layers.len(),
            self.config.prompt_limits,
        ) else {
            return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
        };
        if self.action.as_ref().is_some_and(|a| {
            a.payload["prompt"]["prompt_id"]
                .as_str()
                .is_some_and(|id| COMPOSITION_READING_WITH_STATED_PLACES_PROMPT_IDS.contains(&id))
        }) {
            plan_places::restore_v4_places(&mut parsed.reading, response);
        }
        let text = description.clone().unwrap_or_default();
        let quoted = |_: usize, words: &str| text.contains(words);
        let Ok((reading, findings)) =
            composition::check(&parsed.reading, &pending.plan.layers, Some(&quoted))
        else {
            return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
        };
        self.action = None;
        let pending = self
            .composition
            .take()
            .ok_or(ProtocolError::InternalInvariant)?;
        let codes: Vec<&str> = findings.iter().map(|finding| finding.code).collect();
        let mut plan = pending.plan;
        plan_places::joint_words(&mut plan, &reading, &parsed.reading.joints, &text);
        self.event(events, "composition_read", json!({"findings": codes}))?;
        self.compose_and_commit(
            pending.document,
            plan,
            reading,
            pending.reason,
            description,
            events,
        )
    }

    /// Place the plan's layers from a checked reading and commit the composed
    /// document. When the plan cannot be composed, Stage 1 is committed as it
    /// printed it and an event says why. A run with laws asks for them first.
    fn compose_and_commit(
        &mut self,
        candidate: VisibleDocument,
        plan: WorkPlan,
        reading: CheckedReading,
        reason: CommitReason,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let mut reading = reading;
        plan_places::pin(self, &candidate, &plan, &mut reading);
        let result = self.composed_document(&candidate, &plan, &reading);
        if let Ok((document, composed)) = &result {
            plan_places::remember(self, document, &composed.plan, None);
        }
        match result {
            Ok((document, composed)) if self.config.laws.is_some() => {
                self.ask_laws(document, composed, reason, description, events)
            }
            Ok((document, composed)) => self.after_laws(
                document,
                PrintedPlan::composed(&composed),
                LawsHandoff::default(),
                reason,
                description,
                events,
            ),
            Err(skipped) => {
                self.event(events, "composition_skipped", json!({"reason": skipped}))?;
                self.commit_stage1(candidate, reason, events)
            }
        }
    }

    fn composed_document(
        &self,
        _candidate: &VisibleDocument,
        plan: &WorkPlan,
        reading: &CheckedReading,
    ) -> Result<(VisibleDocument, ComposedPlan), &'static str> {
        let background = plan.background.as_deref().unwrap_or("white");
        let prepared = composition::PreparedWork::new(&plan.layers, reading, background).map_err(
            |unsolved| match unsolved {
                composition::Unsolved::NoRanges => "no_ranges",
                composition::Unsolved::UnknownPlace(_) => "unknown_place",
            },
        )?;
        let searched = prepared.search().map_err(|unsolved| match unsolved {
            composition::Unsolved::NoRanges => "no_ranges",
            composition::Unsolved::UnknownPlace(_) => "unknown_place",
        })?;
        let composition_seed = self
            .config
            .compiler
            .composition_seed()
            .map_err(|_| "policy")?;
        let work_id = plan_places::selection(plan, reading)?;
        let solution = prepared
            .solve(&searched, composition_seed.unwrap_or(1), &work_id)
            .map_err(|_| "unsolved")?;
        let jointed = composition::join(
            &plan.layers,
            reading,
            background,
            &solution,
            composition_seed.unwrap_or(1),
            &work_id,
        );
        // I-715 B2: a free line takes its direction from how the reading moves
        // it, by the layer numbers of the plan the reading saw.
        let plan = composition::with_free_line_directions(plan, reading);
        let (mut composed, ranges, joints) =
            composition::composed_plan_with_joints(&plan, &jointed);
        plan_places::place(&mut composed, &jointed, self.config.language);
        let mut composed = ComposedPlan {
            plan: composed,
            ranges,
            joints: joints
                .into_iter()
                .map(|joint| joint.map(str::to_owned))
                .collect(),
        };
        let plugins = crate::prompts::work_plan_plugins(&self.config.definitions);
        plan_places::attach(self, &mut composed, &jointed, reading);
        let source = composed.source(self.config.language, &plugins);
        let document = self.new_document(source).map_err(|_| "document")?;
        let compiled = compile_typed_ddl(
            document.document().map_err(|_| "document")?,
            &self.config.definitions,
            composition_seed,
            self.config.compiler.macro_limits().map_err(|_| "policy")?,
        );
        if !compiled
            .compiler_lock
            .as_ref()
            .is_some_and(|lock| lock.state == CompilerLockState::CanonicalReady)
        {
            return Err("compile");
        }
        Ok((document, composed))
    }

    /// Ask for the laws of a composed document (stage B-2c). When the request
    /// cannot be built (no description, a Score the laws cannot read, no law
    /// that takes a layer of the work), the composed document is committed.
    fn ask_laws(
        &mut self,
        document: VisibleDocument,
        composed: ComposedPlan,
        reason: CommitReason,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let context = description
            .as_ref()
            .and_then(|_| self.laws_context(&document, &composed))
            .map(|(context, _)| context);
        let prompt =
            description
                .as_deref()
                .zip(context.as_ref())
                .and_then(|(description, context)| {
                    laws::build_laws_prompt(
                        description,
                        context,
                        self.config.language,
                        self.config.prompt_limits,
                    )
                    .ok()
                });
        let Some(prompt) = prompt else {
            self.event(events, "laws_fallback", json!({"failure": "prompt"}))?;
            let printed = PrintedPlan::composed(&composed);
            return self.after_laws(
                document,
                printed,
                LawsHandoff::default(),
                reason,
                description,
                events,
            );
        };
        self.laws = Some(PendingLaws {
            composed,
            document,
            reason,
            refused: Vec::new(),
            counted: BTreeSet::new(),
        });
        self.begin_llm(prompt, description, Vec::new(), events)
    }

    /// What the laws read of a composed document: its Score as the run compiles
    /// it, and how much that compile diagnosed or left out (`shortfalls`).
    fn laws_context(
        &self,
        document: &VisibleDocument,
        composed: &ComposedPlan,
    ) -> Option<(LawsContext, usize)> {
        let compiled = self.compile_for_run(document)?;
        let context = LawsContext::new_with_plugins(
            compiled.score()?.clone(),
            composed,
            self.config.compiler.host.palette(),
            self.config.compiler.host.canvas_format_id(),
            &crate::prompts::work_plan_plugins(self.config.definitions.iter()),
            laws::ScoreLimits::of(&self.config.compiler),
        )?;
        Some((context, shortfalls(&compiled)))
    }

    /// A document compiled as the run's commit compiles it.
    fn compile_for_run(
        &self,
        document: &VisibleDocument,
    ) -> Option<CompilerResourceExecutionResult> {
        crate::core_boundary::compile_with_resources(
            document.document().ok()?,
            &self.config.definitions,
            &self.config.compiler,
        )
        .ok()
    }

    /// Read the laws reply, apply it and commit the document the laws printed.
    /// A reply the tool refuses is asked again with the reply and the reason
    /// within the stage's budget, also when the printed document cannot hold
    /// a layer the laws changed on the canvas. When the budget is spent, or the
    /// printed document does not compile as the composed one did, the composed
    /// document is committed as it is.
    fn laws_response(
        &mut self,
        response: &str,
        spent_ms: u64,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let pending = self.laws.as_ref().ok_or(ProtocolError::InternalInvariant)?;
        // The laws are asked only with a description, which their answers quote.
        let description = description.ok_or(ProtocolError::InternalInvariant)?;
        let Some((context, composed_shortfalls)) =
            self.laws_context(&pending.document, &pending.composed)
        else {
            return self.laws_fallback(json!({"failure": "context"}), events);
        };
        let mut chosen = match laws::choose_laws(
            response,
            &description,
            &pending.counted,
            &context,
            &pending.composed,
            self.config.prompt_limits,
        ) {
            Ok(chosen) => chosen,
            Err(refusal) => {
                return self.ask_laws_again(
                    &context,
                    &refusal,
                    response,
                    description,
                    spent_ms,
                    events,
                );
            }
        };
        let plugins = crate::prompts::work_plan_plugins(&self.config.definitions);
        plan_places::rejoin(self, &mut chosen.print);
        let printed = chosen.print.source(self.config.language, &plugins);
        let Some((document, compiled)) = self.laws_document(printed) else {
            return self.laws_fallback(json!({"failure": "compile"}), events);
        };
        let record = laws::layers_record(&chosen, &document.source, compiled.compilation());
        if compiled.score().is_none() || shortfalls(&compiled) > composed_shortfalls {
            return self.laws_fallback(json!({"failure": "compile"}), events);
        }
        self.action = None;
        let pending = self.laws.take().ok_or(ProtocolError::InternalInvariant)?;
        // The laws stage no longer chooses a main layer (2026-10-21): the
        // event and the basis keep the field, empty, for the hosts that read
        // it by name.
        self.event(
            events,
            "laws_chosen",
            json!({
                "laws": chosen.laws,
                "main_law": chosen.main_law,
                "main_layer": null,
                "notes": chosen.notes,
                "reason": chosen.reason,
            }),
        )?;
        self.laws_layers = record.filter(|record| !record.is_empty());
        // What the laws were applied to; its digest is the committed document's.
        self.laws_basis = Some(LawsBasis {
            composed: pending.document.source.clone(),
            committed_digest: String::new(),
            main_layer: None,
            main_law: chosen.main_law.clone(),
            laws: chosen
                .values
                .iter()
                .map(|(law, value)| ((*law).to_owned(), value.clone()))
                .collect(),
            reason: chosen.reason.clone(),
        });
        let printed = PrintedPlan::laws(&chosen.print);
        plan_places::remember(self, &document, &printed.plan, Some(&printed));
        if let Some(r) = &mut self.placement_record {
            r["typed_laws"] = json!({"plan":pending.composed,"order":chosen.print.composed});
        }
        let handoff = LawsHandoff::of(&chosen, pending.composed.plan.plugins.len());
        self.after_laws(
            document,
            printed,
            handoff,
            pending.reason,
            Some(description),
            events,
        )
    }

    /// Ask for the laws again with the refused answer and the tool's reason for
    /// refusing it, and the reasons the answers before it were refused with, as
    /// the next attempt of the stage's budget; when it is spent, commit the
    /// composed document. The layers the refused answer named with the
    /// description's own words keep their count in the answers after it.
    fn ask_laws_again(
        &mut self,
        context: &LawsContext,
        refusal: &laws::Refusal,
        answer: &str,
        description: String,
        spent_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let PipelinePhase::AwaitingLlm { elapsed_ms, .. } = &self.phase else {
            return Err(ProtocolError::InvalidState);
        };
        let total = elapsed_ms
            .get()
            .checked_add(spent_ms)
            .ok_or(ProtocolError::InvalidPolicy)?;
        // An answer that does not read as the requested shape is a schema
        // violation; an answer the laws' rules refuse is a semantic one.
        let failure = if matches!(
            refusal.code,
            "too_long"
                | "not_json"
                | "not_object"
                | "missing"
                | "not_array"
                | "count"
                | "not_integer"
                | "not_string"
                | "not_boolean"
                | "not_a_choice"
                | "out_of_range"
        ) {
            ProviderFailure::SchemaViolation
        } else {
            ProviderFailure::SemanticViolation
        };
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        let next = self
            .retry_policy(LlmStage::ChooseLaws)
            .next_budgeted_attempt(attempt, total);
        let earlier = &self
            .laws
            .as_ref()
            .ok_or(ProtocolError::InternalInvariant)?
            .refused;
        let prompt = next.and_then(|_| {
            laws::build_laws_prompt(
                &description,
                context,
                self.config.language,
                self.config.prompt_limits,
            )
            .and_then(|prompt| {
                laws::with_laws_feedback(
                    prompt,
                    refusal,
                    Some(answer),
                    earlier,
                    self.config.prompt_limits,
                )
            })
            .ok()
        });
        let (Some(next), Some(prompt)) = (next, prompt) else {
            return self.laws_fallback(json!({"failure": failure, "detail": refusal.code}), events);
        };
        // An answer too long to read names no layer.
        let quoted = if refusal.code == "too_long" {
            BTreeSet::new()
        } else {
            laws::quoted_layers(answer, &description)
        };
        self.reissue(
            LlmStage::ChooseLaws,
            prompt,
            Some(description),
            total,
            next,
            events,
        )?;
        let pending = self.laws.as_mut().ok_or(ProtocolError::InternalInvariant)?;
        pending.refused.push(refusal.into());
        pending.counted.extend(quoted);
        self.event(
            events,
            "retry_scheduled",
            json!({
                "identity": self.action.as_ref().unwrap().identity,
                "failure": failure,
                "detail": refusal.code,
            }),
        )
    }

    /// The document the laws printed and the run's compile of it, when it reads
    /// as canonically as the composed one did.
    fn laws_document(
        &self,
        source: String,
    ) -> Option<(VisibleDocument, CompilerResourceExecutionResult)> {
        let document = self.new_document(source).ok()?;
        let compiled = self.compile_for_run(&document)?;
        compiled
            .compilation()
            .compiler_lock
            .as_ref()
            .is_some_and(|lock| lock.state == CompilerLockState::CanonicalReady)
            .then_some((document, compiled))
    }

    /// Commit the composed document without laws and say why.
    fn laws_fallback(
        &mut self,
        payload: serde_json::Value,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.action = None;
        let pending = self.laws.take().ok_or(ProtocolError::InternalInvariant)?;
        let description = match &self.phase {
            PipelinePhase::AwaitingLlm { description, .. } => description.clone(),
            _ => None,
        };
        self.event(events, "laws_fallback", payload)?;
        let printed = PrintedPlan::composed(&pending.composed);
        self.after_laws(
            pending.document,
            printed,
            LawsHandoff::default(),
            pending.reason,
            description,
            events,
        )
    }

    /// Commit the document the laws stage left, or ask for its colors first
    /// when the run has the color stage. The color stage runs also when the
    /// laws fell back: colors are chosen apart from the places.
    fn after_laws(
        &mut self,
        document: VisibleDocument,
        printed: PrintedPlan,
        handoff: LawsHandoff,
        reason: CommitReason,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if self.config.colors.is_none() {
            return self.commit_stage1(document, reason, events);
        }
        let prompt = match description.as_deref() {
            None => Err(json!({"failure": "prompt", "cause": "no_description"})),
            Some(description) => {
                match self.colors_context(&document, &printed, &handoff, description) {
                    None => Err(json!({"failure": "prompt", "cause": "context"})),
                    Some((context, _)) => colors::build_colors_prompt(
                        description,
                        &context,
                        self.config.language,
                        self.config.prompt_limits,
                    )
                    .map_err(|error| colors_prompt_failure(&error)),
                }
            }
        };
        let prompt = match prompt {
            Ok(prompt) => prompt,
            Err(payload) => {
                self.event(events, "colors_fallback", payload)?;
                return self.commit_stage1(document, reason, events);
            }
        };
        self.colors = Some(PendingColors {
            printed,
            document,
            reason,
            handoff,
        });
        self.begin_llm(prompt, description, Vec::new(), events)
    }

    /// What the colors read of the document the laws left: its Score as the
    /// run compiles it, how it is drawn, and how much that compile diagnosed
    /// or left out (`shortfalls`).
    fn colors_context(
        &self,
        document: &VisibleDocument,
        printed: &PrintedPlan,
        handoff: &LawsHandoff,
        description: &str,
    ) -> Option<(ColorsContext, usize)> {
        let compiled = self.compile_for_run(document)?;
        let context = self.colors_context_of(compiled.score()?, printed, handoff, description)?;
        Some((context, shortfalls(&compiled)))
    }

    /// The colors' context of a Score, drawn with the seeds the host draws
    /// the work with.
    fn colors_context_of(
        &self,
        score: &inku_score::Score,
        printed: &PrintedPlan,
        handoff: &LawsHandoff,
        description: &str,
    ) -> Option<ColorsContext> {
        let seeds = crate::appearance::Seeds {
            render: self
                .config
                .colors
                .and_then(|config| config.render_seed)
                .map(|seed| i128::from(seed.get())),
            composition: self
                .config
                .compiler
                .composition_seed()
                .ok()
                .flatten()
                .map(i128::from),
        };
        let plugins = crate::prompts::work_plan_plugins(self.config.definitions.iter());
        ColorsContext::new(colors::ColorsInput {
            score,
            printed,
            handoff,
            palette: self.config.compiler.host.palette(),
            canvas_format_id: self.config.compiler.host.canvas_format_id(),
            seeds,
            error_policy: self.config.compiler.error_policy,
            description,
            plugins: &plugins,
            limits: laws::ScoreLimits::of(&self.config.compiler),
        })
    }

    // Recompile the original sentences on a newly chosen ground. A word
    // or an implicit ink can legitimately change even when its line did not.
    fn colors_document(
        &self,
        source: String,
        pending: &PendingColors,
        chosen: &colors::ColorsChosen,
        before: usize,
        described: Option<(&ColorsContext, &std::collections::BTreeSet<usize>)>,
    ) -> Result<VisibleDocument, &'static str> {
        let result = self.laws_document(source).ok_or("not_compiled")?;
        let score = result.1.score().ok_or("not_compiled")?;
        let ground = chosen
            .ground
            .map(|color| {
                let source = crate::description_colors::with_ground(
                    &pending.document.source,
                    self.config.language,
                    color,
                );
                self.laws_document(source).ok_or("not_compiled")
            })
            .transpose()?;
        let baseline = ground
            .as_ref()
            .map(|(_, c)| c.score().ok_or("not_compiled"))
            .transpose()?;
        let matches = if let Some((context, retained)) = described {
            let drawn = baseline.map(|s| crate::description_colors::drawn_layers(s).0);
            chosen.compiled_with_retained(
                &crate::description_colors::drawn_layers(score).0,
                (!retained.is_empty()).then_some((context, retained)),
                drawn.as_ref(),
            )
        } else {
            chosen.compiled_with_retained(score, None, baseline)
        };
        check_colors(matches, shortfalls(&result.1), before)?;
        Ok(result.0)
    }

    /// Read the colors reply, apply it and commit the document the colors
    /// printed. A reply the tool refuses is asked again with the reason within
    /// the stage's budget. When the budget is spent, or the printed document
    /// does not compile to the colors chosen as the document before did, the
    /// document the laws left is committed as it is.
    fn colors_response(
        &mut self,
        response: &str,
        spent_ms: u64,
        description: Option<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if self.description_ddl.is_some() {
            return self.description_colors_response(response, spent_ms, description, events);
        }
        let pending = self
            .colors
            .as_ref()
            .ok_or(ProtocolError::InternalInvariant)?;
        let Some(text) = description.clone() else {
            return self.colors_fallback(json!({"failure": "context"}), events);
        };
        let Some((context, before_shortfalls)) =
            self.colors_context(&pending.document, &pending.printed, &pending.handoff, &text)
        else {
            return self.colors_fallback(json!({"failure": "context"}), events);
        };
        let mut chosen = match colors::choose_colors(response, &context, self.config.prompt_limits)
        {
            Ok(chosen) => chosen,
            Err(refusal) => {
                return self.ask_colors_again(&context, &refusal, text, spent_ms, events);
            }
        };
        if plan_places::remap_partners(&mut chosen.print).is_none() {
            return self.colors_fallback(json!({"failure":"joint_partner"}), events);
        }
        let plugins = crate::prompts::work_plan_plugins(&self.config.definitions);
        let document = match self.colors_document(
            chosen.print.printed.source(self.config.language, &plugins),
            pending,
            &chosen,
            before_shortfalls,
            None,
        ) {
            Ok(result) => result,
            Err(detail) => {
                return self.colors_fallback(json!({"failure":"compile","detail":detail}), events);
            }
        };
        self.action = None;
        let pending = self.colors.take().ok_or(ProtocolError::InternalInvariant)?;
        ColorsContext::forget(&pending.printed, &pending.handoff);
        // The color laws name their layers in their values (2026-10-21); the
        // event keeps the main layer's field, empty, and names the ground the
        // colors chose (null when they kept it).
        self.event(
            events,
            "colors_chosen",
            json!({
                "laws": chosen.laws,
                "main_law": chosen.main_law,
                "main_layer": null,
                "ground": chosen.ground.map(inku_score::Color::as_str),
                "notes": chosen.notes,
            }),
        )?;
        if let Some(record) = &self.laws_layers {
            let record = colors::reprinted_record(
                record,
                &chosen.print,
                &pending.document.source,
                &document.source,
            );
            self.laws_layers = Some(record).filter(|record| !record.is_empty());
        }
        let printed = &chosen.print.printed;
        plan_places::remember(self, &document, &printed.plan, Some(printed));
        if let Some(r) = &mut self.placement_record
            && let Some(old) = r["typed_laws"]["order"].as_array()
        {
            r["typed_laws"]["order"] = json!(
                chosen
                    .print
                    .from
                    .iter()
                    .filter_map(|&i| old.get(i))
                    .collect::<Vec<_>>()
            );
        }
        self.commit_stage1(document, pending.reason, events)
    }

    /// Ask for the colors again with the tool's reason for refusing the answer,
    /// as the next attempt of the stage's budget; when it is spent, commit the
    /// document the laws left.
    fn ask_colors_again(
        &mut self,
        context: &ColorsContext,
        refusal: &laws::Refusal,
        description: String,
        spent_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let PipelinePhase::AwaitingLlm { elapsed_ms, .. } = &self.phase else {
            return Err(ProtocolError::InvalidState);
        };
        let total = elapsed_ms
            .get()
            .checked_add(spent_ms)
            .ok_or(ProtocolError::InvalidPolicy)?;
        // An answer that does not read as the requested shape is a schema
        // violation; an answer the colors' rules refuse is a semantic one.
        let failure = if matches!(
            refusal.code,
            "too_long"
                | "not_json"
                | "not_object"
                | "missing"
                | "not_array"
                | "count"
                | "not_integer"
                | "not_string"
                | "not_boolean"
                | "not_a_choice"
                | "out_of_range"
        ) {
            ProviderFailure::SchemaViolation
        } else {
            ProviderFailure::SemanticViolation
        };
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        let next = self
            .retry_policy(LlmStage::ChooseColors)
            .next_budgeted_attempt(attempt, total);
        let prompt = next.and_then(|_| {
            colors::build_colors_prompt(
                &description,
                context,
                self.config.language,
                self.config.prompt_limits,
            )
            .and_then(|prompt| self.with_described_things(prompt))
            .and_then(|prompt| {
                colors::with_colors_feedback(prompt, refusal, self.config.prompt_limits)
            })
            .ok()
        });
        let (Some(next), Some(prompt)) = (next, prompt) else {
            return self
                .colors_fallback(json!({"failure": failure, "detail": refusal.code}), events);
        };
        self.reissue(
            LlmStage::ChooseColors,
            prompt,
            Some(description),
            total,
            next,
            events,
        )?;
        self.event(
            events,
            "retry_scheduled",
            json!({
                "identity": self.action.as_ref().unwrap().identity,
                "failure": failure,
                "detail": refusal.code,
            }),
        )
    }

    /// Commit the document the laws left without colors and say why; a
    /// composed read-and-draw work is committed as its review left it.
    fn colors_fallback(
        &mut self,
        payload: serde_json::Value,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.action = None;
        let pending = self.colors.take().ok_or(ProtocolError::InternalInvariant)?;
        ColorsContext::forget(&pending.printed, &pending.handoff);
        if self.description_ddl.is_some() {
            return self.description_colors_fallback(pending.document, payload, events);
        }
        self.event(events, "colors_fallback", payload)?;
        self.commit_stage1(pending.document, pending.reason, events)
    }

    fn residual_execution_preflight(&self, candidate: &VisibleDocument) -> bool {
        let Ok(document) = candidate.document() else {
            return false;
        };
        crate::core_boundary::compile_committed(
            document,
            &self.config.definitions,
            &self.config.compiler,
        )
        .is_ok_and(|delivery| delivery.residual_execution_is_deliverable())
    }

    #[allow(clippy::too_many_arguments)]
    fn description(
        &mut self,
        description: String,
        auto_catalog: bool,
        sketch: SketchRequest,
        route: DescriptionRoute,
        source_labels: Vec<String>,
        composition: CompositionRequest,
        auto_title: bool,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let _ = proposal(
            self.authority
                .propose_stage1_result_commit(self.authority.revision()),
        )?;
        if let SketchRequest::Supplied { text } = &sketch
            && text.len() > self.config.prompt_limits.max_source_bytes
        {
            return Err(ProtocolError::SchemaViolation);
        }
        // Only a read-and-draw run decides its composition and laws first.
        if route == DescriptionRoute::Stages && composition != CompositionRequest::Off {
            return Err(ProtocolError::InvalidPolicy);
        }
        if let CompositionRequest::On {
            form: Some(form), ..
        } = &composition
            && !crate::description_composition::FORMS.contains(&form.as_str())
        {
            return Err(ProtocolError::InvalidPolicy);
        }
        if let CompositionRequest::On {
            main_law: Some(main_law),
            ..
        } = &composition
            && (main_law == "B21" || !crate::laws::LAWS.contains(&main_law.as_str()))
        {
            return Err(ProtocolError::InvalidPolicy);
        }
        // A fixed thesis is the one thing a refinement changes: it takes no
        // form or main law with it.
        let mut composition = composition;
        if let CompositionRequest::On {
            form,
            main_law,
            thesis: Some(thesis),
        } = &mut composition
        {
            let trimmed = thesis.trim();
            let chars = trimmed.chars().count();
            if chars == 0 || chars > MAX_THESIS_CHARS || form.is_some() || main_law.is_some() {
                return Err(ProtocolError::InvalidPolicy);
            }
            *thesis = trimmed.to_owned();
        }
        // A run keeps no record of the run before it in the same execution.
        self.config.plugin_offers.clear();
        self.description_ddl = None;
        self.catalog_reading = None;
        self.title = auto_title.then_some(WorkTitleRecord {
            state: WorkTitleState::Pending,
            text: None,
        });
        match route {
            DescriptionRoute::Stages => self.sketch = SketchRecord::from_request(sketch),
            DescriptionRoute::ReadAndDraw => {
                self.sketch = None;
                self.begin_read_and_draw(description.clone(), sketch, source_labels, composition)?;
            }
        }
        if auto_catalog {
            if !self
                .config
                .catalogs
                .iter()
                .any(|candidate| candidate.prompt.catalog_id == "default")
            {
                return Err(ProtocolError::InvalidPolicy);
            }
            let prompt = crate::catalog_reading::reading_prompt(
                &description,
                self.config.language,
                self.config.prompt_limits,
            )
            .map_err(|_| ProtocolError::SchemaViolation)?;
            self.begin_llm(prompt, Some(description), Vec::new(), events)
        } else {
            self.after_description_catalog(description, events)
        }
    }

    /// Once the catalog is chosen: the automatic title is asked for when the
    /// author turned it on; then a read-and-draw run reads or writes, and any
    /// other description run goes to Stage 1.
    fn after_description_catalog(
        &mut self,
        description: String,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if self
            .title
            .as_ref()
            .is_some_and(|record| record.state == WorkTitleState::Pending)
        {
            let prompt = crate::work_title::build_work_title_prompt(
                &description,
                self.config.language,
                self.config.prompt_limits,
            )
            .map_err(|_| ProtocolError::SchemaViolation)?;
            return self.begin_llm(prompt, Some(description), Vec::new(), events);
        }
        if self.description_ddl.is_some() {
            self.read_or_write_description(events)
        } else {
            self.stage1(description, events)
        }
    }

    fn select_catalog(&mut self, id: &str, mode: CatalogMode) -> Result<(), ProtocolError> {
        let selected = self
            .config
            .catalogs
            .iter()
            .find(|candidate| candidate.prompt.catalog_id == id)
            .ok_or(ProtocolError::SemanticViolation)?;
        self.config.compiler.host = selected
            .resolved
            .clone()
            .with_catalog_mode(mode)
            .map_err(|_| ProtocolError::SchemaViolation)?;
        Ok(())
    }

    /// Compile only the committed source. Placement changes are not compiler holes.
    fn compilation(&self) -> Result<inku_ddl::TypedDdlCompilation, ProtocolError> {
        let document = self
            .document
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .document()?;
        let compilation = compile_typed_ddl(
            document,
            &self.config.definitions,
            self.config
                .compiler
                .composition_seed()
                .map_err(|_| ProtocolError::InvalidPolicy)?,
            self.config
                .compiler
                .macro_limits()
                .map_err(|_| ProtocolError::InvalidPolicy)?,
        );
        Ok(compilation)
    }

    fn settle_placements(&mut self, raw: &TypedDdlCompilation) {
        if self.placement_record.is_some() || self.completion_ranges.is_some() {
            self.placement_record = inku_ddl::placement_record::PlacementRecord::resolve(
                &raw.document,
                self.placement_record.as_ref(),
                self.completion_ranges.take().as_ref(),
            )
            .settle();
        }
    }

    fn complete_holes(
        &mut self,
        hole_ids: Vec<String>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.complete_holes_over(hole_ids, None, events)
    }

    /// `raw`, when given, is the committed document's compilation the caller
    /// already holds (the commit step); otherwise it is compiled here.
    fn complete_holes_over(
        &mut self,
        hole_ids: Vec<String>,
        raw: Option<&inku_ddl::TypedDdlCompilation>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if matches!(
            self.authority.authority(),
            crate::authority::AuthoringAuthority::LegacyUnknown
        ) {
            return Err(ProtocolError::CompatibilityRequired);
        }
        let base = match raw {
            Some(raw) => raw.clone(),
            None => self.compilation()?,
        };
        if !visible_ddl_patch_available(&base) || hole_ids.is_empty() {
            return Err(ProtocolError::SemanticViolation);
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut selected = Vec::new();
        for id in &hole_ids {
            if !ids.insert(id.as_str()) {
                return Err(ProtocolError::SchemaViolation);
            }
            selected.push(
                base.holes
                    .iter()
                    .find(|hole| &hole.id == id)
                    .ok_or(ProtocolError::SemanticViolation)?
                    .clone(),
            );
        }
        selected.sort_by_key(|hole| hole.allowed_span.start_byte);
        self.hole_completion_check = None;
        let prompt = match build_hole_completion_prompt(&base, &selected, self.config.prompt_limits)
        {
            Ok(prompt) => prompt,
            Err(crate::prompts::PromptError::LimitExceeded { .. }) => {
                let lock = base
                    .compiler_lock
                    .as_ref()
                    .ok_or(ProtocolError::InternalInvariant)?;
                let report = json!({
                    "results":selected.iter().map(|hole| json!({"hole_id":hole.id,"status":"unresolved","reason":"context_limit","source":base.document.source().get(hole.allowed_span.start_byte..hole.allowed_span.end_byte)})).collect::<Vec<_>>(),
                    "base_source_digest":lock.visible_source_digest,
                    "base_compiler_lock_digest":lock.full_digest,
                });
                self.hole_completion_check = Some(report.clone());
                self.event(events, "hole_completion_checked", report)?;
                self.action = None;
                self.phase = PipelinePhase::NeedsUserEdit {
                    reason: "hole_completion_context_limit".into(),
                };
                return self.event(
                    events,
                    "needs_user_edit",
                    json!({"reason":"hole_completion_context_limit"}),
                );
            }
            Err(_) => return Err(ProtocolError::SchemaViolation),
        };
        self.begin_llm(prompt, None, hole_ids, events)
    }

    fn failure(
        &mut self,
        failure: ProviderFailure,
        spent_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.failure_with_detail(failure, spent_ms, None, events)
    }

    /// A host's failed send. An answer the host could not read because the
    /// core's reading of it was cut at the output limit is named so, and the
    /// rest of the stage's budget is sent with reduced thinking; a later
    /// timeout that ends the stage keeps that name (2026-11-27). Only a failure
    /// the host classed as malformed is read so: another class, such as a
    /// refusal the host chose after the cut, stands as it came.
    fn provider_failed(
        &mut self,
        failure: ProviderFailure,
        spent_ms: u64,
        read: Option<&serde_json::Value>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let cut = failure == ProviderFailure::MalformedPayload && read_is_cut(read);
        if cut {
            if let Some(action) = self.action.as_mut() {
                action.thinking = Some(ThinkingMark::Reduced);
            }
            return self.failure_with_detail(failure, spent_ms, Some(OUTPUT_LIMIT_REACHED), events);
        }
        let reduced = self
            .action
            .as_ref()
            .is_some_and(|action| action.thinking.is_some());
        let last = (reduced && failure == ProviderFailure::TransportTimeout)
            .then_some(OUTPUT_LIMIT_REACHED);
        self.failure_with_details(failure, spent_ms, None, last, events)
    }

    fn failure_with_detail(
        &mut self,
        failure: ProviderFailure,
        spent_ms: u64,
        detail: Option<&str>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.failure_with_details(failure, spent_ms, detail, None, events)
    }

    /// `detail` names every event of this failure; `last_detail` only the
    /// events that end the stage, when `detail` is absent.
    fn failure_with_details(
        &mut self,
        failure: ProviderFailure,
        spent_ms: u64,
        detail: Option<&str>,
        last_detail: Option<&str>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let PipelinePhase::AwaitingLlm {
            stage,
            description,
            hole_ids,
            elapsed_ms,
        } = self.phase.clone()
        else {
            return Err(ProtocolError::InvalidState);
        };
        let ending = detail.or(last_detail);
        if stage == LlmStage::GenerateNormalizedDdl && self.stage1_fallback.is_some() {
            // The returned request is a second chance, not the run: keep the
            // compiled candidate rather than wait for another attempt.
            let mut payload = json!({"failure": failure});
            if let Some(detail) = ending {
                payload["detail"] = json!(detail);
            }
            return self.commit_stage1_fallback(payload, events);
        }
        let policy = self.retry_policy(stage);
        let total = elapsed_ms
            .get()
            .checked_add(spent_ms)
            .ok_or(ProtocolError::InvalidPolicy)?;
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        if let Some(next) = policy.next_attempt(attempt, total, failure) {
            let total = total
                .checked_add(policy.retry_delay_ms.get())
                .ok_or(ProtocolError::InvalidPolicy)?;
            let action = self.action.as_mut().ok_or(ProtocolError::InvalidState)?;
            action.identity.attempt = next;
            action.timeout_ms = DecimalU64::new(policy.remaining_attempt_timeout(total));
            action.delay_ms = policy.retry_delay_ms;
            self.phase = PipelinePhase::AwaitingLlm {
                stage,
                description,
                hole_ids,
                elapsed_ms: DecimalU64::new(total),
            };
            let mut payload = json!({
                "identity": self.action.as_ref().unwrap().identity,
                "failure": failure,
            });
            if let Some(detail) = detail {
                payload["detail"] = json!(detail);
            }
            return self.event(events, "retry_scheduled", payload);
        }
        let detail = ending;
        let catalog_request = self
            .action
            .as_ref()
            .and_then(|action| action.payload["prompt"]["prompt_id"].as_str())
            .map(|id| {
                if id == crate::catalog_reading::CHOICE_ID {
                    "choice"
                } else {
                    "reading"
                }
            })
            .unwrap_or("reading");
        self.action = None;
        match stage {
            LlmStage::GenerateSketch => self.finish_sketch(
                SketchState::Fallback,
                None,
                description.ok_or(ProtocolError::InternalInvariant)?,
                json!({"failure": failure}),
                events,
            ),
            LlmStage::PlaceWords => self.finish_placement(events),
            LlmStage::GenerateTitle => self.finish_title(
                WorkTitleState::Fallback,
                None,
                description.ok_or(ProtocolError::InternalInvariant)?,
                json!({"failure": failure}),
                events,
            ),
            LlmStage::SelectDescriptionCatalog => {
                self.select_catalog("default", CatalogMode::AutoFallbackDefault)?;
                self.event(events, "catalog_fallback", json!({"catalog_id": "default", "catalog_mode": "auto_fallback_default", "failure": failure, "request": catalog_request}))?;
                self.after_description_catalog(
                    description.ok_or(ProtocolError::InternalInvariant)?,
                    events,
                )
            }
            LlmStage::GenerateNormalizedDdl => {
                self.phase = PipelinePhase::Failed {
                    reason: "stage1_failed".into(),
                };
                let mut payload = json!({"stage": stage, "reason": failure});
                if let Some(detail) = detail {
                    payload["detail"] = json!(detail);
                }
                self.event(events, "failed", payload)
            }
            LlmStage::CompleteVisibleDdlHoles => {
                self.phase = PipelinePhase::NeedsUserEdit {
                    reason: "hole_completion_failed".into(),
                };
                let mut payload = json!({"stage": stage, "reason": failure});
                if let Some(detail) = detail {
                    payload["detail"] = json!(detail);
                }
                self.event(events, "needs_user_edit", payload)
            }
            LlmStage::ReadComposition => {
                let pending = self
                    .composition
                    .take()
                    .ok_or(ProtocolError::InternalInvariant)?;
                let mut payload = json!({"failure": failure});
                if let Some(detail) = detail {
                    payload["detail"] = json!(detail);
                }
                self.event(events, "composition_fallback", payload)?;
                let reading = composition::default_reading(&pending.plan.layers);
                self.compose_and_commit(
                    pending.document,
                    pending.plan,
                    reading,
                    pending.reason,
                    description,
                    events,
                )
            }
            LlmStage::ChooseLaws => {
                let mut payload = json!({"failure": failure});
                if let Some(detail) = detail {
                    payload["detail"] = json!(detail);
                }
                self.laws_fallback(payload, events)
            }
            LlmStage::ChooseColors => {
                let mut payload = json!({"failure": failure});
                if let Some(detail) = detail {
                    payload["detail"] = json!(detail);
                }
                self.colors_fallback(payload, events)
            }
            LlmStage::SelectImageCatalog | LlmStage::WriteImageDdl | LlmStage::ReviewImageDdl => {
                self.image_stage_failed(stage, failure, detail, events)
            }
            LlmStage::ReadDescription => self.description_reading_failed(failure, detail, events),
            LlmStage::ComposeDescription => {
                self.description_composition_failed(failure, detail, events)
            }
            LlmStage::WriteDescriptionDdl | LlmStage::ReviewDescriptionDdl => {
                self.written_stage_failed(stage, failure, detail, events)
            }
        }
    }

    /// Ask the completion once more when the check refused a proposal (A1,
    /// 2026-10-06, the author's decision Q3). The request keeps the stage's
    /// attempt budget, as the Stage 1 compiler feedback does; when the budget is
    /// spent the first answer stands.
    #[allow(clippy::too_many_arguments)]
    fn ask_holes_again(
        &mut self,
        base: &TypedDdlCompilation,
        prompt: &LlmPrompt,
        results: &[serde_json::Value],
        proposals: &[Option<String>],
        hole_ids: &[String],
        spent_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<bool, ProtocolError> {
        let PipelinePhase::AwaitingLlm { elapsed_ms, .. } = &self.phase else {
            return Err(ProtocolError::InvalidState);
        };
        let total = elapsed_ms
            .get()
            .checked_add(spent_ms)
            .ok_or(ProtocolError::InvalidPolicy)?;
        let policy = self.config.hole_retry;
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        let Some(next) = policy.next_budgeted_attempt(attempt, total) else {
            return Ok(false);
        };
        let feedback = results
            .iter()
            .zip(proposals)
            .enumerate()
            .map(|(index, (result, proposal))| {
                let mut entry =
                    json!({"id": format!("h{}", index + 1), "status": result["status"]});
                if let Some(proposal) = proposal {
                    entry["replacement"] = json!(proposal);
                }
                if !result["reason"].is_null() {
                    entry["reason"] = result["reason"].clone();
                }
                if result["status"] == "rejected"
                    && let Some(proposal) = proposal
                {
                    let unread = self.unread_in_proposal(base, index, proposal);
                    if !unread.is_empty() {
                        entry["unread"] = json!(unread);
                    }
                }
                entry
            })
            .collect::<Vec<_>>();
        let Ok(asked) = with_hole_completion_feedback(
            prompt.clone(),
            json!(feedback),
            self.config.prompt_limits,
        ) else {
            return Ok(false);
        };
        let detail = results
            .iter()
            .find(|result| result["status"] == "rejected")
            .and_then(|result| result["reason"].as_str())
            .unwrap_or("holes_unresolved")
            .to_owned();
        let total = total
            .checked_add(policy.retry_delay_ms.get())
            .ok_or(ProtocolError::InvalidPolicy)?;
        self.phase = PipelinePhase::AwaitingLlm {
            stage: LlmStage::CompleteVisibleDdlHoles,
            description: None,
            hole_ids: hole_ids.to_vec(),
            elapsed_ms: DecimalU64::new(total),
        };
        let thinking = self.stage_thinking(LlmStage::CompleteVisibleDdlHoles);
        self.issue_attempt(
            LlmStage::CompleteVisibleDdlHoles.action_name(),
            json!({"prompt": asked, "policy": policy}),
            policy.remaining_attempt_timeout(total),
            next,
            events,
        )?;
        let action = self
            .action
            .as_mut()
            .ok_or(ProtocolError::InternalInvariant)?;
        action.delay_ms = policy.retry_delay_ms;
        action.thinking = thinking;
        self.event(
            events,
            "retry_scheduled",
            json!({
                "identity": self.action.as_ref().unwrap().identity,
                "failure": ProviderFailure::SemanticViolation,
                "detail": detail,
            }),
        )?;
        Ok(true)
    }

    /// The words the compiler cannot read once a refused proposal replaces its
    /// hole alone (A1 stage 3), named in the second request. The holes are in
    /// the source order the short ids use.
    fn unread_in_proposal(
        &self,
        base: &inku_ddl::TypedDdlCompilation,
        index: usize,
        proposal: &str,
    ) -> Vec<String> {
        let PipelinePhase::AwaitingLlm { hole_ids, .. } = &self.phase else {
            return vec![];
        };
        let mut holes = hole_ids
            .iter()
            .filter_map(|id| base.holes.iter().find(|hole| &hole.id == id))
            .collect::<Vec<_>>();
        holes.sort_by_key(|hole| (hole.allowed_span.start_byte, hole.allowed_span.end_byte));
        let Some(hole) = holes.get(index) else {
            return vec![];
        };
        let source = base.document.source();
        let span = hole.allowed_span;
        let candidate = format!(
            "{}{}{}",
            &source[..span.start_byte],
            proposal,
            &source[span.end_byte..]
        );
        let (Ok(seed), Ok(limits)) = (
            self.config.compiler.composition_seed(),
            self.config.compiler.macro_limits(),
        ) else {
            return vec![];
        };
        let Ok(document) = NormalizedDdlDocument::new(
            candidate,
            base.document.language(),
            base.document.macro_locks().to_vec(),
        ) else {
            return vec![];
        };
        let compiled = compile_typed_ddl(document, &self.config.definitions, seed, limits);
        crate::hole_completion::unread_words(
            &compiled,
            inku_ddl::SourceSpan {
                start_byte: span.start_byte,
                end_byte: span.start_byte + proposal.len(),
            },
        )
    }

    fn hole_response(
        &mut self,
        response: &str,
        hole_ids: &[String],
        spent_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let base = self.compilation()?;
        let lock = base
            .compiler_lock
            .as_ref()
            .ok_or(ProtocolError::InternalInvariant)?;
        let prompt: LlmPrompt = serde_json::from_value(
            self.action
                .as_ref()
                .ok_or(ProtocolError::InvalidState)?
                .payload["prompt"]
                .clone(),
        )
        .map_err(|_| ProtocolError::InvalidState)?;
        if prompt.base_source_digest.as_deref() != Some(&lock.visible_source_digest)
            || prompt.base_compiler_lock_digest.as_deref() != Some(&lock.full_digest)
        {
            return Err(ProtocolError::StaleResult);
        }
        let mut holes = hole_ids
            .iter()
            .map(|id| {
                base.holes
                    .iter()
                    .find(|hole| &hole.id == id)
                    .ok_or(ProtocolError::StaleResult)
            })
            .collect::<Result<Vec<_>, _>>()?;
        holes.sort_by_key(|hole| (hole.allowed_span.start_byte, hole.allowed_span.end_byte));
        let mut results = holes
            .iter()
            .map(|hole| json!({"hole_id":hole.id,"status":"rejected","reason":"schema_violation","source":base.document.source().get(hole.allowed_span.start_byte..hole.allowed_span.end_byte)}))
            .collect::<Vec<_>>();
        let mut patch = HolePatchResponse {
            schema_id: inku_ddl::VISIBLE_DDL_PATCH_SCHEMA_ID.into(),
            base_source_digest: lock.visible_source_digest.clone(),
            base_compiler_lock_digest: lock.full_digest.clone(),
            edits: vec![],
        };
        let current = prompt.prompt_id == HOLE_COMPLETION_PROMPT_ID
            || PREVIOUS_HOLE_COMPLETION_PROMPT_IDS.contains(&prompt.prompt_id.as_str());
        // A second request carries the first answer's check; what passed then stays.
        let previous = serde_json::from_str::<serde_json::Value>(&prompt.message)
            .ok()
            .and_then(|message| message.get("completion_feedback").cloned());
        let passed = previous
            .iter()
            .flat_map(|feedback| feedback.as_array().into_iter().flatten())
            .filter(|entry| entry["status"] == "validated")
            .filter_map(|entry| {
                Some((
                    entry["id"].as_str()?.to_owned(),
                    entry["replacement"].as_str()?.to_owned(),
                ))
            })
            .collect::<BTreeMap<_, _>>();
        let mut proposals = vec![None; holes.len()];
        let parsed = if current {
            parse_hole_completion_response(response, holes.len(), self.config.prompt_limits).map(
                |response| {
                    for result in response.results {
                        let index = result.id()[1..]
                            .parse::<usize>()
                            .expect("verified local ID")
                            - 1;
                        let hole = holes[index];
                        let result = match passed.get(result.id()) {
                            Some(replacement) => HoleCompletionResult::Proposed {
                                id: result.id().to_owned(),
                                replacement: replacement.clone(),
                            },
                            None => result,
                        };
                        match result {
                            HoleCompletionResult::Proposed { replacement, .. } => {
                                let replacement =
                                    crate::hole_completion::without_repeated_sentence_end(
                                        base.document.source(),
                                        hole.allowed_span,
                                        replacement,
                                    );
                                proposals[index] = Some(replacement.clone());
                                patch.edits.push(HolePatchEditResponse {
                                    hole_id: hole.id.clone(),
                                    allowed_span: hole.allowed_span.into(),
                                    expected_range_digest: hole.expected_range_digest.clone(),
                                    replacement,
                                });
                                results[index]["status"] = json!("validated");
                                results[index]["reason"] = serde_json::Value::Null;
                            }
                            HoleCompletionResult::Unresolved { reason, .. } => {
                                results[index]["status"] = json!("unresolved");
                                results[index]["reason"] = json!(reason);
                            }
                        }
                    }
                },
            )
        } else if prompt.prompt_id == LEGACY_HOLE_COMPLETION_PROMPT_ID {
            // An already persisted v2 request keeps its exact wire contract. Never
            // try this decoder after a v3 parse or semantic failure.
            parse_hole_patch_response(response, self.config.prompt_limits).and_then(|legacy| {
                let expected = hole_ids.iter().collect::<BTreeSet<_>>();
                let actual = legacy
                    .edits
                    .iter()
                    .map(|edit| &edit.hole_id)
                    .collect::<BTreeSet<_>>();
                if legacy.schema_id != inku_ddl::VISIBLE_DDL_PATCH_SCHEMA_ID
                    || actual != expected
                    || actual.len() != legacy.edits.len()
                {
                    return Err(crate::prompts::PromptError::ResponseIdentityMismatch {
                        field: "edits.hole_id",
                    });
                }
                patch = legacy;
                for result in &mut results {
                    result["status"] = json!("validated");
                    result["reason"] = serde_json::Value::Null;
                }
                Ok(())
            })
        } else {
            return Err(ProtocolError::SchemaViolation);
        };
        if parsed.is_err() {
            record_hole_proposals(&mut results, &proposals, previous.as_ref());
            let report = json!({"results":results,"base_source_digest":lock.visible_source_digest,"base_compiler_lock_digest":lock.full_digest});
            self.hole_completion_check = Some(report.clone());
            self.event(events, "hole_completion_checked", report)?;
            return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
        }
        patch.edits.sort_by_key(|edit| edit.allowed_span.start_byte);
        let units = if current {
            crate::hole_completion::independent_units(&base, &holes)
        } else {
            vec![hole_ids.to_vec()]
        };
        let seed = self
            .config
            .compiler
            .composition_seed()
            .map_err(|_| ProtocolError::InvalidPolicy)?;
        let limits = self
            .config
            .compiler
            .macro_limits()
            .map_err(|_| ProtocolError::InvalidPolicy)?;
        let source_limit = self.config.prompt_limits.max_source_bytes;
        let mut accepted = Vec::new();
        let mut accepted_units = 0;
        let mut candidate = None;
        for unit in units {
            let edits = patch
                .edits
                .iter()
                .filter(|edit| unit.contains(&edit.hole_id))
                .cloned()
                .collect::<Vec<_>>();
            if edits.len() != unit.len() {
                for result in &mut results {
                    if unit.iter().any(|id| result["hole_id"] == *id)
                        && result["status"] == "validated"
                    {
                        result["status"] = json!("rejected");
                        result["reason"] = json!("dependency_unresolved");
                    }
                }
                continue;
            }
            let mut unit_patch = patch.clone();
            unit_patch.edits = edits;
            let size = unit_patch
                .edits
                .iter()
                .fold(base.document.source().len(), |size, edit| {
                    size.saturating_sub(
                        edit.allowed_span
                            .end_byte
                            .saturating_sub(edit.allowed_span.start_byte),
                    )
                    .saturating_add(edit.replacement.len())
                });
            let checked = if size > source_limit {
                Err(("source_limit", None))
            } else {
                let visible = unit_patch
                    .clone()
                    .into_visible_ddl_patch()
                    .map_err(|_| ProtocolError::SchemaViolation)?;
                validate_visible_ddl_patch_detailed(
                    &base,
                    &visible,
                    &self.config.definitions,
                    seed,
                    limits,
                )
                .map_err(|failure| (failure.diagnostic.kind(), failure.hole_id))
                .and_then(|validated| {
                    if !current || unit.len() != 1 {
                        return Ok(validated);
                    }
                    if let Some(hole) = holes.iter().find(|hole| {
                        unit.contains(&hole.id)
                            && !crate::hole_completion::standalone_repair_preserves_namespace(
                                &base,
                                &validated.compilation,
                                hole,
                            )
                    }) {
                        Err(("owner_association_changed", Some(hole.id.clone())))
                    } else {
                        Ok(validated)
                    }
                })
            };
            match checked {
                Ok(validated) => {
                    accepted_units += 1;
                    accepted.extend(unit_patch.edits);
                    candidate = Some(validated);
                }
                Err((reason, failed_id)) => {
                    for result in &mut results {
                        if unit.iter().any(|id| result["hole_id"] == *id) {
                            result["status"] = json!("rejected");
                            result["reason"] = json!(if failed_id
                                .as_ref()
                                .is_some_and(|id| result["hole_id"] != *id)
                            {
                                "dependency_rejected"
                            } else {
                                reason
                            });
                        }
                    }
                }
            }
        }
        accepted.sort_by_key(|edit| edit.allowed_span.start_byte);
        patch.edits = accepted;
        // Recompile the union once. Never search for alternate passing subsets.
        if accepted_units > 1 {
            let visible = patch
                .clone()
                .into_visible_ddl_patch()
                .map_err(|_| ProtocolError::SchemaViolation)?;
            let size = patch
                .edits
                .iter()
                .fold(base.document.source().len(), |size, edit| {
                    size.saturating_sub(
                        edit.allowed_span
                            .end_byte
                            .saturating_sub(edit.allowed_span.start_byte),
                    )
                    .saturating_add(edit.replacement.len())
                });
            let checked = if size > source_limit {
                Err("source_limit")
            } else {
                validate_visible_ddl_patch_detailed(
                    &base,
                    &visible,
                    &self.config.definitions,
                    seed,
                    limits,
                )
                .map_err(|failure| failure.diagnostic.kind())
            };
            match checked {
                Ok(validated) => candidate = Some(validated),
                Err(reason) => {
                    candidate = None;
                    for result in &mut results {
                        if result["status"] == "validated" {
                            result["status"] = json!("rejected");
                            result["reason"] = json!(reason);
                        }
                    }
                }
            }
        }
        record_hole_proposals(&mut results, &proposals, previous.as_ref());
        let report = json!({"results":results,"base_source_digest":lock.visible_source_digest,"base_compiler_lock_digest":lock.full_digest});
        self.hole_completion_check = Some(report.clone());
        self.event(events, "hole_completion_checked", report)?;
        if current
            && previous.is_none()
            && results.iter().any(|result| result["status"] == "rejected")
            && self.ask_holes_again(
                &base, &prompt, &results, &proposals, hole_ids, spent_ms, events,
            )?
        {
            return Ok(());
        }
        let Some(candidate) = candidate.filter(|_| !patch.edits.is_empty()) else {
            let detail = results
                .iter()
                .find_map(|result| result["reason"].as_str())
                .unwrap_or("holes_unresolved");
            return self.failure_with_detail(
                ProviderFailure::SemanticViolation,
                spent_ms,
                Some(detail),
                events,
            );
        };
        let candidate = VisibleDocument::from_document(&candidate.document);
        let proposal_digest = value_digest(
            "inku.pipeline-visible-patch-proposal.v1",
            &json!({"patch":patch,"candidate":candidate,"revision":DecimalU64::new(self.authority.revision())}),
        )?;
        let unread_words_not_kept: Vec<_> = patch
            .edits
            .iter()
            .filter_map(|edit| {
                let replacement = edit.replacement.to_lowercase();
                let words: Vec<_> =
                    crate::hole_completion::unread_words(&base, edit.allowed_span.into())
                        .into_iter()
                        .map(|word| word.trim().to_owned())
                        .filter(|word| {
                            !word.is_empty() && !replacement.contains(&word.to_lowercase())
                        })
                        .collect();
                (!words.is_empty()).then(|| UnreadWordsNotKept {
                    hole_id: edit.hole_id.clone(),
                    words,
                })
            })
            .collect();
        let mut event = json!({"base":self.document,"candidate":candidate,"patch":patch,"proposal_digest":proposal_digest});
        if !unread_words_not_kept.is_empty() {
            event["unread_words_not_kept"] = json!(unread_words_not_kept);
        }
        self.event(events, "visible_patch_proposed", event)?;
        self.action = None;
        self.phase = PipelinePhase::AwaitingPatchApproval {
            patch,
            candidate,
            proposal_digest,
            base_revision: DecimalU64::new(self.authority.revision()),
            unread_words_not_kept,
        };
        Ok(())
    }

    fn llm_response(
        &mut self,
        stage: LlmStage,
        response: String,
        spent_ms: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let PipelinePhase::AwaitingLlm {
            stage: expected,
            description,
            hole_ids,
            elapsed_ms,
        } = self.phase.clone()
        else {
            return Err(ProtocolError::StaleResult);
        };
        if stage != expected {
            return Err(ProtocolError::StaleResult);
        }
        let total = elapsed_ms
            .get()
            .checked_add(spent_ms)
            .ok_or(ProtocolError::InvalidPolicy)?;
        // The attempt's `timeout_ms` is the host's deadline. An answer that
        // arrived is read while the run's total budget holds, even when the
        // host measured a little past that deadline (I-733 PIPE-T1).
        if self.action.is_none() {
            return Err(ProtocolError::InvalidState);
        }
        if total > self.retry_policy(stage).total_timeout_ms.get() {
            return self.failure(ProviderFailure::TransportTimeout, spent_ms, events);
        }
        match stage {
            LlmStage::GenerateSketch => {
                let Ok(parsed) = parse_sketch_response(&response, self.config.prompt_limits) else {
                    return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
                };
                let text = parsed.supplement().map(str::to_owned);
                let state = if text.is_some() {
                    SketchState::Supplemented
                } else {
                    SketchState::NotNeeded
                };
                self.action = None;
                self.finish_sketch(
                    state,
                    text,
                    description.ok_or(ProtocolError::InternalInvariant)?,
                    serde_json::Value::Null,
                    events,
                )
            }
            LlmStage::PlaceWords => self.placement_answer(&response, total, events),
            LlmStage::GenerateTitle => {
                let Ok(parsed) = crate::work_title::parse_work_title_response(
                    &response,
                    self.config.prompt_limits,
                ) else {
                    return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
                };
                self.action = None;
                // An empty, multi-line or overlong answer leaves the work
                // without a title rather than asking again.
                let (state, text, detail) = match parsed.title() {
                    Some(title) => (
                        WorkTitleState::Generated,
                        Some(title),
                        serde_json::Value::Null,
                    ),
                    None => (
                        WorkTitleState::Fallback,
                        None,
                        json!({"failure": "unusable_title"}),
                    ),
                };
                self.finish_title(
                    state,
                    text,
                    description.ok_or(ProtocolError::InternalInvariant)?,
                    detail,
                    events,
                )
            }
            LlmStage::SelectDescriptionCatalog => {
                let prompt_id = self
                    .action
                    .as_ref()
                    .and_then(|action| action.payload["prompt"]["prompt_id"].as_str())
                    .ok_or(ProtocolError::InvalidState)?
                    .to_owned();
                let description = description.ok_or(ProtocolError::InternalInvariant)?;
                if prompt_id == crate::catalog_reading::READING_ID {
                    let record = match crate::catalog_reading::parse_reading(
                        &response,
                        &description,
                        self.config.language,
                        self.config.prompt_limits,
                    ) {
                        Ok(record) => record,
                        Err(_) => {
                            return self.failure(
                                ProviderFailure::SchemaViolation,
                                spent_ms,
                                events,
                            );
                        }
                    };
                    let empty = record.reading.empty();
                    self.event(events, "catalog_reading_ready", json!({"dropped_axes": record.dropped_axes, "dropped_colors": record.dropped_colors, "empty": empty}))?;
                    self.catalog_reading = Some(record);
                    if empty && let Some(seed) = self.config.catalog_seed {
                        let id = crate::catalog_reading::seed_choice(&self.config.catalogs, seed)
                            .ok_or(ProtocolError::InvalidPolicy)?;
                        self.select_catalog(&id, CatalogMode::AutoSelected)?;
                        let record = self
                            .catalog_reading
                            .as_mut()
                            .ok_or(ProtocolError::InternalInvariant)?;
                        record.method = Some("seed".into());
                        record.catalog_id = Some(id.clone());
                        self.event(
                            events,
                            "catalog_chosen",
                            json!({"catalog_id": id, "method": "seed", "position": null}),
                        )?;
                        return self.after_description_catalog(description, events);
                    }
                    let (prompt, order) = match crate::catalog_reading::choice_prompt(
                        &description,
                        self.catalog_reading
                            .as_ref()
                            .ok_or(ProtocolError::InternalInvariant)?,
                        &self.config.catalogs,
                        self.config.catalog_seed,
                        self.config.language,
                        self.config.prompt_limits,
                    ) {
                        Ok(value) => value,
                        Err(_) => {
                            self.select_catalog("default", CatalogMode::AutoFallbackDefault)?;
                            self.event(events, "catalog_fallback", json!({"catalog_id":"default", "catalog_mode":"auto_fallback_default", "failure":"schema_violation", "request":"choice"}))?;
                            return self.after_description_catalog(description, events);
                        }
                    };
                    self.catalog_reading
                        .as_mut()
                        .ok_or(ProtocolError::InternalInvariant)?
                        .candidate_order = order;
                    return self.begin_llm(prompt, Some(description), Vec::new(), events);
                }
                let selected =
                    match parse_catalog_selection_response(&response, self.config.prompt_limits) {
                        Ok(value) => value,
                        Err(_) => {
                            return self.failure(
                                ProviderFailure::SchemaViolation,
                                spent_ms,
                                events,
                            );
                        }
                    };
                let (id, position) = if prompt_id == crate::catalog_reading::CHOICE_ID {
                    let Some(record) = self.catalog_reading.as_ref() else {
                        return Err(ProtocolError::InvalidState);
                    };
                    let Some(index) =
                        record
                            .candidate_order
                            .iter()
                            .enumerate()
                            .find_map(|(index, _)| {
                                (selected.catalog_id == format!("k{:02}", index + 1))
                                    .then_some(index)
                            })
                    else {
                        return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
                    };
                    (record.candidate_order[index].clone(), Some(index))
                } else if prompt_id == crate::prompts::CATALOG_SELECTION_PROMPT_ID {
                    (selected.catalog_id, None)
                } else {
                    return Err(ProtocolError::InvalidState);
                };
                if self.select_catalog(&id, CatalogMode::AutoSelected).is_err() {
                    return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
                }
                if let Some(position) = position {
                    let record = self
                        .catalog_reading
                        .as_mut()
                        .ok_or(ProtocolError::InvalidState)?;
                    record.method = Some("model".into());
                    record.selected_position = Some(position);
                    record.catalog_id = Some(id.clone());
                    self.event(
                        events,
                        "catalog_chosen",
                        json!({"catalog_id": id, "method":"model", "position":position}),
                    )?;
                }
                self.after_description_catalog(description, events)
            }
            LlmStage::GenerateNormalizedDdl => {
                let plugins = crate::prompts::work_plan_plugins(&self.config.definitions);
                let (mut generated, mut plan) = match parse_stage1_response_and_plan_with_plugins(
                    &response,
                    self.config.prompt_limits,
                    self.config.language,
                    &plugins,
                ) {
                    Ok(value) => value,
                    Err(_) => {
                        return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
                    }
                };
                if let Some(plan) = plan.as_mut()
                    && self.action.as_ref().is_some_and(|a| {
                        !a.payload["prompt"]["prompt_id"].as_str().is_some_and(|id| {
                            TYPED_STAGE1_WITHOUT_PLACE_REPAIR_PROMPT_IDS.contains(&id)
                        })
                    })
                    && let issues = plan_places::repair(plan, &response, &self.config, &plugins)
                    && !issues.is_empty()
                {
                    let attempt = self
                        .action
                        .as_ref()
                        .ok_or(ProtocolError::InvalidState)?
                        .identity
                        .attempt;
                    if let Some(next) = self
                        .config
                        .stage1_retry
                        .next_budgeted_attempt(attempt, total)
                    {
                        let text = description.ok_or(ProtocolError::InternalInvariant)?;
                        let prompt = crate::prompts::with_stage1_place_feedback(
                            self.stage1_prompt(&text)?,
                            &issues,
                        )
                        .map_err(|_| ProtocolError::InvalidPolicy)?;
                        self.reissue_stage1(prompt, text, total, next, events)?;
                        self.event(
                            events,
                            "retry_scheduled",
                            json!({
                                "identity":self.action.as_ref().unwrap().identity,
                                "failure":ProviderFailure::SemanticViolation,
                                "detail":"invalid_plan_place","issues":issues
                            }),
                        )?;
                        return Ok(());
                    }
                    generated.normalized_ddl = inku_ddl::work_plan::print_work_plan_with_plugins(
                        plan,
                        self.config.language,
                        &plugins,
                    );
                }
                let candidate = self.new_document(generated.normalized_ddl)?;
                let compiled = compile_typed_ddl(
                    candidate.document()?,
                    &self.config.definitions,
                    self.config
                        .compiler
                        .composition_seed()
                        .map_err(|_| ProtocolError::InvalidPolicy)?,
                    self.config
                        .compiler
                        .macro_limits()
                        .map_err(|_| ProtocolError::InvalidPolicy)?,
                );
                if !compiled
                    .compiler_lock
                    .as_ref()
                    .is_some_and(|lock| lock.state == CompilerLockState::CanonicalReady)
                {
                    if self.stage1_fallback.is_some() {
                        return self.commit_stage1_fallback(
                            json!({
                                "failure": ProviderFailure::SemanticViolation,
                                "detail": stage1_compiler_failure_detail(&compiled),
                            }),
                            events,
                        );
                    }
                    let retry_exhausted = self
                        .config
                        .stage1_retry
                        .next_budgeted_attempt(
                            self.action
                                .as_ref()
                                .ok_or(ProtocolError::InvalidState)?
                                .identity
                                .attempt,
                            total,
                        )
                        .is_none();
                    if self.correct_stage1(
                        &compiled,
                        description.ok_or(ProtocolError::InternalInvariant)?,
                        total,
                        events,
                    )? {
                        return Ok(());
                    }
                    if retry_exhausted && self.residual_execution_preflight(&candidate) {
                        let next = proposal(
                            self.authority
                                .propose_stage1_result_commit(self.authority.revision()),
                        )?
                        .ok_or(ProtocolError::InternalInvariant)?;
                        let candidate =
                            self.with_paper_ratio(candidate, CanvasRatioWriting::ReplaceDeclared)?;
                        return self.commit_document(
                            candidate,
                            next,
                            CommitReason::Stage1ResidualExecution,
                            events,
                        );
                    }
                    return self.failure_with_detail(
                        ProviderFailure::SemanticViolation,
                        spent_ms,
                        Some(stage1_compiler_failure_detail(&compiled)),
                        events,
                    );
                }
                if self.return_ground_coloured_layers(
                    &candidate,
                    plan.as_ref(),
                    description
                        .clone()
                        .ok_or(ProtocolError::InternalInvariant)?,
                    total,
                    events,
                )? {
                    return Ok(());
                }
                self.settle_stage1(
                    candidate,
                    plan,
                    CommitReason::Stage1Generated,
                    description,
                    events,
                )
            }
            LlmStage::ReadComposition => {
                self.composition_response(&response, spent_ms, description, events)
            }
            LlmStage::ChooseLaws => self.laws_response(&response, spent_ms, description, events),
            LlmStage::ChooseColors => {
                self.colors_response(&response, spent_ms, description, events)
            }
            LlmStage::CompleteVisibleDdlHoles => {
                self.hole_response(&response, &hole_ids, spent_ms, events)
            }
            LlmStage::SelectImageCatalog => {
                self.image_catalog_response(&response, spent_ms, events)
            }
            LlmStage::WriteImageDdl
            | LlmStage::ReviewImageDdl
            | LlmStage::WriteDescriptionDdl
            | LlmStage::ReviewDescriptionDdl => {
                self.written_ddl_response(stage, &response, spent_ms, total, events)
            }
            LlmStage::ReadDescription => {
                self.description_reading_response(&response, spent_ms, events)
            }
            LlmStage::ComposeDescription => {
                self.description_composition_response(&response, total, events)
            }
        }
    }
}

/// Advance a copied execution snapshot. The host serializes calls and persists
/// source/authority compare-and-set proposals; output events never drive this function.
pub fn advance(
    snapshot: Option<PipelineSnapshot>,
    input: Envelope<PipelineInput>,
) -> Result<StepOutput, ProtocolError> {
    advance_impl(snapshot, input, None, None)
}

/// A Server's allowance travels with this call, never with the sealed snapshot.
/// Only an SVG output allowance is a transient refusal.
pub fn advance_with_svg_limit_v2(
    snapshot: Option<PipelineSnapshot>,
    input: Envelope<PipelineInput>,
    max_svg_bytes: usize,
) -> Result<(StepOutput, Option<&'static str>), ProtocolError> {
    let prior = if matches!(&input.payload, PipelineInput::Render { .. }) {
        snapshot.clone()
    } else {
        None
    };
    let mut intermediate = None;
    let output = advance_impl(
        snapshot,
        input,
        Some(max_svg_bytes),
        Some(&mut intermediate),
    )?;
    finish_svg_limited_v2(prior, output, max_svg_bytes, intermediate)
}

fn finish_svg_limited_v2(
    prior: Option<PipelineSnapshot>,
    output: StepOutput,
    max_svg_bytes: usize,
    intermediate: Option<usize>,
) -> Result<(StepOutput, Option<&'static str>), ProtocolError> {
    let measured = intermediate.map(|_| "intermediate").or_else(|| {
        output.rendered.as_ref().and_then(|rendered| {
            match inku_render::render::check_svg_limit(&rendered.svg, max_svg_bytes) {
                Err(inku_render::render::RenderError::SvgOutputTooLarge { measured, .. }) => {
                    Some(measured)
                }
                _ => None,
            }
        })
    });
    if measured.is_some() {
        let prior = prior.ok_or(ProtocolError::InternalInvariant)?;
        return Ok((
            StepOutput {
                snapshot: prior,
                events: Vec::new(),
                rendered: None,
            },
            measured,
        ));
    }
    Ok((output, None))
}

fn accept_render_result(
    output: Result<inku_render::types::RenderOutput, crate::core_boundary::BoundaryError>,
    svg_refusal: Option<&mut Option<usize>>,
) -> Result<Option<inku_render::types::RenderOutput>, ProtocolError> {
    match output {
        Ok(value) => Ok(Some(value)),
        Err(crate::core_boundary::BoundaryError::Render(
            inku_render::render::RenderError::OutputTooLarge { allowed_bytes },
        )) if svg_refusal.is_some() => {
            *svg_refusal.expect("checked") = Some(allowed_bytes);
            Ok(None)
        }
        Err(error) => Err(crate::core_boundary::render_refusal_code(&error).map_or(
            ProtocolError::SemanticViolation,
            ProtocolError::RenderRefused,
        )),
    }
}

fn advance_impl(
    snapshot: Option<PipelineSnapshot>,
    input: Envelope<PipelineInput>,
    max_svg_bytes: Option<usize>,
    svg_refusal: Option<&mut Option<usize>>,
) -> Result<StepOutput, ProtocolError> {
    input.validate("input")?;
    let previous = if matches!(&input.payload, PipelineInput::EffectResult { .. }) {
        snapshot
            .as_ref()
            .and_then(|state| match (&state.phase, &state.action) {
                (PipelinePhase::AwaitingLlm { stage, .. }, Some(action)) => {
                    Some((*stage, action.identity.attempt))
                }
                _ => None,
            })
    } else {
        None
    };
    let http = match &input.payload {
        PipelineInput::EffectResult {
            result:
                EffectResult::ProviderFailed {
                    http_status,
                    http_message,
                    ..
                },
        } => {
            let status = http_status
                .filter(|status| (100..=599).contains(status) && !(200..300).contains(status));
            let message = http_message
                .as_ref()
                .map(|message| message.chars().take(1000).collect::<String>());
            (status.is_some() || message.is_some()).then_some((status, message))
        }
        _ => None,
    };
    let finished_before = snapshot
        .as_ref()
        .map_or(0, |state| state.run_finished.len());
    let mut events = Vec::new();
    let mut rendered = None;
    let mut state = if let Some(mut state) = snapshot {
        state.identities = IdentityTable::default();
        state.validate_using(&state.identities)?;
        if input.execution_id != state.execution_id
            || input.sequence != state.sequence.checked_next()?
        {
            return Err(ProtocolError::StaleResult);
        }
        state.sequence = input.sequence;
        if matches!(state.phase, PipelinePhase::Cancelled) {
            return Err(ProtocolError::StaleResult);
        }
        match input.payload {
            PipelineInput::Start { .. } => return Err(ProtocolError::InvalidState),
            PipelineInput::Cancel => {
                state.action = None;
                state.delivery = None;
                state.stage1_fallback = None;
                state.image_fallback = None;
                state.written_counts = None;
                // A value kept for a stage's answer is valid only while that stage waits.
                state.composition = None;
                state.laws = None;
                state.colors = None;
                state.phase = PipelinePhase::Cancelled;
                state.event(&mut events, "cancelled", json!({}))?;
            }
            PipelineInput::CommitUserDdl {
                expected_revision,
                source,
            } => {
                state.editable()?;
                state.run_finished.clear();
                state.revision(expected_revision)?;
                let changed = state
                    .document
                    .as_ref()
                    .is_none_or(|document| document.source != source);
                if let Some(next) = proposal(
                    state
                        .authority
                        .propose_committed_user_ddl_mutation(expected_revision.get(), changed),
                )? {
                    let document = if let Some(current) = &state.document {
                        if source.len() > state.config.prompt_limits.max_source_bytes {
                            return Err(ProtocolError::SchemaViolation);
                        }
                        VisibleDocument {
                            source,
                            ..current.clone()
                        }
                    } else {
                        state.new_document(source)?
                    };
                    document.document()?;
                    state.commit_document(
                        document,
                        next,
                        CommitReason::UserDdlMutation,
                        &mut events,
                    )?;
                }
            }
            PipelineInput::GenerateFromDescription {
                expected_revision,
                description,
                auto_catalog,
                sketch,
                route,
                source_labels,
                composition,
                auto_title,
            } => {
                state.editable()?;
                state.run_finished.clear();
                state.revision(expected_revision)?;
                state.description(
                    description,
                    auto_catalog,
                    sketch,
                    route,
                    source_labels,
                    composition,
                    auto_title,
                    &mut events,
                )?;
            }
            PipelineInput::CompleteHoles {
                expected_revision,
                hole_ids,
            } => {
                state.editable()?;
                state.run_finished.clear();
                state.revision(expected_revision)?;
                state.complete_holes(hole_ids, &mut events)?;
            }
            PipelineInput::ApprovePatch {
                expected_revision,
                proposal_digest,
            } => {
                state.revision(expected_revision)?;
                let PipelinePhase::AwaitingPatchApproval {
                    patch,
                    candidate,
                    proposal_digest: expected,
                    base_revision,
                    ..
                } = state.phase.clone()
                else {
                    return Err(ProtocolError::InvalidState);
                };
                if expected != proposal_digest || base_revision != expected_revision {
                    return Err(ProtocolError::StaleResult);
                }
                let base = state.compilation()?;
                let visible_patch = patch
                    .into_visible_ddl_patch()
                    .map_err(|_| ProtocolError::SchemaViolation)?;
                let validated = validate_visible_ddl_patch(
                    &base,
                    &visible_patch,
                    &state.config.definitions,
                    state
                        .config
                        .compiler
                        .composition_seed()
                        .map_err(|_| ProtocolError::InvalidPolicy)?,
                    state
                        .config
                        .compiler
                        .macro_limits()
                        .map_err(|_| ProtocolError::InvalidPolicy)?,
                )
                .map_err(|_| ProtocolError::SemanticViolation)?;
                if VisibleDocument::from_document(&validated.document) != candidate {
                    return Err(ProtocolError::StaleResult);
                }
                let changed = base.document.source() != candidate.source;
                let next = proposal(
                    state
                        .authority
                        .propose_committed_user_ddl_mutation(expected_revision.get(), changed),
                )?
                .ok_or(ProtocolError::SemanticViolation)?;
                let record = record_after_patch(&base, &validated);
                state.commit_document(
                    candidate,
                    next,
                    CommitReason::UserApprovedPatch,
                    &mut events,
                )?;
                if let PipelinePhase::AwaitingVisibleDdlCommit {
                    completion_ranges, ..
                } = &mut state.phase
                {
                    *completion_ranges = (!record.is_empty()).then_some(record);
                }
            }
            PipelineInput::DeclinePatch { proposal_digest } => {
                let PipelinePhase::AwaitingPatchApproval {
                    proposal_digest: expected,
                    ..
                } = &state.phase
                else {
                    return Err(ProtocolError::InvalidState);
                };
                if *expected != proposal_digest {
                    return Err(ProtocolError::StaleResult);
                }
                state.phase = PipelinePhase::NeedsUserEdit {
                    reason: "patch_declined".into(),
                };
                state.action = None;
                state.event(
                    &mut events,
                    "needs_user_edit",
                    json!({"reason": "patch_declined"}),
                )?;
            }
            PipelineInput::EffectResult { result } => state.accept_result(result, &mut events)?,
            PipelineInput::Render { options, clip } => {
                let final_render = matches!(
                    state.phase,
                    PipelinePhase::ScoreReady | PipelinePhase::Completed
                );
                let current_safe_render = matches!(
                    state.phase,
                    PipelinePhase::AwaitingLlm {
                        stage: LlmStage::CompleteVisibleDdlHoles,
                        ..
                    } | PipelinePhase::AwaitingPatchApproval { .. }
                        | PipelinePhase::NeedsUserEdit { .. }
                        | PipelinePhase::Failed { .. }
                );
                if !final_render && !current_safe_render {
                    return Err(ProtocolError::InvalidState);
                }
                let delivery = state.delivery.as_ref().ok_or(ProtocolError::InvalidState)?;
                let output = match max_svg_bytes {
                    Some(maximum) => crate::core_boundary::render_delivery_with_svg_limit(
                        delivery,
                        options.into(),
                        &state.config.compiler,
                        clip,
                        maximum,
                    ),
                    None => crate::core_boundary::render_delivery(
                        delivery,
                        options.into(),
                        &state.config.compiler,
                        clip,
                    ),
                };
                rendered = accept_render_result(output, svg_refusal)?;
                if final_render && rendered.is_some() {
                    state.phase = PipelinePhase::Completed;
                    state.event(
                        &mut events,
                        "completed",
                        json!({"render_engine": inku_render::RENDER_ENGINE_VERSION}),
                    )?;
                }
            }
        }
        state
    } else {
        if input.sequence.get() != 0 {
            return Err(ProtocolError::StaleResult);
        }
        let PipelineInput::Start {
            variation_id,
            authoring_nonce,
            config,
            authority,
            authoring,
        } = input.payload
        else {
            return Err(ProtocolError::InvalidState);
        };
        if variation_id.is_empty() || authoring_nonce.is_empty() {
            return Err(ProtocolError::SchemaViolation);
        }
        let mut config = config;
        config.plugin_offers.clear();
        let identities = IdentityTable::default();
        config.validate_with(&identities)?;
        let execution_id = value_digest(
            "inku.pipeline-execution.v1",
            &json!({
                "variation_id": variation_id, "nonce": authoring_nonce,
                "config": config, "authority": authority,
                "request_kind": match &authoring { AuthoringInput::DirectDdl { .. } => "direct_ddl", AuthoringInput::Description { .. } => "description", AuthoringInput::Image { .. } => "image" },
            }),
        )?;
        let mut state = PipelineSnapshot {
            protocol: PROTOCOL_NAME.into(),
            version: PROTOCOL_VERSION.into(),
            execution_id,
            variation_id,
            sequence: input.sequence,
            event_sequence: DecimalU64::new(0),
            action_ordinal: DecimalU64::new(0),
            authority,
            config: *config,
            document: None,
            phase: PipelinePhase::AuthoringStarted,
            action: None,
            delivery: None,
            hole_completion_check: None,
            sketch: None,
            title: None,
            stage1_fallback: None,
            stage1_fallback_plan: None,
            composition: None,
            laws: None,
            colors: None,
            completion_ranges: None,
            placement_record: None,
            migration_placement: None,
            allow_placement: false,
            placing: None,
            laws_layers: None,
            laws_basis: None,
            laws_move: None,
            image_ddl: None,
            image_fallback: None,
            written_counts: None,
            description_ddl: None,
            catalog_reading: None,
            run_finished: Vec::new(),
            identities,
            snapshot_digest: String::new(),
        };
        state.event(
            &mut events,
            "state_entered",
            json!({"state": "authoring_started"}),
        )?;
        match authoring {
            AuthoringInput::DirectDdl {
                source,
                migration_placement,
                allow_placement,
                completion_ranges,
                placement_record,
                laws_layers,
                laws_basis,
                declare_canvas,
            } => {
                state.allow_placement = allow_placement;
                state.migration_placement = migration_placement;
                state.placement_record =
                    placement_record.filter(inku_ddl::placement_record::readable);
                if state.placement_record.is_none() {
                    state.placement_record = completion_ranges
                        .as_ref()
                        .filter(|r| !r.is_empty())
                        .map(inku_ddl::placement_record::from_legacy);
                }
                state.laws_layers = laws_layers.filter(|record| !record.is_empty());
                state.laws_basis = laws_basis;
                if matches!(
                    state.config.compiler.host.catalog_mode(),
                    CatalogMode::AutoSelected | CatalogMode::AutoFallbackDefault
                ) {
                    return Err(ProtocolError::InvalidPolicy);
                }
                let mut document = state.new_document(source)?;
                if declare_canvas {
                    document =
                        state.with_paper_ratio(document, CanvasRatioWriting::KeepDeclared)?;
                }
                let next = proposal(
                    state
                        .authority
                        .propose_committed_user_ddl_mutation(state.authority.revision(), true),
                )?
                .ok_or(ProtocolError::InternalInvariant)?;
                state.commit_document(document, next, CommitReason::DirectDdl, &mut events)?;
            }
            AuthoringInput::Description {
                description,
                auto_catalog,
                sketch,
                route,
                source_labels,
                composition,
                auto_title,
            } => state.description(
                description,
                auto_catalog,
                sketch,
                route,
                source_labels,
                composition,
                auto_title,
                &mut events,
            )?,
            AuthoringInput::Image {
                image,
                auto_catalog,
            } => state.image(image, auto_catalog, &mut events)?,
        }
        state
    };
    state.record_progress(previous, &events);
    if let (Some((stage, _)), Some((status, message))) = (previous, http) {
        let review_fallback = matches!(
            stage,
            LlmStage::ReviewDescriptionDdl | LlmStage::ReviewImageDdl
        ) && events.iter().any(|event| {
            matches!(
                event.tag.as_str(),
                "description_review_fallback" | "image_review_fallback"
            )
        });
        if review_fallback {
            state.run_finished.push(RunFinished {
                action: stage.action_name().into(),
                outcome: "fallback".into(),
                facts: BTreeMap::new(),
            });
        }
        let unmarked_fallback = events.iter().any(|event| match stage {
            LlmStage::GenerateTitle => {
                event.tag == "title_ready" && event.payload["state"] == "fallback"
            }
            LlmStage::WriteDescriptionDdl => event.tag == "description_ddl_fallback",
            LlmStage::WriteImageDdl => event.tag == "image_ddl_fallback",
            _ => false,
        });
        if unmarked_fallback
            && state.run_finished.len() > finished_before
            && let Some(finished) = state.run_finished.last_mut()
            && finished.action == stage.action_name()
        {
            finished.outcome = "fallback".into();
        }
        if state.run_finished.len() > finished_before
            && let Some(finished) = state.run_finished.last_mut()
            && finished.action == stage.action_name()
            && finished.outcome == "fallback"
        {
            if let Some(status) = status {
                finished.facts.insert("http_status".into(), json!(status));
            }
            if let Some(message) = message {
                finished.facts.insert("http_message".into(), json!(message));
            }
        }
    }
    state.seal()?;
    state.identities = IdentityTable::default();
    Ok(StepOutput {
        snapshot: state,
        events,
        rendered,
    })
}

impl PipelineSnapshot {
    fn accept_result(
        &mut self,
        result: EffectResult,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let action = self.action.as_ref().ok_or(ProtocolError::StaleResult)?;
        if *result.identity() != action.identity {
            return Err(ProtocolError::StaleResult);
        }
        match result {
            EffectResult::SketchGenerated {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::GenerateSketch, response, elapsed_ms.get(), events),
            EffectResult::WordsPlaced {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::PlaceWords, response, elapsed_ms.get(), events),
            EffectResult::TitleGenerated {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::GenerateTitle, response, elapsed_ms.get(), events),
            EffectResult::DescriptionCatalogSelected {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::SelectDescriptionCatalog,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::NormalizedDdlGenerated {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::GenerateNormalizedDdl,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::VisibleDdlHolePatchGenerated {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::CompleteVisibleDdlHoles,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::CompositionRead {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::ReadComposition,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::LawsChosen {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::ChooseLaws, response, elapsed_ms.get(), events),
            EffectResult::ColorsChosen {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::ChooseColors, response, elapsed_ms.get(), events),
            EffectResult::ImageCatalogSelected {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::SelectImageCatalog,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::ImageDdlWritten {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::WriteImageDdl, response, elapsed_ms.get(), events),
            EffectResult::ImageDdlReviewed {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(LlmStage::ReviewImageDdl, response, elapsed_ms.get(), events),
            EffectResult::ImageReviewDrawn { drawing, .. } => self.review_drawn(drawing, events),
            EffectResult::ImageReviewUndrawn { .. } => self.review_undrawn(events),
            EffectResult::DescriptionRead {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::ReadDescription,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::DescriptionComposed {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::ComposeDescription,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::DescriptionDdlWritten {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::WriteDescriptionDdl,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::DescriptionDdlReviewed {
                response,
                elapsed_ms,
                ..
            } => self.llm_response(
                LlmStage::ReviewDescriptionDdl,
                response,
                elapsed_ms.get(),
                events,
            ),
            EffectResult::ProviderFailed {
                failure,
                elapsed_ms,
                read,
                ..
            } => self.provider_failed(failure, elapsed_ms.get(), read.as_ref(), events),
            EffectResult::HostCommitFailed {
                actual_revision, ..
            } => {
                if !matches!(self.phase, PipelinePhase::AwaitingVisibleDdlCommit { .. }) {
                    return Err(ProtocolError::StaleResult);
                }
                self.action = None;
                self.phase = PipelinePhase::Failed {
                    reason: "host_commit_failed".into(),
                };
                self.event(
                    events,
                    "failed",
                    json!({"reason": "host_commit_failed", "actual_revision": actual_revision}),
                )
            }
            EffectResult::VisibleNormalizedDdlCommitted {
                supports_place_words,
                ddl_digest,
                revision,
                authority_digest,
                ..
            } => {
                let PipelinePhase::AwaitingVisibleDdlCommit {
                    document,
                    authority,
                    reason,
                    completion_ranges,
                } = self.phase.clone()
                else {
                    return Err(ProtocolError::StaleResult);
                };
                if ddl_digest != document.source_digest()
                    || revision.get() != authority.next_state.revision()
                    || authority_digest
                        != value_digest("inku.variation-authority.v1", &authority.next_state)?
                    || self.authority.revision() != authority.expected_revision
                {
                    return Err(ProtocolError::StaleResult);
                }
                self.authority = authority.next_state;
                self.document = Some(document.clone());
                self.action = None;
                if reason == CommitReason::WordsPlaced {
                    self.placement_record = self
                        .placing
                        .take()
                        .ok_or(ProtocolError::InvalidState)?
                        .record;
                }
                if reason == CommitReason::UserApprovedPatch
                    && let Some(added) = completion_ranges
                {
                    if self.placement_record.is_none() && self.completion_ranges.is_some() {
                        // A resumed older proposal already carries the complete A3 record.
                        self.completion_ranges = None;
                    }
                    inku_ddl::placement_record::append_completions(
                        &mut self.placement_record,
                        &added,
                        self.config.placement_reader.as_deref(),
                    );
                }
                // Only acknowledged visible bytes enter the actual Score compiler.
                let (delivery, raw) = match crate::core_boundary::compile_committed_keeping_typed(
                    document.document()?,
                    &self.config.definitions,
                    &self.config.compiler,
                ) {
                    Ok(compiled) => compiled,
                    Err(_) => {
                        // The source commit already happened. Retain its new revision
                        // even if compilation cannot produce a semantic artifact.
                        self.delivery = None;
                        self.phase = PipelinePhase::Failed {
                            reason: "compiler_boundary_failed".into(),
                        };
                        return self.event(
                            events,
                            "failed",
                            json!({"reason": "compiler_boundary_failed", "revision": revision}),
                        );
                    }
                };
                self.event(
                    events,
                    "typed_ddl_parsed",
                    json!({"source_digest": document.source_digest(), "revision": revision}),
                )?;
                self.settle_placements(&raw);
                let compiler_holes = delivery.compiler_lock.as_ref().filter(|lock| {
                    lock.get("hole_identities")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(|identities| !identities.is_empty())
                });
                // A DDL written from an image keeps the lines its model could
                // not mend: a completion without the image would guess them. A
                // DDL read and drawn from a description keeps them too, as its
                // prototype did.
                let completing = !matches!(
                    reason,
                    CommitReason::WordsPlaced
                        | CommitReason::UserApprovedPatch
                        | CommitReason::Stage1ResidualExecution
                        | CommitReason::ImageDdl
                        | CommitReason::DescriptionDdl
                );
                if reason == CommitReason::UserApprovedPatch {
                    if let Some(report) = self.hole_completion_check.clone() {
                        self.event(events, "hole_completion_checked", report)?;
                    }
                } else if completing && compiler_holes.is_some() {
                    let hole_ids = compiler_holes
                        .and_then(|lock| lock.get("hole_identities"))
                        .cloned()
                        .and_then(|ids| serde_json::from_value::<Vec<String>>(ids).ok())
                        .unwrap_or_default();
                    // Known holes enter the shared completion policy without a
                    // separate user command. Declines and failures do not re-enter
                    // this commit-only branch; any retry is bounded by its action.
                    self.delivery = Some(delivery);
                    if let Err(error) = self.complete_holes_over(hole_ids, Some(&raw), events) {
                        // This revision is already committed. Preserve it even if
                        // a completion prompt cannot be constructed within policy.
                        self.action = None;
                        self.phase = PipelinePhase::NeedsUserEdit {
                            reason: "hole_request_unavailable".into(),
                        };
                        return self.event(
                            events,
                            "needs_user_edit",
                            json!({
                                "reason": "hole_request_unavailable", "error": error,
                                "revision": revision,
                            }),
                        );
                    }
                    return Ok(());
                }
                if supports_place_words
                    && self.allow_placement
                    && matches!(
                        reason,
                        CommitReason::DirectDdl
                            | CommitReason::UserApprovedPatch
                            | CommitReason::UserDdlMutation
                    )
                    && self.start_placement(&raw, events)?
                {
                    self.delivery = Some(delivery);
                    return Ok(());
                }
                let has_score = delivery.score.is_some();
                self.phase = if has_score {
                    PipelinePhase::ScoreReady
                } else {
                    PipelinePhase::NeedsUserEdit {
                        reason: "compiler_diagnostics".into(),
                    }
                };
                self.delivery = Some(delivery);
                self.event(
                    events,
                    if has_score {
                        "score_finalized"
                    } else {
                        "needs_user_edit"
                    },
                    json!({"has_score": has_score}),
                )
            }
        }
    }
}

/// Empty phrases introduced by the one-time v5 conversion. User-authored
/// empty phrases are not subject to this limit.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MigrationPlacement {
    /// Quoted positions introduced by migration, eligible for a seed-only redraw.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub legacy_redraw: bool,
    pub words: Vec<String>,
    pub consumed: bool,
}

#[cfg(test)]
mod render_refusal_tests {
    use super::*;
    use crate::core_boundary::BoundaryError;

    fn refused_payload(error: BoundaryError) -> serde_json::Value {
        let refused = accept_render_result(Err(error), None).unwrap_err();
        let bytes = crate::protocol::error_bytes(refused);
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["payload"].clone()
    }

    #[test]
    fn a_refused_render_names_its_reason_and_other_failures_keep_the_old_shape() {
        let too_large = BoundaryError::Render(inku_render::render::RenderError::MarkTooLarge {
            instruction_index: 0,
        });
        assert_eq!(
            refused_payload(too_large),
            serde_json::json!({"tag": "error", "version": 1, "code": "semantic_violation",
                "reason": "mark_too_large"})
        );
        assert_eq!(
            refused_payload(BoundaryError::CompilationHasNoScore),
            serde_json::json!({"tag": "error", "version": 1, "code": "semantic_violation"})
        );
    }
}
