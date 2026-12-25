package app.inku.mobile.data.db

import app.inku.mobile.data.lineage.DescriptionLock
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test

/** What a permanent deletion leaves of the description lock, by the cases the Server and Apple read too. */
class DescriptionLockDeletionTest {
    private fun JSONArray.objects() = (0 until length()).map(::getJSONObject)
    private fun JSONArray.texts() = (0 until length()).map(::getString)

    private class Store(val host: HostSqlite) {
        val db = host.db
        init { host.createSchema(InkuDatabase.SCHEMA_VERSION); db.execSQL("PRAGMA foreign_keys = ON") }

        fun save(work: JSONObject, authority: String?) {
            val id = work.getString("id")
            db.execSQL("INSERT INTO history_items (id,created_at,updated_at,original_input,normalized_ddl,render_hash_short,starred,trashed,lineage_node_id) VALUES (?,1,1,'',?,'h',0,0,?)",
                arrayOf<Any?>(id, work.opt("ddl"), "n-$id"))
            db.execSQL("INSERT INTO history_payloads (id,score_json,display_svg,render_metadata_json) VALUES (?,'{}','<svg/>',?)",
                arrayOf<Any?>(id, if (work.optBoolean("image")) """{"image_ddl":{}}""" else "{}"))
            if (authority != null) {
                db.execSQL("INSERT OR REPLACE INTO variation_authority VALUES ('o',?,'p','1','stage1_generated',?,'s','{}','d','a','words','new',NULL,NULL,1)", arrayOf<Any?>("v-$id", authority))
                db.execSQL("INSERT INTO pipeline_history_links VALUES ('o',?,?,'1','d',?,'digest')", arrayOf<Any?>(id, "v-$id", "{}".encodeToByteArray()))
            }
        }
        fun locked(ids: Collection<String>) = DescriptionLock.lockedHistoryIds(DescriptionLockRows(db), ids)
    }

    @Test fun whatIsHeldStaysHeld() {
        val cases = JSONObject(productFile("persistence/fixtures/description-lock-deletions.json").readText()).getJSONArray("cases").objects()
        for (case in cases) for (order in case.getJSONArray("orders").let { orders -> (0 until orders.length()).map(orders::getJSONArray) }) HostSqlite().use { host ->
            val name = "${case.getString("id")} $order"
            val store = Store(host)
            val works = case.getJSONArray("works").objects().associateBy { it.getString("id") }
            for ((id, work) in works) {
                store.save(work, work.optString("authority").ifEmpty { null })
                store.db.execSQL("INSERT INTO lineage_nodes (id,history_id,state,at,root_node_id) VALUES (?,?,'active',1,?)", arrayOf<Any?>("n-$id", id, "n-$id"))
            }
            for ((id, work) in works) if (work.has("parent")) store.db.execSQL(
                "INSERT INTO lineage_edges (id,parent_node_id,child_node_id,derivation_kind,metadata_json,at) VALUES (?,?,?,?,?,1)",
                arrayOf<Any?>("e-$id", "n-${work.getString("parent")}", "n-$id", work.getString("kind"), (work.optJSONObject("metadata") ?: JSONObject()).toString()))
            val left = works.keys.toMutableSet()
            assertEquals(name, case.getJSONArray("before").texts().toSet(), store.locked(left))
            for (index in 0 until order.length()) {
                order.optJSONArray(index)?.texts()?.forEach { id ->
                    store.db.beginTransaction()
                    assertNotNull(name, deleteWorkInTransaction(store.db, id, requireTrashed = false, draftIdle = true, at = 9))
                    store.db.setTransactionSuccessful(); store.db.endTransaction()
                    left -= id
                }
                order.optJSONObject(index)?.let { step ->
                    val id = step.getString("restore")
                    store.save(works.getValue(id), step.getString("authority"))
                    store.db.execSQL("UPDATE lineage_nodes SET history_id = ?, state = 'active', deleted_at = NULL WHERE id = ?", arrayOf<Any?>(id, "n-$id"))
                    left += id
                }
            }
            assertEquals(name, case.getJSONArray("after").texts().toSet(), store.locked(left))
            val edges = JSONArray(host.rows("SELECT child_node_id, metadata_json FROM lineage_edges WHERE metadata_json != '{}'"))
            val kept = JSONObject()
            for (index in 0 until edges.length()) edges.getJSONArray(index).let { kept.put(it.getString(0).removePrefix("n-"), JSONObject(it.getString(1))) }
            assertEquals(name, canonical(case.getJSONObject("edges")), canonical(kept))
        }
    }

    private fun canonical(value: JSONObject) = app.inku.mobile.data.lineage.LineagePlanner.canonicalJson(value)
}
