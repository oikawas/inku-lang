package app.inku.mobile.data.db

import androidx.room.ColumnInfo
import androidx.room.Ignore
import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject

data class HistoryListItem(
    val id: String,
    @ColumnInfo(name = "created_at")
    val createdAt: Long,
    @ColumnInfo(name = "updated_at")
    val updatedAt: Long,
    @ColumnInfo(name = "original_input")
    val originalInput: String,
    @ColumnInfo(name = "normalized_ddl")
    val normalizedDdl: String?,
    @ColumnInfo(name = "stage1_model")
    val stage1Model: String?,
    @ColumnInfo(name = "stage2_model")
    val stage2Model: String?,
    @ColumnInfo(name = "render_hash")
    val renderHash: String?,
    @ColumnInfo(name = "render_hash_short")
    val renderHashShort: String,
    @ColumnInfo(name = "color_catalog_id")
    val colorCatalogId: String?,
    @ColumnInfo(name = "canvas_aspect")
    val canvasAspect: String?,
    val starred: Boolean,
    val trashed: Boolean,
    @ColumnInfo(name = "thumbnail_path")
    val thumbnailPath: String?,
    @ColumnInfo(name = "thumbnail_width")
    val thumbnailWidth: Int?,
    @ColumnInfo(name = "thumbnail_height")
    val thumbnailHeight: Int?,
    @ColumnInfo(name = "ddl_source_origin")
    val ddlSourceOrigin: String? = null,
    @ColumnInfo(name = "annotation_note")
    val annotationNote: String? = null,
    @ColumnInfo(name = "for_revision")
    val forRevision: Boolean = false,
    /** The lineage's first node, or the work itself when it has none. */
    @ColumnInfo(name = "series_key")
    val seriesKey: String = id,
    @ColumnInfo(name = "lineage_node_id")
    val lineageNodeId: String? = null,
    @ColumnInfo(name = "source_text")
    val sourceText: String? = null,
) {
    @get:Ignore
    val searchText: String by lazy { searchText(LibrarySearchPlan.fields) }

    internal fun searchText(fields: List<LibrarySearchField>): String = fields.joinToString("\n") { field ->
        val value = field.keys.firstNotNullOfOrNull { key -> storedSearchValue(field.record, key) }.orEmpty()
        when (field.transform) {
            null -> value
            "last_4_uppercase" -> value.takeLast(4).uppercase()
            else -> error("Unknown library search transform: ${field.transform}")
        }
    }.lowercase()

    private fun storedSearchValue(record: String, key: String): String? = when (record to key) {
        "history" to "id" -> id
        "history" to "title" -> null // Android does not store work titles.
        "history" to "input" -> originalInput
        "history" to "ddl" -> normalizedDdl
        "history" to "render_hash" -> renderHash
        "history" to "stage1_model" -> stage1Model
        "history" to "stage2_model" -> stage2Model
        "history" to "catalog_id" -> colorCatalogId
        "history" to "render_canvas_aspect" -> canvasAspect
        "annotation" to "note" -> annotationNote
        else -> error("Unknown library search record/key: $record/$key")
    }
}

internal data class LibrarySearchField(val name: String, val record: String, val keys: List<String>, val transform: String?)

internal data class LibrarySearchPlan(val query: String, val fields: List<LibrarySearchField>, val idSearch: HistoryIdSearch) {
    fun matches(item: HistoryListItem): Boolean = query.isEmpty() ||
        (if (fields == Companion.fields) item.searchText else item.searchText(fields)).contains(query) ||
        idSearch.matches(item.id, query)

    companion object {
        val fields: List<LibrarySearchField> by lazy { forQuery("").fields }
        fun forQuery(query: String): LibrarySearchPlan {
            val answer = SavedWorkCore.call(JSONObject().put("action", "library_search_plan").put("query", query))
            val names = answer.getJSONArray("fields")
            val id = answer.getJSONObject("id_search")
            return LibrarySearchPlan(answer.getString("query"), (0 until names.length()).map { index ->
                val field = names.getJSONObject(index)
                val keys = field.getJSONArray("keys")
                LibrarySearchField(field.getString("name"), field.getString("record"),
                    (0 until keys.length()).map { keys.getString(it) },
                    if (field.isNull("transform")) null else field.getString("transform"))
            },
                HistoryIdSearch(id.getBoolean("exact"), id.getBoolean("prefix"), id.getBoolean("suffix")))
        }
    }
}
