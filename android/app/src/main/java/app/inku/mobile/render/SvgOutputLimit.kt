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

    fun requireSvg(svg: String, maxBytes: Long, generatedWork: Boolean = true) {
        require(maxBytes in BYTES_PER_MIB..CONSUMER_BYTES) { "invalid SVG output allowance" }
        if (utf8LengthExceeds(svg, maxBytes)) {
            if (!generatedWork) throw InkuFailure { it.savedRenderRefused("output_too_large") }
            throw InkuFailure("svg_output_too_large") { it.svgOutputTooLarge((maxBytes / BYTES_PER_MIB).toInt()) }
        }
    }

    /**
     * Whether [text] is longer than [maxBytes] in UTF-8, counted without the
     * copy `toByteArray` made of an SVG of up to 64 MiB. A lone surrogate counts
     * one byte, as the encoder writes it as `?`.
     */
    internal fun utf8LengthExceeds(text: CharSequence, maxBytes: Long): Boolean {
        var bytes = 0L
        var index = 0
        val length = text.length
        while (index < length) {
            val char = text[index]
            bytes += when {
                char.code < 0x80 -> 1
                char.code < 0x800 -> 2
                Character.isHighSurrogate(char) && index + 1 < length && Character.isLowSurrogate(text[index + 1]) -> {
                    index++
                    4
                }
                Character.isSurrogate(char) -> 1
                else -> 3
            }
            if (bytes > maxBytes) return true
            index++
        }
        return false
    }
}
