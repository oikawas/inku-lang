package app.inku.mobile.ui

import android.app.Application
import app.inku.mobile.pipeline.PlacementSubmission
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.SystemClock
import app.inku.mobile.ui.export.SETTING_KEY_SHARE_CARD
import app.inku.mobile.ui.export.ShareCardSettings
import app.inku.mobile.ui.export.WatermarkSettings
import app.inku.mobile.ui.settings.DrawDefaultEntry
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.DrawDefaultsState
import app.inku.mobile.ui.settings.IMAGE_CANVAS_MATCH_ID
import app.inku.mobile.ui.settings.SETTING_KEY_DRAW_DEFAULTS
import app.inku.mobile.ui.settings.SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK
import app.inku.mobile.ui.settings.resolveImageCanvasAspect
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.inku.mobile.InkuApplication
import app.inku.mobile.ui.i18n.InkuFailure
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.theme.ThemePreference
import app.inku.mobile.ui.i18n.inkuError
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.ExportTemplateEntity
import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.data.model.CompatibilityConstants
import app.inku.mobile.data.DdlExport
import app.inku.mobile.data.DdlSource
import app.inku.mobile.data.model.CameraInputProvenance
import app.inku.mobile.data.model.cameraInputProvenance
import app.inku.mobile.data.model.CameraInputOrigin
import app.inku.mobile.data.lineage.LineageDeclaration
import app.inku.mobile.data.lineage.LineageGraphNode
import app.inku.mobile.data.lineage.LineageGraphResult
import app.inku.mobile.data.lineage.WorkLineageGenerations
import app.inku.mobile.data.lineage.SubmitDerivationKind
import app.inku.mobile.data.refinement.ComparisonPlanner
import app.inku.mobile.data.refinement.MODEL_COMPARISON_MODE
import app.inku.mobile.data.refinement.PaintSeeds
import app.inku.mobile.data.refinement.RefinementElement
import app.inku.mobile.data.refinement.RefinementParent
import app.inku.mobile.data.refinement.RefinementPlan
import app.inku.mobile.data.refinement.RefinementPlanner
import app.inku.mobile.llm.DefaultModelDownloads
import app.inku.mobile.llm.ModelProviderHttpException
import app.inku.mobile.llm.CameraDescriptionRequest
import app.inku.mobile.llm.CameraDescriptionPrompts
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.pipeline.ImportedPluginDefinition
import app.inku.mobile.pipeline.drawingModelOf
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.RecomposeMode
import app.inku.mobile.pipeline.LayoutUnavailable
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.PipelineInteractionRequired
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.pipeline.SketchInput
import app.inku.mobile.pipeline.ImageDdlInputs
import app.inku.mobile.pipeline.PreparedImageDdlInput
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.pipeline.Sketches
import app.inku.mobile.pipeline.ProviderAttempt
import app.inku.mobile.ui.camera.CameraCaptureFileStore
import app.inku.mobile.ui.camera.CameraOriginalPhotoStore
import app.inku.mobile.ui.camera.CameraCaptureRequest
import app.inku.mobile.ui.camera.CameraCaptureState
import app.inku.mobile.ui.camera.CameraFailure
import app.inku.mobile.ui.camera.CameraDrawRouting
import app.inku.mobile.ui.camera.CameraImageDdl
import app.inku.mobile.ui.camera.ModelReadinessIssue
import app.inku.mobile.ui.camera.modelReadinessIssue
import app.inku.mobile.ui.camera.clearCameraOrigin
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs
import org.json.JSONArray
import org.json.JSONObject

const val DefaultDemoSeedPhrase = "世界の人と動物、自然と都市を主題として96文字の短文を作って。感情豊かに、季節や、人生と人のつながり、人生、世代、神。色々な観点から。"
const val DemoCanvasAspectId = CanvasAspects.DEFAULT_ID
/** Bookkeeping the demo loop puts in front of the prose it saves. */
const val DemoHistoryInputPrefix = "[demo] "

/** The prose that determines a history row's parent description. */
internal fun sourceTextOf(item: HistoryItemEntity): String =
    trimDescription(item.sourceText ?: item.originalInput)

/** Compare the prose actually used for drawing, choosing source_text when present. */
internal fun descriptionChanged(prompt: String, parent: HistoryItemEntity): Boolean =
    trimDescription(prompt) != sourceTextOf(parent)

const val SETTING_KEY_MASCOT_KIND = "mascot_kind"
const val SETTING_KEY_UI_LANGUAGE = "ui_lang"
const val SETTING_KEY_UI_TEXT_SCALE = "ui_text_scale"
const val SETTING_KEY_UI_THEME = "ui_theme"
const val SETTING_KEY_CAPTION_VISIBLE = "caption_visible"
const val SETTING_KEY_CAPTION_VERTICAL = "caption_vertical"
const val SETTING_KEY_CAPTION_POSITION = "caption_position"
const val SETTING_KEY_DRAW_MOTION_ENABLED = "draw_motion_enabled"
const val SETTING_KEY_CLIPBOARD_IMAGE_HEIGHT = "clipboard_image_height"
const val SETTING_KEY_LAST_BACKUP_AT = "last_backup_at"
/**
 * The library's "by description" order, as Web's `inku-history-description-order`
 * and Swift's `libraryDescriptionOrder`: `{"value": "composition" | "model" | "chronological"}`.
 */
const val SETTING_KEY_HISTORY_DESCRIPTION_ORDER = "history_description_order"
val UI_TEXT_SCALE_CHOICES: List<Float> = listOf(0.9f, 1f, 1.1f, 1.2f, 1.3f)

private fun normalizeUiTextScale(scale: Float): Float =
    if (scale.isFinite()) UI_TEXT_SCALE_CHOICES.minBy { abs(it - scale) } else 1f

/** 「推敲要素の選択は前回値をブラウザに記憶する」-- here, the device remembers it. */
const val SETTING_KEY_REFINEMENT_ELEMENT = "refinement_element"
const val SETTING_KEY_DISPLAY_SAFE_MARGINS = "display_safe_margins"

/**
 * Swift `showTooltips` (DisplaySettings.swift:37) and Web `tooltips_enabled`
 * (session/state.svelte.ts:114-115): `{"enabled": bool}`, on for one who never chose.
 * Off, no tooltip opens on a long press.
 */
const val SETTING_KEY_SHOW_TOOLTIPS = "show_tooltips"
const val SETTING_KEY_DEVELOPER_MODE = "developer_mode"

/** [SETTING_KEY_SHOW_TOOLTIPS] read back: anything unreadable is the default, on. */
internal fun parseShowTooltips(json: String?): Boolean =
    json?.let { runCatching { JSONObject(it).optBoolean("enabled", true) }.getOrNull() } ?: true

/** What [SETTING_KEY_SHOW_TOOLTIPS] stores. */
internal fun showTooltipsSetting(enabled: Boolean): String = JSONObject().put("enabled", enabled).toString()

/**
 * Web's `generation_info_token_detail` (`generation-info-tokens.ts`): whether
 * the generation information shows a row for each step under the token total.
 * Off for one who never chose, as Web's default is (I-762).
 */
const val SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL = "generation_info_token_detail"
/**
 * Wild (engine 12), one switch for every new drawing. web keeps it as
 * `inku-wild` and states it on every fresh paint (`features/wild/render.ts`).
 */
const val SETTING_KEY_RENDER_WILD = "render_wild"

/**
 * The purposes the author ticked per published model, as Server's
 * `model_purposes`: `{"<connection>": {"<model id>": ["llm", "vision"]}}`.
 */
const val SETTING_KEY_MODEL_PURPOSES = "model_purposes"

/** [SETTING_KEY_MODEL_PURPOSES] read back; anything unreadable is no tick at all. */
internal fun parseModelPurposes(json: String?): Map<String, Map<String, List<String>>> = runCatching {
    val root = JSONObject(json ?: "{}")
    root.keys().asSequence().associateWith { provider ->
        val models = root.getJSONObject(provider)
        models.keys().asSequence().associateWith { model ->
            val array = models.getJSONArray(model)
            (0 until array.length()).map(array::getString).filter { it == "llm" || it == "vision" }
        }
    }
}.getOrDefault(emptyMap())
/** Said by every generating entry point that refuses while candidates are drawn. */
val REFINEMENT_IN_PROGRESS: (InkuStrings) -> String = { it.refinementInProgress }
/** Up to four explicitly chosen models, each used for both stages (SPEC §7.8). */
const val MAX_COMPARE_SELECTION = 4
val MODEL_SELECT_PROMPT: (InkuStrings) -> String = { it.comparisonModelSelectPrompt }
val MODEL_CHOICE_BLOCKED: (InkuStrings) -> String = { it.comparisonModelChoiceBlocked }
private const val MaxBatchItems = 100
private const val MaxDemoCycles = 100

// The magnification range web offers in `CanvasPanel.svelte:45-51`. The port
// takes the same numbers rather than a phone-sized guess: the same work has to
// be readable to the same depth on both.
const val CANVAS_ZOOM_MIN = 0.25f
const val CANVAS_ZOOM_MAX = 10.0f

/** The whole work on screen. Only the full screen leaves it. */
const val CANVAS_FIT_ZOOM = 1.0f

/** Float slack for "is it back at fit", which a pinch never lands on exactly. */
const val CANVAS_ZOOM_EPSILON = 0.01f

/**
 * The description field is held by the DDL. web's rule
 * (`features/work/state.svelte.ts`): a saved work answers with its lock mark
 * ([InkuUiState.historyDescriptionLocked]), which also holds a work derived from
 * an edited DDL without reading the description again; before a work is
 * saved, its authoring variation's authority decides.
 */
val InkuUiState.descriptionLocked: Boolean
    get() = historyAuthorityLoading || (!descriptionForkRequested &&
        (historyDescriptionLocked
            ?: (pipelineView?.authority == "ddl_authoritative" || historyAuthority == "ddl_authoritative")))

internal fun onpuBlockedReason(state: InkuUiState, work: HistoryItemEntity?, strings: InkuStrings): String? = when {
    state.isRunning -> strings.tooltipCanvasListenDrawing
    state.refinementPreviewId != null || work == null -> strings.tooltipCanvasListenUnsaved
    work.trashed -> strings.tooltipCanvasListenTrashed
    else -> null
}

data class ProviderModelFetchState(
    val message: String,
    val loading: Boolean = false,
    val failed: Boolean = false,
)

data class InkuUiState(
    val developerMode: Boolean = false,
    val onpuPlaying: Boolean = false,
    val onpuPreparing: Boolean = false,
    val prompt: String = "",
    val ddl: String = "",
    val placementDraft: String? = null,
    val ddlRangePreview: DdlRangePreview? = null,
    val ddlEditedAfterGeneration: Boolean = false,
    val confirmDdlOverwrite: Boolean = false,
    val canvasFitQuestion: app.inku.mobile.data.model.CanvasFitQuestion? = null,
    val pipelineView: PipelineView? = null,
    val historyAuthority: String? = null,
    /**
     * The selected saved work's description lock (`DescriptionLock`), or `null`
     * while there is no saved work to answer for or its mark could not be read.
     */
    val historyDescriptionLocked: Boolean? = null,
    val historyAuthorityLoading: Boolean = false,
    val descriptionForkRequested: Boolean = false,
    val batchText: String = "赤い円を5個、横に並べる\n黒いガッシュの線を3本、斜めに置く\n緑の四角を12個、散らす",
    val batchPromptHistory: List<String> = emptyList(),
    val batchTotal: Int = 0,
    val batchCurrent: Int = 0,
    val batchStartedAt: Long? = null,
    val batchSuccess: Int = 0,
    val batchFailures: List<BatchFailure> = emptyList(),
    val batchActiveLine: Int? = null,
    val batchActiveDdl: String? = null,
    val batchActiveElapsedMs: Long? = null,
    val batchLatestHashShort: String? = null,
    val batchRetryLimit: Int = 0,
    val batchRetryRound: Int = 0,
    val batchCanRetry: Boolean = false,
    val demoSeed: String = DefaultDemoSeedPhrase,
    val demoIntervalSeconds: Int = 30,
    val demoGeneratedPrompt: String = "",
    val demoGeneratedDdl: String? = null,
    val demoCurrentCatalogId: String? = null,
    val demoWaitingSeconds: Int? = null,
    val demoCurrentElapsedMs: Long? = null,
    val demoTotalElapsedMs: Long = 0L,
    val demoRenderCount: Int = 0,
    val modelLicenseAccepted: Boolean = false,
    val modelDownloadState: String = "not downloaded",
    val modelAssets: List<ModelAssetEntity> = emptyList(),
    val providerSettings: List<ProviderSettingEntity> = emptyList(),
    val chatGptPlan: app.inku.mobile.llm.ChatGptPlanView = app.inku.mobile.llm.ChatGptPlanView(),
    val providerModelCandidates: Map<String, List<String>> = emptyMap(),
    val modelCatalog: app.inku.mobile.data.ModelCatalog = app.inku.mobile.data.ModelCatalog.EMPTY,
    val modelCatalogObservations: Map<String, app.inku.mobile.data.ModelCatalogObservation> = emptyMap(),
    val providerModelFetchStates: Map<String, ProviderModelFetchState> = emptyMap(),
    val exportTemplates: List<ExportTemplateEntity> = emptyList(),
    val activeModelDownloadId: String? = null,
    val selectedModelId: String = app.inku.mobile.llm.ModelRoutingDefaults.stage1,
    val selectedStage2ModelId: String = app.inku.mobile.llm.ModelRoutingDefaults.stage2,
    val modelSelectionOpen: Boolean = false,
    val catalogSelectionOpen: Boolean = false,
    val canvasSelectionOpen: Boolean = false,
    val selectedCatalogId: String = "default",
    val selectedCanvasAspect: String = "square",
    val selectedHistory: HistoryItemEntity? = null,
    /** Saved parent retained across description stops until the first successful history save. */
    val pendingDescriptionParent: HistoryItemEntity? = null,
    /** Work being shown to someone from the Works gallery, separate from the editing selection. */
    val presentationHistory: HistoryItemEntity? = null,
    /** Gallery order at the moment presentation began (including search and favorite filters). */
    val presentationSequence: List<String> = emptyList(),
    // web's `lineageDetached` (+page.svelte:515). While it is up, the work on
    // screen is shown but not inherited from: the next save becomes a root.
    val lineageDetached: Boolean = false,
    // The graph around the work on screen. Held rather than derived, because it
    // is read from the database and web refetches it on the same occasions
    // (+page.svelte:4556): opening the lineage, and picking a node in it.
    val lineageGraph: LineageGraphResult? = null,
    val lineageLoading: Boolean = false,
    // The lineage tab's map (全体図), web's `browsingState.overviewOpen`. Held
    // here rather than on the screen so back can close it before it leaves the
    // tab, as Esc does on the Web (Build 1592).
    val lineageOverviewOpen: Boolean = false,
    val historySearchQuery: String = "",
    val historyStarredOnly: Boolean = false,
    val historyRevisionOnly: Boolean = false,
    /**
     * The library's model filter (Web `historyModelFilter`, 2026-12-08): null
     * lists every model. Not kept between visits, like the star and revision
     * filters, and, like them, kept but not applied while the trash is shown.
     */
    val historyModelFilter: app.inku.mobile.ui.home.LibraryModelFilter? = null,
    val canvasSearchOpen: Boolean = false,
    val canvasSearchQuery: String = "",
    val canvasSearchBusy: Boolean = false,
    val canvasSearchFailed: Boolean = false,
    val canvasSearchResultIds: List<String> = emptyList(),
    /** The works screen lists the trash instead of the works. */
    val historyTrashView: Boolean = false,
    /**
     * What a trash, restore or permanent delete just did, said where it was
     * done: 「操作結果を明示する」(SPEC, the lineage card's ゴミ箱).
     */
    val workNotice: String? = null,
    val displaySafeMarginsEnabled: Boolean = false,
    /** [SETTING_KEY_SHOW_TOOLTIPS]. */
    val showTooltips: Boolean = true,
    val pngAlphaWhite: Boolean = false,
    val watermarkSettings: WatermarkSettings = WatermarkSettings(),
    val shareCardSettings: ShareCardSettings = ShareCardSettings(),
    /** [SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL]: the token rows of each step in the generation information. */
    val generationInfoTokenDetail: Boolean = false,
    val maxSvgMiB: Int = app.inku.mobile.render.SvgOutputLimit.DEFAULT_MIB,
    val saijikiOpen: Boolean = false,
    // Whether the description is being written. The bottom bar reads it: while
    // the keyboard is up, the four destinations give their place to the one
    // action the writing is heading for.
    val descriptionFocused: Boolean = false,
    val descriptionEditing: Boolean = false,
    /** Contextual work operations never replace the new-work draft. */
    val workContextId: String? = null,
    val workActionsTarget: HistoryItemEntity? = null,
    val workSketchTarget: HistoryItemEntity? = null,
    val compositionFormTarget: HistoryItemEntity? = null,
    val workPlaceTarget: HistoryItemEntity? = null,
    val ddlEditorOpen: Boolean = false,
    /** The 指示書から新規作成 window and its own draft; `null` while it is closed. */
    val ddlNew: DdlNewDraft? = null,
    val cameraCaptureState: CameraCaptureState = CameraCaptureState.Idle,
    val cameraSourcePhotoPath: String? = null,
    val bundledPluginsEnabled: Boolean = true,
    /** Counts the plugin package changes (add, delete, switch), so the editor reads its words again. */
    val pluginPackagesRevision: Int = 0,
    /**
     * Definitions read with an `inku.ddl-export.v2` file. Empty on the studio's
     * own state: a file is read into the new-instructions window's draft
     * ([DdlNewDraft]), and only the copy that window hands to the draw carries them.
     */
    val importedPlugins: List<ImportedPluginDefinition> = emptyList(),
    val isDrawing: Boolean = false,
    val message: String? = null,
    val tab: AppTab = AppTab.History,
    val settingsPane: SettingsPane = SettingsPane.Home,
    val settingsReturnTab: AppTab = AppTab.History,
    val historyDisplayMode: HistoryDisplayMode = HistoryDisplayMode.Grid,
    val historySortOrder: HistorySortOrder = HistorySortOrder.NewestFirst,
    val historySelectionMode: Boolean = false,
    val historySelectedIds: Set<String> = emptySet(),
    val composeMode: ComposeMode = ComposeMode.Write,
    val renderTab: RenderTab = RenderTab.Artwork,
    val uiMode: String = "full",
    val uiLanguage: UiLanguage = UiLanguage.DEFAULT,
    val uiTextScale: Float = 1f,
    val uiTheme: ThemePreference = ThemePreference.System,
    val captionVisible: Boolean = true,
    val captionVertical: Boolean = false,
    val captionPosition: CaptionPosition = CaptionPosition.Left,
    val drawMotionEnabled: Boolean = true,
    val clipboardImageHeight: Int = 1080,
    val historyGroupMode: HistoryGroupMode = HistoryGroupMode.None,
    val historyDescriptionOrder: app.inku.mobile.ui.home.DescriptionOrder = app.inku.mobile.ui.home.DescriptionOrder.Composition,
    val historyRootById: Map<String, String> = emptyMap(),
    val lastBackupAt: Long? = null,
    val quickDrawSheetOpen: Boolean = false,
    val quickDrawText: String = "",
    val quickDrawStartedText: String? = null,
    val quickDrawActive: Boolean = false,
    val quickDrawWaitVisible: Boolean = false,
    val quickDrawFailure: String? = null,
    val quickDrawNeedsReview: Boolean = false,
    val quickDrawCompletionId: String? = null,
    /**
     * Why the camera button stopped before the camera opened, shown on the
     * works library (which shows no `message`) until dismissed or the next try.
     */
    val homeNotice: String? = null,
    val quickDrawHapticSerial: Int = 0,
    val mascotKind: String = "incu",
    val canvasZoom: Float = 1.0f,
    val canvasPanX: Float = 0f,
    val canvasPanY: Float = 0f,
    val canvasPresentationMode: Boolean = false,
    val renderWild: Boolean = false,
    /** The field's own [renderWild] while a stopped run of a saved work shows that run's (`withRunWild`). */
    val ownRenderWild: Boolean? = null,
    val drawRoute: DrawRoute = DrawRoute.ReadAndDraw,
    val descriptionComposition: Boolean = false,
    val sketchMode: SketchMode = SketchMode.On,
    // 推敲 (SPEC :614). The element is one value, never a set: the radio is
    // exclusive because a lineage edge has one cause.
    val refinementOpen: Boolean = false,
    val refinementParent: HistoryItemEntity? = null,
    val toolChangeOpen: Boolean = false,
    val toolChangeMode: app.inku.mobile.data.refinement.ToolChangeMode = app.inku.mobile.data.refinement.ToolChangeMode.Uniform,
    val refinementElement: RefinementElement = RefinementElement.Layout,
    val refinementLayoutMode: RecomposeMode = RecomposeMode.Principled,
    val refinementCount: Int = 1,
    /**
     * How many candidates the running round draws. The colour change draws
     * every other catalogue and a comparison every chosen model, so the
     * progress lanes count this rather than [refinementCount].
     */
    val refinementPlannedCount: Int = 0,
    val refinementRoundStartCount: Int = 0,
    val refinementBusy: Boolean = false,
    val refinementRunningModel: String? = null,
    // 「開始3秒後から共通デザインの停止ボタンでAPI要求を中断できる」.
    val refinementCanAbort: Boolean = false,
    val refinementStatus: String? = null,
    val refinementWildOverride: Boolean? = null,
    val colorArrangementExhausted: Boolean = false,
    val groundCurrentLabel: String? = null,
    val refinementCandidates: List<RefinementCandidate> = emptyList(),
    // The candidate on the canvas that has not been saved. Drawing on from here
    // has to put it in the lineage first (SPEC :2105).
    val refinementPreviewId: String? = null,
    // Something unsaved is about to be dropped and the author is asked first.
    val discardConfirm: DiscardConfirm? = null,
    // The work is shown in the experimental 3D view (Web's `viewMode`). Kept in
    // memory while moving between works and in and out of the full screen.
    val canvas3d: Boolean = false,
    // 検分 (SPEC :616). The model comparison is a sub-view beside 調整 rather
    // than a screen of its own, and it shares every field above: the
    // candidates, the busy flag, the stop and the save are the refinement's.
    val refinementSubview: RefinementSubview = RefinementSubview.Adjust,
    val modelCompareSelectedModels: List<String> = emptyList(),
    val modelCompareFailedModels: Map<String, String> = emptyMap(),
    val replayOpen: Boolean = false,
    val replayBusy: Boolean = false,
    val replaySaving: Boolean = false,
    val replaySavedHistoryId: String? = null,
    val replayError: String? = null,
    val replayComparison: app.inku.mobile.data.refinement.ReplayComparison? = null,
    /** [SETTING_KEY_MODEL_PURPOSES]: which published models serve LLM and which Vision. */
    val modelPurposes: Map<String, Map<String, List<String>>> = emptyMap(),
    val drawDefaults: DrawDefaultsState = DrawDefaultsState(),
    val imageUploadNoticeAcknowledged: Boolean = false,
    val pendingImageUploadConfirm: PendingImageUploadAction? = null,
    val imageTabSelection: ImageTabSelection? = null,
    val imageTabProvenance: String = "",
    /**
     * The author typed in the source note (Swift `imageProvenanceTyped`, Web
     * `imageProvenanceTyped`): a chosen picture then leaves the note alone.
     */
    val imageTabProvenanceTyped: Boolean = false,
    /** [SETTING_KEY_IMAGE_PROVENANCE]. */
    val imageProvenanceOptions: ImageProvenanceOptions = ImageProvenanceOptions(),
    val imageTabCanvasAspect: String = IMAGE_CANVAS_MATCH_ID,
    val imageTabCatalogId: String = "default",
    val imageTabModelId: String = "",
    val imageTabLoading: Boolean = false,
    /** A drawing or a refinement of the phone screens runs (`PhoneSession.begin`). */
    val phoneRunning: Boolean = false,
    /** The work the exhibit shows; its Onpu goes on while no other screen is told of the work. */
    val phoneExhibitId: String? = null,
) {
    /**
     * Whether any operation is running.
     *
     * web has no such flag: every running operation renders `RunStatus.svelte`
     * itself, so the condition is spread over the components. The port needs the
     * union in one place, because Android shows one status row for the whole
     * screen. `isDrawing` covers the single draw, the batch, the demo and the
     * DDL editor's draw; `refinementBusy` covers the lineage's refinement and
     * the model and language comparisons.
     */
    val isRunning: Boolean get() = isDrawing || refinementBusy || replayBusy || replaySaving || phoneRunning
}

/** The state with the phone's run begun, or null while any operation runs. */
internal fun InkuUiState.withPhoneRun(): InkuUiState? = if (isRunning) null else copy(phoneRunning = true)

/** Whether the Onpu of [target] stops: the app left the front, a run began, or the work left the screen. */
internal fun InkuUiState.stopsOnpu(target: String, foreground: Boolean): Boolean {
    if (!foreground || isRunning) return true
    if (phoneExhibitId == target) return false
    val shown = if (canvasPresentationMode) presentationHistory ?: selectedHistory else selectedHistory
    return refinementPreviewId != null || shown?.id != target || shown.trashed ||
        (tab != AppTab.Compose && !canvasPresentationMode)
}

/**
 * The two sub-views of 推敲 (SPEC `:616`).
 *
 * 調整 varies one of the five elements; the other varies the model. They are
 * one screen with two faces rather than two screens, which is what
 * 「比較のロジックを複製しない」(SPEC `:688`) asks for. The language comparison
 * was a third; the web retired it on 2026-08-29 and SPEC keeps only the saved
 * `language_comparison` works readable, so it is gone here too.
 */
enum class RefinementSubview(val id: String) {
    Adjust("adjust"),
    Model("model"),
    ColorArrangement("color-arrangement"),
    Ground("ground"),
    ;

    companion object {
        fun byId(id: String?): RefinementSubview = entries.firstOrNull { it.id == id } ?: Adjust
    }
}

data class BatchFailure(
    val line: Int,
    val input: String,
    val message: String,
)

/**
 * 「保存操作は未保存・保存中・保存済みの3状態を区別し、保存済み候補は再保存できない」
 * (SPEC `:678`). Three states rather than a boolean, because the middle one is
 * what stops a second tap while the first save is still in the database.
 */
/** Unsaved work the author is asked about before it is dropped. */
sealed interface DiscardConfirm {
    data class Candidates(val count: Int) : DiscardConfirm
    /** The instructions edited in the DDL editor opened on a saved work. */
    data object Instructions : DiscardConfirm
}

enum class RefinementSaveState {
    Unsaved,
    Saving,
    Saved,
}

/**
 * One drawn alternative, held until the author picks it or leaves.
 *
 * 「調整候補は生成元の作品に属する一時状態」: nothing here is in the database. The
 * plan it was drawn from is kept whole, because the save reads its derivation
 * kind and metadata from the same object the drawing came from -- there is no
 * second place where the edge is decided.
 */
data class RefinementCandidate(
    val id: String,
    val label: String,
    val plan: RefinementPlan,
    val displaySvg: String,
    val scoreJson: String,
    val normalizedDdl: String,
    val renderHash: String,
    val renderHashShort: String,
    val renderMetadataJson: String,
    val elapsedMs: Long,
    // What the drawing actually used, so the save writes what happened rather
    // than what was asked for. The models matter for a model comparison, where
    // the two stages differ from the parent's and from each other.
    val stage1Model: String,
    val stage2Model: String,
    val instructionLangRequested: String? = null,
    val instructionLangResolved: String? = null,
    val saveState: RefinementSaveState = RefinementSaveState.Unsaved,
    val savedHistoryId: String? = null,
    val savedNodeId: String? = null,
    val pipelineResult: PaintResult? = null,
    val selected: Boolean = false,
)

internal fun unsavedCandidateDrafts(candidates: List<RefinementCandidate>): List<PipelineView> =
    candidates.filter { it.saveState == RefinementSaveState.Unsaved }.mapNotNull { it.pipelineResult?.pipelineView }

enum class AppTab {
    Compose,
    History,
    // web keeps the lineage beside the canvas, as one of the output tabs
    // (CanvasPanel.svelte:517). A phone has no room next to the canvas for a
    // tree, so it gets a screen of its own; author's ruling, 2026-08-07.
    Lineage,
    // The demo used to be the fifth destination here. M3 reserves the bottom bar
    // for the places one goes back to; the demo is run once in a while, so it
    // lives under `SettingsPane.Demo` beside its own settings (ruling 2026-08-08).
    Settings,
}

enum class HistoryDisplayMode {
    Grid,
    List,
}

enum class HistorySortOrder {
    NewestFirst,
    OldestFirst,
}

enum class CaptionPosition(val storageValue: String) {
    Left("left"),
    Right("right"),
    ;

    companion object {
        fun fromStorage(raw: String?): CaptionPosition =
            entries.firstOrNull { it.storageValue == raw?.trim()?.lowercase() } ?: Left
    }
}

enum class PendingImageUploadAction {
    Camera,
    ImageTab,
}

data class ImageTabSelection(
    val id: Long,
    val originalWidth: Int,
    val originalHeight: Int,
    val sentWidth: Int,
    val sentHeight: Int,
    val nearestFormatId: String,
    val origin: CameraInputOrigin,
)

enum class HistoryGroupMode {
    None,
    ByDescription,
    ByLineage,
}

enum class SettingsPane {
    Home,
    DrawDefaults,
    /** The texts 「作る」 of the phone offers. */
    Examples,
    DrawingLog,
    Models,
    ChatGpt,
    Demo,
    /** Swift `.image`, Web `image`: what a chosen picture writes into the source note. */
    Image,
    Export,
    Limits,
    /** Swift `.plugins`, Web `plugins`: the vocabulary plugin packages (plan 2d-3). */
    Plugins,
    Saijiki,
    DataManagement,
    Misc,
    Version,
}

enum class ComposeMode {
    Write,
    Image,
    Batch,
}

