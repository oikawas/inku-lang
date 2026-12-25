package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase

/**
 * Deletes a draft nothing uses, with its executions and acknowledgments. While
 * a draft forked from it remains, its row stays for the fork to name as its
 * parent, and only its description and DDL go, as on the server
 * (`drop_drafts_left_by_deleted_works`): the fork carries its own text. The row
 * goes at a later start, once its last fork has gone.
 *
 * [revision] is what the caller knows the draft at: a deleted work's saved
 * revision, or a run's that is put away. A draft written on past it stays while
 * an execution still holds that writing; without one, the run ended in a work
 * that was deleted before, whatever the order. While other works keep the
 * draft, the executions go when none of those works was saved at [revision]:
 * left, the next start would offer the run as a drawing never saved.
 *
 * The caller holds the write transaction and the host's session gate.
 */
internal fun discardDraftInTransaction(
    db: SupportSQLiteDatabase, ownerId: String, variationId: String, revision: String? = null,
    before: Long? = null, restoredExecutionId: String? = null,
): DraftDiscardResult {
    val args = arrayOf<Any>(ownerId, variationId)
    val authority = db.query("SELECT revision, updated_at FROM variation_authority WHERE owner_id = ? AND variation_id = ?", args).use {
        if (!it.moveToFirst()) return DraftDiscardResult.Absent
        it.getString(0) to it.getLong(1)
    }
    fun exists(sql: String, vararg more: Any) = db.query(sql, arrayOf(*args, *more)).use { it.moveToFirst() }
    val works = "SELECT 1 FROM pipeline_history_links l JOIN history_items h ON h.id = l.history_id WHERE l.owner_id = ? AND l.variation_id = ?"
    val executions = "FROM pipeline_candidate_executions WHERE owner_id = ? AND variation_id = ?"
    val recent = before != null && (authority.second >= before || exists("SELECT 1 $executions AND updated_at >= ? LIMIT 1", before))
    val restored = restoredExecutionId != null && exists("SELECT 1 $executions AND execution_id = ? LIMIT 1", restoredExecutionId)
    if (exists("$works LIMIT 1")) {
        if (revision == authority.first && !recent && !restored && !exists("$works AND l.revision = ? LIMIT 1", revision))
            db.execSQL("DELETE $executions", args)
        return DraftDiscardResult.Kept("linked")
    }
    if (revision != null && authority.first != revision && exists("SELECT 1 $executions LIMIT 1")) return DraftDiscardResult.Kept("revision_moved")
    if (recent) return DraftDiscardResult.Kept("too_recent")
    if (restored) return DraftDiscardResult.Kept("busy")
    db.execSQL("DELETE $executions", args)
    db.execSQL("DELETE FROM variation_authority_actions WHERE owner_id = ? AND variation_id = ?", args)
    if (exists("SELECT 1 FROM variation_authority WHERE owner_id = ? AND parent_variation_id = ? LIMIT 1") || namedByAnUncommittedRun(db, ownerId, variationId)) {
        // Every start looks at the row again; one already empty is not written again.
        if (exists("SELECT 1 FROM variation_authority WHERE owner_id = ? AND variation_id = ? AND $EMPTIED_DRAFT")) return DraftDiscardResult.Kept("has_child")
        db.execSQL("UPDATE variation_authority SET source = '', description = '', document_json = '{}', ddl_digest = '', authority_digest = '' WHERE owner_id = ? AND variation_id = ?", args)
        return DraftDiscardResult.Emptied
    }
    db.execSQL("DELETE FROM variation_authority WHERE owner_id = ? AND variation_id = ?", args)
    return DraftDiscardResult.Discarded
}

private const val UNCOMMITTED = "NOT EXISTS (SELECT 1 FROM variation_authority v WHERE v.owner_id = e.owner_id AND v.variation_id = e.variation_id)"

/**
 * A fork that has not committed yet has no draft of its own; only the stored
 * context of its execution names the parent, whose row its first commit asks
 * for (`validateInitialContext`). Searched in SQL, so that no state is brought
 * into the app, and only the states of runs without a draft are read: the CASE
 * keeps SQLite from searching a state before it knows the run has none.
 */
private fun namedByAnUncommittedRun(db: SupportSQLiteDatabase, ownerId: String, variationId: String): Boolean = db.query(
    "SELECT 1 FROM pipeline_candidate_executions e WHERE e.owner_id = ? AND CASE WHEN $UNCOMMITTED THEN instr(CAST(e.state_bytes AS TEXT), ?) > 0 ELSE 0 END LIMIT 1",
    arrayOf<Any>(ownerId, "\"parent_variation_id\":\"$variationId\""),
).use { it.moveToFirst() }

/**
 * Removes the executions from before this process that never committed a draft:
 * no work and no draft leads to them, and only the restored one can go on. The
 * newest stays, as with the settled ones, so that an older run is not taken for
 * the one to restore.
 */
internal fun dropUncommittedExecutions(db: SupportSQLiteDatabase, ownerId: String, before: Long, restoredExecutionId: String?) = db.execSQL(
    "DELETE FROM pipeline_candidate_executions WHERE rowid IN (SELECT e.rowid FROM pipeline_candidate_executions e WHERE e.owner_id = ? AND e.updated_at < ? AND e.execution_id != ? AND $UNCOMMITTED " +
        "AND e.execution_id != (SELECT n.execution_id FROM pipeline_candidate_executions n WHERE n.owner_id = ? ORDER BY n.updated_at DESC, n.created_at DESC LIMIT 1))",
    arrayOf<Any>(ownerId, before, restoredExecutionId.orEmpty(), ownerId),
)

/** What the row of an emptied draft holds: no document, so nothing that reads one takes it. */
internal const val EMPTIED_DRAFT = "document_json = '{}'"

/**
 * Whether a settled run is only a record: a saved work holds its result, or it stopped before
 * its first instructions and so left no document. A run whose document is unsaved goes with
 * that document ([discardDraftInTransaction]).
 */
internal fun settledRunIsSpent(db: SupportSQLiteDatabase, ownerId: String, variationId: String): Boolean = db.query(
    """
    SELECT 1 WHERE EXISTS(
        SELECT 1 FROM pipeline_history_links l JOIN history_items h ON h.id = l.history_id
        WHERE l.owner_id = ? AND l.variation_id = ?
    ) OR NOT EXISTS(SELECT 1 FROM variation_authority WHERE owner_id = ? AND variation_id = ?)
    """,
    arrayOf<Any>(ownerId, variationId, ownerId, variationId),
).use { it.moveToFirst() }

/** Rechecked inside the history write transaction so a discarded authority cannot be linked. */
internal fun requireCommittedVariation(db: SupportSQLiteDatabase, ownerId: String, variationId: String, revision: String, digest: String) {
    val found = db.query(
        "SELECT 1 FROM variation_authority v JOIN variation_authority_actions a ON a.owner_id = v.owner_id AND a.variation_id = v.variation_id WHERE v.owner_id = ? AND v.variation_id = ? AND a.revision = ? AND a.ddl_digest = ? LIMIT 1",
        arrayOf<Any>(ownerId, variationId, revision, digest),
    ).use { it.moveToFirst() }
    if (!found) throw VariationNotFoundException()
}
