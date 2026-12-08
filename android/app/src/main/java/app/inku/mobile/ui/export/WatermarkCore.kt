package app.inku.mobile.ui.export

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.SavedWorkCore
import java.util.Base64
import org.json.JSONObject

data class WatermarkSettings(
    val enabled: Boolean = true,
    val includeRenderHash: Boolean = true,
    val includeWorkId: Boolean = false,
    val includeCreatedAt: Boolean = false,
    val includeExportKind: Boolean = false,
    val author: String = "",
    val visible: Boolean = false,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("enabled", enabled)
        .put("include_render_hash", includeRenderHash)
        .put("include_work_id", includeWorkId)
        .put("include_created_at", includeCreatedAt)
        .put("include_export_kind", includeExportKind)
        .put("author", truncateCodePoints(author.trim(), 120))
        .put("visible", visible)

    companion object {
        internal fun truncateCodePoints(text: String, maxCodePoints: Int): String {
            if (text.codePointCount(0, text.length) <= maxCodePoints) return text
            return text.substring(0, text.offsetByCodePoints(0, maxCodePoints))
        }

        fun fromJson(raw: String?): WatermarkSettings {
            if (raw.isNullOrBlank()) return WatermarkSettings()
            return runCatching {
                val obj = JSONObject(raw)
                val author = if (obj.isNull("author")) "" else truncateCodePoints(obj.optString("author", ""), 120)
                WatermarkSettings(
                    enabled = obj.optBoolean("enabled", true),
                    includeRenderHash = obj.optBoolean("include_render_hash", true),
                    includeWorkId = obj.optBoolean("include_work_id", false),
                    includeCreatedAt = obj.optBoolean("include_created_at", false),
                    includeExportKind = obj.optBoolean("include_export_kind", false),
                    author = author,
                    visible = obj.optBoolean("visible", false),
                )
            }.getOrDefault(WatermarkSettings())
        }
    }
}

data class WatermarkContext(
    val renderHash: String? = null,
    val workId: String? = null,
    val createdAtMs: Long? = null,
    val exportKind: String? = null,
) {
    fun toJson(): JSONObject = JSONObject().apply {
        renderHash?.takeIf { it.isNotBlank() }?.let { put("render_hash", it) }
        workId?.takeIf { it.isNotBlank() }?.let { put("work_id", it) }
        createdAtMs?.let { put("created_at_ms", it) }
        exportKind?.takeIf { it.isNotBlank() }?.let { put("export_kind", it) }
    }

    companion object {
        fun fromItem(item: HistoryItemEntity, exportKind: String): WatermarkContext =
            WatermarkContext(
                renderHash = item.renderHash?.takeIf { it.isNotBlank() },
                workId = item.id.takeIf { it.isNotBlank() },
                createdAtMs = item.createdAt,
                exportKind = exportKind,
            )
    }
}

/**
 * Shared electronic watermark wrapper calling core's `saved_work` actions:
 * `watermark_svg`, `watermark_png`, and `watermark_read`.
 */
object WatermarkCore {
    fun applySvg(
        svg: String,
        settings: WatermarkSettings = WatermarkSettings(),
        context: WatermarkContext = WatermarkContext(),
        allowVisible: Boolean = true,
    ): String {
        if (!settings.enabled) return svg
        val answer = SavedWorkCore.call(
            JSONObject()
                .put("action", "watermark_svg")
                .put("svg", svg)
                .put("settings", settings.toJson())
                .put("context", context.toJson())
                .put("allow_visible", allowVisible),
        )
        if (!answer.optBoolean("applied", false)) return svg
        return answer.optString("svg", svg)
    }

    fun applyPng(
        png: ByteArray,
        settings: WatermarkSettings = WatermarkSettings(),
        context: WatermarkContext = WatermarkContext(),
    ): ByteArray {
        if (!settings.enabled) return png
        val answer = SavedWorkCore.call(
            JSONObject()
                .put("action", "watermark_png")
                .put("png_base64", Base64.getEncoder().encodeToString(png))
                .put("settings", settings.toJson())
                .put("context", context.toJson()),
        )
        if (!answer.optBoolean("applied", false)) return png
        return Base64.getDecoder().decode(answer.getString("png_base64"))
    }

    fun readSvg(svg: String): JSONObject = SavedWorkCore.call(
        JSONObject()
            .put("action", "watermark_read")
            .put("svg", svg),
    )

    fun readPng(png: ByteArray): JSONObject = SavedWorkCore.call(
        JSONObject()
            .put("action", "watermark_read")
            .put("png_base64", Base64.getEncoder().encodeToString(png)),
    )
}