enum class RenderTab {
    Artwork,
    Prompt,
    Json,
}

/**
 * `@JvmOverloads` is what makes the app start.
 *
 * `androidx.lifecycle`'s default factory looks the constructor up by
 * reflection, as `<init>(Application)`. Kotlin does not emit that signature for
 * a constructor with a defaulted second parameter -- it emits the two-argument
 * one plus a synthetic bridge -- so from the day [repositoryOverride] was added
 * (`4c5e82f6`, 2026-08-06) `viewModel()` in `InkuApp` threw
 * `NoSuchMethodException` and the app died on launch. Nothing caught it: every
 * test builds the view model from Kotlin, which calls the bridge.
 * `AppStartupTest` composes `InkuApp` instead and walks the same reflective
 * path the running app does.
 */
internal fun InkuUiState.afterDirectDdlSaved(item: HistoryItemEntity, newDraft: Boolean, status: String): InkuUiState =
    copy(prompt = item.originalInput, ddl = item.normalizedDdl.orEmpty(), ddlEditedAfterGeneration = false,
        confirmDdlOverwrite = false, descriptionForkRequested = false, lineageDetached = false,
        importedPlugins = emptyList(), isDrawing = false, message = status)
        .let { if (newDraft) it.afterDdlNewDraw(DdlNewDrawOutcome.Saved) else it }

