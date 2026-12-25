package app.inku.mobile.data

import app.inku.mobile.data.db.deletePermanently
import app.inku.mobile.data.db.emptyEdgeMetadataTouching
import app.inku.mobile.data.db.insert
import app.inku.mobile.ui.export.PngExportSize
import app.inku.mobile.ui.sourceTextOf
import app.inku.mobile.ui.trimDescription
import app.inku.mobile.ui.i18n.inkuError
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.database.sqlite.SQLiteConstraintException
import androidx.room.withTransaction
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.db.AppSettingEntity
import app.inku.mobile.data.db.ExportTemplateEntity
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.data.db.ManagedHistoryLinkInput
import app.inku.mobile.data.db.ManagedHistoryRead
import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.PluginSettingEntity
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.db.RoomSharedPipelineStore
import app.inku.mobile.data.db.SavedContextStorage
import app.inku.mobile.data.lineage.DescriptionLock
import app.inku.mobile.data.lineage.LineageDeclaration
import app.inku.mobile.data.lineage.LineageGraph
import app.inku.mobile.data.lineage.LineageGraphResult
import app.inku.mobile.data.lineage.LineageGenerations
import app.inku.mobile.data.lineage.WorkLineageGenerations
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.data.model.WorkColorSnapshot
import app.inku.mobile.data.model.workColorSnapshot
import app.inku.mobile.data.model.CompatibilityConstants
import app.inku.mobile.data.model.CameraInputProvenance
import app.inku.mobile.data.model.mergeInputProvenance
import app.inku.mobile.data.refinement.PaintSeeds
import app.inku.mobile.data.refinement.RefinementParent
import app.inku.mobile.data.refinement.RefinementElement
import app.inku.mobile.data.refinement.RefinementPlan
import app.inku.mobile.data.refinement.RefinementPlanner
import app.inku.mobile.data.refinement.RefinementRoute
import app.inku.mobile.data.refinement.ColorArrangementPage
import app.inku.mobile.data.refinement.GroundVariantPlan
import app.inku.mobile.data.refinement.GroundVariants
import app.inku.mobile.data.refinement.ReplayComparison
import app.inku.mobile.data.refinement.SavedColorArrangements
import app.inku.mobile.data.refinement.SavedVariantRefused
import app.inku.mobile.data.refinement.SentPrompts
import app.inku.mobile.data.refinement.SeriesColorOption
import app.inku.mobile.data.refinement.SeriesColors
import app.inku.mobile.data.refinement.SeriesEdge
import app.inku.mobile.data.refinement.SeriesHistory
import app.inku.mobile.data.refinement.SeriesLook
import app.inku.mobile.data.refinement.SeriesOptions
import app.inku.mobile.data.refinement.SeriesReading
import app.inku.mobile.data.refinement.ToolChangeOption
import app.inku.mobile.data.refinement.ToolChangePlanner
import app.inku.mobile.data.refinement.sentPromptsFromHistoryRecord
import app.inku.mobile.data.refinement.DESCRIPTION_EDIT_KIND
import app.inku.mobile.data.refinement.seriesCompositionEdge
import app.inku.mobile.data.refinement.seriesReadingPlan
import app.inku.mobile.data.refinement.seriesReadingRequest
import app.inku.mobile.data.refinement.seriesWordsRequest
import app.inku.mobile.data.refinement.settings
import app.inku.mobile.llm.DefaultModelDownloads
import app.inku.mobile.llm.CameraDescriptionRequest
import app.inku.mobile.llm.CameraDescriptionResult
import app.inku.mobile.llm.CameraDescriptionWriter
import app.inku.mobile.llm.RemoteVisionAnalyzer
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.llm.LocalLiteRtLmProvider
import app.inku.mobile.llm.LocalModelDownloader
import app.inku.mobile.llm.ModelDownloadSpec
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.DemoInstructionWriter
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.llm.VisionAnalysisResult
import app.inku.mobile.llm.deleteWithdrawnModelFiles
import app.inku.mobile.llm.ProviderUrlValidator
import app.inku.mobile.llm.RoutingModelProvider
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.GrabDraft
import app.inku.mobile.pipeline.GrabFound
import app.inku.mobile.pipeline.GrabLayers
import app.inku.mobile.pipeline.GrabMove
import app.inku.mobile.pipeline.GrabRefused
import app.inku.mobile.pipeline.GrabScene
import app.inku.mobile.pipeline.GrabShifted
import app.inku.mobile.pipeline.GrabTo
import app.inku.mobile.pipeline.BUNDLED_PLUGIN_PACKAGE
import app.inku.mobile.pipeline.ImportedPluginDefinition
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PipelineHostException
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.pipeline.SharedPipelineHost
import app.inku.mobile.pipeline.ComposeFromDdlProgress
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PreparedImageDdlInput
import app.inku.mobile.pipeline.drawingModelOf
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.InterpretResult
import app.inku.mobile.pipeline.PipelineCommitStore
import app.inku.mobile.pipeline.PipelineExecutionStore
import app.inku.mobile.pipeline.SketchInput
import app.inku.mobile.pipeline.ProviderAttempt
import app.inku.mobile.render.RustArtworkRasterizer
import app.inku.mobile.render.SvgOutputLimit
import java.io.File
import java.io.FileOutputStream
import java.math.BigInteger
import java.security.MessageDigest
import java.util.UUID
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.job
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

