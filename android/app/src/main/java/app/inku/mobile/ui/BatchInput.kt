package app.inku.mobile.ui

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONArray
import org.json.JSONObject

// Unicode White_Space plus FEFF, matching core's batch trim. Kotlin's
// isWhitespace also includes control characters that core does not trim.
internal fun isDescriptionSpace(c: Char): Boolean = c in '\u0009'..'\u000d' ||
    c == '\u0020' || c == '\u0085' || c == '\u00a0' || c == '\u1680' ||
    c in '\u2000'..'\u200a' || c == '\u2028' || c == '\u2029' ||
    c == '\u202f' || c == '\u205f' || c == '\u3000' || c == '\ufeff'

internal fun hasDescription(text: String): Boolean = text.any { !isDescriptionSpace(it) }

internal fun trimDescription(text: String): String = text.trim(::isDescriptionSpace)

internal fun normalizeBatchText(text: String): String =
    SavedWorkCore.call(JSONObject().put("action", "batch_lines").put("text", text)).getString("text")

internal fun batchDrawableLines(text: String): List<NumberedBatchLine> {
    val rows = SavedWorkCore.call(JSONObject().put("action", "batch_lines").put("text", text)).getJSONArray("lines")
    return (0 until rows.length()).map { rows.getJSONObject(it) }
        .filter { hasDescription(it.getString("text")) }
        .map { NumberedBatchLine(it.getInt("line"), it.getString("text")) }
}

internal fun normalizeBatchHistory(items: JSONArray): List<String> {
    val rows = SavedWorkCore.call(JSONObject().put("action", "normalize_batch_prompt_history")
        .put("mode", "round").put("items", items)).getJSONArray("items")
    return (0 until rows.length()).map { rows.getString(it) }
}
