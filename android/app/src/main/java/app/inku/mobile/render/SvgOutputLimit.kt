package app.inku.mobile.render

import app.inku.mobile.ui.i18n.InkuFailure
import org.json.JSONObject

/** Runtime output allowance, independent of a work's compiler resource policy. */
object SvgOutputLimit {
    const val SETTING_KEY = "max_svg_bytes"
    val DEFAULT_MIB: Int get() = app.inku.mobile.pipeline.ShippingDefaults.values.getJSONObject("svg").getInt("default_mib")
    val MIN_MIB: Int get() = app.inku.mobile.pipeline.ShippingDefaults.values.getJSONObject("svg").getInt("min_mib")
    val MAX_MIB: Int get() = app.inku.mobile.pipeline.ShippingDefaults.values.getJSONObject("svg").getInt("max_mib")
    const val BYTES_PER_MIB = 1024L * 1024L
    val DEFAULT_BYTES: Long get() = DEFAULT_MIB * BYTES_PER_MIB
    const val CONSUMER_BYTES = 64L * BYTES_PER_MIB

    fun parseMiB(text: String): Int? = text.trim().takeIf { it.matches(Regex("[0-9]+")) }
        ?.toIntOrNull()?.takeIf { it in MIN_MIB..MAX_MIB }

    fun storedMiB(json: String?): Int = runCatching {
        val bytes = JSONObject(json ?: return DEFAULT_MIB).opt("value")
        val integer = when (bytes) {
            is Int -> bytes.toLong()
            is Long -> bytes
            else -> return DEFAULT_MIB
        }
        if (integer % BYTES_PER_MIB != 0L) return DEFAULT_MIB
        app.inku.mobile.pipeline.SavedWorkCore.call(JSONObject().put("action", "normalize_svg_limit")
            .put("mode", "round").put("value", integer / BYTES_PER_MIB)).getInt("mib")
    }.getOrDefault(DEFAULT_MIB)

    internal fun renderRefusal(code: String, maxBytes: Long, generatedWork: Boolean): InkuFailure =
        if (generatedWork && (code == "output_too_large" || code == "svg_output_too_large")) {
            InkuFailure("svg_output_too_large") { it.svgOutputTooLarge((maxBytes / BYTES_PER_MIB).toInt()) }
        } else if (!generatedWork && (code == "output_too_large" || code == "svg_output_too_large")) {
            InkuFailure { it.savedRenderRefused("output_too_large") }
        } else {
            InkuFailure { it.savedRenderRefused(code) }
        }
}
