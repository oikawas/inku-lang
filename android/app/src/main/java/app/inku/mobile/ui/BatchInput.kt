package app.inku.mobile.ui

import app.inku.mobile.pipeline.SavedWorkCore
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
