package app.inku.mobile

import android.app.Activity
import app.inku.mobile.llm.ModelRoutingDefaults
import android.os.Bundle
import android.util.Base64
import android.util.Log
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.refinement.PaintSeeds
import app.inku.mobile.data.model.CameraInputOrigin
import app.inku.mobile.data.model.CameraInputProvenance
import app.inku.mobile.data.model.CompatibilityConstants
import app.inku.mobile.llm.CameraDescriptionRequest
import app.inku.mobile.llm.CameraDescriptionPrompts
import app.inku.mobile.llm.DefaultModelDownloads
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.llm.VisionImagePreparer
import app.inku.mobile.llm.VisionPrompts
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.pipeline.ImageDdlInputs
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.pipeline.SketchInput
import app.inku.mobile.security.DisplaySanitizer
import app.inku.mobile.ui.camera.CameraDrawSettings
import app.inku.mobile.ui.camera.CameraImageDdl
import java.io.File
import java.security.SecureRandom
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

class HeadlessRenderActivity : Activity() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        scope.launch {
            var runId: String? = null
            var outputDir: File? = null
            runCatching {
                validateHeadlessAuth()
                val resolvedRunId = resolveRunId()
                val resolvedOutputDir = resolveHeadlessOutputDir(resolvedRunId)
                runId = resolvedRunId
                outputDir = resolvedOutputDir
                withContext(Dispatchers.IO) {
                    resolvedOutputDir.mkdirs()
                    File(resolvedOutputDir, "status.json").writeText(JSONObject().put("status", "running").put("run_id", resolvedRunId).toString(2))
                }
                // Rendering may enter the coarse Rust boundary after cutover. Keep
                // the complete headless drawing path off the Activity/UI dispatcher.
                withContext(Dispatchers.Default) {
                    render(resolvedRunId, resolvedOutputDir)
                }
            }.onFailure { error ->
                Log.e(TAG, headlessFailureLogMessage(runId, error))
                val id = runId
                val dir = outputDir
                if (id != null && dir != null) {
                    withContext(Dispatchers.IO) {
                        dir.mkdirs()
                        File(dir, "result.json").writeText(
                            JSONObject()
                                .put("run_id", id)
                                .put("status", "error")
                                .put("error", DisplaySanitizer.redact(error.message ?: error.toString()))
                                .toString(2),
                        )
                        File(dir, "status.json").writeText(JSONObject().put("status", "error").put("run_id", id).toString(2))
                    }
                }
            }
            finish()
        }
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private suspend fun render(runId: String, outputDir: File) {
        val app = application as InkuApplication
        val repository = InkuRepository(applicationContext, app.database)
        repository.ensureDefaultModelAssets()
        repository.ensureDefaultProviderSettings()
        repository.ensureDefaultExportTemplates()

        try {
            val inputMode = intent.getStringExtra("input_mode")?.takeIf { it.isNotBlank() } ?: "paint"
            // An image input is binary; it is read by the image branch below.
            val text = if (inputMode == "image") "" else resolveInputText()
            require(inputMode == "image" || text.isNotBlank()) { "text or text_file extra is required." }

            val settings = repository.getSetting("model_selection")?.let { JSONObject(it) }
            // One model reads, writes and draws. The old vision_model extra is
            // an alias for that whole choice, never a separate image model.
            val stage1Model = intent.getStringExtra("stage1_model")?.takeIf { it.isNotBlank() }
                ?: intent.getStringExtra("stage2_model")?.takeIf { it.isNotBlank() }
                ?: intent.getStringExtra("vision_model")?.takeIf { it.isNotBlank() }
                ?: settings?.optString("stage1_model")?.takeIf { it.isNotBlank() }?.let(DefaultModelDownloads::offeredOrStandard)
                ?: ModelRoutingDefaults.stage1
            val stage2Model = stage1Model
            val catalogId = intent.getStringExtra("catalog_id")?.takeIf { it.isNotBlank() }
                ?: repository.getSetting("color_catalog")?.let { JSONObject(it).optString("value") }?.takeIf { it.isNotBlank() }
                ?: CompatibilityConstants.defaultColorCatalogId
            val canvasAspect = intent.getStringExtra("canvas_aspect")?.takeIf { it.isNotBlank() }
                ?: repository.getSetting("canvas_aspect")?.let { JSONObject(it).optString("value") }?.takeIf { it.isNotBlank() }
                ?: CompatibilityConstants.defaultCanvasAspect
            val autoRepair = intent.getBooleanExtra("auto_repair", true)
            val litertStage1PromptOptimization = if (intent.hasExtra("litert_stage1_prompt_optimization")) {
                intent.getBooleanExtra("litert_stage1_prompt_optimization", false)
            } else {
                repository.getSetting("litert_stage1_prompt_optimization")?.let { JSONObject(it).optBoolean("enabled", false) } ?: false
            }
            val saveHistory = intent.getBooleanExtra("save_history", false)
            val originalText = intent.getStringExtra("original_text")?.takeIf { it.isNotBlank() } ?: text
            // Seed words and interpretation seeds are retired; old extras are ignored.
            val seeds = PaintSeeds(
                renderSeed = intent.longExtraOrNull("render_seed"),
                compositionSeed = intent.longExtraOrNull("composition_seed"),
            )

            // A remote Vision model has the shared core write the DDL from the
            // photo, as the camera does; an on-device model keeps the
            // description route.
            val imageDdl = inputMode == "image" && CameraImageDdl.usesImageDdl(stage1Model)
            val image = if (inputMode == "image" && !imageDdl) analyzeHeadlessImage(repository, outputDir, runId, stage1Model) else null
            if (image != null && intent.getBooleanExtra("skip_draw", false)) return
            val item = when (inputMode) {
                "image" -> if (imageDdl) drawHeadlessImageDdl(repository, outputDir, stage1Model, catalogId, seeds) else {
                    val analysis = requireNotNull(image)
                    val started = System.currentTimeMillis()
                    val sketch = SketchInput(requested = intent.getStringExtra("sketch") == "on")
                    val drawn = repository.paint(
                        description = analysis.description,
                        catalogId = catalogId,
                        canvasAspect = canvasAspect,
                        stage1ModelId = stage1Model,
                        stage2ModelId = stage2Model,
                        autoRepair = autoRepair,
                        historyInput = analysis.description,
                        seeds = seeds,
                        sketch = sketch,
                        inputProvenance = analysis.provenance,
                    )
                    withContext(Dispatchers.IO) {
                        File(outputDir, "timings.json").writeText(
                            JSONObject(analysis.timings.toString())
                                .put("draw_ms", System.currentTimeMillis() - started)
                                .toString(2),
                        )
                    }
                    drawn
                }
                "ddl" -> repository.composeFromDdl(
                    description = originalText,
                    ddl = text,
                    catalogId = catalogId,
                    canvasAspect = canvasAspect,
                    stage1ModelId = stage1Model,
                    stage2ModelId = stage2Model,
                    autoRepair = autoRepair,
                    litertStage1PromptOptimization = litertStage1PromptOptimization,
                    seeds = seeds,
                )
                "score" -> repository.renderFromScore(
                    description = originalText,
                    scoreJson = text,
                    catalogId = catalogId,
                    canvasAspect = canvasAspect,
                    stage1ModelId = stage1Model,
                    stage2ModelId = stage2Model,
                    seeds = seeds,
                )
                else -> repository.paint(
                    description = text,
                    catalogId = catalogId,
                    canvasAspect = canvasAspect,
                    stage1ModelId = stage1Model,
                    stage2ModelId = stage2Model,
                    autoRepair = autoRepair,
                    historyInput = text,
                    litertStage1PromptOptimization = litertStage1PromptOptimization,
                    seeds = seeds,
                )
            }
            if (!saveHistory) {
                repository.deleteHistoryPermanently(item.id)
            }

            withContext(Dispatchers.IO) {
                File(outputDir, "input.txt").writeText(text)
                File(outputDir, "normalized.ddl").writeText(item.normalizedDdl.orEmpty())
                File(outputDir, "score.json").writeText(JSONObject(item.scoreJson).toString(2))
                File(outputDir, "output.svg").writeText(item.displaySvg)
                val metadata = JSONObject(item.renderMetadataJson)
                File(outputDir, "metadata.json").writeText(metadata.toString(2))
                val result = JSONObject()
                    .put("run_id", runId)
                    .put("status", "ok")
                    .put("history_id", item.id)
                    .put("render_hash", item.renderHash)
                    .put("render_hash_short", item.renderHashShort)
                    .put("render_engine_id", metadata.opt("render_engine_id"))
                    .put("render_engine_version", metadata.opt("render_engine_version"))
                    .put("render_canvas_aspect", metadata.opt("render_canvas_aspect_id"))
                    .put("render_canvas_aspect_id", metadata.opt("render_canvas_aspect_id"))
                    .put("render_canvas_aspect_ratio", metadata.opt("render_canvas_aspect_ratio"))
                    .put("render_color_catalog_id", metadata.opt("render_color_catalog_id"))
                    .put("render_color_catalog_name", metadata.opt("render_color_catalog_name"))
                    .put("render_color_catalog_sub", metadata.opt("render_color_catalog_sub"))
                    .put("render_color_profile", metadata.opt("render_color_profile"))
                    .put("render_color_map", metadata.opt("render_color_map"))
                    .put("stage1_model", item.stage1Model)
                    .put("stage2_model", item.stage2Model)
                    .put("catalog_id", item.colorCatalogId)
                    .put("canvas_aspect", item.canvasAspect)
                    .put("input_mode", inputMode)
                    .put("elapsed_ms", item.elapsedMs)
                    .put("normalized_ddl", item.normalizedDdl ?: JSONObject.NULL)
                    .put("ddl_source_origin", item.ddlSourceOrigin ?: JSONObject.NULL)
                    .put("score_path", "files/headless/$runId/score.json")
                    .put("svg_path", "files/headless/$runId/output.svg")
                    .put("metadata_path", "files/headless/$runId/metadata.json")
                File(outputDir, "result.json").writeText(result.toString(2))
                File(outputDir, "status.json").writeText(JSONObject().put("status", "ok").put("run_id", runId).toString(2))
            }
            Log.i(TAG, "headless render completed runId=$runId hash=${item.renderHashShort}")
        } finally {
            repository.close()
        }
    }

    private class HeadlessImageAnalysis(
        val description: String,
        val provenance: CameraInputProvenance,
        val timings: JSONObject,
    )

    /**
     * The camera path from a saved photo: normalize, observe, then write the
     * poetic description with the drawing model. Writes per-stage timings.
     */
    private suspend fun analyzeHeadlessImage(
        repository: InkuRepository,
        outputDir: File,
        runId: String,
        modelId: String,
    ): HeadlessImageAnalysis {
        val path = requireNotNull(intent.getStringExtra("text_file")?.takeIf { it.isNotBlank() }) {
            "text_file must name the image for input_mode=image."
        }
        val file = resolveHeadlessInputFile(path)
        val longEdge = intent.getIntExtra("vision_long_edge", VisionImagePreparer.MAX_LONG_EDGE)
        val languageCode = intent.getStringExtra("ui_lang")?.takeIf { it == "en" } ?: "ja"
        val prepareStarted = System.currentTimeMillis()
        val prepared = VisionImagePreparer.prepare(file, longEdge)
        val prepareMs = System.currentTimeMillis() - prepareStarted
        val warmupStarted = System.currentTimeMillis()
        if (isLocalVisionModel(modelId)) repository.warmupLocalModelIfReady(modelId)
        val warmupMs = System.currentTimeMillis() - warmupStarted
        val request = VisionAnalysisRequest(
            normalizedJpeg = prepared.jpegBytes,
            width = prepared.width,
            height = prepared.height,
            languageCode = languageCode,
            modelId = modelId,
        )
        val visionStarted = System.currentTimeMillis()
        val result = repository.analyzeVision(request)
        val visionMs = System.currentTimeMillis() - visionStarted
        val description = repository.writeCameraDescription(
            CameraDescriptionRequest(result.text, modelId, languageCode),
        )
        val timings = JSONObject()
            .put("vision_model", modelId)
            .put("prompt_version", VisionPrompts.VERSION)
            .put("image_width", prepared.width)
            .put("image_height", prepared.height)
            .put("jpeg_bytes", prepared.jpegBytes.size)
            .put("prepare_ms", prepareMs)
            .put("warmup_ms", warmupMs)
            .put("vision_ms", visionMs)
            .put("description_model", description.modelId)
            .put("description_prompt_version", CameraDescriptionPrompts.VERSION)
            .put("description_ms", description.elapsedMs)
        withContext(Dispatchers.IO) {
            File(outputDir, "observation.txt").writeText(result.text)
            File(outputDir, "description.txt").writeText(description.text)
            File(outputDir, "timings.json").writeText(timings.toString(2))
            if (intent.getBooleanExtra("skip_draw", false)) {
                File(outputDir, "result.json").writeText(
                    JSONObject().put("run_id", runId).put("status", "ok").put("description_only", true).toString(2),
                )
                File(outputDir, "status.json").writeText(JSONObject().put("status", "ok").put("run_id", runId).toString(2))
            }
        }
        return HeadlessImageAnalysis(
            description = description.text,
            provenance = CameraInputProvenance.fromAnalysis(request, result, CameraInputOrigin.PhotoPicker).copy(
                descriptionModelId = description.modelId,
                descriptionPromptVersion = CameraDescriptionPrompts.VERSION,
            ),
            timings = timings,
        )
    }

    /**
     * The camera path for a remote Vision model from a saved photo: prepare it
     * by the core's rule, have the core write and review the DDL from it, and
     * draw that execution on the paper nearest the photo. Writes the timings
     * and the run's record (`image_ddl.json`: references and rounds, no image).
     */
    private suspend fun drawHeadlessImageDdl(
        repository: InkuRepository,
        outputDir: File,
        modelId: String,
        catalogId: String,
        seeds: PaintSeeds,
    ): app.inku.mobile.data.db.HistoryItemEntity {
        val path = requireNotNull(intent.getStringExtra("text_file")?.takeIf { it.isNotBlank() }) {
            "text_file must name the image for input_mode=image."
        }
        val file = resolveHeadlessInputFile(path)
        val languageCode = intent.getStringExtra("ui_lang")?.takeIf { it == "en" } ?: "ja"
        val prepareStarted = System.currentTimeMillis()
        val prepared = ImageDdlInputs.prepare(file)
        val prepareMs = System.currentTimeMillis() - prepareStarted
        val provenance = CameraImageDdl.provenance(CameraInputOrigin.PhotoPicker, modelId, prepared)
        val settings = CameraDrawSettings(modelId, modelId, catalogId, sketchRequested = false)
        val request = CameraImageDdl.request(settings, prepared, languageCode, provenance)
            .copy(renderSeed = seeds.renderSeed)
        val writeStarted = System.currentTimeMillis()
        val written = repository.interpretImage(prepared, request)
        val writeMs = System.currentTimeMillis() - writeStarted
        val drawStarted = System.currentTimeMillis()
        val item = repository.composeFromDdl(
            description = "",
            ddl = written.normalizedDdl,
            catalogId = catalogId,
            canvasAspect = prepared.nearestFormatId,
            stage1ModelId = modelId,
            stage2ModelId = modelId,
            instructionLang = InstructionLanguages.AUTO,
            uiLang = languageCode,
            sketch = SketchInput(),
            inputProvenance = provenance,
            executionId = written.executionId,
            renderWild = false,
            canvasFit = CameraImageDdl.CANVAS_FIT,
        )
        val drawMs = System.currentTimeMillis() - drawStarted
        val record = repository.readManagedHistory(app.inku.mobile.pipeline.AndroidWorkPipeline.OWNER_ID, item.id)
            ?.forkContextJson?.let(::JSONObject)?.optJSONObject("image_ddl")
        withContext(Dispatchers.IO) {
            File(outputDir, "timings.json").writeText(
                JSONObject()
                    .put("route", provenance.route.wireValue)
                    .put("vision_model", modelId)
                    .put("original_width", prepared.originalWidth)
                    .put("original_height", prepared.originalHeight)
                    .put("image_width", prepared.reference.width)
                    .put("image_height", prepared.reference.height)
                    .put("jpeg_bytes", prepared.reference.byteLength)
                    .put("nearest_format_id", prepared.nearestFormatId)
                    .put("prepare_ms", prepareMs)
                    .put("write_ms", writeMs)
                    .put("image_stage_ms", JSONObject(item.renderMetadataJson).optLong("elapsed_image_ms"))
                    .put("draw_ms", drawMs)
                    .toString(2),
            )
            File(outputDir, "image_ddl.json").writeText(record?.toString(2) ?: "null")
        }
        return item
    }

    private suspend fun resolveInputText(): String = withContext(Dispatchers.IO) {
        val text = intent.getStringExtra("text")?.takeIf { it.isNotBlank() } ?: run {
            val path = intent.getStringExtra("text_file")?.takeIf { it.isNotBlank() } ?: return@withContext ""
            readHeadlessInputText(resolveHeadlessInputFile(path))
        }
        require(text.length <= MAX_INPUT_CHARS) { "headless input is too large: ${text.length} chars." }
        text
    }

    private fun resolveRunId(): String {
        val raw = intent.getStringExtra("run_id")?.takeIf { it.isNotBlank() } ?: "run-${System.currentTimeMillis()}"
        require(RUN_ID_PATTERN.matches(raw)) { "run_id contains unsupported characters." }
        return raw
    }

    private fun resolveHeadlessOutputDir(runId: String): File {
        val root = File(filesDir, HEADLESS_OUTPUT_DIR).canonicalFile
        cleanupHeadlessOutputs(root)
        val outputDir = File(root, runId).canonicalFile
        require(outputDir.path == root.path || outputDir.path.startsWith(root.path + File.separator)) {
            "headless output path is outside the app headless directory."
        }
        return outputDir
    }

    private fun cleanupHeadlessOutputs(root: File) {
        if (!root.isDirectory) return
        val now = System.currentTimeMillis()
        val dirs = root.listFiles()
            ?.filter { it.isDirectory }
            ?.sortedByDescending { it.lastModified() }
            .orEmpty()
        dirs.forEachIndexed { index, dir ->
            val expired = now - dir.lastModified() > HEADLESS_OUTPUT_MAX_AGE_MS
            if (index >= HEADLESS_OUTPUT_MAX_DIRS || expired) {
                dir.deleteRecursively()
            }
        }
    }

    private fun resolveHeadlessInputFile(path: String): File {
        require(path.startsWith("app:")) { "text_file must use app:$HEADLESS_INPUT_DIR/<file>." }
        val relative = path.removePrefix("app:").trimStart('/')
        require(relative.startsWith("$HEADLESS_INPUT_DIR/")) { "text_file must be under app:$HEADLESS_INPUT_DIR/." }
        val root = File(filesDir, HEADLESS_INPUT_DIR).canonicalFile
        val input = File(filesDir, relative).canonicalFile
        require(input.path.startsWith(root.path + File.separator)) { "text_file is outside the headless input directory." }
        require(input.isFile) { "text_file was not found: app:$relative" }
        return input
    }

    private fun readHeadlessInputText(file: File): String {
        file.bufferedReader(Charsets.UTF_8).use { reader ->
            val builder = StringBuilder()
            val buffer = CharArray(8192)
            while (true) {
                val read = reader.read(buffer)
                if (read < 0) return builder.toString()
                if (builder.length + read > MAX_INPUT_CHARS) {
                    throw IllegalArgumentException("headless input is too large.")
                }
                builder.append(buffer, 0, read)
            }
        }
    }

    // Debug builds export this activity for adb, so any caller must present
    // the token only `run-as` can read. Release builds do not export it
    // (build.gradle.kts), and there nothing outside the app can start it.
    private suspend fun validateHeadlessAuth() = withContext(Dispatchers.IO) {
        if (!BuildConfig.DEBUG) return@withContext
        val expected = ensureHeadlessAuthToken()
        val provided = intent.getStringExtra("auth_token")
            ?: intent.getStringExtra("headless_auth_token")
        require(provided == expected) {
            "headless auth token is missing or invalid. Read it with: adb shell run-as ${BuildConfig.APPLICATION_ID} cat files/$HEADLESS_AUTH_TOKEN_FILE"
        }
    }

    private fun ensureHeadlessAuthToken(): String {
        val file = File(filesDir, HEADLESS_AUTH_TOKEN_FILE)
        if (file.isFile) {
            file.readText().trim().takeIf { it.length >= MIN_AUTH_TOKEN_CHARS }?.let { return it }
        }
        val bytes = ByteArray(32)
        SecureRandom().nextBytes(bytes)
        val token = Base64.encodeToString(bytes, Base64.NO_WRAP or Base64.URL_SAFE or Base64.NO_PADDING)
        file.writeText(token)
        return token
    }

    private companion object {
        private const val TAG = "InkuHeadless"
        private const val HEADLESS_OUTPUT_DIR = "headless"
        private const val HEADLESS_INPUT_DIR = "headless-inputs"
        private const val HEADLESS_AUTH_TOKEN_FILE = "headless-auth-token"
        private const val MAX_INPUT_CHARS = 250_000
        private const val MIN_AUTH_TOKEN_CHARS = 32
        private const val HEADLESS_OUTPUT_MAX_DIRS = 50
        private const val HEADLESS_OUTPUT_MAX_AGE_MS = 7L * 24L * 60L * 60L * 1000L
        private val RUN_ID_PATTERN = Regex("[A-Za-z0-9._-]{1,80}")
    }
}

internal fun headlessFailureLogMessage(runId: String?, error: Throwable): String {
    val type = error::class.java.simpleName.ifBlank { "Throwable" }
    val detail = DisplaySanitizer.redact(error.message.orEmpty()).take(240)
    return "headless render failed runId=${runId ?: "-"} failure=$type detail=$detail"
}

/**
 * An absent extra is "not given", which is the server's `None`; `getLongExtra`
 * cannot say that, since its default is a number like any other.
 */
private fun android.content.Intent.longExtraOrNull(name: String): Long? {
    if (!hasExtra(name)) return null
    getStringExtra(name)?.let { return it.trim().toLongOrNull() }
    return getLongExtra(name, 0L)
}
