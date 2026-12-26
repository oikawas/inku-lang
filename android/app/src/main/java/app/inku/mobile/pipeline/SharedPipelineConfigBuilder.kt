package app.inku.mobile.pipeline

import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.llm.isLocalVisionModel
import org.json.JSONArray
import org.json.JSONObject

internal fun compositionForModel(modelId: String): JSONObject =
    JSONObject().put("read", !isLocalVisionModel(modelId))

/** One definition carried by an `inku.ddl-export.v2` file, offered to a new work only. */
data class ImportedPluginDefinition(
    val definitionJson: String,
    val summary: String,
)

data class ParentColorRecord(
    val catalogId: String,
    val colorMap: Map<String, String>?,
    val labelCatalogId: String? = null,
)

data class SharedPipelineConfigRequest(
    val resolvedLanguage: String,
    val canvasFormatId: String,
    val catalogSelectionId: String,
    val renderSeed: Long? = null,
    val compositionSeed: Long? = null,
    val errorPolicy: String = "omit_and_continue",
    /** The installed packages and the ids the author switched off (the bundled `Nature.leaves` included). */
    val plugins: PluginInstallation = PluginInstallation.DEFAULT,
    /** Definitions from an imported DDL export; they win their names for this work. */
    val importedPlugins: List<ImportedPluginDefinition> = emptyList(),
    val drawingModelId: String = "",
    val canvasFit: String? = null,
    /** Set for a run written from an image: whether its DDL is reviewed beside its drawing. */
    val imageReview: Boolean? = null,
    val descriptionReview: Boolean? = null,
    val kind: String = if (imageReview != null) "image" else "description",
    val route: String = "stages",
    /** The process words (P9): the core adds them to the writer's configuration for read and draw only. */
    val kotei: Boolean = false,
    val limits: JSONObject? = null,
    val parent: PreparedPipelineConfig? = null,
    val parentCompositionSeed: Long? = null,
    val parentColorRecord: ParentColorRecord? = null,
    val placement: PositionNotation = PositionNotation.Words,
    /** The work's description, when it has one: the core reads which paint its words fix. */
    val description: String? = null,
)

data class PreparedPipelineConfig(
    val configJson: String,
    val autoCatalog: Boolean,
    val canvasFormatId: String,
    val catalogId: String,
    val renderColorMaps: Map<String, Map<String, String>>,
    val compositionSeed: Long?,
    val errorPolicy: String,
    val macroLocksJson: String,
    val macroDiagnosticsJson: String,
    val pluginContextBytes: String? = null,
    val pluginContextKind: String = "saved",
)

data class PipelineHostPolicy(
    val maxInputBytes: Int = ShippingDefaults.values.getJSONObject("envelope_limits").getInt("max_input_bytes"),
    val maxSnapshotBytes: Int = ShippingDefaults.values.getJSONObject("envelope_limits").getInt("max_snapshot_bytes"),
    val maxOutputBytes: Int = ShippingDefaults.values.getJSONObject("envelope_limits").getInt("max_output_bytes"),
    val maximumProviderAttempts: Int = ShippingDefaults.values.getJSONObject("retry").getJSONObject("catalog").getInt("max_attempts"),
    val providerAttemptTimeoutMs: Long = ShippingDefaults.values.getJSONObject("retry").getJSONObject("catalog").getLong("attempt_timeout_ms"),
    val providerTotalTimeoutMs: Long = ShippingDefaults.values.getJSONObject("retry").getJSONObject("catalog").getLong("total_timeout_ms"),
    // Stage 1 has its own budget, as on the server since 2026-09-19: its
    // models can need longer than one 120-second request, and a total equal
    // to one attempt would leave no time to retry.
    val stage1AttemptTimeoutMs: Long = ShippingDefaults.values.getJSONObject("retry").getJSONObject("stage1").getLong("attempt_timeout_ms"),
    val stage1TotalTimeoutMs: Long = ShippingDefaults.values.getJSONObject("retry").getJSONObject("stage1").getLong("total_timeout_ms"),
    val providerRetryDelayMs: Long = ShippingDefaults.values.getJSONObject("retry").getJSONObject("catalog").getLong("retry_delay_ms"),
    val maximumEffectSteps: Int = ShippingDefaults.values.getJSONObject("host_limits").getInt("max_effect_steps"),
)

