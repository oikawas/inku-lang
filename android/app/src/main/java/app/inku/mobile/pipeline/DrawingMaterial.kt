package app.inku.mobile.pipeline

import org.json.JSONArray
import org.json.JSONObject

/**
 * What a running drawing has read and written so far, for the phone's drawing
 * page. Nothing here is saved. The pipeline publishes it (stage B, after
 * Swift `PipelineHost.phoneProcessMaterial`).
 */
data class DrawingMaterial(
    val executionId: String,
    val instructions: String? = null,
    val sketch: String? = null,
    /** The composition's answer: its things quote the author's words. */
    val answer: JSONObject? = null,
    val targets: JSONObject? = null,
    val layerCount: Int? = null,
    val ground: String? = null,
    val catalogId: String? = null,
    /** The instructions before the review changed them. */
    val beforeReview: String? = null,
    /** A `lineAnimation` request, once there is a Score to put together. */
    val assemblyRequest: String? = null,
    /** The support the plan chose. */
    val support: String? = null,
    /** How many instructions the Score has, once there is one. */
    val instructionCount: Int? = null,
    /** The words the reading left out. */
    val droppedCount: Int = 0,
    /** What the composition's laws aim at, when the core lists it as lines. */
    val targetLines: List<String> = emptyList(),
) {
    /** The Score's request goes once the picture is drawn, and a page may see only the last report: it is kept for the run. */
    internal fun after(last: DrawingMaterial?): DrawingMaterial =
        if (assemblyRequest != null || last?.executionId != executionId) this else copy(assemblyRequest = last.assemblyRequest)
}

/**
 * The material of an execution's [snapshot], with the names Swift's
 * `phoneProcessMaterial` reads. [sketch] is the core's own projection of it.
 */
internal fun drawingMaterialOf(snapshot: JSONObject, sketch: String?, assemblyRequest: String? = null): DrawingMaterial {
    val description = snapshot.optJSONObject("description_ddl")
    val composition = description?.optJSONObject("composition") ?: snapshot.optJSONObject("composition")
    val plan = snapshot.optJSONObject("composition")?.optJSONObject("plan")
        ?: snapshot.optJSONObject("laws")?.optJSONObject("composed")?.optJSONObject("plan")
        ?: snapshot.optJSONObject("colors")?.optJSONObject("printed")?.optJSONObject("plan")
        ?: snapshot.optJSONObject("stage1_fallback_plan")
    return DrawingMaterial(
        executionId = snapshot.getString("execution_id"),
        instructions = snapshot.optJSONObject("document")?.text("source"),
        sketch = sketch,
        answer = composition?.optJSONObject("answer"),
        targets = composition?.optJSONObject("targets"),
        layerCount = plan?.optJSONArray("layers")?.length(),
        ground = description?.optJSONObject("composition")?.optJSONObject("colors")?.text("ground"),
        catalogId = snapshot.optJSONObject("config")?.optJSONObject("compiler")?.optJSONObject("host")?.text("resolved_catalog_id"),
        beforeReview = description?.text("before_review") ?: snapshot.optJSONObject("image_ddl")?.text("before_review"),
        assemblyRequest = assemblyRequest,
        support = plan?.text("ground"),
        instructionCount = scoreInstructions(snapshot),
        droppedCount = description?.optJSONArray("dropped_items")?.length() ?: 0,
        targetLines = composition?.optJSONArray("targets")?.let { rows ->
            (0 until rows.length()).mapNotNull { rows.opt(it) as? String }
        }.orEmpty(),
    )
}

internal fun scoreInstructions(snapshot: JSONObject): Int? =
    snapshot.optJSONObject("delivery")?.optJSONObject("score")?.let { it.optJSONArray("instructions") ?: it.optJSONArray("commands") }?.length()

/**
 * The core's `line_animation` request (Swift `PipelineHost.lineAnimationRequest`).
 * [savedSvg] is only compared with the last frame; a drawing under way has none.
 */
internal fun lineAnimationRequest(
    document: JSONObject,
    config: JSONObject,
    options: JSONObject,
    clip: JSONObject,
    savedScore: JSONObject,
    savedSvg: String,
): String {
    val compiler = JSONObject().also { copy ->
        val saved = config.getJSONObject("compiler")
        saved.keys().forEach { key -> if (key != "stage15_variation") copy.put(key, saved.get(key)) }
    }
    return CoreIdentityJson.encode(
        JSONObject().put("document", document).put("definitions", config.optJSONArray("definitions") ?: JSONArray())
            .put("compiler", compiler).put("options", options).put("clip", clip)
            .put("saved_svg", savedSvg).put("saved_score", savedScore)
            // The schema requires a font family even without the DDL panel.
            .put("show_ddl", false).put("frame_limit", ASSEMBLY_FRAMES).put("font_family", ""),
    )
}

/** The most pictures the assembly shows (Swift `previewFrameCount`). */
internal const val ASSEMBLY_FRAMES = 8

private fun JSONObject.text(name: String): String? = (opt(name) as? String)?.takeIf(String::isNotEmpty)
