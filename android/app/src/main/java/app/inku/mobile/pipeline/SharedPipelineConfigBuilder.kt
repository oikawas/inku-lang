package app.inku.mobile.pipeline

import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.ColorCatalog
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.llm.isLocalVisionModel
import java.security.MessageDigest
import org.json.JSONArray
import org.json.JSONObject

internal fun compositionForModel(modelId: String): JSONObject =
    JSONObject().put("read", !isLocalVisionModel(modelId))

/**
 * The server's `_paint_names` (`pipeline_product.py`): the catalog's names of
 * the palette's observed paints, in their order, for the color stage's table.
 * A paint the catalog does not name is null.
 */
internal fun paintNames(catalog: ColorCatalog, palette: JSONObject, language: String): JSONArray {
    val names = ColorCatalogs.paletteFor(catalog.id).entries.mapIndexed { index, (name, code) ->
        code.lowercase() to if (language == "ja") catalog.paletteNamesJa.getOrNull(index) ?: name else name
    }.toMap()
    val observations = palette.optJSONArray("observations") ?: JSONArray()
    return JSONArray().also { paints ->
        (0 until observations.length()).forEach { index ->
            val rgb = observations.getJSONObject(index).getJSONArray("concrete_rgb")
            val code = "#%02x%02x%02x".format(rgb.getInt(0), rgb.getInt(1), rgb.getInt(2))
            paints.put(names[code] ?: JSONObject.NULL)
        }
    }
}

