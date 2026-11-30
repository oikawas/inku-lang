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
) {
    @get:Ignore
    val searchText: String by lazy { searchText(LibrarySearchPlan.fields) }

    internal fun searchText(fields: List<String>): String = fields.joinToString("\n") { field ->
        when (field) {
            "id" -> id
            "description" -> originalInput
            "ddl" -> normalizedDdl.orEmpty()
            "render_hash" -> renderHash.orEmpty()
            "render_hash_short" -> renderHashShort
            "stage1_model" -> stage1Model.orEmpty()
            "stage2_model" -> stage2Model.orEmpty()
            "color_catalog_id" -> colorCatalogId.orEmpty()
            "canvas_aspect" -> canvasAspect.orEmpty()
            "annotation_note" -> annotationNote.orEmpty()
            else -> error("Unknown library search field: $field")
        }
    }.lowercase()
}

internal data class LibrarySearchPlan(val query: String, val fields: List<String>, val idSearch: HistoryIdSearch) {
    fun matches(item: HistoryListItem): Boolean = query.isEmpty() ||
        (if (fields == Companion.fields) item.searchText else item.searchText(fields)).contains(query) ||
        idSearch.matches(item.id, query)

    companion object {
        val fields: List<String> by lazy { forQuery("").fields }
        fun forQuery(query: String): LibrarySearchPlan {
            val answer = SavedWorkCore.call(JSONObject().put("action", "library_search_plan").put("query", query))
            val names = answer.getJSONArray("fields")
            val id = answer.getJSONObject("id_search")
            return LibrarySearchPlan(answer.getString("query"), (0 until names.length()).map { names.getString(it) },
                HistoryIdSearch(id.getBoolean("exact"), id.getBoolean("prefix"), id.getBoolean("suffix")))
        }
    }
}
