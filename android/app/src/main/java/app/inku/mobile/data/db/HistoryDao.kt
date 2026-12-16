package app.inku.mobile.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import app.inku.mobile.data.lineage.DescriptionLock
import kotlinx.coroutines.flow.Flow

/**
 * A whole work is its `history_items` row joined with its `history_payloads`
 * row (schema 15); a query that needs only the small columns reads the first.
 */
private const val WHOLE_WORK = "SELECT history_items.*, history_payloads.score_json, history_payloads.display_svg, " +
    "history_payloads.render_metadata_json FROM history_items JOIN history_payloads ON history_payloads.id = history_items.id"

@Dao
interface HistoryDao {
    @Query("SELECT id FROM history_items WHERE id IN (:ids)")
    suspend fun existingIds(ids: Collection<String>): List<String>

    @Query("$WHOLE_WORK WHERE trashed = 0 AND NOT EXISTS (SELECT 1 FROM lineage_nodes WHERE lineage_nodes.id = history_items.lineage_node_id AND lineage_nodes.state = 'lineage_only') ORDER BY created_at DESC LIMIT :limit OFFSET :offset")
    fun listActive(limit: Int, offset: Int): Flow<List<HistoryItemEntity>>

    @Query(
        "SELECT history_items.id, history_items.created_at, history_items.updated_at, history_items.original_input, history_items.normalized_ddl, history_items.ddl_source_origin, history_items.stage1_model, history_items.stage2_model, " +
            "history_items.render_hash, history_items.render_hash_short, history_items.color_catalog_id, history_items.canvas_aspect, history_items.starred, history_items.trashed, " +
            "history_items.thumbnail_path, history_items.thumbnail_width, history_items.thumbnail_height, " +
            "work_annotations.note AS annotation_note, COALESCE(work_annotations.for_revision, 0) AS for_revision " +
            "FROM history_items LEFT JOIN work_annotations ON work_annotations.history_id = history_items.id " +
            "WHERE history_items.trashed = 0 AND NOT EXISTS (SELECT 1 FROM lineage_nodes WHERE lineage_nodes.id = history_items.lineage_node_id AND lineage_nodes.state = 'lineage_only') ORDER BY history_items.created_at DESC LIMIT :limit OFFSET :offset",
    )
    fun listActiveSummaries(limit: Int, offset: Int): Flow<List<HistoryListItem>>

    /** See [DescriptionGroupFacts]. The stored context bytes are text JSON; CAST keeps SQLite from reading a BLOB as JSONB. */
    @Query(
        "SELECT history_items.id, history_items.source_text, " +
            "COALESCE((SELECT CASE WHEN json_valid(CAST(l.fork_context_bytes AS TEXT)) " +
            "THEN json_type(CAST(l.fork_context_bytes AS TEXT), '\$.image_ddl') = 'object' ELSE 0 END " +
            "FROM pipeline_history_links l WHERE l.history_id = history_items.id), 0) AS image_work " +
            "FROM history_items WHERE history_items.id IN (:ids)",
    )
    suspend fun descriptionGroupFacts(ids: List<String>): List<DescriptionGroupFacts>

    /** See [CompositionHistoryFacts]. Only [ownerId]'s link is read, as `RoomSharedPipelineStore.readHistory` does. */
    @Query(
        "SELECT history_items.id, history_items.lineage_node_id, history_items.trashed, history_items.normalized_ddl, " +
            // CASE, not AND: SQLite may evaluate both sides of an AND, and json_type on malformed text is an error.
            "(SELECT CASE WHEN json_valid(CAST(l.fork_context_bytes AS TEXT)) " +
            "THEN CASE WHEN json_type(CAST(l.fork_context_bytes AS TEXT), '\$.description_ddl.composition') = 'object' " +
            "THEN json_extract(CAST(l.fork_context_bytes AS TEXT), '\$.description_ddl.composition') END END " +
            "FROM pipeline_history_links l WHERE l.history_id = history_items.id AND l.owner_id = :ownerId) AS composition_json " +
            "FROM history_items WHERE history_items.id IN (:ids)",
    )
    suspend fun compositionHistoryFacts(ownerId: String, ids: List<String>): List<CompositionHistoryFacts>

    @Query("SELECT history_items.id, original_input, source_text, render_hash, history_payloads.render_metadata_json FROM history_items JOIN history_payloads ON history_payloads.id = history_items.id WHERE trashed = 0 AND NOT EXISTS (SELECT 1 FROM lineage_nodes WHERE lineage_nodes.id = history_items.lineage_node_id AND lineage_nodes.state = 'lineage_only') ORDER BY created_at DESC, history_items.id ASC")
    suspend fun canvasSearchEntries(): List<CanvasSearchEntry>

    @Query(
        "SELECT history_items.id, history_items.created_at, history_items.updated_at, history_items.original_input, history_items.normalized_ddl, history_items.ddl_source_origin, history_items.stage1_model, history_items.stage2_model, " +
            "history_items.render_hash, history_items.render_hash_short, history_items.color_catalog_id, history_items.canvas_aspect, history_items.starred, history_items.trashed, " +
            "history_items.thumbnail_path, history_items.thumbnail_width, history_items.thumbnail_height, " +
            "work_annotations.note AS annotation_note, COALESCE(work_annotations.for_revision, 0) AS for_revision " +
            "FROM history_items LEFT JOIN work_annotations ON work_annotations.history_id = history_items.id " +
            "WHERE history_items.trashed = 1 ORDER BY history_items.created_at DESC LIMIT :limit OFFSET :offset",
    )
    fun listTrashedSummaries(limit: Int, offset: Int): Flow<List<HistoryListItem>>