class InkuRepository(
    private val context: Context,
    private val database: InkuDatabase,
    // Injectable so a test can run the real drawing paths without reaching a
    // language model, the way the server's acceptance replaces `_ask_model`
    // and leaves the rest of the paint alone. `null` keeps the router built
    // from the database, which is what the app always uses.
    modelProviderOverride: ModelProvider? = null,
    // Injectable so a test can hand out a node id it already knows. Real ids
    // are uuid4, and a test that cannot name one in advance cannot make the
    // edge insert collide, which is the only way to observe whether the node
    // and the edge are really one transaction. Kept last so that the callers
    // passing it as a trailing lambda keep working.
    private val newLineageId: () -> String = { java.util.UUID.randomUUID().toString() },
) {
    private val thumbnailVersionSuffix = "-fit512.webp"
    private val artworkRasterizer by lazy(LazyThreadSafetyMode.SYNCHRONIZED) {
        RustArtworkRasterizer()
    }
    private val providerModelCandidatePrefix = "provider_model_candidates:"
    private val modelObservationPrefix = "model_catalog_observations:"
    private val providerKeyGuard = ProviderSettingsKeyGuard()
    val modelCatalog: ModelCatalog by lazy { ModelCatalog.load(context) }
    private val localLiteRtProvider = LocalLiteRtLmProvider(context.applicationContext, database.modelAssetDao())
    val chatGptPlan: app.inku.mobile.llm.ChatGptPlanManager
        get() = (context.applicationContext as app.inku.mobile.InkuApplication).chatGptPlan
    private val modelRouter = RoutingModelProvider(
        database = database,
        localProvider = localLiteRtProvider,
        chatGptPlan = { chatGptPlan },
    )
    // Every model call in this class goes through this one, so an override
    // reaches Stage 1, Stage 2 and the demo prompt alike.
    private val activeModelProvider: ModelProvider = modelProviderOverride ?: modelRouter
    private val sharedPipelineStore = RoomSharedPipelineStore(database)
    /** When this repository (the process's) was made; see [pruneSettledExecutions]. */
    private val processStartedAt = System.currentTimeMillis()
    private val providerAttemptState = MutableStateFlow<ProviderAttempt?>(null)
    private val runProgressState = MutableStateFlow<app.inku.mobile.pipeline.RunProgress?>(null)
    val runProgress: StateFlow<app.inku.mobile.pipeline.RunProgress?> = runProgressState.asStateFlow()

    /**
     * The model call the running drawing waits on, for the running row (the
     * Server review's W4). A run clears only its own attempt, so the end of one
     * run cannot blank another's.
     */
    val providerAttempt: StateFlow<ProviderAttempt?> = providerAttemptState.asStateFlow()

    private val drawingMaterialState = MutableStateFlow<app.inku.mobile.pipeline.DrawingMaterial?>(null)
    /** What the latest run has read and written; it stays after the run ends. */
    val drawingMaterial: StateFlow<app.inku.mobile.pipeline.DrawingMaterial?> = drawingMaterialState.asStateFlow()

    private val pipeline by lazy {
        AndroidWorkPipeline(
            binding = NativePipelineBridge,
            modelProvider = activeModelProvider,
            commitStore = sharedPipelineStore,
            executionStore = sharedPipelineStore,
            readHistory = { id -> sharedPipelineStore.readHistory(AndroidWorkPipeline.OWNER_ID, id) },
            plugins = { pluginInstallation() },
            readSvgLimitBytes = { SvgOutputLimit.storedMiB(getSetting(SvgOutputLimit.SETTING_KEY)) * SvgOutputLimit.BYTES_PER_MIB },
            pinModelSession = { models ->
                if (modelProviderOverride == null) {
                    // A DDL with no holes can render without credentials. The provider
                    // checks this fixed reference if the run actually needs a model,
                    // including an unqualified model routed to the stage's plan provider.
                    models.copy(chatGptSession = chatGptPlan.state.value.activeSession)
                } else models
            },
            onProviderAttempt = { executionId, attempt ->
                providerAttemptState.update { current ->
                    attempt ?: current.takeIf { it?.executionId != executionId }
                }
            },
            onRunProgress = { executionId, progress ->
                runProgressState.update { current ->
                    progress ?: current.takeIf { it?.executionId != executionId }
                }
            },
            saveSafePerformance = { result ->
                result.pipelineView?.let { view ->
                    safePerformances[view.executionId] = saveResumedPerformance(result)
                    currentCoroutineContext()[PerformanceSaveObserver]?.onSaved?.invoke()
                }
            },
            onDrawingMaterial = { told -> drawingMaterialState.update { told.after(it) } },
        )
    }
    private val modelDownloader = LocalModelDownloader(context.applicationContext, database.modelAssetDao())
    private val thumbnailScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val originalPhotos = app.inku.mobile.ui.camera.CameraOriginalPhotoStore(context.filesDir)

    /**
     * Every active work, newest first, as summaries.
     *
     * This stopped at the newest 100 with no way to read further, so an older
     * work could not be reached from the gallery, the full-screen stepping or
     * the search, which filters this list. A summary carries no SVG or Score,
     * a few hundred characters each, so the whole list fits in memory.
     */
    fun history(): Flow<List<HistoryListItem>> = database.historyDao().listActiveSummaries(Int.MAX_VALUE, 0)

    /** The trash, all of it, as the same summaries the works screen lists. */
    fun trashedHistory(): Flow<List<HistoryListItem>> = database.historyDao().listTrashedSummaries(Int.MAX_VALUE, 0)

    internal val phoneLibrary: PhoneLibraryStore by lazy { PhoneLibraryStore(database.phoneLibraryDao(), ::descriptionGroupFacts) }

    fun modelAssets(): Flow<List<ModelAssetEntity>> = database.modelAssetDao().observeAll()

    fun providerSettings(): Flow<List<ProviderSettingEntity>> = kotlinx.coroutines.flow.combine(
        database.providerSettingDao().observeAll(), chatGptPlan.state,
    ) { providers, plan ->
        providers.filter { it.providerId != "chatgpt" } + SignInServices.chatGptProviderSetting(plan)
    }

    fun providerModelCandidates(): Flow<Map<String, List<String>>> =
        database.settingsDao().observeLike("$providerModelCandidatePrefix%").map { rows ->
            rows.filter { it.valueJson != "null" }.associate { row ->
                row.key.removePrefix(providerModelCandidatePrefix) to parseModelIds(row.valueJson)
            }
        }

    fun modelCatalogObservations(): Flow<Map<String, ModelCatalogObservation>> =
        database.settingsDao().observeLike("$modelObservationPrefix%").map { rows ->
            rows.associate { it.key.removePrefix(modelObservationPrefix) to ModelCatalogObservation.read(it.valueJson) }
        }

    fun exportTemplates(): Flow<List<ExportTemplateEntity>> = database.exportTemplateDao().observeAll()

    /**
     * Waits for the scheduled thumbnail writes, then tears the scope down.
     *
     * `cancel()` alone only asks; it does not wait. A write already inside
     * `updateThumbnail` keeps running, and a caller that closes the database
     * next takes it out from under the write. That throws on a background
     * coroutine rather than on the caller, so it kills the whole process --
     * which is why the instrumentation runs ended with most of their tests
     * unrecorded rather than with one red test (I-150).
     *
     * Joining before cancelling, rather than `cancelAndJoin`, is deliberate:
     * cancelling first abandons the write, so the thumbnail would never land
     * and there would be no property left to assert. Waiting means that once
     * this returns, the scheduled write is on disk and nothing is holding the
     * database.
     */
    suspend fun close() {
        thumbnailScope.coroutineContext.job.children.toList().joinAll()
        thumbnailScope.cancel()
        localLiteRtProvider.close()
    }

    suspend fun getHistoryById(id: String): HistoryItemEntity? = database.historyDao().getById(id)

    internal suspend fun onpuForWork(id: String): ByteArray {
        val work = getHistoryById(id) ?: throw IllegalStateException("onpu_unavailable")
        val managed = readManagedHistory(AndroidWorkPipeline.OWNER_ID, id)
        if (managed != null && managed.authority != "legacy_unknown" &&
            (managed.warning != null || managed.authority == null || managed.forkContextJson == null)
        ) throw IllegalStateException("linked_history_context_unavailable")
        val context = managed?.forkContextJson?.let(::JSONObject)
        val input = app.inku.mobile.pipeline.onpuInput(work, context)
        val output = NativePipelineBridge.onpuFromWork(input.toString().encodeToByteArray())
        val answer = JSONObject(output.decodeToString())
        if (answer.has("error")) throw IllegalStateException(answer.optString("error"))
        return output
    }

    fun observeHistoryById(id: String): Flow<HistoryItemEntity?> = database.historyDao().observeById(id)

    suspend fun canvasSearchEntries(): List<app.inku.mobile.data.db.CanvasSearchEntry> =
        database.historyDao().canvasSearchEntries()

    fun pipelineCommitStore(): PipelineCommitStore = sharedPipelineStore

    internal suspend fun previewWorkPack(pack: app.inku.mobile.data.workpack.WorkPack): JSONObject =
        app.inku.mobile.data.workpack.WorkPackImport(database).preview(pack)

    internal suspend fun importWorkPack(pack: app.inku.mobile.data.workpack.WorkPack): Int {
        val works = app.inku.mobile.data.workpack.WorkPackImport(database).apply(pack)
        works.forEach { scheduleThumbnailGeneration(it.id, it.displaySvg) }
        return works.size
    }

    internal suspend fun exportWorkPack(id: String): ByteArray =
        app.inku.mobile.data.workpack.WorkPackExport(database).one(id)

    internal suspend fun exportWorkPackMany(ids: Collection<String>): ByteArray =
        app.inku.mobile.data.workpack.WorkPackExport(database).many(ids)

    internal suspend fun historyRootMap(): Map<String, String> =
        database.lineageDao().getHistoryRootPairs().associate { it.historyId to it.rootNodeId }

    /** The description grouping's facts for these works, read in chunks under SQLite's variable limit. */
    internal suspend fun descriptionGroupFacts(ids: Collection<String>): Map<String, app.inku.mobile.data.db.DescriptionGroupFacts> =
        ids.chunked(500).flatMap { database.historyDao().descriptionGroupFacts(it) }.associateBy { it.id }

    /**
     * [compositionRecordOf] for the library's works at once: the works, their
     * lineages and the works on them are read level by level in chunks, never
     * one work at a time (`CompositionRecords.recordsOf`).
     */
    internal suspend fun compositionRecordsOf(ids: Collection<String>): Map<String, app.inku.mobile.pipeline.WorkCompositionRecord> {
        val historyDao = database.historyDao()
        val lineage = database.lineageDao()
        val histories = mutableMapOf<String, app.inku.mobile.data.db.CompositionHistoryFacts>()
        suspend fun readHistories(wanted: Collection<String>) = wanted.filterNot(histories::containsKey).distinct().chunked(500).forEach { chunk ->
            historyDao.compositionHistoryFacts(AndroidWorkPipeline.OWNER_ID, chunk).forEach { histories[it.id] = it }
        }
        readHistories(ids)
        val nodes = mutableMapOf<String, app.inku.mobile.data.db.LineageNodeEntity>()
        val edges = mutableMapOf<String, app.inku.mobile.data.db.LineageEdgeEntity>()
        val visited = mutableSetOf<String>()
        var frontier = ids.mapNotNull { histories[it]?.lineageNodeId }.filter(visited::add)
        while (frontier.isNotEmpty()) {
            frontier.chunked(500).forEach { chunk ->
                lineage.getNodesByIds(chunk).forEach { nodes[it.id] = it }
                // getEdgeByChildId takes the first row; so does putIfAbsent.
                lineage.getEdgesByChildIds(chunk).forEach { edges.putIfAbsent(it.childNodeId, it) }
            }
            frontier = frontier.mapNotNull { edges[it]?.parentNodeId }.filter(visited::add)
        }
        readHistories(nodes.values.mapNotNull { it.historyId })
        val works = ids.mapNotNull(histories::get)
        return app.inku.mobile.pipeline.CompositionRecords.recordsOf(works, histories, nodes, edges, NativePipelineBridge::compositionRules)
    }

    fun pipelineExecutionStore(): PipelineExecutionStore = sharedPipelineStore

    suspend fun pipelineViewFor(item: HistoryItemEntity): PipelineView? {
        val executionId = JSONObject(item.renderMetadataJson).optString("pipeline_execution_id")
        return executionId.takeIf { it.isNotBlank() }?.let { pipeline.view(it) }
    }

    /** Read only the exact execution attached to this history row. */
    suspend fun sentPrompts(historyId: String): SentPrompts {
        val item = getHistoryById(historyId) ?: return SentPrompts.Unavailable
        val metadata = runCatching { JSONObject(item.renderMetadataJson) }.getOrNull()
            ?: return SentPrompts.Unavailable
        val executionId = metadata.optString("pipeline_execution_id").takeIf(String::isNotBlank)
            ?: return SentPrompts.NotRecorded
        return try {
            val history = sharedPipelineStore.readHistory(AndroidWorkPipeline.OWNER_ID, historyId)
                ?: return SentPrompts.Unavailable
            if (history.warning != null || history.variationId == null || history.revision == null ||
                metadata.optString("pipeline_variation_id") != history.variationId ||
                metadata.optString("pipeline_revision") != history.revision
            ) return SentPrompts.Unavailable
            sentPromptsFromHistoryRecord(item.renderMetadataJson, executionId, history.variationId, history.revision)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            SentPrompts.Unavailable
        }
    }

    internal suspend fun placementEditor(source: String, request: PaintRequest) = pipeline.placementEditor(source, request)

    /**
     * The drawing to put back on screen at start, if one was left behind: an
     * execution still running or waiting on the author, or one that completed
     * without its work being saved. One that failed or was cancelled has
     * already said so and is not brought back -- before, a failed run (a
     * refinement candidate among them) came back at every start in place of
     * the newest work. web restores nothing on opening; this exists for an
     * app the system stopped mid-drawing.
     */
    suspend fun restoreActivePipeline(): PipelineView? {
        val execution = database.sharedPipelineDao().latestExecution(AndroidWorkPipeline.OWNER_ID) ?: return null
        val view = pipeline.restore(execution.executionId)
        if (JSONObject(view.hostContextJson).optJSONObject("result_options")?.optBoolean("save_history", true) == false) {
            if (!view.terminal) pipeline.cancel(view.executionId)
            return null
        }
        if (view.phaseReason == "svg_output_too_large") return view
        if (view.phaseTag == "completed") {
            // A work the author deleted for good leaves its link behind: the
            // run was saved once, so it is not brought back (and saving it
            // again would collide with that link).
            val historyId = pipelineHistoryId(view)
            return view.takeIf {
                database.historyDao().getById(historyId) == null &&
                    database.sharedPipelineDao().getAnyHistoryLink(historyId) == null
            }
        }
        return view.takeIf { !it.terminal }
    }

    /** Removes unreachable pre-process drafts leaf-first after restore (one with a fork left is only emptied), then old settled linked runs except the newest. */
    suspend fun pruneSettledExecutions(restoredExecutionId: String? = null): Int {
        val dao = database.sharedPipelineDao()
        var removed = 0
        do {
            var pass = 0
            for (authority in dao.authorities(AndroidWorkPipeline.OWNER_ID)) {
                val result = pipeline.withIdleVariation(authority.variationId, { app.inku.mobile.data.db.DraftDiscardResult.Kept(it) }) {
                    sharedPipelineStore.discardUnlinkedDraft(authority.ownerId, authority.variationId,
                        before = processStartedAt, restoredExecutionId = restoredExecutionId)
                }
                if (result == app.inku.mobile.data.db.DraftDiscardResult.Discarded) { pass++; removed++ }
            }
        } while (pass > 0)
        val ids = dao.executionsNewestFirst(AndroidWorkPipeline.OWNER_ID, processStartedAt)
            .drop(1).filter { it.writtenBefore }.map { it.executionId }
        for (id in ids) {
            val execution = dao.getExecution(AndroidWorkPipeline.OWNER_ID, id) ?: continue
            if (id == restoredExecutionId) continue
            val deleted = pipeline.withIdleVariation(execution.variationId, { false }) {
                if (dao.countLinksExcept(execution.ownerId, execution.variationId, null) == 0) return@withIdleVariation false
                val state = runCatching { sharedPipelineStore.load(execution.ownerId, id) }.getOrNull() ?: return@withIdleVariation false
                if (SharedPipelineHost.storedPhaseTag(state) !in SETTLED_EXECUTION_PHASES) return@withIdleVariation false
                database.withTransaction {
                    val current = dao.getExecution(execution.ownerId, id)
                    if (current == null || current.updatedAt >= processStartedAt || current.sequence != execution.sequence) false
                    else { dao.deleteExecution(execution.ownerId, id); true }
                }
            }
            if (deleted) removed++
        }
        return removed
    }

    suspend fun discardUnlinkedDraft(view: PipelineView): app.inku.mobile.data.db.DraftDiscardResult =
        pipeline.withIdleVariation(view.variationId, { app.inku.mobile.data.db.DraftDiscardResult.Kept(it) }) {
            sharedPipelineStore.discardUnlinkedDraft(AndroidWorkPipeline.OWNER_ID, view.variationId, revision = view.revision)
        }

    // Named after the execution's step, so saving the same completed run again
    // (a restore after the process ended) finds the row saved first.
    private fun pipelineHistoryId(view: PipelineView): String =
        if (view.phaseTag == "completed") {
            java.util.UUID.nameUUIDFromBytes("pipeline:${view.executionId}:${view.sequence}".encodeToByteArray()).toString()
        } else {
            safePerformanceId(view)
        }

    // A drawing saved before its holes were completed, or when its run
    // stopped: one work per revision, as the server keys it, so the
    // same drawing saved again (a failure after it, a restore) is found.
    private fun safePerformanceId(view: PipelineView): String =
        java.util.UUID.nameUUIDFromBytes("pipeline-safe:${view.executionId}:${view.revision}".encodeToByteArray()).toString()

    private val safePerformances = java.util.concurrent.ConcurrentHashMap<String, HistoryItemEntity>()

    /** The work saved from [executionId] before it stopped for the author, if any. */
    fun safePerformance(executionId: String): HistoryItemEntity? = safePerformances[executionId]

    suspend fun declinePipelinePatch(executionId: String, proposalDigest: String): PipelineView =
        pipeline.declinePatch(executionId, proposalDigest)

    suspend fun cancelPipeline(executionId: String): PipelineView = pipeline.cancel(executionId)

    suspend fun pipelineView(executionId: String): PipelineView = pipeline.view(executionId)

    /** The work [view]'s run has saved, also after the app was started again; null for one in the trash. */
    suspend fun savedPerformanceOf(view: PipelineView): HistoryItemEntity? =
        (database.historyDao().getById(pipelineHistoryId(view))
            ?: safePerformance(view.executionId)?.let { database.historyDao().getById(it.id) }
            ?: database.historyDao().getById(safePerformanceId(view)))?.takeUnless { it.trashed }

    /**
     * Ends a run for good, so that [restoreActivePipeline] does not bring it
     * back. A cancel does nothing to a run that has drawn; when its work was
     * not saved, the draft goes instead.
     */
    suspend fun endPipeline(executionId: String): PipelineView {
        val view = pipeline.cancel(executionId)
        if ((view.phaseTag == "completed" && savedPerformanceOf(view) == null) || view.phaseReason == "svg_output_too_large") discardUnlinkedDraft(view)
        return view
    }

    /** What a saved work recorded of its drawing; null for one without records. */
    suspend fun savedDrawingContext(historyId: String): JSONObject? = savedContextOf(historyId)

    /** The [app.inku.mobile.pipeline.lineAnimationRequest] of a saved work; null when it cannot be put together. */
    internal suspend fun savedAssemblyRequest(work: HistoryItemEntity): String? = withContext(Dispatchers.Default) {
        runCatching { readManagedHistory(AndroidWorkPipeline.OWNER_ID, work.id)?.forkContextJson?.let { pipeline.savedAssemblyRequest(work, it) } }.getOrNull()
    }

    suspend fun approvePipelinePatch(
        executionId: String,
        expectedRevision: String,
        proposalDigest: String,
        originalPhoto: File? = null,
    ): HistoryItemEntity =
        saveResumedPerformance(pipeline.approvePatch(executionId, expectedRevision, proposalDigest), originalPhoto)

    suspend fun resumePipeline(executionId: String, originalPhoto: File? = null): HistoryItemEntity =
        saveResumedPerformance(pipeline.resume(executionId), originalPhoto)

    private suspend fun inheritMigration(parentId: String?, metadata: JSONObject) {
        if (parentId == null || metadata.has("migration_placement")) return
        database.historyDao().getById(parentId)?.let { JSONObject(it.renderMetadataJson).optJSONObject("migration_placement") }
            ?.let { metadata.put("migration_placement", it) }
    }

    private suspend fun saveResumedPerformance(result: PaintResult, originalPhoto: File? = null): HistoryItemEntity {
        val metadata = JSONObject(result.renderMetadataJson)
        val parent = metadata.optString("parent_history_id").takeIf { it.isNotBlank() }
            ?.let { database.historyDao().getById(it) }
        val lineage = parent?.lineageNodeId?.let {
            val kind = when (metadata.optString("pipeline_derivation_kind")) {
                "description_fork", "legacy_description_fork" -> "description_edit"
                else -> "ddl_edit"
            }
            LineageDeclaration(parentNodeId = it, derivationKind = kind)
        } ?: LineageDeclaration()
        return saveResult(
            result,
            metadata.getString("catalog_id"),
            metadata.getString("canvas_aspect_id"),
            metadata.optString("stage1_model"),
            metadata.optString("stage2_model"),
            elapsedMs = 0,
            lineage = lineage,
            originalPhoto = originalPhoto,
        )
    }

    suspend fun readManagedHistory(ownerId: String, historyId: String): ManagedHistoryRead? =
        sharedPipelineStore.readHistory(ownerId, historyId)

    /**
     * Whether [item] is held by its DDL rather than by its description: the
     * server's `description_locked` mark, from the same lineage, DDL and
     * variation authority rows (`DescriptionLock`).
     */
    suspend fun isDescriptionLocked(item: HistoryItemEntity): Boolean =
        item.id in DescriptionLock.lockedHistoryIds(descriptionLockStore, listOf(item.id))

    /**
     * The metadata a `layout_change` or `composition_form_change` edge from
     * [parent] records, written by the core's composition rules (action
     * `metadata`), as the Server's `save_composition_form` and the Swift host
     * ask it. [settings] carries what the author chose (`composition_form`,
     * `composition_main_law`, or `derivation_metadata.place`). The parent's
     * answer is its own composition record, as on the Server. A refusal (a
     * description held by its DDL, a missing place) is thrown before drawing.
     */
    suspend fun compositionEdgeMetadata(
        parent: HistoryItemEntity,
        derivationKind: String,
        settings: JSONObject,
    ): Map<String, Any?> {
        val parentNodeId = parent.lineageNodeId ?: throw PipelineHostException("lineage_parent_unavailable")
        val context = readManagedHistory(AndroidWorkPipeline.OWNER_ID, parent.id)?.forkContextJson?.let(::JSONObject)
        val answer = context?.optJSONObject("description_ddl")?.optJSONObject("composition")?.optJSONObject("answer")
        val request = app.inku.mobile.pipeline.CompositionEdgeMetadata.request(
            derivationKind = derivationKind,
            settings = settings,
            parentNodeId = parentNodeId,
            parentAnswer = answer,
            historyFound = !parent.trashed,
            descriptionLocked = isDescriptionLocked(parent),
        )
        return app.inku.mobile.pipeline.CompositionEdgeMetadata.ask(NativePipelineBridge::compositionRules, request)
    }

    private val descriptionLockStore = object : DescriptionLock.Store {
        override suspend fun nodesOfHistories(historyIds: Collection<String>) =
            database.lineageDao().lockNodesOfHistories(historyIds)
        override suspend fun nodesByIds(nodeIds: Collection<String>) =
            database.lineageDao().lockNodesByIds(nodeIds)
        override suspend fun edgesOfChildren(childNodeIds: Collection<String>) =
            database.lineageDao().lockEdgesOfChildren(childNodeIds)
        override suspend fun ddlOfHistories(historyIds: Collection<String>) =
            database.historyDao().lockDdlOfHistories(historyIds)
        override suspend fun historyLinks(historyIds: Collection<String>) =
            database.sharedPipelineDao().lockHistoryLinks(historyIds)
        override suspend fun authorities(variationIds: Collection<String>) =
            database.sharedPipelineDao().lockAuthorities(variationIds)
    }

    /**
     * The saved work as `inku.ddl-export.v2`, with its locked plugin definitions.
     */
    suspend fun ddlExportJson(item: HistoryItemEntity): String {
        val contextBytes = readManagedHistory(AndroidWorkPipeline.OWNER_ID, item.id)?.forkContextJson
        val fallbackLanguage = item.instructionLangResolved ?: "ja"
        val context = contextBytes?.let { bytes ->
            app.inku.mobile.pipeline.SharedPipelineConfigBuilder(app.inku.mobile.pipeline.NativePipelineBridge)
                .workPluginContext("saved", fallbackLanguage, pluginInstallation(), contextBytes = bytes)
        }
        val language = context?.getString("language") ?: fallbackLanguage
        val engineVersion = runCatching { JSONObject(item.renderMetadataJson).opt("render_engine_version") }.getOrNull()
        return DdlExport.build(
            source = item.normalizedDdl,
            language = language,
            definitions = context?.getJSONArray("definitions"),
            summaries = context?.getJSONArray("summaries"),
            exportedFrom = JSONObject()
                .put("build_number", BuildConfig.BUILD_NUMBER)
                .put("render_engine_version", engineVersion ?: JSONObject.NULL),
            ddlSourceOrigin = item.ddlSourceOrigin,
            locks = context?.getJSONArray("locks"),
        ).toString(2)
    }

    /**
     * Saves one shared-core performance and its exact authoring revision as one
     * Room transaction. A caller never has a history row without its fork
     * context, or a fork context pointing at a rolled-back history row.
     */
    suspend fun saveManagedPerformance(
        item: HistoryItemEntity,
        lineage: LineageDeclaration,
        historyVisibility: String?,
        link: ManagedHistoryLinkInput,
    ): HistoryItemEntity {
        require(item.id.isNotEmpty() && DdlSource.hasBody(item.normalizedDdl)) {
            "managed history identity and source must not be empty"
        }
        val nodeId = item.lineageNodeId ?: newLineageId()
        val parentNode = lineage.parentNodeId?.takeIf { it.isNotEmpty() }?.let { database.lineageDao().getNodeById(it) }
        val metadata = JSONObject(item.renderMetadataJson)
        inheritMigration(parentNode?.historyId, metadata)
        val saved = item.copy(lineageNodeId = nodeId, renderMetadataJson = if (metadata.has("migration_placement")) metadata.toString() else item.renderMetadataJson)
        val descriptionSource = saved.sourceText ?: saved.originalInput
        val write = LineagePlanner.plan(
            nodeId = nodeId,
            edgeId = newLineageId(),
            historyId = saved.id,
            at = saved.createdAt,
            descriptionHash = pipeline.descriptionHash(descriptionSource),
            renderHash = saved.renderHash,
            historyVisibility = historyVisibility,
            declaration = lineage,
            parentNode = parentNode,
        )
        sharedPipelineStore.saveManagedHistory(saved, write, link)
        scheduleThumbnailGeneration(saved.id, saved.displaySvg)
        return saved
    }

    suspend fun loadWorkLineageGenerations(historyId: String): WorkLineageGenerations = database.withTransaction {
        val dao = database.lineageDao()
        val node = dao.getNodeByHistoryId(historyId) ?: return@withTransaction WorkLineageGenerations(1, 1)
        val root = node.rootNodeId ?: node.id
        val current = LineageGenerations.count(listOf(node.id), lineageAncestorEdges(node.id).values)
            .generations.getValue(node.id)
        val maximum = LineageGenerations.count(dao.getNodeIdsByRootId(root), dao.getEdgesByRootId(root), treeRoot = root)
            .maxima.getValue(root)
        WorkLineageGenerations(maxOf(maximum, current), current)
    }

    private suspend fun lineageAncestorEdges(focusNodeId: String): LinkedHashMap<String, LineageEdgeEntity> {
        val dao = database.lineageDao()
        val edges = LinkedHashMap<String, LineageEdgeEntity>()
        // The primary parent is unique per child. A repeated edge ends a cycle.
        var cursor: String? = focusNodeId
        while (cursor != null) {
            val edge = dao.getEdgeByChildId(cursor) ?: break
            if (edges.put(edge.id, edge) != null) break
            cursor = edge.parentNodeId
        }
        return edges
    }

    /**
     * Gathers the rows around [focusNodeId] and hands them to [LineageGraph].
     *
     * Only the fetching lives here; which rows become the graph is decided
     * there. Two of the walks below are deliberately wider than the graph that
     * comes out of them, because the server reads wider too:
     *
     *  - the climb to the root ignores the node limit, since a generation is
     *    counted from the root even for a node the limit truncated the graph
     *    below (`_lineage_generations`, `db.py:1033`);
     *  - the children of every gathered node are read whether or not they are
     *    drawn, since `child_count` counts all of them (`db.py:1119`).
     *
     * The clamps are not repeated here; they are asked of [LineageGraph], so
     * that there is one place where 0 becomes 1 and 999 becomes 200.
     */
    suspend fun loadLineage(
        focusNodeId: String,
        descendantDepth: Int = LineageGraph.DEFAULT_DESCENDANT_DEPTH,
        nodeLimit: Int = LineageGraph.DEFAULT_NODE_LIMIT,
    ): LineageGraphResult? {
        val dao = database.lineageDao()
        val edges = lineageAncestorEdges(focusNodeId)

        // Down as far as the clamped depth reaches, one generation per query.
        var frontier = listOf(focusNodeId)
        var level = 0
        val depth = LineageGraph.effectiveDescendantDepth(descendantDepth)
        while (level < depth && frontier.isNotEmpty()) {
            val found = dao.getEdgesByParentIds(frontier)
            val next = mutableListOf<String>()
            found.forEach { edge ->
                if (edges.put(edge.id, edge) == null) next.add(edge.childNodeId)
            }
            frontier = next
            level += 1
        }

        val nodeIds = LinkedHashSet<String>().apply {
            add(focusNodeId)
            edges.values.forEach {
                add(it.parentNodeId)
                add(it.childNodeId)
            }
        }
        // One more generation, for the child counts of the deepest nodes.
        dao.getEdgesByParentIds(nodeIds).forEach { edges.putIfAbsent(it.id, it) }

        val nodes = dao.getNodesByIds(nodeIds)
        val historyDao = database.historyDao()
        val histories = nodes.mapNotNull { it.historyId }.distinct().chunked(100)
            .flatMap { historyDao.lineageWorks(it) }.associateBy { it.id }
        val placements = withContext(Dispatchers.Default) {
            buildMap {
                histories.values.filter { it.drawRoute == "read_and_draw" }.map { it.id }.chunked(32).forEach { ids ->
                    for (link in historyDao.positionLinks(AndroidWorkPipeline.OWNER_ID, ids)) {
                        val bytes = link.forkContextBytes.decodeToString()
                        if (sha256(bytes) != link.forkContextDigest) continue
                        val context = runCatching { JSONObject(bytes) }.getOrNull() ?: continue
                        val item = histories.getValue(link.historyId)
                        if (context.optString("ddl_digest") != link.ddlDigest ||
                            item.normalizedDdl?.let(::sha256) != link.ddlDigest) continue
                        app.inku.mobile.pipeline.PositionNotation.forWork(item.drawRoute, context)
                            ?.let { put(item.id, it) }
                    }
                }
            }
        }

        return LineageGraph.build(
            focusNodeId = focusNodeId,
            nodes = nodes,
            edges = edges.values.toList(),
            histories = histories,
            placements = placements,
            descendantDepth = descendantDepth,
            nodeLimit = nodeLimit,
        )
    }

    suspend fun ensureDefaultModelAssets() {
        ensureDefaultProviderSettings()
        removeWithdrawnModelAssets()
        DefaultModelDownloads.all.forEach { spec ->
            // A download running in this process owns its row: refreshing the
            // catalog or accepting another licence must not mark it interrupted
            // or put back its old progress.
            if (spec.modelId in activeDownloads) return@forEach
            val existing = database.modelAssetDao().getByModelId(spec.modelId)
            val downloadState = when (existing?.downloadState) {
                "queued", "connecting", "downloading", "verifying" -> "interrupted"
                null -> "license_required"
                else -> existing.downloadState
            }
            database.modelAssetDao().upsert(
                ModelAssetEntity(
                    id = existing?.id ?: spec.modelId,
                    providerId = "local-litert-lm",
                    modelId = spec.modelId,
                    displayName = spec.displayName,
                    qualityTier = spec.qualityTier,
                    downloadUrl = spec.downloadUrl,
                    licenseUrl = spec.licenseUrl,
                    licenseAcceptedAt = existing?.licenseAcceptedAt,
                    localPath = existing?.localPath,
                    expectedSha256 = spec.expectedSha256,
                    downloadState = downloadState,
                    bytesDownloaded = existing?.bytesDownloaded ?: 0L,
                    bytesTotal = existing?.bytesTotal,
                    updatedAt = System.currentTimeMillis(),
                ),
            )
        }
    }

    /**
     * Drops the rows of on-device models the catalog no longer offers (Gemma 4
     * E4B, 2026-09-26) and the files they point at. The row would still list
     * the model for selection, and its file -- 3.7 GB for E4B -- would have no
     * screen left to delete it from.
     */
    private suspend fun removeWithdrawnModelAssets() {
        database.modelAssetDao().getAllExcept(DefaultModelDownloads.all.map { it.modelId }).forEach { asset ->
            asset.localPath?.let { path ->
                withContext(Dispatchers.IO) { deleteWithdrawnModelFiles(context.filesDir, context.cacheDir, path) }
            }
            database.modelAssetDao().deleteByModelId(asset.modelId)
        }
    }

    suspend fun ensureDefaultProviderSettings() {
        database.withTransaction {
            val dao = database.providerSettingDao()
            val previous = dao.listAll()
            val normalized = providerKeyGuard.normalize(previous, DefaultModelDownloads.all.map { it.modelId }, storedModelCandidates(), storedModelObservations())
            val kept = normalized.map { it.providerId }.toSet()
            previous.filter { it.providerId != "chatgpt" && it.providerId !in kept }
                .forEach { dao.deleteCustom(it.providerId) }
            normalized.forEach { dao.upsert(it) }
        }
    }

    private suspend fun storedModelCandidates(): Map<String, List<String>> = database.settingsDao().listAll()
        .filter { it.key.startsWith(providerModelCandidatePrefix) && it.valueJson != "null" }
        .associate { it.key.removePrefix(providerModelCandidatePrefix) to ProviderSettingsCodec.parseModelIds(it.valueJson) }

    private suspend fun storedModelObservations(): Map<String, ModelCatalogObservation> = database.settingsDao().listAll()
        .filter { it.key.startsWith(modelObservationPrefix) }
        .associate { it.key.removePrefix(modelObservationPrefix) to ModelCatalogObservation.read(it.valueJson) }

    suspend fun ensureDefaultExportTemplates() {
        val defaults = ExportTemplateDefaults.load(System.currentTimeMillis())
        // The author set the 2160px ceiling on 2026-10-06 and reaffirmed it
        // on 2026-11-29. Only excluded built-in rows are removed.
        defaults.excludedIds.forEach { database.exportTemplateDao().deleteBuiltin(it) }
        defaults.templates.forEach { template ->
            database.exportTemplateDao().upsert(template)
        }
    }

    suspend fun getSetting(key: String): String? = database.settingsDao().get(key)?.valueJson

    /** The bundled `Nature.leaves` document's switch, as the server's plugin manager keeps one per document. */
    suspend fun isBundledPluginPackageEnabled(): Boolean = runCatching {
        database.pluginSettingDao().get(BUNDLED_PLUGIN_SETTING_KEY)
            ?.valueJson
            ?.let { JSONObject(it).optBoolean("enabled", true) }
    }.getOrNull() ?: true


    /** The author's plugin packages under `filesDir/plugin-packages` (Swift keeps them beside its database). */
    val pluginPackages: PluginPackageRepository by lazy {
        PluginPackageRepository(java.io.File(context.filesDir, PLUGIN_PACKAGES_DIRECTORY))
    }

    /** The installed packages and every switched-off id, as each new work and context read receives them. */
    suspend fun pluginInstallation(): app.inku.mobile.pipeline.PluginInstallation = withContext(Dispatchers.IO) {
        val installed = pluginPackages.installed()
        val switches = pluginPackageSwitches()
        pluginInstallation(installed, isBundledPluginPackageEnabled()) { id -> switches[id] ?: true }
    }

    /** The bundled `Nature.leaves` document as core reads a stored package, and its pictures. */
    private val bundledPluginPackage: Pair<JSONObject, JSONObject> by lazy {
        val bundle = PluginPackageRepository.call(JSONObject().put("action", "bundled_nature"))
        val text = bundle.opt("text") as? String
        if (bundle.optString("outcome") != "ok" || text == null) throw PluginPackageException("bundled_plugins_invalid")
        val parsed = PluginPackageRepository.call(JSONObject().put("action", "read_stored").put("document", text))
        if (parsed.optString("outcome") != "ok") throw PluginPackageException("bundled_plugins_invalid")
        parsed.getJSONObject("package") to (bundle.optJSONObject("pictures") ?: JSONObject())
    }

    /** Every visible name of the bundled words: a checked package may not take them (Swift `taken_names`). */
    private fun bundledPluginVisibleNames(): List<String> {
        val words = bundledPluginPackage.first.optJSONArray("words") ?: JSONArray()
        return (0 until words.length()).flatMap { index ->
            val names = words.getJSONObject(index).optJSONArray("visible_qualified_names") ?: JSONArray()
            (0 until names.length()).mapNotNull { names.opt(it) as? String }
        }
    }

    /**
     * The settings page's rows: the bundled package, then each installed one,
     * readable or not (Swift `PluginSettingsModel.load`).
     */
    suspend fun pluginPackageInfos(): List<PluginPackageInfo> = withContext(Dispatchers.IO) {
        val switches = pluginPackageSwitches()
        val (bundled, pictures) = bundledPluginPackage
        val bundledWords = (bundled.optJSONArray("words") ?: JSONArray()).let { array -> (0 until array.length()).map(array::getJSONObject) }
        val bundledRow = PluginPackageInfo(
            id = BUNDLED_PLUGIN_PACKAGE,
            versions = bundledWords.mapNotNull { it.optJSONObject("definition")?.opt("version") as? String }.toSortedSet().toList(),
            sourceFiles = emptyList(),
            words = bundledWords.mapNotNull { word ->
                val path = word.opt("preview") as? String ?: ""
                val highResolution = if (path.endsWith(".png")) path.dropLast(4) + "@2x.png" else path
                val data = (pictures.opt(highResolution) as? String ?: pictures.opt(path) as? String)
                    ?.let { runCatching { java.util.Base64.getDecoder().decode(it) }.getOrNull() }
                PluginPackageWordInfo.of(word, previewFile = null, previewPng = data)
            },
            drawnNames = bundledWords.mapNotNull { it.opt("qualified_name") as? String }.toSet(),
            installed = false,
            enabled = isBundledPluginPackageEnabled(),
        )
        listOf(bundledRow) + pluginPackages.installed().map { pkg ->
            PluginPackageInfo(
                id = pkg.id,
                versions = listOfNotNull(pkg.version),
                sourceFiles = emptyList(),
                words = pkg.words.filter { it.opt("preview_key") is String }
                    .mapNotNull { PluginPackageWordInfo.of(it, previewFile = pkg.previewFile(it), previewPng = null) },
                drawnNames = pkg.words.mapNotNull { it.opt("qualified_name") as? String }.toSet(),
                installed = true,
                rejectedProblems = pkg.problems,
                enabled = switches[pkg.id] ?: true,
            )
        }
    }

    /**
     * Core's check of a chosen file, its examples drawn by a pipeline of their
     * own over memory stores and a refusing provider (Swift `checkPluginPackage`).
     * The examples see every installed package on, as Swift draws them with
     * default settings.
     */
    suspend fun checkPluginPackage(data: ByteArray, isArchive: Boolean): PluginPackageCheck = withContext(Dispatchers.Default) {
        val installed = pluginPackages.installed()
        val examples = app.inku.mobile.pipeline.PluginExamples.pipeline(pluginInstallation(installed, true) { true })
        pluginPackages.check(data, isArchive, bundledPluginVisibleNames()) { started ->
            app.inku.mobile.pipeline.PluginExamples.draw(started, examples)
        }
    }

    /**
     * Checks [data] again and writes it when it passes, then rebuilds the list
     * and the new-work catalogue (Swift `installPluginPackage`). A package that
     * no longer passes comes back unwritten.
     */
    suspend fun installPluginPackage(data: ByteArray, isArchive: Boolean, replace: Boolean, language: String,
        imported: List<app.inku.mobile.pipeline.ImportedPluginDefinition>, stillIdle: () -> Boolean = { true }): PluginPackageCheck {
        val checked = checkPluginPackage(data, isArchive)
        if (!checked.ok) return checked
        // A drawing may have started during the check (Swift checks `isBusy` again here).
        if (!stillIdle()) throw PluginPackageException("plugin_package_busy")
        withContext(Dispatchers.IO) { pluginPackages.install(checked, replace) }
        reloadPluginPackages(language, imported)
        return checked
    }

    /** Removes an installed package and its switch, then rebuilds (Swift `deletePluginPackage`). */
    suspend fun deletePluginPackage(id: String, language: String, imported: List<app.inku.mobile.pipeline.ImportedPluginDefinition>) {
        withContext(Dispatchers.IO) {
            if (pluginPackages.load().none { it.id == id }) throw PluginPackageException("plugin_package_not_found")
            pluginPackages.delete(id)
        }
        database.pluginSettingDao().delete(pluginPackageSettingKey(id))
        reloadPluginPackages(language, imported)
    }

    /**
     * Drops the kept list and reads the packages again, then builds the
     * new-work catalogue once so a package core cannot combine is found here
     * rather than at the next drawing (Swift `reloadPluginPackages`).
     */
    suspend fun reloadPluginPackages(language: String, imported: List<app.inku.mobile.pipeline.ImportedPluginDefinition>) {
        pluginPackages.invalidate()
        val installation = pluginInstallation()
        withContext(Dispatchers.Default) {
            try {
                app.inku.mobile.pipeline.SharedPipelineConfigBuilder(app.inku.mobile.pipeline.NativePipelineBridge)
                    .workPluginContext("new", language, installation, imported)
            } catch (error: app.inku.mobile.pipeline.SavedWorkException) {
                throw PluginPackageException(error.code, error)
            }
        }
    }

    /** `package:<id>:enabled` by package id; a package without a record is on. */
    suspend fun pluginPackageSwitches(): Map<String, Boolean> = runCatching {
        database.pluginSettingDao().listPackageSwitches().associate { setting ->
            setting.pluginId to (runCatching { JSONObject(setting.valueJson).optBoolean("enabled", true) }.getOrNull() ?: true)
        }
    }.getOrNull() ?: emptyMap()

    suspend fun setPluginPackageEnabled(id: String, enabled: Boolean) {
        database.pluginSettingDao().upsert(
            PluginSettingEntity(
                key = pluginPackageSettingKey(id),
                pluginId = id,
                valueJson = JSONObject().put("enabled", enabled).toString(),
                updatedAt = System.currentTimeMillis(),
            ),
        )
    }

    suspend fun pluginEditorAnalysis(source: String, language: String, executionId: String?, historyId: String?, imported: List<app.inku.mobile.pipeline.ImportedPluginDefinition>): JSONObject =
        pipeline.pluginEditorAnalysis(source, language, executionId, historyId, imported)

    suspend fun pluginOfferConfig(historyId: String): JSONObject? =
        readManagedHistory(AndroidWorkPipeline.OWNER_ID, historyId)?.forkContextJson?.let(::JSONObject)?.optJSONObject("config")

    suspend fun setBundledPluginPackageEnabled(enabled: Boolean) {
        database.pluginSettingDao().upsert(
            PluginSettingEntity(
                key = BUNDLED_PLUGIN_SETTING_KEY,
                pluginId = BUNDLED_PLUGIN_PACKAGE,
                valueJson = JSONObject().put("enabled", enabled).toString(),
                updatedAt = System.currentTimeMillis(),
            ),
        )
    }

    suspend fun getSettingsMap(): Map<String, String> =
        database.settingsDao().listAll().associate { it.key to it.valueJson }

    suspend fun saveSetting(key: String, valueJson: String) {
        database.settingsDao().upsert(AppSettingEntity(key, valueJson, System.currentTimeMillis()))
    }

    /** Migrate the saved choice only if it did not change during startup. */
    suspend fun migratePlanSelection(expected: String, migrated: String): String = database.withTransaction {
        val current = database.settingsDao().get("model_selection")?.valueJson
        if (current == expected) {
            database.settingsDao().upsert(AppSettingEntity("model_selection", migrated, System.currentTimeMillis()))
            migrated
        } else current ?: expected
    }

    suspend fun saveExportTemplate(id: String, name: String, description: String, heightPx: Int, sortOrder: Int, isBuiltin: Boolean = false) {
        database.exportTemplateDao().upsert(
            ExportTemplateEntity(
                id = id.take(80),
                name = name.trim().ifBlank { "PNG" }.take(80),
                description = description.trim().take(240),
                heightPx = heightPx.coerceIn(PngExportSize.MIN_HEIGHT_PX, PngExportSize.MAX_HEIGHT_PX),
                sortOrder = sortOrder,
                isBuiltin = isBuiltin,
                updatedAt = System.currentTimeMillis(),
            ),
        )
    }

    suspend fun deleteExportTemplate(id: String) {
        database.exportTemplateDao().delete(id)
    }

    suspend fun saveProviderSetting(
        providerId: String,
        displayName: String,
        kind: String,
        baseUrl: String?,
        apiKey: String?,
        publishedModels: List<String>,
        enabled: Boolean = true,
    ) {
        val cleanId = providerId.trim().lowercase()
        if (cleanId == "chatgpt") throw app.inku.mobile.llm.ChatGptException("chatgpt_reserved_provider")
        val cleanBaseUrl = baseUrl?.trim()?.ifBlank { null }
        val validation = catalogRequest("validate_settings", JSONObject().put("host", "android")
            .put("provider", cleanId).put("base_url", cleanBaseUrl ?: "")
            .put("models", JSONArray(publishedModels.map { JSONObject().put("id", it.trim()) }))
            .put("rate_limits", JSONObject().put("rpm", 0).put("tpm", 0).put("rpd", 0)))
        if (!validation.getBoolean("provider_valid")) inkuError { it.errorServiceIdFormat }
        if (!validation.getBoolean("url_valid")) inkuError { it.errorBaseUrlInvalid }
        if (validation.getJSONArray("duplicate_models").length() != 0) inkuError { it.errorDuplicateModelIds }
        if (cleanId != "local-litert-lm" && cleanBaseUrl != null) {
            ProviderUrlValidator.validateRemoteBaseUrl(cleanBaseUrl)
        }
        val existing = database.providerSettingDao().get(cleanId)
        val next = ProviderSettingEntity(
            providerId = cleanId,
            displayName = displayName.trim().ifBlank { cleanId },
            kind = kind.trim().ifBlank { "openai-compatible" },
            baseUrl = cleanBaseUrl,
            encryptedApiKey = apiKey
                ?.takeIf { it.isNotBlank() }
                ?.let { AndroidSecretBox.encrypt(it) }
                ?: existing?.encryptedApiKey,
            publishedModelsJson = JSONArray(publishedModels.map { it.trim() }.filter { it.isNotBlank() }).toString(),
            isEnabled = enabled,
            isDefaultLocal = existing?.isDefaultLocal ?: false,
            updatedAt = System.currentTimeMillis(),
        )
        database.withTransaction {
            val dao = database.providerSettingDao()
            val current = dao.listAll()
            val candidates = storedModelCandidates()
            val changedConnection = !apiKey.isNullOrBlank() || existing?.baseUrl != next.baseUrl || existing?.kind != next.kind
            val observations = storedModelObservations().let { if (changedConnection) it - cleanId else it }
            val updated = providerKeyGuard.save(current, next, DefaultModelDownloads.all.map { it.modelId },
                candidates, observations, modelCatalog.ids(cleanId))
            val saved = updated.firstOrNull { it.providerId == cleanId } ?: inkuError { it.errorServiceIdFormat }
            val allowed = ProviderSettingsCodec.parseModelIds(saved.publishedModelsJson)
            val requested = ProviderSettingsCodec.parseModelIds(next.publishedModelsJson)
            dao.upsert(saved.copy(publishedModelsJson = JSONArray(requested.filter { it in allowed } + allowed.filter { it !in requested }).toString(),
                updatedAt = next.updatedAt))
        }
        if (!apiKey.isNullOrBlank() || existing?.baseUrl != next.baseUrl || existing?.kind != next.kind) {
            saveSetting("$modelObservationPrefix$cleanId", ModelCatalogObservation().json())
            saveSetting("$providerModelCandidatePrefix$cleanId", "null")
        }
    }

    suspend fun clearProviderApiKey(providerId: String) {
        if (providerId == "chatgpt") throw app.inku.mobile.llm.ChatGptException("chatgpt_reserved_provider")
        database.withTransaction {
            val dao = database.providerSettingDao()
            if (dao.get(providerId) == null) return@withTransaction
            val updated = providerKeyGuard.update(dao.listAll(), DefaultModelDownloads.all.map { it.modelId }, providerId,
                JSONObject().put("clear_api_key", true), storedModelCandidates(), storedModelObservations())
                .firstOrNull { it.providerId == providerId } ?: return@withTransaction
            dao.upsert(updated.copy(updatedAt = System.currentTimeMillis()))
            saveSetting("$modelObservationPrefix$providerId", ModelCatalogObservation().json())
            saveSetting("$providerModelCandidatePrefix$providerId", "null")
        }
    }

    /** The retirement answers of `/api/show`, by model id; any failure settles nothing and leaves the model out. */
    private suspend fun retirementAnswers(providerId: String, ids: List<String>): Map<String, JSONObject> = runCatching {
        if (!catalogRequest("access_enabled", JSONObject().put("provider", providerId)).getBoolean("enabled") || ids.isEmpty()) return emptyMap()
        val rows = JSONArray(ids.map { JSONObject().put("id", it) })
        val targets = catalogRequest("access_targets", JSONObject().put("models", rows)).getJSONArray("models")
        val targetIds = (0 until targets.length()).map { targets.getJSONObject(it).getString("id") }
        val baseUrl = modelRouter.inspectionTarget(providerId, ids.first(), "text").getJSONObject("connection").getString("base_url")
        val limit = catalogRequest("provider_concurrency", JSONObject().put("provider", providerId)).getInt("limit")
        app.inku.mobile.llm.ModelAccessProbe.checkAll(baseUrl, targetIds, limit)
    }.getOrDefault(emptyMap())

    suspend fun fetchProviderModels(providerId: String): List<String> {
        if (providerId == "chatgpt") return chatGptPlan.refreshModels()
        ensureDefaultProviderSettings()
        val before = database.providerSettingDao().get(providerId) ?: inkuError { it.errorServiceNotFound(providerId) }
        val fetched = modelRouter.fetchModelRows(providerId)
        val models = (0 until fetched.length()).map { fetched.getJSONObject(it).getString("id") }
        // Same as the Server and macOS: a provider that must be asked (Ollama Cloud) gets one /api/show per model.
        val retired = retirementAnswers(providerId, models)
        database.withTransaction {
            val existing = database.providerSettingDao().get(providerId) ?: inkuError { it.errorServiceNotFound(providerId) }
            check(existing.encryptedApiKey == before.encryptedApiKey && existing.baseUrl == before.baseUrl && existing.kind == before.kind) { "Connection changed while fetching models." }
            val observationKey = "$modelObservationPrefix$providerId"
            val old = ModelCatalogObservation.read(database.settingsDao().get(observationKey)?.valueJson)
            val previous = database.settingsDao().get("$providerModelCandidatePrefix$providerId")?.valueJson?.takeUnless { it == "null" }?.let(::parseModelIds).orEmpty()
            val selected = parseModelIds(existing.publishedModelsJson).map { ModelCatalog.rawId(providerId, it) }
            val oldIds = (old.seen + previous + selected + old.records.keys).distinct()
            val oldRows = JSONArray(oldIds.map { id -> old.records[id] ?: catalogRequest("internal",
                JSONObject().put("model", modelCatalog.resolve(providerId, id).record)).getJSONObject("model") })
            val enabled = JSONObject().also { value -> oldIds.forEach { value.put(it, it in selected) } }
            val beforeRefresh = JSONObject().put("models", oldRows).put("enabled_models", enabled)
            val finished = ProviderSettingsCodec.refresh(providerId, fetched, beforeRefresh, java.time.LocalDate.now().toString(), retired)
            val finalRows = finished.getJSONArray("models")
            val finalEnabled = finished.getJSONObject("enabled_models")
            val records = (0 until finalRows.length()).associate { index ->
                val record = finalRows.getJSONObject(index)
                record.getString("id") to record
            }
            saveSetting(observationKey, old.copy(seen = records.keys.toList(), records = records).json())
            saveSetting("$providerModelCandidatePrefix$providerId", JSONArray(models).toString())
            database.providerSettingDao().upsert(existing.copy(publishedModelsJson = JSONArray(selected.filter { finalEnabled.optBoolean(it) }).toString(), updatedAt = System.currentTimeMillis()))
        }
        return models
    }

    /** Delete through the shared settings policy, keeping ChatGPT separate. */
    suspend fun deleteProvider(providerId: String) {
        if (providerId == "chatgpt") throw app.inku.mobile.llm.ChatGptException("chatgpt_reserved_provider")
        database.withTransaction {
            val dao = database.providerSettingDao()
            if (dao.get(providerId) == null) return@withTransaction
            val updated = providerKeyGuard.update(dao.listAll(), DefaultModelDownloads.all.map { it.modelId },
                providerId, JSONObject().put("delete", true), storedModelCandidates(), storedModelObservations()).firstOrNull { it.providerId == providerId }
            if (updated == null) dao.deleteCustom(providerId)
            else dao.upsert(updated.copy(updatedAt = System.currentTimeMillis()))
        }
    }

    suspend fun acceptModelLicense(modelId: String) {
        ensureDefaultModelAssets()
        database.modelAssetDao().acceptLicense(modelId, System.currentTimeMillis(), "ready_to_download", System.currentTimeMillis())
    }

    private val activeDownloads: MutableSet<String> = java.util.concurrent.ConcurrentHashMap.newKeySet()

    suspend fun downloadModel(modelId: String, force: Boolean = false) {
        ensureDefaultModelAssets()
        val spec = modelSpec(modelId)
        if (!activeDownloads.add(spec.modelId)) return
        try {
            modelDownloader.download(spec, force = force)
        } finally {
            activeDownloads.remove(spec.modelId)
        }
    }

    suspend fun warmupLocalModelIfReady(modelId: String) {
        if (!modelId.startsWith("local-litert-lm:")) return
        val asset = database.modelAssetDao().getByModelId(modelId) ?: return
        if (asset.downloadState != "ready") return
        localLiteRtProvider.warmup(modelId)
    }

    suspend fun requireCameraTarget(modelId: String) = modelRouter.requireCameraTarget(modelId)

    /** A local model analyzes on the device; any other model receives the normalized photo. */
    suspend fun analyzeVision(request: VisionAnalysisRequest): VisionAnalysisResult =
        if (isLocalVisionModel(request.modelId)) {
            modelRouter.requireObservationTarget(request.modelId)
            localLiteRtProvider.analyze(request)
        } else {
            RemoteVisionAnalyzer(activeModelProvider).analyze(request)
        }

    suspend fun writeCameraDescription(request: CameraDescriptionRequest): CameraDescriptionResult =
        CameraDescriptionWriter(activeModelProvider).write(request)

    suspend fun markModelDownloadQueued(modelId: String) {
        val asset = database.modelAssetDao().getByModelId(modelId) ?: return
        database.modelAssetDao().updateDownload(
            modelId = modelId,
            downloadState = "queued",
            bytesDownloaded = asset.bytesDownloaded,
            bytesTotal = asset.bytesTotal,
            localPath = asset.localPath,
            updatedAt = System.currentTimeMillis(),
        )
    }

    suspend fun markModelDownloadCancelled(modelId: String) {
        val asset = database.modelAssetDao().getByModelId(modelId) ?: return
        database.modelAssetDao().updateDownload(
            modelId = modelId,
            downloadState = "cancelled",
            bytesDownloaded = asset.bytesDownloaded,
            bytesTotal = asset.bytesTotal,
            localPath = asset.localPath,
            updatedAt = System.currentTimeMillis(),
        )
    }

    suspend fun markModelDownloadFailed(modelId: String, state: String = "failed") {
        val asset = database.modelAssetDao().getByModelId(modelId) ?: return
        // The downloader has usually recorded why already (`failed_sha256`,
        // `failed_http_404`, `failed_size`); a generic `failed` over it would
        // throw the reason away.
        if (asset.downloadState.startsWith("failed")) return
        database.modelAssetDao().updateDownload(
            modelId = modelId,
            downloadState = state.take(48),
            bytesDownloaded = asset.bytesDownloaded,
            bytesTotal = asset.bytesTotal,
            localPath = asset.localPath,
            updatedAt = System.currentTimeMillis(),
        )
    }

    /** A call's successful early saves notify only the UI run that started that call. */
    private class PerformanceSaveObserver(val onSaved: suspend () -> Unit) : AbstractCoroutineContextElement(Key) {
        companion object Key : CoroutineContext.Key<PerformanceSaveObserver>
    }

    suspend fun paint(description: String, catalogId: String, canvasAspect: String, stage1ModelId: String, stage2ModelId: String, autoRepair: Boolean = true, historyInput: String? = null, litertStage1PromptOptimization: Boolean = false, lineage: LineageDeclaration = LineageDeclaration(), historyVisibility: String? = null, seeds: PaintSeeds = PaintSeeds(), instructionLang: String? = null, uiLang: String? = null, sourceText: String? = null, sketch: SketchInput = SketchInput(), parentHistoryId: String? = null, inputProvenance: CameraInputProvenance? = null, renderWild: Boolean? = null, readAndDraw: Boolean = false, descriptionComposition: Boolean = false, compositionForm: String? = null, compositionMainLaw: String? = null, descriptionReview: Boolean = false, kotei: Boolean? = null, placement: app.inku.mobile.pipeline.PositionNotation = app.inku.mobile.pipeline.PositionNotation.Words, onPerformanceSaved: suspend () -> Unit = {}): HistoryItemEntity {
        val started = System.currentTimeMillis()
        val stage1Text = trimDescription(description)
        val result = withContext(PerformanceSaveObserver(onPerformanceSaved)) {
            pipeline.paint(
                PaintRequest(
                    description = stage1Text,
                    originalText = stage1Text,
                    historyInput = historyInput,
                    historySourceText = sourceText?.let(::trimDescription),
                    stage1Model = stage1ModelId,
                    stage2Model = stage2ModelId,
                    colorCatalogId = catalogId,
                    canvasAspect = canvasAspect,
                    autoRepair = autoRepair,
                    litertStage1PromptOptimization = litertStage1PromptOptimization,
                    renderSeed = seeds.renderSeed,
                    compositionSeed = seeds.compositionSeed,
                    instructionLang = instructionLang,
                    uiLang = uiLang,
                    sketch = sketch,
                    readAndDraw = readAndDraw,
                    descriptionComposition = descriptionComposition,
                    kotei = kotei,
                    placement = placement,
                    compositionForm = compositionForm,
                    compositionMainLaw = compositionMainLaw,
                    descriptionReview = descriptionReview,
                    parentHistoryId = parentHistoryId,
                    inputProvenance = inputProvenance,
                    renderWild = renderWild,
                ),
            )
        }
        val model = drawingModelOf(stage1ModelId, stage2ModelId)
        return saveResult(result, catalogId, canvasAspect, model, model, System.currentTimeMillis() - started, historyInput, lineage, historyVisibility, sourceText?.let(::trimDescription), inputProvenance).also { onPerformanceSaved() }
    }

    suspend fun interpret(description: String, catalogId: String, canvasAspect: String, stage1ModelId: String, stage2ModelId: String, autoRepair: Boolean = true, litertStage1PromptOptimization: Boolean = false, instructionLang: String? = null, uiLang: String? = null, sketch: SketchInput = SketchInput(), inputProvenance: CameraInputProvenance? = null, renderWild: Boolean? = null): InterpretResult {
        val stage1Text = trimDescription(description)
        return pipeline.interpret(
            PaintRequest(
                description = stage1Text,
                originalText = stage1Text,
                stage1Model = stage1ModelId,
                stage2Model = stage2ModelId,
                colorCatalogId = catalogId,
                canvasAspect = canvasAspect,
                autoRepair = autoRepair,
                litertStage1PromptOptimization = litertStage1PromptOptimization,
                instructionLang = instructionLang,
                uiLang = uiLang,
                sketch = sketch,
                inputProvenance = inputProvenance,
                renderWild = renderWild,
            ),
        )
    }

    /**
     * Writes a camera work's DDL from its photo with one Vision model
     * (SPEC §12.6.6). [composeFromDdl] then draws the same execution with
     * the same settings ([CameraImageDdl.request]).
     */
    suspend fun interpretImage(image: PreparedImageDdlInput, request: PaintRequest): InterpretResult =
        pipeline.interpretImage(request, image)

    suspend fun composeFromDdl(description: String, ddl: String, catalogId: String, canvasAspect: String, stage1ModelId: String, stage2ModelId: String, autoRepair: Boolean = true, litertStage1PromptOptimization: Boolean = false, lineage: LineageDeclaration = LineageDeclaration(), historyVisibility: String? = null, seeds: PaintSeeds = PaintSeeds(), instructionLang: String? = null, uiLang: String? = null, sourceText: String? = null, sketch: SketchInput = SketchInput(), inputProvenance: CameraInputProvenance? = null, onProgress: suspend (ComposeFromDdlProgress) -> Unit = {}, beforeSave: suspend () -> Unit = {}, parentHistoryId: String? = null, executionId: String? = null, originalPhoto: File? = null, importedPlugins: List<ImportedPluginDefinition> = emptyList(), renderWild: Boolean? = null, canvasFit: String? = null,
        placementRecord: String? = null, allowPlacement: Boolean = false, reposition: List<Int>? = null): HistoryItemEntity {
        val started = System.currentTimeMillis()
        val result = pipeline.composeFromDdl(
            ddl,
            PaintRequest(
                description = description,
                originalText = description,
                stage1Model = stage1ModelId,
                stage2Model = stage2ModelId,
                colorCatalogId = catalogId,
                canvasAspect = canvasAspect,
                autoRepair = autoRepair,
                litertStage1PromptOptimization = litertStage1PromptOptimization,
                renderSeed = seeds.renderSeed,
                compositionSeed = seeds.compositionSeed,
                instructionLang = instructionLang,
                uiLang = uiLang,
                sketch = sketch,
                parentHistoryId = parentHistoryId,
                executionId = executionId,
                inputProvenance = inputProvenance,
                importedPlugins = importedPlugins,
                placementRecordJson = placementRecord,
                allowPlacement = allowPlacement,
                reposition = reposition,
                renderWild = renderWild,
                canvasFit = canvasFit,
            ),
            onProgress = onProgress,
        )
        currentCoroutineContext().ensureActive()
        onProgress(ComposeFromDdlProgress.Saving)
        currentCoroutineContext().ensureActive()
        beforeSave()
        currentCoroutineContext().ensureActive()
        val model = drawingModelOf(stage1ModelId, stage2ModelId)
        return saveResult(result, catalogId, canvasAspect, model, model, System.currentTimeMillis() - started, lineage = lineage, historyVisibility = historyVisibility, sourceText = sourceText, inputProvenance = inputProvenance, originalPhoto = originalPhoto)
    }

    /**
     * The work as an SVG file in one of the three profiles the server offers.
     *
     * Display is the saved SVG with the description it was drawn from in a
     * `<desc>`, as web's download writes it. Editable and compat are drawn again from
     * the saved Score with the work's own colors, seeds and Wild, as the
     * server's `GET /api/history/{id}/svg?profile=` does; they used to be the
     * display SVG with a new title, so neither carried the groups and ids the
     * editable file promises nor the compat file's simplified effects.
     */
    suspend fun exportSvg(item: HistoryItemEntity, profile: String): String {
        if (profile == "display") return withDescription(item.displaySvg, item.sourceText ?: item.originalInput)
        app.inku.mobile.data.model.canvasAspectForRender(item.canvasAspect)
        val seeds = PaintSeeds.of(item)
        val description = item.sourceText ?: item.originalInput
        return pipeline.renderExportSvg(
            item.scoreJson,
            PaintRequest(
                description = description,
                originalText = description,
                stage1Model = item.stage1Model.orEmpty(),
                stage2Model = item.stage2Model.orEmpty(),
                colorCatalogId = item.renderingCatalogId,
                canvasAspect = item.renderingCanvasAspect,
                autoRepair = false,
                renderSeed = seeds.renderSeed,
                compositionSeed = seeds.compositionSeed,
                workColorSnapshot = app.inku.mobile.data.model.workColorSnapshot(item.renderMetadataJson),
                renderWild = item.drawnWild,
                parentHistoryId = item.id,
            ),
            profile,
        )
    }

    suspend fun generateDemoPrompt(seedPhrase: String, modelId: String): String =
        DemoInstructionWriter(activeModelProvider).write(seedPhrase, modelId)

    suspend fun renderFromScore(description: String, scoreJson: String, catalogId: String, canvasAspect: String, stage1ModelId: String, stage2ModelId: String, lineage: LineageDeclaration = LineageDeclaration(), historyVisibility: String? = null, seeds: PaintSeeds = PaintSeeds(), sourceText: String? = null, parentHistoryId: String? = null): HistoryItemEntity {
        val started = System.currentTimeMillis()
        val result = pipeline.renderFromScore(
            scoreJson,
            PaintRequest(
                description = description,
                originalText = description,
                stage1Model = stage1ModelId,
                stage2Model = stage2ModelId,
                colorCatalogId = catalogId,
                canvasAspect = canvasAspect,
                autoRepair = false,
                parentHistoryId = parentHistoryId,
                renderSeed = seeds.renderSeed,
                compositionSeed = seeds.compositionSeed,
            ),
        )
        val parent = parentHistoryId?.let { requireNotNull(database.historyDao().getById(it)) { "saved replay parent not found" } }
        val model = drawingModelOf(stage1ModelId, stage2ModelId)
        val (firstModel, secondModel) = parent?.let(::retainedModels) ?: (model to model)
        return saveResult(result, catalogId, canvasAspect, firstModel, secondModel, System.currentTimeMillis() - started,
            lineage = lineage, historyVisibility = historyVisibility, sourceText = sourceText)
    }

    /** Eight distinct assignments per page, excluding the saved SVG's visible assignment. */
    suspend fun colorArrangementPage(parent: RefinementParent, cursor: BigInteger = BigInteger.ZERO): ColorArrangementPage {
        val item = savedVariantParent(parent.historyId)
        val colors = savedColorSnapshot(item)
        return SavedColorArrangements.fromSaved(item.displaySvg, colors.colorMap, item.id).page(cursor)
    }

    suspend fun renderColorArrangementCandidate(
        parent: RefinementParent,
        index: BigInteger,
        renderWildOverride: Boolean? = null,
    ): Pair<RefinementPlan, PaintResult> {
        val item = savedVariantParent(parent.historyId)
        val savedParent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        require(savedParent.seeds.renderSeed != null) { "saved work has no performance seed to preserve its drawing" }
        val colors = savedColorSnapshot(item)
        val arranged = SavedColorArrangements.fromSaved(item.displaySvg, colors.colorMap, item.id)
            .render(index, colors.catalogId)
        val plan = RefinementPlan(
            element = null,
            route = RefinementRoute.RenderFromScore,
            catalogId = colors.catalogId,
            canvasAspect = savedParent.canvasAspect,
            seeds = savedParent.seeds,
            derivationKind = "color_arrangement_change",
            derivationMetadata = arranged.derivationMetadata,
            workColorSnapshotOverride = colors.copy(colorMap = arranged.colorMap),
            renderWildOverride = renderWildOverride,
        )
        return plan to renderRefinementCandidate(savedParent, plan)
    }

    fun groundVariantPlan(parent: RefinementParent): GroundVariantPlan = GroundVariants.plan(parent.scoreJson)

    suspend fun renderGroundVariantCandidate(
        parent: RefinementParent,
        material: String,
        renderWildOverride: Boolean? = null,
    ): Pair<RefinementPlan, PaintResult> {
        val item = savedVariantParent(parent.historyId)
        val savedParent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        require(savedParent.seeds.renderSeed != null) { "saved work has no performance seed to preserve its drawing" }
        val changed = GroundVariants.render(savedParent.scoreJson, savedParent.ddl, material, item.instructionLangResolved)
        val plan = RefinementPlan(
            element = null,
            route = RefinementRoute.RenderFromScore,
            catalogId = savedParent.catalogId,
            canvasAspect = savedParent.canvasAspect,
            seeds = savedParent.seeds,
            derivationKind = "ground_change",
            derivationMetadata = changed.derivationMetadata,
            scoreOverrideJson = changed.scoreJson,
            ddlOverride = changed.ddl,
            renderWildOverride = renderWildOverride,
        )
        return plan to renderRefinementCandidate(savedParent, plan)
    }

    private suspend fun savedVariantParent(historyId: String): HistoryItemEntity {
        val item = getHistoryById(historyId)?.takeUnless { it.trashed } ?: error("saved variant parent was not found")
        app.inku.mobile.data.model.canvasAspectForRender(item.canvasAspect)
        return item
    }

    suspend fun fitSavedWork(historyId: String, paper: String): HistoryItemEntity {
        val parent = savedVariantParent(historyId)
        val seeds = PaintSeeds.of(parent)
        val started = System.currentTimeMillis()
        val (result, metadata) = pipeline.renderCanvasFit(parent.scoreJson, PaintRequest(
            description = parent.sourceText ?: parent.originalInput, originalText = parent.originalInput,
            stage1Model = parent.stage1Model.orEmpty(), stage2Model = parent.stage2Model.orEmpty(),
            colorCatalogId = parent.renderingCatalogId, canvasAspect = paper, autoRepair = false,
            parentHistoryId = parent.id, renderSeed = seeds.renderSeed, compositionSeed = seeds.compositionSeed,
            workColorSnapshot = savedColorSnapshot(parent), renderWild = parent.drawnWild,
            sketch = SketchInput(text = parent.sketchText, grain = parent.sketchGrain),
        ))
        return saveResult(result, parent.renderingCatalogId, paper, parent.stage1Model, parent.stage2Model,
            System.currentTimeMillis() - started, sourceText = parent.sourceText,
            lineage = LineageDeclaration(parentNodeId = requireNotNull(parent.lineageNodeId),
                derivationKind = "canvas_fit", derivationMetadata = metadata))
    }

    private fun savedColorSnapshot(item: HistoryItemEntity): WorkColorSnapshot {
        workColorSnapshot(item.renderMetadataJson)?.let { return it }
        val catalog = ColorCatalogs.find(item.colorCatalogId ?: "default")
            ?: error("saved color catalog is unknown and has no snapshot")
        return WorkColorSnapshot(catalog.id, catalog.renderMap, catalog.name, catalog.sub)
    }

    /** Compare a stored SVG with the current engine's rendering of its exact Score. */
    suspend fun replaySavedWork(historyId: String): ReplayComparison {
        val item = savedVariantParent(historyId)
        val parentNode = requireNotNull(item.lineageNodeId) { "replay parent has no lineage node" }
        val seeds = PaintSeeds.of(item)
        val description = item.sourceText ?: item.originalInput
        val started = System.currentTimeMillis()
        val result = pipeline.renderFromScore(item.scoreJson, PaintRequest(
            description = description,
            originalText = description,
            stage1Model = item.stage1Model.orEmpty(),
            stage2Model = item.stage2Model.orEmpty(),
            colorCatalogId = item.renderingCatalogId,
            canvasAspect = item.renderingCanvasAspect,
            autoRepair = false,
            parentHistoryId = item.id,
            renderSeed = seeds.renderSeed ?: 0L,
            compositionSeed = seeds.compositionSeed,
            workColorSnapshot = workColorSnapshot(item.renderMetadataJson),
            renderWild = item.drawnWild,
            sketch = SketchInput(text = item.sketchText, grain = item.sketchGrain),
            saveHistory = false,
        ))
        val originalMetadata = JSONObject(item.renderMetadataJson)
        val replayMetadata = JSONObject(result.renderMetadataJson)
        return ReplayComparison(
            parentHistoryId = item.id,
            parentLineageNodeId = parentNode,
            originalSvg = item.displaySvg,
            replayedSvg = result.displaySvg,
            recordedVersion = originalMetadata.optString("render_engine_version").takeIf(String::isNotBlank),
            currentVersion = replayMetadata.optString("render_engine_version").takeIf(String::isNotBlank),
            provisionalSeed = seeds.renderSeed == null,
            originalSvgBytes = item.displaySvg.toByteArray(Charsets.UTF_8).size,
            replayedSvgBytes = result.displaySvg.toByteArray(Charsets.UTF_8).size,
            renderHash = result.renderHash,
            svgSha256 = sha256(result.displaySvg),
            elapsedMs = System.currentTimeMillis() - started,
            result = result,
            catalogId = replayMetadata.optString("catalog_id").ifBlank { item.renderingCatalogId },
            canvasAspect = replayMetadata.optString("canvas_aspect_id").ifBlank { item.renderingCanvasAspect },
            stage1ModelId = item.stage1Model,
            stage2ModelId = item.stage2Model,
            sourceText = description,
            saveId = UUID.randomUUID().toString(),
        )
    }

    /** A retry with the same comparison returns its one child. */
    suspend fun saveReplayChild(comparison: ReplayComparison): HistoryItemEntity {
        val parent = savedVariantParent(comparison.parentHistoryId)
        require(parent.lineageNodeId == comparison.parentLineageNodeId &&
            parent.displaySvg == comparison.originalSvg &&
            LineagePlanner.canonicalJson(JSONObject(parent.scoreJson)) ==
                LineagePlanner.canonicalJson(JSONObject(comparison.result.scoreJson))) {
            "replay parent changed"
        }
        require(comparison.renderHash == comparison.result.renderHash &&
            comparison.replayedSvg == comparison.result.displaySvg &&
            comparison.svgSha256 == sha256(comparison.result.displaySvg)) { "replay preview changed" }
        suspend fun verified(item: HistoryItemEntity): HistoryItemEntity {
            val edge = item.lineageNodeId?.let { database.lineageDao().getEdgeByChildId(it) }
            require(item.renderHash == comparison.renderHash && sha256(item.displaySvg) == comparison.svgSha256 &&
                edge?.parentNodeId == comparison.parentLineageNodeId && edge.derivationKind == "replay") {
                "replay save identity conflicts with another work"
            }
            return item
        }
        getHistoryById(comparison.saveId)?.let { return verified(it) }
        val (firstModel, secondModel) = retainedModels(parent)
        val saved = try {
            saveResult(
                result = comparison.result,
                catalogId = comparison.catalogId,
                canvasAspect = comparison.canvasAspect,
                stage1ModelId = firstModel,
                stage2ModelId = secondModel,
                elapsedMs = comparison.elapsedMs,
                sourceText = comparison.sourceText,
                lineage = LineageDeclaration(
                    parentNodeId = comparison.parentLineageNodeId,
                    derivationKind = "replay",
                    derivationMetadata = mapOf(
                        "replay_work_id" to comparison.parentHistoryId,
                        "replay_render_hash" to comparison.renderHash,
                        "replay_svg_sha256" to comparison.svgSha256,
                        "provisional_render_seed" to comparison.provisionalSeed,
                    ),
                ),
                historyIdOverride = comparison.saveId,
            )
        } catch (conflict: SQLiteConstraintException) {
            getHistoryById(comparison.saveId)?.let { return verified(it) }
            throw conflict
        }
        return verified(saved)
    }

    private fun sha256(value: String): String = MessageDigest.getInstance("SHA-256")
        .digest(value.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it.toInt() and 0xff) }

    /**
     * Draws one refinement candidate and does **not** save it.
     *
     * web's candidate grid asks for the same thing with `saveHistory: false`
     * (`interpretationVariationCandidate`): a candidate is the generating work's
     * temporary state until the author picks it, so nothing may reach the
     * history table on the way.
     */
    suspend fun renderRefinementCandidate(parent: RefinementParent, plan: RefinementPlan, selectedModel: String? = null): PaintResult {
        val request = refinementRequest(parent, plan, selectedModel)
        return when (plan.route) {
            RefinementRoute.RenderFromScore -> if (plan.derivationKind == "ground_change") {
                val result = pipeline.renderGroundVariant(
                    parent.scoreJson,
                    plan.derivationMetadata["ground_material"] as String,
                    request,
                )
                check(result.normalizedDdl == plan.ddlOverride &&
                    LineagePlanner.canonicalJson(JSONObject(result.scoreJson)) ==
                    LineagePlanner.canonicalJson(JSONObject(requireNotNull(plan.scoreOverrideJson)))) {
                    "ground variant differs from its plan"
                }
                result
            } else pipeline.renderFromScore(parent.scoreJson, request)
            RefinementRoute.ComposeFromDdl -> pipeline.composeFromDdl(parent.ddl, request)
            RefinementRoute.Paint -> pipeline.paint(request)
        }
    }

    private fun refinementRequest(parent: RefinementParent, plan: RefinementPlan, selectedModel: String? = null): PaintRequest =
        PaintRequest(
            description = parent.description,
            originalText = parent.description,
            // A comparison candidate is the only thing that overrides these; a
            // refinement leaves them null and inherits the parent's, which is
            // what「対象作品の設定を継承する」means for every other element.
            stage1Model = refinementModel(plan.stage1Model, parent.stage1Model, selectedModel, plan.route),
            stage2Model = refinementModel(plan.stage2Model, parent.stage2Model, selectedModel, plan.route),
            colorCatalogId = plan.catalogId,
            canvasAspect = plan.canvasAspect,
            // The colour refinement replays a Score that is already
            // expanded; layout and model comparison go through Stage 1.5.
            autoRepair = plan.route != RefinementRoute.RenderFromScore,
            renderSeed = plan.seeds.renderSeed,
            compositionSeed = plan.seeds.compositionSeed,
            recomposeMode = plan.recomposeMode,
            // 写生 (Stage 0.5) is not re-run for a candidate: a refinement varies
            // a stage after it, and the layer is not deterministic, so asking it
            // again would move the one thing the refinement is not varying. The
            // parent's prose is carried instead, which is what web hands every
            // candidate (+page.svelte:5116). `requested` stays false: nothing is
            // being asked of the layer, and the state derives from the prose.
            sketch = SketchInput(text = parent.sketchText, grain = parent.sketchGrain),
            workColorSnapshot = refinementColorSnapshot(parent, plan),
            renderWild = plan.renderWildOverride ?: parent.renderWild,
            readAndDraw = plan.route == RefinementRoute.Paint && plan.placement != null,
            placement = plan.placement ?: app.inku.mobile.pipeline.PositionNotation.Words,
            parentHistoryId = parent.historyId,
            saveHistory = false,
        )
    private fun toolChangePlan(
        parent: RefinementParent,
        option: app.inku.mobile.data.refinement.ToolChangeOption? = null,
    ) = RefinementPlan(
        element = null, route = RefinementRoute.RenderFromScore,
        catalogId = parent.catalogId, canvasAspect = parent.canvasAspect, seeds = parent.seeds,
        derivationKind = "tool_change", derivationMetadata = option?.metadata().orEmpty(), toolChange = option,
    )

    suspend fun toolChangeOptions(
        parent: RefinementParent,
        mode: app.inku.mobile.data.refinement.ToolChangeMode,
    ): List<app.inku.mobile.data.refinement.ToolChangeOption> {
        val source = pipeline.toolChangeSource(parent.ddl, parent.scoreJson, refinementRequest(parent, toolChangePlan(parent)))
        return app.inku.mobile.data.refinement.ToolChangePlanner.options(source, mode)
    }

    suspend fun renderToolChangeCandidate(
        parent: RefinementParent,
        option: app.inku.mobile.data.refinement.ToolChangeOption,
    ): Pair<RefinementPlan, PaintResult>? {
        val plan = toolChangePlan(parent, option)
        return pipeline.renderToolChange(option, refinementRequest(parent, plan))?.let { plan to it }
    }

    /** Redraw from the saved parent/tools at save time; candidate Score/DDL are never trusted. */
    suspend fun saveToolChangeCandidate(
        parentItem: HistoryItemEntity,
        option: app.inku.mobile.data.refinement.ToolChangeOption,
        elapsedMs: Long,
        historyVisibility: String?,
    ): HistoryItemEntity {
        val item = getHistoryById(parentItem.id)?.takeUnless { it.trashed }
            ?: error("tool parent was not found")
        val parent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        val source = pipeline.toolChangeSource(parent.ddl, parent.scoreJson, refinementRequest(parent, toolChangePlan(parent)))
        val fresh = option.copy(source = source)
        val (plan, result) = renderToolChangeCandidate(parent, fresh) ?: error("touch change could not be verified")
        return saveRefinementCandidate(
            result, plan, item.lineageNodeId, elapsedMs, historyVisibility,
            item.stage1Model, item.stage2Model, parent.description,
        )
    }

    /**
     * Puts a candidate the author picked into the ordinary history.
     *
     * 「選択したものだけを通常履歴へ保存し、保存だけではスターを付けない」(SPEC `:678`):
     * the star is not touched here, and [HistoryItemEntity.starred] is false for
     * every row this path writes -- the same value an ordinary drawing gets.
     */
    suspend fun saveRefinementCandidate(
        result: PaintResult,
        plan: RefinementPlan,
        parentNodeId: String?,
        elapsedMs: Long,
        historyVisibility: String? = null,
        stage1ModelId: String?,
        stage2ModelId: String?,
        sourceText: String? = null,
    ): HistoryItemEntity {
        val (savedStage1, savedStage2) = savedRefinementModels(stage1ModelId, stage2ModelId, plan.route)
        return saveResult(
            result = result,
            sourceText = sourceText,
            catalogId = plan.catalogId,
            canvasAspect = plan.canvasAspect,
            stage1ModelId = savedStage1,
            stage2ModelId = savedStage2,
            elapsedMs = elapsedMs,
            lineage = if (parentNodeId.isNullOrEmpty()) {
                LineageDeclaration()
            } else {
                LineageDeclaration(
                    parentNodeId = parentNodeId,
                    derivationKind = plan.derivationKind,
                    derivationMetadata = plan.derivationMetadata,
                )
            },
            historyVisibility = historyVisibility,
        )
    }

    // --- The phone's series -------------------------------------------------

    /** The colors one press on [workId] draws: up to [count] not seen in its series, chosen by the core. */
    internal suspend fun seriesColorOptions(workId: String, seriesKey: String, count: Int): SeriesOptions<SeriesColorOption> {
        val item = savedVariantParent(workId)
        val history = seriesHistory(item, seriesKey)
        val colors = savedColorSnapshot(item)
        val renderSeed = PaintSeeds.of(item).renderSeed
        val catalogs = ColorCatalogs.all.filter { it.id !in history.catalogs }.map { SeriesColorOption.Catalog(it.id, it.renderMap) }
        val saved = SavedColorArrangements.fromSaved(item.displaySvg, colors.colorMap, item.id)
        val arrangements = try {
            // Rendering an arrangement needs the seed of the saved work (`renderColorArrangementCandidate`).
            if (renderSeed == null) emptyList() else SeriesColors.unusedArrangements(history.arrangements, saved::page)
                .map { SeriesColorOption.Arrangement(it, colors.catalogId, saved.render(it, colors.catalogId).colorMap) }
        } catch (_: SavedVariantRefused) {
            emptyList()
        }
        val chosen = SeriesColors.choose(item.scoreJson, item.displaySvg, colors, renderSeed?.let { java.lang.Long.toUnsignedString(it) },
            catalogs + arrangements, history.looks, count)
        return SeriesOptions(item, chosen, tried = history.arrangements.isNotEmpty() || history.catalogs.size > 1)
    }

    internal suspend fun renderSeriesColor(item: HistoryItemEntity, option: SeriesColorOption): Pair<RefinementPlan, PaintResult> {
        val parent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        return when (option) {
            is SeriesColorOption.Catalog -> RefinementPlanner.plan(RefinementElement.Color, parent, option.catalogId)
                .let { it to renderRefinementCandidate(parent, it) }
            is SeriesColorOption.Arrangement -> renderColorArrangementCandidate(parent, option.index)
        }
    }

    /** The tools one press on [workId] draws the whole work with: up to [count] that no child of it has. */
    internal suspend fun seriesToolOptions(workId: String, seriesKey: String, count: Int): SeriesOptions<ToolChangeOption> {
        val item = savedVariantParent(workId)
        val used = seriesHistory(item, seriesKey).tools
        val parent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        val source = pipeline.toolChangeSource(parent.ddl, parent.scoreJson, refinementRequest(parent, toolChangePlan(parent)))
        return SeriesOptions(item, ToolChangePlanner.uniformChoice(source, used, count), tried = used.isNotEmpty())
    }

    /** Null when the core cannot verify the change. */
    internal suspend fun renderSeriesTool(item: HistoryItemEntity, option: ToolChangeOption): Pair<RefinementPlan, PaintResult>? =
        renderToolChangeCandidate(RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput)), option)

    /** Saves [result] as it was drawn, as the next work of [parentId]'s series. A redrawn Score keeps its parent's models. */
    internal suspend fun saveSeriesCandidate(
        parentId: String,
        plan: RefinementPlan,
        result: PaintResult,
        elapsedMs: Long,
        stage1ModelId: String?,
        stage2ModelId: String?,
    ): HistoryItemEntity {
        val parent = savedVariantParent(parentId)
        val (stage1, stage2) = if (plan.route == RefinementRoute.RenderFromScore) retainedModels(parent) else stage1ModelId to stage2ModelId
        return saveRefinementCandidate(result, plan, seriesNode(parent), elapsedMs, null, stage1, stage2,
            trimDescription(parent.sourceText ?: parent.originalInput))
    }

    /** [workId] to move things of. Nothing is written before [saveGrab]; a work that cannot be moved throws [GrabRefused]. */
    suspend fun grabDraft(workId: String): GrabDraft = withContext(Dispatchers.Default) {
        val item = getHistoryById(workId)?.takeUnless { it.trashed } ?: throw GrabRefused("saved_work_changed_or_unavailable")
        val parent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        pipeline.grabDraft(refinementRequest(parent, grabPlan(parent, emptyList())),
            compositionRecordsOf(listOf(workId))[workId] ?: app.inku.mobile.pipeline.WorkCompositionRecord.NONE)
    }

    /** The things that can be moved, and the one under [point] (fractions of the paper) within [reach] of its short side. */
    suspend fun grabUnits(draft: GrabDraft, point: Pair<Double, Double>?, reach: Double?): GrabFound =
        withContext(Dispatchers.Default) { draft.units(point, reach) }

    suspend fun grabLayers(draft: GrabDraft, instructions: List<Int>): GrabLayers =
        withContext(Dispatchers.Default) { pipeline.grabLayers(draft, instructions) }

    /** [draft] with [lines] moved. The draft itself stays as it was, to move the same thing from again. */
    suspend fun shiftGrab(draft: GrabDraft, lines: List<Int>, to: GrabTo): GrabShifted =
        withContext(Dispatchers.Default) { draft.shifted(lines, to) }

    /** Saves every move of [draft] as one new work of its parent's series. */
    suspend fun saveGrab(draft: GrabDraft): HistoryItemEntity = withContext(Dispatchers.Default) {
        if (draft.moveCount == 0) throw GrabRefused("unchanged")
        val item = savedVariantParent(draft.workId)
        val parent = RefinementParent.of(item, trimDescription(item.sourceText ?: item.originalInput))
        val started = System.currentTimeMillis()
        val result = pipeline.renderGrab(draft)
        saveSeriesCandidate(draft.workId, grabPlan(parent, draft.scene.moves), result, System.currentTimeMillis() - started, null, null)
    }

    private fun grabPlan(parent: RefinementParent, moves: List<GrabMove>) = RefinementPlan(
        element = null, route = RefinementRoute.RenderFromScore,
        catalogId = parent.catalogId, canvasAspect = parent.canvasAspect, seeds = parent.seeds,
        derivationKind = "layout_change", derivationMetadata = GrabScene.derivationMetadata(moves),
    )

    /** The composition [workId] shows, its own or the one it keeps from an ancestor; null when there is none. */
    internal suspend fun seriesCompositionOf(workId: String): JSONObject? = compositionRecordOf(savedVariantParent(workId)).source?.optJSONObject("answer")

    /** Whether [workId] kept the reading that other theses are asked for with. */
    internal suspend fun canProposeSeriesTheses(workId: String): Boolean = savedContextOf(workId)?.optJSONObject("description_ddl") != null

    /** Four theses for [workId]'s description, unlike the one it has. */
    internal suspend fun proposeSeriesTheses(workId: String, modelId: String): app.inku.mobile.pipeline.ProposedTheses {
        val item = seriesReadingParent(workId)
        val ask = app.inku.mobile.pipeline.CompositionTheses.ask(sourceTextOf(item), item.instructionLangResolved, savedContextOf(workId),
            seriesCompositionOf(workId)?.opt("thesis") as? String)
        return pipeline.proposeCompositionTheses(ask, modelId)
    }

    /**
     * Draws [workId]'s description again with [modelId]. It does not go
     * through [refinementRequest]: the studio's model comparison leaves out
     * the composition, the review and the sketch, and stays as it is.
     */
    internal suspend fun renderSeriesReading(
        workId: String,
        reading: SeriesReading,
        modelId: String,
        placement: app.inku.mobile.pipeline.PositionNotation,
    ): Pair<RefinementPlan, PaintResult> {
        val item = seriesReadingParent(workId)
        val edge = if (reading is SeriesReading.Composition) {
            seriesCompositionEdge(item, seriesCompositionOf(workId), reading.settings(modelId), descriptionLocked = false)
        } else emptyMap()
        val request = seriesReadingRequest(item, sourceTextOf(item), savedContextOf(workId), reading, modelId, placement)
        return seriesReadingPlan(item, request, reading, edge) to pipeline.paint(request)
    }

    /** Draws and saves [workId]'s words as [text], as the next work of its series. */
    internal suspend fun paintSeriesWords(workId: String, text: String, defaults: app.inku.mobile.pipeline.PaintRequest): HistoryItemEntity {
        val item = seriesReadingParent(workId)
        val request = seriesWordsRequest(item, trimDescription(text), defaults)
        return paint(
            description = request.description,
            catalogId = request.colorCatalogId,
            canvasAspect = request.canvasAspect,
            stage1ModelId = request.stage1Model,
            stage2ModelId = request.stage2Model,
            autoRepair = request.autoRepair,
            lineage = LineageDeclaration(seriesNode(item), DESCRIPTION_EDIT_KIND, mapOf("edited_from_history_id" to item.id)),
            instructionLang = request.instructionLang,
            uiLang = request.uiLang,
            sketch = request.sketch,
            parentHistoryId = request.parentHistoryId,
            renderWild = request.renderWild,
            readAndDraw = request.readAndDraw,
            descriptionComposition = request.descriptionComposition,
            descriptionReview = request.descriptionReview,
            kotei = request.kotei,
            placement = request.placement,
        )
    }

    /** A work whose words may be read again: its instructions do not stand in their place. */
    private suspend fun seriesReadingParent(workId: String): HistoryItemEntity = savedVariantParent(workId).also {
        if (isDescriptionLocked(it)) inkuError { strings -> strings.pipelineDdlAuthority }
        if (sourceTextOf(it).isEmpty()) inkuError { strings -> strings.refinementNeedsDescription }
    }

    private fun seriesNode(item: HistoryItemEntity): String = requireNotNull(item.lineageNodeId) { "saved_work_has_no_lineage_node" }

    private suspend fun seriesHistory(item: HistoryItemEntity, seriesKey: String): SeriesHistory {
        val node = seriesNode(item)
        // This projection carries a work's colors without its picture.
        val looks = database.phoneLibraryDao().listedSeriesWorkIds(seriesKey).chunked(500)
            .flatMap { database.historyDao().lockDdlOfHistories(it) }
            .map { row ->
                val look = SeriesLook.of(row.metadata)
                if (look.catalogId != null) look else look.copy(catalogId = getHistoryById(row.historyId)?.renderingCatalogId)
            }
        val edges = database.lineageDao().getEdgesByRootId(seriesKey).map { SeriesEdge(it.derivationKind, it.parentNodeId, it.metadataJson) }
        return SeriesHistory(looks, edges, node)
    }

    /**
     * Every new work row from a drawing passes [saveResult], so each one, a
     * child included, records this device and the build that saved it -- never
     * its parent's (2026-12-07). The pack import keeps the pack's values instead.
     */
    private suspend fun saveResult(result: PaintResult, catalogId: String, canvasAspect: String, stage1ModelId: String?, stage2ModelId: String?, elapsedMs: Long, historyInput: String? = null, lineage: LineageDeclaration = LineageDeclaration(), historyVisibility: String? = null, sourceText: String? = null, inputProvenance: CameraInputProvenance? = null, originalPhoto: File? = null, historyIdOverride: String? = null): HistoryItemEntity {
        val now = System.currentTimeMillis()
        val rowFacts = result.rowFactsJson?.let(::JSONObject)
        // The server writes every one of these as a string
        // (`db.py:2090-2097`), including the numeric ones.
        val renderSeedText = result.renderSeed?.let { java.lang.Long.toUnsignedString(it) }
        val renderMetadata = mergeInputProvenance(
            JSONObject(result.renderMetadataJson),
            inputProvenance ?: result.inputProvenance,
        )
        // Use the parent's durable migration marker even after a failed send.
        val parentNode = lineage.parentNodeId?.takeIf { it.isNotEmpty() }?.let { database.lineageDao().getNodeById(it) }
        inheritMigration(parentNode?.historyId ?: (renderMetadata.opt("parent_history_id") as? String), renderMetadata)
        val declaration = renderMetadata.optJSONArray("placement_indices")?.let { indices ->
            val parent = requireNotNull(database.historyDao().getById(renderMetadata.getString("parent_history_id")))
            val before = JSONObject(parent.renderMetadataJson).opt("stage1_model") as? String
            LineageDeclaration(requireNotNull(parent.lineageNodeId), "placement_change", mapOf(
                "indices" to List(indices.length()) { indices.getInt(it) },
                "model_before" to before, "model_after" to (renderMetadata.opt("stage1_model") as? String),
            ))
        } ?: lineage
        val renderMetadataJson = withRenderDevice(renderMetadata)
            .put("render_hash", result.renderHash)
            .put("render_hash_short", result.renderHashShort)
            .toString()
        // The resolved catalog ID cannot say whether the run was requested as auto.
        // Resumed runs only pass that resolved ID here, so prefer their saved request mode.
        val catalogMode = rowFacts?.optString("catalog_mode")?.takeIf { it.isNotBlank() && it != "null" }
            ?: result.managedHistoryLink?.contextJson
            ?.let { JSONObject(it).optJSONObject("host_options")?.optString("catalog_mode") }
            ?.takeIf { it.isNotBlank() }
            ?: result.managedHistoryReplay?.hostOptionsJson
                ?.let { JSONObject(it).optString("catalog_mode") }
                ?.takeIf { it.isNotBlank() }
            ?: if (catalogId == CatalogSelection.AUTO_ID) "auto" else "fixed"
        val historyId = historyIdOverride ?: result.pipelineView?.takeIf { result.managedHistoryLink != null }
            ?.let(::pipelineHistoryId) ?: pipeline.newHistoryId()
        database.historyDao().getById(historyId)?.let { saved ->
            check(saved.normalizedDdl == result.normalizedDdl && saved.renderHash == result.renderHash &&
                saved.displaySvg == result.displaySvg) {
                "pipeline_history_identity_conflict"
            }
            originalPhoto?.let { originalPhotos.persist(historyId, it) }
            return saved
        }
        val originalInput = historyInput ?: result.originalInput
        // `source_text` if there is one, `input` if there is not, and the
        // description hash is taken from whichever it was (`db.py:2049-2051`).
        // Hashing `original_input` instead would give a batch line a different
        // identity from the same prose typed by hand.
        val descriptionSource = rowFacts?.optString("source_text") ?: sourceText ?: originalInput
        val nodeId = newLineageId()
        // The server decides all of this before it creates any row, so a
        // rejected declaration leaves the history table untouched too.
        val write = LineagePlanner.plan(
            nodeId = nodeId,
            edgeId = newLineageId(),
            historyId = historyId,
            at = now,
            descriptionHash = rowFacts?.optString("description_hash") ?: pipeline.descriptionHash(descriptionSource),
            renderHash = result.renderHash,
            historyVisibility = historyVisibility,
            declaration = declaration,
            parentNode = parentNode,
        )
        val item = HistoryItemEntity(
            id = historyId,
            createdAt = now,
            updatedAt = now,
            originalInput = originalInput,
            normalizedDdl = result.normalizedDdl,
            ddlSourceOrigin = result.ddlSourceOrigin,
            scoreJson = result.scoreJson,
            displaySvg = result.displaySvg,
            stage1Model = recordedModel(rowFacts, "stage1_model", stage1ModelId),
            stage2Model = recordedModel(rowFacts, "stage2_model", stage2ModelId),
            renderMetadataJson = renderMetadataJson,
            renderHash = result.renderHash,
            renderHashShort = result.renderHashShort,
            colorCatalogId = renderMetadata.optString("catalog_id").ifBlank { catalogId },
            catalogMode = catalogMode,
            canvasAspect = renderMetadata.optString("canvas_aspect_id").ifBlank { canvasAspect },
            starred = false,
            trashed = false,
            elapsedMs = elapsedMs,
            tokenMetadataJson = null,
            thumbnailPath = null,
            thumbnailWidth = null,
            thumbnailHeight = null,
            lineageNodeId = nodeId,
            renderSeed = renderSeedText,
            compositionSeed = result.compositionSeed?.toString(),
            interpretationSeed = result.interpretationSeed,
            variationAmplitude = rowFacts?.opt("variation_amplitude")?.takeUnless { it === JSONObject.NULL }?.toString(),
            variationSeed = rowFacts?.opt("variation_seed")?.takeUnless { it === JSONObject.NULL }?.toString(),
            seedText = result.seedText,
            instructionLangRequested = result.instructionLangRequested,
            instructionLangResolved = result.instructionLangResolved,
            sourceText = rowFacts?.optString("source_text") ?: sourceText,
            // 写生 (Stage 0.5), as the drawing reported it. The prose and the
            // grain are absent on a run whose layer fell back; the state is
            // written on every path, and it is the only trace that fallback
            // leaves (`render.py:1917-1922`).
            sketchText = result.sketchText,
            sketchGrain = result.sketchGrain,
            sketchState = result.sketchState,
            drawRoute = result.drawRoute,
            sketchRequested = result.sketchRequested,
            compositionRequested = result.compositionRequested,
            koteiRequested = result.koteiRequested,
        ).withRenderedWild(result)
        // One transaction, and the edge after the node: the edge points at a
        // child that has to exist first. A failing edge takes the node and the
        // history row down with it, the way the server's rollback does.
        val photoExisted = originalPhotos.savedPhoto(historyId) != null
        val attachedPhoto = originalPhoto?.let { originalPhotos.persist(historyId, it) }
        try {
            when {
                result.managedCanvasFit != null -> sharedPipelineStore.saveCanvasFitHistory(item, write, result.managedCanvasFit)
                result.managedHistoryLink != null -> sharedPipelineStore.saveManagedHistory(item, write, result.managedHistoryLink)
                result.managedToolChange != null -> sharedPipelineStore.saveManagedToolHistory(item, write, result.managedToolChange)
                result.managedMove != null -> sharedPipelineStore.saveManagedMoveHistory(item, write, result.managedMove)
                result.managedGroundVariant != null -> sharedPipelineStore.saveManagedGroundVariantHistory(item, write, result.managedGroundVariant)
                result.managedHistoryReplay != null -> sharedPipelineStore.saveManagedReplayHistory(item, write, result.managedHistoryReplay)
                else -> database.withTransaction {
                    database.historyDao().insert(item)
                    database.lineageDao().insertNode(write.node)
                    write.edge?.let { database.lineageDao().insertEdge(it) }
                }
            }
        } catch (error: Throwable) {
            // Cancellation can race a committed transaction; keep any committed row's photo.
            if (attachedPhoto != null && !photoExisted) {
                kotlinx.coroutines.withContext(kotlinx.coroutines.NonCancellable) {
                    if (database.historyDao().getById(historyId) == null) originalPhotos.deleteSaved(historyId)
                }
            }
            throw error
        }
        scheduleThumbnailGeneration(item.id, result.displaySvg)
        return item
    }

    data class ThumbnailBackfillBatch(val scanned: Int, val refreshed: Int)

    suspend fun backfillMissingThumbnails(limit: Int = 8, offset: Int = 0): ThumbnailBackfillBatch {
        val items = database.historyDao().listMissingThumbnails("%$thumbnailVersionSuffix", limit, offset)
        var refreshed = 0
        items.forEach { item ->
            val thumbnail = createHistoryThumbnail(item.displaySvg) ?: return@forEach
            if (attachThumbnail(item.id, thumbnail)) refreshed++
        }
        return ThumbnailBackfillBatch(items.size, refreshed)
    }

    private fun scheduleThumbnailGeneration(id: String, svgText: String) {
        thumbnailScope.launch {
            val thumbnail = createHistoryThumbnail(svgText) ?: return@launch
            attachThumbnail(id, thumbnail)
        }
    }

    /**
     * Points the row at its thumbnail. A work deleted while the thumbnail was
     * being drawn (a headless run that keeps no history does exactly that)
     * updates no row, and a file no row shows is removed rather than left.
     */
    private suspend fun attachThumbnail(id: String, thumbnail: ThumbnailInfo): Boolean {
        val history = database.historyDao()
        val previous = history.thumbnailPathOf(id)
        val updated = history.updateThumbnail(
            id = id,
            path = thumbnail.path,
            width = thumbnail.width,
            height = thumbnail.height,
            updatedAt = System.currentTimeMillis(),
        )
        if (updated == 0 && history.countWithThumbnail(thumbnail.path) == 0) {
            File(thumbnail.path).delete()
        }
        // The file this one replaced, once no work points at it: a format
        // change draws every thumbnail again, and the old files were left behind.
        if (updated != 0 && previous != null && previous != thumbnail.path && history.countWithThumbnail(previous) == 0) {
            File(previous).takeIf { isAppThumbnail(it) }?.delete()
        }
        return updated != 0
    }

    /** Deletes the earlier-format thumbnails left behind ([staleThumbnailFiles]); returns how many. */
    suspend fun removeStaleThumbnails(): Int = withContext(Dispatchers.IO) {
        val root = File(context.filesDir, "thumbnails")
        val referenced = database.historyDao().thumbnailPaths()
            .mapNotNull { runCatching { File(it).canonicalPath }.getOrNull() }
            .toSet()
        staleThumbnailFiles(
            files = root.listFiles()?.toList().orEmpty(),
            referenced = referenced,
            currentSuffix = thumbnailVersionSuffix,
            cutoffMillis = System.currentTimeMillis() - STALE_THUMBNAIL_AGE_MS,
        ).count { it.delete() }
    }

    suspend fun setStarred(id: String, starred: Boolean) {
        database.historyDao().setStarred(id, starred, System.currentTimeMillis())
    }

    suspend fun workPlaceBoxes(item: HistoryItemEntity): String =
        pipeline.workPlaceBoxes(item, compositionRecordOf(item))

    suspend fun applyWorkPlaceMove(item: HistoryItemEntity, chunk: String, at: String): app.inku.mobile.pipeline.WorkPlaceMove =
        pipeline.applyWorkPlaceMove(item, chunk, at, compositionRecordOf(item))

    private suspend fun savedContextOf(historyId: String): JSONObject? = runCatching {
        readManagedHistory(AndroidWorkPipeline.OWNER_ID, historyId)?.forkContextJson?.let(::JSONObject)
    }.getOrNull()

    /**
     * [item]'s composition record as the Swift host's `compositionRecord`
     * assembles it: storage facts along the lineage up to the root, with the
     * core's `walk` deciding what is inherited.
     */
    suspend fun compositionRecordOf(item: HistoryItemEntity): app.inku.mobile.pipeline.WorkCompositionRecord {
        val records = app.inku.mobile.pipeline.CompositionRecords
        val context = savedContextOf(item.id)
        val savedConfig = context?.optJSONObject("config")
        val start = item.lineageNodeId
            ?: return app.inku.mobile.pipeline.WorkCompositionRecord(records.ownRecord(context, null), null, null, savedConfig)
        val lineage = database.lineageDao()
        val nodes = org.json.JSONArray()
        val seen = mutableSetOf<String>()
        var own: JSONObject? = null
        var ownKind: String? = null
        var nodeId: String? = start
        while (nodeId != null && seen.add(nodeId)) {
            val node = lineage.getNodeById(nodeId) ?: break
            val edge = lineage.getEdgeByChildId(nodeId)
            val linked = node.historyId?.let { database.historyDao().getById(it) }
            val record = records.ownRecord(node.historyId?.let { savedContextOf(it) }, edge?.derivationKind)
            if (nodeId == start) {
                own = record
                ownKind = edge?.derivationKind
            }
            nodes.put(
                records.walkNode(
                    nodeId = nodeId,
                    historyId = node.historyId,
                    at = node.at,
                    state = node.state,
                    readable = linked != null && !linked.trashed && node.state == "active",
                    parentNodeId = edge?.parentNodeId,
                    derivationKind = edge?.derivationKind,
                    ddl = linked?.normalizedDdl,
                    composition = record,
                    metadata = edge?.let { runCatching { JSONObject(it.metadataJson) }.getOrNull() } ?: JSONObject(),
                ),
            )
            nodeId = edge?.parentNodeId
        }
        val inheritedFrom = records.inheritedHistoryId(NativePipelineBridge::compositionRules, start, nodes)
        val inheritedRecord = inheritedFrom?.let { savedContextOf(it) }
            ?.optJSONObject("description_ddl")?.optJSONObject("composition")
        return app.inku.mobile.pipeline.WorkCompositionRecord(own, inheritedRecord, ownKind, savedConfig)
    }

    suspend fun getAnnotation(historyId: String): app.inku.mobile.data.db.WorkAnnotationEntity? =
        database.workAnnotationDao().get(historyId)

    fun observeAnnotation(historyId: String): kotlinx.coroutines.flow.Flow<app.inku.mobile.data.db.WorkAnnotationEntity?> =
        database.workAnnotationDao().observe(historyId)

    suspend fun saveAnnotation(historyId: String, note: String?, forRevision: Boolean) {
        val normalized = app.inku.mobile.data.db.normalizeAnnotationNote(note)
        if (normalized == null && !forRevision) {
            database.workAnnotationDao().delete(historyId)
        } else {
            database.workAnnotationDao().upsert(
                app.inku.mobile.data.db.WorkAnnotationEntity(
                    historyId = historyId,
                    note = normalized,
                    forRevision = forRevision,
                    updatedAt = System.currentTimeMillis(),
                ),
            )
        }
    }

    suspend fun trash(id: String) {
        database.historyDao().setTrashed(id, true, System.currentTimeMillis())
    }

    suspend fun restore(id: String) {
        database.historyDao().setTrashed(id, false, System.currentTimeMillis())
    }

    /**
     * Deletes one work for good, as the server's `HistoryPermanentDeleteWriter`
     * does: in the same transaction its lineage node becomes a tombstone and
     * the edges touching it lose their metadata, but for what a child that
     * stays was made by (`metadataKeptForChild`). The node keeps its place, so
     * its children still count their generation from the root, and the planner
     * refuses it as a parent. Deleting only the row left an `active` node
     * pointing at nothing.
     *
     * The original photo goes with the work, and so does the thumbnail unless
     * another row drawn to the same render hash still shows it.
     * With [requireTrashed], only a work still in the trash can be removed.
     */
    suspend fun deleteHistoryPermanently(id: String, requireTrashed: Boolean = false): Boolean {
        val link = database.sharedPipelineDao().getAnyHistoryLink(id)
        data class Deletion(val thumbnailPath: String?)

        suspend fun remove(allowDraftCleanup: Boolean): Deletion? = database.withTransaction {
            val history = database.historyDao()
            val trashed = history.trashedOf(id)
            if (requireTrashed && trashed != true) return@withTransaction null
            val nodeId = history.lineageNodeIdOf(id)
            val thumbnailPath = history.thumbnailPathOf(id)
            if (nodeId != null) {
                database.lineageDao().tombstoneNode(nodeId, System.currentTimeMillis())
                emptyEdgeMetadataTouching(database.openHelper.writableDatabase, nodeId)
            }
            database.workAnnotationDao().delete(id)
            history.deletePermanently(id)
            // As the server: the link exists only so the work can be forked, and the work is going.
            // Left behind, it kept the work's fork inputs and failed a later import of the same work.
            SavedContextStorage.deleteHistoryLinks(database.openHelper.writableDatabase, listOf(id))
            if (trashed != null && allowDraftCleanup && link != null) {
                sharedPipelineStore.discardUnlinkedDraftInTransaction(link.ownerId, link.variationId,
                    revision = link.revision, excludedHistoryId = id)
            }
            Deletion(thumbnailPath?.takeIf { history.countWithThumbnail(it) == 0 })
        }
        val deletion = if (link == null) {
            remove(false)
        } else {
            val (idle, result) = pipeline.withIdleVariation(link.variationId, { false to null }, link.ownerId) {
                true to remove(true)
            }
            if (idle) result else remove(false)
        } ?: return false
        originalPhotos.deleteSaved(id)
        deletion.thumbnailPath?.let { path ->
            File(path).takeIf { isAppThumbnail(it) }?.delete()
        }
        return true
    }

    private fun isAppThumbnail(file: File): Boolean = runCatching {
        val root = File(context.filesDir, "thumbnails").canonicalFile
        file.canonicalFile.path.startsWith(root.path + File.separator)
    }.getOrDefault(false)

    private fun modelSpec(modelId: String): ModelDownloadSpec {
        return DefaultModelDownloads.all.firstOrNull { it.modelId == modelId }
            ?: error("Unknown model: $modelId")
    }

    private fun parseModelIds(value: String): List<String> = ProviderSettingsCodec.parseModelIds(value)

    /**
     * The whole picture on white, in the paper's own proportions: a tile that crops it finds no margin.
     * Named by the picture: a render hash does not tell two color arrangements of a work apart.
     */
    private fun createHistoryThumbnail(svgText: String): ThumbnailInfo? {
        return runCatching {
            val artwork = artworkRasterizer.rasterize(
                svgText,
                targetWidth = THUMBNAIL_LONG_SIDE_PX,
                targetHeight = THUMBNAIL_LONG_SIDE_PX,
            )
            val (width, height) = artwork.width to artwork.height
            val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bitmap)
            canvas.drawColor(android.graphics.Color.WHITE)
            canvas.drawBitmap(artwork, 0f, 0f, null)
            artwork.recycle()

            val dir = File(context.filesDir, "thumbnails").also { it.mkdirs() }
            val file = File(dir, "svg-${sha256(svgText)}$thumbnailVersionSuffix")
            FileOutputStream(file).use { out ->
                bitmap.compress(Bitmap.CompressFormat.WEBP_LOSSY, 86, out)
            }
            bitmap.recycle()
            ThumbnailInfo(file.absolutePath, width, height)
        }.getOrNull()
    }

    private data class ThumbnailInfo(val path: String, val width: Int, val height: Int)

}