class InkuViewModel @JvmOverloads constructor(
    application: Application,
    // Injectable so an instrumented test can drive the drawing paths against a
    // repository it built itself, with a throwaway database and no language
    // model. The server stubs `_ask_model` for the same reason: what is under
    // test is which catalogue the run reaches, not what the models write.
    repositoryOverride: InkuRepository? = null,
) : AndroidViewModel(application) {
    private val repository = repositoryOverride
        ?: InkuRepository(application.applicationContext, (application as? InkuApplication)?.database ?: app.inku.mobile.data.db.InkuDatabase.open(application))
    private val localState = MutableStateFlow(InkuUiState())
    /**
     * The scope this model's work runs in: viewModelScope's job, with a
     * handler that turns an unexpected failure (a database or file error in a
     * star, trash, setting or lineage write) into a message rather than ending
     * the app. Actions with their own failure text still catch their errors.
     */
    private val guardedScope = CoroutineScope(viewModelScope.coroutineContext + CoroutineExceptionHandler { _, error ->
        android.util.Log.w("InkuViewModel", "unhandled failure", error)
        localState.update { it.copy(message = messageFor(error, strings(), strings().operationFailed)) }
    })
    private var authoringReturnState: InkuUiState? = null
    private val history = repository.history()
    private val modelAssets = repository.modelAssets()
    private val providerSettings = repository.providerSettings()
    private val providerModelCandidates = repository.providerModelCandidates()
    private val exportTemplates = repository.exportTemplates()
    private var modelDownloadJob: Job? = null
    private var drawingJob: Job? = null
    private var stoppedDraft: Pair<PipelineView, Job?>? = null
    private var lineageJob: Job? = null
    private var refinementJob: Job? = null
    private var canvasSearchJob: Job? = null
    private var replayJob: Job? = null
    private var onpuJob: Job? = null
    private var onpuWorkId: String? = null
    private val onpuPlayer = app.inku.mobile.audio.OnpuPlayer(application, viewModelScope) { interrupted ->
        onpuWorkId = null
        localState.update { state ->
            state.copy(onpuPlaying = false, onpuPreparing = false,
                message = if (interrupted) strings().onpuInterrupted else state.message)
        }
    }
    private var refinementSaving = false
    private var replaySerial = 0L
    private var canvasSearchSerial = 0L
    private var lastBatchSnapshot: BatchSnapshot? = null
    private var lastBatchSavedWork: HistoryItemEntity? = null
    private val colorArrangementCursors = mutableMapOf<String, java.math.BigInteger?>()
    private var toolChangeNextNumber = 1
    private var litertWarmupJob: Job? = null
    private var cameraJob: Job? = null
    private val cameraFiles = CameraCaptureFileStore(application.applicationContext)
    private val originalPhotos = CameraOriginalPhotoStore(application.filesDir).also { it.cleanupStagedOnce() }
    private var pendingCameraFile: java.io.File? = null
    private var cameraRunSerial: Long = 0L
    private var imageTabPrepared: PreparedImageDdlInput? = null
    private var imageTabPreview: Bitmap? = null
    private var imageTabSelectionSerial: Long = 0L

    fun imageTabPreviewBitmap(): Bitmap? = imageTabPreview
    private val mutableCameraCaptureRequests = MutableSharedFlow<CameraCaptureRequest>(extraBufferCapacity = 1)
    val cameraCaptureRequests: SharedFlow<CameraCaptureRequest> = mutableCameraCaptureRequests.asSharedFlow()
    private val mutableChatGptAuthorizationRequests = MutableSharedFlow<String>()
    val chatGptAuthorizationRequests: SharedFlow<String> = mutableChatGptAuthorizationRequests.asSharedFlow()
    private var drawingRunSerial: Long = 0L
    private var promptEditedByUser = false
    private var modelSelectionSnapshot: Pair<String, String>? = null
    private var catalogSelectionSnapshot: String? = null
    private var lastHistorySwipeAt = 0L
    private var presentationNavigationSerial = 0L

    private val providerConfig = combine(providerSettings, providerModelCandidates, repository.chatGptPlan.state, repository.modelCatalogObservations()) { providers, candidates, plan, observations ->
        val personalCandidates = candidates - "chatgpt" + (plan.models?.let { mapOf("chatgpt" to it.map { model -> model.id }) } ?: emptyMap())
        Triple(providers, personalCandidates, plan) to observations
    }

    // The history list is not an input: the state never read it, and as one
    // the list was queried twice for every write to the works table.
    val state: StateFlow<InkuUiState> = combine(localState, modelAssets, providerConfig, exportTemplates) { state, assets, providerPair, templates ->
        val (providers, candidates, plan) = providerPair.first
        val selectedModel = assets.firstOrNull { it.modelId == state.selectedModelId }
        val modelState = selectedModel?.let { modelStatusText(it) } ?: "model catalog initializing"
        state.copy(
            modelAssets = assets,
            providerSettings = providers,
            providerModelCandidates = candidates,
            modelCatalog = repository.modelCatalog,
            modelCatalogObservations = providerPair.second,
            chatGptPlan = plan,
            exportTemplates = templates,
            modelLicenseAccepted = selectedModel?.licenseAcceptedAt != null,
            modelDownloadState = modelState,
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), InkuUiState())

    /**
     * The plugin page's state and operations (plan 2d-2; the page is 2d-3).
     * A check, an add, a delete or a switch refuses while a drawing runs.
     */
    val pluginSettings = app.inku.mobile.ui.settings.PluginSettingsController(
        scope = guardedScope,
        repository = repository,
        contentResolver = application.contentResolver,
        drawingBusy = { localState.value.isRunning },
        // The catalogue rebuilt after a change is the next new work's: the new
        // instructions window's draft and its imports while it is open (2c).
        language = {
            val current = localState.value
            app.inku.mobile.pipeline.InstructionLanguages.resolveWithUiLang(current.ddlNew?.text ?: current.ddl,
                app.inku.mobile.pipeline.InstructionLanguages.AUTO, current.uiLanguage.code)
        },
        importedPlugins = { localState.value.let { it.ddlNew?.importedPlugins ?: it.importedPlugins } },
        onPackagesChanged = { bundled ->
            localState.update { current ->
                current.copy(pluginPackagesRevision = current.pluginPackagesRevision + 1,
                    bundledPluginsEnabled = bundled ?: current.bundledPluginsEnabled)
            }
        },
    )

    /** The generation information's sheets read this one choice, not the whole state. */
    val generationInfoTokenDetail: StateFlow<Boolean> = localState.map { it.generationInfoTokenDetail }
        .distinctUntilChanged().stateIn(viewModelScope, SharingStarted.Eagerly, localState.value.generationInfoTokenDetail)

    val historyItems: StateFlow<List<HistoryListItem>> = history.stateIn(
        viewModelScope,
        SharingStarted.Eagerly,
        emptyList(),
    )

    val trashedItems: StateFlow<List<HistoryListItem>> = repository.trashedHistory().stateIn(
        viewModelScope,
        SharingStarted.Eagerly,
        emptyList(),
    )

    /** What the phone screens ask of this model; everything else they own themselves. */
    private val phoneHost = object : app.inku.mobile.ui.phone.PhoneHost {
        override fun beginRun(): Boolean {
            while (true) {
                val current = localState.value
                val next = current.withPhoneRun() ?: return false
                if (localState.compareAndSet(current, next)) return true
            }
        }

        override fun endRun() = localState.update { it.copy(phoneRunning = false) }

        override fun showMessage(text: String) = localState.update { it.copy(message = text) }

        override fun clearNotices() = localState.update {
            it.copy(message = null, workNotice = null, homeNotice = null,
                cameraCaptureState = if (it.cameraCaptureState is CameraCaptureState.Failed) CameraCaptureState.Idle else it.cameraCaptureState)
        }

        override fun takePhoto() {
            phonePhotoWanted = true
            requestCameraCaptureDirect()
        }

        override fun enterExhibit(workId: String) {
            if (localState.value.isRunning) {
                localState.update { it.copy(message = strings().tooltipCanvasListenDrawing) }
                return
            }
            stopOnpuImmediately()
            localState.update { it.copy(phoneExhibitId = workId, message = null) }
            playOnpu(workId, announced = false)
        }

        override fun toggleExhibitSound() {
            val current = localState.value
            val workId = current.phoneExhibitId ?: return
            when {
                current.onpuPlaying -> onpuPlayer.fadeOut()
                current.onpuPreparing -> stopOnpuImmediately()
                current.isRunning -> localState.update { it.copy(message = strings().tooltipCanvasListenDrawing) }
                else -> playOnpu(workId, announced = false)
            }
        }

        override fun leaveExhibit() {
            if (localState.value.phoneExhibitId == null) return
            localState.update { it.copy(phoneExhibitId = null) }
            stopOnpuImmediately()
        }
    }

    /** The next picture of the system camera goes to [phone], not to the image tab. */
    private var phonePhotoWanted = false

    /** The phone screens' session: their pages, drawing, review and refinement. */
    internal val phone = app.inku.mobile.ui.phone.PhoneSession(
        scope = guardedScope,
        repository = repository,
        application = application,
        ui = state,
        works = historyItems,
        trashed = trashedItems,
        host = phoneHost,
    )

    /** The model call the running drawing waits on; the running row shows it. */
    val providerAttempt: StateFlow<ProviderAttempt?> = repository.providerAttempt
    val runProgress = repository.runProgress

    init {
        val applicationInstance = application as? InkuApplication
        if (applicationInstance != null) {
            viewModelScope.launch {
                combine(localState, applicationInstance.activityForeground) { state, foreground -> state to foreground }
                    .collect { (state, foreground) ->
                        val target = onpuWorkId ?: return@collect
                        if (state.stopsOnpu(target, foreground)) stopOnpuImmediately()
                    }
            }
        }
        guardedScope.launch {
            // Also normalizes the provider settings (it calls
            // ensureDefaultProviderSettings first); calling that again here
            // repeated the transaction and its reads at every start.
            repository.ensureDefaultModelAssets()
            repository.ensureDefaultExportTemplates()
            restorePersistedSettings()
            val restored = runCatching { withContext(Dispatchers.IO) { repository.restoreActivePipeline() } }
                .onSuccess { view ->
                    // The latest execution is read after the settings above,
                    // and by then the reader can have started one of their
                    // own: a refinement run writes its execution too, and
                    // presenting that as the drawing to resume closed the
                    // refinement under the run that was still going.
                    if (view != null && view.phaseTag != "cancelled" &&
                        !promptEditedByUser && !localState.value.isDrawing && !localState.value.phoneRunning &&
                        !localState.value.refinementOpen && !localState.value.refinementBusy
                    ) {
                        // The band offers it; no screen moves.
                        phone.review.present(view)
                    }
                }
                .onFailure { error -> localState.value = localState.value.copy(message = messageFor(error, strings(), strings().restoreDrawingFailed)) }
            // After the restore, which reads the newest execution.
            if (restored.isSuccess) {
                runCatching { withContext(Dispatchers.IO) { repository.pruneSettledExecutions(restored.getOrNull()?.executionId) } }
                    .onSuccess { count -> android.util.Log.i("InkuViewModel", "startup cleanup removed $count drafts and executions") }
                    .onFailure { error -> android.util.Log.w("InkuViewModel", "startup cleanup failed", error) }
            }
            withContext(Dispatchers.IO) {
                var offset = 0
                var refreshedInPass = 0
                while (true) {
                    val batch = repository.backfillMissingThumbnails(limit = 2, offset = offset)
                    if (batch.scanned == 0) {
                        if (refreshedInPass == 0) {
                            // Every thumbnail is current; the files they replaced can go.
                            runCatching { repository.removeStaleThumbnails() }
                            break
                        }
                        offset = 0
                        refreshedInPass = 0
                    } else {
                        // Refreshed rows leave the query; only failed rows remain before the cursor.
                        offset += batch.scanned - batch.refreshed
                        refreshedInPass += batch.refreshed
                    }
                    delay(750)
                }
            }
        }
    }

    override fun onCleared() {
        stopOnpuImmediately()
        repository.chatGptPlan.cancelAuthorization()
        drawingRunSerial += 1
        drawingJob?.cancel()
        lineageJob?.cancel()
        refinementJob?.cancel()
        replayJob?.cancel()
        canvasSearchJob?.cancel()
        modelDownloadJob?.cancel()
        litertWarmupJob?.cancel()
        cameraRunSerial += 1
        cameraJob?.cancel()
        cameraFiles.delete(pendingCameraFile)
        pendingCameraFile = null
        (getApplication() as InkuApplication).applicationScope.launch {
            repository.close()
        }
        super.onCleared()
    }

    fun setPrompt(value: String) {
        if (localState.value.descriptionLocked) return
        promptEditedByUser = true
        localState.value = localState.value.copy(prompt = value, message = null)
    }

    fun startDescriptionVariation() {
        if (localState.value.isDrawing || localState.value.historyAuthorityLoading) return
        val abandoned = localState.value.pipelineView
        val oldJob = drawingJob
        localState.value = localState.value.withOwnWild().copy(
            pipelineView = null,
            descriptionForkRequested = true,
            selectedCanvasAspect = CanvasAspects.newSelectionOrDefault(localState.value.selectedCanvasAspect),
            message = strings().pipelineNewDescriptionNotice,
        )
        discardDraftsLater(listOfNotNull(abandoned), oldJob)
    }

    private fun presentPipelineView(view: PipelineView) {
        // This closes the refinement; a candidate run left going would keep
        // asking the model and adding candidates to a panel no longer shown,
        // with the busy flag already down. When the run itself failed into
        // this view, cancelling it here only ends what was ending.
        refinementJob?.cancel()
        refinementJob = null
        val context = JSONObject(view.hostContextJson)
        val options = context.optJSONObject("host_options")
        val parentId = context.optJSONObject("result_options")?.optString("parent_history_id")
        // A drawing the run saved before it stopped for the author is the work
        // on screen while the proposal or the stop is answered, as on web.
        val selected = (repository.safePerformance(view.executionId)
            ?: localState.value.selectedHistory?.takeIf { item ->
                item.id == parentId || runCatching {
                    JSONObject(item.renderMetadataJson).optString("pipeline_execution_id") == view.executionId
                }.getOrDefault(false)
            }).takeUnless { view.phaseReason == "svg_output_too_large" }
        localState.value = localState.value.withRunWild(
            options?.optBoolean("wild"),
            ofWork = context.optJSONObject("result_options")?.isNull("parent_history_id") == false,
        ).copy(
            tab = AppTab.Compose,
            composeMode = ComposeMode.Write,
            // The answer is asked for on the studio; a full screen opened over
            // it, here or from Works, would hide it (SPEC 2026-10-12).
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            refinementOpen = false,
            refinementBusy = false,
            selectedHistory = selected,
            pendingDescriptionParent = null,
            lineageDetached = selected == null,
            selectedCanvasAspect = options?.optString("canvas_aspect")?.takeIf { it.isNotBlank() } ?: localState.value.selectedCanvasAspect,
            selectedCatalogId = if (options?.optString("catalog_mode") == "auto") CatalogSelection.AUTO_ID else options?.optString("catalog_id")?.takeIf { it.isNotBlank() } ?: localState.value.selectedCatalogId,
            // One model draws both stages (2026-09-30, the author): a run started
            // before then with two resumes on its Stage 1 model.
            selectedModelId = view.models?.let { drawingModelOf(it.stage1ModelId, it.stage2ModelId) } ?: localState.value.selectedModelId,
            selectedStage2ModelId = view.models?.let { drawingModelOf(it.stage1ModelId, it.stage2ModelId) } ?: localState.value.selectedStage2ModelId,
            drawRoute = if (options?.optString("route") == "read_and_draw") DrawRoute.ReadAndDraw else DrawRoute.Stages,
            descriptionComposition = options?.optString("composition") == "on",
            prompt = view.description ?: localState.value.prompt,
            ddl = view.visibleDdl ?: localState.value.ddl,
            pipelineView = view,
            historyAuthority = view.authority,
            historyDescriptionLocked = null,
            historyAuthorityLoading = false,
            descriptionForkRequested = false,
            ddlEditedAfterGeneration = false,
            isDrawing = false,
            cameraCaptureState = CameraCaptureState.Idle,
            message = when {
                view.patchProposal != null -> strings().pipelineProposal
                view.phaseReason != null -> pipelineAttentionFromView(view, strings(), repository.chatGptPlan.state.value.runFailures[view.executionId])
                else -> strings().pipelineCheckDdl
            },
        )
    }

    /**
     * For a run nobody is there to answer -- a batch line, a demo cycle: the
     * stopped run is cancelled and the reason returned, so the caller can go
     * on. Null when the failure was not the pipeline stopping.
     */
    private suspend fun abandonPipelineInteraction(error: Throwable): String? {
        if (error !is PipelineInteractionRequired) return null
        val view = error.view
        runCatching { withContext(Dispatchers.IO) { repository.cancelPipeline(view.executionId) } }
        return when {
            view.patchProposal != null -> strings().pipelineProposalNotAnswered
            view.phaseReason != null -> pipelineAttentionFromView(view, strings(), repository.chatGptPlan.state.value.runFailures[view.executionId])
            else -> strings().pipelineCheckDdl
        }
    }

    private fun presentPipelineInteraction(error: Throwable): Boolean {
        if (error !is PipelineInteractionRequired) return false
        presentPipelineView(error.view)
        return true
    }

    fun approvePipelinePatch() = continuePipeline(approve = true)

    fun resumePipeline() = continuePipeline(approve = false)

    private fun continuePipeline(approve: Boolean) {
        val view = localState.value.pipelineView ?: return
        val runId = beginDrawingRun()
        localState.value = localState.value.copy(isDrawing = true)
        drawingJob = guardedScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    if (approve) {
                        // The proposal on screen is the one approved; one that
                        // changed since is refused by the core, as on web.
                        val proposal = view.patchProposal ?: throw app.inku.mobile.pipeline.PipelineHostException("patch_proposal_required")
                        repository.approvePipelinePatch(view.executionId, view.revision, proposal.proposalDigest)
                    } else {
                        repository.resumePipeline(view.executionId)
                    }
                }
            }.onSuccess { item ->
                if (!isCurrentDrawingRun(runId)) return@onSuccess
                adoptSavedHistory(item, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { current ->
                    current.copy(
                        prompt = item.originalInput,
                        ddl = item.normalizedDdl.orEmpty(),
                        descriptionForkRequested = false,
                        lineageDetached = false,
                        isDrawing = false,
                        message = strings().statusRendered(item.renderHashShort),
                    )
                }
            }.onFailure { error ->
                if (!isCurrentDrawingRun(runId)) return@onFailure
                if (!presentPipelineInteraction(error)) {
                    localState.value = localState.value.copy(isDrawing = false, message = messageFor(error, strings(), strings().statusDrawFailed))
                }
            }
        }
    }

    fun declinePipelinePatch() {
        val view = localState.value.pipelineView ?: return
        if (localState.value.isDrawing) return
        guardedScope.launch {
            val proposal = view.patchProposal ?: return@launch
            runCatching { withContext(Dispatchers.IO) { repository.declinePipelinePatch(view.executionId, proposal.proposalDigest) } }
                .onSuccess { if (localState.value.pipelineView?.executionId == view.executionId) presentPipelineView(it) }
                .onFailure { localState.value = localState.value.copy(message = messageFor(it, strings(), strings().pipelineDeclineFailed)) }
        }
    }

    fun updateDrawDefault(purpose: DrawDefaultPurpose, entry: DrawDefaultEntry) {
        val updated = localState.value.drawDefaults.withPurpose(purpose, entry)
        localState.value = localState.value.copy(drawDefaults = updated)
        persistSetting(SETTING_KEY_DRAW_DEFAULTS, updated.toJson())
    }

    fun resetDrawDefault(purpose: DrawDefaultPurpose) {
        updateDrawDefault(purpose, DrawDefaultsState.defaultFor(purpose))
    }

    fun setImageTabProvenance(value: String) {
        localState.value = localState.value.copy(imageTabProvenance = value, imageTabProvenanceTyped = true)
    }

    /** The image settings page. A picture already chosen keeps its note, as on Swift and the Web. */
    fun setImageProvenanceOptions(options: ImageProvenanceOptions) {
        localState.value = localState.value.copy(imageProvenanceOptions = options)
        persistSetting(SETTING_KEY_IMAGE_PROVENANCE, options.toJson())
    }

    fun setImageTabCanvasAspect(aspectId: String) {
        localState.value = localState.value.copy(imageTabCanvasAspect = aspectId)
    }

    fun setImageTabCatalogId(catalogId: String) {
        localState.value = localState.value.copy(imageTabCatalogId = CatalogSelection.normalizedSelectionId(catalogId))
    }

    fun setImageTabModelId(modelId: String) {
        localState.value = localState.value.copy(imageTabModelId = modelId.trim())
    }

    fun clearImageTabSelection() {
        imageTabPrepared = null
        imageTabPreview = null
        localState.value = localState.value.copy(
            imageTabSelection = null,
            imageTabProvenance = "",
            imageTabProvenanceTyped = false,
            imageTabLoading = false,
        )
    }

    fun selectImageFromUri(uri: Uri) {
        if (localState.value.isRunning) return
        val app = getApplication<Application>()
        val imageDefaults = localState.value.drawDefaults.image
        val provenanceOptions = localState.value.imageProvenanceOptions
        val fileNameLabel = strings().imageProvenanceFileName
        localState.value = localState.value.copy(imageTabLoading = true, message = null)
        guardedScope.launch {
            var tempFile: java.io.File? = null
            try {
                tempFile = withContext(Dispatchers.IO) {
                    val file = cameraFiles.createPendingCapture()
                    app.contentResolver.openInputStream(uri)?.use { input ->
                        file.outputStream().use { output -> input.copyTo(output) }
                    } ?: error("Cannot open image stream")
                    file
                }
                // Read from the bytes chosen, before the copy is deleted: the prepared JPEG carries no Exif.
                val copied = tempFile
                val provenance = withContext(Dispatchers.IO) {
                    val fileName = if (provenanceOptions.includeFileName) displayNameOf(uri) else null
                    imageProvenanceOf(copied, fileName, provenanceOptions, fileNameLabel)
                }
                loadPreparedImageIntoTab(
                    file = tempFile,
                    origin = CameraInputOrigin.PhotoPicker,
                    applyImageDefaults = localState.value.imageTabSelection == null,
                    imageDefaults = imageDefaults,
                    automaticProvenance = provenance,
                )
            } catch (error: CancellationException) {
                throw error
            } catch (_: Throwable) {
                localState.value = localState.value.copy(
                    imageTabLoading = false,
                    message = strings().cameraDecodeFailed,
                )
            } finally {
                cameraFiles.delete(tempFile)
            }
        }
    }

    /** A chosen picture's name, as the picker gives it (`OpenableColumns.DISPLAY_NAME`); null when it gives none. */
    private fun displayNameOf(uri: Uri): String? = runCatching {
        getApplication<Application>().contentResolver
            .query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
    }.getOrNull()

    /**
     * The note a picture gives under the image settings: its name ([fileName],
     * null for the camera's photo) and the Exif of its original bytes in [file].
     * A picture over [ImageProvenance.MAX_EXIF_BYTES] is not read for Exif.
     */
    private fun imageProvenanceOf(
        file: java.io.File,
        fileName: String?,
        options: ImageProvenanceOptions,
        fileNameLabel: String,
    ): String {
        val facts = if (options.includeExif && ImageProvenance.readsExif(file.length())) {
            runCatching { ImageProvenance.exifFacts(file.readBytes()) }.getOrNull()
        } else {
            null
        }
        return ImageProvenance.text(fileName, facts, options, fileNameLabel)
    }

    private suspend fun loadPreparedImageIntoTab(
        file: java.io.File,
        origin: CameraInputOrigin,
        applyImageDefaults: Boolean,
        imageDefaults: DrawDefaultEntry,
        automaticProvenance: String,
    ): PreparedImageDdlInput {
        val prepared = withContext(Dispatchers.IO) { ImageDdlInputs.prepare(file) }
        val preview = withContext(Dispatchers.IO) {
            BitmapFactory.decodeByteArray(prepared.jpeg, 0, prepared.jpeg.size)
        }
        imageTabSelectionSerial += 1
        val serial = imageTabSelectionSerial
        imageTabPrepared = prepared
        imageTabPreview = preview
        val current = localState.value
        val (provenance, provenanceTyped) =
            provenanceAfterImageChosen(current.imageTabProvenance, current.imageTabProvenanceTyped, automaticProvenance)
        val selection = ImageTabSelection(
            id = serial,
            originalWidth = prepared.originalWidth,
            originalHeight = prepared.originalHeight,
            sentWidth = prepared.reference.width,
            sentHeight = prepared.reference.height,
            nearestFormatId = prepared.nearestFormatId,
            origin = origin,
        )
        localState.value = current.copy(
            imageTabSelection = selection,
            imageTabProvenance = provenance,
            imageTabProvenanceTyped = provenanceTyped,
            imageTabCanvasAspect = if (applyImageDefaults) imageDefaults.canvasAspect else current.imageTabCanvasAspect,
            imageTabCatalogId = if (applyImageDefaults) imageDefaults.catalogId else current.imageTabCatalogId,
            imageTabModelId = if (applyImageDefaults) imageDefaults.modelId else current.imageTabModelId,
            imageTabLoading = false,
            message = null,
        )
        return prepared
    }

    fun confirmImageUploadNotice() {
        val action = localState.value.pendingImageUploadConfirm ?: return
        localState.value = localState.value.copy(
            imageUploadNoticeAcknowledged = true,
            pendingImageUploadConfirm = null,
        )
        persistSetting(SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK, JSONObject().put("acknowledged", true).toString())
        when (action) {
            PendingImageUploadAction.Camera -> launchSystemCameraCapture()
            PendingImageUploadAction.ImageTab -> executeDrawFromImageTab()
        }
    }

    fun cancelImageUploadNotice() {
        localState.value = localState.value.copy(pendingImageUploadConfirm = null)
    }

    /**
     * The image tab's model: its own choice, else the image drawing default
     * (`resolvedDrawDefaultModel`). Null when neither is a model this device
     * can read images with; the drawing does not start (author 2026-11-27).
     */
    private fun imageVisionModel(current: InkuUiState): String? =
        current.imageTabModelId.takeIf { it.isNotBlank() }
            ?: resolvedDrawDefaultModel(state.value, DrawDefaultPurpose.Image)

    fun requestDrawFromImage() {
        val current = localState.value
        if (current.isRunning || current.imageTabLoading) return
        if (current.imageTabSelection == null || imageTabPrepared == null) return
        val visionModelId = imageVisionModel(current) ?: run {
            localState.value = current.copy(message = strings().drawDefaultsChooseVisionModel)
            return
        }
        if (!isLocalVisionModel(visionModelId) && !current.imageUploadNoticeAcknowledged) {
            localState.value = current.copy(pendingImageUploadConfirm = PendingImageUploadAction.ImageTab)
            return
        }
        executeDrawFromImageTab()
    }

    private fun executeDrawFromImageTab() {
        val current = localState.value
        val selection = current.imageTabSelection ?: return
        val prepared = imageTabPrepared ?: return
        if (current.isRunning) return
        val visionModelId = imageVisionModel(current) ?: run {
            localState.value = current.copy(imageTabLoading = false, message = strings().drawDefaultsChooseVisionModel)
            return
        }
        val resolvedAspect = resolveImageCanvasAspect(current.imageTabCanvasAspect, prepared.nearestFormatId)
        val catalogId = CatalogSelection.normalizedSelectionId(current.imageTabCatalogId)
        val provenanceNote = current.imageTabProvenance.trim()
        val uiLanguageCode = current.uiLanguage.code
        val renderWild = current.drawDefaults.image.renderWild

        val runId = beginDrawingRun(keepDescriptionParent = false)
        drawingJob = guardedScope.launch {
            try {
                val providers = providerSettings.first()
                val assets = modelAssets.first()
                modelReadinessIssue(visionModelId, providers, assets)?.let { issue ->
                    if (isCurrentDrawingRun(runId)) {
                        localState.value = localState.value.copy(
                            isDrawing = false,
                            message = readinessMessage(issue, visionModelId, providers),
                        )
                    }
                    return@launch
                }
                repository.requireCameraTarget(visionModelId)
                val item = if (CameraImageDdl.usesImageDdl(visionModelId)) {
                    val provenance = CameraImageDdl.provenance(selection.origin, visionModelId, prepared)
                    val request = app.inku.mobile.pipeline.PaintRequest(
                        description = provenanceNote,
                        stage1Model = visionModelId,
                        stage2Model = visionModelId,
                        colorCatalogId = catalogId,
                        canvasAspect = resolvedAspect,
                        autoRepair = true,
                        instructionLang = InstructionLanguages.AUTO,
                        uiLang = uiLanguageCode,
                        sketch = SketchInput(),
                        inputProvenance = provenance,
                        renderWild = renderWild,
                        canvasFit = CameraImageDdl.CANVAS_FIT,
                    )
                    val interpreted = withContext(Dispatchers.IO) {
                        repository.interpretImage(prepared, request)
                    }
                    if (!isCurrentDrawingRun(runId)) return@launch
                    withContext(Dispatchers.IO) {
                        repository.composeFromDdl(
                            description = provenanceNote,
                            ddl = interpreted.normalizedDdl,
                            catalogId = catalogId,
                            canvasAspect = resolvedAspect,
                            stage1ModelId = visionModelId,
                            stage2ModelId = visionModelId,
                            autoRepair = true,
                            litertStage1PromptOptimization = false,
                            lineage = LineageDeclaration(),
                            instructionLang = InstructionLanguages.AUTO,
                            uiLang = uiLanguageCode,
                            sketch = SketchInput(),
                            inputProvenance = provenance,
                            executionId = interpreted.executionId,
                            originalPhoto = null,
                            renderWild = renderWild,
                            canvasFit = CameraImageDdl.CANVAS_FIT,
                            beforeSave = {
                                if (!isCurrentDrawingRun(runId)) throw CancellationException("Image draw was cancelled before save.")
                            },
                        )
                    }
                } else {
                    withContext(Dispatchers.IO) { repository.warmupLocalModelIfReady(visionModelId) }
                    val request = VisionAnalysisRequest(
                        normalizedJpeg = prepared.jpeg,
                        width = prepared.reference.width,
                        height = prepared.reference.height,
                        languageCode = uiLanguageCode,
                        modelId = visionModelId,
                    )
                    val analysis = repository.analyzeVision(request)
                    if (analysis.text.isBlank()) throw IllegalStateException(strings().cameraEmptyResult)
                    val described = repository.writeCameraDescription(
                        CameraDescriptionRequest(
                            observation = analysis.text.trim(),
                            modelId = visionModelId,
                            languageCode = uiLanguageCode,
                        ),
                    )
                    val provenance = CameraInputProvenance.fromAnalysis(request, analysis, selection.origin).copy(
                        descriptionModelId = described.modelId,
                        descriptionPromptVersion = CameraDescriptionPrompts.VERSION,
                    )
                    val interpreted = withContext(Dispatchers.IO) {
                        repository.interpret(
                            description = described.text,
                            catalogId = catalogId,
                            canvasAspect = resolvedAspect,
                            stage1ModelId = visionModelId,
                            stage2ModelId = visionModelId,
                            autoRepair = true,
                            litertStage1PromptOptimization = false,
                            instructionLang = InstructionLanguages.AUTO,
                            uiLang = uiLanguageCode,
                            sketch = SketchInput(),
                            inputProvenance = provenance,
                            renderWild = renderWild,
                        )
                    }
                    if (!isCurrentDrawingRun(runId)) return@launch
                    withContext(Dispatchers.IO) {
                        repository.composeFromDdl(
                            description = described.text,
                            ddl = interpreted.normalizedDdl,
                            catalogId = catalogId,
                            canvasAspect = resolvedAspect,
                            stage1ModelId = visionModelId,
                            stage2ModelId = visionModelId,
                            autoRepair = true,
                            litertStage1PromptOptimization = false,
                            lineage = LineageDeclaration(),
                            instructionLang = InstructionLanguages.AUTO,
                            uiLang = uiLanguageCode,
                            sketch = SketchInput(),
                            inputProvenance = provenance,
                            executionId = interpreted.executionId,
                            originalPhoto = null,
                            renderWild = renderWild,
                            beforeSave = {
                                if (!isCurrentDrawingRun(runId)) throw CancellationException("Image draw was cancelled before save.")
                            },
                        )
                    }
                }
                if (!isCurrentDrawingRun(runId)) return@launch
                adoptSavedHistory(item, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { s ->
                    s.copy(
                        prompt = item.originalInput,
                        ddl = item.normalizedDdl.orEmpty(),
                        ddlEditedAfterGeneration = false,
                        confirmDdlOverwrite = false,
                        lineageDetached = false,
                        isDrawing = false,
                        quickDrawCompletionId = if (s.tab != AppTab.Compose) item.id else s.quickDrawCompletionId,
                        quickDrawHapticSerial = s.quickDrawHapticSerial + 1,
                        message = strings().statusRendered(item.renderHashShort),
                    )
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: PipelineInteractionRequired) {
                if (isCurrentDrawingRun(runId)) presentPipelineInteraction(error)
            } catch (error: Throwable) {
                if (isCurrentDrawingRun(runId)) {
                    localState.value = localState.value.copy(
                        isDrawing = false,
                        message = messageFor(error, strings(), strings().cameraAnalysisFailed),
                    )
                }
            }
        }
    }

    fun requestCameraCaptureDirect() {
        if (!canRequestCameraInput()) return
        val current = localState.value.copy(homeNotice = null)
        val visionModelId = resolvedDrawDefaultModel(state.value, DrawDefaultPurpose.Image) ?: run {
            val notice = strings().drawDefaultsChooseVisionModel
            localState.value = current.copy(message = notice, homeNotice = notice)
            return
        }
        localState.value = current
        guardedScope.launch {
            val providers = providerSettings.first()
            val assets = modelAssets.first()
            modelReadinessIssue(visionModelId, providers, assets)?.let { issue ->
                val notice = readinessMessage(issue, visionModelId, providers)
                localState.value = localState.value.copy(message = notice, homeNotice = notice)
                return@launch
            }
            try {
                repository.requireCameraTarget(visionModelId)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Throwable) {
                val notice = messageFor(error, strings(), strings().cameraAnalysisFailed)
                localState.value = localState.value.copy(message = notice, homeNotice = notice)
                return@launch
            }
            if (!isLocalVisionModel(visionModelId) && !localState.value.imageUploadNoticeAcknowledged) {
                localState.value = localState.value.copy(pendingImageUploadConfirm = PendingImageUploadAction.Camera)
                return@launch
            }
            launchSystemCameraCapture()
        }
    }

    fun dismissHomeNotice() {
        localState.value = localState.value.copy(homeNotice = null)
    }

    private fun launchSystemCameraCapture() {
        cameraRunSerial += 1
        val serial = cameraRunSerial
        cameraJob?.cancel()
        cameraFiles.delete(pendingCameraFile)
        pendingCameraFile = null
        cameraJob = guardedScope.launch {
            try {
                val file = withContext(Dispatchers.IO) { cameraFiles.createPendingCapture() }
                if (serial != cameraRunSerial) {
                    cameraFiles.delete(file)
                    return@launch
                }
                pendingCameraFile = file
                localState.value = localState.value.copy(
                    cameraCaptureState = CameraCaptureState.Capturing,
                    message = null,
                )
                mutableCameraCaptureRequests.emit(CameraCaptureRequest(file, cameraFiles.contentUri(file)))
            } catch (error: CancellationException) {
                throw error
            } catch (_: Throwable) {
                cameraFiles.delete(pendingCameraFile)
                pendingCameraFile = null
                if (serial == cameraRunSerial) {
                    localState.value = localState.value.copy(
                        cameraCaptureState = CameraCaptureState.Idle,
                        message = strings().cameraCaptureUnavailable,
                    )
                }
            }
        }
    }

    private fun canRequestCameraInput(): Boolean {
        val current = localState.value
        return !current.isRunning && current.cameraCaptureState != CameraCaptureState.Capturing
    }

    fun onCameraCaptureResult(success: Boolean) {
        val file = pendingCameraFile
        pendingCameraFile = null
        localState.value = localState.value.copy(cameraCaptureState = CameraCaptureState.Idle)
        if (!success) {
            cameraFiles.delete(file)
            return
        }
        if (file == null || !file.isFile || file.length() == 0L) {
            cameraFiles.delete(file)
            localState.value = localState.value.copy(message = strings().cameraEmptyImage)
            return
        }
        val imageDefaults = localState.value.drawDefaults.image
        val provenanceOptions = localState.value.imageProvenanceOptions
        val fileNameLabel = strings().imageProvenanceFileName
        if (phonePhotoWanted) {
            phonePhotoWanted = false
            handPhotoToPhone(file, provenanceOptions, fileNameLabel)
            return
        }
        localState.value = localState.value.copy(
            tab = AppTab.Compose,
            composeMode = ComposeMode.Image,
            canvasPresentationMode = false,
            imageTabLoading = true,
            imageTabProvenance = "",
            imageTabProvenanceTyped = false,
            message = null,
        )
        guardedScope.launch {
            try {
                // A photo has no file name: only its Exif goes in (Swift PhoneCameraFlow.swift:107).
                val provenance = withContext(Dispatchers.IO) {
                    imageProvenanceOf(file, fileName = null, options = provenanceOptions, fileNameLabel = fileNameLabel)
                }
                loadPreparedImageIntoTab(
                    file = file,
                    origin = CameraInputOrigin.Camera,
                    applyImageDefaults = true,
                    imageDefaults = imageDefaults,
                    automaticProvenance = provenance,
                )
                executeDrawFromImageTab()
            } catch (error: CancellationException) {
                throw error
            } catch (_: Throwable) {
                localState.value = localState.value.copy(
                    imageTabLoading = false,
                    message = strings().cameraDecodeFailed,
                )
            } finally {
                // Original photo is never retained for new captures.
                cameraFiles.delete(file)
            }
        }
    }

    private fun handPhotoToPhone(file: java.io.File, options: ImageProvenanceOptions, fileNameLabel: String) {
        guardedScope.launch {
            try {
                val photo = withContext(Dispatchers.IO) {
                    app.inku.mobile.ui.phone.PhonePhoto(
                        image = ImageDdlInputs.prepare(file),
                        provenance = imageProvenanceOf(file, fileName = null, options = options, fileNameLabel = fileNameLabel),
                    )
                }
                phone.drawing.draw(photo)
            } catch (error: CancellationException) {
                throw error
            } catch (_: Throwable) {
                localState.update { it.copy(message = strings().cameraDecodeFailed) }
            } finally {
                cameraFiles.delete(file)
            }
        }
    }

    private fun readinessMessage(
        issue: ModelReadinessIssue,
        modelId: String,
        providers: List<ProviderSettingEntity>,
    ): String {
        val providerName = providers.firstOrNull { modelId.startsWith("${it.providerId}:") }?.displayName
            ?: modelId.substringBefore(':')
        return when (issue) {
            ModelReadinessIssue.LocalModelNotReady -> strings().cameraModelNotReady
            ModelReadinessIssue.ProviderMissingOrDisabled -> strings().errorProviderNotFoundForModel(modelId)
            ModelReadinessIssue.BaseUrlMissing -> strings().errorProviderBaseUrlMissing(providerName)
            ModelReadinessIssue.ApiKeyMissing -> strings().errorProviderApiKeyMissing(providerName)
        }
    }

    fun onCameraCaptureLaunchFailed() {
        cameraRunSerial += 1
        cameraJob?.cancel()
        cameraFiles.delete(pendingCameraFile)
        pendingCameraFile = null
        localState.value = localState.value.copy(
            cameraCaptureState = CameraCaptureState.Failed(CameraFailure.CaptureUnavailable),
        )
    }

    fun clearPrompt() {
        if (state.value.isDrawing) return
        val abandoned = localState.value.pipelineView
        val oldJob = drawingJob
        if (localState.value.workContextId != null) closeWorkContext()
        // Starting a new work leaves a drawing that was waiting on the author --
        // restored at start or presented after a stop -- for good, as the stop
        // itself does; left open, it was restored again at every start.
        promptEditedByUser = true
        val describeDefaults = localState.value.drawDefaults.describe
        // The drawing default (core's default with the earlier choice over it);
        // a model this device cannot use leaves the studio's as it was.
        val nextModelId = resolvedDrawDefaultModel(state.value, DrawDefaultPurpose.Describe) ?: localState.value.selectedModelId
        val nextRoute = if (app.inku.mobile.llm.isLocalVisionModel(nextModelId)) DrawRoute.Stages else describeDefaults.drawRoute
        localState.value = localState.value.copy(
            prompt = "",
            ddl = "",
            placementDraft = null,
            pipelineView = null,
            historyAuthority = null,
            historyDescriptionLocked = null,
            historyAuthorityLoading = false,
            descriptionForkRequested = false,
            selectedHistory = null,
            descriptionEditing = false,
            pendingDescriptionParent = null,
            workContextId = null,
            tab = AppTab.Compose,
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            drawRoute = nextRoute,
            sketchMode = describeDefaults.sketchMode,
            descriptionComposition = describeDefaults.descriptionComposition,
            renderWild = describeDefaults.renderWild,
            ownRenderWild = null,
            selectedCatalogId = CatalogSelection.normalizedSelectionId(describeDefaults.catalogId),
            selectedModelId = nextModelId,
            selectedStage2ModelId = nextModelId,
            cameraSourcePhotoPath = null,
            lineageDetached = true,
            ddlEditedAfterGeneration = false,
            cameraCaptureState = localState.value.cameraCaptureState.clearCameraOrigin(),
            selectedCanvasAspect = CanvasAspects.newSelectionOrDefault(describeDefaults.canvasAspect),
            message = null,
        )
        discardDraftsLater(listOfNotNull(abandoned), oldJob, cancel = true)
        discardStoppedDraft()
    }

    internal fun setPlacementDraft(record: String?) {
        localState.value = localState.value.copy(placementDraft = record, ddlEditedAfterGeneration = record != null || localState.value.ddlEditedAfterGeneration)
    }

    internal fun applyPlacementAnswer(source: String, answer: JSONObject) {
        val current = localState.value
        if (source != current.ddl) return
        localState.value = current.copy(
            placementDraft = answer.optJSONObject("placement_record")?.toString() ?: current.placementDraft,
            ddl = answer.opt("source") as? String ?: current.ddl,
            ddlEditedAfterGeneration = true,
            message = null,
        )
    }

    internal fun editPlacement(item: HistoryItemEntity, source: String, answer: JSONObject?, submission: PlacementSubmission?) {
        if (localState.value.workActionsTarget?.id != item.id || state.value.isRunning) return
        val current = localState.value
        if (current.usesPlacementDraft(item)) {
            if (current.ddl != source) return
            closeWorkActions()
        } else {
            if (item.normalizedDdl != source) return
            enterWorkContext(item)
        }
        if (submission != null) {
            requestDdlDraw(localState.value, false, submission)
        } else {
            answer?.let { applyPlacementAnswer(source, it) }
            openDdlEditor()
        }
    }

    fun setDdl(value: String) {
        localState.value = localState.value.copy(ddl = value, ddlEditedAfterGeneration = true, message = null)
    }

    internal suspend fun placementEditor(source: String, newDraft: Boolean, record: String?, target: HistoryItemEntity? = null): app.inku.mobile.pipeline.PlacementEditor {
        val current = state.value
        val parent = target ?: (if (newDraft || current.lineageDetached) null else current.selectedHistory)
        val request = app.inku.mobile.pipeline.PaintRequest(
            description = target?.originalInput ?: if (newDraft) "" else current.prompt,
            stage1Model = current.selectedModelId, stage2Model = current.selectedStage2ModelId,
            colorCatalogId = target?.renderingCatalogId ?: current.selectedCatalogId, canvasAspect = target?.renderingCanvasAspect ?: current.selectedCanvasAspect,
            autoRepair = true, instructionLang = InstructionLanguages.AUTO, uiLang = current.uiLanguage.code,
            executionId = if (newDraft || target != null) null else matchingPipelineExecutionId(current), parentHistoryId = parent?.id,
            importedPlugins = if (newDraft) current.ddlNew?.importedPlugins.orEmpty() else current.importedPlugins,
            renderWild = parent?.drawnWild ?: current.renderWild, placementRecordJson = record,
        )
        return withContext(Dispatchers.IO) { repository.placementEditor(source, request) }
    }

    /** The new-instructions window reads as a new work, with the definitions read into that window. */
    internal suspend fun pluginEditorAnalysis(source: String, language: String, newDraft: Boolean = false): JSONObject {
        val current = localState.value
        return withContext(Dispatchers.IO) {
            if (newDraft) repository.pluginEditorAnalysis(source, language, null, null, current.ddlNew?.importedPlugins.orEmpty())
            else repository.pluginEditorAnalysis(source, language, matchingPipelineExecutionId(current), current.selectedHistory?.id?.takeUnless { current.lineageDetached }, emptyList())
        }
    }

    internal suspend fun pluginOfferConfig(historyId: String): JSONObject? =
        withContext(Dispatchers.IO) { repository.pluginOfferConfig(historyId) }

    internal fun previewDdlRange(preview: DdlRangePreview?) {
        localState.value = localState.value.copy(ddlRangePreview = preview)
    }

    /**
     * Reads a DDL file into the new-instructions window (Swift
     * `NewDdlAuthoringSheet`, Web `DdlEditorDialog` in `new` mode; neither edit
     * window reads files). An `inku.ddl-export.v2` file brings its plugin
     * definitions for the work this window draws. Only the window's draft
     * changes: the studio's instructions, work and run stay as they were.
     */
    fun importDdlFile(text: String): Boolean {
        if (localState.value.ddlNew == null) return false
        val parsed = runCatching { DdlExport.parse(text, if (state.value.uiLanguage.isEnglish) "en" else "ja") }.getOrElse {
            val failure = if (it.message == "ddl_export_requires_v2") strings().ddlImportRequiresV2 else strings().ddlImportInvalid
            localState.value = localState.value.withDdlNewImportError(failure)
            return false
        }
        val notice = listOfNotNull(
            parsed.names.takeIf { it.isNotEmpty() }?.let { strings().ddlImportedPlugins(it) },
            parsed.migratedChanges.takeIf { it > 0 }?.let { strings().ddlImportMigrated(it) },
            (parsed.approximatedWords + parsed.approximatedDefinitionReferenceCount).takeIf { it > 0 }
                ?.let { strings().ddlImportApproximated(parsed.approximatedWords, parsed.approximatedDefinitionReferenceCount) },
        ).joinToString(" ").ifEmpty { null }
        localState.value = localState.value.withDdlNewImport(parsed.ddl.orEmpty(), parsed.plugins, parsed.names, notice)
        return true
    }

    fun ddlImportFailed() {
        localState.value = localState.value.withDdlNewImportError(strings().ddlImportInvalid)
    }

    /** The work's SVG in [profile]; editable and compat are drawn again from its Score. */
    suspend fun exportSvg(item: HistoryItemEntity, profile: String): String =
        withContext(Dispatchers.IO) { repository.exportSvg(item, profile) }

    /** The saved work as `inku.ddl-export.v2` text, for the share sheet. */
    suspend fun ddlExportJson(item: HistoryItemEntity): String =
        withContext(Dispatchers.IO) { repository.ddlExportJson(item) }

    fun setBatchText(value: String) {
        localState.value = localState.value.copy(batchText = value, message = null)
    }

    fun clearBatchText() {
        if (state.value.isDrawing) return
        localState.value = localState.value.copy(batchText = "", message = null)
    }

    fun restoreBatchPrompt(prompt: String) {
        if (state.value.isDrawing) return
        localState.value = localState.value.copy(batchText = prompt, message = null)
    }

    fun setDemoSeed(value: String) {
        localState.value = localState.value.copy(demoSeed = value, message = null)
        persistSetting("demo_seed_phrase", JSONObject().put("value", value).toString())
    }

    fun resetDemoSeed() {
        setDemoSeed(DefaultDemoSeedPhrase)
    }

    fun setDemoIntervalSeconds(value: Int) {
        val normalized = value.coerceIn(1, 999)
        localState.value = localState.value.copy(demoIntervalSeconds = normalized, message = null)
        persistSetting("demo_interval_seconds", JSONObject().put("value", normalized).toString())
    }

    fun setCatalog(id: String) {
        val selectionId = CatalogSelection.normalizedSelectionId(id)
        localState.value = localState.value.copy(selectedCatalogId = selectionId)
        persistSetting("color_catalog", JSONObject().put("value", selectionId).toString())
    }

    fun setCanvasAspect(id: String) {
        val selected = CanvasAspects.newSelectionOrDefault(id)
        localState.value = localState.value.copy(selectedCanvasAspect = selected)
        persistSetting("canvas_aspect", JSONObject().put("value", selected).toString())
    }

    fun setSelectedModel(modelId: String) {
        localState.value = localState.value.copy(
            selectedModelId = modelId,
            selectedStage2ModelId = modelId,
            message = null,
        )
        warmupLiteRtModels(modelId)
    }

    fun setTab(tab: AppTab) {
        if (tab != AppTab.Settings) repository.chatGptPlan.cancelAuthorization()
        val current = localState.value
        if (current.tab == AppTab.History && tab != AppTab.History) presentationNavigationSerial++
        localState.value = current.copy(
            tab = tab,
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            settingsPane = if (tab == AppTab.Settings && current.tab != AppTab.Settings) SettingsPane.Home else current.settingsPane,
            settingsReturnTab = if (tab == AppTab.Settings && current.tab != AppTab.Settings) current.tab else current.settingsReturnTab,
        )
        // web refetches when the lineage tab comes up (+page.svelte:4556).
        if (tab == AppTab.Lineage) refreshLineage()
    }

    /** Return to the same description and work; only New work clears them. */
    fun openStudio() {
        if (askBeforeDroppingCandidates(::openStudio)) return
        if (localState.value.isDrawing) {
            setTab(AppTab.Compose)
            return
        }
        // A proposal waiting for 承認 or 辞退 stays on screen until it is
        // answered (SPEC 2026-10-12); 「新しい作品」 is what drops it, and says so
        // by cancelling the run. Leaving it here used to hide the answer with
        // no way back to it.
        if (localState.value.pipelineView?.patchProposal != null) {
            setTab(AppTab.Compose)
            localState.value = localState.value.copy(
                composeMode = ComposeMode.Write,
                canvasPresentationMode = false, presentationHistory = null, presentationSequence = emptyList(),
            )
            return
        }
        closeRefinement()
        val current = localState.value
        lineageJob?.cancel()
        presentationNavigationSerial++
        promptEditedByUser = true
        localState.value = current.returnToDescriptionWorkspace()
    }

    fun closeSettings() {
        repository.chatGptPlan.cancelAuthorization()
        localState.value = localState.value.copy(tab = localState.value.settingsReturnTab, settingsPane = SettingsPane.Home)
        phone.navigation.closeSettings()
    }

    fun openWorkActions(item: HistoryItemEntity) {
        if (state.value.isRunning || item.trashed) return
        localState.value = localState.value.copy(workActionsTarget = item)
    }

    fun closeWorkActions() {
        localState.value = localState.value.copy(workActionsTarget = null)
    }

    fun openCanvasSearch() {
        if (state.value.isRunning) return
        // A fresh read for each opening: works saved since the last search count.
        canvasSearchIndex = null
        localState.value = localState.value.copy(canvasSearchOpen = true)
        setCanvasSearchQuery(localState.value.canvasSearchQuery)
    }

    /**
     * The works the open search reads, with each one's description hash, read
     * once when the search opens rather than on every keystroke.
     */
    @Volatile private var canvasSearchIndex: List<Pair<app.inku.mobile.data.db.CanvasSearchEntry, String>>? = null

    fun closeCanvasSearch() {
        canvasSearchIndex = null
        canvasSearchSerial++
        canvasSearchJob?.cancel()
        localState.value = localState.value.copy(canvasSearchOpen = false, canvasSearchBusy = false)
    }

    fun setCanvasSearchQuery(value: String) {
        val query = value.take(200)
        val serial = ++canvasSearchSerial
        canvasSearchJob?.cancel()
        localState.value = localState.value.copy(canvasSearchQuery = query, canvasSearchBusy = true, canvasSearchFailed = false, canvasSearchResultIds = emptyList())
        canvasSearchJob = guardedScope.launch {
            delay(250)
            runCatching {
                withContext(Dispatchers.IO) {
                    val index = canvasSearchIndex ?: repository.canvasSearchEntries()
                        .map { it to it.descriptionHash() }.also { canvasSearchIndex = it }
                    val trimmed = query.trim().lowercase()
                    val idSearch = if (trimmed.isNotEmpty()) app.inku.mobile.data.db.HistoryIdSearch.forQuery(trimmed) else null
                    index.filter { (entry, hash) -> entry.matches(query, hash, idSearch) }.map { (entry, _) -> entry.id }
                }
            }.onSuccess { ids ->
                if (serial == canvasSearchSerial && localState.value.canvasSearchOpen) {
                    localState.value = localState.value.copy(canvasSearchBusy = false, canvasSearchResultIds = ids)
                }
            }.onFailure { error ->
                if (error is CancellationException) throw error
                if (serial == canvasSearchSerial) localState.value = localState.value.copy(canvasSearchBusy = false, canvasSearchFailed = true)
            }
        }
    }

    fun selectCanvasSearchResult(id: String) {
        if (state.value.isRunning || id !in localState.value.canvasSearchResultIds) return
        val serial = canvasSearchSerial
        guardedScope.launch {
            val item = withContext(Dispatchers.IO) { repository.getHistoryById(id) } ?: return@launch
            if (serial != canvasSearchSerial || !localState.value.canvasSearchOpen || state.value.isRunning || item.trashed) return@launch
            closeCanvasSearch()
            selectHistory(item)
        }
    }

    fun openReplayComparison(item: HistoryItemEntity) {
        if (state.value.isRunning || item.trashed) return
        enterWorkContext(item)
        closeRefinement()
        val serial = ++replaySerial
        localState.value = localState.value.copy(replayOpen = true, replayBusy = true, replayComparison = null, replayError = null, replaySavedHistoryId = null)
        replayJob = guardedScope.launch {
            try {
                val comparison = withContext(Dispatchers.IO) { repository.replaySavedWork(item.id) }
                if (serial == replaySerial && localState.value.replayOpen) {
                    localState.value = localState.value.copy(replayComparison = comparison)
                }
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                if (serial == replaySerial) localState.value = localState.value.copy(replayError = messageFor(error, strings(), strings().statusDrawFailed))
            } finally {
                if (serial == replaySerial) localState.value = localState.value.copy(replayBusy = false)
            }
        }
    }

    fun closeReplayComparison() {
        if (localState.value.replaySaving) return
        replaySerial++
        replayJob?.cancel()
        localState.value = localState.value.copy(replayOpen = false, replayBusy = false, replayComparison = null, replayError = null)
    }

    fun saveReplayComparison() {
        val current = localState.value
        if (current.replayBusy || current.replaySaving || current.replaySavedHistoryId != null) return
        val comparison = current.replayComparison ?: return
        localState.value = current.copy(replaySaving = true, replayError = null)
        guardedScope.launch {
            try {
                val saved = withContext(Dispatchers.IO) { repository.saveReplayChild(comparison) }
                localState.value = localState.value.copy(replaySavedHistoryId = saved.id)
                refreshLineage()
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                localState.value = localState.value.copy(replayError = messageFor(error, strings(), strings().statusSaveFailed))
            } finally {
                localState.value = localState.value.copy(replaySaving = false)
            }
        }
    }

    suspend fun loadHistoryEntity(historyId: String): HistoryItemEntity? =
        withContext(Dispatchers.IO) { repository.getHistoryById(historyId) }

    fun setHistoryRevisionOnly(value: Boolean) {
        localState.value = localState.value.copy(historyRevisionOnly = value)
    }

    /** The library's model filter; null, or an empty one, lists every model. */
    fun setHistoryModelFilter(value: app.inku.mobile.ui.home.LibraryModelFilter?) {
        localState.value = localState.value.copy(historyModelFilter = value?.takeIf { it.key != null })
    }

    fun observeWorkAnnotation(historyId: String): kotlinx.coroutines.flow.Flow<app.inku.mobile.data.db.WorkAnnotationEntity?> =
        repository.observeAnnotation(historyId)

    fun saveWorkAnnotation(historyId: String, note: String?, forRevision: Boolean) {
        guardedScope.launch {
            withContext(Dispatchers.IO) {
                repository.saveAnnotation(historyId, note, forRevision)
            }
        }
    }

    fun toggleWorkForRevision(historyId: String) {
        guardedScope.launch {
            withContext(Dispatchers.IO) {
                val existing = repository.getAnnotation(historyId)
                repository.saveAnnotation(historyId, existing?.note, !(existing?.forRevision ?: false))
            }
        }
    }

    suspend fun sentPrompts(historyId: String) = withContext(Dispatchers.IO) { repository.sentPrompts(historyId) }

    internal suspend fun previewWorkPack(pack: app.inku.mobile.data.workpack.WorkPack): JSONObject =
        withContext(Dispatchers.IO) { repository.previewWorkPack(pack) }

    internal suspend fun importWorkPack(pack: app.inku.mobile.data.workpack.WorkPack): Int =
        withContext(Dispatchers.IO) { repository.importWorkPack(pack) }

    internal suspend fun exportWorkPack(id: String): ByteArray =
        withContext(Dispatchers.IO) { repository.exportWorkPack(id) }

    internal suspend fun exportWorkPackMany(ids: Collection<String>): ByteArray =
        withContext(Dispatchers.IO) { repository.exportWorkPackMany(ids) }

    internal suspend fun loadContactSheetItems(ids: Collection<String>): List<HistoryItemEntity> =
        withContext(Dispatchers.IO) {
            app.inku.mobile.ui.export.loadContactSheetWorks(ids, repository::getHistoryById)
        }

    fun setClipboardImageHeight(heightPx: Int) {
        val normalized = if (heightPx >= 2160) 2160 else 1080
        localState.value = localState.value.copy(clipboardImageHeight = normalized)
        persistSetting(SETTING_KEY_CLIPBOARD_IMAGE_HEIGHT, JSONObject().put("value", normalized).toString())
    }

    fun setHistoryGroupMode(mode: HistoryGroupMode) {
        localState.value = localState.value.copy(historyGroupMode = mode)
        if (mode == HistoryGroupMode.ByLineage) {
            viewModelScope.launch {
                val roots = runCatching { withContext(Dispatchers.IO) { repository.historyRootMap() } }.getOrDefault(emptyMap())
                localState.value = localState.value.copy(historyRootById = roots)
            }
        }
    }

    fun setHistoryDescriptionOrder(order: app.inku.mobile.ui.home.DescriptionOrder) {
        localState.value = localState.value.copy(historyDescriptionOrder = order)
        persistSetting(SETTING_KEY_HISTORY_DESCRIPTION_ORDER, app.inku.mobile.ui.home.descriptionOrderSetting(order))
    }

    // Fixed once a work is saved (see DescriptionGroupFacts), so each work is read once.
    private val descriptionGroupFactsById = java.util.concurrent.ConcurrentHashMap<String, app.inku.mobile.data.db.DescriptionGroupFacts>()

    /** The library's "group by description", from the core; called only when the shown works change. */
    internal suspend fun descriptionGroups(items: List<HistoryListItem>): List<app.inku.mobile.ui.home.LibraryItemGroup> =
        withContext(Dispatchers.IO) {
            val missing = items.map { it.id }.filterNot(descriptionGroupFactsById::containsKey)
            if (missing.isNotEmpty()) descriptionGroupFactsById.putAll(repository.descriptionGroupFacts(missing))
            app.inku.mobile.ui.home.groupLibraryItemsByDescription(items, descriptionGroupFactsById)
        }

    /**
     * The groups with what the column layouts read of each work (its shown
     * composition record's form, and the edge it inherits it through). The
     * records are read again whenever the shown works change: an ancestor
     * moved to the trash changes what its children show.
     */
    internal suspend fun descriptionLibrary(items: List<HistoryListItem>): app.inku.mobile.ui.home.DescriptionLibrary =
        withContext(Dispatchers.IO) {
            val groups = descriptionGroups(items)
            val records = repository.compositionRecordsOf(items.map { it.id })
            app.inku.mobile.ui.home.DescriptionLibrary(
                groups = groups,
                compositions = records.mapValues { (_, record) -> app.inku.mobile.ui.home.descriptionCompositionOf(record) },
            )
        }

    fun recordBackupTimestamp(timestamp: Long) {
        localState.value = localState.value.copy(lastBackupAt = timestamp)
        persistSetting(SETTING_KEY_LAST_BACKUP_AT, JSONObject().put("value", timestamp).toString())
    }

    internal suspend fun savedWorkContext(historyId: String): JSONObject? = withContext(Dispatchers.IO) {
        repository.readManagedHistory(AndroidWorkPipeline.OWNER_ID, historyId)?.forkContextJson?.let(::JSONObject)
    }

    /** Establish the immutable target before any edit changes the shared pipeline input. */
    private fun enterWorkContext(item: HistoryItemEntity) {
        val current = localState.value
        if (current.workContextId == item.id) {
            // Closes the lineage map as the slow path's applyHistorySelection(item, Compose) does.
            localState.value = current.copy(workActionsTarget = null, canvasPresentationMode = false, presentationHistory = null, presentationSequence = emptyList(), lineageOverviewOpen = false)
            return
        }
        val returnTo = authoringReturnState
        authoringReturnState = when {
            returnTo == null -> current.copy(workActionsTarget = null)
            // Entered again from Works -- its list or its full screen -- after
            // the bottom bar left an earlier work's context. Back goes to where
            // this entry was made; the draft kept is still the one from before
            // the first work. Kept whole, back went to the first work's viewer.
            current.tab == AppTab.History || current.presentationHistory != null -> returnTo.copy(
                tab = current.tab,
                canvasPresentationMode = current.canvasPresentationMode,
                presentationHistory = current.presentationHistory,
                presentationSequence = current.presentationSequence,
            )
            else -> returnTo
        }
        applyHistorySelection(item, AppTab.Compose)
        localState.value = localState.value.copy(
            workContextId = item.id,
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            workActionsTarget = null,
        )
    }

    fun editWorkDescription(item: HistoryItemEntity) {
        if (state.value.isRunning) return
        enterWorkContext(item)
        localState.value = localState.value.copy(
            tab = AppTab.Compose, descriptionEditing = true, composeMode = ComposeMode.Write,
            // 「記述を変える」 is the request to draw from a changed description.
            // A work led by its DDL (a 推敲 child, an edited DDL) otherwise
            // opened with the field locked and 描画する doing nothing, until
            // 「記述から新しい作品を作る」 was found and pressed.
            descriptionForkRequested = true,
        )
    }

    fun editWorkInstructions(item: HistoryItemEntity) {
        if (state.value.isRunning) return
        enterWorkContext(item)
        openLineageDdlEditor(item)
    }

    fun refineWork(item: HistoryItemEntity, subview: RefinementSubview) {
        if (state.value.isRunning) return
        if (subview != RefinementSubview.Model) {
            enterWorkContext(item)
            openRefinement(item, subview)
            return
        }
        guardedScope.launch {
            try {
                requireModelComparisonAllowed { withContext(Dispatchers.IO) { repository.isDescriptionLocked(item) } }
                if (state.value.isRunning) return@launch
                enterWorkContext(item)
                openRefinement(item, subview)
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().drawingContextUnreadable))
            }
        }
    }

    /** Open a remaining refinement on the same immutable saved-work target. */
    fun refineWork(item: HistoryItemEntity, element: RefinementElement) {
        if (state.value.isRunning) return
        enterWorkContext(item)
        localState.value = localState.value.copy(refinementElement = element)
        openRefinement(item, RefinementSubview.Adjust)
    }

    fun openWorkLineage(item: HistoryItemEntity) {
        if (state.value.isRunning) return
        closeRefinement()
        enterWorkContext(item)
        localState.value = localState.value.copy(tab = AppTab.Lineage)
        refreshLineage()
    }

    fun openWorkLineage(item: HistoryListItem) {
        guardedScope.launch {
            repository.getHistoryById(item.id)?.let { openWorkLineage(it) }
        }
    }

    fun showWorkSketch(item: HistoryItemEntity) {
        if (state.value.isRunning) return
        localState.value = localState.value.copy(workActionsTarget = null, workSketchTarget = item)
    }

    fun closeWorkSketch() {
        localState.value = localState.value.copy(workSketchTarget = null)
    }

    fun openCompositionFormSheet(item: HistoryItemEntity) {
        localState.value = localState.value.copy(
            workActionsTarget = null,
            compositionFormTarget = item,
        )
    }

    fun closeCompositionFormSheet() {
        localState.value = localState.value.copy(compositionFormTarget = null)
    }

    fun openWorkPlaceSheet(item: HistoryItemEntity) {
        localState.value = localState.value.copy(
            workActionsTarget = null,
            workPlaceTarget = item,
        )
    }

    fun closeWorkPlaceSheet() {
        localState.value = localState.value.copy(workPlaceTarget = null)
    }

    suspend fun loadWorkPlaceBoxes(item: HistoryItemEntity): app.inku.mobile.ui.refinement.PlaceBoxesView =
        withContext(Dispatchers.IO) {
            val raw = runCatching { repository.workPlaceBoxes(item) }.getOrElse {
                return@withContext app.inku.mobile.ui.refinement.PlaceBoxesView(
                    units = emptyList(),
                    freeLines = false,
                    error = it.message ?: "unavailable",
                )
            }
            app.inku.mobile.ui.refinement.parsePlaceBoxesResponse(raw)
        }

    fun applyWorkPlaceMove(item: HistoryItemEntity, chunkTitle: String, slotId: String) {
        if (state.value.isRunning) return
        val current = state.value
        closeWorkPlaceSheet()
        val runId = beginDrawingRun(keepDescriptionParent = false)
        drawingJob = guardedScope.launch {
            try {
                // 「配置を変える」 is a `layout_change` with the core's `place`
                // (SPEC 12.6.3, composition_rules.rs), drawn with the parent's
                // render and composition seeds as the Swift host does.
                val (moved, metadata) = withContext(Dispatchers.IO) {
                    val moved = repository.applyWorkPlaceMove(item, chunkTitle, slotId)
                    moved to repository.compositionEdgeMetadata(
                        item,
                        "layout_change",
                        JSONObject().put("derivation_metadata", JSONObject().put("place", moved.place)),
                    )
                }
                if (!isCurrentDrawingRun(runId)) return@launch
                val saved = withContext(Dispatchers.IO) {
                    repository.composeFromDdl(
                        description = item.originalInput,
                        ddl = moved.ddl,
                        catalogId = item.renderingCatalogId,
                        canvasAspect = item.renderingCanvasAspect,
                        stage1ModelId = item.stage1Model ?: current.selectedModelId,
                        stage2ModelId = item.stage2Model ?: current.selectedStage2ModelId,
                        autoRepair = false,
                        lineage = LineageDeclaration(
                            parentNodeId = item.lineageNodeId,
                            derivationKind = "layout_change",
                            derivationMetadata = metadata,
                        ),
                        seeds = PaintSeeds.of(item),
                        instructionLang = item.instructionLangResolved ?: InstructionLanguages.AUTO,
                        uiLang = current.uiLanguage.code,
                        sourceText = item.sourceText,
                        parentHistoryId = item.id,
                        renderWild = item.drawnWild,
                    )
                }
                if (!isCurrentDrawingRun(runId)) return@launch
                adoptSavedHistory(saved, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { s ->
                    s.copy(
                        prompt = saved.originalInput,
                        ddl = saved.normalizedDdl.orEmpty(),
                        ddlEditedAfterGeneration = false,
                        isDrawing = false,
                        quickDrawCompletionId = if (s.tab != AppTab.Compose) saved.id else s.quickDrawCompletionId,
                        quickDrawHapticSerial = s.quickDrawHapticSerial + 1,
                        message = strings().statusRendered(saved.renderHashShort),
                    )
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Throwable) {
                if (isCurrentDrawingRun(runId)) {
                    localState.value = localState.value.copy(
                        isDrawing = false,
                        message = messageFor(error, strings(), strings().operationFailed),
                    )
                }
            }
        }
    }

    /** [wild] is the window's stroke-limit switch, for this drawing only. */
    fun redrawWithCompositionForm(item: HistoryItemEntity, form: String?, mainLaw: String?, wild: Boolean) {
        if (state.value.isRunning) return
        val current = state.value
        val sourceText = sourceTextOf(item)
        if (!hasDescription(item.sourceText ?: item.originalInput)) return
        validateModelsForRun(current)?.let { error ->
            localState.value = localState.value.copy(message = error)
            return
        }
        closeCompositionFormSheet()
        val runId = beginDrawingRun(keepDescriptionParent = false)
        drawingJob = guardedScope.launch {
            try {
                val saved = withContext(Dispatchers.IO) {
                    // The core writes the edge's keys from the parent's own
                    // answer: {main_law_from, main_law_to, form} or
                    // {form_from, form_to} (composition_rules.rs), and refuses a
                    // parent held by its DDL before anything is sent.
                    val metadata = repository.compositionEdgeMetadata(
                        item,
                        app.inku.mobile.pipeline.CompositionEdgeMetadata.COMPOSITION_FORM_CHANGE,
                        JSONObject().apply {
                            form?.let { put("composition_form", it) }
                            mainLaw?.let { put("composition_main_law", it) }
                        },
                    )
                    repository.paint(
                        description = sourceText,
                        catalogId = item.renderingCatalogId,
                        canvasAspect = item.renderingCanvasAspect,
                        stage1ModelId = current.selectedModelId,
                        stage2ModelId = current.selectedStage2ModelId,
                        autoRepair = true,
                        lineage = LineageDeclaration(
                            parentNodeId = item.lineageNodeId,
                            derivationKind = app.inku.mobile.pipeline.CompositionEdgeMetadata.COMPOSITION_FORM_CHANGE,
                            derivationMetadata = metadata,
                        ),
                        instructionLang = InstructionLanguages.AUTO,
                        uiLang = current.uiLanguage.code,
                        sourceText = sourceText,
                        sketch = SketchInput(requested = current.sketchMode == SketchMode.On),
                        parentHistoryId = item.id,
                        renderWild = wild,
                        readAndDraw = true,
                        placement = current.drawDefaults.describe.placement,
                        descriptionComposition = true,
                        compositionForm = form,
                        compositionMainLaw = mainLaw,
                    )
                }
                if (!isCurrentDrawingRun(runId)) return@launch
                adoptSavedHistory(saved, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { s ->
                    s.copy(
                        prompt = saved.originalInput,
                        ddl = saved.normalizedDdl.orEmpty(),
                        ddlEditedAfterGeneration = false,
                        isDrawing = false,
                        quickDrawCompletionId = if (s.tab != AppTab.Compose) saved.id else s.quickDrawCompletionId,
                        quickDrawHapticSerial = s.quickDrawHapticSerial + 1,
                        message = strings().statusRendered(saved.renderHashShort),
                    )
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: PipelineInteractionRequired) {
                if (isCurrentDrawingRun(runId)) presentPipelineInteraction(error)
            } catch (error: Throwable) {
                if (isCurrentDrawingRun(runId)) {
                    localState.value = localState.value.copy(
                        isDrawing = false,
                        message = messageFor(error, strings(), strings().operationFailed),
                    )
                }
            }
        }
    }

    /** [wild] is the window's stroke-limit switch, for this drawing only. */
    fun redrawWorkSketch(item: HistoryItemEntity, mode: SketchMode, wild: Boolean) {
        if (state.value.isRunning) return
        enterWorkContext(item)
        closeWorkSketch()
        redrawSketch(item, mode, wild)
    }

    fun redrawWorkSketchText(item: HistoryItemEntity, text: String, wild: Boolean) {
        if (state.value.isRunning) return
        enterWorkContext(item)
        closeWorkSketch()
        redrawSketchText(item, text, wild)
    }

    fun finishDescriptionEditing() {
        localState.value = localState.value.copy(descriptionEditing = false, descriptionFocused = false)
    }

    fun closeWorkContext() {
        if (state.value.isRunning) return
        val source = authoringReturnState ?: return
        closeRefinement()
        lineageJob?.cancel()
        localState.value = localState.value.withOwnWild().restoreAuthoring(source).copy(workActionsTarget = null, workSketchTarget = null)
        authoringReturnState = null
        if (source.tab == AppTab.Lineage) refreshLineage()
    }

    /** Restore only the workspace; provider settings and download progress remain current. */
    private fun InkuUiState.restoreAuthoring(source: InkuUiState): InkuUiState = copy(
        prompt = source.prompt, ddl = source.ddl, ddlEditedAfterGeneration = source.ddlEditedAfterGeneration,
        placementDraft = source.placementDraft,
        pipelineView = source.pipelineView, historyAuthority = source.historyAuthority,
        historyDescriptionLocked = source.historyDescriptionLocked,
        historyAuthorityLoading = source.historyAuthorityLoading, descriptionForkRequested = source.descriptionForkRequested,
        selectedHistory = source.selectedHistory, selectedCatalogId = source.selectedCatalogId,
        pendingDescriptionParent = source.pendingDescriptionParent,
        selectedCanvasAspect = source.selectedCanvasAspect, sketchMode = source.sketchMode,
        drawRoute = source.drawRoute, descriptionComposition = source.descriptionComposition,
        lineageDetached = source.lineageDetached, cameraSourcePhotoPath = source.cameraSourcePhotoPath,
        cameraCaptureState = source.cameraCaptureState, importedPlugins = source.importedPlugins,
        composeMode = source.composeMode,
        tab = source.tab, renderTab = source.renderTab, descriptionEditing = source.descriptionEditing,
        workContextId = source.workContextId, descriptionFocused = false, ddlEditorOpen = false, ddlNew = null,
        confirmDdlOverwrite = false, canvasPresentationMode = source.canvasPresentationMode,
        presentationHistory = source.presentationHistory, presentationSequence = source.presentationSequence,
        lineageGraph = source.lineageGraph, lineageLoading = false, message = source.message,
        refinementOpen = source.refinementOpen, refinementParent = source.refinementParent,
        refinementCandidates = source.refinementCandidates, refinementPreviewId = source.refinementPreviewId,
        refinementSubview = source.refinementSubview, refinementStatus = source.refinementStatus,
        refinementBusy = false, refinementCanAbort = false,
        refinementWildOverride = source.refinementWildOverride, modelCompareFailedModels = source.modelCompareFailedModels,
        colorArrangementExhausted = source.colorArrangementExhausted, groundCurrentLabel = source.groundCurrentLabel,
        replayOpen = false, replayBusy = false, replaySaving = false, replayComparison = null,
        replaySavedHistoryId = null, replayError = null, canvasSearchOpen = false,
    )

    fun setSettingsPane(panel: SettingsPane) {
        if (panel != SettingsPane.ChatGpt) repository.chatGptPlan.cancelAuthorization()
        localState.value = localState.value.copy(settingsPane = panel, message = null)
    }

    /**
     * The connection's one action that signs in (the core's `primary`):
     * `sign_in`, `grant_plan` ([consent]) or `new_sign_in` ([newRegistration]).
     * A failure is the connection's status, not a message kept on screen.
     */
    fun authorizeChatGpt(consent: Boolean = false, newRegistration: Boolean = false) {
        guardedScope.launch {
            try {
                val url = withContext(Dispatchers.IO) {
                    repository.chatGptPlan.authorize(consent, newRegistration, !state.value.uiLanguage.isEnglish)
                }
                mutableChatGptAuthorizationRequests.emit(url)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) { repository.chatGptPlan.showFailure((error as? app.inku.mobile.llm.ChatGptException)?.code ?: "chatgpt_auth_unavailable") }
        }
    }

    fun cancelChatGptAuthorization() = repository.chatGptPlan.cancelAuthorization()
    fun chatGptBrowserUnavailable() = repository.chatGptPlan.browserUnavailable()

    /** 「利用枠を確認して再試行」 (the core's `retry`: its `resume`). */
    fun retryChatGptQuota() {
        val id = state.value.chatGptPlan.activeProfileId ?: return
        guardedScope.launch {
            try { withContext(Dispatchers.IO) { repository.chatGptPlan.retryQuota(id) } }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (error: app.inku.mobile.llm.ChatGptException) { repository.chatGptPlan.showFailure(error.code) }
        }
    }

    /** 「サインアウト」, asked first: revokes and drops the tokens, keeping the registration (its `client_id`). */
    fun signOutChatGpt() {
        stopOnpuImmediately()
        val id = state.value.chatGptPlan.activeProfileId ?: return
        guardedScope.launch {
            try { withContext(Dispatchers.IO) { repository.chatGptPlan.signOut(id) } }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (error: app.inku.mobile.llm.ChatGptException) { repository.chatGptPlan.showFailure(error.code) }
        }
    }

    /**
     * Saves the core's `sign_in_publication_draft` body: [models] in the list's
     * order and [purposes] for every model (Web's `/api/me/chatgpt/models/settings`).
     * The purposes are also kept in `model_purposes`, which the drawing choices read.
     */
    fun publishChatGptModels(session: app.inku.mobile.llm.ChatGptSessionRef, models: List<String>, purposes: Map<String, List<String>>) {
        guardedScope.launch {
            try {
                val json = JSONObject().apply { purposes.forEach { (id, items) -> put(id, JSONArray(items)) } }
                withContext(Dispatchers.IO) { repository.chatGptPlan.publishModels(session, models, json) }
                saveModelPurposes("chatgpt", purposes)
                localState.value = localState.value.copy(message = strings().modelSettingsSaved)
            } catch (error: app.inku.mobile.llm.ChatGptException) { localState.value = localState.value.copy(message = strings().chatGptError(error.code)) }
        }
    }

    fun openModelSelection() {
        val current = localState.value
        modelSelectionSnapshot = current.selectedModelId to current.selectedStage2ModelId
        localState.value = current.copy(modelSelectionOpen = true, message = null)
    }

    fun confirmModelSelection() {
        modelSelectionSnapshot = null
        val current = localState.value
        val unifiedModelId = current.selectedModelId
        val selectedState = state.value
        val selectedProvider = app.inku.mobile.llm.ModelRouting(selectedState.providerSettings,
            selectedState.providerModelCandidates, selectedState.modelCatalogObservations, selectedState.modelPurposes,
            selectedState.chatGptPlan).target(unifiedModelId, "pipeline", "stage1", "generate_sketch").optString("provider")
        persistSetting("model_selection", JSONObject()
            .put("stage1_model", unifiedModelId)
            .put("stage2_model", unifiedModelId)
            .put("stage1_provider", selectedProvider)
            .put("stage2_provider", selectedProvider)
            .toString())
        localState.value = current.copy(
            selectedModelId = unifiedModelId,
            selectedStage2ModelId = unifiedModelId,
            drawRoute = if (app.inku.mobile.llm.isLocalVisionModel(unifiedModelId)) DrawRoute.Stages else current.drawRoute,
            modelSelectionOpen = false,
            message = null,
        )
        warmupLiteRtModels(unifiedModelId)
    }

    fun cancelModelSelection() {
        val snapshot = modelSelectionSnapshot
        modelSelectionSnapshot = null
        localState.value = localState.value.copy(
            selectedModelId = snapshot?.first ?: localState.value.selectedModelId,
            selectedStage2ModelId = snapshot?.second ?: localState.value.selectedStage2ModelId,
            modelSelectionOpen = false,
            message = null,
        )
    }

    fun openCatalogSelection() {
        val current = localState.value
        catalogSelectionSnapshot = current.selectedCatalogId
        localState.value = current.copy(catalogSelectionOpen = true, message = null)
    }

    fun confirmCatalogSelection() {
        catalogSelectionSnapshot = null
        localState.value = localState.value.copy(catalogSelectionOpen = false, message = null)
    }

    fun cancelCatalogSelection() {
        val snapshot = catalogSelectionSnapshot
        catalogSelectionSnapshot = null
        // `setCatalog` saves every choice as it is tapped, so a cancel has to
        // save the value it restores too; otherwise the next start brings back
        // the choice that was just cancelled.
        if (snapshot != null && snapshot != localState.value.selectedCatalogId) {
            persistSetting("color_catalog", JSONObject().put("value", snapshot).toString())
        }
        localState.value = localState.value.copy(
            selectedCatalogId = snapshot ?: localState.value.selectedCatalogId,
            catalogSelectionOpen = false,
            message = null,
        )
    }

    fun openCanvasSelection() {
        localState.value = localState.value.copy(canvasSelectionOpen = true, message = null)
    }

    fun closeTransientPanel() {
        localState.value = localState.value.copy(canvasSelectionOpen = false, catalogSelectionOpen = false, modelSelectionOpen = false, message = null)
    }

    fun setComposeMode(mode: ComposeMode) {
        localState.value = localState.value.copy(composeMode = mode)
    }

    fun setDescriptionFocused(focused: Boolean) {
        if (localState.value.descriptionFocused == focused) return
        localState.value = localState.value.copy(descriptionFocused = focused)
    }

    fun setRenderTab(tab: RenderTab) {
        localState.value = localState.value.copy(renderTab = tab)
    }

    fun setCanvasZoom(value: Float) {
        localState.value = localState.value.copy(canvasZoom = value.coerceIn(CANVAS_ZOOM_MIN, CANVAS_ZOOM_MAX))
    }

    fun scaleCanvasZoom(multiplier: Float) {
        val current = localState.value
        localState.value = current.copy(canvasZoom = (current.canvasZoom * multiplier).coerceIn(CANVAS_ZOOM_MIN, CANVAS_ZOOM_MAX))
    }

    /** Back to fit. The pan goes with it: an unzoomed canvas cannot be off-centre. */
    fun resetCanvasZoom() {
        localState.value = localState.value.copy(canvasZoom = CANVAS_FIT_ZOOM, canvasPanX = 0f, canvasPanY = 0f)
    }

    /**
     * The double tap in presentation: fit <-> 1:1, as web's `CanvasPanel` does.
     *
     * The caller measures `oneToOneZoom`, because only the layout knows how many
     * pixels the fitted artwork got. Off fit, the tap always returns to fit --
     * that is the state one wants back after looking closely.
     */
    fun toggleCanvasZoom(oneToOneZoom: Float) {
        val current = localState.value
        val atFit = abs(current.canvasZoom - CANVAS_FIT_ZOOM) < CANVAS_ZOOM_EPSILON
        if (!atFit) {
            resetCanvasZoom()
            return
        }
        localState.value = current.copy(
            canvasZoom = oneToOneZoom.coerceIn(CANVAS_ZOOM_MIN, CANVAS_ZOOM_MAX),
            canvasPanX = 0f,
            canvasPanY = 0f,
        )
    }

    fun enterCanvasPresentationMode() {
        presentationNavigationSerial++
        localState.value = localState.value.copy(
            canvasZoom = CANVAS_FIT_ZOOM,
            canvasPanX = 0f,
            canvasPanY = 0f,
            canvasPresentationMode = true,
            presentationHistory = null,
            presentationSequence = emptyList(),
        )
    }

    /** Present a gallery work without changing the work or description selected for editing. */
    fun openHistoryPresentation(item: HistoryListItem, filteredIds: List<String>) {
        val request = ++presentationNavigationSerial
        val sequence = filteredIds.distinct().takeIf { item.id in it } ?: listOf(item.id)
        guardedScope.launch {
            val work = repository.getHistoryById(item.id) ?: return@launch
            if (request != presentationNavigationSerial) return@launch
            localState.value = localState.value.copy(
                tab = AppTab.History,
                canvasZoom = CANVAS_FIT_ZOOM,
                canvasPanX = 0f,
                canvasPanY = 0f,
                canvasPresentationMode = true,
                presentationHistory = work,
                presentationSequence = sequence,
            )
        }
    }

    /**
     * Leave the full screen.
     *
     * This used to be `resetCanvasZoom`, which meant the close button and the
     * zoom reset were the same call and neither could be done without the other.
     */
    fun exitCanvasPresentationMode() {
        presentationNavigationSerial++
        val current = localState.value
        localState.value = current.copy(
            canvasZoom = CANVAS_FIT_ZOOM,
            canvasPanX = 0f,
            canvasPanY = 0f,
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            tab = if (current.presentationHistory != null) AppTab.History else current.tab,
        )
    }

    /** Leave the gallery viewer and explicitly load this work into the editor. */
    fun editPresentedHistory() {
        val work = localState.value.presentationHistory ?: localState.value.selectedHistory ?: return
        openWorkActions(work)
    }

    fun panCanvas(dx: Float, dy: Float) {
        val current = localState.value
        if (current.canvasZoom <= CANVAS_FIT_ZOOM) return
        localState.value = current.copy(
            canvasPanX = (current.canvasPanX + dx).coerceIn(-500f, 500f),
            canvasPanY = (current.canvasPanY + dy).coerceIn(-500f, 500f),
        )
    }

    fun setDisplaySafeMarginsEnabled(enabled: Boolean) {
        localState.value = localState.value.copy(displaySafeMarginsEnabled = enabled)
        persistSetting(SETTING_KEY_DISPLAY_SAFE_MARGINS, JSONObject().put("enabled", enabled).toString())
    }

    fun setShowTooltips(enabled: Boolean) {
        localState.value = localState.value.copy(showTooltips = enabled)
        persistSetting(SETTING_KEY_SHOW_TOOLTIPS, showTooltipsSetting(enabled))
    }

    fun setDeveloperMode(enabled: Boolean) {
        localState.update { it.copy(developerMode = enabled) }
        persistSetting(SETTING_KEY_DEVELOPER_MODE, JSONObject().put("enabled", enabled).toString())
    }

    fun toggleOnpu(work: HistoryItemEntity?) {
        val current = localState.value
        if (current.onpuPlaying) {
            onpuPlayer.fadeOut()
            return
        }
        if (current.onpuPreparing) {
            stopOnpuImmediately()
            localState.update { it.copy(message = strings().onpuStopped) }
            return
        }
        val reason = onpuBlockedReason(current, work, strings())
        if (reason != null) {
            localState.update { it.copy(message = reason) }
            return
        }
        playOnpu(requireNotNull(work).id, announced = true)
    }

    /** [announced]: the studio says on screen that the Onpu is prepared and playing; the exhibit shows it itself. */
    private fun playOnpu(id: String, announced: Boolean) {
        onpuWorkId = id
        localState.update { it.copy(onpuPreparing = true, message = if (announced) strings().onpuPreparing else it.message) }
        onpuJob = viewModelScope.launch {
            try {
                val bytes = withContext(Dispatchers.IO) { repository.onpuForWork(id) }
                if (onpuWorkId != id) return@launch
                localState.update { it.copy(onpuPreparing = false, onpuPlaying = true, message = if (announced) strings().onpuPlaying else it.message) }
                onpuPlayer.play(bytes)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                android.util.Log.w("OnpuPlayer", "Could not prepare Onpu", error)
                if (onpuWorkId == id) {
                    onpuWorkId = null
                    localState.update { it.copy(onpuPreparing = false, onpuPlaying = false, message = strings().onpuUnavailable) }
                }
            }
        }
    }

    private fun stopOnpuImmediately() {
        onpuJob?.cancel()
        onpuJob = null
        onpuWorkId = null
        onpuPlayer.cut()
        localState.update { it.copy(onpuPlaying = false, onpuPreparing = false) }
    }

    fun setPngAlphaWhite(enabled: Boolean) {
        localState.value = localState.value.copy(pngAlphaWhite = enabled)
        persistSetting("png_alpha_white", JSONObject().put("enabled", enabled).toString())
    }

    fun setWatermarkSettings(settings: WatermarkSettings) {
        localState.value = localState.value.copy(watermarkSettings = settings)
        persistSetting("watermark_settings", settings.toJson().toString())
    }

    fun setShareCardSettings(settings: ShareCardSettings) {
        localState.value = localState.value.copy(shareCardSettings = settings)
        persistSetting(SETTING_KEY_SHARE_CARD, settings.toJson().toString())
    }

    fun setGenerationInfoTokenDetail(detail: Boolean) {
        localState.value = localState.value.copy(generationInfoTokenDetail = detail)
        persistSetting(SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL, JSONObject().put("enabled", detail).toString())
    }

    fun setMaxSvgMiB(text: String) {
        val value = app.inku.mobile.render.SvgOutputLimit.parseMiB(text) ?: return
        guardedScope.launch {
            runCatching {
                repository.saveSetting(app.inku.mobile.render.SvgOutputLimit.SETTING_KEY,
                    JSONObject().put("value", value * app.inku.mobile.render.SvgOutputLimit.BYTES_PER_MIB).toString())
            }.onSuccess { localState.value = localState.value.copy(maxSvgMiB = value) }
                .onFailure { error -> localState.value = localState.value.copy(message = messageFor(error, strings(), strings().statusSaveFailed)) }
        }
    }

    fun setRenderWild(wild: Boolean) {
        localState.value = localState.value.copy(renderWild = wild, ownRenderWild = null)
        persistSetting(SETTING_KEY_RENDER_WILD, JSONObject().put("enabled", wild).toString())
    }

    fun setSketchMode(mode: SketchMode) {
        localState.value = localState.value.copy(sketchMode = mode)
    }

    fun setDrawRoute(route: DrawRoute) {
        if (route == DrawRoute.ReadAndDraw && app.inku.mobile.llm.isLocalVisionModel(state.value.selectedModelId)) return
        localState.value = localState.value.copy(
            drawRoute = route,
            sketchMode = if (route == DrawRoute.ReadAndDraw) SketchMode.On else localState.value.sketchMode,
        )
    }

    fun setDescriptionComposition(enabled: Boolean) {
        localState.value = localState.value.copy(descriptionComposition = enabled)
    }

    fun addExportTemplate() {
        val templates = state.value.exportTemplates
        val index = templates.size + 1
        guardedScope.launch {
            repository.saveExportTemplate(
                id = "png-custom-${System.currentTimeMillis()}",
                name = "PNG Custom $index",
                description = "",
                heightPx = 2160,
                sortOrder = templates.size,
            )
        }
    }

    fun updateExportTemplate(template: ExportTemplateEntity, name: String, description: String, heightPx: Int) {
        guardedScope.launch {
            repository.saveExportTemplate(template.id, name, description, heightPx, template.sortOrder, template.isBuiltin)
        }
    }

    fun removeExportTemplate(id: String) {
        guardedScope.launch {
            repository.deleteExportTemplate(id)
        }
    }

    fun setHistorySearchQuery(value: String) {
        localState.value = localState.value.copy(historySearchQuery = value)
    }

    fun toggleHistoryStarredFilter() {
        val current = localState.value
        localState.value = current.copy(historyStarredOnly = !current.historyStarredOnly)
    }

    fun setUiMode(mode: String) {
        val normalized = if (mode == "simple") "simple" else "full"
        localState.value = localState.value.copy(uiMode = normalized, message = null)
        persistSetting("ui_mode", JSONObject().put("value", normalized).toString())
    }

    /**
     * The reader picks the language the interface speaks.
     *
     * Three things change together, which is why this is one call and not three:
     * the wording, the saijiki words, and -- through [InkuUiState.uiLanguage]
     * reaching `resolveWithUiLang` -- which language a work asking for `auto`
     * gets drawn in. On the web the third one is the server's answer to the
     * `ui_lang` the page sends; here the same judgement is made on the device.
     */
    fun setUiLanguage(language: UiLanguage) {
        localState.value = localState.value.copy(uiLanguage = language, message = null)
        persistSetting(SETTING_KEY_UI_LANGUAGE, JSONObject().put("value", language.code).toString())
    }

    fun setUiTextScale(scale: Float) {
        val normalized = normalizeUiTextScale(scale)
        localState.value = localState.value.copy(uiTextScale = normalized)
        persistSetting(SETTING_KEY_UI_TEXT_SCALE, JSONObject().put("value", normalized).toString())
    }

    fun setUiTheme(theme: ThemePreference) {
        localState.value = localState.value.copy(uiTheme = theme, message = null)
        persistSetting(SETTING_KEY_UI_THEME, JSONObject().put("value", theme.storageValue).toString())
    }

    fun setCaptionVisible(visible: Boolean) {
        localState.value = localState.value.copy(captionVisible = visible)
        persistSetting(SETTING_KEY_CAPTION_VISIBLE, JSONObject().put("enabled", visible).toString())
    }

    fun setCaptionVertical(vertical: Boolean) {
        localState.value = localState.value.copy(captionVertical = vertical)
        persistSetting(SETTING_KEY_CAPTION_VERTICAL, JSONObject().put("enabled", vertical).toString())
    }

    fun setCaptionPosition(position: CaptionPosition) {
        localState.value = localState.value.copy(captionPosition = position)
        persistSetting(SETTING_KEY_CAPTION_POSITION, JSONObject().put("value", position.storageValue).toString())
    }

    fun setDrawMotionEnabled(enabled: Boolean) {
        localState.value = localState.value.copy(drawMotionEnabled = enabled)
        persistSetting(SETTING_KEY_DRAW_MOTION_ENABLED, JSONObject().put("enabled", enabled).toString())
    }

    fun quickDrawModelValidationError(): String? = validateModelsForRun(state.value)

    fun openQuickDrawSheet() {
        localState.value = localState.value.copy(quickDrawSheetOpen = true, quickDrawFailure = null)
    }

    fun closeQuickDrawSheet() {
        localState.value = localState.value.copy(quickDrawSheetOpen = false)
    }

    fun updateQuickDrawText(text: String) {
        localState.value = localState.value.copy(quickDrawText = text)
    }

    fun openStudioWithQuickDrawText() {
        val text = localState.value.quickDrawText
        localState.value = localState.value.copy(
            quickDrawSheetOpen = false,
            prompt = if (hasDescription(text)) text else localState.value.prompt,
            composeMode = ComposeMode.Write,
        )
        openStudio()
    }

    fun startQuickDraw() {
        val current = state.value
        val text = trimDescription(current.quickDrawText)
        if (!hasDescription(text)) return
        if (current.refinementBusy) {
            localState.value = localState.value.copy(quickDrawFailure = REFINEMENT_IN_PROGRESS(strings()))
            return
        }
        validateModelsForRun(current)?.let { error ->
            localState.value = localState.value.copy(quickDrawFailure = error)
            return
        }
        val describeDefaults = current.drawDefaults.describe
        val nextModelId = resolvedDrawDefaultModel(state.value, DrawDefaultPurpose.Describe) ?: current.selectedModelId
        val nextRoute = if (app.inku.mobile.llm.isLocalVisionModel(nextModelId)) DrawRoute.Stages else describeDefaults.drawRoute
        val prepared = localState.value.copy(
            prompt = text,
            drawRoute = nextRoute,
            sketchMode = describeDefaults.sketchMode,
            descriptionComposition = describeDefaults.descriptionComposition,
            renderWild = describeDefaults.renderWild,
            ownRenderWild = null,
            selectedCatalogId = CatalogSelection.normalizedSelectionId(describeDefaults.catalogId),
            selectedCanvasAspect = CanvasAspects.newSelectionOrDefault(describeDefaults.canvasAspect),
            selectedModelId = nextModelId,
            selectedStage2ModelId = nextModelId,
            lineageDetached = true,
            pendingDescriptionParent = null,
            ddlEditedAfterGeneration = false,
            quickDrawSheetOpen = false,
            quickDrawStartedText = current.quickDrawText,
            quickDrawActive = true,
            quickDrawWaitVisible = true,
            quickDrawFailure = null,
            quickDrawNeedsReview = false,
            quickDrawCompletionId = null,
        )
        localState.value = prepared
        runSubmit(prepared)
    }

    fun retryQuickDraw() {
        startQuickDraw()
    }

    fun hideQuickDrawWait() {
        localState.value = localState.value.copy(quickDrawWaitVisible = false)
    }

    fun showQuickDrawWait() {
        localState.value = localState.value.copy(
            tab = AppTab.History,
            canvasPresentationMode = false,
            quickDrawWaitVisible = true,
        )
    }

    fun dismissQuickDrawCompletion() {
        localState.value = localState.value.copy(quickDrawCompletionId = null)
    }

    fun openCompletedQuickDrawWork() {
        val workId = localState.value.quickDrawCompletionId ?: return
        localState.value = localState.value.copy(quickDrawCompletionId = null, quickDrawWaitVisible = false)
        guardedScope.launch {
            val entity = repository.getHistoryById(workId) ?: return@launch
            val ids = historyItems.value.map { it.id }.ifEmpty { listOf(workId) }
            val sequence = if (workId in ids) ids else listOf(workId) + ids
            localState.value = localState.value.copy(
                tab = AppTab.History,
                canvasZoom = CANVAS_FIT_ZOOM,
                canvasPanX = 0f,
                canvasPanY = 0f,
                canvasPresentationMode = true,
                presentationHistory = entity,
                presentationSequence = sequence,
            )
        }
    }

    fun setMascotKind(kind: String) {
        val normalized = if (kind == "yuragi") "yuragi" else "incu"
        localState.value = localState.value.copy(mascotKind = normalized, message = null)
        persistSetting(SETTING_KEY_MASCOT_KIND, JSONObject().put("value", normalized).toString())
    }

    fun toggleSaijiki() {
        val current = localState.value
        localState.value = current.copy(saijikiOpen = !current.saijikiOpen, message = null)
    }

    fun insertDdlWord(word: String) {
        val current = localState.value
        val base = current.ddl.ifBlank { current.prompt }
        val separator = if (base.isBlank() || base.endsWith(" ") || base.endsWith("\n")) "" else " "
        localState.value = current.copy(ddl = base + separator + word, ddlEditedAfterGeneration = true, message = null)
        promptEditedByUser = true
    }

    fun openDdlEditor() {
        localState.value = localState.value.copy(ddlEditorOpen = true, message = null)
    }

    fun openLineageDdlEditor(item: HistoryItemEntity) {
        applyHistorySelection(item, AppTab.Lineage)
        localState.value = localState.value.copy(ddlEditorOpen = true, message = null)
        refreshLineage()
    }

    /** 指示書を新規作成: an empty window of its own; the studio is not touched (Web `openNewDdlDialog`). */
    fun openDdlNew() {
        localState.value = localState.value.openDdlNew()
    }

    fun setDdlNewText(value: String) {
        localState.value = localState.value.withDdlNewText(value)
    }

    /** キャンセル: no question, and the draft goes with the window (Swift `dismiss()`, Web `closeDdlDialog`). */
    fun closeDdlNew() {
        localState.value = localState.value.closeDdlNew()
    }

    fun closeDdlEditor(askToDiscard: Boolean = true) {
        val current = localState.value
        val work = current.selectedHistory
        // Opened on a saved work (指示書を編集), the editor is the only place the
        // edit is seen: the lineage it returns to shows the saved work, and the
        // next opening reads the saved DDL again.
        if (askToDiscard && current.tab == AppTab.Lineage && work != null && current.ddlEditedAfterGeneration &&
            (current.placementDraft != null || current.ddl != work.normalizedDdl.orEmpty())) {
            afterDiscardConfirmed = {
                localState.value = localState.value.copy(
                    ddl = work.normalizedDdl.orEmpty(), placementDraft = null, ddlEditedAfterGeneration = false, ddlEditorOpen = false,
                )
            }
            localState.value = current.copy(discardConfirm = DiscardConfirm.Instructions)
            return
        }
        localState.value = current.copy(ddlEditorOpen = false)
    }

    fun selectHistory(item: HistoryItemEntity) = applyHistorySelection(item, AppTab.Compose)

    /** Redraw this lineage work with an explicit 写生 choice and a new child edge. */
    fun redrawSketch(item: HistoryItemEntity, mode: SketchMode, wild: Boolean = item.drawnWild) {
        startSketchRedraw(item, mode, null, wild)
    }

    /** The author's corrected prose is supplied directly, without another 写生 call. */
    fun redrawSketchText(item: HistoryItemEntity, text: String, wild: Boolean = item.drawnWild) {
        val supplied = text.trim().takeIf { it.isNotEmpty() } ?: return
        startSketchRedraw(item, SketchMode.On, supplied, wild)
    }

    private fun startSketchRedraw(item: HistoryItemEntity, mode: SketchMode, suppliedText: String?, wild: Boolean) {
        val description = sourceTextOf(item)
        if (item.lineageNodeId.isNullOrEmpty() || !hasDescription(item.sourceText ?: item.originalInput)) return
        val before = state.value
        if (before.isDrawing || before.refinementBusy) return
        applyHistorySelection(item, AppTab.Lineage)
        val current = localState.value.copy(
            prompt = description,
            sketchMode = mode,
            selectedCatalogId = item.renderingCatalogId,
            selectedCanvasAspect = item.renderingCanvasAspect,
            descriptionForkRequested = true,
            refinementOpen = false,
            refinementPreviewId = null,
            // This operation starts a new description run from the saved work;
            // it does not need to resume that work's pipeline authority.
            historyAuthorityLoading = false,
        )
        localState.value = current
        validateModelsForRun(current)?.let { message ->
            localState.value = current.copy(message = message)
            return
        }
        runSubmit(current, sketchRedraw = true, suppliedSketchText = suppliedText, wild = wild)
    }

    /**
     * @param tab where the pick leaves the reader. Picking out of history opens
     *   the work to be drawn again; picking a node in the lineage re-centres the
     *   graph and stays on it, which is what web's `openLineageNode` does
     *   (+page.svelte:4225-4230) -- there it is the double click
     *   (`openLineageNodeInCanvas`, :4234) that moves to the canvas.
     */
    private fun applyHistorySelection(item: HistoryItemEntity, tab: AppTab, asParent: Boolean = true) {
        if (localState.value.isDrawing) stopDrawing()
        discardStoppedDraft()
        promptEditedByUser = false
        adoptSavedHistory(item) { current ->
            current.copy(
                descriptionForkRequested = false,
                // The canvas now shows this work, so no refinement candidate is
                // what the next drawing comes from (`withPreviewParent`).
                refinementPreviewId = null,
                // Only an explicit work operation establishes a parent.
                lineageDetached = !asParent,
                prompt = item.originalInput,
                ddl = item.normalizedDdl.orEmpty(),
                ddlEditedAfterGeneration = false,
                confirmDdlOverwrite = false,
                cameraCaptureState = current.cameraCaptureState.clearCameraOrigin(),
                // The catalog the work was asked for, not only the one it
                // resolved to: a work drawn with 自動 keeps 自動 for the next
                // drawing, as a restored pipeline already does
                // (`presentPipelineView`).
                selectedCatalogId = if (item.catalogMode == "auto") CatalogSelection.AUTO_ID else item.renderingCatalogId,
                selectedCanvasAspect = item.renderingCanvasAspect,
                drawRoute = if (item.drawRoute == "read_and_draw") DrawRoute.ReadAndDraw else DrawRoute.Stages,
                descriptionComposition = item.compositionRequested == true,
                sketchMode = item.sketchRequested?.let { if (it) SketchMode.On else SketchMode.Off }
                    ?: Sketches.modeOfWork(item.sketchState, item.sketchGrain),
                tab = tab,
                composeMode = ComposeMode.Write,
                // Opening a work on the canvas closes the lineage map first, as
                // the Web's openNodeInCanvas does (Build 1592); a selection that
                // stays on the lineage keeps it.
                lineageOverviewOpen = if (tab == AppTab.Compose) false else current.lineageOverviewOpen,
            )
        }
    }

    private fun adoptSavedHistory(
        item: HistoryItemEntity,
        activeExecution: Boolean = false,
        isCurrent: () -> Boolean = { true },
        update: (InkuUiState) -> InkuUiState,
    ) {
        val abandoned = localState.value.pipelineView
        val oldJob = drawingJob
        localState.value = update(localState.value.withOwnWild()).copy(
            placementDraft = null,
            selectedHistory = item,
            pendingDescriptionParent = null,
            cameraSourcePhotoPath = originalPhotos.savedPhoto(item.id)?.absolutePath,
            pipelineView = null,
            historyAuthority = null,
            historyDescriptionLocked = null,
            historyAuthorityLoading = true,
        )
        discardDraftsLater(listOfNotNull(abandoned), oldJob)
        guardedScope.launch {
            val managed = runCatching {
                withContext(Dispatchers.IO) { repository.readManagedHistory(AndroidWorkPipeline.OWNER_ID, item.id) }
            }
            val lock = runCatching {
                withContext(Dispatchers.IO) { repository.isDescriptionLocked(item) }
            }
            val pipelineView = if (activeExecution) {
                runCatching {
                    withContext(Dispatchers.IO) { repository.pipelineViewFor(item) }
                }
            } else {
                Result.success(null)
            }
            val current = localState.value
            if (!isCurrent() || current.selectedHistory?.id != item.id || !current.historyAuthorityLoading) return@launch
            val history = managed.getOrNull()
            val view = pipelineView.getOrNull()?.takeIf { candidate ->
                pipelineIdentity(item)?.let { (executionId, revision) ->
                    candidate.executionId == executionId && candidate.revision == revision
                } == true
            }
            localState.value = current.copy(
                pipelineView = view,
                historyAuthority = history?.authority ?: view?.authority,
                historyDescriptionLocked = lock.getOrNull(),
                historyAuthorityLoading = false,
                message = history?.warning
                    ?: pipelineView.exceptionOrNull()?.let { messageFor(it, strings(), strings().drawingContextUnreadable) }
                    ?: managed.exceptionOrNull()?.let { messageFor(it, strings(), strings().drawingContextUnreadable) }
                    ?: current.message,
            )
        }
    }

    private fun matchingPipelineExecutionId(current: InkuUiState): String? {
        val view = current.pipelineView ?: return null
        val selected = current.selectedHistory ?: return view.executionId
        val recorded = pipelineIdentity(selected) ?: return null
        return view.executionId.takeIf {
            it == recorded.first && view.revision == recorded.second
        }
    }

    private fun pipelineIdentity(item: HistoryItemEntity): Pair<String, String>? = runCatching {
        val metadata = JSONObject(item.renderMetadataJson)
        val executionId = metadata.optString("pipeline_execution_id").takeIf { it.isNotBlank() }
            ?: return@runCatching null
        val revision = metadata.optString("pipeline_revision").takeIf { it.isNotBlank() }
            ?: return@runCatching null
        executionId to revision
    }.getOrNull()

    fun selectHistory(item: HistoryListItem) {
        guardedScope.launch {
            repository.getHistoryById(item.id)?.let { selectHistory(it) }
        }
    }

    /**
     * 「新しい起点にする」-- the next save starts a lineage of its own instead of
     * hanging off the work on screen.
     *
     * A port of web's `detachLineage` (+page.svelte:4539-4548), minus the parts
     * that clear the lineage graph and switch tabs: this client has no lineage
     * panel to clear. Contract 2/5 brings that panel, and the button web puts on
     * it (`LineagePanel.svelte:788`) belongs there rather than somewhere this
     * client invented.
     */
    fun detachLineage() {
        localState.value = localState.value.withOwnWild().copy(
            selectedHistory = null,
            pendingDescriptionParent = null,
            sketchMode = Sketches.DEFAULT_MODE,
            pipelineView = null,
            historyAuthority = null,
            historyDescriptionLocked = null,
            historyAuthorityLoading = false,
            descriptionForkRequested = false,
            lineageDetached = true,
            // The two lines contract 1/5 had to leave out, because there was no
            // lineage on this client to clear or to leave: web's `detachLineage`
            // ends with `lineageGraph = null; outputTab = 'canvas'`
            // (+page.svelte:4544-4546). Nothing is left to look at once the work
            // is dropped, so staying would show an empty screen.
            lineageGraph = null,
            lineageOverviewOpen = false,
            tab = AppTab.Compose,
        )
    }

    /**
     * Reads the graph around the work on screen.
     *
     * The focus is the displayed work's node, the way web's `fetchLineage` is
     * always called with `currentLineageNodeId`; there is no second notion of
     * "which node the lineage is looking at" to fall out of step with it.
     */
    fun refreshLineage() {
        val focus = localState.value.selectedHistory?.lineageNodeId
        lineageJob?.cancel()
        if (focus.isNullOrEmpty()) {
            localState.value = localState.value.copy(lineageGraph = null, lineageLoading = false)
            return
        }
        localState.value = localState.value.copy(lineageLoading = true)
        lineageJob = guardedScope.launch {
            // Built off the main thread; a failed read clears the spinner and
            // says so instead of ending the app.
            val graph = runCatching { withContext(Dispatchers.IO) { repository.loadLineage(focus) } }.getOrElse { error ->
                if (error is CancellationException) throw error
                if (localState.value.selectedHistory?.lineageNodeId == focus) {
                    localState.value = localState.value.copy(lineageLoading = false,
                        message = messageFor(error, strings(), strings().operationFailed))
                }
                return@launch
            }
            // Re-read after the read suspended: the reader can have picked
            // another work meanwhile, and writing this graph over theirs would
            // leave the screen describing a work it is not showing.
            val current = localState.value
            if (current.selectedHistory?.lineageNodeId != focus) return@launch
            localState.value = current.copy(lineageGraph = graph, lineageLoading = false)
        }
    }

    fun openLineageOverview() {
        localState.value = localState.value.copy(lineageOverviewOpen = true)
    }

    fun closeLineageOverview() {
        localState.value = localState.value.copy(lineageOverviewOpen = false)
    }

    internal suspend fun loadWorkLineageGenerations(historyId: String): WorkLineageGenerations =
        withContext(Dispatchers.IO) { repository.loadWorkLineageGenerations(historyId) }

    /**
     * 系譜の node を選ぶ -- web's `openLineageNode` (+page.svelte:4225).
     *
     * A tombstone has no history row to open, and web guards the same way
     * (`if (!node.history) return`).
     */
    fun selectLineageNode(node: LineageGraphNode) {
        val item = (node as? LineageGraphNode.Work)?.history?.item ?: return
        // Picking another work selects it, and selecting stops the drawing; a
        // tap on a card is not how a run is meant to be stopped.
        if (localState.value.isRunning) return
        val inWorkContext = localState.value.workContextId != null
        applyHistorySelection(item, AppTab.Lineage)
        if (inWorkContext) localState.value = localState.value.copy(workContextId = item.id)
        refreshLineage()
    }

    fun selectPreviousHistory() {
        selectAdjacentHistory(-1)
    }

    fun selectNextHistory() {
        selectAdjacentHistory(1)
    }

    fun selectLatestHistory() {
        val viewer = localState.value
        if (viewer.canvasPresentationMode && viewer.presentationHistory != null) {
            viewer.presentationSequence.firstOrNull()?.let(::showPresentationHistory)
            return
        }
        if (viewer.isRunning) return
        guardedScope.launch {
            val latest = historyItems.value.firstOrNull() ?: history.first().firstOrNull() ?: return@launch
            selectHistory(latest)
        }
    }

    fun selectOldestHistory() {
        val viewer = localState.value
        if (viewer.canvasPresentationMode && viewer.presentationHistory != null) {
            viewer.presentationSequence.lastOrNull()?.let(::showPresentationHistory)
            return
        }
        if (viewer.isRunning) return
        guardedScope.launch {
            val oldest = historyItems.value.lastOrNull() ?: history.first().lastOrNull() ?: return@launch
            selectHistory(oldest)
        }
    }

    fun openWorkInStudio(item: HistoryItemEntity) {
        if (localState.value.isRunning) return
        presentationNavigationSerial++
        applyHistorySelection(item, AppTab.Compose)
        localState.value = localState.value.copy(
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            canvas3d = false,
            composeMode = ComposeMode.Write,
        )
    }

    private fun selectAdjacentHistory(offset: Int) {
        val now = SystemClock.elapsedRealtime()
        if (now - lastHistorySwipeAt < 450L) return
        val viewer = localState.value
        if (viewer.canvasPresentationMode && viewer.presentationHistory != null) {
            val index = viewer.presentationSequence.indexOf(viewer.presentationHistory.id)
            if (index < 0) return
            val next = (index + offset).coerceIn(0, viewer.presentationSequence.lastIndex)
            if (next == index) return
            lastHistorySwipeAt = now
            showPresentationHistory(viewer.presentationSequence[next])
            return
        }
        // Moving to another work selects it, and selecting stops the drawing
        // (`applyHistorySelection`). A swipe while a batch, the demo or a DDL
        // drawing is running would end it without a word.
        if (viewer.isRunning) return
        guardedScope.launch {
            val items = historyItems.value.ifEmpty { history.first() }
            if (items.isEmpty()) return@launch
            val current = localState.value.selectedHistory
            val currentIndex = current
                ?.let { selected -> items.indexOfFirst { it.id == selected.id } }
                ?.takeIf { it >= 0 }
                ?: 0
            val nextIndex = (currentIndex + offset).coerceIn(0, items.lastIndex)
            if (nextIndex == currentIndex) return@launch
            lastHistorySwipeAt = now
            selectHistory(items[nextIndex])
        }
    }

    private fun showPresentationHistory(id: String) {
        val request = ++presentationNavigationSerial
        guardedScope.launch {
            val work = repository.getHistoryById(id) ?: return@launch
            val current = localState.value
            if (request != presentationNavigationSerial || !current.canvasPresentationMode || id !in current.presentationSequence) return@launch
            localState.value = current.copy(
                presentationHistory = work,
                canvasZoom = CANVAS_FIT_ZOOM,
                canvasPanX = 0f,
                canvasPanY = 0f,
            )
        }
    }

    fun draw() {
        val current = state.value
        val cameraProvenance = CameraDrawRouting.provenanceFor(current.cameraCaptureState)
        // 「候補生成中は他の生成・描画操作を禁止し」. Before the model check, because
        // what stops this drawing has to be the refinement rather than whichever
        // reason happens to be found first.
        if (current.refinementBusy) {
            localState.value = localState.value.copy(message = REFINEMENT_IN_PROGRESS(strings()))
            return
        }
        validateModelsForRun(current)?.let { message ->
            localState.value = localState.value.copy(message = message)
            return
        }
        // Drawing from the description replaces the instructions with what
        // Stage 1 writes. Instructions the author edited by hand are asked
        // about first; the dialog also offers to draw from them. The dialog was
        // there from the start, but nothing ever raised it.
        if (cameraProvenance == null && current.ddlEditedAfterGeneration && DdlSource.hasBody(current.ddl)) {
            localState.value = localState.value.copy(confirmDdlOverwrite = true)
            return
        }
        runSubmit(current, cameraProvenance)
    }

    fun cancelDdlOverwrite() {
        localState.value = localState.value.copy(confirmDdlOverwrite = false)
    }

    fun confirmDdlOverwriteRegenerate() {
        val current = localState.value.copy(confirmDdlOverwrite = false, ddlEditedAfterGeneration = false)
        localState.value = current
        runSubmit(current)
    }

    internal fun confirmDdlOverwriteRenderEdited(placement: PlacementSubmission) {
        if (placement.source != localState.value.ddl || placement.record != localState.value.placementDraft) return
        localState.value = localState.value.copy(confirmDdlOverwrite = false)
        drawFromDdl(placement)
    }

    private fun beginDrawingRun(keepDescriptionParent: Boolean = false): Long {
        discardStoppedDraft()
        drawingRunSerial += 1
        drawingJob?.cancel()
        localState.value = localState.value.copy(
            isDrawing = true,
            pendingDescriptionParent = localState.value.pendingDescriptionParent.takeIf { keepDescriptionParent },
        )
        return drawingRunSerial
    }

    private fun isCurrentDrawingRun(runId: Long): Boolean {
        return drawingRunSerial == runId
    }

    /**
     * Builds the declaration a save carries: which work it came from, and by
     * which operation.
     *
     * `kindOf` is handed the parent -- null when there is none -- so that the
     * "no parent, no kind" branch of `SubmitDerivationKind` is the one this
     * client actually walks, rather than a branch only a unit test ever sees.
     *
     * The canvas ratio is compared against the parent's stored one, which is
     * how web reaches the same judgment through `pendingCanvasAspectDerivation`
     * (+page.svelte:3219-3243).
     */
    /** The work the next save descends from, or null when it becomes a root. */
    private fun lineageParent(current: InkuUiState): HistoryItemEntity? =
        (if (current.lineageDetached) null else current.selectedHistory)
            ?.takeIf { !it.lineageNodeId.isNullOrEmpty() }

    private fun lineageFor(
        current: InkuUiState,
        parent: HistoryItemEntity? = lineageParent(current),
        kindOf: (parent: HistoryItemEntity?, canvasAspectChanged: Boolean) -> String?,
    ): LineageDeclaration {
        val canvasAspectChanged = parent != null && current.selectedCanvasAspect != parent.canvasAspect
        val kind = kindOf(parent, canvasAspectChanged)
        if (parent == null || kind == null) return LineageDeclaration()
        return LineageDeclaration(
            parentNodeId = parent.lineageNodeId,
            derivationKind = kind,
            derivationMetadata = if (!canvasAspectChanged) {
                emptyMap<String, Any?>()
            } else {
                mapOf(
                    "from_canvas_aspect" to parent.canvasAspect,
                    "to_canvas_aspect" to current.selectedCanvasAspect,
                )
            },
        )
    }

    private fun describeLineage(current: InkuUiState): LineageDeclaration =
        lineageFor(current, current.descriptionDrawingParent?.takeIf { !it.lineageNodeId.isNullOrEmpty() }) { parent, canvasAspectChanged ->
            SubmitDerivationKind.forDescribeSubmit(
                hasParent = parent != null,
                canvasAspectChanged = canvasAspectChanged,
                textChanged = parent != null && descriptionChanged(current.prompt, parent),
                grainChanged = parent != null && grainChanged(current.sketchMode, parent),
            )
        }

    /** Old fine/coarse works count as on when comparing an ordinary redraw. */
    private fun grainChanged(mode: SketchMode, parent: HistoryItemEntity): Boolean =
        mode != Sketches.modeOfWork(parent.sketchState, parent.sketchGrain)

    /**
     * What the describe screen asks 写生 (Stage 0.5) for.
     *
     * An ordinary replay carries saved prose through the supplied path. The
     * explicit per-work action forces a fresh request, even at the same mode.
     */
    private fun describeSketchInput(current: InkuUiState, forceFresh: Boolean = false): SketchInput {
        val parent = current.descriptionDrawingParent?.takeIf { !it.lineageNodeId.isNullOrEmpty() }
        val replaying = !forceFresh && parent != null &&
            !descriptionChanged(current.prompt, parent) &&
            !grainChanged(current.sketchMode, parent)
        return SketchInput(
            requested = current.sketchMode == SketchMode.On,
            text = if (replaying) parent?.sketchText else null,
        )
    }

    private fun ddlLineage(current: InkuUiState): LineageDeclaration =
        lineageFor(current) { parent, canvasAspectChanged ->
            SubmitDerivationKind.forDdlSubmit(
                hasParent = parent != null,
                canvasAspectChanged = canvasAspectChanged,
                ddlEdited = current.ddlEditedAfterGeneration,
            )
        }

    /** [wild] is the field's switch unless a window of a saved work gives its own. */
    private fun runSubmit(current: InkuUiState, cameraProvenance: CameraInputProvenance? = null, sketchRedraw: Boolean = false,
                          suppliedSketchText: String? = null, wild: Boolean = current.renderWild) {
        if (current.replayBusy || current.replaySaving) return
        if (current.descriptionLocked && !current.historyAuthorityLoading) {
            // Said rather than ignored: the button looks the same either way.
            localState.value = current.copy(message = strings().pipelineDdlAuthority)
            return
        }
        if (!hasDescription(current.prompt)) {
            localState.value = current.copy(message = strings().promptEmpty)
            return
        }
        if (current.refinementBusy) {
            localState.value = current.copy(message = REFINEMENT_IN_PROGRESS(strings()))
            return
        }
        val descriptionParent = if (cameraProvenance == null) current.descriptionDrawingParent else null
        // Read before the coroutine starts: the first thing it does is clear
        // `selectedHistory` (below), so a parent read from inside would be gone.
        val declared = when {
            sketchRedraw -> {
                val parent = requireNotNull(lineageParent(current))
                LineageDeclaration(
                    parentNodeId = parent.lineageNodeId,
                    derivationKind = SubmitDerivationKind.SKETCH_GRAIN_CHANGE,
                    derivationMetadata = mapOf(
                        "edited_from_history_id" to parent.id,
                        "from_sketch_state" to parent.sketchState,
                        "to_sketch_mode" to current.sketchMode.wire,
                    ),
                )
            }
            cameraProvenance == null -> describeLineage(current)
            else -> LineageDeclaration()
        }
        val sketchInput = when {
            suppliedSketchText != null -> SketchInput(text = suppliedSketchText)
            cameraProvenance == null -> describeSketchInput(current, forceFresh = sketchRedraw)
            // A camera description is a new root; it follows the 写生 setting.
            else -> SketchInput(requested = current.sketchMode == SketchMode.On)
        }
        // Read here for the same reason: it is decided against the parent, and
        // the coroutine clears the parent before it draws.
        val stage1ModelId = current.selectedModelId
        val stage2ModelId = current.selectedStage2ModelId
        val stage1CatalogId = current.selectedCatalogId
        val autoRepair = true
        val runId = beginDrawingRun(keepDescriptionParent = true)
        drawingJob = guardedScope.launch {
            // The selected work's authority was still being read. A DDL-led
            // work is not redrawn from its description unless a fork was asked for.
            if (current.historyAuthorityLoading && current.selectedHistory != null) {
                val read = runCatching {
                    withContext(Dispatchers.IO) {
                        repository.readManagedHistory(AndroidWorkPipeline.OWNER_ID, current.selectedHistory.id)
                    }
                }
                val lock = runCatching {
                    withContext(Dispatchers.IO) { repository.isDescriptionLocked(current.selectedHistory) }
                }.getOrNull()
                if (!isCurrentDrawingRun(runId)) return@launch
                val managed = read.getOrNull()
                if (read.isFailure || managed == null || managed.warning != null) {
                    localState.value = localState.value.copy(
                        isDrawing = false,
                        historyAuthorityLoading = false,
                        message = managed?.warning ?: read.exceptionOrNull()?.let { messageFor(it, strings(), strings().drawingContextUnreadable) } ?: strings().drawingContextMissing,
                    )
                    return@launch
                }
                // A saved work answers with its lock mark, as the field does.
                if ((lock ?: (managed.authority == "ddl_authoritative")) && !current.descriptionForkRequested) {
                    localState.value = localState.value.copy(
                        isDrawing = false,
                        historyAuthorityLoading = false,
                        historyAuthority = managed.authority,
                        historyDescriptionLocked = lock,
                        message = strings().pipelineDdlAuthority,
                    )
                    return@launch
                }
            }
            // A candidate that cannot be kept leaves the declared parent: the
            // drawing is still the author's, and an uncaught failure here
            // would take the app down.
            val lineage = runCatching { withPreviewParent(current, declared) }.getOrElse { error ->
                if (error is CancellationException) throw error
                declared
            }
            localState.value = localState.value.beginDescriptionDrawing(parent = descriptionParent, message = strings().statusStage1)
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.paint(
                        current.prompt,
                        stage1CatalogId,
                        current.selectedCanvasAspect,
                        stage1ModelId,
                        stage2ModelId,
                        autoRepair,
                        lineage = lineage,
                        instructionLang = InstructionLanguages.AUTO,
                        uiLang = current.uiLanguage.code,
                        sketch = sketchInput,
                        parentHistoryId = descriptionParent?.id,
                        inputProvenance = cameraProvenance,
                        renderWild = wild,
                        readAndDraw = current.drawRoute == DrawRoute.ReadAndDraw && !app.inku.mobile.llm.isLocalVisionModel(stage1ModelId),
                        descriptionComposition = current.descriptionComposition,
                        // The process words (P9): a new work sends the describe
                        // default; a child leaves them out and takes its parent's.
                        placement = current.drawDefaults.describe.placement,
                        kotei = if (descriptionParent == null) current.drawDefaults.describe.kotei else null,
                        descriptionReview = stage1ModelId in visionModelIds(current),
                        onPerformanceSaved = {
                            withContext(Dispatchers.Main.immediate) { descriptionPerformanceSaved(runId) }
                        },
                    )
                }
            }.onSuccess { item ->
                if (!isCurrentDrawingRun(runId)) return@onSuccess
                promptEditedByUser = false
                val wasQuickDraw = localState.value.quickDrawActive
                val waitVisible = localState.value.quickDrawWaitVisible
                val clearQuickText = wasQuickDraw && localState.value.quickDrawText == localState.value.quickDrawStartedText
                adoptSavedHistory(item, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { latest ->
                    latest.copy(
                        prompt = item.originalInput,
                        ddl = item.normalizedDdl.orEmpty(),
                        ddlEditedAfterGeneration = false,
                        confirmDdlOverwrite = false,
                        descriptionForkRequested = false,
                        // A saved work is what the next one comes from (web lowers
                        // the same flag on every save, +page.svelte:2883, :3304).
                        lineageDetached = false,
                        cameraCaptureState = if (cameraProvenance != null) CameraCaptureState.Idle else latest.cameraCaptureState,
                        isDrawing = false,
                        message = strings().statusRendered(item.renderHashShort),
                        quickDrawActive = false,
                        quickDrawStartedText = if (wasQuickDraw) null else latest.quickDrawStartedText,
                        quickDrawText = if (clearQuickText) "" else latest.quickDrawText,
                        quickDrawFailure = null,
                        quickDrawNeedsReview = false,
                        quickDrawWaitVisible = false,
                        quickDrawCompletionId = if (wasQuickDraw && !waitVisible) item.id else null,
                        quickDrawHapticSerial = if (wasQuickDraw) latest.quickDrawHapticSerial + 1 else latest.quickDrawHapticSerial,
                    )
                }
                if (wasQuickDraw) {
                    val application = getApplication<InkuApplication>()
                    if (waitVisible) {
                        val ids = historyItems.value.map { it.id }
                        val sequence = if (item.id in ids) ids else listOf(item.id) + ids
                        localState.value = localState.value.copy(
                            tab = AppTab.History,
                            canvasZoom = CANVAS_FIT_ZOOM,
                            canvasPanX = 0f,
                            canvasPanY = 0f,
                            canvasPresentationMode = true,
                            presentationHistory = item,
                            presentationSequence = sequence,
                        )
                    } else if (!application.activityForeground.value) {
                        app.inku.mobile.ui.home.DrawingNotificationHelper.notifyDrawingCompleted(
                            context = application,
                            title = strings().quickDrawNotificationTitle,
                            body = strings().quickDrawNotificationBody,
                        )
                    }
                }
                if (sketchRedraw) refreshLineage()
            }.onFailure { error ->
                if (!isCurrentDrawingRun(runId)) return@onFailure
                val wasQuickDraw = localState.value.quickDrawActive
                if (presentPipelineInteraction(error)) {
                    if (wasQuickDraw) {
                        localState.value = localState.value.copy(
                            quickDrawActive = false,
                            quickDrawNeedsReview = true,
                        )
                    }
                    return@onFailure
                }
                val stopped = error is CancellationException
                val message = if (stopped) strings().statusStopped else messageFor(error, strings(), strings().statusDrawFailed)
                localState.value = localState.value.copy(
                    isDrawing = false,
                    message = message,
                    quickDrawActive = false,
                    quickDrawWaitVisible = if (stopped) false else localState.value.quickDrawWaitVisible,
                    quickDrawFailure = if (wasQuickDraw && !stopped) message else null,
                    quickDrawCompletionId = null,
                )
            }
        }
    }

    /**
     * The drawing that waits on the aspect question, held as the state it was
     * asked from. The new-instructions window's is the copy it handed over, so
     * that the answer never draws the studio's own instructions instead.
     */
    private data class PendingCanvasFitDraw(val snapshot: InkuUiState, val newDraft: Boolean, val placement: PlacementSubmission?)

    private var pendingCanvasFitDraw: PendingCanvasFitDraw? = null

    /** The run the new-instructions window started, while it is the current one. */
    private var ddlNewRunId: Long? = null

    /** 「やめる」 and the back key: nothing is drawn, and the new-instructions window keeps its draft. */
    fun cancelCanvasFit() {
        val pending = pendingCanvasFitDraw
        pendingCanvasFitDraw = null
        localState.value = localState.value.copy(canvasFitQuestion = null).let {
            if (pending?.newDraft == true) it.afterDdlNewDraw(DdlNewDrawOutcome.FitDeclined) else it
        }
    }

    fun answerCanvasFit(contain: Boolean) {
        val pending = pendingCanvasFitDraw ?: return
        pendingCanvasFitDraw = null
        localState.value = localState.value.copy(canvasFitQuestion = null)
        drawFromDdl(pending.snapshot, if (contain) "contain" else "none", pending.newDraft, pending.placement)
    }

    /**
     * Draws the new-instructions window's text as a work of its own (Swift
     * `drawNewDDL`, Web `drawNewDdl`): the ordinary DDL drawing, handed a copy
     * of the state with no description, no parent, no run and the window's
     * definitions ([ddlNewDrawSnapshot]). The window stays open while it draws.
     */
    internal fun drawNewDdl(placement: PlacementSubmission? = null) {
        val draft = localState.value.ddlNew ?: return
        requestDdlDraw(state.value.ddlNewDrawSnapshot(draft), newDraft = true, placement)
    }

    internal fun drawFromDdl(placement: PlacementSubmission) = requestDdlDraw(state.value.copy(ddl = localState.value.ddl, placementDraft = localState.value.placementDraft), newDraft = false, placement)

    private fun requestDdlDraw(current: InkuUiState, newDraft: Boolean, placement: PlacementSubmission?) {
        if (placement != null && placement.source != current.ddl) return
        if (current.refinementBusy) {
            localState.value = localState.value.copy(message = REFINEMENT_IN_PROGRESS(strings()))
            return
        }
        if (current.isRunning || current.canvasFitQuestion != null || current.replayBusy || current.replaySaving) return
        val ddl = current.ddl
        if (!DdlSource.hasBody(ddl)) return
        val parent = lineageParent(current)
        val language = app.inku.mobile.pipeline.InstructionLanguages.resolveWithUiLang(
            ddl, parent?.instructionLangResolved ?: app.inku.mobile.pipeline.InstructionLanguages.AUTO,
        )
        val question = app.inku.mobile.data.model.canvasFitQuestion(
            ddl, parent?.normalizedDdl, parent?.let { app.inku.mobile.data.refinement.recordedCanvasAspect(it) }, current.selectedCanvasAspect, language,
        )
        if (question != null) {
            pendingCanvasFitDraw = PendingCanvasFitDraw(current, newDraft, placement)
            localState.value = localState.value.copy(canvasFitQuestion = question)
            return
        }
        drawFromDdl(current, canvasFit = null, newDraft = newDraft, placement)
    }

    private fun drawFromDdl(current: InkuUiState, canvasFit: String?, newDraft: Boolean, placement: PlacementSubmission?) {
        val ddl = current.ddl
        val returnToLineage = current.tab == AppTab.Lineage
        // An unsaved refinement preview must first materialize through the
        // ordinary parent path; it is not the selected saved work's Score.
        val fittedParent = lineageParent(current)?.takeIf {
            placement?.indices == null && placement?.record == null && (placement?.pending ?: 0) == 0 && canvasFit == "contain" && ddl == it.normalizedDdl && !(current.refinementOpen && current.refinementPreviewId != null)
        }
        val declared = ddlLineage(current)
        // A description's retained parent is not this window's to drop: only a save ends it.
        val runId = beginDrawingRun(keepDescriptionParent = newDraft)
        ddlNewRunId = runId.takeIf { newDraft }
        localState.value = if (newDraft) {
            // Swift and Web keep this window open over the drawing, with its progress and its stop.
            localState.value.copy(canvasFitQuestion = null).let { it.copy(ddlNew = it.ddlNew?.copy(drawError = null)) }
        } else {
            localState.value.copy(ddlEditorOpen = false, canvasFitQuestion = null)
        }
        drawingJob = guardedScope.launch {
            // A candidate that cannot be kept leaves the declared parent: the
            // drawing is still the author's, and an uncaught failure here
            // would take the app down.
            val lineage = if (fittedParent != null) declared else runCatching { withPreviewParent(current, declared) }.getOrElse { error ->
                if (error is CancellationException) throw error
                declared
            }
            localState.value = localState.value.copy(isDrawing = true, message = strings().statusComposingFromDdl)
            runCatching {
                withContext(Dispatchers.IO) {
                    val parentHistoryId = current.selectedHistory?.id?.takeUnless { current.lineageDetached }
                    if (fittedParent != null) repository.fitSavedWork(fittedParent.id, current.selectedCanvasAspect)
                    else repository.composeFromDdl(
                        current.prompt, ddl, current.selectedCatalogId, current.selectedCanvasAspect,
                        current.selectedModelId, current.selectedStage2ModelId, lineage = lineage,
                        placementRecord = placement?.record,
                        allowPlacement = placement != null && (placement.indices != null || placement.pending > 0),
                        reposition = placement?.indices,
                        instructionLang = InstructionLanguages.AUTO, uiLang = current.uiLanguage.code,
                        parentHistoryId = parentHistoryId, executionId = matchingPipelineExecutionId(current),
                        inputProvenance = current.selectedHistory?.takeUnless { current.lineageDetached }
                            ?.let { cameraInputProvenance(it.renderMetadataJson) },
                        // Imported definitions reach a new work only, never an edit of a saved one.
                        importedPlugins = if (parentHistoryId == null) current.importedPlugins else emptyList(),
                        // A DDL drawn from a work keeps that work's Wild; a new one takes the
                        // switch (web's `targetWild`, +page.svelte:2300).
                        renderWild = current.selectedHistory?.takeUnless { current.lineageDetached }?.drawnWild ?: current.renderWild,
                        canvasFit = canvasFit,
                    )
                }
            }.onSuccess { item ->
                if (!isCurrentDrawingRun(runId)) return@onSuccess
                ddlNewRunId = null
                promptEditedByUser = false
                adoptSavedHistory(item, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { latest ->
                    latest.afterDirectDdlSaved(item, newDraft, strings().statusComposed(item.renderHashShort))
                }
                if (returnToLineage) refreshLineage()
            }.onFailure { error ->
                if (!isCurrentDrawingRun(runId)) return@onFailure
                ddlNewRunId = null
                if (presentPipelineInteraction(error)) {
                    // The proposal or the hole is answered on the studio, which now holds this run.
                    if (newDraft) localState.value = localState.value.afterDdlNewDraw(DdlNewDrawOutcome.HandedToStudio)
                    return@onFailure
                }
                val stopped = error is CancellationException
                val message = if (stopped) strings().statusStopped else messageFor(error, strings(), strings().statusComposeFailed)
                localState.value = localState.value.copy(isDrawing = false, message = message).let {
                    when {
                        !newDraft -> it
                        stopped -> it.afterDdlNewDraw(DdlNewDrawOutcome.Stopped)
                        else -> it.afterDdlNewDraw(DdlNewDrawOutcome.Failed, message)
                    }
                }
            }
        }
    }

    fun runBatch() {
        val current = state.value
        if (current.isRunning) return
        validateSelectedModels(current)?.let { message ->
            localState.value = localState.value.copy(message = message)
            return
        }
        val lines = batchDrawableLines(current.batchText)
        if (lines.isEmpty()) {
            localState.value = current.copy(message = strings().batchEmpty)
            return
        }
        if (lines.size > MaxBatchItems) {
            localState.value = current.copy(message = strings().batchTooManyItems(MaxBatchItems, lines.size))
            return
        }
        rememberBatchPrompt(current.batchText)
        val snapshot = BatchSnapshot(current.batchText, lines,
            BatchConditions(current.selectedCatalogId, current.selectedCanvasAspect,
                current.selectedModelId, current.selectedStage2ModelId, current.uiLanguage.code, current.renderWild,
                current.drawRoute == DrawRoute.ReadAndDraw && !app.inku.mobile.llm.isLocalVisionModel(current.selectedModelId),
                current.descriptionComposition, current.sketchMode == SketchMode.On,
                current.selectedModelId in visionModelIds(current),
                // The batch tab's process words, fixed when the batch starts (Web `drawChoices.batch_text`).
                kotei = current.drawDefaults.batchText.kotei,
                placement = current.drawDefaults.batchText.placement))
        lastBatchSnapshot = snapshot
        lastBatchSavedWork = null
        runBatchSnapshot(snapshot, snapshot.lines, retry = false)
    }

    fun setBatchRetryLimit(value: Int) {
        if (state.value.isRunning) return
        val limit = value.coerceIn(0, 5)
        localState.value = localState.value.copy(batchRetryLimit = limit)
        persistSetting("batch_retry_limit", JSONObject().put("value", limit).toString())
    }

    fun retryFailedBatch() {
        val current = localState.value
        if (state.value.isRunning || !current.batchCanRetry) return
        val snapshot = lastBatchSnapshot ?: return
        val failed = failedBatchLines(snapshot, current.batchFailures)
        if (failed.isNotEmpty()) runBatchSnapshot(snapshot, failed, retry = true)
    }

    private fun runBatchSnapshot(snapshot: BatchSnapshot, requested: List<NumberedBatchLine>, retry: Boolean) {
        val current = localState.value
        val conditions = snapshot.conditions
        val runId = beginDrawingRun()
        drawingJob = guardedScope.launch {
            val startedAt = System.currentTimeMillis()
            var last: HistoryItemEntity? = if (retry) lastBatchSavedWork else null
            var success = if (retry) current.batchSuccess else 0
            var failures = emptyList<BatchFailure>()
            var pending = requested
            var round = 0
            localState.value = localState.value.copy(
                isDrawing = true,
                batchTotal = snapshot.lines.size,
                batchStartedAt = startedAt,
                batchCurrent = 0,
                batchSuccess = success,
                batchFailures = emptyList(),
                batchActiveLine = null,
                batchActiveDdl = null,
                batchActiveElapsedMs = null,
                batchLatestHashShort = null,
                batchCanRetry = false,
                batchRetryRound = 0,
                message = strings().batchRunning(0, pending.size),
            )
            do {
                failures = emptyList()
                val lines = pending.map { it.number to it.input }
                localState.value = localState.value.copy(batchRetryRound = round, batchFailures = emptyList())
                lines.forEachIndexed { index, (lineNumber, prompt) ->
                    val itemStartedAt = System.currentTimeMillis()
                    localState.value = localState.value.copy(
                        batchCurrent = index + 1,
                        batchActiveLine = lineNumber,
                        batchActiveDdl = null,
                        batchActiveElapsedMs = null,
                        message = strings().batchRunning(index + 1, lines.size),
                    )
                    runCatching {
                        // The setting as it is: `auto` goes to the shared pipeline,
                        // which chooses the catalogue there.
                        val catalogId = conditions.catalogId
                        withContext(Dispatchers.IO) {
                            repository.paint(
                                description = prompt,
                                catalogId = catalogId,
                                canvasAspect = conditions.canvasAspect,
                                stage1ModelId = conditions.modelId,
                                stage2ModelId = conditions.stage2ModelId,
                                historyInput = "#$lineNumber $prompt",
                                instructionLang = InstructionLanguages.AUTO,
                                uiLang = conditions.languageCode,
                                // The prose without the line number: the same split
                                // the server keeps between `input` and `source_text`.
                                sourceText = prompt,
                                renderWild = conditions.renderWild,
                                sketch = SketchInput(requested = conditions.sketch),
                                readAndDraw = conditions.readAndDraw,
                                descriptionComposition = conditions.composition,
                                kotei = conditions.kotei,
                                placement = conditions.placement,
                                descriptionReview = conditions.review,
                            )
                        }
                    }.onSuccess { item ->
                        if (!isCurrentDrawingRun(runId)) return@onSuccess
                        success += 1
                        last = item
                        lastBatchSavedWork = item
                        adoptSavedHistory(item, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { latest ->
                            latest.copy(
                                // The line itself declared no parent -- every batch line
                                // is a root of its own, as web's does (+page.svelte:3327-3345)
                                // -- but the work now on screen is one, and web lowers
                                // this flag on every saved paint (:2883).
                                lineageDetached = false,
                                ddl = item.normalizedDdl.orEmpty(),
                                ddlEditedAfterGeneration = false,
                                batchSuccess = success,
                                batchFailures = failures,
                                batchActiveDdl = item.normalizedDdl.orEmpty(),
                                batchActiveElapsedMs = System.currentTimeMillis() - itemStartedAt,
                                batchLatestHashShort = item.renderHashShort,
                                message = strings().batchRunning(index + 1, lines.size),
                            )
                        }
                    }.onFailure { error ->
                        if (error is CancellationException) throw error
                        if (!isCurrentDrawingRun(runId)) return@onFailure
                        // A line the pipeline stopped is a failed line like any
                        // other, so the rest are still drawn and this one can be
                        // run again (SPEC 2026-10-17). Turning to its stop used
                        // to end the whole batch with no tally.
                        val reason = abandonPipelineInteraction(error) ?: messageFor(error, strings(), strings().statusDrawFailed)
                        // Every failure is kept (at most MaxBatchItems): the tally
                        // counts this list, as web's report keeps each one.
                        failures = failures + BatchFailure(lineNumber, prompt, reason)
                        localState.value = localState.value.copy(
                            batchSuccess = success,
                            batchFailures = failures,
                            batchActiveElapsedMs = System.currentTimeMillis() - itemStartedAt,
                            message = strings().batchRunning(index + 1, lines.size),
                        )
                    }
                }
                pending = failedBatchLines(snapshot, failures)
                val again = batchRetryAllowed(failures, round, current.batchRetryLimit, interrupted = !isActive)
                if (again) round += 1
            } while (again && isCurrentDrawingRun(runId))
            if (!isCurrentDrawingRun(runId)) return@launch
            localState.value = localState.value.copy(
                selectedHistory = last,
                lineageDetached = false,
                ddl = last?.normalizedDdl.orEmpty(),
                ddlEditedAfterGeneration = false,
                // The saved prose, not `originalInput` minus a prefix: the prefix
                // is the last line's number, which is not the last success's
                // when the final line failed.
                prompt = last?.let(::sourceTextOf) ?: current.prompt,
                isDrawing = false,
                batchCurrent = 0,
                batchActiveLine = null,
                batchActiveDdl = null,
                batchActiveElapsedMs = null,
                batchCanRetry = failures.isNotEmpty(),
                message = strings().batchCompleted(success, failures.size, snapshot.lines.size),
            )
        }
    }

    private fun rememberBatchPrompt(prompt: String) {
        val next = normalizeBatchHistory(JSONArray(listOf(prompt) + localState.value.batchPromptHistory))
        localState.value = localState.value.copy(batchPromptHistory = next)
        persistSetting("batch_prompt_history", JSONObject().put("items", JSONArray(next)).toString())
    }

    fun startDemo() {
        val current = state.value
        if (current.isRunning) return
        validateSelectedModels(current)?.let { message ->
            localState.value = localState.value.copy(message = message)
            return
        }
        val runId = beginDrawingRun()
        drawingJob = guardedScope.launch {
            localState.value = localState.value.copy(
                isDrawing = true,
                demoGeneratedPrompt = "",
                demoGeneratedDdl = null,
                demoCurrentCatalogId = null,
                demoWaitingSeconds = null,
                demoCurrentElapsedMs = null,
                demoTotalElapsedMs = 0L,
                demoRenderCount = 0,
                message = strings().demoRunning,
            )
            var demoCycles = 0
            try {
                while (isActive && demoCycles < MaxDemoCycles) {
                    demoCycles += 1
                    val cycle = state.value
                    val startedAt = System.currentTimeMillis()
                    localState.value = localState.value.copy(
                        demoGeneratedPrompt = "",
                        demoGeneratedDdl = null,
                        demoWaitingSeconds = null,
                        demoCurrentElapsedMs = null,
                        message = strings().demoGeneratingPrompt,
                    )
                    val prompt = withContext(Dispatchers.IO) {
                        repository.generateDemoPrompt(cycle.demoSeed, cycle.selectedModelId)
                    }
                    if (!isCurrentDrawingRun(runId)) return@launch
                    val catalogId = cycle.selectedCatalogId
                    localState.value = localState.value.copy(
                        demoGeneratedPrompt = prompt,
                        demoGeneratedDdl = null,
                        demoCurrentCatalogId = catalogId,
                        demoWaitingSeconds = null,
                        demoCurrentElapsedMs = null,
                        message = strings().demoDrawing,
                    )
                    runCatching {
                        withContext(Dispatchers.IO) {
                            repository.paint(
                                description = prompt,
                                catalogId = catalogId,
                                canvasAspect = DemoCanvasAspectId,
                                stage1ModelId = cycle.selectedModelId,
                                stage2ModelId = cycle.selectedStage2ModelId,
                                historyInput = "$DemoHistoryInputPrefix$prompt",
                                instructionLang = InstructionLanguages.AUTO,
                                uiLang = cycle.uiLanguage.code,
                                // The prose without the demo marker, for the
                                // same reason the batch line strips its number.
                                sourceText = prompt,
                                renderWild = cycle.renderWild,
                            )
                        }
                    }.onSuccess { item ->
                        if (!isCurrentDrawingRun(runId)) return@onSuccess
                        val elapsed = System.currentTimeMillis() - startedAt
                        adoptSavedHistory(item, activeExecution = true, isCurrent = { isCurrentDrawingRun(runId) }) { latest ->
                            latest.copy(
                                lineageDetached = false,
                                prompt = item.originalInput.removePrefix(DemoHistoryInputPrefix),
                                ddl = item.normalizedDdl.orEmpty(),
                                ddlEditedAfterGeneration = false,
                                demoGeneratedDdl = item.normalizedDdl.orEmpty(),
                                demoCurrentElapsedMs = elapsed,
                                demoTotalElapsedMs = latest.demoTotalElapsedMs + elapsed,
                                demoRenderCount = latest.demoRenderCount + 1,
                                message = strings().demoDrawn(item.renderHashShort),
                            )
                        }
                    }.onFailure { error ->
                        if (error is CancellationException) throw error
                        if (!isCurrentDrawingRun(runId)) return@onFailure
                        // The demo goes on to its next cycle, as it does after
                        // any other failed drawing.
                        val reason = abandonPipelineInteraction(error) ?: messageFor(error, strings(), strings().demoFailed)
                        localState.value = localState.value.copy(
                            demoCurrentElapsedMs = System.currentTimeMillis() - startedAt,
                            message = reason,
                        )
                        delay(1000)
                    }
                    // The interval runs from the cycle's start, so a slow
                    // drawing shortens the wait before the next one.
                    val elapsed = System.currentTimeMillis() - startedAt
                    val waitMs = (state.value.demoIntervalSeconds * 1000L - elapsed).coerceAtLeast(0L)
                    var left = ((waitMs + 999L) / 1000L).toInt()
                    while (left > 0 && isActive) {
                        localState.value = localState.value.copy(demoWaitingSeconds = left, message = strings().demoNextIn(left))
                        delay(1000)
                        left -= 1
                    }
                }
            } finally {
                if (isCurrentDrawingRun(runId)) {
                    val reachedLimit = demoCycles >= MaxDemoCycles
                    localState.value = localState.value.copy(
                        isDrawing = false,
                        demoWaitingSeconds = null,
                        message = if (reachedLimit) strings().demoStoppedAtLimit(MaxDemoCycles) else strings().statusStopped,
                    )
                }
            }
        }
    }

    fun stopDrawing() {
        // The new-instructions window's drawing has no run on the studio: the
        // studio's own waiting run is not the one stopped.
        val ddlNewRun = ddlNewRunId == drawingRunSerial
        ddlNewRunId = null
        drawingRunSerial += 1
        val oldJob = drawingJob
        oldJob?.cancel()
        drawingJob = null
        val cancelled = localState.value.pipelineView?.takeIf { !it.terminal && !ddlNewRun }?.also { view ->
            val cancelJob = guardedScope.launch {
                oldJob?.join()
                runCatching { withContext(Dispatchers.IO) { repository.cancelPipeline(view.executionId) } }
            }
            stoppedDraft = view to cancelJob
        }
        localState.value = (if (cancelled != null) localState.value.withOwnWild() else localState.value).copy(
            isDrawing = false, demoWaitingSeconds = null, batchCanRetry = false, message = strings().statusStopped,
            // The run is cancelled, so its proposal and its 承認・辞退 can no
            // longer be answered; left on screen they only failed when pressed.
            pipelineView = if (cancelled != null) null else localState.value.pipelineView,
        )
    }

    /** A successful early performance save ends the pre-save parent retention too. */
    private fun descriptionPerformanceSaved(runId: Long) {
        if (isCurrentDrawingRun(runId)) {
            localState.update { it.copy(pendingDescriptionParent = null) }
        }
    }

    // ── 推敲 (SPEC :614, :678) ──────────────────────────────

    /**
     * Opens the refinement on one work.
     *
     * The parent is the work itself, read from the database, and every fixed
     * value a candidate inherits comes from that row -- never from the describe
     * screen (「次回描画の設定ではなく表示中の親作品の実効カタログとキャンバスを継承
     * する」).
     */
    fun openRefinement(item: HistoryItemEntity, subview: RefinementSubview = RefinementSubview.Adjust) {
        if (refinementSaving || localState.value.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }) return
        // 「対象作品変更時は結果を破棄し、進行中の要求を中断する」(SPEC :616, :686,
        // :2143). The running job is cancelled first: a candidate that lands
        // after the target changed belongs to a work that is no longer here.
        val oldJob = refinementJob
        val discarded = unsavedCandidateDrafts(localState.value.refinementCandidates)
        oldJob?.cancel()
        refinementJob = null
        val previous = localState.value.refinementParent
        localState.value = localState.value.copy(
            refinementOpen = true,
            toolChangeOpen = false,
            refinementParent = item,
            refinementSubview = subview,
            // A new target owns its own candidates; the previous work's are gone.
            refinementCandidates = emptyList(),
            refinementPreviewId = null,
            refinementStatus = null,
            refinementBusy = false,
            refinementCanAbort = false,
            // The selections are read against the target's own pair, so a new
            // target starts from an empty one rather than from choices that were
            // legal for the last work.
            modelCompareSelectedModels = if (previous?.id == item.id) localState.value.modelCompareSelectedModels else emptyList(),
            modelCompareFailedModels = emptyMap(),
            refinementWildOverride = null,
            colorArrangementExhausted = false,
            groundCurrentLabel = null,
            tab = AppTab.Lineage,
        )
        discardDraftsLater(discarded, oldJob)
        // The tab is set here rather than through `setTab`, which is what reads
        // the lineage; closing the refinement would otherwise show an empty
        // lineage, or the one of a work opened before.
        refreshLineage()
        colorArrangementCursors.remove(item.id)
        if (subview == RefinementSubview.ColorArrangement || subview == RefinementSubview.Ground ||
            (subview == RefinementSubview.Adjust && localState.value.refinementElement == RefinementElement.Color)) {
            generateRefinementCandidates()
        }
    }

    fun setRefinementSubview(subview: RefinementSubview) {
        if (localState.value.refinementBusy) return
        if (subview != localState.value.refinementSubview && askBeforeDroppingCandidates { setRefinementSubview(subview) }) return
        localState.value = localState.value.copy(
            refinementSubview = subview,
            refinementStatus = null,
            refinementCandidates = emptyList(),
            refinementPreviewId = null,
            modelCompareFailedModels = emptyMap(),
            colorArrangementExhausted = false,
        )
        localState.value.refinementParent?.id?.let(colorArrangementCursors::remove)
        if (subview == RefinementSubview.ColorArrangement || subview == RefinementSubview.Ground ||
            (subview == RefinementSubview.Adjust && localState.value.refinementElement == RefinementElement.Color)) {
            generateRefinementCandidates()
        }
    }

    /** Up to four models to compare; each draws both stages (2026-09-30, the author). */
    fun toggleModelCompareSelection(modelId: String) {
        val current = localState.value
        if (current.refinementBusy) return
        val parent = current.refinementParent
        if (ComparisonPlanner.isModelChoiceBlocked(
                model = modelId,
                targetStage1Model = parent?.stage1Model.orEmpty(),
                targetStage2Model = parent?.stage2Model.orEmpty(),
            )
        ) {
            localState.value = current.copy(refinementStatus = MODEL_CHOICE_BLOCKED(strings()))
            return
        }
        val selected = current.modelCompareSelectedModels
        val next = when {
            modelId in selected -> selected - modelId
            selected.size >= MAX_COMPARE_SELECTION -> selected
            else -> selected + modelId
        }
        localState.value = current.copy(modelCompareSelectedModels = next, refinementStatus = null)
    }

    /** What [InkuUiState.discardConfirm] asks about. */
    private var afterDiscardConfirmed: (() -> Unit)? = null

    private fun unsavedCandidateCount(): Int = localState.value.takeIf { it.refinementOpen }
        ?.refinementCandidates?.count { it.saveState == RefinementSaveState.Unsaved } ?: 0

    private fun discardDraftsLater(views: List<PipelineView>, after: Job? = null, cancel: Boolean = false) {
        if (views.isEmpty()) return
        guardedScope.launch {
            after?.join()
            for (view in views.distinctBy { it.variationId }) {
                val current = localState.value
                if (current.pipelineView?.variationId == view.variationId ||
                    authoringReturnState?.pipelineView?.variationId == view.variationId ||
                    current.refinementCandidates.any { it.pipelineResult?.pipelineView?.variationId == view.variationId }) continue
                try {
                    withContext(Dispatchers.IO) {
                        if (cancel && !view.terminal) repository.cancelPipeline(view.executionId)
                        repository.discardUnlinkedDraft(view)
                    }
                } catch (cancelled: CancellationException) { throw cancelled }
                catch (error: Exception) { android.util.Log.w("InkuViewModel", "discarding draft failed", error) }
            }
        }
    }

    private fun discardStoppedDraft() {
        val stopped = stoppedDraft ?: return
        stoppedDraft = null
        discardDraftsLater(listOf(stopped.first), stopped.second)
    }

    /**
     * Asks before [action] drops unsaved refinement candidates; true when it
     * asked, and [action] then runs on 破棄. One rule for every refinement
     * (2026-10-18, the author): てざわり used to refuse to close and the others
     * dropped their candidates without a word.
     */
    private fun askBeforeDroppingCandidates(action: () -> Unit): Boolean {
        val count = unsavedCandidateCount()
        if (count == 0) return false
        afterDiscardConfirmed = action
        localState.value = localState.value.copy(discardConfirm = DiscardConfirm.Candidates(count))
        return true
    }

    fun confirmDiscard() {
        val action = afterDiscardConfirmed
        afterDiscardConfirmed = null
        val current = localState.value
        val discarded = if (current.discardConfirm is DiscardConfirm.Candidates) unsavedCandidateDrafts(current.refinementCandidates) else emptyList()
        val oldJob = refinementJob
        localState.value = current.copy(
            discardConfirm = null,
            // Dropped here, so the action that asked does not ask again.
            refinementCandidates = if (current.discardConfirm is DiscardConfirm.Candidates) {
                current.refinementCandidates.filterNot { it.saveState == RefinementSaveState.Unsaved }
            } else current.refinementCandidates,
        )
        discardDraftsLater(discarded, oldJob)
        action?.invoke()
    }

    fun cancelDiscard() {
        afterDiscardConfirmed = null
        localState.value = localState.value.copy(discardConfirm = null)
    }

    /** Close, back and 閉じる on a refinement. */
    fun requestCloseRefinement() {
        if (askBeforeDroppingCandidates(::closeRefinement)) return
        closeRefinement()
    }

    fun closeRefinement() {
        if (refinementSaving || localState.value.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }) return
        val oldJob = refinementJob
        val discarded = unsavedCandidateDrafts(localState.value.refinementCandidates)
        oldJob?.cancel()
        refinementJob = null
        localState.value = localState.value.copy(
            refinementOpen = false,
            toolChangeOpen = false,
            refinementParent = null,
            refinementCandidates = emptyList(),
            refinementPreviewId = null,
            refinementBusy = false,
            refinementCanAbort = false,
            refinementStatus = null,
        )
        discardDraftsLater(discarded, oldJob)
        // A child saved one by one is not in the graph read when the refinement opened.
        if (localState.value.tab == AppTab.Lineage) refreshLineage()
    }

    fun openToolChange(item: HistoryItemEntity) {
        if (state.value.isRunning || item.trashed) return
        enterWorkContext(item)
        closeRefinement()
        toolChangeNextNumber = 1
        localState.value = localState.value.copy(
            toolChangeOpen = true, toolChangeMode = app.inku.mobile.data.refinement.ToolChangeMode.Uniform,
            refinementParent = item, refinementCandidates = emptyList(),
        )
    }

    fun setToolChangeMode(mode: app.inku.mobile.data.refinement.ToolChangeMode) {
        if (localState.value.refinementBusy) return
        localState.value = localState.value.copy(toolChangeMode = mode)
    }

    fun closeToolChange(discard: Boolean = false) {
        val current = localState.value
        if (current.refinementBusy || current.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }) return
        if (!discard && askBeforeDroppingCandidates(::closeRefinement)) return
        closeRefinement()
    }

    fun discardToolChangeCandidate(id: String) {
        val current = localState.value
        if (current.refinementBusy) return
        localState.value = current.copy(
            refinementCandidates = current.refinementCandidates.filterNot { it.id == id && it.saveState == RefinementSaveState.Unsaved },
            refinementPreviewId = current.refinementPreviewId?.takeUnless { it == id },
        )
    }

    /** Replace the displayed options with four in the chosen mode, only on request. */
    fun generateToolChangeCandidates() {
        val current = localState.value
        if (!current.toolChangeOpen || current.refinementBusy || current.isDrawing ||
            current.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }) return
        val item = current.refinementParent ?: return
        val parent = RefinementParent.of(item, sourceTextOf(item))
        localState.value = current.copy(
            refinementBusy = true, refinementStatus = null,
            refinementCandidates = emptyList(), refinementPreviewId = null,
            refinementPlannedCount = 4,
        )
        val run = guardedScope.launch {
            runCatching {
                val options = withContext(Dispatchers.IO) { repository.toolChangeOptions(parent, current.toolChangeMode) }
                for (option in options) {
                    val started = System.currentTimeMillis()
                    val rendered = withContext(Dispatchers.IO) { repository.renderToolChangeCandidate(parent, option) } ?: continue
                    if (!localState.value.toolChangeOpen || localState.value.refinementParent?.id != item.id) return@launch
                    val (plan, result) = rendered
                    val number = toolChangeNextNumber++
                    val label = if (option.mode == app.inku.mobile.data.refinement.ToolChangeMode.Uniform) {
                        option.source.tools.first { it.value == option.tools.values.first() }.label(current.uiLanguage.code == "ja")
                    } else strings().toolChangePerSentenceCandidate(number)
                    val candidate = RefinementCandidate(
                        id = "tool-$number-${result.renderHash.takeLast(8)}", label = label, plan = plan,
                        displaySvg = result.displaySvg, scoreJson = result.scoreJson,
                        normalizedDdl = result.normalizedDdl.orEmpty(), renderHash = result.renderHash,
                        renderHashShort = result.renderHashShort, renderMetadataJson = result.renderMetadataJson,
                        pipelineResult = result, elapsedMs = System.currentTimeMillis() - started,
                        stage1Model = parent.stage1Model, stage2Model = parent.stage2Model,
                        instructionLangRequested = result.instructionLangRequested,
                        instructionLangResolved = result.instructionLangResolved,
                    )
                    localState.value = localState.value.copy(refinementCandidates = localState.value.refinementCandidates + candidate)
                }
                if (localState.value.refinementCandidates.isEmpty()) {
                    localState.value = localState.value.copy(refinementStatus =
                        if (options.isEmpty()) strings().toolChangeNone else strings().refinementFailed)
                }
            }.onFailure { error ->
                if (error is CancellationException) throw error
                localState.value = localState.value.copy(refinementStatus = messageFor(error, strings(), strings().refinementFailed))
            }
            localState.value = localState.value.copy(refinementBusy = false)
        }
        refinementJob = run
    }

    /** The radio. One value replaces the previous one; two are not spellable. */
    fun setRefinementElement(element: RefinementElement) {
        if (localState.value.refinementBusy) return
        // The colour element draws its candidates over the ones on screen.
        if (element == RefinementElement.Color && element != localState.value.refinementElement &&
            askBeforeDroppingCandidates { setRefinementElement(element) }) return
        localState.value = localState.value.copy(refinementElement = element, refinementStatus = null)
        // 「推敲要素の選択は前回値をブラウザに記憶する」.
        persistSetting(SETTING_KEY_REFINEMENT_ELEMENT, JSONObject().put("value", element.id).toString())
        if (element == RefinementElement.Color && localState.value.refinementOpen) generateRefinementCandidates()
    }

    fun setRefinementLayoutMode(mode: RecomposeMode) {
        if (localState.value.refinementBusy) return
        localState.value = localState.value.copy(refinementLayoutMode = mode, refinementStatus = null)
    }

    /** 1 案 or 4 案 for layout; colour compares all other catalogues. */
    fun setRefinementCount(count: Int) {
        if (localState.value.refinementBusy) return
        localState.value = localState.value.copy(refinementCount = count.coerceIn(1, 4), refinementStatus = null)
    }

    /** One candidate's orders plus the two strings the grid shows it under. */
    private data class CandidateJob(
        val id: String, val label: String, val plan: RefinementPlan,
        val render: (suspend () -> Pair<RefinementPlan, PaintResult>)? = null,
        val colorArrangement: Boolean = false,
        val nextColorCursor: java.math.BigInteger? = null,
    )

    /** A refusal the author has to read, not a failure: it carries the sentence. */
    // A refusal used to be its own exception carrying a finished sentence. It is
    // an InkuFailure now for the same reason every other message became one: the
    // sentence reaches the reader, so the language is chosen where it is shown.

    /**
     * What to draw, for whichever sub-view is showing.
     *
     * Both lists are built here and nowhere else, so the drawing loop below has
     * no idea which sub-view it is running -- that is what stops the model
     * comparison from growing a second copy of it (SPEC `:688`).
     */
    private suspend fun candidateJobs(current: InkuUiState, parent: RefinementParent): List<CandidateJob> {
        return when (current.refinementSubview) {
            RefinementSubview.Adjust -> adjustJobs(current, parent)
            RefinementSubview.Model -> modelJobs(current, parent)
            RefinementSubview.ColorArrangement -> {
                if (colorArrangementCursors.containsKey(parent.historyId) && colorArrangementCursors[parent.historyId] == null) return emptyList()
                val page = withContext(Dispatchers.IO) {
                    repository.colorArrangementPage(parent, colorArrangementCursors[parent.historyId] ?: java.math.BigInteger.ZERO)
                }
                if (page.entries.isEmpty()) {
                    colorArrangementCursors[parent.historyId] = null
                    localState.value = localState.value.copy(colorArrangementExhausted = true)
                }
                page.entries.map { index ->
                    val next = index + java.math.BigInteger.ONE
                    CandidateJob("arrangement-$index", "${strings().colorArrangementEditAction} $next",
                        RefinementPlanner.plan(RefinementElement.Layout, parent),
                        render = { repository.renderColorArrangementCandidate(parent, index, current.refinementWildOverride) },
                        colorArrangement = true, nextColorCursor = next.takeIf { it < page.total })
                }
            }
            RefinementSubview.Ground -> {
                val plan = withContext(Dispatchers.IO) { repository.groundVariantPlan(parent) }
                localState.value = localState.value.copy(groundCurrentLabel =
                    (if (current.uiLanguage == UiLanguage.Ja) plan.currentLabelJa else plan.currentLabelEn) ?: plan.current)
                plan.entries.map { entry ->
                    CandidateJob("ground-${entry.material}", if (current.uiLanguage == UiLanguage.Ja) entry.labelJa else entry.labelEn,
                        RefinementPlanner.plan(RefinementElement.Layout, parent),
                        render = { repository.renderGroundVariantCandidate(parent, entry.material, current.refinementWildOverride) })
                }
            }
        }
    }

    private fun adjustJobs(current: InkuUiState, parent: RefinementParent): List<CandidateJob> {
        val element = current.refinementElement
        RefinementPlanner.requireSource(element, parent)
        val count = current.refinementCount
        // The colour change draws every other catalogue, one candidate each and
        // named after it, whatever the count says (web's `planRefinementCandidates`).
        val catalogIds = if (element == RefinementElement.Color) {
            RefinementPlanner.catalogCandidateIds(parent.catalogId, ColorCatalogs.all.map { it.id })
        } else {
            emptyList()
        }
        val planned = if (element == RefinementElement.Color) catalogIds.size else count
        return (0 until planned).map { index ->
            CandidateJob(
                id = "${element.id}-$index",
                label = catalogIds.getOrNull(index)?.let { id -> ColorCatalogs.currentDisplayCatalog(id)?.name ?: id }
                    ?: "${strings().refinementElementLabel(element.id)} ${index + 1}",
                plan = RefinementPlanner.plan(
                    element = element,
                    parent = parent,
                    newCatalogId = catalogIds.getOrNull(index),
                    recomposeMode = current.refinementLayoutMode,
                ).copy(renderWildOverride = current.refinementWildOverride),
            )
        }
    }

    /**
     * 「比較対象はユーザーが明示的に選び、未選択モデルをfallback実行しない」(SPEC `:616`):
     * an empty selection draws nothing and says so.
     */
    private fun modelJobs(current: InkuUiState, parent: RefinementParent): List<CandidateJob> {
        RefinementPlanner.requireSource(null, parent)
        val chosen = current.modelCompareSelectedModels
            .take(MAX_COMPARE_SELECTION)
            .filterNot {
                ComparisonPlanner.isModelChoiceBlocked(
                    model = it,
                    targetStage1Model = current.refinementParent?.stage1Model.orEmpty(),
                    targetStage2Model = current.refinementParent?.stage2Model.orEmpty(),
                )
            }
            .filterNot { model -> current.refinementCandidates.any { it.plan.stage1Model == model } }
        if (chosen.isEmpty()) {
            if (current.modelCompareSelectedModels.any { model -> current.refinementCandidates.any { it.plan.stage1Model == model } }) return emptyList()
            throw InkuFailure(MODEL_SELECT_PROMPT)
        }
        return chosen.map { model ->
            val plan = ComparisonPlanner.modelPlan(
                model, parent, current.refinementParent?.drawRoute, current.drawDefaults.describe.placement,
            ).copy(renderWildOverride = current.refinementWildOverride)
            CandidateJob(
                id = "$MODEL_COMPARISON_MODE:$model:$model",
                label = model,
                plan = plan,
            )
        }
    }

    /**
     * Draws the candidates.
     *
     * 「候補生成中は他の生成・描画操作を禁止し」: the guard is at the top of this and
     * at the top of every other generating entry point, so neither can start
     * while the other runs. The candidates are drawn one after another -- web
     * fans out to the number of render slots the server reports, and there is no
     * server here to report one.
     */
    fun generateRefinementCandidates() {
        val current = localState.value
        if (current.refinementBusy || current.isDrawing) return
        val parentItem = current.refinementParent ?: return
        val parent = RefinementParent.of(parentItem, sourceTextOf(parentItem))
        if (current.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }) return
        refinementJob?.cancel()
        localState.value = current.copy(
            refinementBusy = true,
            refinementCanAbort = false,
            refinementStatus = null,
        )
        val run = guardedScope.launch {
            // The stop appears three seconds in, not at once: a candidate that
            // is already done needs no stop button.
            val abortTimer = launch {
                delay(3000)
                if (localState.value.refinementBusy) {
                    localState.value = localState.value.copy(refinementCanAbort = true)
                }
            }
            runCatching {
                if (current.refinementSubview == RefinementSubview.Model) {
                    requireModelComparisonAllowed { withContext(Dispatchers.IO) { repository.isDescriptionLocked(parentItem) } }
                }
                // A four-layout round first preserves the chosen options from
                // the preceding round. A failed save leaves that grid intact.
                if (current.refinementSubview == RefinementSubview.Adjust &&
                    current.refinementElement == RefinementElement.Layout && current.refinementCount == 4) {
                    saveSelectedCandidatesNow(parentItem)
                }
                val jobs = candidateJobs(current, parent)
                val append = current.refinementSubview == RefinementSubview.Model ||
                    current.refinementSubview == RefinementSubview.ColorArrangement
                // Keep the previous layout grid until the first replacement actually draws.
                var replaceLayouts = current.refinementSubview == RefinementSubview.Adjust &&
                    current.refinementElement == RefinementElement.Layout
                val keep = append || replaceLayouts
                val discarded = if (keep) emptyList() else unsavedCandidateDrafts(localState.value.refinementCandidates)
                localState.value = localState.value.copy(
                    refinementCandidates = if (keep) localState.value.refinementCandidates else emptyList(),
                    refinementPreviewId = if (keep) localState.value.refinementPreviewId else null,
                    refinementPlannedCount = jobs.size,
                    refinementRoundStartCount = if (keep) localState.value.refinementCandidates.size else 0,
                )
                discardDraftsLater(discarded)
                jobs.forEach { job ->
                    try {
                        if (current.refinementSubview == RefinementSubview.Model) {
                            localState.value = localState.value.copy(refinementRunningModel = job.label)
                        }
                        val started = System.currentTimeMillis()
                        val (plan, result) = withContext(Dispatchers.IO) {
                            job.render?.invoke() ?: (job.plan to repository.renderRefinementCandidate(parent, job.plan, current.selectedModelId))
                        }
                        if (localState.value.refinementParent?.id != parentItem.id) return@launch
                        val candidate = RefinementCandidate(
                            id = "${job.id}-${result.renderHash.takeLast(8)}",
                            label = job.label,
                            plan = plan,
                            displaySvg = result.displaySvg,
                            scoreJson = result.scoreJson,
                            normalizedDdl = result.normalizedDdl.orEmpty(),
                            renderHash = result.renderHash,
                            renderHashShort = result.renderHashShort,
                            renderMetadataJson = result.renderMetadataJson,
                            pipelineResult = result,
                            elapsedMs = System.currentTimeMillis() - started,
                            stage1Model = app.inku.mobile.data.refinementModel(plan.stage1Model, parent.stage1Model, current.selectedModelId, plan.route),
                            stage2Model = app.inku.mobile.data.refinementModel(plan.stage2Model, parent.stage2Model, current.selectedModelId, plan.route),
                            instructionLangRequested = result.instructionLangRequested,
                            instructionLangResolved = result.instructionLangResolved,
                        )
                        if (replaceLayouts) {
                            discardDraftsLater(unsavedCandidateDrafts(localState.value.refinementCandidates))
                            localState.value = localState.value.copy(
                                refinementCandidates = emptyList(), refinementPreviewId = null, refinementRoundStartCount = 0,
                            )
                            replaceLayouts = false
                        }
                        localState.value = localState.value.copy(
                            refinementCandidates = localState.value.refinementCandidates + candidate,
                            modelCompareFailedModels = localState.value.modelCompareFailedModels - job.plan.stage1Model.orEmpty(),
                        )
                        if (job.colorArrangement) {
                            colorArrangementCursors[parent.historyId] = job.nextColorCursor
                            localState.value = localState.value.copy(colorArrangementExhausted = job.nextColorCursor == null)
                        }
                    } catch (error: Exception) {
                        if (error is CancellationException) throw error
                        if (current.refinementSubview != RefinementSubview.Model) throw error
                        if (error is PipelineInteractionRequired) withContext(NonCancellable + Dispatchers.IO) {
                            runCatching { repository.cancelPipeline(error.view.executionId) }
                        }
                        localState.value = localState.value.copy(modelCompareFailedModels =
                            localState.value.modelCompareFailedModels +
                                (job.plan.stage1Model.orEmpty() to messageFor(error, strings(), strings().modelFailed)))
                    }
                }
            }.onFailure { error ->
                if (error is CancellationException) throw error
                // A candidate that stops for the author's attention is not a
                // drawing to resume. web keeps the failure in its grid
                // (`failGrid`) and moves nowhere; here the candidate's execution
                // used to be presented as the drawing, closing the refinement,
                // and it came back at every start as the drawing in progress.
                // It is cancelled now, and the failure stays in the panel.
                if (error is LayoutUnavailable) {
                    localState.value = localState.value.copy(refinementStatus = strings().recomposeReason(error.reason))
                } else if (error is PipelineInteractionRequired) {
                    withContext(NonCancellable + Dispatchers.IO) {
                        runCatching { repository.cancelPipeline(error.view.executionId) }
                    }
                    localState.value = localState.value.copy(refinementStatus = strings().refinementFailed)
                } else {
                    localState.value = localState.value.copy(refinementStatus = messageFor(error, strings(), strings().refinementFailed))
                }
            }
            abortTimer.cancel()
            localState.value = localState.value.copy(refinementBusy = false, refinementCanAbort = false, refinementRunningModel = null)
        }
        refinementJob = run
        run.invokeOnCompletion { cause ->
            // Only the run that still owns the refinement reports a stop. A run
            // cancelled because the target changed or the refinement closed
            // ends later -- a candidate being drawn is not interrupted -- and
            // would otherwise mark the next target's run as stopped and idle
            // while that run is still drawing, reopening every generate button.
            if (cause is CancellationException && refinementJob === run) {
                localState.value = localState.value.copy(
                    refinementBusy = false,
                    refinementCanAbort = false,
                    refinementStatus = strings().statusStopped,
                )
            }
        }
    }

    /** The stop button. Cancels the work in flight, which is what web's abort does. */
    fun abortRefinementCandidates() {
        if (refinementSaving) return
        refinementJob?.cancel()
    }

    /**
     * Saves one candidate into the ordinary history.
     *
     * 保存済みは二度保存できない: a candidate that is not [RefinementSaveState.Unsaved]
     * is refused here rather than in the screen, so a second tap writes no row
     * whichever way it arrives.
     */
    fun saveRefinementCandidate(candidateId: String) {
        val current = localState.value
        val candidate = current.refinementCandidates.firstOrNull { it.id == candidateId } ?: return
        if (candidate.saveState != RefinementSaveState.Unsaved) return
        if (current.refinementBusy) return
        val parentItem = current.refinementParent ?: return
        updateCandidate(candidateId) { it.copy(saveState = RefinementSaveState.Saving) }
        refinementSaving = true
        localState.value = localState.value.copy(refinementBusy = true)
        refinementJob = guardedScope.launch {
            try {
                val item = withContext(NonCancellable + Dispatchers.IO) {
                    saveCandidateRow(candidate, parentItem, historyVisibility = null)
                }
                updateCandidate(candidateId) {
                    it.copy(
                        saveState = RefinementSaveState.Saved,
                        savedHistoryId = item.id,
                        savedNodeId = item.lineageNodeId,
                    )
                }
                localState.value = localState.value.copy(refinementStatus = strings().statusSaved(item.renderHashShort))
            } catch (error: Exception) {
                updateCandidate(candidateId) { it.copy(saveState = RefinementSaveState.Unsaved) }
                if (error is CancellationException) throw error
                localState.value = localState.value.copy(refinementStatus = messageFor(error, strings(), strings().statusSaveFailed))
            } finally {
                refinementSaving = false
                localState.value = localState.value.copy(refinementBusy = false)
            }
        }
    }

    fun setRefinementWildOverride(value: Boolean?) {
        if (localState.value.refinementBusy) return
        localState.value = localState.value.copy(refinementWildOverride = value)
    }

    fun toggleRefinementCandidateSelection(id: String) {
        if (localState.value.refinementBusy) return
        updateCandidate(id) { if (it.saveState == RefinementSaveState.Unsaved) it.copy(selected = !it.selected) else it }
    }

    fun saveSelectedRefinementCandidates() {
        val current = localState.value
        if (current.refinementBusy || current.refinementCandidates.any { it.saveState == RefinementSaveState.Saving }) return
        val parent = current.refinementParent ?: return
        refinementSaving = true
        localState.value = current.copy(refinementBusy = true)
        refinementJob = guardedScope.launch {
            try {
                saveSelectedCandidatesNow(parent)
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                localState.value = localState.value.copy(refinementStatus = messageFor(error, strings(), strings().statusSaveFailed))
            } finally {
                refinementSaving = false
                localState.value = localState.value.copy(refinementBusy = false)
            }
        }
    }

    private suspend fun saveSelectedCandidatesNow(parent: HistoryItemEntity) {
        val selected = localState.value.refinementCandidates.filter { it.selected && it.saveState == RefinementSaveState.Unsaved }
        refinementSaving = true
        try {
            for (candidate in selected) {
                updateCandidate(candidate.id) { it.copy(saveState = RefinementSaveState.Saving) }
                try {
                    val saved = withContext(NonCancellable + Dispatchers.IO) { saveCandidateRow(candidate, parent, null) }
                    updateCandidate(candidate.id) { it.copy(saveState = RefinementSaveState.Saved, selected = false,
                        savedHistoryId = saved.id, savedNodeId = saved.lineageNodeId) }
                } catch (error: Exception) {
                    updateCandidate(candidate.id) { it.copy(saveState = RefinementSaveState.Unsaved) }
                    throw error
                }
            }
            if (selected.isNotEmpty()) refreshLineage()
        } finally { refinementSaving = false }
    }

    /** Puts a candidate on the canvas without saving it. */
    fun previewRefinementCandidate(candidateId: String) {
        val current = localState.value
        val candidate = current.refinementCandidates.firstOrNull { it.id == candidateId } ?: return
        localState.value = current.copy(refinementPreviewId = candidate.id)
    }

    private fun updateCandidate(id: String, transform: (RefinementCandidate) -> RefinementCandidate) {
        localState.value = localState.value.copy(
            refinementCandidates = localState.value.refinementCandidates.map {
                if (it.id == id) transform(it) else it
            },
        )
    }

    private suspend fun saveCandidateRow(
        candidate: RefinementCandidate,
        parentItem: HistoryItemEntity,
        historyVisibility: String?,
    ): HistoryItemEntity {
        candidate.plan.toolChange?.let { option ->
            return repository.saveToolChangeCandidate(parentItem, option, candidate.elapsedMs, historyVisibility)
        }
        return repository.saveRefinementCandidate(
        result = candidate.pipelineResult ?: PaintResult(
            originalInput = sourceTextOf(parentItem),
            normalizedDdl = candidate.normalizedDdl,
            scoreJson = candidate.scoreJson,
            displaySvg = candidate.displaySvg,
            renderMetadataJson = candidate.renderMetadataJson,
            renderHash = candidate.renderHash,
            renderHashShort = candidate.renderHashShort,
            renderSeed = candidate.plan.seeds.renderSeed ?: renderSeedOf(candidate.renderMetadataJson),
            compositionSeed = candidate.plan.seeds.compositionSeed,
            instructionLangRequested = candidate.instructionLangRequested,
            instructionLangResolved = candidate.instructionLangResolved,
        ),
        plan = candidate.plan,
        parentNodeId = parentItem.lineageNodeId,
        elapsedMs = candidate.elapsedMs,
        historyVisibility = historyVisibility,
        // What drew this candidate, which is the parent's pair for a refinement
        // and the compared pair for a model comparison.
        stage1ModelId = if (candidate.plan.route == app.inku.mobile.data.refinement.RefinementRoute.RenderFromScore) parentItem.stage1Model else candidate.stage1Model,
        stage2ModelId = if (candidate.plan.route == app.inku.mobile.data.refinement.RefinementRoute.RenderFromScore) parentItem.stage2Model else candidate.stage2Model,
        sourceText = sourceTextOf(parentItem),
    )
    }

    /** The seed the drawing was performed with, when the plan left it to be drawn. */
    private fun renderSeedOf(renderMetadataJson: String): Long? = runCatching {
        val metadata = JSONObject(renderMetadataJson)
        if (metadata.isNull("render_seed")) null else metadata.getLong("render_seed")
    }.getOrNull()

    /**
     * Makes the work on screen into something the next save can hang off.
     *
     * A port of web's `ensureLineageParentId` (+page.svelte:4810). SPEC `:2105`:
     * an unsaved candidate the author drew on from is recorded as a
     * `lineage_only` node, so the branch keeps the step that was actually taken
     * instead of showing the new work hanging straight off its grandparent.
     */
    private suspend fun materializePreviewNode(current: InkuUiState): String? {
        val previewId = current.refinementPreviewId ?: return null
        val candidate = current.refinementCandidates.firstOrNull { it.id == previewId } ?: return null
        // Already in the database, either as an ordinary save or as an earlier
        // materialisation. Saving it twice would fork the branch.
        candidate.savedNodeId?.let { return it }
        val parentItem = current.refinementParent ?: return null
        val saved = withContext(Dispatchers.IO) {
            saveCandidateRow(candidate, parentItem, historyVisibility = "lineage_only")
        }
        updateCandidate(candidate.id) {
            it.copy(savedHistoryId = saved.id, savedNodeId = saved.lineageNodeId)
        }
        return saved.lineageNodeId
    }

    /**
     * The parent a save should really name.
     *
     * When the work on screen is an unsaved candidate, the next drawing comes
     * from *it*, not from the work it was refined out of; the declaration built
     * from `selectedHistory` names the grandparent, so the node is materialised
     * and swapped in here. A detached lineage keeps its empty declaration: the
     * author asked for a new root.
     */
    private suspend fun withPreviewParent(current: InkuUiState, declaration: LineageDeclaration): LineageDeclaration {
        if (current.refinementPreviewId == null) return declaration
        // Only from the work the candidate was refined out of, while its
        // refinement is still open. The mark outlives a move to another tab, and
        // without this a drawing from a different work hung off this candidate.
        if (!current.refinementOpen) return declaration
        val refinedFrom = current.refinementParent?.lineageNodeId ?: return declaration
        if (declaration.parentNodeId != refinedFrom) return declaration
        if (declaration.parentNodeId.isNullOrEmpty()) return declaration
        val nodeId = materializePreviewNode(current) ?: return declaration
        return declaration.copy(parentNodeId = nodeId)
    }

    fun acceptModelLicense() {
        acceptModelLicense(localState.value.selectedModelId)
    }

    fun acceptModelLicense(modelId: String) {
        guardedScope.launch {
            runCatching {
                repository.acceptModelLicense(modelId)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().licenseUpdateFailed))
            }
        }
    }

    fun refreshModelCatalog() {
        guardedScope.launch {
            runCatching {
                repository.ensureDefaultModelAssets()
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().modelCatalogRefreshed)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().modelListFetchFailed))
            }
        }
    }

    fun fetchProviderModels(providerId: String) {
        if (localState.value.providerModelFetchStates[providerId]?.loading == true) return
        fun setFetchState(next: ProviderModelFetchState) {
            val current = localState.value
            localState.value = current.copy(
                providerModelFetchStates = current.providerModelFetchStates + (providerId to next),
            )
        }
        setFetchState(ProviderModelFetchState(strings().modelListFetching(providerId), loading = true))
        guardedScope.launch {
            runCatching {
                repository.fetchProviderModels(providerId)
            }.onSuccess { models ->
                val gemma31b = models.firstOrNull { it.equals("google/gemma-4-31b-it", ignoreCase = true) }
                val suffix = if (providerId == "nvidia" && gemma31b != null) strings().modelListNvidiaSuffix else ""
                setFetchState(ProviderModelFetchState(strings().modelListFetched(models.size, suffix)))
            }.onFailure { error ->
                val message = if (error is ModelProviderHttpException && error.statusCode in setOf(401, 403)) {
                    strings().modelListAccessDenied(error.statusCode)
                } else {
                    messageFor(error, strings(), strings().modelListFetchFailed)
                }
                setFetchState(ProviderModelFetchState(message, failed = true))
            }
        }
    }

    fun saveProviderSetting(
        providerId: String,
        displayName: String,
        kind: String,
        baseUrl: String,
        apiKey: String,
        publishedModelsText: String,
        // Told whether the save went through: null when it did, otherwise the
        // reason, so the screen that asked can stay open and say why.
        onResult: (String?) -> Unit,
    ) {
        guardedScope.launch {
            runCatching {
                repository.saveProviderSetting(
                    providerId = providerId,
                    displayName = displayName,
                    kind = kind,
                    baseUrl = baseUrl,
                    apiKey = apiKey,
                    publishedModels = publishedModelsText.lines().map { it.trim() }.filter { it.isNotBlank() },
                )
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().modelSettingsSaved)
                onResult(null)
            }.onFailure { error ->
                val message = messageFor(error, strings(), strings().modelSettingsSaveFailed)
                localState.value = localState.value.copy(message = message)
                onResult(message)
            }
        }
    }

    fun clearProviderApiKey(providerId: String) {
        guardedScope.launch {
            runCatching {
                repository.clearProviderApiKey(providerId)
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().apiKeyDeleted)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().apiKeyDeleteFailed))
            }
        }
    }

    fun deleteProvider(providerId: String) {
        guardedScope.launch {
            runCatching {
                repository.deleteProvider(providerId)
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().serviceDeleted)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().serviceDeleteFailed))
            }
        }
    }

    fun downloadDefaultModel() {
        downloadModel(state.value.selectedModelId, force = false)
    }

    fun downloadModel(modelId: String, force: Boolean = false) {
        val current = state.value
        val selectedModel = current.modelAssets.firstOrNull { it.modelId == modelId }
        if (selectedModel?.licenseAcceptedAt == null) {
            localState.value = localState.value.copy(message = strings().modelLicenseFirst(selectedModel?.displayName ?: "Gemma"))
            return
        }
        if (modelDownloadInFlight(modelDownloadJob)) {
            localState.value = localState.value.copy(message = strings().modelDownloadAlreadyRunning)
            return
        }
        modelDownloadJob = guardedScope.launch {
            localState.value = localState.value.copy(
                activeModelDownloadId = modelId,
                message = if (force) strings().modelRedownloadStarting else strings().modelDownloadStarting,
            )
            runCatching {
                repository.markModelDownloadQueued(modelId)
                repository.downloadModel(modelId, force = force)
            }.onSuccess {
                localState.value = localState.value.copy(
                    activeModelDownloadId = null,
                    message = if (force) strings().modelRedownloadFinished else strings().modelDownloadFinished,
                )
                warmupLiteRtModels(modelId)
            }.onFailure { error ->
                if (error is CancellationException) {
                    withContext(NonCancellable) {
                        repository.markModelDownloadCancelled(modelId)
                        localState.value = localState.value.copy(activeModelDownloadId = null, message = strings().modelDownloadCancelled)
                    }
                } else {
                    repository.markModelDownloadFailed(modelId, "failed")
                    localState.value = localState.value.copy(activeModelDownloadId = null, message = messageFor(error, strings(), strings().modelDownloadFailed))
                }
            }
        }
    }

    fun redownloadModel(modelId: String) {
        downloadModel(modelId, force = true)
    }

    fun cancelModelDownload() {
        modelDownloadJob?.cancel()
    }

    fun toggleStar(item: HistoryItemEntity) {
        guardedScope.launch {
            val nextStarred = !item.starred
            repository.setStarred(item.id, nextStarred)
            if (localState.value.selectedHistory?.id == item.id) {
                localState.value = localState.value.copy(selectedHistory = item.copy(starred = nextStarred))
            }
            if (localState.value.presentationHistory?.id == item.id) {
                localState.value = localState.value.copy(presentationHistory = item.copy(starred = nextStarred))
            }
            if (localState.value.tab == AppTab.Lineage) refreshLineage()
        }
    }

    fun toggleStar(item: HistoryListItem) {
        guardedScope.launch {
            repository.setStarred(item.id, !item.starred)
        }
    }

    fun setCanvas3d(on: Boolean) {
        localState.value = localState.value.copy(canvas3d = on)
    }

    fun openHome() {
        repository.chatGptPlan.cancelAuthorization()
        val current = localState.value
        if (current.tab != AppTab.History) presentationNavigationSerial++
        localState.value = current.copy(
            tab = AppTab.History,
            canvasPresentationMode = false,
            presentationHistory = null,
            presentationSequence = emptyList(),
            historyTrashView = false,
            historySelectionMode = false,
            historySelectedIds = emptySet(),
            workContextId = null,
            settingsPane = SettingsPane.Home,
            // The library is the root; the map does not wait there to come back
            // over the next work's lineage.
            lineageOverviewOpen = false,
        )
    }

    fun setHistoryStarredOnly(starredOnly: Boolean) {
        localState.value = localState.value.copy(historyStarredOnly = starredOnly)
    }

    fun setHistoryDisplayMode(mode: HistoryDisplayMode) {
        localState.value = localState.value.copy(historyDisplayMode = mode)
    }

    fun setHistorySortOrder(order: HistorySortOrder) {
        localState.value = localState.value.copy(historySortOrder = order)
    }

    fun setHistorySelectionMode(enabled: Boolean) {
        localState.value = localState.value.copy(
            historySelectionMode = enabled,
            historySelectedIds = if (enabled) localState.value.historySelectedIds else emptySet(),
        )
    }

    fun toggleHistorySelection(id: String) {
        val current = localState.value.historySelectedIds
        val updated = if (id in current) current - id else current + id
        localState.value = localState.value.copy(historySelectedIds = updated)
    }

    fun selectAllHistory(ids: List<String>) {
        localState.value = localState.value.copy(historySelectedIds = ids.toSet())
    }

    fun clearHistorySelection() {
        localState.value = localState.value.copy(historySelectedIds = emptySet())
    }

    fun trashHistoryItems(ids: Set<String>) {
        if (ids.isEmpty() || state.value.isRunning) return
        guardedScope.launch {
            ids.forEach { id ->
                repository.trash(id)
                afterTrashFlagChanged(id, trashed = true, notice = strings().workTrashed)
            }
            localState.value = localState.value.copy(
                historySelectionMode = false,
                historySelectedIds = emptySet(),
            )
        }
    }

    fun restoreHistoryItems(ids: Set<String>) {
        if (ids.isEmpty() || state.value.isRunning) return
        guardedScope.launch {
            ids.forEach { id ->
                repository.restore(id)
                afterTrashFlagChanged(id, trashed = false, notice = strings().workRestored)
            }
            localState.value = localState.value.copy(
                historySelectionMode = false,
                historySelectedIds = emptySet(),
            )
        }
    }

    fun deleteHistoryItemsPermanently(ids: Set<String>) {
        if (ids.isEmpty() || state.value.isRunning) return
        guardedScope.launch {
            ids.forEach { id ->
                if (!repository.deleteHistoryPermanently(id, requireTrashed = true)) return@forEach
                val current = localState.value
                if (current.selectedHistory?.id == id || current.pendingDescriptionParent?.id == id) {
                    localState.value = current.withOwnWild().copy(
                        selectedHistory = null,
                        pendingDescriptionParent = null,
                        lineageDetached = true,
                        lineageGraph = null,
                        pipelineView = null,
                        historyAuthority = null,
                        historyDescriptionLocked = null,
                        workNotice = strings().workDeleted,
                    )
                } else {
                    localState.value = current.copy(workNotice = strings().workDeleted)
                }
            }
            localState.value = localState.value.copy(
                historySelectionMode = false,
                historySelectedIds = emptySet(),
            )
        }
    }

    fun refreshHistory() {
        guardedScope.launch {
            withContext(Dispatchers.IO) { repository.backfillMissingThumbnails() }
        }
    }

    fun openWorkActionsById(id: String) {
        if (state.value.isRunning) return
        guardedScope.launch {
            val entity = repository.getHistoryById(id) ?: return@launch
            if (!entity.trashed) {
                localState.value = localState.value.copy(workActionsTarget = entity)
            }
        }
    }

    fun setHistoryTrashView(on: Boolean) {
        localState.value = localState.value.copy(
            historyTrashView = on,
            historySelectionMode = false,
            historySelectedIds = emptySet(),
        )
    }

    fun clearWorkNotice() {
        localState.value = localState.value.copy(workNotice = null)
    }

    /**
     * Moves a work to the trash: web's `/api/history/trash`, the server's
     * `HistoryTrashStateWriter.trash_items`. Only the flag moves -- the
     * lineage keeps the node, and the work can be brought back. A work on
     * screen stays there marked as in the trash, as web keeps its current
     * item with `trashed: true`, and the lineage is read again so its card
     * says so.
     */
    fun trashWork(item: HistoryItemEntity) {
        guardedScope.launch {
            repository.trash(item.id)
            afterTrashFlagChanged(item.id, trashed = true, notice = strings().workTrashed)
        }
    }

    fun restoreWork(id: String) {
        guardedScope.launch {
            repository.restore(id)
            afterTrashFlagChanged(id, trashed = false, notice = strings().workRestored)
        }
    }

    /**
     * Deletes a work in the trash for good: web's `/api/history/permanent-delete`
     * from its trash view, which the server limits to rows already in the
     * trash (`require_trashed`). A work that is not in the trash is left alone.
     * The lineage keeps a tombstone in the work's place.
     */
    fun deleteWorkForGood(id: String) {
        guardedScope.launch {
            if (!repository.deleteHistoryPermanently(id, requireTrashed = true)) return@launch
            val current = localState.value
            localState.value = if (current.selectedHistory?.id == id || current.pendingDescriptionParent?.id == id) {
                current.withOwnWild().copy(
                    selectedHistory = null,
                    pendingDescriptionParent = null,
                    lineageDetached = true,
                    lineageGraph = null,
                    pipelineView = null,
                    historyAuthority = null,
                    historyDescriptionLocked = null,
                    workNotice = strings().workDeleted,
                )
            } else {
                current.copy(workNotice = strings().workDeleted)
            }
        }
    }

    private fun afterTrashFlagChanged(id: String, trashed: Boolean, notice: String) {
        val current = localState.value
        localState.value = current.copy(
            selectedHistory = current.selectedHistory?.let { if (it.id == id) it.copy(trashed = trashed) else it },
            pendingDescriptionParent = current.pendingDescriptionParent?.let { if (it.id == id) it.copy(trashed = trashed) else it },
            // The full screen draws this row, and its menu reads the flag.
            presentationHistory = current.presentationHistory?.let { if (it.id == id) it.copy(trashed = trashed) else it },
            workNotice = notice,
        )
        if (current.tab == AppTab.Lineage) refreshLineage()
    }

    private fun validateSelectedModels(state: InkuUiState): String? =
        validateModelsForRun(state)

    private fun validateModelsForRun(state: InkuUiState): String? {
        val models = listOf(
            strings().modelInstructionsStage to state.selectedModelId,
            strings().modelCompletionStage to state.selectedStage2ModelId,
        ).distinctBy { it.second }

        return models
            .firstNotNullOfOrNull { (stage, modelId) ->
                if (!modelId.startsWith("local-litert-lm:")) return@firstNotNullOfOrNull null
                val asset = state.modelAssets.firstOrNull { it.modelId == modelId }
                    ?: return@firstNotNullOfOrNull strings().modelLocalInfoMissing(stage, modelId)
                if (asset.downloadState != "ready") {
                    strings().modelNotDownloadedYet(stage, asset.displayName, asset.downloadState)
                } else {
                    null
                }
            }
    }

    private suspend fun restorePersistedSettings() {
        val settings = repository.getSettingsMap()
        // `autonomous_refinement_settings` (AI refinement and 取り合わせ, removed
        // 2026-11-13) stays in the table unread.
        val bundledPluginsEnabled = repository.isBundledPluginPackageEnabled()
        val modelSelection = settings["model_selection"]?.let { raw ->
            val old = JSONObject(raw)
            val migrated = app.inku.mobile.llm.migratePlanOnlySelection(old, repository.providerSettings().first(),
                repository.chatGptPlan.state.value.publishedModels)
            if (migrated.toString() != old.toString()) JSONObject(repository.migratePlanSelection(raw, migrated.toString())) else old
        }
        // Read after the lookup suspended, not before. Startup runs while the
        // screen is already live: a description typed, a work picked from
        // history, a canvas ratio chosen -- all of it lands in the state while
        // this is waiting on the database, and writing back a copy taken before
        // the wait undoes it without a trace. `lineageDetached` is the newest
        // thing that would be undone, and undoing it is not a cosmetic slip:
        // the pick it erases is what decides whether the next save has a parent.
        val current = localState.value
        val catalog = settings["color_catalog"]?.let { JSONObject(it).optString("value", current.selectedCatalogId) } ?: current.selectedCatalogId
        val canvas = settings["canvas_aspect"]?.let { JSONObject(it).optString("value", current.selectedCanvasAspect) } ?: current.selectedCanvasAspect
        val legacyPixel9Paper = canvas == CanvasAspects.LEGACY_PIXEL9_LANDSCAPE_SAFE_ID
        val displaySafeMargins = settings[SETTING_KEY_DISPLAY_SAFE_MARGINS]
            ?.let { JSONObject(it).optBoolean("enabled", current.displaySafeMarginsEnabled) }
            ?: if (legacyPixel9Paper) true else current.displaySafeMarginsEnabled
        val showTooltips = settings[SETTING_KEY_SHOW_TOOLTIPS]?.let(::parseShowTooltips) ?: current.showTooltips
        val developerMode = settings[SETTING_KEY_DEVELOPER_MODE]
            ?.let { runCatching { JSONObject(it).optBoolean("enabled", false) }.getOrDefault(false) } ?: false
        val imageProvenanceOptions = settings[SETTING_KEY_IMAGE_PROVENANCE]?.let(ImageProvenanceOptions::fromJson)
            ?: current.imageProvenanceOptions
        val pngAlpha = settings["png_alpha_white"]?.let { JSONObject(it).optBoolean("enabled", current.pngAlphaWhite) } ?: current.pngAlphaWhite
        val watermark = WatermarkSettings.fromJson(settings["watermark_settings"])
        val tokenDetail = settings[SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL]
            ?.let { JSONObject(it).optBoolean("enabled", current.generationInfoTokenDetail) } ?: current.generationInfoTokenDetail
        val maxSvgMiB = app.inku.mobile.render.SvgOutputLimit.storedMiB(settings[app.inku.mobile.render.SvgOutputLimit.SETTING_KEY])
        val renderWild = settings[SETTING_KEY_RENDER_WILD]?.let { JSONObject(it).optBoolean("enabled", current.renderWild) } ?: current.renderWild
        val uiMode = settings["ui_mode"]?.let { JSONObject(it).optString("value", current.uiMode) } ?: current.uiMode
        // A stored code that is not one of the two falls back to Japanese
        // rather than being rejected -- the same thing the server does with an
        // unrecognised `ui_lang` (`api_core/common.py:68-70`).
        val uiLanguage = settings[SETTING_KEY_UI_LANGUAGE]
            ?.let { UiLanguage.fromCode(JSONObject(it).optString("value")) }
            ?: current.uiLanguage
        val uiTextScale = settings[SETTING_KEY_UI_TEXT_SCALE]
            ?.let { normalizeUiTextScale(JSONObject(it).optDouble("value", 1.0).toFloat()) }
            ?: current.uiTextScale
        val uiTheme = settings[SETTING_KEY_UI_THEME]
            ?.let { ThemePreference.fromStorage(JSONObject(it).optString("value")) }
            ?: current.uiTheme
        val captionVisible = settings[SETTING_KEY_CAPTION_VISIBLE]
            ?.let { JSONObject(it).optBoolean("enabled", current.captionVisible) }
            ?: current.captionVisible
        val captionVertical = settings[SETTING_KEY_CAPTION_VERTICAL]
            ?.let { JSONObject(it).optBoolean("enabled", current.captionVertical) }
            ?: current.captionVertical
        val captionPosition = settings[SETTING_KEY_CAPTION_POSITION]
            ?.let { CaptionPosition.fromStorage(JSONObject(it).optString("value")) }
            ?: current.captionPosition
        val drawMotionEnabled = settings[SETTING_KEY_DRAW_MOTION_ENABLED]
            ?.let { JSONObject(it).optBoolean("enabled", current.drawMotionEnabled) }
            ?: current.drawMotionEnabled
        val clipboardImageHeight = settings[SETTING_KEY_CLIPBOARD_IMAGE_HEIGHT]
            ?.let { if (JSONObject(it).optInt("value", 1080) >= 2160) 2160 else 1080 }
            ?: current.clipboardImageHeight
        val historyDescriptionOrder = app.inku.mobile.ui.home.descriptionOrderFromSetting(settings[SETTING_KEY_HISTORY_DESCRIPTION_ORDER])
            ?: current.historyDescriptionOrder
        val lastBackupAt = settings[SETTING_KEY_LAST_BACKUP_AT]
            ?.let { JSONObject(it).optLong("value", 0L).takeIf { ts -> ts > 0L } }
            ?: current.lastBackupAt
        val drawDefaults = DrawDefaultsState.fromJson(settings[SETTING_KEY_DRAW_DEFAULTS])
        val imageUploadNoticeAcknowledged = settings[SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK]
            ?.let { runCatching { JSONObject(it).optBoolean("acknowledged", false) }.getOrDefault(false) }
            ?: current.imageUploadNoticeAcknowledged
        val mascotKind = settings[SETTING_KEY_MASCOT_KIND]?.let { JSONObject(it).optString("value", current.mascotKind) } ?: current.mascotKind
        val demoSeed = settings["demo_seed_phrase"]?.let { JSONObject(it).optString("value", current.demoSeed) } ?: current.demoSeed
        val demoInterval = settings["demo_interval_seconds"]?.let { JSONObject(it).optInt("value", current.demoIntervalSeconds) } ?: current.demoIntervalSeconds
        val batchHistory = settings["batch_prompt_history"]?.let { normalizeBatchHistory(JSONObject(it).optJSONArray("items") ?: JSONArray()) } ?: current.batchPromptHistory
        val refinementElement = settings[SETTING_KEY_REFINEMENT_ELEMENT]
            ?.let { RefinementElement.byId(JSONObject(it).optString("value")) }
            ?: current.refinementElement
        val restoredStage1Model = modelSelection?.optString("stage1_model")?.takeIf { it.isNotBlank() }
        val restoredStage2Model = modelSelection?.optString("stage2_model")?.takeIf { it.isNotBlank() }
        val restoredUnifiedModel = (restoredStage1Model ?: restoredStage2Model)
            ?.let(DefaultModelDownloads::offeredOrStandard)
            ?: current.selectedModelId
        // A work picked while this was reading -- the latest one at start-up,
        // or the reader's own pick -- has already set the catalog and canvas it
        // was drawn with. The saved values are for a start with no work on
        // screen; laid over a pick, they made the result depend on which of the
        // two reads finished last.
        val picked = current.selectedHistory != null
        localState.value = current.copy(
            selectedCatalogId = if (picked) current.selectedCatalogId else CatalogSelection.normalizedSelectionId(catalog),
            selectedCanvasAspect = if (picked) current.selectedCanvasAspect else CanvasAspects.newSelectionOrDefault(canvas),
            displaySafeMarginsEnabled = displaySafeMargins,
            showTooltips = showTooltips,
            developerMode = developerMode,
            imageProvenanceOptions = imageProvenanceOptions,
            pngAlphaWhite = pngAlpha,
            watermarkSettings = watermark,
            shareCardSettings = ShareCardSettings.fromJson(settings[SETTING_KEY_SHARE_CARD]),
            generationInfoTokenDetail = tokenDetail,
            maxSvgMiB = maxSvgMiB,
            renderWild = renderWild,
            bundledPluginsEnabled = bundledPluginsEnabled,
            uiMode = uiMode,
            uiLanguage = uiLanguage,
            uiTextScale = uiTextScale,
            uiTheme = uiTheme,
            captionVisible = captionVisible,
            captionVertical = captionVertical,
            captionPosition = captionPosition,
            drawMotionEnabled = drawMotionEnabled,
            clipboardImageHeight = clipboardImageHeight,
            lastBackupAt = lastBackupAt,
            historyDescriptionOrder = historyDescriptionOrder,
            drawDefaults = drawDefaults,
            imageUploadNoticeAcknowledged = imageUploadNoticeAcknowledged,
            imageTabCanvasAspect = drawDefaults.image.canvasAspect,
            imageTabCatalogId = drawDefaults.image.catalogId,
            imageTabModelId = drawDefaults.image.modelId,
            mascotKind = mascotKind,
            demoSeed = demoSeed,
            demoIntervalSeconds = demoInterval.coerceIn(1, 999),
            batchPromptHistory = batchHistory,
            batchRetryLimit = settings["batch_retry_limit"]?.let { JSONObject(it).optInt("value", 0).coerceIn(0, 5) } ?: 0,
            refinementElement = refinementElement,
            modelPurposes = parseModelPurposes(settings[SETTING_KEY_MODEL_PURPOSES]),
            selectedModelId = restoredUnifiedModel,
            selectedStage2ModelId = restoredUnifiedModel,
        )
        if (legacyPixel9Paper) {
            repository.saveSetting(
                "canvas_aspect",
                JSONObject().put("value", CanvasAspects.DEFAULT_ID).toString(),
            )
            if (SETTING_KEY_DISPLAY_SAFE_MARGINS !in settings) {
                repository.saveSetting(
                    SETTING_KEY_DISPLAY_SAFE_MARGINS,
                    JSONObject().put("enabled", true).toString(),
                )
            }
        }
        warmupLiteRtModels(restoredUnifiedModel)
    }

    private fun warmupLiteRtModels(vararg modelIds: String) {
        val targets = modelIds.distinct().filter { it.startsWith("local-litert-lm:") }
        if (targets.isEmpty()) return
        litertWarmupJob?.cancel()
        litertWarmupJob = guardedScope.launch(Dispatchers.IO) {
            targets.forEach { modelId ->
                runCatching {
                    repository.warmupLocalModelIfReady(modelId)
                }
            }
        }
    }

    /**
     * The pack for the language the reader has chosen, read when a message is built.
     *
     * The ViewModel sits above the composition and cannot read `LocalStrings`.
     * Reading the state each time rather than holding a pack is what makes a
     * message written after the switch come out in the new language.
     */
    private fun strings(): InkuStrings = stringsFor(localState.value.uiLanguage)

    /**
     * The purposes ticked in a connection's model picker (Server's
     * `model_purposes`). They replace that connection's earlier ticks; a model
     * with neither ticked is not published, so it is not kept here.
     */
    fun saveModelPurposes(providerId: String, purposes: Map<String, List<String>>) {
        val kept = purposes.filterValues { it.isNotEmpty() }
        val next = localState.value.modelPurposes - providerId + (providerId to kept)
        localState.value = localState.value.copy(modelPurposes = next)
        val json = JSONObject()
        next.forEach { (provider, models) ->
            json.put(provider, JSONObject().apply { models.forEach { (model, list) -> put(model, JSONArray(list)) } })
        }
        persistSetting(SETTING_KEY_MODEL_PURPOSES, json.toString())
    }

    private fun persistSetting(key: String, valueJson: String) {
        guardedScope.launch {
            repository.saveSetting(key, valueJson)
        }
    }

    private fun modelStatusText(asset: ModelAssetEntity): String {
        val progress = if (asset.bytesTotal != null && asset.bytesTotal > 0L) {
            val percent = (asset.bytesDownloaded * 100.0 / asset.bytesTotal).coerceIn(0.0, 100.0)
            " ${"%.1f".format(percent)}% (${formatBytes(asset.bytesDownloaded)} / ${formatBytes(asset.bytesTotal)})"
        } else if (asset.bytesDownloaded > 0L) {
            " ${formatBytes(asset.bytesDownloaded)}"
        } else {
            ""
        }
        return "${asset.displayName}: ${asset.downloadState}$progress"
    }

    private fun formatBytes(bytes: Long): String {
        val gb = 1024.0 * 1024.0 * 1024.0
        val mb = 1024.0 * 1024.0
        return if (bytes >= gb) {
            "%.2f GB".format(bytes / gb)
        } else {
            "%.1f MB".format(bytes / mb)
        }
    }
}

internal fun modelDownloadInFlight(job: Job?): Boolean = job != null && !job.isCompleted
