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
    /** False when the author disabled the bundled `Nature.leaves` package. */
    val bundledPluginsEnabled: Boolean = true,
    /** Definitions from an imported DDL export; they win their names for this work. */
    val importedPlugins: List<ImportedPluginDefinition> = emptyList(),
    val drawingModelId: String = "",
    val canvasFit: String? = null,
    /** Set for a run written from an image: whether its DDL is reviewed beside its drawing. */
    val imageReview: Boolean? = null,
    val descriptionReview: Boolean? = null,
    val kind: String = if (imageReview != null) "image" else "description",
    val route: String = "stages",
    val limits: JSONObject? = null,
    val parent: PreparedPipelineConfig? = null,
    val parentCompositionSeed: Long? = null,
    val parentColorRecord: ParentColorRecord? = null,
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
        val replaceMacros = parent == null || request.kind == "description"
        val macroCatalog = if (replaceMacros) resolveMacros(request) else null
        val entries = macroCatalog?.requiredArray("entries")?.objects().orEmpty()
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
            .put("definitions", JSONArray(entries.map { it.requiredObject("definition") }))
            .put("macro_summaries", JSONArray(entries.map { it.requiredString("summary") }))
            .put("route", request.route)
            .put("reads_images", request.descriptionReview == true)
            .put("parent", if (parent != null || request.parentCompositionSeed != null || request.parentColorRecord != null) {
                JSONObject().put("config", parent?.let { JSONObject(it.configJson) } ?: JSONObject.NULL)
                    .put("composition_seed", request.parentCompositionSeed.wireUnsignedOrNull())
                    .put("catalog_id", request.parentColorRecord?.catalogId ?: JSONObject.NULL)
                    .put("color_map", request.parentColorRecord?.colorMap?.takeIf { it.isNotEmpty() }?.let { JSONObject(it) } ?: JSONObject.NULL)
            } else JSONObject.NULL)
        val answer = try {
            SavedWorkCore.call(input)
        } catch (error: SavedWorkException) {
            val code = if (error.code == "unknown_canvas_format" && request.canvasFormatId == "pixel9_landscape_safe")
                "canvas_compatibility_selection_required" else error.code
            throw PipelineHostException(code, error)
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
            macroLocksJson = macroCatalog?.requiredArray("locks")?.toString() ?: parent?.macroLocksJson ?: "[]",
            macroDiagnosticsJson = macroCatalog?.requiredArray("diagnostics")?.toString() ?: parent?.macroDiagnosticsJson ?: "[]",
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

    private fun renderCommand(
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

    /**
     * The macro catalog for a new work. Imported definitions go ahead of the
     * installed ones and win their names, as the server's `_with_imported`
     * does; a name this device lacks, or holds with other content, is reported.
     */
    private fun resolveMacros(request: SharedPipelineConfigRequest): JSONObject {
        if (request.importedPlugins.isEmpty()) return resolveMacroCatalog(request, imported = emptyList())
        val base = resolveMacroCatalog(request, imported = emptyList())
        val installedDigests = base.requiredArray("entries").objects()
            .associate { it.requiredString("qualified_name") to it.requiredString("digest") }
        val output = resolveMacroCatalog(request, request.importedPlugins)
        val importedNames = output.requiredArray("entries").objects()
            .filter { it.optString("source_id").startsWith(IMPORTED_SOURCE) }
            .associate { it.requiredString("qualified_name") to it.requiredString("digest") }
        val diagnostics = JSONArray()
        output.requiredArray("diagnostics").objects().forEach { item ->
            val shadowed = item.optString("reason") == "duplicate_qualified_name" &&
                item.optString("qualified_name") in importedNames &&
                !item.optString("source_id").startsWith(IMPORTED_SOURCE)
            if (!shadowed) diagnostics.put(item)
        }
        importedNames.toSortedMap().forEach { (name, digest) ->
            val reason = when (installedDigests[name]) {
                null -> "imported_plugin_not_installed"
                digest -> return@forEach
                else -> "imported_plugin_differs_from_installed"
            }
            diagnostics.put(
                JSONObject()
                    .put("source_id", "imported")
                    .put("qualified_name", name)
                    .put("disposition", "used")
                    .put("reason", reason)
                    .put("warnings", JSONArray())
                    .put("findings", JSONArray()),
            )
        }
        return output.put("diagnostics", diagnostics)
    }

    /** Every name of the bundled package, including aliases, whatever its enabled state. */
    internal fun bundledPluginWords(language: String): List<PluginWord> = bundledPluginEntries(language).objects().map {
        pluginWord(it.requiredObject("definition"), it.requiredString("qualified_name"))
    }

    /** The bundled package's definitions, resolved as if it were enabled. */
    fun bundledPluginDefinitions(language: String): JSONArray {
        return JSONArray().also { definitions ->
            bundledPluginEntries(language).objects().forEach { definitions.put(it.requiredObject("definition")) }
        }
    }

    private fun bundledPluginEntries(language: String): JSONArray {
        val output = resolveMacroCatalog(
            SharedPipelineConfigRequest(
                resolvedLanguage = language,
                canvasFormatId = "square",
                catalogSelectionId = "default",
            ),
            imported = emptyList(),
        )
        return output.requiredArray("entries")
    }

    internal fun editorCatalog(language: String, enabled: Boolean, imported: List<ImportedPluginDefinition>): JSONObject =
        resolveMacroCatalog(SharedPipelineConfigRequest(resolvedLanguage = language, canvasFormatId = "square",
            catalogSelectionId = "default", bundledPluginsEnabled = enabled), imported)

    /** Ask core for visible names, including names derived from a saved v1 definition. */
    internal fun wordsForDefinitions(definitions: JSONArray, language: String): List<PluginWord> {
        val imported = (0 until definitions.length()).mapNotNull { definitions.optJSONObject(it) }
            .map { ImportedPluginDefinition(it.toString(), "plugin") }
        if (imported.isEmpty()) return emptyList()
        val catalog = editorCatalog(language, false, imported)
        val entries = catalog.requiredArray("entries").objects()
        val input = JSONObject().put("source", "").put("language", language)
            .put("definitions", JSONArray(entries.map { it.requiredObject("definition") }))
            .put("locks", app.inku.mobile.data.db.SaijikiMigration.documentLocks(catalog.requiredArray("locks")))
            .put("compiler", JSONObject.NULL)
        val result = JSONObject(NativePipelineBridge.pluginCalls(input.toString().toByteArray()).decodeToString())
        return (result.optJSONArray("entries") ?: JSONArray()).objects().map { entry ->
            fun names(key: String): List<String> {
                val items = entry.optJSONArray(key) ?: JSONArray()
                return (0 until items.length()).map { items.getString(it) }
            }
            PluginWord(entry.requiredString("qualified_name"), names("surface_ja"), names("surface_en"))
        }
    }

    private fun resolveMacroCatalog(
        request: SharedPipelineConfigRequest,
        imported: List<ImportedPluginDefinition>,
    ): JSONObject {
        val input = JSONObject()
            .put("maximum_entries", 64)
            .put(
                "bundled_packages",
                if (request.bundledPluginsEnabled) JSONArray().put(BUNDLED_PLUGIN_PACKAGE) else JSONArray(),
            )
            .put("language", request.resolvedLanguage)
            .put(
                "canonical",
                JSONArray().also { output ->
                    imported.forEachIndexed { index, candidate ->
                        output.put(
                            JSONObject()
                                .put("source_id", "$IMPORTED_SOURCE$index")
                                .put("definition_json", candidate.definitionJson)
                                .put("summary", candidate.summary),
                        )
                    }
                },
            )
            // No installed legacy macro is offered.
            .put("legacy", JSONArray())
        val output = JSONObject(
            binding.resolveMacroCatalog(input.toString().encodeToByteArray()).toString(Charsets.UTF_8),
        )
        if (output.optString("schema") != MACRO_CATALOG_SCHEMA || output.has("error")) {
            throw PipelineHostException("macro_catalog_resolution_failed")
        }
        return output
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
        const val MACRO_CATALOG_SCHEMA = "inku.macro-catalog-resolution.v1"
        const val IMPORTED_SOURCE = "imported:"

    }
}
