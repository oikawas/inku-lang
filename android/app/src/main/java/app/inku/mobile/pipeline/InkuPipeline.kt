package app.inku.mobile.pipeline

import app.inku.mobile.data.db.ManagedHistoryLinkInput
import app.inku.mobile.data.db.ManagedHistoryReplayInput
import app.inku.mobile.data.model.WorkColorSnapshot

enum class ComposeFromDdlProgress {
    Rendering,
    Saving,
}

/**
 * Render and composition seeds are numbers.
 * Retired interpretation and variation seeds are not drawing requests. `null` means
 * "not given" for every one of them, which is the server's `None`; a caller that
 * wants a specific value says so.
 *
 * `Long` rather than `Int` because the server's own values do not fit one:
 * `new_render_seed()` is `secrets.randbits(53)`, and a historical saved seed
 * may be a full unsigned 64-bit integer. It is held here as the same bits and printed unsigned
 * wherever it becomes part of a hash key, so it agrees with Python's int.
 */
data class PaintRequest(
    val description: String,
    val originalText: String = description,
    val stage1Model: String,
    val stage2Model: String,
    val colorCatalogId: String,
    val canvasAspect: String,
    val autoRepair: Boolean,
    val litertStage1PromptOptimization: Boolean = false,
    val renderSeed: Long? = null,
    val compositionSeed: Long? = null,
    /** Present only when selecting another composition for a layout candidate. */
    val recomposeMode: RecomposeMode? = null,
    val placementRecordJson: String? = null,
    val allowPlacement: Boolean = false,
    val reposition: List<Int>? = null,
    /**
     * The instruction language the caller asks for, with the server's key name
     * (`instruction_lang`) and the server's three requestable words: `ja`, `en`
     * or `auto`. `null` is "the caller did not say", which is the server's
     * `None` -- `normalize_instruction_lang` turns both into the default.
     *
     * This is the request, not the answer: what the drawing was made in comes
     * back as [PaintResult.instructionLangResolved], because those are two
     * quantities and the server stores them in two columns.
     */
    val instructionLang: String? = null,
    /**
     * The language the interface is speaking, with the server's key name
     * (`ui_lang`).
     *
     * It is not the language the work is drawn in and it does not override
     * [instructionLang]: the server only consults it when the request asked for
     * `auto` and the text names neither script, and then it stands in as the
     * fallback (`api_core/common.py:68-70`). The web sends it on every paint
     * (`+page.svelte:2840`) alongside a constant `instruction_lang: 'auto'`
     * (`:329`). `null` is "the caller did not say", which the server reads the
     * same way it reads `"fr"` -- as Japanese.
     */
    val uiLang: String? = null,
    /**
     * 写生 (Stage 0.5). The server's three request fields in one value
     * (`render.py:333-336`). The default is the layer switched off, which is
     * `sketch: bool = Field(default=False)` there: a caller that says nothing
     * gets the plain path, and it is the screen that carries the author's
     * default of `fine`.
     */
    val sketch: SketchInput = SketchInput(),
    val readAndDraw: Boolean = false,
    val descriptionComposition: Boolean = false,
    /**
     * The process words (P9, 2026-12-06), as the server's `RunOptions.kotei`:
     * a new work sends the tab's default; null takes the parent's record
     * ([parentHistoryId]) and is off without a parent. Read with
     * [readAndDraw] only.
     */
    val kotei: Boolean? = null,
    val placement: PositionNotation = PositionNotation.Words,
    val compositionForm: String? = null,
    val compositionMainLaw: String? = null,
    /** The thesis the picture is composed to; the form and the laws are decided again to fit it. */
    val compositionThesis: String? = null,
    val descriptionReview: Boolean = readAndDraw,
    val workColorSnapshot: WorkColorSnapshot? = null,
    val renderWild: Boolean? = null,
    /** Saved work being forked; null creates an unrelated new variation. */
    val parentHistoryId: String? = null,
    /** Durable shared-core execution returned by [InterpretResult]. */
    val executionId: String? = null,
    val inputProvenance: app.inku.mobile.data.model.CameraInputProvenance? = null,
    /** Definitions read from an `inku.ddl-export.v2` file; used by a new work only. */
    val importedPlugins: List<ImportedPluginDefinition> = emptyList(),
    /** False for a refinement candidate: no drawing of the run is saved until the author keeps it. */
    val saveHistory: Boolean = true,
    /** The author's answer when a declared ratio differs from this paper. */
    val canvasFit: String? = null,
    val historyInput: String? = null,
    val historySourceText: String? = null,
    /**
     * False never writes the paper's ratio into the DDL: a plugin package's
     * example drawing (Swift `PluginPackageRepository.check`, `declareCanvas = false`).
     * True declares it for a new work without a parent only.
     */
    val declareCanvas: Boolean = true,
) {
    /**
     * The one model that draws both stages (2026-09-30, the author): the Stage 1
     * model, else the Stage 2 one, as the server resolves a request
     * (`pipeline_product.py`). A request that still names two -- a refinement of
     * a work drawn before the stages shared a model -- keeps its Stage 1 model.
     */
    val drawingModel: String get() = drawingModelOf(stage1Model, stage2Model)
}

