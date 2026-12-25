package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.pipeline.LAWS_RECORD_KEYS
import org.json.JSONArray
import org.json.JSONObject

/**
 * Empties the metadata of the edges touching a permanently deleted work's node,
 * as the server's `HistoryPermanentDeleteWriter` does. The edge of a child that
 * stays keeps that child's own records; when the child goes too, before or
 * after its parent, the edge ends up empty.
 */
internal fun emptyEdgeMetadataTouching(db: SupportSQLiteDatabase, nodeId: String) {
    db.execSQL("UPDATE lineage_edges SET metadata_json = '{}' WHERE child_node_id = ?", arrayOf<Any>(nodeId))
    val kept = buildList {
        db.query("SELECT id, derivation_kind, metadata_json FROM lineage_edges WHERE parent_node_id = ? AND metadata_json != '{}'", arrayOf<Any>(nodeId)).use {
            while (it.moveToNext()) add(it.getString(0) to metadataKeptForChild(it.getString(1), it.getString(2)))
        }
    }
    for ((id, metadata) in kept) db.execSQL("UPDATE lineage_edges SET metadata_json = ? WHERE id = ?", arrayOf<Any>(metadata, id))
}

/** The moves by hand and the laws records of an edge's child (the server's `moves_by_hand` and `laws_records_on`), and nothing else. */
internal fun metadataKeptForChild(derivationKind: String, metadataJson: String): String {
    val metadata = runCatching { JSONObject(metadataJson) }.getOrNull() ?: return "{}"
    val kept = JSONObject()
    if (DerivationKindRegistry.carriesLawsRecord(derivationKind)) {
        LAWS_RECORD_KEYS.forEach { key -> metadata.optJSONObject(key)?.let { kept.put(key, it) } }
    }
    metadata.optJSONArray("moves")?.takeIf { derivationKind == "layout_change" && it.movedByHand() }?.let { kept.put("moves", it) }
    return LineagePlanner.canonicalJson(kept)
}

private fun JSONArray.movedByHand(): Boolean =
    (0 until length()).any { index -> optJSONObject(index)?.let { it.has("dx") && it.has("dy") } == true }
