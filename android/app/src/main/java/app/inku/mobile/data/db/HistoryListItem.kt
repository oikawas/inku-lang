package app.inku.mobile.data.db

import androidx.room.ColumnInfo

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
)
