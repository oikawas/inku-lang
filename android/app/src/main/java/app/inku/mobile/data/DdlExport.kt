package app.inku.mobile.data

import app.inku.mobile.pipeline.ImportedPluginDefinition
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.pipeline.SavedWorkException
import org.json.JSONArray
import org.json.JSONObject

/** The shared core owns the portable DDL format; Android owns file I/O. */
object DdlExport {
    const val SCHEMA = "inku.ddl-export.v2"

    fun build(
        source: String?, language: String, definitions: JSONArray?, summaries: JSONArray?,
        exportedFrom: JSONObject, ddlSourceOrigin: String? = null, locks: JSONArray? = null,
    ): JSONObject = SavedWorkCore.call(JSONObject().put("action", "ddl_export")
        .put("ddl", source ?: JSONObject.NULL).put("ddl_source_origin", ddlSourceOrigin ?: JSONObject.NULL)
        .put("language", language).put("definitions", definitions ?: JSONArray())
        .put("summaries", summaries ?: JSONArray()).put("locks", locks ?: JSONArray())
        .put("exported_from", exportedFrom)).getJSONObject("file")

    data class Import(
        val ddl: String?, val plugins: List<ImportedPluginDefinition>, val names: List<String>,
        val ddlSourceOrigin: String? = null, val migratedChanges: Int = 0,
        val approximatedWords: Int = 0, val approximatedDefinitionReferenceCount: Int = 0,
    )

    fun parse(text: String, fallbackLanguage: String = "ja"): Import {
        val answer = try {
            SavedWorkCore.call(JSONObject().put("action", "ddl_import").put("text", text).put("language", fallbackLanguage))
        } catch (error: SavedWorkException) {
            throw IllegalArgumentException(error.message?.substringAfter(": ") ?: error.code, error)
        }
        val items = answer.getJSONArray("plugins")
        val names = answer.getJSONArray("names")
        // Like the Swift host, an answer without the two approximation values is not a valid import.
        val approximated = answer.optJSONArray("approximated_words")
        if (approximated == null || !answer.has("approximated_definition_reference_count")) throw IllegalArgumentException("ddl_export_invalid")
        return Import(
            ddl = if (answer.isNull("ddl")) null else answer.getString("ddl"),
            plugins = (0 until items.length()).map { i -> items.getJSONObject(i).let {
                ImportedPluginDefinition(it.getJSONObject("definition").toString(), it.optString("note", ""))
            } },
            names = (0 until names.length()).map(names::getString),
            ddlSourceOrigin = if (answer.isNull("ddl_source_origin")) null else answer.optString("ddl_source_origin").ifEmpty { null },
            migratedChanges = answer.optInt("migrated_edits", 0),
            approximatedWords = approximated.length(),
            approximatedDefinitionReferenceCount = answer.getInt("approximated_definition_reference_count"),
        )
    }
}
