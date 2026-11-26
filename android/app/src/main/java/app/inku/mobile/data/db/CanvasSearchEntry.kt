package app.inku.mobile.data.db

import androidx.room.ColumnInfo
import org.json.JSONObject
import app.inku.mobile.pipeline.SavedWorkCore

data class HistoryIdSearch(val exact: Boolean, val prefix: Boolean, val suffix: Boolean) {
    fun matches(id: String, query: String): Boolean =
        (exact && id.equals(query, ignoreCase = true)) ||
            (prefix && id.startsWith(query, ignoreCase = true)) ||
            (suffix && id.endsWith(query, ignoreCase = true))

    companion object {
        fun forQuery(query: String): HistoryIdSearch {
            val answer = SavedWorkCore.call(JSONObject().put("action", "history_id_search").put("query", query))
            return HistoryIdSearch(answer.getBoolean("exact"), answer.getBoolean("prefix"), answer.getBoolean("suffix"))
        }
    }
}

/** Search only the small columns; artwork and Scores never enter the search cursor. */
data class CanvasSearchEntry(
    val id: String,
    @ColumnInfo(name = "original_input") val originalInput: String,
    @ColumnInfo(name = "source_text") val sourceText: String?,
    @ColumnInfo(name = "render_hash") val renderHash: String?,
    @ColumnInfo(name = "render_metadata_json") val renderMetadataJson: String,
) {
    /** The description's hash in the render metadata; parse it once per entry, not per query. */
    fun descriptionHash(): String =
        runCatching { JSONObject(renderMetadataJson).optString("description_hash") }.getOrDefault("")

    fun matches(raw: String): Boolean = matches(raw, descriptionHash())

    fun matches(raw: String, descriptionHash: String, idSearch: HistoryIdSearch? = null): Boolean {
        val query = raw.trim().lowercase()
        if (query.isEmpty()) return true
        if ((idSearch ?: HistoryIdSearch.forQuery(query)).matches(id, query)) return true
        if ((sourceText ?: originalInput).contains(query, ignoreCase = true)) return true
        return listOfNotNull(renderHash, descriptionHash).any { stored ->
            val hash = stored.lowercase()
            hash.startsWith(query) || hash.endsWith(query) ||
                (':' !in query && hash.substringAfter(':').startsWith(query))
        }
    }

}
