package app.inku.mobile.pipeline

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
)