    @Query("$WHOLE_WORK WHERE history_items.id = :id LIMIT 1")
    suspend fun getById(id: String): HistoryItemEntity?

    @Query("$WHOLE_WORK WHERE history_items.id IN (:ids)")
    suspend fun lineageWorks(ids: List<String>): List<HistoryItemEntity>

    /** Only the links for this owner's requested works. The caller checks the frozen bytes before projection. */
    @Query("SELECT * FROM pipeline_history_links WHERE owner_id = :ownerId AND history_id IN (:ids) " +
        "AND CASE WHEN json_valid(CAST(fork_context_bytes AS TEXT)) THEN " +
        "json_type(CAST(fork_context_bytes AS TEXT), '\$.config.description_ddl.placement') = 'text' ELSE 0 END")
    suspend fun positionLinks(ownerId: String, ids: List<String>): List<PipelineHistoryLinkEntity>

    /** Includes lineage-only children; their thumbnail can arrive after their save. */
    @Query("$WHOLE_WORK WHERE history_items.id = :id LIMIT 1")
    fun observeById(id: String): Flow<HistoryItemEntity?>

    @Query(
        "$WHOLE_WORK WHERE thumbnail_path IS NULL OR thumbnail_path NOT LIKE :currentVersionPattern " +
            "ORDER BY created_at DESC, history_items.id DESC LIMIT :limit OFFSET :offset",
    )
    suspend fun listMissingThumbnails(currentVersionPattern: String, limit: Int, offset: Int): List<HistoryItemEntity>

    // A history row is written once and never overwritten by a second insert.
    // The server re-raises the IntegrityError a colliding primary key produces
    // (`db.py:2990-2993`) unless the caller passed an idempotency_key, so a
    // silent REPLACE here would be a judgement the server does not make.
    // Both halves of a work go in together: callers write inside a transaction
    // and use [insert] below.
    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertRow(row: HistoryRowEntity)

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertPayload(payload: HistoryPayloadEntity)

    @Query("DELETE FROM history_payloads WHERE id = :id")
    suspend fun deletePayload(id: String)

    @Query("UPDATE history_items SET starred = :starred, updated_at = :updatedAt WHERE id = :id")
    suspend fun setStarred(id: String, starred: Boolean, updatedAt: Long)

    @Query("UPDATE history_items SET trashed = :trashed, updated_at = :updatedAt WHERE id = :id")
    suspend fun setTrashed(id: String, trashed: Boolean, updatedAt: Long)

    @Query("SELECT history_items.trashed FROM history_items JOIN history_payloads ON history_payloads.id = history_items.id WHERE history_items.id = :id")
    suspend fun trashedOf(id: String): Boolean?

    /** Returns the rows updated: 0 when the work was deleted while its thumbnail was drawn. */
    @Query("UPDATE history_items SET thumbnail_path = :path, thumbnail_width = :width, thumbnail_height = :height, updated_at = :updatedAt WHERE id = :id")
    suspend fun updateThumbnail(id: String, path: String, width: Int, height: Int, updatedAt: Long): Int

    // The two columns a permanent delete needs, without loading the SVG.
    @Query("SELECT lineage_node_id FROM history_items WHERE id = :id")
    suspend fun lineageNodeIdOf(id: String): String?

    @Query("SELECT thumbnail_path FROM history_items WHERE id = :id")
    suspend fun thumbnailPathOf(id: String): String?

    @Query("SELECT DISTINCT thumbnail_path FROM history_items WHERE thumbnail_path IS NOT NULL")
    suspend fun thumbnailPaths(): List<String>

    /** Thumbnails are named by render hash, so two rows can share one file. */
    @Query("SELECT COUNT(*) FROM history_items WHERE thumbnail_path = :path")
    suspend fun countWithThumbnail(path: String): Int

    @Query("DELETE FROM history_items WHERE id = :id")
    suspend fun deleteRow(id: String)

    /** Each work's DDL and its origin, for the description lock's replay test. */
    @Query("SELECT h.id AS historyId, h.normalized_ddl AS ddl, h.ddl_source_origin AS ddlSourceOrigin, p.render_metadata_json AS metadata FROM history_items h LEFT JOIN history_payloads p ON p.id = h.id WHERE h.id IN (:ids)")
    suspend fun lockDdlOfHistories(ids: Collection<String>): List<DescriptionLock.HistoryDdl>
}

/** Writes both halves of a work; call it inside the transaction that saves the work. */
suspend fun HistoryDao.insert(item: HistoryItemEntity) {
    insertRow(item.row())
    insertPayload(item.payload())
}

/** Removes both halves of a work; call it inside the transaction that deletes it. */
suspend fun HistoryDao.deletePermanently(id: String) {
    deletePayload(id)
    deleteRow(id)
}
