package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase

/** What a permanent deletion leaves to remove outside the database; null when another row shows the same thumbnail. */
internal class DeletedWorkRows(val thumbnailPath: String?)

/**
 * The rows of one permanently deleted work, as the server's
 * `HistoryPermanentDeleteWriter` leaves them: the lineage node becomes a
 * tombstone that keeps its place, the edges touching it keep only what a child
 * that stays was made by (`metadataKeptForChild`) and whether it was held where the
 * lineage no longer tells it (`keepHoldsBelow`), and the work, its annotation,
 * its link to the draft it was saved from and, when nothing else uses it, that
 * draft go.
 *
 * The caller holds the write transaction. [draftIdle] says it also holds the
 * host's session gate for the draft; without it the draft waits for the next
 * start. Null when [requireTrashed] refuses the work.
 */
internal fun deleteWorkInTransaction(
    db: SupportSQLiteDatabase, id: String, requireTrashed: Boolean, draftIdle: Boolean, at: Long,
): DeletedWorkRows? {
    fun <T> first(sql: String, vararg args: Any, read: (android.database.Cursor) -> T): T? =
        db.query(sql, args).use { if (it.moveToFirst()) read(it) else null }
    val trashed = first("SELECT h.trashed FROM history_items h JOIN history_payloads p ON p.id = h.id WHERE h.id = ?", id) { it.getInt(0) != 0 }
    if (requireTrashed && trashed != true) return null
    val (nodeId, thumbnailPath) = first("SELECT lineage_node_id, thumbnail_path FROM history_items WHERE id = ?", id) {
        (if (it.isNull(0)) null else it.getString(0)) to (if (it.isNull(1)) null else it.getString(1))
    } ?: (null to null)
    val link = first("SELECT owner_id, variation_id, revision FROM pipeline_history_links WHERE history_id = ? LIMIT 1", id) {
        Triple(it.getString(0), it.getString(1), it.getString(2))
    }
    if (nodeId != null) {
        keepHoldsBelow(db, nodeId) {
            db.execSQL("UPDATE lineage_nodes SET state = 'tombstone', history_id = NULL, description_hash = NULL, render_hash = NULL, deleted_at = ? WHERE id = ?", arrayOf<Any>(at, nodeId))
            emptyEdgeMetadataTouching(db, nodeId)
        }
    }
    for (table in listOf("work_annotations" to "history_id", "history_payloads" to "id", "history_items" to "id"))
        db.execSQL("DELETE FROM ${table.first} WHERE ${table.second} = ?", arrayOf<Any>(id))
    // As the server: the link exists only so the work can be forked, and the work is going.
    // Left behind, it kept the work's fork inputs and failed a later import of the same work.
    SavedContextStorage.deleteHistoryLinks(db, listOf(id))
    if (trashed != null && draftIdle && link != null) {
        discardDraftInTransaction(db, link.first, link.second, revision = link.third)
    }
    return DeletedWorkRows(thumbnailPath?.takeIf { path ->
        first("SELECT 1 FROM history_items WHERE thumbnail_path = ? LIMIT 1", path) { true } == null
    })
}

/**
 * Whether the drawing a completed run ends on has been a work: one saved from
 * the same draft at the same revision is there, or the work deleted for good
 * left its link (a build before 2026-12-11).
 */
internal fun completedRunWasSaved(db: SupportSQLiteDatabase, historyId: String, ownerId: String, variationId: String, revision: String): Boolean = db.query(
    "SELECT 1 FROM pipeline_history_links WHERE history_id = ? OR (owner_id = ? AND variation_id = ? AND revision = ?) LIMIT 1",
    arrayOf<Any>(historyId, ownerId, variationId, revision),
).use { it.moveToFirst() }

/** A work's link to the draft revision it was saved from. */
internal class DraftLink(val ownerId: String, val historyId: String, val variationId: String, val revision: String)

/** The links of works that a build before 2026-12-11 deleted for good; they still hold the description and the DDL. */
internal fun linksOfDeletedWorks(db: SupportSQLiteDatabase): List<DraftLink> = db.query(
    "SELECT l.owner_id, l.history_id, l.variation_id, l.revision FROM pipeline_history_links l WHERE NOT EXISTS (SELECT 1 FROM history_items h WHERE h.id = l.history_id)",
).use { buildList { while (it.moveToNext()) add(DraftLink(it.getString(0), it.getString(1), it.getString(2), it.getString(3))) } }

/**
 * Finishes the deletion of such a work. Its link is also what keeps
 * [completedRunWasSaved] true, so it goes with the execution it answers for,
 * and waits while that execution is in use. The caller holds the write
 * transaction and the host's session gate.
 */
internal fun dropLinkOfDeletedWork(db: SupportSQLiteDatabase, link: DraftLink, before: Long, restoredExecutionId: String?) {
    val inUse = db.query(
        "SELECT 1 FROM pipeline_candidate_executions WHERE owner_id = ? AND variation_id = ? AND (updated_at >= ? OR execution_id = ?) LIMIT 1",
        arrayOf<Any>(link.ownerId, link.variationId, before, restoredExecutionId.orEmpty()),
    ).use { it.moveToFirst() }
    if (inUse) return
    discardDraftInTransaction(db, link.ownerId, link.variationId, link.revision, before, restoredExecutionId)
    SavedContextStorage.deleteHistoryLinks(db, listOf(link.historyId))
}