/** The rule of [PaintRequest.drawingModel], for a save that records the models it drew with. */
fun drawingModelOf(stage1Model: String, stage2Model: String): String = stage1Model.ifBlank { stage2Model }

/**
 * [renderSeed] is what the drawing was actually performed with, not what was
 * asked for: the request may leave it out, and the layer above the renderer
 * allocates one, the way `_render_with_metadata` does (`rendering.py:294`). The
 * composition and interpretation seeds are carried back so the save can record them.
 */
data class PaintResult(
    val originalInput: String,
    val normalizedDdl: String?,
    val scoreJson: String,
    val displaySvg: String,
    val renderMetadataJson: String,
    val renderHash: String,
    val renderHashShort: String,
    val renderSeed: Long? = null,
    val compositionSeed: Long? = null,
    val recomposition: RecompositionInfo? = null,
    val interpretationSeed: String? = null,
    val seedText: String? = null,
    /**
     * What was asked for and what it resolved to, carried back so the save can
     * write both columns (`db.py:2088-2089`). The requested one is the word the
     * caller used -- `auto` stays `auto` here -- and the resolved one is the
     * language the prompts were actually chosen with.
     *
     * Both are `null` on a path that read no prompt at all. The server resolves
     * the language at exactly the three endpoints that run a stage plus the demo
     * one (`render.py:1317`, `:1486`, `:1735`, `public.py:241`); replaying a
     * Score is not among them, and its columns are NULL rather than a language
     * nobody chose.
     */
    val instructionLangRequested: String? = null,
    val instructionLangResolved: String? = null,
    /**
     * 写生 (Stage 0.5), as the row records it (`render.py:1917-1922`,
     * `:1975-1977`).
     *
     * [sketchText] and [sketchGrain] are what the *layer produced*, and they are
     * absent when the layer fell back: a fallback carries the description
     * itself, and writing that into the prose column would make a work that
     * never went through the layer indistinguishable from one that did.
     * [sketchState] is present on every path, and it is the only trace a
     * fallback leaves -- which is the point of having a state column at all.
     */
    val sketchText: String? = null,
    val sketchGrain: String? = null,
    val sketchState: String? = null,
    val drawRoute: String? = null,
    val sketchRequested: Boolean? = null,
    val compositionRequested: Boolean? = null,
    /** The core's `kotei_requested` (P9): what took effect, null for a picture or a direct DDL. */
    val koteiRequested: Boolean? = null,
    val managedHistoryLink: ManagedHistoryLinkInput? = null,
    val managedHistoryReplay: ManagedHistoryReplayInput? = null,
    val managedCanvasFit: app.inku.mobile.data.db.ManagedCanvasFitInput? = null,
    val managedToolChange: app.inku.mobile.data.db.ManagedToolChangeInput? = null,
    val managedGroundVariant: app.inku.mobile.data.db.ManagedGroundVariantInput? = null,
    val managedMove: app.inku.mobile.data.db.ManagedMoveInput? = null,
    val pipelineView: PipelineView? = null,
    val inputProvenance: app.inku.mobile.data.model.CameraInputProvenance? = null,
    val ddlSourceOrigin: String? = null,
    val rowFactsJson: String? = null,
)

data class InterpretResult(
    val originalInput: String,
    val normalizedDdl: String,
    val instructionLangRequested: String? = null,
    val instructionLangResolved: String? = null,
    val tokensIn: Int? = null,
    val tokensOut: Int? = null,
    val fallbackUsed: Boolean = false,
    val fallbackReasons: List<String> = emptyList(),
    /**
     * 写生 (Stage 0.5), which runs here and nowhere else on a describe-screen
     * submit: this is the step that reads the description. The server's
     * `/api/interpret` answers the same way (`render.py:1558-1560`), and the
     * caller hands these straight to the composing step so the layer is not
     * asked twice for a prose it cannot reproduce.
     *
     * [sketchText] and [sketchGrain] are absent when the layer fell back;
     * [sketchState] is always present and is the only trace that leaves.
     */
    val sketchText: String? = null,
    val sketchGrain: String? = null,
    val sketchState: String? = null,
    val executionId: String? = null,
)

/**
 * [renderSeed] is the seed the performance is drawn with. The server passes it
 * as an argument to `renderer.render` (`renderer.py:2990`) rather than hiding it
 * in the Score, and the caller has already decided on a value by then; a `null`
 * here falls back to a seed the Score carries, which is how a saved work replays.
 */
data class RenderRequest(
    val scoreJson: String,
    val colorCatalogId: String,
    val canvasAspect: String,
    val svgProfile: String,
    val renderSeed: Long? = null,
    // engine 23: the seed the placement follows, split off the performance
    // seed. It travels beside the score rather than inside it, the way
    // `renderer.render(..., composition_seed=...)` takes it on the server.
    val compositionSeed: Long? = null,
    val workColorSnapshot: WorkColorSnapshot? = null,
    /** Explicit host render option. `null` keeps historical Score fallback semantics. */
    val wild: Boolean? = null,
    val maxSvgBytes: Long = app.inku.mobile.render.SvgOutputLimit.DEFAULT_BYTES,
)
