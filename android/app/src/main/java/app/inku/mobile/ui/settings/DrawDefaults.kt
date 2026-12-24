package app.inku.mobile.ui.settings

import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.ui.DrawRoute
import org.json.JSONArray
import org.json.JSONObject

const val SETTING_KEY_DRAW_DEFAULTS = "draw_defaults"
const val SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK = "image_upload_notice_ack"
const val IMAGE_CANVAS_MATCH_ID = "match_image"

enum class DrawDefaultPurpose(val key: String) {
    Describe("describe"),
    Image("image"),
    BatchText("batch_text"),
    BatchImage("batch_image"),
    ;

    val isImageBased: Boolean
        get() = this == Image || this == BatchImage
}

data class DrawDefaultEntry(
    val drawRoute: DrawRoute = DrawRoute.ReadAndDraw,
    val sketchMode: SketchMode = SketchMode.On,
    val descriptionComposition: Boolean = false,
    /**
     * The process words (P9, 2026-12-06): sent with a new work from words
     * without a parent; a child takes its parent's record. Off by default.
     */
    val kotei: Boolean = false,
    val renderWild: Boolean = false,
    val catalogId: String = "default",
    val canvasAspect: String = CanvasAspects.DEFAULT_ID,
    val modelId: String = "",
    val placement: PositionNotation = PositionNotation.Words,
)

