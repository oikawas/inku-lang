package app.inku.mobile.pipeline

import org.json.JSONArray
import org.json.JSONObject

/** One installed package's words as the shared work context reads them (Swift `pluginWorkContext`). */
data class PluginPackageWords(val id: String, val words: List<Word>) {
    data class Word(val definitionJson: String, val noteJa: String, val noteEn: String) {
        /** The note in [language]; the other language's when it is empty. */
        fun summary(language: String): String {
            val primary = if (language == "en") noteEn else noteJa
            return primary.ifEmpty { if (language == "en") noteJa else noteEn }
        }
    }
}

/**
 * What a work is drawn with on this device: the readable installed packages
 * and the package ids the author switched off (the bundled one included).
 * Core decides which definitions a work receives from these two.
 */
data class PluginInstallation(
    val packages: List<PluginPackageWords> = emptyList(),
    val disabled: Set<String> = emptySet(),
) {
    /** `work_plugin_context.packages`: `{id, words:[{definition, summary}]}`. */
    fun packagesJson(language: String): JSONArray = JSONArray().also { out ->
        packages.forEach { pkg ->
            out.put(JSONObject().put("id", pkg.id).put("words", JSONArray().also { words ->
                pkg.words.forEach { word ->
                    words.put(JSONObject().put("definition", JSONObject(word.definitionJson)).put("summary", word.summary(language)))
                }
            }))
        }
    }

    fun disabledJson(): JSONArray = JSONArray().also { out -> disabled.sorted().forEach(out::put) }

    companion object {
        /** No installed package and nothing switched off. */
        val DEFAULT = PluginInstallation()

        /** Only the bundled package's switch, as before packages could be installed. */
        fun bundled(enabled: Boolean): PluginInstallation =
            if (enabled) DEFAULT else PluginInstallation(disabled = setOf(BUNDLED_PLUGIN_PACKAGE))
    }
}