internal fun refinementColorSnapshot(parent: RefinementParent, plan: RefinementPlan) =
    if (plan.workColorSnapshotOverride != null) {
        plan.workColorSnapshotOverride
    } else if (plan.route == RefinementRoute.RenderFromScore && plan.catalogId == parent.catalogId) {
        parent.workColorSnapshot
    } else {
        null
    }

private const val THUMBNAIL_LONG_SIDE_PX = 512

/** The plugin packages' directory under `filesDir`, named as Swift names it beside its database. */
internal const val PLUGIN_PACKAGES_DIRECTORY = "plugin-packages"

/** `plugin_settings` key of the bundled plugin package switch. */
private const val BUNDLED_PLUGIN_SETTING_KEY = "bundled:$BUNDLED_PLUGIN_PACKAGE:enabled"

/**
 * Thumbnail files of an earlier format that no row points at and that were
 * not written just now. Only earlier formats are candidates: a row still on
 * one is always drawn again, so its old file is never needed, while a
 * current-format file may be one being attached right now, or one another
 * database points at -- an instrumented test's in-memory one shares this
 * directory with the app's.
 */
internal fun staleThumbnailFiles(
    files: List<File>,
    referenced: Set<String>,
    currentSuffix: String,
    cutoffMillis: Long,
): List<File> = files.filter { file ->
    file.isFile && !file.name.endsWith(currentSuffix) && file.lastModified() < cutoffMillis &&
        runCatching { file.canonicalPath }.getOrNull() !in referenced
}