/**
 * Builds host policy around Rust-owned registries, palettes, prompts, and Macro validation.
 * The envelope, macro, prompt and resource limits are the server's defaults
 * (`pipeline_defaults.py`), so a work compiles under the same bounds on both.
 */
class SharedPipelineConfigBuilder(
    private val binding: SharedPipelineBinding,
    val policy: PipelineHostPolicy = PipelineHostPolicy(),
) {
    fun build(request: SharedPipelineConfigRequest): PreparedPipelineConfig {
        requireCompatibleBinding()
        val seed = requireNotNull(request.renderSeed) { "render seed is required" }
        val parent = request.parent
        val auto = request.catalogSelectionId == CatalogSelection.AUTO_ID
        val colors = request.parentColorRecord
        val requestedCatalog = if (!auto && colors != null && request.catalogSelectionId == colors.labelCatalogId &&
            request.catalogSelectionId != colors.catalogId &&
            ColorCatalogs.find(colors.catalogId) == null
        ) colors.catalogId else request.catalogSelectionId
        val input = JSONObject()
            .put("action", "pipeline_manifest")
            .put("kind", request.kind)
            .put("language", request.resolvedLanguage)
            .put("canvas_format_id", request.canvasFormatId)
            .put("catalog", JSONObject().put("id", if (auto) "default" else requestedCatalog)
                .put("mode", if (auto) "auto" else "fixed"))
            .put("render_seed", java.lang.Long.toUnsignedString(seed))
            .put("composition_seed", request.compositionSeed.wireUnsignedOrNull())
            .put("canvas_fit", request.canvasFit ?: JSONObject.NULL)
            .put("composition_read", !isLocalVisionModel(request.drawingModelId))
            .put("limits", request.limits ?: ShippingDefaults.values.getJSONObject("limits").getJSONObject("defaults"))
            .put("definitions", JSONArray())
            .put("macro_summaries", JSONArray())
            .put("route", request.route)
            .put("reads_images", request.descriptionReview == true)
            .also { manifest ->
                if (request.kind == "description" && request.route == "read_and_draw") {
                    manifest.put("placement", request.placement.wire)
                }
            }
            .also { manifest -> request.description?.takeIf(String::isNotBlank)?.let { manifest.put("description", it) } }
            // Off sends nothing, so an off configuration is the one before the key existed.
            .also { manifest -> if (request.kotei) manifest.put("kotei", true) }
            .put("parent", if (parent != null || request.parentCompositionSeed != null || request.parentColorRecord != null) {
                JSONObject().put("config", parent?.let { JSONObject(it.configJson) } ?: JSONObject.NULL)
                    .put("composition_seed", request.parentCompositionSeed.wireUnsignedOrNull())
                    .put("catalog_id", request.parentColorRecord?.catalogId ?: JSONObject.NULL)
                    .put("color_map", request.parentColorRecord?.colorMap?.takeIf { it.isNotEmpty() }?.let { JSONObject(it) } ?: JSONObject.NULL)
            } else JSONObject.NULL)
        val parentBytes = parent?.let { it.pluginContextBytes ?: ("{\"config\":" + it.configJson +
            ",\"macro_catalog\":{\"definition_locks\":" + it.macroLocksJson + "}}") }
        val workKind = if (parent == null) "new" else parent.pluginContextKind
        // The plugin context builds this manifest first, so its refusal codes come from either call.
        fun refusal(error: SavedWorkException): PipelineHostException {
            val code = if (error.code == "unknown_canvas_format" && request.canvasFormatId == "pixel9_landscape_safe")
                "canvas_compatibility_selection_required" else error.code
            return PipelineHostException(code, error)
        }
        val pluginContext = try {
            workPluginContext(workKind, request.resolvedLanguage, request.plugins,
                request.importedPlugins, contextBytes = parentBytes.takeIf { workKind == "saved" },
                snapshotBytes = parentBytes.takeIf { workKind == "execution" }, manifest = input, drawKind = request.kind)
        } catch (error: SavedWorkException) {
            throw refusal(error)
        }
        input.put("definitions", pluginContext.getJSONArray("definitions"))
            .put("macro_summaries", pluginContext.getJSONArray("summaries"))
        val answer = try {
            SavedWorkCore.call(input)
        } catch (error: SavedWorkException) {
            throw refusal(error)
        }
        val config = answer.requiredObject("config")
        val compiler = config.requiredObject("compiler")
        val maps = answer.requiredObject("color_maps").let { objectValue ->
            objectValue.keys().asSequence().associateWith { id ->
                objectValue.requiredObject(id).let { colors ->
                    colors.keys().asSequence().associateWith { colors.getString(it) }
                }
            }
        }
        return PreparedPipelineConfig(
            configJson = config.toString(),
            autoCatalog = auto,
            canvasFormatId = compiler.requiredObject("host").requiredString("canvas_format_id"),
            catalogId = answer.requiredString("catalog_id"),
            renderColorMaps = maps,
            compositionSeed = compiler.optionalUnsignedLong("composition_seed"),
            errorPolicy = compiler.requiredString("error_policy"),
            macroLocksJson = pluginContext.getJSONArray("locks").toString(),
            macroDiagnosticsJson = pluginContext.getJSONArray("diagnostics").toString(),
        )
    }
    fun renderCommand(
        config: PreparedPipelineConfig,
        view: PipelineView,
        renderSeed: Long?,
        wild: Boolean,
    ): PipelineCommand.Render = renderCommand(config.renderColorMaps, view, renderSeed, wild)

    /** The same command from an execution's saved colors, for a drawing made mid-run. */
    fun renderCommand(
        renderColorMaps: Map<String, Map<String, String>>,
        view: PipelineView,
        renderSeed: Long?,
        wild: Boolean,
    ): PipelineCommand.Render {
        val delivery = view.deliveryJson?.let(::JSONObject)
            ?: throw PipelineHostException("score_not_ready")
        return renderCommand(renderColorMaps, delivery.requiredObject("compiler_options"), renderSeed, wild)
    }

    /**
     * The `draw_image_review` request for a snapshot waiting on it: the work's
     * own drawing options under the run's compiler, as the server's
     * `image_review_options` (Wild off). The core sets the paper and size.
     */
    fun imageReviewRequest(
        renderColorMaps: Map<String, Map<String, String>>,
        snapshot: JSONObject,
        renderSeed: Long?,
        maxSvgBytes: Long,
    ): JSONObject {
        val compiler = snapshot.requiredObject("config").requiredObject("compiler")
        val render = renderCommand(renderColorMaps, compiler, renderSeed, wild = false)
        return JSONObject()
            .put("options", JSONObject(render.optionsJson))
            .put("clip", JSONObject(render.clipJson))
            .put("max_svg_bytes", maxSvgBytes)
    }

    fun withPlacement(config: PreparedPipelineConfig, request: PaintRequest, seed: Long, direct: Boolean): PreparedPipelineConfig {
        val json = JSONObject(config.configJson)
        json.remove("reposition")
        json.remove("placement_render")
        json.put("placement_reader", request.drawingModel)
        if (direct && request.allowPlacement && request.recomposeMode == null) {
            request.reposition?.let { json.put("reposition", JSONArray(it)) }
        }
        if (direct || (!request.readAndDraw && !json.isNull("composition"))) {
            val command = renderCommand(config.renderColorMaps, json.requiredObject("compiler"), seed, request.renderWild == true)
            json.put("placement_render", JSONObject(command.optionsJson)
                .put("resolved_color_map", JSONObject(config.renderColorMaps.getValue(config.catalogId))))
        }
        return config.copy(configJson = json.toString())
    }

    internal fun renderCommand(
        renderColorMaps: Map<String, Map<String, String>>,
        compiler: JSONObject,
        renderSeed: Long?,
        wild: Boolean,
    ): PipelineCommand.Render {
        val catalogId = compiler.requiredObject("host").requiredString("resolved_catalog_id")
        if (renderColorMaps[catalogId].isNullOrEmpty()) throw PipelineHostException("saved_color_catalog_unavailable")
        val maps = JSONObject()
        renderColorMaps.forEach { (id, colors) -> maps.put(id, JSONObject(colors)) }
        val answer = SavedWorkCore.call(JSONObject().put("action", "render_options")
            .put("compiler_options", compiler).put("color_maps", maps))
        val options = answer.requiredObject("options")
            .put("render_seed", renderSeed.wireUnsignedOrNull())
            .put("wild", wild)
        return PipelineCommand.Render(options.toString(), answer.requiredObject("clip").toString())
    }
    /** Reuses one saved immutable config; callers must provide its saved render maps. */
    fun fromSavedConfig(
        configJson: String,
        renderColorMaps: Map<String, Map<String, String>>,
        macroLocksJson: String = "[]",
        macroDiagnosticsJson: String = "[]",
        pluginContextBytes: String? = null,
        pluginContextKind: String = "saved",
    ): PreparedPipelineConfig {
        requireCompatibleBinding()
        val config = JSONObject(configJson)
        val compiler = config.requiredObject("compiler")
        val host = compiler.requiredObject("host")
        val canvasFormatId = host.requiredString("canvas_format_id")
        val catalogId = host.requiredString("resolved_catalog_id")
        if (renderColorMaps[catalogId].isNullOrEmpty()) {
            throw PipelineHostException("saved_color_catalog_unavailable")
        }
        val formats = JSONObject(binding.canvasRegistry())
            .requiredObject("registry")
            .requiredArray("formats")
            .objects()
        if (formats.none { it.requiredString("id") == canvasFormatId }) {
            throw PipelineHostException("saved_canvas_compatibility_required")
        }
        return PreparedPipelineConfig(
            configJson = config.toString(),
            autoCatalog = config.optJSONArray("catalogs")?.length()?.let { it > 0 } == true,
            canvasFormatId = canvasFormatId,
            catalogId = catalogId,
            renderColorMaps = renderColorMaps.mapValues { (_, value) -> value.toMap() },
            compositionSeed = compiler.optionalUnsignedLong("composition_seed"),
            errorPolicy = compiler.requiredString("error_policy"),
            macroLocksJson = JSONArray(macroLocksJson).toString(),
            macroDiagnosticsJson = JSONArray(macroDiagnosticsJson).toString(),
            pluginContextBytes = pluginContextBytes,
            pluginContextKind = pluginContextKind,
        )
    }

    /** Refuses a native library built for another pipeline protocol than this host speaks. */
    private fun requireCompatibleBinding() {
        val report = JSONObject(binding.versionReport())
        if (
            report.optString("binding_version") != BINDING_VERSION ||
            report.optString("protocol_version") != PROTOCOL_VERSION
        ) {
            throw PipelineHostException("binding_protocol_mismatch")
        }
    }

    /** Send opaque work bytes and installation state to the shared context decision. */
    internal fun workPluginContext(kind: String, language: String, plugins: PluginInstallation,
        imported: List<ImportedPluginDefinition> = emptyList(), contextBytes: String? = null,
        snapshotBytes: String? = null, manifest: JSONObject? = null, drawKind: String? = null): JSONObject =
        SavedWorkCore.call(workPluginContextRequest(kind, language, plugins, imported, contextBytes, snapshotBytes, manifest, drawKind))

    /** The `work_plugin_context` input: installed packages and switched-off ids as Swift `pluginWorkContext` sends them. */
    internal fun workPluginContextRequest(kind: String, language: String, plugins: PluginInstallation,
        imported: List<ImportedPluginDefinition> = emptyList(), contextBytes: String? = null,
        snapshotBytes: String? = null, manifest: JSONObject? = null, drawKind: String? = null): JSONObject {
        val request = JSONObject().put("action", "work_plugin_context").put("work_kind", kind)
            .put("language", language).put("packages", plugins.packagesJson(language))
            .put("disabled_packages", plugins.disabledJson())
            .put("imported", JSONArray(imported.map { JSONObject().put("definition", JSONObject(it.definitionJson)).put("note", it.summary) }))
        contextBytes?.let { request.put("context_bytes", it) }
        snapshotBytes?.let { request.put("snapshot_bytes", it) }
        drawKind?.let { request.put("draw_kind", it) }
        if (kind == "new" || drawKind == "description") request.put("manifest", manifest ?: JSONObject()
            .put("kind", "description").put("language", language)
            .put("catalog", JSONObject().put("id", "default").put("mode", "fixed"))
            .put("render_seed", "1").put("composition_read", true).put("route", "stages").put("reads_images", false))
        return request
    }

    /**
     * The bundled package's own words. Installed packages are not passed: this
     * list is the bundled card's, whatever else is installed.
     */
    internal fun bundledPluginWords(language: String): List<PluginWord> =
        wordsFromContext(workPluginContext("new", language, PluginInstallation.DEFAULT), language)

    fun bundledPluginDefinitions(language: String): JSONArray =
        workPluginContext("new", language, PluginInstallation.DEFAULT).getJSONArray("definitions")

    internal fun wordsForDefinitions(definitions: JSONArray, language: String): List<PluginWord> {
        val imported = (0 until definitions.length()).map { definitions.getJSONObject(it) }
            .map { ImportedPluginDefinition(it.toString(), "") }
        if (imported.isEmpty()) return emptyList()
        return wordsFromContext(workPluginContext("new", language, PluginInstallation.bundled(false), imported), language)
    }

    private fun wordsFromContext(context: JSONObject, language: String): List<PluginWord> {
        val input = JSONObject().put("source", "").put("language", language)
            .put("definitions", context.getJSONArray("definitions")).put("summaries", context.getJSONArray("summaries"))
            .put("locks", context.getJSONArray("locks")).put("compiler", context.get("compiler"))
            .put("enabled", context.getJSONArray("enabled")).put("disabled", context.getJSONArray("disabled"))
            .put("plugin_names", context.getJSONArray("plugin_names"))
        val result = JSONObject(NativePipelineBridge.pluginCalls(input.toString().encodeToByteArray()).decodeToString())
        return (result.optJSONArray("entries") ?: JSONArray()).objects().map { entry ->
            fun names(key: String): List<String> {
                val items = entry.optJSONArray(key) ?: JSONArray()
                return (0 until items.length()).map(items::getString)
            }
            PluginWord(entry.requiredString("qualified_name"), names("surface_ja"), names("surface_en"))
        }
    }

    private fun Long?.wireUnsignedOrNull(): Any =
        this?.let(java.lang.Long::toUnsignedString) ?: JSONObject.NULL

    private fun JSONObject.optionalUnsignedLong(name: String): Long? =
        if (!has(name) || isNull(name)) null else runCatching {
            java.lang.Long.parseUnsignedLong(requiredString(name))
        }.getOrElse { throw PipelineHostException("pipeline_schema_violation", it) }

    private fun JSONObject.requiredArray(name: String): JSONArray =
        optJSONArray(name) ?: throw PipelineHostException("pipeline_schema_violation")

    private fun JSONArray.objects(): List<JSONObject> =
        (0 until length()).map { index ->
            optJSONObject(index) ?: throw PipelineHostException("pipeline_schema_violation")
        }

    private companion object {
        const val BINDING_VERSION = "1.1.0"
        const val PROTOCOL_VERSION = "1.0.0"

    }
}
