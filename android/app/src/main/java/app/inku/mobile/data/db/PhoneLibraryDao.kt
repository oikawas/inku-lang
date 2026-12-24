package app.inku.mobile.data.db

import androidx.room.ColumnInfo
import androidx.room.Dao
import androidx.room.Query
import androidx.room.Transaction

/** The series a work belongs to: its lineage's first node, or the work itself (Swift `seriesKeySQL`). */
internal const val SERIES_KEY = "COALESCE(lineage_nodes.root_node_id, lineage_nodes.id, history_items.id)"
internal const val SERIES_JOIN = "LEFT JOIN lineage_nodes ON lineage_nodes.id = history_items.lineage_node_id"
/** A work only the lineage keeps is in no list and no count, the trash's included (Swift `history_visibility = 'normal'`). */
private const val SHOWN = "(lineage_nodes.state IS NULL OR lineage_nodes.state <> 'lineage_only')"
private const val LISTED = "history_items.trashed = 0 AND $SHOWN"

// Named so that the host SQLite tests run the same text as Room.
internal const val HAS_LISTED_WORKS = "SELECT EXISTS (SELECT 1 FROM history_items $SERIES_JOIN WHERE $LISTED)"
internal const val ACTIVE_SERIES_KEY_OF =
    "SELECT $SERIES_KEY FROM history_items $SERIES_JOIN WHERE history_items.id = :id AND history_items.trashed = 0"
internal const val LISTED_SERIES_WORK_IDS = "SELECT history_items.id FROM history_items $SERIES_JOIN WHERE $LISTED AND $SERIES_KEY = :key " +
    "ORDER BY history_items.lineage_node_id = :key DESC, history_items.created_at ASC, history_items.id ASC"
internal const val SERIES_EDGES = "SELECT edge.child_node_id, parent.history_id AS parent_id, edge.derivation_kind, edge.metadata_json " +
    "FROM lineage_edges AS edge LEFT JOIN lineage_nodes AS parent ON parent.id = edge.parent_node_id WHERE edge.child_node_id IN (:nodeIds)"
internal const val SET_ALL_TRASHED = "UPDATE history_items SET trashed = :trashed, updated_at = :at WHERE id IN (:ids) AND trashed <> :trashed"
internal const val TRASHED_WORK_IDS = "SELECT history_items.id FROM history_items $SERIES_JOIN WHERE history_items.trashed = 1 AND $SHOWN " +
    "ORDER BY history_items.created_at DESC, history_items.id ASC"
internal const val RESTORE_ALL_TRASHED = "UPDATE history_items SET trashed = 0, updated_at = :at WHERE id IN " +
    "(SELECT history_items.id FROM history_items $SERIES_JOIN WHERE history_items.trashed = 1 AND $SHOWN)"
/** What a pack of the whole library holds (Swift `exportableWorkIDs`). */
internal const val LISTED_WORK_IDS = "SELECT history_items.id FROM history_items $SERIES_JOIN WHERE $LISTED " +
    "ORDER BY history_items.created_at ASC, history_items.id ASC"

/** What a work's edge says it changed; [parentId] is null when the parent was deleted for good. */
data class PhoneSeriesEdge(
    @ColumnInfo(name = "child_node_id") val childNodeId: String,
    @ColumnInfo(name = "parent_id") val parentId: String?,
    @ColumnInfo(name = "derivation_kind") val derivationKind: String,
    @ColumnInfo(name = "metadata_json") val metadataJson: String,
)

/** A work moved to the trash: its series, and the newest work still in it. */
data class PhoneTrashedWork(val series: String, val left: String?)

/** SQLite's variable limit is far above this; the other readers use the same chunk. */
private const val CHUNK = 500

/** The phone library's reads and its trash. Each move to or from the trash is one transaction. */
@Dao
interface PhoneLibraryDao {
    @Query(HAS_LISTED_WORKS)
    suspend fun hasListedWorks(): Boolean

    /** Null when the work is gone or in the trash. */
    @Query(ACTIVE_SERIES_KEY_OF)
    suspend fun activeSeriesKeyOf(id: String): String?

    /** The first work of the series, then the others from the oldest. */
    @Query(LISTED_SERIES_WORK_IDS)
    suspend fun listedSeriesWorkIds(key: String): List<String>

    @Query(SERIES_EDGES)
    suspend fun seriesEdges(nodeIds: List<String>): List<PhoneSeriesEdge>

    @Query(SET_ALL_TRASHED)
    suspend fun setAllTrashed(ids: List<String>, trashed: Boolean, at: Long): Int

    /** The works the trash shows, the newest first. */
    @Query(TRASHED_WORK_IDS)
    suspend fun trashedWorkIds(): List<String>

    /** Every work outside the trash, the oldest first. */
    @Query(LISTED_WORK_IDS)
    suspend fun listedWorkIds(): List<String>

    /** Brings back what [trashedWorkIds] names. */
    @Query(RESTORE_ALL_TRASHED)
    suspend fun restoreAllTrashed(at: Long): Int

    /** Returns the works it moved, without those already in the trash. */
    @Transaction
    suspend fun trashSeries(key: String, at: Long): List<String> =
        listedSeriesWorkIds(key).also { ids -> ids.chunked(CHUNK).forEach { setAllTrashed(it, true, at) } }

    /** Null when there was nothing to move. */
    @Transaction
    suspend fun trashWork(id: String, at: Long): PhoneTrashedWork? {
        val series = activeSeriesKeyOf(id) ?: return null
        setAllTrashed(listOf(id), true, at)
        return PhoneTrashedWork(series, listedSeriesWorkIds(series).lastOrNull())
    }

    @Transaction
    suspend fun restoreTrashed(ids: List<String>, at: Long) =
        ids.chunked(CHUNK).forEach { setAllTrashed(it, false, at) }
}