/** One definition carried by an `inku.ddl-export.v2` file, offered to a new work only. */
data class ImportedPluginDefinition(
    val definitionJson: String,
    val summary: String,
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
    private val catalogs: List<ColorCatalog> = ColorCatalogs.all,
) {
    fun build(request: SharedPipelineConfigRequest): PreparedPipelineConfig {
        requireCompatibleBinding()
        require(request.resolvedLanguage in setOf("ja", "en")) { "resolved pipeline language required" }
        require(request.errorPolicy in setOf("stop", "omit_and_continue")) { "unknown error policy" }
        require(request.canvasFit == null || request.canvasFit == "contain") { "unknown canvas fit" }
        val registryReport = JSONObject(binding.canvasRegistry())
        val registry = registryReport.requiredObject("registry")
        val registryId = registry.requiredString("schema")
        val registryDigest = registryReport.requiredString("digest")
        val canvas = registry.requiredArray("formats").objects()
            .firstOrNull { it.requiredString("id") == request.canvasFormatId }
            ?: throw PipelineHostException(
                if (request.canvasFormatId == PIXEL9_HOST_ONLY_FORMAT) {
                    "canvas_compatibility_selection_required"
                } else {
                    "unknown_canvas_format"
                },
            )

        val autoCatalog = request.catalogSelectionId == CatalogSelection.AUTO_ID
        val selectedCatalog = if (autoCatalog) {
            catalogs.firstOrNull { it.id == "default" }
        } else {
            catalogs.firstOrNull { it.id == request.catalogSelectionId }
        } ?: throw PipelineHostException("unknown_color_catalog")

        // The laws and color stages (SPEC §12.6.4-5) follow the composition
        // reading, as the server's `default_manifest`; the core applies them only
        // to a plan the reading composed, so an on-device model is never asked.
        // The color stage estimates the drawing with the seed it is drawn with.
        val composition = compositionForModel(request.drawingModelId)
        val colorsStage = composition.getBoolean("read") && request.renderSeed != null
        val resolvedHosts = catalogs.associate { catalog ->
            catalog.id to resolvedHost(
                catalog = catalog,
                canvasFormatId = canvas.requiredString("id"),
                registryId = registryId,
                registryDigest = registryDigest,
                renderSeed = request.renderSeed,
                catalogMode = if (catalog.id == "default") "default" else "explicit",
                paintLanguage = request.resolvedLanguage.takeIf { colorsStage },
            ).also { host -> request.canvasFit?.let { host.put("canvas_fit", it) } }
        }
        val selectedHost = JSONObject(resolvedHosts.getValue(selectedCatalog.id).toString())
        val macroCatalog = resolveMacros(request)
        val entries = macroCatalog.requiredArray("entries")
        val retry = retryPolicy()
        val budgetJson = canonicalBudgetJson(ShippingDefaults.budget())
        val policyIdentity = "host-settings:" + sha256(budgetJson.encodeToByteArray())
        val compiler = JSONObject()
            .put("host", selectedHost)
            .put("composition_seed", request.compositionSeed.wireUnsignedOrNull())
            .put(
                "macro_expansion_limits",
                JSONObject()
                    .put("max_invocations", "64")
                    .put("max_depth", "16")
                    .put("max_evaluation_steps", "8192")
                    .put("max_nodes_per_invocation", "128")
                    .put("max_total_nodes", "128"),
            )
            .put("error_policy", request.errorPolicy)
            .put(
                "hard_resource_policy",
                JSONObject()
                    .put("identity", policyIdentity)
                    .put("budget", JSONObject(budgetJson)),
            )
            .put("operational_resource_budget", JSONObject(budgetJson))

        val config = JSONObject()
            .put(
                "envelope_limits",
                JSONObject()
                    .put("max_input_bytes", policy.maxInputBytes)
                    .put("max_snapshot_bytes", policy.maxSnapshotBytes)
                    .put("max_output_bytes", policy.maxOutputBytes),
            )
            .put("language", request.resolvedLanguage)
            .also { config ->
                if (autoCatalog && request.imageReview == null && request.renderSeed != null) {
                    config.put("catalog_seed", java.lang.Long.toUnsignedString(request.renderSeed))
                }
            }
            .put("composition", composition)
            .also { config ->
                if (colorsStage) {
                    config.put("laws", JSONObject())
                    config.put("colors", JSONObject().put("render_seed", request.renderSeed.wireUnsignedOrNull()))
                }
            }
            .put("compiler", compiler)
            .put("definitions", JSONArray().also { output ->
                entries.objects().forEach { output.put(it.requiredObject("definition")) }
            })
            .put("macro_summaries", JSONArray().also { output ->
                entries.objects().forEach { output.put(it.requiredString("summary")) }
            })
            .put(
                "catalogs",
                if (!autoCatalog) {
                    JSONArray()
                } else {
                    JSONArray().also { output ->
                        catalogs.forEach { catalog ->
                            output.put(
                                JSONObject()
                                    .put(
                                        "prompt",
                                        JSONObject()
                                            .put("catalog_id", catalog.id)
                                            .put("label", catalog.name)
                                            .put(
                                                "description",
                                                if (request.resolvedLanguage == "ja") catalog.subJa else catalog.sub,
                                            ),
                                    )
                                    .put(
                                        "resolved",
                                        JSONObject(resolvedHosts.getValue(catalog.id).toString())
                                            .put("catalog_mode", "explicit"),
                                    ),
                            )
                        }
                    }
                },
            )
            .put(
                "prompt_limits",
                JSONObject()
                    .put("max_catalog_entries", 64)
                    .put("max_summary_bytes", 8_192)
                    .put("max_catalog_serialized_bytes", 1024 * 1024)
                    .put("max_source_bytes", 400_000)
                    .put("max_response_bytes", app.inku.mobile.llm.MAX_PROVIDER_RESPONSE_BYTES),
            )
            .put("catalog_retry", JSONObject(retry.toString()))
            .put("stage1_retry", retryPolicy(policy.stage1AttemptTimeoutMs, policy.stage1TotalTimeoutMs))
            .put("hole_retry", JSONObject(retry.toString()))
            // The core falls back to catalog_retry (one 120 s attempt) for
            // these four; the Server gives them the Stage 1 budget
            // (pipeline_defaults.py), and so does this device.
            .put("sketch_retry", retryPolicy(policy.stage1AttemptTimeoutMs, policy.stage1TotalTimeoutMs))
            .put("composition_retry", retryPolicy(policy.stage1AttemptTimeoutMs, policy.stage1TotalTimeoutMs))
            .put("laws_retry", retryPolicy(policy.stage1AttemptTimeoutMs, policy.stage1TotalTimeoutMs))
            .put("colors_retry", retryPolicy(policy.stage1AttemptTimeoutMs, policy.stage1TotalTimeoutMs))
            // A run written from an image (SPEC §12.6.6) has the image stages;
            // the server sets the review round on for every such run.
            .also { config -> request.imageReview?.let { config.put("image", JSONObject().put("review", it)) } }
            .also { config -> request.descriptionReview?.let { config.put("description_ddl", JSONObject().put("review", it).put("colors", true)) } }

        return PreparedPipelineConfig(
            configJson = config.toString(),
            autoCatalog = autoCatalog,
            canvasFormatId = request.canvasFormatId,
            catalogId = selectedCatalog.id,
            renderColorMaps = catalogs.associate { it.id to it.renderMap },
            compositionSeed = request.compositionSeed,
            errorPolicy = request.errorPolicy,
            macroLocksJson = macroCatalog.requiredArray("locks").toString(),
            macroDiagnosticsJson = macroCatalog.requiredArray("diagnostics").toString(),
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
        val host = compiler.requiredObject("host")
        val canvasFormatId = host.requiredString("canvas_format_id")
        val catalogId = host.requiredString("resolved_catalog_id")
        val renderColorMap = renderColorMaps[catalogId]
            ?: throw PipelineHostException("saved_color_catalog_unavailable")
        val registry = JSONObject(binding.canvasRegistry()).requiredObject("registry")
        val format = registry.requiredArray("formats").objects()
            .firstOrNull { it.requiredString("id") == canvasFormatId }
            ?: throw PipelineHostException("unknown_canvas_format")
        val ratio = format.getDouble("width_units") / format.getDouble("height_units")
        val options = JSONObject()
            .put("resolved_color_map", JSONObject(renderColorMap))
            .put("catalog_id", catalogId)
            .put(
                "canvas",
                JSONObject()
                    .put("width", Math.rint(CANVAS_BASE_PX * ratio))
                    .put("height", CANVAS_BASE_PX),
            )
            .put("canvas_aspect_id", canvasFormatId)
            .put("svg_profile", "display")
            .put("render_seed", renderSeed.wireUnsignedOrNull())
            .put("composition_seed", compiler.optionalWireValue("composition_seed"))
            .put("wild", wild)
            .put("error_policy", compiler.requiredString("error_policy"))
        val clip = JSONObject()
            .put("tolerance_pixels", 0.1)
            .put("max_nodes", "50000")
            .put("max_path_elements", "200000")
            .put("max_flattened_points", "200000")
            .put("max_work", "10000000")
            .put("max_output_vertices", "200000")
        return PipelineCommand.Render(options.toString(), clip.toString())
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

    /** A description fork keeps its saved drawing policy, but offers today's plugin catalog. */
    fun withCurrentMacros(
        saved: PreparedPipelineConfig,
        language: String,
        enabled: Boolean,
        imported: List<ImportedPluginDefinition>,
    ): PreparedPipelineConfig {
        val catalog = resolveMacros(SharedPipelineConfigRequest(
            resolvedLanguage = language, canvasFormatId = saved.canvasFormatId,
            catalogSelectionId = saved.catalogId, bundledPluginsEnabled = enabled, importedPlugins = imported,
        ))
        val entries = catalog.requiredArray("entries").objects()
        val config = JSONObject(saved.configJson)
            .put("definitions", JSONArray().also { definitions -> entries.forEach { definitions.put(it.requiredObject("definition")) } })
            .put("macro_summaries", JSONArray().also { summaries -> entries.forEach { summaries.put(it.requiredString("summary")) } })
        return saved.copy(configJson = config.toString(), macroLocksJson = catalog.requiredArray("locks").toString(),
            macroDiagnosticsJson = catalog.requiredArray("diagnostics").toString())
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

    private fun resolvedHost(
        catalog: ColorCatalog,
        canvasFormatId: String,
        registryId: String,
        registryDigest: String,
        renderSeed: Long?,
        catalogMode: String,
        /** The instruction language when the run has a color stage, which names the paints. */
        paintLanguage: String? = null,
    ): JSONObject {
        val input = JSONObject()
            .put("color_map", JSONObject(catalog.renderMap))
            .put("catalog_id", catalog.id)
            .put("render_seed", renderSeed.wireUnsignedOrNull())
            .put("background", "white")
        val palette = JSONObject(
            binding.resolvePalette(input.toString().encodeToByteArray()).toString(Charsets.UTF_8),
        )
        if (palette.has("error")) throw PipelineHostException(palette.requiredString("error"))
        paintLanguage?.let { palette.put("paints", paintNames(catalog, palette, it)) }
        return JSONObject()
            .put("canvas_format_id", canvasFormatId)
            .put("canvas_format_registry_id", registryId)
            .put("canvas_format_registry_digest", registryDigest)
            .put("resolved_catalog_id", catalog.id)
            .put("catalog_mode", catalogMode)
            .put("background", "white")
            .put("palette", palette)
    }

    private fun retryPolicy(
        attemptTimeoutMs: Long = policy.providerAttemptTimeoutMs,
        totalTimeoutMs: Long = policy.providerTotalTimeoutMs,
    ) = JSONObject()
        .put("max_attempts", policy.maximumProviderAttempts)
        .put("attempt_timeout_ms", attemptTimeoutMs.toString())
        .put("total_timeout_ms", totalTimeoutMs.toString())
        .put("retry_delay_ms", policy.providerRetryDelayMs.toString())

    private fun canonicalBudgetJson(maximum: Map<String, Int>): String =
        maximum.toSortedMap().entries.joinToString(
            prefix = "{\"maximum\":{",
            postfix = "}}",
            separator = ",",
        ) { (key, value) -> "\"$key\":$value" }

    private fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256")
        .digest(bytes)
        .joinToString("") { byte -> "%02x".format(byte.toInt() and 0xff) }

    private fun Long?.wireUnsignedOrNull(): Any =
        this?.let(java.lang.Long::toUnsignedString) ?: JSONObject.NULL

    private fun JSONObject.optionalWireValue(name: String): Any =
        if (!has(name) || isNull(name)) JSONObject.NULL else get(name)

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
        const val PIXEL9_HOST_ONLY_FORMAT = "pixel9_landscape_safe"
        const val CANVAS_BASE_PX = 1000.0

    }
}
