package app.inku.mobile.data.db

import android.database.Cursor
import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.data.lineage.DESCRIPTION_LOCKED_KEY
import app.inku.mobile.data.lineage.DescriptionLock
import app.inku.mobile.data.lineage.LineagePlanner
import org.json.JSONObject

/** What the description lock walks, without the rows' other columns; also inside a write transaction. */
internal class DescriptionLockRows(private val db: SupportSQLiteDatabase) : DescriptionLock.Store {
    override fun nodesOfHistories(historyIds: Collection<String>) =
        db.rowsIn("SELECT id, history_id FROM lineage_nodes WHERE history_id IN", historyIds) { DescriptionLock.Node(it.getString(0), it.text(1)) }

    override fun nodesByIds(nodeIds: Collection<String>) =
        db.rowsIn("SELECT id, history_id FROM lineage_nodes WHERE id IN", nodeIds) { DescriptionLock.Node(it.getString(0), it.text(1)) }

    override fun edgesOfChildren(childNodeIds: Collection<String>) = db.rowsIn(
        "SELECT parent_node_id, child_node_id, derivation_kind, metadata_json FROM lineage_edges WHERE child_node_id IN", childNodeIds,
    ) { DescriptionLock.Edge(it.getString(0), it.getString(1), it.getString(2), it.getString(3)) }

    override fun ddlOfHistories(historyIds: Collection<String>) = db.rowsIn(
        "SELECT h.id, h.normalized_ddl, h.ddl_source_origin, p.render_metadata_json FROM history_items h LEFT JOIN history_payloads p ON p.id = h.id WHERE h.id IN",
        historyIds,
    ) { DescriptionLock.HistoryDdl(it.getString(0), it.text(1), it.text(2), it.text(3)) }

    override fun historyLinks(historyIds: Collection<String>) = db.rowsIn(
        "SELECT owner_id, history_id, variation_id, fork_context_bytes FROM pipeline_history_links WHERE history_id IN", historyIds,
    ) { DescriptionLock.HistoryLink(it.getString(0), it.getString(1), it.getString(2), it.getBlob(3)) }

    override fun authorities(variationIds: Collection<String>) = db.rowsIn(
        "SELECT owner_id, variation_id, authority FROM variation_authority WHERE variation_id IN", variationIds,
    ) { DescriptionLock.Authority(it.getString(0), it.getString(1), it.getString(2)) }
}

/**
 * Runs [delete], which takes the work of [nodeId] from the lineage, and keeps
 * the description lock of every work left (the server's `keep_holds_below`).
 * The nearest works left below the node whose lock the lineage then answers
 * otherwise keep the answer on their own edge; the works below those read it
 * there. Only the works below the node are read.
 */
internal fun keepHoldsBelow(db: SupportSQLiteDatabase, nodeId: String, delete: () -> Unit) {
    val heirs = linkedMapOf<String, String>()
    val gone = mutableSetOf(nodeId)
    var above: Collection<String> = listOf(nodeId)
    while (above.isNotEmpty()) {
        val below = db.rowsIn(
            "SELECT e.id, e.child_node_id, n.history_id FROM lineage_edges e JOIN lineage_nodes n ON n.id = e.child_node_id WHERE e.parent_node_id IN", above,
        ) { Triple(it.getString(0), it.getString(1), it.text(2)) }
        below.forEach { (edge, _, history) -> if (history != null) heirs[history] = edge }
        // Deleted earlier: the works below it still read through it.
        above = below.mapNotNull { (_, child, history) -> child.takeIf { history == null && gone.add(child) } }
    }
    val rows = DescriptionLockRows(db)
    val held = DescriptionLock.lockedHistoryIds(rows, heirs.keys)
    delete()
    val now = DescriptionLock.lockedHistoryIds(rows, heirs.keys)
    val changed = heirs.filterKeys { (it in held) != (it in now) }.entries.associate { (history, edge) -> edge to (history in held) }
    db.rowsIn("SELECT id, metadata_json FROM lineage_edges WHERE id IN", changed.keys) { it.getString(0) to it.getString(1) }.forEach { (id, text) ->
        val metadata = (runCatching { JSONObject(text) }.getOrNull() ?: JSONObject()).put(DESCRIPTION_LOCKED_KEY, changed.getValue(id))
        db.execSQL("UPDATE lineage_edges SET metadata_json = ? WHERE id = ?", arrayOf<Any>(LineagePlanner.canonicalJson(metadata), id))
    }
}

private fun <T> SupportSQLiteDatabase.rowsIn(sql: String, ids: Collection<String>, read: (Cursor) -> T): List<T> =
    ids.chunked(500).flatMap { some ->
        query("$sql (${some.joinToString(",") { "?" }})", some.toTypedArray<Any>()).use { rows -> buildList { while (rows.moveToNext()) add(read(rows)) } }
    }

private fun Cursor.text(column: Int): String? = if (isNull(column)) null else getString(column)