private const val STALE_THUMBNAIL_AGE_MS = 10 * 60_000L

/** Ended runs whose stored execution can go; `needs_user_edit` can still be continued. */
private val SETTLED_EXECUTION_PHASES = setOf("completed", "failed", "cancelled")

internal fun HistoryItemEntity.withRenderedWild(result: PaintResult): HistoryItemEntity =
    copy(renderWild = JSONObject(result.renderMetadataJson).opt("render_wild") as? Boolean)

/**
 * The device and build that drew a work (2026-12-07), written over whatever
 * [metadata] carries. The Server writes `server` and its build the same way;
 * the number is text, as the work pack carries it.
 */
internal fun withRenderDevice(metadata: JSONObject, buildNumber: Int = BuildConfig.BUILD_NUMBER): JSONObject =
    metadata.put("render_platform", "android").put("render_build_number", buildNumber.toString())

internal fun recordedModel(row: JSONObject?, key: String, fallback: String?): String? =
    if (row == null) fallback else row.opt(key) as? String

internal fun retainedModels(parent: HistoryItemEntity): Pair<String?, String?> = parent.stage1Model to parent.stage2Model

internal fun savedRefinementModels(stage1: String?, stage2: String?, route: RefinementRoute): Pair<String?, String?> {
    if (route == RefinementRoute.RenderFromScore) return stage1 to stage2
    val model = if (stage1 == null && stage2 == null) null else drawingModelOf(stage1.orEmpty(), stage2.orEmpty())
    return model to model
}

internal fun refinementModel(overrideModel: String?, recorded: String, selected: String?, route: RefinementRoute): String =
    overrideModel?.takeIf { it.isNotBlank() } ?: recorded.takeIf { it.isNotBlank() }
        ?: if (route == RefinementRoute.RenderFromScore) recorded
        else selected?.takeIf { it.isNotBlank() } ?: app.inku.mobile.llm.ModelRoutingDefaults.stage1
