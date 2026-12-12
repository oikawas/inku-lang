package app.inku.mobile.pipeline

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.model.CanvasAspects
import org.json.JSONArray
import org.json.JSONObject

/** Builds the saved-performance request in the same form as the Server. */
internal fun onpuInput(work: HistoryItemEntity, context: JSONObject?): JSONObject {
    require(!work.trashed) { "onpu_unavailable" }
    val ddl = work.normalizedDdl
    require(ddl == null || ddl.codePointCount(0, ddl.length) <= 100_000) { "input_budget_exceeded" }
    require(work.scoreJson.toByteArray(Charsets.UTF_8).size <= 16 * 1024 * 1024) { "input_budget_exceeded" }
    val score = JSONObject(work.scoreJson.ifEmpty { "{}" })
    val metadata = JSONObject(work.renderMetadataJson)
    val language = work.instructionLangResolved?.takeIf { it == "ja" || it == "en" }
    val storedCatalog = metadata.optString("render_color_catalog_id").takeIf { it.isNotBlank() && it != "null" }
    val catalog = work.colorCatalogId ?: storedCatalog ?: "default"
    val colors = metadata.optJSONObject("render_color_map")?.takeIf { it.length() > 0 }
    val canvas = CanvasAspects.newSelectionOrDefault(work.renderingCanvasAspect)
    fun limits(value: JSONObject): JSONObject = SavedWorkCore.call(JSONObject().put("action", "normalize_limits")
        .put("mode", "round").put("settings", value)).getJSONObject("limits")
    val currentLimits = limits(JSONObject())
    val effectiveLimits = metadata.optJSONObject("render_limits")?.takeIf { it.length() > 0 }
        ?.let(::limits) ?: currentLimits
    val manifest = SavedWorkCore.call(JSONObject().put("action", "pipeline_manifest")
        .put("kind", "ddl").put("language", language ?: "ja").put("canvas_format_id", canvas)
        .put("catalog", JSONObject().put("id", if (colors == null) catalog else "default").put("mode", "fixed"))
        .put("render_seed", "0").put("composition_read", true).put("route", "stages")
        .put("reads_images", false).put("limits", currentLimits))
    val compiler = manifest.getJSONObject("config").getJSONObject("compiler")
    val rendered = SavedWorkCore.call(JSONObject().put("action", "render_options")
        .put("compiler_options", compiler).put("color_maps", manifest.getJSONObject("color_maps"))
        .put("render", manifest.getJSONObject("render")))
    val defaults = rendered.getJSONObject("options")
    val resolvedColors = colors ?: defaults.getJSONObject("resolved_color_map")
    val history = JSONObject().put("id", work.id).put("ddl", ddl ?: JSONObject.NULL)
        .put("score", score).put("render_seed", work.renderSeed ?: JSONObject.NULL)
        .put("composition_seed", work.compositionSeed ?: JSONObject.NULL).put("render_wild", work.drawnWild)
        .put("catalog_id", work.colorCatalogId ?: JSONObject.NULL)
        .put("render_canvas_aspect", work.canvasAspect ?: JSONObject.NULL)
        .put("render_canvas_aspect_id", canvas)
        .put("render_color_catalog_id", storedCatalog ?: JSONObject.NULL).put("render_color_map", resolvedColors)
    val input = if (context != null) {
        SavedWorkCore.call(JSONObject().put("action", "render_request").put("bytes", context.toString())
            .put("history", history).put("overrides", JSONObject())).getJSONObject("request")
    } else {
        JSONObject().put("request", JSONObject().put("score", score).put("options", defaults))
            .put("hard_policy", compiler.getJSONObject("hard_resource_policy"))
            .put("operational_budget", compiler.getJSONObject("operational_resource_budget"))
            .put("clip", rendered.getJSONObject("clip"))
    }
    score.optJSONObject("resource_policy")?.let { policy ->
        if (context != null && policy.optJSONObject("hard_policy") != null && policy.optJSONObject("operational_budget") != null) {
            input.put("hard_policy", policy.getJSONObject("hard_policy"))
            input.put("operational_budget", policy.getJSONObject("operational_budget"))
        }
    }
    val maximum = input.getJSONObject("operational_budget").getJSONObject("maximum")
    val mapping = ShippingDefaults.values.getJSONObject("limits").getJSONObject("budget_mapping")
    mapping.keys().forEach { key -> maximum.put(key, effectiveLimits.get(mapping.getString(key))) }
    val options = input.getJSONObject("request").getJSONObject("options")
    fun seed(value: String?): Any {
        if (value == null) return JSONObject.NULL
        val parsed = value.toBigIntegerOrNull()
        require(parsed != null && parsed.signum() >= 0 && parsed.bitLength() <= 64) { "invalid_onpu_seed" }
        return parsed
    }
    options.put("canvas", defaults.get("canvas")).put("canvas_aspect_id", defaults.get("canvas_aspect_id"))
        .put("resolved_color_map", resolvedColors)
        .put("catalog_id", if (colors != null) storedCatalog ?: catalog else defaults.get("catalog_id"))
        .put("render_seed", seed(work.renderSeed))
        .put("composition_seed", seed(work.compositionSeed))
        .put("wild", work.drawnWild).put("svg_profile", "display")
    input.put("ddl", ddl ?: JSONObject.NULL)
    language?.let { input.put("language", it) }
    context?.let { saved ->
        val definitions = saved.optJSONObject("config")?.optJSONArray("definitions")
        val locks = saved.optJSONObject("document")?.optJSONArray("macro_locks")
        listOf("macro_definitions" to definitions, "macro_locks" to locks).forEach { (name, array) ->
            val objects = JSONArray()
            if (array != null) for (index in 0 until array.length()) array.optJSONObject(index)?.let(objects::put)
            if (objects.length() > 0) input.put(name, objects)
        }
    }
    return input
}