/** Its own values are what a saved default without a field has always meant; [RELEASED] is where a new device starts. */
data class DrawDefaultsState(
    val describe: DrawDefaultEntry = DrawDefaultEntry(),
    val image: DrawDefaultEntry = DrawDefaultEntry(
        sketchMode = SketchMode.Off,
        canvasAspect = IMAGE_CANVAS_MATCH_ID,
    ),
    val batchText: DrawDefaultEntry = DrawDefaultEntry(),
    val batchImage: DrawDefaultEntry = DrawDefaultEntry(
        sketchMode = SketchMode.Off,
        canvasAspect = IMAGE_CANVAS_MATCH_ID,
    ),
) {
    fun forPurpose(purpose: DrawDefaultPurpose): DrawDefaultEntry = when (purpose) {
        DrawDefaultPurpose.Describe -> describe
        DrawDefaultPurpose.Image -> image
        DrawDefaultPurpose.BatchText -> batchText
        DrawDefaultPurpose.BatchImage -> batchImage
    }

    fun withPurpose(purpose: DrawDefaultPurpose, entry: DrawDefaultEntry): DrawDefaultsState = when (purpose) {
        DrawDefaultPurpose.Describe -> copy(describe = entry)
        DrawDefaultPurpose.Image -> copy(image = entry)
        DrawDefaultPurpose.BatchText -> copy(batchText = entry)
        DrawDefaultPurpose.BatchImage -> copy(batchImage = entry)
    }

    fun toJson(): String = JSONObject()
        .put(DrawDefaultPurpose.Describe.key, entryToJson(describe))
        .put(DrawDefaultPurpose.Image.key, entryToJson(image))
        .put(DrawDefaultPurpose.BatchText.key, entryToJson(batchText))
        .put(DrawDefaultPurpose.BatchImage.key, entryToJson(batchImage))
        .toString()

    companion object {
        /** The core's `release-defaults.json` without its models, which `coreDrawDefaultModel` reads. */
        val RELEASED: DrawDefaultsState = DrawDefaultsState().let { base ->
            val words = base.describe.copy(descriptionComposition = true, catalogId = CatalogSelection.AUTO_ID)
            val picture = base.image.copy(catalogId = CatalogSelection.AUTO_ID)
            DrawDefaultsState(describe = words, image = picture, batchText = words, batchImage = picture)
        }

        /** What 「既定に戻す」 writes. */
        fun defaultFor(purpose: DrawDefaultPurpose): DrawDefaultEntry = RELEASED.forPurpose(purpose)

        /** Only a device that never saved its defaults starts from [RELEASED]; whatever was saved keeps its meaning. */
        fun fromJson(raw: String?): DrawDefaultsState {
            if (raw.isNullOrBlank()) return RELEASED
            return runCatching {
                val root = JSONObject(raw)
                val defaults = DrawDefaultsState()
                DrawDefaultsState(
                    describe = parseEntry(root.optJSONObject(DrawDefaultPurpose.Describe.key), defaults.describe, allowMatchImage = false),
                    image = parseEntry(root.optJSONObject(DrawDefaultPurpose.Image.key), defaults.image, allowMatchImage = true),
                    batchText = parseEntry(root.optJSONObject(DrawDefaultPurpose.BatchText.key), defaults.batchText, allowMatchImage = false),
                    batchImage = parseEntry(root.optJSONObject(DrawDefaultPurpose.BatchImage.key), defaults.batchImage, allowMatchImage = true),
                )
            }.getOrDefault(DrawDefaultsState())
        }

        private fun entryToJson(entry: DrawDefaultEntry): JSONObject = JSONObject()
            .put("draw_route", entry.drawRoute.name)
            .put("sketch_mode", entry.sketchMode.wire)
            .put("description_composition", entry.descriptionComposition)
            .put("kotei", entry.kotei)
            .put("placement", entry.placement.wire)
            .put("render_wild", entry.renderWild)
            .put("catalog_id", entry.catalogId)
            .put("canvas_aspect", entry.canvasAspect)
            .put("model_id", entry.modelId)

        private fun parseEntry(
            obj: JSONObject?,
            fallback: DrawDefaultEntry,
            allowMatchImage: Boolean,
        ): DrawDefaultEntry {
            if (obj == null) return fallback
            val route = when (obj.optString("draw_route", fallback.drawRoute.name)) {
                DrawRoute.Stages.name -> DrawRoute.Stages
                else -> DrawRoute.ReadAndDraw
            }
            val sketch = when (obj.optString("sketch_mode", fallback.sketchMode.wire)) {
                SketchMode.Off.wire -> SketchMode.Off
                else -> SketchMode.On
            }
            val rawCanvas = obj.optString("canvas_aspect", fallback.canvasAspect).trim()
            val canvas = if (allowMatchImage && rawCanvas == IMAGE_CANVAS_MATCH_ID) {
                IMAGE_CANVAS_MATCH_ID
            } else {
                safeCanvasAspect(rawCanvas, fallback.canvasAspect)
            }
            val rawCatalog = obj.optString("catalog_id", fallback.catalogId).trim()
            val catalog = CatalogSelection.normalizedSelectionId(rawCatalog.ifBlank { fallback.catalogId })
            return DrawDefaultEntry(
                drawRoute = route,
                sketchMode = sketch,
                descriptionComposition = obj.optBoolean("description_composition", fallback.descriptionComposition),
                // A default saved before the key reads as the fallback's off.
                kotei = obj.optBoolean("kotei", fallback.kotei),
                placement = PositionNotation.recorded(obj.optString("placement")) ?: fallback.placement,
                renderWild = obj.optBoolean("render_wild", fallback.renderWild),
                catalogId = catalog,
                canvasAspect = canvas,
                modelId = obj.optString("model_id", fallback.modelId).trim(),
            )
        }
    }
}

private fun safeCanvasAspect(raw: String, fallback: String = CanvasAspects.DEFAULT_ID): String {
    val candidate = raw.trim().ifBlank { fallback }
    return runCatching { CanvasAspects.newSelectionOrDefault(candidate) }.getOrElse { candidate }
}

fun resolveImageCanvasAspect(selectedCanvasAspect: String, nearestFormatId: String): String =
    if (selectedCanvasAspect == IMAGE_CANVAS_MATCH_ID) {
        safeCanvasAspect(nearestFormatId)
    } else {
        safeCanvasAspect(selectedCanvasAspect)
    }

fun publishedModelIds(providers: List<ProviderSettingEntity>): List<String> =
    providers
        .filter { it.isEnabled }
        .flatMap { provider ->
            runCatching {
                val arr = JSONArray(provider.publishedModelsJson)
                (0 until arr.length()).mapNotNull { i ->
                    arr.optString(i).trim().takeIf { it.isNotBlank() }
                }
            }.getOrDefault(emptyList())
        }
        .distinct()
