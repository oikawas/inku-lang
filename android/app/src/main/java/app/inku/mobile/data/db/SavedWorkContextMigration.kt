package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.pipeline.SavedWorkException
import java.security.MessageDigest
import org.json.JSONArray
import org.json.JSONObject

internal class SavedWorkContextMigration(private val now: () -> Long = System::currentTimeMillis) {
    private data class Update(val owner: String, val history: String, val answer: JSONObject)

    fun runOnce(db: SupportSQLiteDatabase): JSONObject? {
        fun done() = db.query("SELECT 1 FROM app_settings WHERE key = ?", arrayOf<Any>(DONE_SETTING)).use { it.moveToFirst() }
        if (done()) return null
        db.beginTransaction()
        try {
            if (done()) return null
            val updates = mutableListOf<Update>()
            val refused = JSONArray()
            var orphans = 0
            val query = """
                SELECT l.owner_id,l.history_id,l.variation_id,l.revision,l.ddl_digest,l.fork_context_bytes,l.fork_context_digest,
                    h.id,h.normalized_ddl,h.sketch_state,h.catalog_mode,h.canvas_aspect,h.draw_route,h.sketch_requested,h.composition_requested,
                    p.render_metadata_json,v.revision,v.origin,v.authority,v.document_json
                FROM pipeline_history_links l
                LEFT JOIN history_items h ON h.id=l.history_id
                LEFT JOIN history_payloads p ON p.id=h.id
                LEFT JOIN variation_authority v ON v.owner_id=l.owner_id AND v.variation_id=l.variation_id
            """.trimIndent()
            db.query(query).use { cursor ->
                while (cursor.moveToNext()) {
                    val owner = cursor.getString(0)
                    val id = cursor.getString(1)
                    if (cursor.isNull(7)) { orphans++; continue }
                    fun problem(code: String, reason: String = code) {
                        refused.put(JSONObject().put("id", id).put("code", code).put("reason", reason))
                    }
                    val bytes = cursor.getBlob(5)
                    val hash = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
                    if (hash != cursor.getString(6)) { problem("context_digest_mismatch"); continue }
                    if (cursor.isNull(15)) { problem("payload_missing"); continue }
                    if (cursor.isNull(16)) { problem("variation_missing"); continue }
                    val context = runCatching { JSONObject(bytes.toString(Charsets.UTF_8)) }.getOrNull()
                    if (context == null) { problem("invalid_context"); continue }
                    val link = JSONObject().put("variation_id", cursor.getString(2)).put("revision", cursor.getString(3))
                        .put("ddl_digest", cursor.getString(4))
                    val history = JSONObject()
                        .put("ddl", cursor.getString(8)).put("sketch_state", cursor.getString(9))
                        .put("catalog_mode", cursor.getString(10)).put("render_canvas_aspect", cursor.getString(11))
                        .put("draw_route", cursor.getString(12))
                        .put("sketch_requested", if (cursor.isNull(13)) JSONObject.NULL else cursor.getInt(13) != 0)
                        .put("composition_requested", if (cursor.isNull(14)) JSONObject.NULL else cursor.getInt(14) != 0)
                        .put("render_metadata", cursor.getString(15))
                    val variation = JSONObject().put("revision", cursor.getString(16)).put("origin", cursor.getString(17))
                        .put("authority", cursor.getString(18)).put("document_json", cursor.getString(19))
                    val clip = JSONObject().put("tolerance_pixels", 0.1).put("max_nodes", "50000")
                        .put("max_path_elements", "200000").put("max_flattened_points", "200000")
                        .put("max_work", "10000000").put("max_output_vertices", "200000")
                    val facts = JSONObject().put("link", link).put("history", history).put("variation", variation)
                        .put("render_defaults", JSONObject().put("canvas_height", 1000).put("clip", clip)).put("fill", true)
                    try {
                        updates.add(Update(owner, id, SavedWorkCore.call(JSONObject().put("action", "upgrade")
                            .put("from", "android_v2").put("context", context).put("facts", facts))))
                    } catch (error: SavedWorkException) {
                        problem(error.code, error.message ?: error.code)
                    }
                }
            }
            val report = JSONObject().put("orphan_links", orphans).put("refused_records", refused)
                .put("updated", if (refused.length() == 0) updates.size else 0)
            if (refused.length() != 0) return report
            updates.forEach { update ->
                val answer = update.answer
                db.execSQL("UPDATE pipeline_history_links SET fork_context_bytes=?,fork_context_digest=? WHERE owner_id=? AND history_id=?",
                    arrayOf<Any>(answer.getString("bytes").toByteArray(), answer.getString("digest"), update.owner, update.history))
                val fill = answer.optJSONObject("history_fill") ?: JSONObject()
                for (name in listOf("draw_route", "sketch_requested", "composition_requested")) {
                    if (fill.has(name) && !fill.isNull(name)) {
                        val value = fill.get(name).let { if (it is Boolean) if (it) 1 else 0 else it }
                        db.execSQL("UPDATE history_items SET $name=? WHERE id=? AND $name IS NULL", arrayOf(value, update.history))
                    }
                }
            }
            db.execSQL("INSERT INTO app_settings(key,value_json,updated_at) VALUES (?,?,?)",
                arrayOf<Any>(DONE_SETTING, report.toString(), now()))
            db.setTransactionSuccessful()
            return report
        } finally {
            db.endTransaction()
        }
    }

    companion object {
        const val DONE_SETTING = "saved_work_context_v1_saved_records"
    }
}
