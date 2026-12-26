package app.inku.mobile.pipeline

import app.inku.mobile.BuildConfig

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.db.renderingCatalogId

import android.util.Log
import app.inku.mobile.data.DdlSource
import app.inku.mobile.data.db.ManagedHistoryLinkInput
import app.inku.mobile.data.db.ManagedHistoryRead
import app.inku.mobile.data.db.ManagedHistoryReplayInput
import app.inku.mobile.data.db.ManagedGroundVariantInput
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.cameraInputProvenance
import app.inku.mobile.data.model.workDrawnCatalogId
import app.inku.mobile.data.refinement.SeedFactory
import app.inku.mobile.data.refinement.GroundVariants
import app.inku.mobile.data.refinement.SharedSavedVariants.rawObjectValue
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.render.AndroidRenderHost
import app.inku.mobile.render.SvgRenderer
import app.inku.mobile.render.SvgOutputLimit
import app.inku.mobile.render.srgbColorProfile
import app.inku.mobile.ui.i18n.InkuFailure
import java.math.BigInteger
import java.security.MessageDigest
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

class PipelineInteractionRequired(val view: PipelineView) :
    IllegalStateException("pipeline interaction required: ${view.phaseTag}")

internal fun replayWild(chosen: Boolean?, parent: app.inku.mobile.data.db.HistoryItemEntity?): Boolean =
    chosen ?: parent?.drawnWild ?: false

internal fun parentColorRecord(item: HistoryItemEntity): ParentColorRecord {
    val colors = runCatching { JSONObject(item.renderMetadataJson).optJSONObject("render_color_map") }.getOrNull()
    return ParentColorRecord(
        catalogId = workDrawnCatalogId(item.renderMetadataJson, item.colorCatalogId),
        colorMap = colors?.takeIf { it.length() > 0 }?.let { map ->
            map.keys().asSequence().associateWith { map.get(it).toString() }
        },
        labelCatalogId = item.renderingCatalogId,
    )
}

/** App-facing coordinator. Rust owns all authoring and compilation decisions. */
class AndroidWorkPipeline(
    private val binding: SharedPipelineBinding = NativePipelineBridge,
    modelProvider: ModelProvider,
    commitStore: PipelineCommitStore,
    executionStore: PipelineExecutionStore,
    private val readHistory: suspend (String) -> ManagedHistoryRead?,
    private val legacyRenderer: SvgRenderer = AndroidRenderHost(),
    /** The installed plugin packages and the ids the author switched off, read for each run. */
    private val plugins: suspend () -> PluginInstallation = { PluginInstallation.DEFAULT },
    /** Told which model call a run waits on (see [SharedPipelineHost]). */
    onProviderAttempt: (executionId: String, attempt: ProviderAttempt?) -> Unit = { _, _ -> },
    onRunProgress: (executionId: String, progress: RunProgress?) -> Unit = { _, _ -> },
    private val pinModelSession: (PipelineModelSelection) -> PipelineModelSelection = { it },
    /**
     * Saves a drawing made before a run's holes are completed, or one a run
     * stopped with (the server's safe performance). The work it saves is the
     * one [PaintResult.pipelineView] names; saving it again finds that work.
     */
    private val saveSafePerformance: suspend (PaintResult) -> Unit = {},
    private val readSvgLimitBytes: suspend () -> Long = { SvgOutputLimit.DEFAULT_BYTES },
    /** The review drawing's PNG at exactly that size, or null (`draw_image_review`). */
    private val imageReviewPng: (svg: String, width: Int, height: Int) -> ByteArray? = ::reviewDrawingPng,
    /** Told what a run has read and written after each of its steps ([DrawingMaterial]). */
    private val onDrawingMaterial: ((DrawingMaterial) -> Unit)? = null,
) {
    private val configBuilder = SharedPipelineConfigBuilder(binding)
    /** Why the last attempt of each action failed, until the host records it. */
    private val failureDetails = java.util.concurrent.ConcurrentHashMap<String, String>()
    /** The photo and review drawing of a run written from an image, while it runs. */
    private val images = PipelineImageStore()
    private val providerEffect = SingleAttemptModelEffectProvider(
        modelProvider,
        onFailure = { actionId, _, detail, _ ->
            if (detail != null) failureDetails[actionId] = detail else failureDetails.remove(actionId)
        },
        images = images,
    )
    private val host = SharedPipelineHost(
        binding = binding,
        providerEffect = providerEffect,
        images = images,
        imageReview = ImageReviewPort { snapshotBytes, hostContextJson, maxSvgBytes ->
            imageReviewDrawing(snapshotBytes, hostContextJson, maxSvgBytes)
        },
        failureDetail = { actionId -> failureDetails.remove(actionId) },
        commitStore = commitStore,
        executionStore = executionStore,
        maxEffectSteps = configBuilder.policy.maximumEffectSteps,
        onProviderAttempt = onProviderAttempt,
        onRunProgress = onRunProgress,
        readSvgLimitBytes = readSvgLimitBytes,
        safePerformance = object : SafePerformancePort {
            override fun renderCommand(view: PipelineView): PipelineCommand.Render? {
                val context = JSONObject(view.hostContextJson)
                val hostOptions = context.optJSONObject("host_options") ?: return null
                val colors = context.optJSONObject("color_maps")?.stringMaps() ?: return null
                return configBuilder.renderCommand(
                    colors,
                    view,
                    hostOptions.optionalUnsignedLong("render_seed"),
                    hostOptions.optBoolean("wild", false),
                )
            }

            override suspend fun save(view: PipelineView) {
                val resultOptions = JSONObject(view.hostContextJson).optJSONObject("result_options")
                // A refinement candidate is not a work until the author keeps it.
                if (resultOptions?.optBoolean("save_history", true) == false || resultOptions?.has("placement_indices") == true) return
                saveSafePerformance(project(view, safePerformance = true))
            }
        },
        onSnapshot = onDrawingMaterial?.let { told ->
            { snapshot, sketch, hostContextJson, drawn ->
                // A refinement candidate has no drawing page.
                if (JSONObject(hostContextJson).optJSONObject("result_options")?.optBoolean("save_history", true) != false) {
                    val request = if (drawn) null else runCatching { assemblyRequest(snapshot, hostContextJson) }.getOrNull()
                    told(drawingMaterialOf(snapshot, sketch, request))
                }
            }
        },
    )
    private val authoring = SharedAuthoringPipeline(host, configBuilder)

    internal suspend fun <T> withIdleVariation(variationId: String, busy: (String) -> T, ownerId: String = OWNER_ID, block: suspend () -> T): T =
        host.withIdleVariation(ownerId, variationId, busy, block)

    internal suspend fun placementEditor(source: String, request: PaintRequest): PlacementEditor {
        val active = request.executionId?.let { host.executionContext(OWNER_ID, it) }
        val parent = request.parentHistoryId?.let { readHistory(it) }
        val context = (active?.snapshotJson ?: parent?.forkContextJson)?.let(::JSONObject)
        val config = active?.configJson?.let(::JSONObject)
            ?: JSONObject(prepare(request, false, source).request.config.configJson)
        config.remove("reposition")
        val input = JSONObject().put("source", source).put("config", config)
        for (name in listOf("placement_record", "completion_ranges", "description_ddl", "laws_basis")) {
            input.put(name, context?.optJSONObject(name))
        }
        request.placementRecordJson?.let {
            input.put("placement_record", JSONObject(it))
            input.remove("completion_ranges")
        }
        parent?.history?.let { input.put("migration_placement", JSONObject(it.renderMetadataJson).optJSONObject("migration_placement")) }
        return PlacementEditor(input, binding)
    }

    suspend fun pluginEditorAnalysis(source: String, language: String, executionId: String?, historyId: String?, imported: List<ImportedPluginDefinition>): JSONObject {
        val execution = executionId?.let { host.pluginSnapshotBytes(OWNER_ID, it) }
        val history = if (execution == null) historyId?.let { readHistory(it) } else null
        val kind = when { execution != null -> "execution"; history?.forkContextJson != null -> "saved"; else -> "new" }
        val context = configBuilder.workPluginContext(kind, language, plugins(), imported,
            contextBytes = history?.forkContextJson, snapshotBytes = execution)
        val input = JSONObject().put("source", source).put("language", language)
        listOf("definitions", "summaries", "locks", "compiler", "enabled", "disabled", "plugin_names")
            .forEach { input.put(it, context.get(it)) }
        return JSONObject(NativePipelineBridge.pluginCalls(input.toString().toByteArray()).decodeToString())
    }

    /** Four theses for the description of [ask], written by [modelId] over the connection a drawing uses. */
    internal suspend fun proposeCompositionTheses(ask: JSONObject, modelId: String): ProposedTheses =
        CompositionTheses.propose(ask) { action ->
            val models = pinModelSession(PipelineModelSelection(modelId, modelId, stage1MaxTokens = CompositionTheses.MAX_TOKENS))
            val answer = JSONObject(providerEffect.perform(action.toString(), models))
            if (answer.optString("tag") != "normalized_ddl_generated") {
                val detail = failureDetails.remove(action.getJSONObject("identity").getString("action_id"))
                val failure = answer.optString("failure")
                throw InkuFailure { it.refinementFailed + it.pipelineFailureCause(failure, 1, detail) }
            }
            answer.getString("response")
        }

    suspend fun paint(request: PaintRequest): PaintResult {
        val run = prepare(request, descriptionFlow = true)
        val outcome = authoring.startDescription(run.request)
        return readyResult(outcome)
    }

    suspend fun interpret(request: PaintRequest): InterpretResult {
        val run = prepare(request, descriptionFlow = true)
        val view = authoring.startDescriptionView(run.request)
        if (view.phaseTag != "score_ready" && view.phaseTag != "completed") {
            throw PipelineInteractionRequired(view)
        }
        val ddl = view.visibleDdl ?: throw PipelineHostException("visible_ddl_unavailable")
        val sketch = savedSketchResult(view.sketch)
        return InterpretResult(
            originalInput = request.originalText,
            normalizedDdl = ddl,
            instructionLangRequested = run.instructionLangRequested,
            instructionLangResolved = run.instructionLangResolved,
            sketchText = sketch.text,
            sketchGrain = null,
            sketchState = sketch.state,
            executionId = view.executionId,
        )
    }

    /**
     * Writes a work's DDL from a photo (SPEC §12.6.6) and commits it: the
     * catalog chosen from the photo when asked, the DDL written, drawn beside
     * the photo and reviewed. The run is DDL-authoritative and has no
     * description; it is drawn and saved by [composeFromDdl] with its
     * execution, on the paper nearest the photo's ratio, fitted. The photo
     * and the review drawing are held only while the run writes.
     */
    suspend fun interpretImage(request: PaintRequest, image: PreparedImageDdlInput): InterpretResult {
        // Any paper, as on the iPhone and the server: the nearest is only what "match the image" picks.
        require(request.canvasFit == "contain") { "An image run fits its drawing to the paper." }
        val run = prepare(request, descriptionFlow = false, text = "", imageReview = true)
        images.put(image.jpeg, image.reference)
        var executionId: String? = null
        try {
            val view = authoring.startImageView(run.request, image.authoringJson().toString())
            executionId = view.executionId
            if (view.phaseTag != "score_ready" && view.phaseTag != "completed") {
                throw PipelineInteractionRequired(view)
            }
            return InterpretResult(
                originalInput = request.originalText,
                normalizedDdl = view.visibleDdl ?: throw PipelineHostException("visible_ddl_unavailable"),
                instructionLangRequested = run.instructionLangRequested,
                instructionLangResolved = run.instructionLangResolved,
                sketchText = null,
                sketchGrain = null,
                sketchState = "off",
                executionId = view.executionId,
            )
        } finally {
            images.remove(image.reference.sha256)
            executionId?.let { id ->
                runCatching { images.release(JSONObject(host.snapshotJson(OWNER_ID, id)).optJSONObject("image_ddl")) }
            }
        }
    }

    /** The delivered Score as it will be put together, or null when one line draws it all. */
    private fun assemblyRequest(snapshot: JSONObject, hostContextJson: String): String? {
        if (snapshot.optJSONObject("phase")?.optString("tag") != "score_ready" || (scoreInstructions(snapshot) ?: 0) < 2) return null
        val context = JSONObject(hostContextJson)
        val host = context.requiredObject("host_options")
        val delivery = snapshot.requiredObject("delivery")
        val render = configBuilder.renderCommand(context.requiredObject("color_maps").stringMaps(),
            delivery.requiredObject("compiler_options"), host.optionalUnsignedLong("render_seed"), host.optBoolean("wild", false))
        return lineAnimationRequest(snapshot.requiredObject("document"), snapshot.requiredObject("config"),
            JSONObject(render.optionsJson), JSONObject(render.clipJson), delivery.requiredObject("score"), savedSvg = "")
    }

    /** What the core reads of a work's row to draw it again. */
    private fun savedDrawingFacts(item: HistoryItemEntity): JSONObject {
        val metadata = JSONObject(item.renderMetadataJson)
        return JSONObject().put("render_seed", item.renderSeed)
            .put("composition_seed", item.compositionSeed).put("render_wild", item.renderWild)
            .put("catalog_id", item.colorCatalogId).put("render_canvas_aspect", item.canvasAspect)
            .put("render_color_catalog_id", metadata.opt("render_color_catalog_id"))
            .put("render_canvas_aspect_id", metadata.opt("render_canvas_aspect_id"))
            .put("render_color_map", metadata.optJSONObject("render_color_map"))
    }

    /**
     * The same request for a saved work, from its own records (▶). Null for a
     * work whose context cannot say how it was drawn.
     */
    internal fun savedAssemblyRequest(work: HistoryItemEntity, forkContextJson: String): String? {
        val score = JSONObject(work.scoreJson)
        if ((score.optJSONArray("instructions")?.length() ?: 0) < 2) return null
        val inherit = savedWork(JSONObject().put("action", "read").put("bytes", forkContextJson).put("derivation_kind", "ddl_edit")
            .put("history", savedDrawingFacts(work))).optJSONObject("inherit") ?: return null
        val config = inherit.optJSONObject("config") ?: return null
        val options = inherit.optJSONObject("render_options") ?: return null
        val context = JSONObject(forkContextJson)
        val document = context.optJSONObject("document") ?: return null
        val clip = context.optJSONObject("render")?.optJSONObject("clip") ?: return null
        return lineAnimationRequest(document, config, options, clip, score, work.displaySvg)
    }

    /**
     * The PNG of the written DDL beside the photo, drawn with the work's own
     * colors and seed on the core's paper and size (server `review_drawing`).
     * Null when the core cannot draw it or the raster comes out another size.
     */
    private fun imageReviewDrawing(snapshotBytes: ByteArray, hostContextJson: String, maxSvgBytes: Long): JSONObject? {
        val snapshot = JSONObject(snapshotBytes.toString(Charsets.UTF_8))
        val context = JSONObject(hostContextJson)
        val request = configBuilder.imageReviewRequest(
            context.requiredObject("color_maps").stringMaps(),
            snapshot,
            context.requiredObject("host_options").optionalUnsignedLong("render_seed"),
            maxSvgBytes,
        )
        val answer = JSONObject(binding.imageReviewSvg(snapshotBytes, request.toString().encodeToByteArray()).toString(Charsets.UTF_8))
        val svg = answer.optString("svg").takeIf { answer.has("svg") && it.isNotEmpty() } ?: return null
        val payload = snapshot.requiredObject("action").requiredObject("payload")
        val width = payload.getInt("width")
        val height = payload.getInt("height")
        val png = imageReviewPng(svg, width, height) ?: return null
        val reference = PipelineImageReference.of(png, "image/png", width, height)
        images.put(png, reference)
        return reference.toJson()
    }

    /**
     * Draws edited DDL. Without an execution it starts a direct-DDL run. With
     * one, changed run options (models, colors, canvas, seeds, Wild,
     * language) fork a new variation from the saved policy. Otherwise the edit
     * is committed to the same execution; while a patch proposal waits the
     * core refuses it. Unchanged DDL is drawn without a commit, unless a patch
     * proposal still waits for an answer.
     */
    suspend fun composeFromDdl(
        ddl: String,
        rawRequest: PaintRequest,
        onProgress: suspend (ComposeFromDdlProgress) -> Unit = {},
    ): PaintResult {
        require(DdlSource.hasBody(ddl)) { "ddl_body_required" }
        val request = authoringRequest(rawRequest)
        onProgress(ComposeFromDdlProgress.Rendering)
        val existingId = request.executionId
        if (existingId == null) {
            val run = prepare(request, descriptionFlow = false, text = ddl)
            return composePrepared(ddl, run, request.recomposeMode)
        }

        val current = host.view(OWNER_ID, existingId)
        val stored = restoredRun(existingId)
        if (stored.resultOptions.optBoolean("allow_placement") || request.allowPlacement || request.placementRecordJson != null || request.recomposeMode != null || editRequiresFork(request, stored, current.visibleDdl, ddl)) {
            val inherit = activeInheritance(existingId, stored)
            val sourceParent = stored.resultOptions.optionalString("parent_history_id")?.let { readHistory(it)?.history }
            val sourceParentUnrecorded = when {
                stored.resultOptions.has("parent_models_unrecorded") -> stored.resultOptions.optBoolean("parent_models_unrecorded")
                sourceParent != null -> sourceParent.stage1Model.isNullOrBlank() && sourceParent.stage2Model.isNullOrBlank()
                stored.authoringContext.parentVariationId == null && stored.authoringContext.parentLegacyHistoryId == null -> true
                else -> false
            }
            val sourceModelsUnrecorded = unsavedParentModelsUnrecorded(JSONObject(stored.hostContextJson), sourceParentUnrecorded)
            val fork = prepare(
                request.copy(executionId = null),
                descriptionFlow = false,
                text = ddl,
                parentVariationId = current.variationId,
                inherited = InheritedRun(
                    config = stored.config,
                    renderSeed = stored.renderSeed,
                    instructionLang = stored.resultOptions.optionalString("instruction_lang_requested"),
                    uiLang = stored.resultOptions.optionalString("ui_lang"),
                    placementRecordJson = inherit.optJSONObject("placement_record")?.toString(),
                    completionRangesJson = inherit.optJSONObject("completion_ranges")?.toString(),
                    lawsRecordsJson = JSONObject().also { records ->
                        listOf("laws_layers", "laws_basis").forEach { name -> inherit.opt(name)?.takeUnless { it === JSONObject.NULL }?.let { records.put(name, it) } }
                    }.takeIf { it.length() > 0 }?.toString(),
                    imageDdlJson = inherit.optJSONObject("image_ddl")?.toString(),
                    inputProvenanceJson = if (inherit.optJSONObject("image_ddl") != null) stored.resultOptions.optJSONObject("input_provenance")?.toString() else null,
                    originalInput = if (inherit.optJSONObject("image_ddl") != null) stored.resultOptions.optString("original_input") else null,
                    parentModelsUnrecorded = sourceModelsUnrecorded,
                ),
            )
            return composePrepared(ddl, fork, request.recomposeMode)
        }
        val awaitingApproval = current.phaseTag == "awaiting_patch_approval"
        if (awaitingApproval && current.visibleDdl == ddl) throw PipelineInteractionRequired(current)
        val next = if (current.visibleDdl == ddl) {
            current
        } else {
            // The edit goes to the core as it is. While a proposal waits the
            // core refuses it, as it refuses the server's `author_ddl`: the
            // author answers the proposal, the host does not decline it for them.
            try {
                host.command(
                    OWNER_ID,
                    existingId,
                    PipelineCommand.CommitUserDdl(current.revision, ddl),
                    hostContextJson = activeEditorHostContext(stored, request),
                )
            } catch (error: PipelineHostException) {
                if (awaitingApproval) throw InkuFailure { it.pipelineAnswerProposalFirst }
                throw error
            }
        }
        if (next.phaseTag != "score_ready" && next.phaseTag != "completed") {
            if (next.phaseReason == "svg_output_too_large" && next.scoreJson != null) {
                val retried = host.command(OWNER_ID, existingId,
                    configBuilder.renderCommand(stored.config, next, stored.renderSeed, stored.wild))
                if (retried.phaseTag != "completed") throw PipelineInteractionRequired(retried)
                return project(retried)
            }
            throw PipelineInteractionRequired(next)
        }
        val rendered = authoring.renderReady(
            OWNER_ID,
            next,
            stored.config,
            stored.renderSeed,
            stored.wild,
        )
        return project(rendered)
    }

    /**
     * Selection and compilation share one prepared configuration and composition
     * seed. The work identity and seed are the server's (`pipeline_compat.py`):
     * the source's digest, and the composition seed or else the render seed.
     */
    private suspend fun composePrepared(
        ddl: String,
        run: PreparedRun,
        mode: RecomposeMode?,
    ): PaintResult {
        val selected = mode?.let {
            recomposeDdl(
                binding,
                ddl,
                run.request.config,
                it,
                workId = "sha256:" + sha256(ddl),
                migrationPlacement = run.request.migrationPlacementJson?.let(::JSONObject),
                placementRecord = run.request.placementRecordJson?.let(::JSONObject),
                seed = run.request.config.compositionSeed ?: run.request.renderSeed
                    ?: throw PipelineHostException("render_seed_required"),
                lawsLayersJson = run.request.lawsRecordsJson?.let { JSONObject(it).optJSONObject("laws_layers")?.toString() },
            )
        }
        val request = run.request.copy(
            text = selected?.sourceForDrawing() ?: ddl,
            placementRecordJson = selected?.placementRecordJson ?: run.request.placementRecordJson,
            allowPlacement = mode == null && run.request.allowPlacement,
        )
        return readyResult(authoring.startDirectDdl(request)).copy(recomposition = selected?.info)
    }

    /**
     * Approves the proposal the author saw: its revision and digest go to the
     * core as shown, so a proposal that changed since is refused rather than
     * approved in its place (web `controller.ts`).
     */
    suspend fun approvePatch(executionId: String, expectedRevision: String, proposalDigest: String): PaintResult {
        val next = host.command(
            OWNER_ID,
            executionId,
            PipelineCommand.ApprovePatch(expectedRevision, proposalDigest),
        )
        if (next.phaseTag != "score_ready" && next.phaseTag != "completed") {
            throw PipelineInteractionRequired(next)
        }
        val stored = restoredRun(executionId)
        return project(authoring.renderReady(OWNER_ID, next, stored.config, stored.renderSeed, stored.wild))
    }

    suspend fun declinePatch(executionId: String, proposalDigest: String): PipelineView =
        host.command(OWNER_ID, executionId, PipelineCommand.DeclinePatch(proposalDigest))

    suspend fun view(executionId: String): PipelineView = host.view(OWNER_ID, executionId)

    suspend fun restore(executionId: String): PipelineView = host.restore(OWNER_ID, executionId)

    suspend fun resume(executionId: String): PaintResult {
        val restored = host.restore(OWNER_ID, executionId)
        if (restored.phaseReason == "svg_output_too_large" && restored.scoreJson != null) {
            val run = restoredRun(executionId)
            val retried = host.command(OWNER_ID, executionId,
                configBuilder.renderCommand(run.config, restored, run.renderSeed, run.wild))
            if (retried.phaseTag != "completed") throw PipelineInteractionRequired(retried)
            return project(retried)
        }
        if (restored.phaseTag != "score_ready" && restored.phaseTag != "completed") {
            throw PipelineInteractionRequired(restored)
        }
        val run = restoredRun(executionId)
        return project(authoring.renderReady(OWNER_ID, restored, run.config, run.renderSeed, run.wild))
    }

    suspend fun cancel(executionId: String): PipelineView = host.cancel(OWNER_ID, executionId)

    suspend fun renderFromScore(scoreJson: String, request: PaintRequest): PaintResult {
        val replaySource = replaySource(request.parentHistoryId, scoreJson)
        return renderScoreWithSource(scoreJson, request, replaySource)
    }

    /** Change only the support of the saved Score, keeping its colors and render options. */
    suspend fun renderGroundVariant(
        parentScoreJson: String,
        material: String,
        request: PaintRequest,
    ): PaintResult {
        val parent = replaySource(request.parentHistoryId, parentScoreJson)
        val source = parent?.history ?: throw PipelineHostException("ground_parent_not_found")
        val changed = GroundVariants.render(source.scoreJson, source.normalizedDdl.orEmpty(), material,
            source.instructionLangResolved, binding)
        val result = renderScoreWithSource(changed.scoreJson, request, parent)
        return result.copy(
            normalizedDdl = changed.ddl,
            managedHistoryReplay = null,
            managedGroundVariant = result.managedHistoryReplay?.let { ManagedGroundVariantInput(it, material) },
        )
    }

    /** Fit the saved Score without recompiling or creating a new DDL authority. */
    suspend fun renderCanvasFit(parentScoreJson: String, request: PaintRequest): Pair<PaintResult, Map<String, Any?>> {
        val parent = replaySource(request.parentHistoryId, parentScoreJson)
            ?: throw PipelineHostException("canvas_fit_parent_not_found")
        val source = parent.history
        val changed = app.inku.mobile.data.refinement.CanvasFit.render(
            source.scoreJson, app.inku.mobile.data.refinement.recordedCanvasAspect(source), request.canvasAspect, binding,
        )
        val seeds = app.inku.mobile.data.refinement.PaintSeeds.of(source)
        val saved = parent.forkContextJson?.let(::JSONObject)
        val sourceMetadata = JSONObject(source.renderMetadataJson)
        val renderSeed = seeds.renderSeed ?: saved?.optJSONObject("host")?.optJSONObject("host_options")?.optionalUnsignedLong("render_seed")
            ?: sourceMetadata.optionalUnsignedLong("render_seed")
            ?: throw PipelineHostException("saved_render_seed_missing")
        val compositionSeed = seeds.compositionSeed ?: saved?.optJSONObject("config")?.optJSONObject("compiler")
            ?.optionalUnsignedLong("composition_seed") ?: sourceMetadata.optionalUnsignedLong("composition_seed")
        val result = renderScoreWithSource(changed.scoreJson, request.copy(renderSeed = renderSeed, compositionSeed = compositionSeed), parent)
        return result.copy(
            scoreJson = changed.scoreJson,
            managedHistoryReplay = null,
            managedCanvasFit = app.inku.mobile.data.db.ManagedCanvasFitInput(source.id, result.managedHistoryReplay),
        ) to changed.derivationMetadata
    }

    /** A touch change reads the parent's policy, not the editor or today's model choices. */
    suspend fun toolChangeSource(
        ddl: String,
        scoreJson: String,
        request: PaintRequest,
    ): app.inku.mobile.data.refinement.ToolChangeSource {
        val parent = replaySource(request.parentHistoryId, scoreJson)
        val config = parent?.forkContextJson?.let(::JSONObject)?.getJSONObject("config")?.toString()
            ?: prepare(request, descriptionFlow = false, text = ddl).request.config.configJson
        return app.inku.mobile.data.refinement.ToolChangePlanner.source(ddl, scoreJson, config, binding)
    }

    suspend fun renderToolChange(
        option: app.inku.mobile.data.refinement.ToolChangeOption,
        request: PaintRequest,
    ): PaintResult? {
        val source = option.source
        val parent = replaySource(request.parentHistoryId, source.scoreJson)
        require(parent?.history?.normalizedDdl == source.source) { "tool source changed" }
        val savedOptions = parent?.forkContextJson?.let(::JSONObject)?.optJSONObject("host")?.optJSONObject("host_options")
        val metadata = parent?.history?.renderMetadataJson?.let(::JSONObject)
        val parentSeed = request.renderSeed
            ?: parent?.history?.renderSeed?.let { java.lang.Long.parseUnsignedLong(it) }
            ?: savedOptions?.optionalUnsignedLong("render_seed")
            ?: metadata?.optionalUnsignedLong("render_seed")
            ?: throw InkuFailure { it.refinementFailed }
        val fixedRequest = request.copy(
            renderSeed = parentSeed,
            compositionSeed = request.compositionSeed
                ?: JSONObject(source.configJson).optJSONObject("compiler")?.optionalUnsignedLong("composition_seed")
                ?: metadata?.optionalUnsignedLong("composition_seed"),
        )
        val changed = app.inku.mobile.data.refinement.ToolChangePlanner.render(source, option.mode, option.tools)
        val result = renderScoreWithSource(changed.scoreJson, fixedRequest, parent)
        return result.copy(
            normalizedDdl = changed.ddl,
            managedHistoryReplay = null,
            managedToolChange = result.managedHistoryReplay?.let {
                app.inku.mobile.data.db.ManagedToolChangeInput(it, source.source, option.tools, changed.ddl, option.mode)
            },
        )
    }

    private suspend fun renderScoreWithSource(
        scoreJson: String,
        requested: PaintRequest,
        replaySource: ManagedHistoryRead?,
        prepared: SavedRenderRequest? = null,
    ): PaintResult {
        val request = requested.copy(renderWild = replayWild(requested.renderWild, replaySource?.history))
        if (request.canvasAspect == PIXEL9_HOST_ONLY_FORMAT) {
            val rendered = legacyRenderer.render(
                RenderRequest(
                    scoreJson = scoreJson,
                    colorCatalogId = request.colorCatalogId,
                    canvasAspect = request.canvasAspect,
                    svgProfile = "display",
                    renderSeed = request.renderSeed,
                    compositionSeed = request.compositionSeed,
                    workColorSnapshot = request.workColorSnapshot,
                    wild = request.renderWild,
                    maxSvgBytes = readSvgLimitBytes(),
                ),
            )
            val metadata = JSONObject(rendered.metadataJson)
                .put("catalog_id", request.workColorSnapshot?.catalogId ?: request.colorCatalogId)
                .put("canvas_aspect_id", request.canvasAspect)
                .put("render_wild", request.renderWild == true)
            loggedRenderWarnings(metadata, "legacy replay")
            return replayResult(scoreJson, request, rendered.svg, metadata, replaySource)
        }

        val saved = renderSaved(scoreJson, request, svgProfile = "display", prepared = prepared)
        val catalogId = saved.catalogId
        val colors = saved.colors
        val canvas = saved.canvas
        val renderSeed = saved.renderSeed
        val output = saved.output
        // The fields the server's saved replay records (`pipeline_product.py`
        // `replay_saved`), so a redrawn work reads the same on both.
        val catalog = ColorCatalogs.find(catalogId)
        val parentMetadata = replaySource?.history?.renderMetadataJson
            ?.let { runCatching { JSONObject(it) }.getOrNull() }
        val metadata = output.requiredObject("metadata")
            .put("catalog_id", catalogId)
            .put("canvas_aspect_id", request.canvasAspect)
            .put("render_canvas_aspect", request.canvasAspect)
            .put("render_canvas_aspect_id", request.canvasAspect)
            .put("render_canvas_aspect_ratio", canvas.ratio)
            .put("render_color_catalog_id", catalogId)
            .put(
                "render_color_catalog_name",
                parentMetadata?.optionalString("render_color_catalog_name") ?: catalog?.name ?: catalogId,
            )
            .put(
                "render_color_catalog_sub",
                parentMetadata?.optionalString("render_color_catalog_sub") ?: catalog?.sub ?: "",
            )
            .put("render_color_map", JSONObject(colors))
            .put("render_color_source", saved.colorSource)
            .put("render_color_profile", srgbColorProfile())
            .put("render_seed", java.lang.Long.toUnsignedString(renderSeed))
            .put("render_wild", request.renderWild == true)
            .put("seed_text", replaySource?.history?.seedText ?: JSONObject.NULL)
            .put("render_limits", saved.limits)
            .put(
                "render_limits_source",
                when {
                    replaySource == null -> "settings"
                    parentMetadata?.optJSONObject("render_limits") != null -> "work"
                    else -> "work_unrecorded"
                },
            )
        val replayRequest = request.copy(renderSeed = renderSeed)
        return replayResult(
            scoreJson,
            replayRequest,
            output.requiredString("svg"),
            metadata,
            replaySource,
            replayPersistence(replaySource, replayRequest, catalogId, colors, metadata),
        )
    }

    /**
     * A saved work drawn again as an editable, compat or live SVG file, the way the
     * server's `GET /api/history/{id}/svg?profile=` redraws it
     * (`routers/history.py`): the work's own colors, seeds and Wild through
     * today's engine, under the same restored policy as a replay. Nothing is
     * saved; the display profile is the saved SVG and needs no drawing.
     */
    suspend fun renderExportSvg(scoreJson: String, request: PaintRequest, svgProfile: String): String {
        if (request.canvasAspect == PIXEL9_HOST_ONLY_FORMAT) {
            return legacyRenderer.render(
                RenderRequest(
                    scoreJson = scoreJson,
                    colorCatalogId = request.colorCatalogId,
                    canvasAspect = request.canvasAspect,
                    svgProfile = svgProfile,
                    renderSeed = request.renderSeed,
                    compositionSeed = request.compositionSeed,
                    workColorSnapshot = request.workColorSnapshot,
                    wild = request.renderWild,
                    maxSvgBytes = SvgOutputLimit.CONSUMER_BYTES,
                ),
            ).svg
        }
        return renderSaved(scoreJson, request, svgProfile, generatedWork = false).output.requiredString("svg")
    }

    private class SavedRender(
        val output: JSONObject,
        val catalogId: String,
        val colors: Map<String, String>,
        val canvas: CanvasInfo,
        val renderSeed: Long,
        val colorSource: String,
        val limits: JSONObject,
    )

    /** What the core draws a saved Score from ([inputJson]), and the facts its work records. */
    internal class SavedRenderRequest(
        val inputJson: String,
        val catalogId: String,
        val colors: Map<String, String>,
        val canvas: CanvasInfo,
        val renderSeed: Long,
        val limits: JSONObject,
    ) {
        /** The same request for another Score, whose numbers stay as they are written. */
        fun drawing(scoreJson: String): SavedRenderRequest {
            val request = replacingRawValue(rawObjectValue(inputJson, "request"), "score", scoreJson)
            return SavedRenderRequest(replacingRawValue(inputJson, "request", request), catalogId, colors, canvas, renderSeed, limits)
        }
    }

    /**
     * The request for a saved Score, with the policy the work was compiled under.
     * [exactNumbers] keeps the core's own number text for a work with a saved context.
     */
    private suspend fun savedRenderRequest(
        scoreJson: String,
        request: PaintRequest,
        svgProfile: String,
        exactNumbers: Boolean = false,
    ): SavedRenderRequest {
        // A saved color snapshot is the render authority even if its catalog ID
        // has since been retired. Older work without one uses today's default.
        val useDefaultPolicy = request.workColorSnapshot != null ||
            (request.parentHistoryId != null && ColorCatalogs.find(request.colorCatalogId) == null)
        val policyRequest = if (useDefaultPolicy) {
            request.copy(colorCatalogId = "default")
        } else {
            request
        }
        val run = prepare(policyRequest, descriptionFlow = false)
        val score = JSONObject(scoreJson)
        val compiler = JSONObject(run.request.config.configJson).requiredObject("compiler")
        // A Score cannot authorize its own budget. The independently restored
        // compiler policy is the authority; renderSaved verifies any recorded
        // Score resource snapshot against it.
        val hardPolicy = compiler.requiredObject("hard_resource_policy")
        val operationalBudget = compiler.requiredObject("operational_resource_budget")
        val catalogId = request.workColorSnapshot?.catalogId ?: policyRequest.colorCatalogId
        val colors = request.workColorSnapshot?.colorMap ?: run.request.config.renderColorMaps[catalogId]
            ?: throw PipelineHostException("saved_color_catalog_unavailable")
        val canvas = canvas(request.canvasAspect)
        val renderSeed = request.renderSeed
            ?: request.parentHistoryId?.let { readHistory(it)?.history?.renderSeed }?.let {
                runCatching { java.lang.Long.parseUnsignedLong(it) }.getOrNull()
            }
            ?: newRenderSeed()
        val options = JSONObject()
            .put("resolved_color_map", JSONObject(colors))
            .put("catalog_id", catalogId)
            .put("canvas", JSONObject().put("width", canvas.width).put("height", canvas.height))
            .put("canvas_aspect_id", request.canvasAspect)
            .put("svg_profile", svgProfile)
            .put("render_seed", BigInteger(java.lang.Long.toUnsignedString(renderSeed)))
            .put("composition_seed", request.compositionSeed?.let { BigInteger(java.lang.Long.toUnsignedString(it)) })
            .put("wild", request.renderWild == true)
            .put("error_policy", compiler.requiredString("error_policy"))
        val source = request.parentHistoryId?.let { readHistory(it) }
        val inputJson = if (source?.forkContextJson != null) {
            val history = savedDrawingFacts(source.history).put("score", score)
            val overrides = JSONObject().put("svg_profile", svgProfile)
                .put("render_seed", java.lang.Long.toUnsignedString(renderSeed))
                .put("wild", request.renderWild == true)
                .put("catalog_id", catalogId).put("color_map", JSONObject(colors))
                .put("canvas_aspect_id", request.canvasAspect).put("canvas_height", canvas.height)
            request.compositionSeed?.let { overrides.put("composition_seed", java.lang.Long.toUnsignedString(it)) }
            val (raw, answer) = SavedWorkCore.answer(JSONObject().put("action", "render_request")
                .put("bytes", source.forkContextJson).put("history", history).put("overrides", overrides))
            if (exactNumbers) rawObjectValue(raw, "request") else answer.getJSONObject("request").toString()
        } else {
            JSONObject().put("request", JSONObject().put("score", score).put("options", options))
                .put("hard_policy", hardPolicy).put("operational_budget", operationalBudget)
                .put("clip", ShippingDefaults.values.getJSONObject("clip")).toString()
        }
        return SavedRenderRequest(inputJson, catalogId, colors, canvas, renderSeed, renderLimits(operationalBudget))
    }

    /** A saved Score through the core's saved render; [prepared] is its request when the caller has one. */
    private suspend fun renderSaved(
        scoreJson: String,
        request: PaintRequest,
        svgProfile: String,
        generatedWork: Boolean = true,
        prepared: SavedRenderRequest? = null,
    ): SavedRender {
        val input = prepared ?: savedRenderRequest(scoreJson, request, svgProfile)
        val maxSvgBytes = if (generatedWork) readSvgLimitBytes() else SvgOutputLimit.CONSUMER_BYTES
        val native = binding.renderSavedSvgLimited(input.inputJson.encodeToByteArray(), maxSvgBytes)
        val output = JSONObject(native.jsonBytes.toString(Charsets.UTF_8))
        if (output.has("error")) {
            // A code per reason, worded where it is shown; the core's own
            // reason goes to the log only, as the server logs it.
            val code = output.requiredString("error")
            output.optString("message").takeIf { it.isNotEmpty() }
                ?.let { Log.w(RENDER_LOG_TAG, "saved replay refused ($code): $it") }
            throw SvgOutputLimit.renderRefusal(code, maxSvgBytes, generatedWork)
        }
        val svg = native.svg ?: output.requiredString("svg")
        output.put("svg", svg)
        loggedRenderWarnings(output.requiredObject("metadata"), "saved replay ($svgProfile)")
        return SavedRender(
            output,
            input.catalogId,
            input.colors,
            input.canvas,
            input.renderSeed,
            colorSource = if (request.workColorSnapshot != null) "snapshot" else "catalog",
            limits = input.limits,
        )
    }

    /** A work's description identity comes from the shared core. */
    fun descriptionHash(input: String): String = binding.descriptionHash(input)

    fun newHistoryId(): String = UUID.randomUUID().toString()

    private suspend fun readyResult(outcome: PipelineRunOutcome): PaintResult = when (outcome) {
        is PipelineRunOutcome.Ready -> project(outcome.view)
        is PipelineRunOutcome.InteractionRequired -> throw PipelineInteractionRequired(outcome.view)
    }

    private suspend fun project(view: PipelineView, safePerformance: Boolean = false): PaintResult {
        if (view.renderedJson == null || (view.phaseTag != "completed" && !safePerformance)) {
            throw PipelineInteractionRequired(view)
        }
        val execution = host.executionContext(OWNER_ID, view.executionId)
        val hostContext = JSONObject(execution.hostContextJson)
        val resultOptions = hostContext.requiredObject("result_options")
        val hostOptions = hostContext.requiredObject("host_options")
        val colorMaps = hostContext.requiredObject("color_maps")
        val snapshot = JSONObject(execution.snapshotJson)
        require(snapshot.optString("sequence") == view.sequence) { "pipeline view changed before its prompt record was saved" }
        val delivery = snapshot.requiredObject("delivery")
        val compiler = delivery.requiredObject("compiler_options")
        val resolvedHost = compiler.requiredObject("host")
        val catalogId = resolvedHost.requiredString("resolved_catalog_id")
        val canvasId = resolvedHost.requiredString("canvas_format_id")
        val colors = colorMaps.requiredObject(catalogId)
        val rendered = JSONObject(view.renderedJson)
        val svg = rendered.requiredString("svg")
        val metadata = rendered.requiredObject("metadata")
        val rawMetadata = JSONObject(CoreIdentityJson.encode(metadata))
        val pluginContext = configBuilder.workPluginContext("execution", resultOptions.optString("instruction_lang_resolved", "ja"),
            plugins(), snapshotBytes = execution.opaqueSnapshotBytes?.decodeToString() ?: execution.snapshotJson)
        val rowHostOptions = JSONObject(CoreIdentityJson.encode(hostOptions))
            .put("stage1_model", execution.models.stage1ModelId).put("stage2_model", execution.models.stage2ModelId)
            .put("instruction_lang", resultOptions.opt("instruction_lang_requested") ?: JSONObject.NULL)
            .put("instruction_lang_resolved", resultOptions.opt("instruction_lang_resolved") ?: JSONObject.NULL)
            .put("ui_lang", resultOptions.opt("ui_lang") ?: JSONObject.NULL)
            .put("history_input", if (resultOptions.has("history_input") && !resultOptions.isNull("history_input"))
                resultOptions.getString("history_input") else resultOptions.optString("original_input", execution.authoringContext.description))
            .put("derivation_kind", resultOptions.opt("derivation_kind") ?: execution.authoringContext.derivationKind)
        if (resultOptions.has("history_source_text") && !resultOptions.isNull("history_source_text"))
            rowHostOptions.put("history_source_text", resultOptions.getString("history_source_text"))
        val inheritedImageDdl = resultOptions.optJSONObject("inherited_image_ddl")
        val hasImageDdl = snapshot.optJSONObject("image_ddl") != null || inheritedImageDdl != null
        val parentHistory = resultOptions.optionalString("parent_history_id")?.let { readHistory(it)?.history }
        val rowInput = JSONObject().put("host_options", rowHostOptions)
            .put("performance_options", JSONObject().put("canvas_aspect_id", canvasId).put("resolved_color_map", colors)
                .put("wild", hostOptions.optBoolean("wild", false)))
            .put("render_metadata", rawMetadata).put("committed_description", execution.authoringContext.description)
            .put("input_kind", when {
                hasImageDdl -> "image"
                resultOptions.has("draw_route") -> "description"
                else -> "direct_ddl"
            })
            .put("metrics", JSONObject(execution.metrics)).put("provider_usage", hostContext.opt("provider_usage") ?: JSONObject.NULL)
            .put("image_ddl", inheritedImageDdl ?: JSONObject.NULL)
            .put("image_provenance", if (hasImageDdl) resultOptions.optString("original_input", execution.authoringContext.description) else JSONObject.NULL)
            .put("sketch_request", JSONObject().put("mode", if (resultOptions.optBoolean("sketch_requested")) "on" else "off"))
            .put("plugin_context", JSONObject().put("enabled", pluginContext.getJSONArray("enabled"))
                .put("disabled", pluginContext.getJSONArray("disabled")).put("plugin_names", pluginContext.getJSONArray("plugin_names")))
            .put("render_limits_source", resultOptions.opt("render_limits_source") ?: JSONObject.NULL)
            .put("interpretation_seed", resultOptions.opt("interpretation_seed") ?: JSONObject.NULL)
            .put("seed_text", resultOptions.opt("seed_text") ?: JSONObject.NULL)
            .put("has_parent", execution.authoringContext.parentVariationId != null || execution.authoringContext.parentLegacyHistoryId != null)
            .also { input ->
                if (resultOptions.has("parent_models_unrecorded")) {
                    input.put("parent_models_unrecorded", resultOptions.getBoolean("parent_models_unrecorded"))
                } else parentHistory?.let { parent ->
                    input.put("parent_models_unrecorded", parent.stage1Model.isNullOrBlank() && parent.stage2Model.isNullOrBlank())
                }
            }
        val ratioForBuild = canvas(canvasId).ratio
        val build = JSONObject().put("action", "build").put("snapshot", snapshot)
            .put("render", JSONObject().put("canvas", JSONObject().put("width", Math.rint(1000.0 * ratioForBuild)).put("height", 1000))
                .put("clip", ShippingDefaults.values.getJSONObject("clip")))
            .put("host", JSONObject()).put("row_input", rowInput)
        val built = JSONObject(binding.savedWork(CoreIdentityJson.encode(build).encodeToByteArray()).decodeToString())
        if (built.optString("outcome") != "ok") throw PipelineHostException("saved_row_refused:${built.optString("reason")}")
        val row = built.getJSONObject("row_facts")
        listOf("placement_record", "completion_ranges", "catalog_reading", "laws_layers", "laws_basis", "image_ddl", "description_ddl", "route")
            .forEach(metadata::remove)
        val canvas = canvas(canvasId)
        val catalog = ColorCatalogs.find(catalogId)
        metadata
            .put("ddl_version", BuildConfig.DDL_VERSION)
            .put("ddl_engine_version", BuildConfig.DDL_ENGINE_VERSION)
            .put("catalog_id", catalogId)
            .put("canvas_aspect_id", canvasId)
            .put("render_canvas_aspect", canvasId)
            .put("render_canvas_aspect_id", canvasId)
            .put("render_canvas_aspect_ratio", canvas.ratio)
            .put("render_color_catalog_id", catalogId)
            .put("render_color_catalog_name", catalog?.name ?: catalogId)
            .put("render_color_catalog_sub", catalog?.sub ?: "")
            .put("render_color_map", colors)
            .put("render_seed", hostOptions.opt("render_seed") ?: JSONObject.NULL)
            .put("render_wild", hostOptions.optBoolean("wild", false))
            .put("pipeline_execution_id", view.executionId)
            .put("pipeline_variation_id", view.variationId)
            .put("pipeline_revision", view.revision)
            // Freeze the sent record at this work's save boundary. This execution
            // can continue after a safe performance without changing its DDL revision.
            .put("sent_system_prompts", hostContext.optJSONObject("system_prompts") ?: JSONObject.NULL)
            .put("sent_system_prompt_stages", hostContext.optJSONArray("system_prompt_stages") ?: JSONObject.NULL)
            .put("sent_prompt_execution_id", view.executionId)
            .put("sent_prompt_variation_id", view.variationId)
            .put("sent_prompt_revision", view.revision)
            .put("parent_history_id", resultOptions.optionalString("parent_history_id"))
            .put("placement_indices", resultOptions.optJSONArray("placement_indices"))
            .put("elapsed_total_ms", execution.metrics.values.sum())
        val diagnostics = row.getJSONObject("pipeline_diagnostics")
        // Kept with the work only when there are any, as the server keeps them.
        loggedRenderWarnings(metadata, "pipeline performance")?.let { diagnostics.put("render_warnings", it) }
        metadata.put("pipeline_diagnostics", diagnostics)
        for (key in listOf("elapsed_image_ms", "elapsed_read_and_draw_ms")) if (row.has(key)) metadata.put(key, row.get(key))
        val renderHash = row.getString("render_hash")
        metadata.put("render_hash", renderHash).put("render_hash_short", row.getString("render_hash_short"))
        for (key in listOf("catalog_id", "render_color_catalog_id", "render_color_map", "render_color_profile", "render_canvas_aspect", "render_canvas_aspect_id", "render_canvas_aspect_ratio", "render_seed", "render_wild", "pipeline_variation_id", "pipeline_revision", "stage1_model", "stage2_model", "pipeline_derivation_kind", "compiler_outcome", "render_limits", "render_limits_source", "ui_lang", "elapsed_stage1_ms", "elapsed_stage2_ms")) {
            val from = if (key == "pipeline_derivation_kind") "derivation_kind" else key
            if (row.has(from)) metadata.put(key, row.get(from))
        }
        // What the work's sends used, by stage, with the thinking each stage's
        // sends carried and their answers cut at the output limit, and the
        // totals of the server's `tokens_in`/`tokens_out` columns (I-762), as the
        // core's saved row has them: the server keeps the same `provider_usage`
        // with the work. Written after the hash, which they are not part of. A
        // work drawn before this has none and keeps its `output_limits`.
        metadata.put("provider_usage", row.opt("provider_usage") ?: JSONObject.NULL)
        for (key in listOf("tokens_in", "tokens_out")) metadata.put(key, row.opt(key) ?: JSONObject.NULL)
        return PaintResult(
            originalInput = if (hasImageDdl)
                resultOptions.optString("original_input", execution.authoringContext.description) else row.getString("input"),
            normalizedDdl = row.getString("ddl"),
            scoreJson = CoreIdentityJson.encode(row.getJSONObject("score")),
            displaySvg = svg,
            renderMetadataJson = metadata.toString(),
            renderHash = renderHash,
            renderHashShort = row.getString("render_hash_short"),
            renderSeed = row.optionalUnsignedLong("render_seed"),
            compositionSeed = row.optionalUnsignedLong("composition_seed"),
            interpretationSeed = row.optionalString("interpretation_seed"),
            seedText = row.optionalString("seed_text"),
            instructionLangRequested = row.optionalString("instruction_lang_requested"),
            instructionLangResolved = row.optionalString("instruction_lang_resolved"),
            sketchText = row.optionalString("sketch_text"),
            sketchGrain = row.optionalString("sketch_grain"),
            sketchState = row.optionalString("sketch_state"),
            drawRoute = row.optionalString("draw_route"),
            sketchRequested = row.optionalString("sketch_requested")?.let { it == "1" },
            compositionRequested = row.optionalString("composition_requested")?.let { it == "1" },
            koteiRequested = row.optionalString("kotei_requested")?.let { it == "1" },
            managedHistoryLink = ManagedHistoryLinkInput(
                ownerId = OWNER_ID,
                variationId = view.variationId,
                revision = view.revision,
                ddlDigest = delivery.requiredString("source_digest"),
                snapshotJson = execution.snapshotJson,
                contextJson = execution.hostContextJson,
                pipelineDiagnosticsJson = diagnostics.toString(),
                inheritedImageDdlJson = inheritedImageDdl?.toString(),
            ),
            pipelineView = view,
            inputProvenance = cameraInputProvenance(
                JSONObject().put("input_provenance", resultOptions.optJSONObject("input_provenance")).toString(),
            ),
            rowFactsJson = JSONObject().also { values ->
                listOf("source_text", "description_hash", "stage1_model", "stage2_model", "catalog_mode", "variation_amplitude", "variation_seed")
                    .forEach { key -> if (row.has(key)) values.put(key, row.get(key)) }
            }.toString(),
        )
    }

    private fun replayResult(
        scoreJson: String,
        request: PaintRequest,
        svg: String,
        metadata: JSONObject,
        source: ManagedHistoryRead?,
        managedReplay: ManagedHistoryReplayInput? = null,
    ): PaintResult {
        val hash = renderHash(JSONObject(scoreJson), metadata, metadata.optString("catalog_id", "default"))
        // A saved Score replay does not compile the DDL again.
        source?.history?.renderMetadataJson?.let { raw ->
            val original = runCatching { JSONObject(raw) }.getOrNull() ?: return@let
            for (key in listOf("ddl_version", "ddl_engine_version")) {
                if (!original.isNull(key)) metadata.put(key, original.get(key))
            }
        }
        metadata.put("render_hash", hash).put("render_hash_short", hash.takeLast(4).uppercase())
        return PaintResult(
            originalInput = request.originalText,
            normalizedDdl = if (source != null) source.history.normalizedDdl else null,
            ddlSourceOrigin = source?.history?.ddlSourceOrigin,
            // As it was saved: Android's own JSON turns 1.0 into 1, which no longer matches the parent.
            scoreJson = scoreJson,
            displaySvg = svg,
            renderMetadataJson = metadata.toString(),
            renderHash = hash,
            renderHashShort = hash.takeLast(4).uppercase(),
            renderSeed = request.renderSeed,
            compositionSeed = request.compositionSeed,
            interpretationSeed = source?.history?.interpretationSeed,
            seedText = source?.history?.seedText,
            sketchText = request.sketch.text,
            sketchGrain = request.sketch.grain,
            sketchState = request.sketch.claimedState,
            drawRoute = source?.history?.drawRoute,
            sketchRequested = source?.history?.sketchRequested,
            compositionRequested = source?.history?.compositionRequested,
            koteiRequested = source?.history?.koteiRequested,
            managedHistoryReplay = managedReplay,
        )
    }

    private suspend fun replaySource(historyId: String?, scoreJson: String): ManagedHistoryRead? {
        if (historyId == null) return null
        val source = readHistory(historyId) ?: throw PipelineHostException("parent_history_not_found")
        app.inku.mobile.data.model.canvasAspectForRender(source.history.canvasAspect)
        if (source.authority != "legacy_unknown" &&
            (source.warning != null || source.authority == null || source.forkContextJson == null)
        ) {
            throw PipelineHostException("saved_history_context_corrupt")
        }
        if (
            LineagePlanner.canonicalJson(JSONObject(scoreJson)) !=
            LineagePlanner.canonicalJson(JSONObject(source.history.scoreJson))
        ) {
            throw PipelineHostException("saved_score_replay_mismatch")
        }
        return source
    }

    private fun replayPersistence(
        source: ManagedHistoryRead?,
        request: PaintRequest,
        catalogId: String,
        colors: Map<String, String>,
        metadata: JSONObject,
    ): ManagedHistoryReplayInput? {
        val saved = source?.forkContextJson?.let(::JSONObject) ?: return null
        val savedHostOptions = saved.requiredObject("host").optJSONObject("host_options") ?: JSONObject()
        val hostOptions = JSONObject(savedHostOptions.toString())
            .put("render_seed", request.renderSeed?.let(java.lang.Long::toUnsignedString) ?: JSONObject.NULL)
            .put("composition_seed", request.compositionSeed?.let(java.lang.Long::toUnsignedString) ?: JSONObject.NULL)
            .put("wild", request.renderWild == true)
            .put("canvas_aspect", request.canvasAspect)
            .put("catalog_id", catalogId)
            .put("catalog_mode", "fixed")
        val priorDiagnostics = saved.optJSONObject("diagnostics")
        val diagnostics = JSONObject()
            .put("upstream_diagnostics", priorDiagnostics?.optJSONArray("upstream_diagnostics") ?: JSONArray())
            .put("downstream_diagnostics", priorDiagnostics?.optJSONArray("downstream_diagnostics") ?: JSONArray())
            .put("resource_omissions", priorDiagnostics?.optJSONArray("resource_omissions") ?: JSONArray())
            .put("relation_omissions", priorDiagnostics?.optJSONArray("relation_omissions") ?: JSONArray())
            .put("render_diagnostics", metadata.optJSONObject("execution") ?: JSONObject.NULL)
            .put("resource_execution", metadata.optJSONObject("resource_execution") ?: JSONObject.NULL)
        // Logged by renderSaved already.
        metadata.optJSONArray("render_warnings")?.takeIf { it.length() > 0 }
            ?.let { diagnostics.put("render_warnings", it) }
        return ManagedHistoryReplayInput(
            ownerId = OWNER_ID,
            sourceHistoryId = source.history.id,
            hostOptionsJson = hostOptions.toString(),
            resolvedColorMapJson = JSONObject(colors).toString(),
            pipelineDiagnosticsJson = diagnostics.toString(),
        )
    }

    private fun authoringRequest(request: PaintRequest): PaintRequest =
        if (request.canvasAspect == PIXEL9_HOST_ONLY_FORMAT) {
            request.copy(canvasAspect = CanvasAspects.DEFAULT_ID)
        } else {
            request
        }

    private suspend fun prepare(
        rawRequest: PaintRequest,
        descriptionFlow: Boolean,
        text: String = rawRequest.description,
        parentVariationId: String? = null,
        inherited: InheritedRun? = null,
        preserveSavedConfig: Boolean = false,
        imageReview: Boolean? = null,
    ): PreparedRun {
        // Legacy paper remains valid for display/replay; new works use the
        // canonical default even when started from a legacy history selection.
        val request = authoringRequest(rawRequest)
        checkInputLength(request, text, descriptionFlow)
        // Every layer reads the description without the author's labels; the
        // work keeps it as written (server `pipeline_api.py` `_drawn_description`).
        val drawn = if (descriptionFlow) binding.pipelineDescription(text) else text
        if (descriptionFlow && app.inku.mobile.ui.hasDescription(text) && !app.inku.mobile.ui.hasDescription(drawn)) {
            throw InkuFailure { it.descriptionOnlyLabels }
        }
        val history = request.parentHistoryId?.let { historyId ->
            readHistory(historyId) ?: throw PipelineHostException("parent_history_not_found")
        }
        if (history != null && history.authority != "legacy_unknown" &&
            (history.warning != null || history.authority == null || history.forkContextJson == null)
        ) {
            throw PipelineHostException("saved_history_context_corrupt")
        }
        val saved = history?.forkContextJson?.let(::JSONObject)
        val savedInheritance = history?.forkContextJson?.let { bytes ->
            val requestJson = JSONObject().put("action", "read").put("bytes", bytes)
                .put("derivation_kind", when {
                    descriptionFlow -> "description_edit"
                    request.reposition != null -> "placement_change"
                    else -> "ddl_edit"
                })
                .put("history", JSONObject().put("image_provenance", history.history.originalInput))
            savedWork(requestJson).getJSONObject("inherit")
        }
        // The server merges the parent's options under the request's
        // (`pipeline_product.py` `prepare`): seeds and languages a request
        // leaves out are the parent's. Historical words never decide a seed.
        val parentMetadata = history?.history?.renderMetadataJson
            ?.let { runCatching { JSONObject(it) }.getOrNull() }
        val inheritedRenderSeed = inherited?.renderSeed
            ?: saved?.requiredObject("host")?.optJSONObject("host_options")?.optionalUnsignedLong("render_seed")
            ?: history?.history?.renderSeed?.let { runCatching { java.lang.Long.parseUnsignedLong(it) }.getOrNull() }
        val renderSeed = request.renderSeed ?: inheritedRenderSeed ?: newRenderSeed()
        val requestedLang = InstructionLanguages.normalize(
            request.instructionLang
                ?: inherited?.instructionLang
                ?: history?.history?.instructionLangRequested
                ?: InstructionLanguages.AUTO,
        )
        val uiLang = request.uiLang ?: inherited?.uiLang ?: parentMetadata?.optionalString("ui_lang")
        // The labels are gone before the language is read, and DDL is read as DDL.
        val language = InstructionLanguages.resolveWithUiLang(drawn, requestedLang, uiLang)
        // The process words (P9, 2026-12-06), as the server's `prepare`: a
        // request that names them wins, one that leaves them out takes the
        // parent's record ("1" on, anything else off). Only read and draw
        // gives them to the writer.
        val kotei = descriptionFlow && request.readAndDraw &&
            (request.kotei ?: (history?.history?.koteiRequested == true))
        val config = when {
            inherited != null -> deriveSavedConfig(inherited.config, request, renderSeed, language, imageReview,
                descriptionFlow, inherited.config.compositionSeed,
                ParentColorRecord(inherited.config.catalogId, inherited.config.renderColorMaps[inherited.config.catalogId], inherited.config.catalogId),
                kotei)
            saved == null -> configBuilder.build(
                SharedPipelineConfigRequest(
                    resolvedLanguage = language,
                    canvasFormatId = request.canvasAspect,
                    catalogSelectionId = request.colorCatalogId,
                    renderSeed = renderSeed,
                    compositionSeed = request.compositionSeed,
                    plugins = plugins(),
                    importedPlugins = request.importedPlugins,
                    drawingModelId = request.drawingModel,
                    canvasFit = request.canvasFit,
                    imageReview = imageReview,
                    descriptionReview = request.descriptionReview.takeIf { descriptionFlow && request.readAndDraw },
                    kind = if (imageReview != null) "image" else if (descriptionFlow) "description" else "ddl",
                    route = if (descriptionFlow && request.readAndDraw) "read_and_draw" else "stages",
                    kotei = kotei,
                    placement = request.placement,
                    description = request.description.takeIf { imageReview == null },
                    limits = parentMetadata?.optJSONObject("render_limits"),
                    parentCompositionSeed = history?.history?.compositionSeed?.let { runCatching { java.lang.Long.parseUnsignedLong(it) }.getOrNull() },
                    parentColorRecord = history?.history?.let(::parentColorRecord),
                ),
            )
            else -> {
                val savedHost = saved.requiredObject("host")
                val macroCatalog = savedHost.optJSONObject("macro_catalog") ?: JSONObject()
                val savedConfig = saved.requiredObject("config")
                val configuredCatalog = savedConfig.requiredObject("compiler").requiredObject("host").requiredString("resolved_catalog_id")
                val colors = savedHost.optJSONObject("color_maps")?.stringMaps()?.toMutableMap() ?: mutableMapOf()
                if (colors[configuredCatalog].isNullOrEmpty()) {
                    colors[configuredCatalog] = request.workColorSnapshot?.colorMap ?: ColorCatalogs.get(configuredCatalog).renderMap
                }
                val parentConfig = configBuilder.fromSavedConfig(
                    configJson = savedConfig.toString(),
                    renderColorMaps = colors,
                    macroLocksJson = saved.requiredObject("document").requiredArray("macro_locks").toString(),
                    macroDiagnosticsJson = (macroCatalog.optJSONArray("diagnostics") ?: JSONArray()).toString(),
                    pluginContextBytes = history?.forkContextJson,
                )
                if (preserveSavedConfig) parentConfig else {
                    val parentSeed = history?.history?.compositionSeed?.let { runCatching { java.lang.Long.parseUnsignedLong(it) }.getOrNull() }
                    deriveSavedConfig(parentConfig, request, renderSeed, language, imageReview, descriptionFlow, parentSeed,
                        history?.history?.let(::parentColorRecord), kotei)
                }
            }
        }
        val effectiveConfig = if (imageReview != null) config else configBuilder.withPlacement(config, request, renderSeed, !descriptionFlow)
        val resolvedLang = JSONObject(effectiveConfig.configJson).requiredString("language")
        val context = when {
            parentVariationId != null -> AuthoringContext(
                description = request.description,
                derivationKind = if (descriptionFlow) "description_fork" else "variation_ddl_fork",
                parentVariationId = parentVariationId,
            )
            history?.forkContextJson != null -> AuthoringContext(
                description = request.description,
                derivationKind = if (descriptionFlow) "description_fork" else "variation_ddl_fork",
                parentVariationId = history.variationId,
            )
            history?.authority == "legacy_unknown" -> AuthoringContext(
                description = request.description,
                derivationKind = if (descriptionFlow) "legacy_description_fork" else "legacy_ddl_fork",
                parentLegacyHistoryId = request.parentHistoryId,
            )
            else -> AuthoringContext(request.description)
        }
        return PreparedRun(
            request = SharedPipelineRunRequest(
                ownerId = OWNER_ID,
                text = drawn,
                originalInput = if (!descriptionFlow && (inherited?.imageDdlJson != null || savedInheritance?.optJSONObject("image_ddl") != null))
                    inherited?.originalInput ?: history?.history?.originalInput ?: request.originalText else request.originalText,
                historyInput = request.historyInput,
                historySourceText = request.historySourceText,
                config = effectiveConfig,
                models = pinModelSession(PipelineModelSelection(request.drawingModel, request.drawingModel)),
                context = context,
                renderSeed = renderSeed,
                wild = request.renderWild == true,
                instructionLangRequested = requestedLang,
                instructionLangResolved = resolvedLang,
                uiLang = uiLang,
                renderLimitsSource = if (inherited != null || saved != null || parentMetadata?.optJSONObject("render_limits") != null) "work" else "settings",
                saveHistory = request.saveHistory,
                sketch = PipelineSketchRequest.from(request.sketch),
                route = "read_and_draw".takeIf { descriptionFlow && request.readAndDraw },
                sourceLabelsJson = if (descriptionFlow && request.readAndDraw) binding.descriptionSourceLabels(text) else null,
                compositionJson = buildCompositionRequestJson(
                    enabled = descriptionFlow && request.readAndDraw && (request.descriptionComposition || request.compositionForm != null || request.compositionMainLaw != null || request.compositionThesis != null),
                    form = request.compositionForm,
                    mainLaw = request.compositionMainLaw,
                    thesis = request.compositionThesis,
                ),
                kotei = kotei,
                parentHistoryId = request.parentHistoryId,
                parentModelsUnrecorded = inherited?.parentModelsUnrecorded,
                inputProvenanceJson = request.inputProvenance?.toJson()?.toString() ?: inherited?.inputProvenanceJson
                    ?: saved?.let { if (savedInheritance?.optJSONObject("image_ddl") != null) parentMetadata?.optJSONObject("input_provenance")?.toString() else null },
                inheritedImageDdlJson = if (descriptionFlow) null else inherited?.imageDdlJson ?: savedInheritance?.optJSONObject("image_ddl")?.toString(),
                placementRecordJson = when {
                    descriptionFlow -> null
                    request.placementRecordJson != null -> request.placementRecordJson
                    inherited != null -> inherited.placementRecordJson
                    else -> savedInheritance?.optJSONObject("placement_record")?.toString()
                },
                migrationPlacementJson = if (descriptionFlow) null else parentMetadata?.optJSONObject("migration_placement")?.toString(),
                allowPlacement = !descriptionFlow && request.allowPlacement && request.recomposeMode == null,
                completionRangesJson = when {
                    descriptionFlow || request.placementRecordJson != null -> null
                    inherited != null -> inherited.completionRangesJson
                    else -> savedInheritance?.optJSONObject("completion_ranges")?.toString()
                },
                lawsRecordsJson = when {
                    descriptionFlow -> null
                    inherited != null -> inherited.lawsRecordsJson
                    else -> lawsRecordsOf(savedInheritance)
                },
                declareCanvas = request.declareCanvas && request.parentHistoryId == null && inherited == null && parentVariationId == null,
            ),
            instructionLangRequested = requestedLang,
            instructionLangResolved = resolvedLang,
        )
    }

    /**
     * The compatibility API's request limit (`api_core/routers/render.py`):
     * a description, DDL or sketch text past 100,000 characters is refused
     * before anything runs. Characters are code points, as Python counts them.
     */
    private fun checkInputLength(request: PaintRequest, text: String, descriptionFlow: Boolean) {
        fun check(kind: String, value: String?) {
            val length = value?.let { it.codePointCount(0, it.length) } ?: return
            val maximum = ShippingDefaults.values.getJSONObject("input").getInt("max_characters")
            if (length > maximum) throw InkuFailure { it.inputTooLong(kind, length, maximum) }
        }
        check(if (descriptionFlow) "description" else "ddl", text)
        check("sketch", request.sketch.text)
    }

    /**
     * A fork's configuration from its parent's: the parent's compiler policy and
     * plugins with this request's canvas, catalog, seeds and language. The core
     * resolves retired catalogs using the parent's recorded colors.
     */
    private suspend fun deriveSavedConfig(
        saved: PreparedPipelineConfig,
        request: PaintRequest,
        renderSeed: Long,
        language: String,
        imageReview: Boolean?,
        descriptionFlow: Boolean,
        parentCompositionSeed: Long?,
        parentColors: ParentColorRecord?,
        kotei: Boolean = false,
    ): PreparedPipelineConfig = configBuilder.build(
        SharedPipelineConfigRequest(
            resolvedLanguage = language,
            canvasFormatId = request.canvasAspect,
            catalogSelectionId = request.colorCatalogId,
            renderSeed = renderSeed,
            compositionSeed = request.compositionSeed,
            plugins = plugins(),
            importedPlugins = request.importedPlugins,
            drawingModelId = request.drawingModel,
            canvasFit = request.canvasFit,
            descriptionReview = request.descriptionReview,
            kind = if (imageReview != null) "image" else if (descriptionFlow) "description" else "ddl",
            route = if (descriptionFlow && request.readAndDraw) "read_and_draw" else "stages",
            kotei = kotei,
            placement = request.placement,
            description = request.description.takeIf { imageReview == null },
            parent = saved,
            parentCompositionSeed = parentCompositionSeed,
            parentColorRecord = parentColors,
        ),
    )
    private suspend fun restoredRun(executionId: String): RestoredRun {
        val execution = host.executionContext(OWNER_ID, executionId)
        val context = JSONObject(execution.hostContextJson)
        val macroCatalog = context.requiredObject("macro_catalog")
        val config = configBuilder.fromSavedConfig(
            configJson = execution.configJson,
            renderColorMaps = context.requiredObject("color_maps").stringMaps(),
            macroLocksJson = macroCatalog.requiredArray("definition_locks").toString(),
            macroDiagnosticsJson = macroCatalog.requiredArray("diagnostics").toString(),
            pluginContextBytes = host.pluginSnapshotBytes(OWNER_ID, executionId), pluginContextKind = "execution",
        )
        val hostOptions = context.requiredObject("host_options")
        return RestoredRun(
            config = config,
            models = execution.models,
            renderSeed = hostOptions.optionalUnsignedLong("render_seed"),
            wild = hostOptions.optBoolean("wild", false),
            hostOptions = hostOptions,
            resultOptions = context.requiredObject("result_options"),
            hostContextJson = execution.hostContextJson,
            authoringContext = execution.authoringContext,
            imageDdlJson = JSONObject(execution.snapshotJson).optJSONObject("image_ddl")?.toString()
                ?: context.requiredObject("result_options").optJSONObject("inherited_image_ddl")?.toString(),
        )
    }

    private fun savedWork(request: JSONObject): JSONObject {
        val answer = JSONObject(binding.savedWork(CoreIdentityJson.encode(request).encodeToByteArray()).decodeToString())
        if (answer.optString("outcome") != "ok") throw PipelineHostException("saved_work_refused:${answer.optString("reason")}")
        return answer
    }

    private suspend fun activeInheritance(executionId: String, stored: RestoredRun): JSONObject {
        val execution = host.executionContext(OWNER_ID, executionId)
        val snapshot = JSONObject(execution.snapshotJson)
        val ratio = canvas(stored.config.canvasFormatId).ratio
        var built = savedWork(JSONObject().put("action", "build").put("snapshot", snapshot)
            .put("render", JSONObject().put("canvas", JSONObject().put("width", Math.rint(1000.0 * ratio)).put("height", 1000))
                .put("clip", ShippingDefaults.values.getJSONObject("clip"))).put("host", JSONObject()))
        val inherited = stored.resultOptions.optJSONObject("inherited_image_ddl")
        if (snapshot.optJSONObject("image_ddl") == null && inherited != null) {
            built = savedWork(JSONObject().put("action", "derive").put("parent", built.getString("bytes"))
                .put("changes", JSONObject().put("records", JSONObject().put("image_ddl", inherited))))
        }
        return savedWork(JSONObject().put("action", "read").put("bytes", built.getString("bytes"))
            .put("derivation_kind", "ddl_edit").put("history", JSONObject())).getJSONObject("inherit")
    }

    private fun activeEditorHostContext(stored: RestoredRun, request: PaintRequest): String {
        val context = JSONObject(stored.hostContextJson)
        val resultOptions = context.requiredObject("result_options").put("derivation_kind", "ddl_edit")
        if (stored.imageDdlJson == null) resultOptions.put("original_input", request.originalText)
        request.parentHistoryId?.let { resultOptions.put("parent_history_id", it) }
        request.inputProvenance?.let { resultOptions.put("input_provenance", it.toJson()) }
        return context.toString()
    }

    /**
     * Whether an edit draws under other settings and so forks, as the server's
     * `author_ddl` compares a re-prepared configuration. The language is read
     * from the edited DDL, so an edit that changes it forks too.
     */
    private suspend fun editRequiresFork(request: PaintRequest, stored: RestoredRun, oldSource: String?, ddl: String): Boolean {
        val options = stored.hostOptions
        val language = InstructionLanguages.resolveWithUiLang(
            ddl,
            InstructionLanguages.normalize(
                request.instructionLang
                    ?: stored.resultOptions.optionalString("instruction_lang_requested")
                    ?: InstructionLanguages.AUTO,
            ),
            request.uiLang ?: stored.resultOptions.optionalString("ui_lang"),
        )
        val effective = request.copy(renderSeed = request.renderSeed ?: stored.renderSeed,
            renderWild = request.renderWild ?: stored.wild,
            compositionSeed = request.compositionSeed ?: options.optionalUnsignedLong("composition_seed"))
        val seed = effective.renderSeed ?: newRenderSeed()
        val newConfig = deriveSavedConfig(stored.config, effective, seed, language, null, false,
            stored.config.compositionSeed, ParentColorRecord(stored.config.catalogId,
                stored.config.renderColorMaps[stored.config.catalogId], stored.config.catalogId))
        val probe = savedWork(JSONObject().put("action", "edit_decision").put("old_config", JSONObject())
            .put("new_config", JSONObject()).put("old_options", JSONObject().put("runtime", JSONObject()))
            .put("new_options", JSONObject().put("runtime", JSONObject())).put("old_source", JSONObject.NULL).put("new_source", ""))
        val keys = probe.getJSONArray("runtime_keys").let { a -> (0 until a.length()).map { a.getString(it) }.toSet() }
        fun runtime(values: JSONObject): JSONObject = JSONObject().also { out ->
            values.keys().asSequence().filter { it in keys }.forEach { out.put(it, values.get(it)) }
        }
        val oldConfig = JSONObject(stored.config.configJson)
        val old = JSONObject().put("stage1_model", stored.models.stage1ModelId).put("stage2_model", stored.models.stage2ModelId)
            .put("stage1_max_tokens", stored.models.stage1MaxTokens).put("stage2_max_tokens", stored.models.holeMaxTokens)
            .put("catalog_id", options.opt("catalog_id") ?: JSONObject.NULL).put("catalog_mode", options.opt("catalog_mode") ?: JSONObject.NULL)
            .put("canvas_aspect", options.opt("canvas_aspect") ?: JSONObject.NULL)
            .put("canvas_fit", oldConfig.getJSONObject("compiler").getJSONObject("host").optString("canvas_fit"))
            .put("render_seed", stored.renderSeed?.let(java.lang.Long::toUnsignedString) ?: JSONObject.NULL)
            .put("wild", stored.wild).put("composition_seed", options.opt("composition_seed") ?: JSONObject.NULL)
            .put("instruction_lang", stored.resultOptions.opt("instruction_lang_requested") ?: JSONObject.NULL)
            .put("instruction_lang_resolved", oldConfig.opt("language") ?: JSONObject.NULL)
            .put("ui_lang", stored.resultOptions.opt("ui_lang") ?: JSONObject.NULL)
        val updated = JSONObject(CoreIdentityJson.encode(old)).put("stage1_model", request.drawingModel).put("stage2_model", request.drawingModel)
            .put("catalog_id", if (request.colorCatalogId == "auto") options.opt("catalog_id") else request.colorCatalogId)
            .put("catalog_mode", if (request.colorCatalogId == "auto") "auto" else "fixed")
            .put("canvas_aspect", request.canvasAspect).put("canvas_fit", request.canvasFit.takeUnless { it == "none" }.orEmpty())
            .put("render_seed", java.lang.Long.toUnsignedString(seed)).put("wild", effective.renderWild)
            .put("composition_seed", effective.compositionSeed?.let(java.lang.Long::toUnsignedString) ?: JSONObject.NULL)
            .put("instruction_lang", request.instructionLang?.let(InstructionLanguages::normalize) ?: old.get("instruction_lang"))
            .put("instruction_lang_resolved", language).put("ui_lang", request.uiLang ?: old.get("ui_lang"))
        val answer = savedWork(JSONObject().put("action", "edit_decision").put("old_config", oldConfig)
            .put("new_config", JSONObject(newConfig.configJson)).put("old_options", JSONObject().put("runtime", runtime(old)))
            .put("new_options", JSONObject().put("runtime", runtime(updated))).put("old_source", oldSource ?: JSONObject.NULL)
            .put("new_source", ddl))
        return answer.getString("decision") == "fork"
    }

    private fun canvas(id: String): CanvasInfo {
        val format = JSONObject(binding.canvasRegistry())
            .requiredObject("registry")
            .requiredArray("formats")
            .objects()
            .firstOrNull { it.requiredString("id") == id }
            ?: throw PipelineHostException("unknown_canvas_format")
        val ratio = format.getDouble("width_units") / format.getDouble("height_units")
        return CanvasInfo(Math.rint(CANVAS_BASE_PX * ratio), CANVAS_BASE_PX, ratio)
    }

    /**
     * The four limits a work records, in the server's names (`limits.py`),
     * read from the compiler budget the work was drawn under.
     */
    private fun renderLimits(operationalBudget: JSONObject): JSONObject {
        val maximum = operationalBudget.requiredObject("maximum")
        return JSONObject()
            .put("max_expanded_primitives", maximum.get("primitive_marks"))
            .put("max_expanded_per_instruction", maximum.get("maximum_per_template_primitive_marks"))
            .put("schema_count_max", maximum.get("maximum_resolved_count"))
            .put("max_instructions", maximum.get("object_templates"))
    }

    // JavaScript-safe, as SPEC and the server's pipeline issue it (c2571ac6):
    // a work Android makes may be redrawn where its seed is a JavaScript number.
    private fun newRenderSeed(): Long = SeedFactory.newRenderSeed()

    private fun sha256(value: String): String = MessageDigest.getInstance("SHA-256")
        .digest(value.encodeToByteArray())
        .joinToString("") { byte -> "%02x".format(byte.toInt() and 0xff) }

    /** Adapt the host's saved fields; the shared core owns the render identity. */
    private fun renderHash(score: JSONObject, metadata: JSONObject, fallbackCatalogId: String): String {
        val item = JSONObject()
            .put("catalog_id", fallbackCatalogId)
            .put("render_color_catalog_id", metadata.optString("render_color_catalog_id", fallbackCatalogId).ifBlank { fallbackCatalogId })
            .put("render_engine_id", metadata.optionalString("render_engine_id") ?: JSONObject.NULL)
            .put("render_engine_version", metadata.optionalString("render_engine_version") ?: JSONObject.NULL)
            .put("render_seed", metadata.opt("render_seed") ?: JSONObject.NULL)
            .put("render_wild", metadata.optBoolean("render_wild", metadata.optBoolean("wild", false)))
            .put("score", score)
        return binding.renderHash(CoreIdentityJson.encode(item))
            ?: throw PipelineHostException("invalid_render_identity_input")
    }

    private fun JSONObject.optionalString(name: String): String? =
        if (!has(name) || isNull(name)) null else optString(name).takeIf(String::isNotEmpty)

    private fun JSONObject.optionalUnsignedLong(name: String): Long? =
        optionalString(name)?.let { value ->
            runCatching { java.lang.Long.parseUnsignedLong(value) }
                .getOrElse { throw PipelineHostException("pipeline_schema_violation", it) }
        }

    private fun JSONObject.requiredArray(name: String): JSONArray =
        optJSONArray(name) ?: throw PipelineHostException("pipeline_schema_violation")

    private fun JSONArray.objects(): List<JSONObject> =
        (0 until length()).map { index ->
            optJSONObject(index) ?: throw PipelineHostException("pipeline_schema_violation")
        }

    private fun JSONObject.stringMaps(): Map<String, Map<String, String>> =
        keys().asSequence().associateWith { catalogId ->
            requiredObject(catalogId).let { colors ->
                colors.keys().asSequence().associateWith { color -> colors.requiredString(color) }
            }
        }

    private data class PreparedRun(
        val request: SharedPipelineRunRequest,
        val instructionLangRequested: String,
        val instructionLangResolved: String,
    )

    /** A running execution's settings, inherited by a fork made from it. */
    private data class InheritedRun(
        val config: PreparedPipelineConfig,
        val renderSeed: Long?,
        val instructionLang: String?,
        val uiLang: String?,
        val placementRecordJson: String? = null,
        val completionRangesJson: String? = null,
        val lawsRecordsJson: String? = null,
        val imageDdlJson: String? = null,
        val inputProvenanceJson: String? = null,
        val originalInput: String? = null,
        val parentModelsUnrecorded: Boolean? = null,
    )

    private data class RestoredRun(
        val config: PreparedPipelineConfig,
        val models: PipelineModelSelection,
        val renderSeed: Long?,
        val wild: Boolean,
        val hostOptions: JSONObject,
        val resultOptions: JSONObject,
        val hostContextJson: String,
        val authoringContext: AuthoringContext,
        val imageDdlJson: String?,
    )

    internal data class CanvasInfo(val width: Double, val height: Double, val ratio: Double)

    /**
     * The configuration a saved work's chunks are measured in: the one it was
     * saved with, as the Swift host reads it, else today's for its language,
     * canvas and catalog (a work saved without one).
     */
    private suspend fun chunkConfig(item: HistoryItemEntity, ddl: String, record: WorkCompositionRecord): JSONObject {
        record.savedConfig?.let { return it }
        val lang = InstructionLanguages.ofDdl(ddl, item.normalizedDdl, item.instructionLangResolved, "ja")
        val config = configBuilder.build(
            SharedPipelineConfigRequest(
                resolvedLanguage = lang,
                canvasFormatId = item.renderingCanvasAspect,
                catalogSelectionId = item.renderingCatalogId,
                renderSeed = newRenderSeed(),
                compositionSeed = item.compositionSeed?.let { runCatching { java.lang.Long.parseUnsignedLong(it) }.getOrNull() },
                plugins = plugins(),
                kind = "ddl",
                limits = runCatching { JSONObject(item.renderMetadataJson).optJSONObject("render_limits") }.getOrNull(),
                parentColorRecord = parentColorRecord(item),
            ),
        )
        return JSONObject(config.configJson)
    }

    /** The core's `work_boxes` with the inputs the Swift host's `compositionWorkBoxes` sends. */
    suspend fun workPlaceBoxes(item: HistoryItemEntity, record: WorkCompositionRecord = WorkCompositionRecord.NONE): String {
        val ddl = item.normalizedDdl?.takeIf { it.isNotBlank() }
            ?: return JSONObject().put("outcome", "refused").put("reason", "no_ddl").toString()
        val request = JSONObject()
            .put("action", "work_boxes")
            .put("config", chunkConfig(item, ddl, record))
            .put("ddl", ddl)
            .put("own_record", record.own ?: JSONObject.NULL)
            .put("inherited_record", record.inheritedRecord ?: JSONObject.NULL)
            .put("derivation_kind", record.derivationKind ?: JSONObject.NULL)
            .put("score", runCatching { JSONObject(item.scoreJson) }.getOrDefault(JSONObject()))
        return NativePipelineBridge.chunkMoves(request.toString().encodeToByteArray()).toString(Charsets.UTF_8)
    }

    /**
     * The chunk moved to [at] by the core's `place`, with the inputs the Swift
     * host's `compositionPlace` sends: the new DDL, and the `place` the edge
     * records (its `thing` read from the composition record's owners).
     */
    suspend fun applyWorkPlaceMove(
        item: HistoryItemEntity,
        chunk: String,
        at: String,
        record: WorkCompositionRecord = WorkCompositionRecord.NONE,
    ): WorkPlaceMove {
        val ddl = item.normalizedDdl?.takeIf { it.isNotBlank() }
            ?: throw PipelineHostException("no_ddl")
        val request = CompositionRecords.placeRequest(
            config = chunkConfig(item, ddl, record),
            ddl = ddl,
            record = record,
            chunk = chunk,
            at = at,
            score = runCatching { JSONObject(item.scoreJson) }.getOrDefault(JSONObject()),
        )
        val raw = NativePipelineBridge.chunkMoves(request.toString().encodeToByteArray()).toString(Charsets.UTF_8)
        val response = JSONObject(raw)
        if (response.optString("outcome") != "ok") {
            throw PipelineHostException(response.optString("detail").ifBlank { response.optString("reason", "place_failed") })
        }
        val movedDdl = response.optString("ddl").takeIf { it.isNotBlank() }
            ?: response.optString("source").takeIf { it.isNotBlank() }
            ?: throw PipelineHostException("place_empty_ddl")
        val place = response.optJSONObject("place") ?: throw PipelineHostException("place_missing")
        return WorkPlaceMove(movedDdl, place)
    }

    /**
     * The saved work [request] is a refinement of, before anything is moved.
     * A work without its saved conditions, and one on a canvas only the legacy
     * renderer draws, are refused here; the core refuses the rest.
     */
    internal suspend fun grabDraft(request: PaintRequest, record: WorkCompositionRecord): GrabDraft {
        val source = request.parentHistoryId?.let { readHistory(it) } ?: throw GrabRefused("saved_work_changed_or_unavailable")
        val context = source.forkContextJson?.let(::JSONObject)
        val ddl = source.history.normalizedDdl
        if (context == null || ddl.isNullOrBlank() || request.renderSeed == null || request.canvasAspect == PIXEL9_HOST_ONLY_FORMAT) {
            throw GrabRefused("saved_refinement_options_unavailable")
        }
        val scene = GrabScene(
            facts = GrabFacts(context.getJSONObject("config").toString(), record.own?.toString(),
                record.inheritedRecord?.toString(), record.derivationKind),
            ddl = ddl,
            scoreJson = source.history.scoreJson,
        )
        return GrabDraft(source.history.id, scene.scoreJson, request,
            savedRenderRequest(scene.scoreJson, request, svgProfile = "display", exactNumbers = true), scene)
    }

    internal suspend fun grabLayers(draft: GrabDraft, instructions: List<Int>): GrabLayers {
        val maxSvgBytes = readSvgLimitBytes()
        val input = """{"render":${draft.renderInput()},"held":$instructions}"""
        val output = binding.renderSavedLayers(input.encodeToByteArray(), maxSvgBytes)
        val answer = JSONObject(output.jsonBytes.toString(Charsets.UTF_8))
        if (answer.has("error")) {
            val code = answer.getString("error")
            if (code == "svg_output_too_large") throw SvgOutputLimit.renderRefusal(code, maxSvgBytes, generatedWork = true)
            throw GrabRefused(code)
        }
        return GrabLayers(output.below, output.held ?: throw GrabRefused("grab_unavailable"), output.above)
    }

    /** Draws the moved Score under its parent's own conditions. Nothing is compiled and no model is called. */
    internal suspend fun renderGrab(draft: GrabDraft): PaintResult {
        val parent = replaySource(draft.workId, draft.parentScoreJson)
        val result = renderScoreWithSource(draft.scene.scoreJson, draft.request, parent, draft.render.drawing(draft.scene.scoreJson))
        val replay = result.managedHistoryReplay ?: throw GrabRefused("saved_refinement_options_unavailable")
        return result.copy(
            normalizedDdl = draft.scene.ddl,
            managedHistoryReplay = null,
            managedMove = app.inku.mobile.data.db.ManagedMoveInput(replay, draft.scene.facts, draft.scene.moves),
        )
    }

    companion object {
        /** Convert only completed sketch outcomes to the saved-column vocabulary. */
        internal fun savedSketchResult(sketch: PipelineSketchResult): PipelineSketchResult = when (sketch.state) {
            "supplemented", "supplied" -> if (sketch.text.isNullOrBlank()) {
                PipelineSketchResult(state = "fallback")
            } else {
                sketch.copy(state = "supplemented")
            }
            "off", "not_needed", "fallback" -> PipelineSketchResult(state = sketch.state)
            else -> throw PipelineHostException("sketch_outcome_not_ready")
        }

        const val OWNER_ID = "local"
        // A canvas only Android had. Its works still draw through the legacy
        // renderer; a new work started from one uses the default canvas.
        private const val PIXEL9_HOST_ONLY_FORMAT = "pixel9_landscape_safe"
        private const val CANVAS_BASE_PX = 1000.0
    }
}

internal fun unsavedParentModelsUnrecorded(context: JSONObject, parentUnrecorded: Boolean): Boolean =
    parentUnrecorded && context.optJSONObject("provider_usage")?.length() == 0

/** A chunk moved by the core's `chunk_moves` action `place`: the DDL to draw and the answer's `place`. */
data class WorkPlaceMove(val ddl: String, val place: JSONObject)

internal fun buildCompositionRequestJson(
    enabled: Boolean,
    form: String?,
    mainLaw: String?,
    thesis: String? = null,
): String? {
    if (!enabled) return null
    return JSONObject().put("mode", "on").apply {
        form?.trim()?.takeIf { it.isNotEmpty() }?.let { put("form", it) }
        mainLaw?.trim()?.takeIf { it.isNotEmpty() }?.let { put("main_law", it) }
        thesis?.trim()?.takeIf { it.isNotEmpty() }?.let { put("thesis", it) }
    }.toString()
}
