package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.pipeline.SavedWorkException
import java.security.MessageDigest
import org.json.JSONObject

internal class SavedContextCompactMigration(private val now: () -> Long = System::currentTimeMillis) {
    fun runOnce(db: SupportSQLiteDatabase): JSONObject? {
        fun setting(key: String) = db.query("SELECT 1 FROM app_settings WHERE key=?", arrayOf(key)).use { it.moveToFirst() }
        if (!setting(SavedWorkContextMigration.DONE_SETTING) || setting(DONE_SETTING)) return null
        db.beginTransaction()
        try {
            if (!setting(SavedWorkContextMigration.DONE_SETTING) || setting(DONE_SETTING)) return null
            var updated = 0
            var orphans = 0
            var otherSchemas = 0
            var refused = 0
            db.query("SELECT l.owner_id,l.history_id,l.fork_context_bytes,l.fork_context_digest,h.id FROM pipeline_history_links l LEFT JOIN history_items h ON h.id=l.history_id").use { cursor ->
                while (cursor.moveToNext()) {
                    if (cursor.isNull(4)) { orphans++; continue }
                    val bytes = cursor.getBlob(2)
                    val schema = runCatching { JSONObject(bytes.decodeToString()).optString("schema") }.getOrNull()
                    if (schema != "inku.saved-work-context.v1") { otherSchemas++; continue }
                    val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
                    if (digest != cursor.getString(3)) { refused++; continue }
                    val answer = try {
                        SavedContextStorage.compact(bytes.decodeToString())
                    } catch (_: SavedWorkException) {
                        refused++
                        continue
                    }
                    val owner = cursor.getString(0)
                    val history = cursor.getString(1)
                    db.execSQL("UPDATE pipeline_history_links SET fork_context_bytes=?,fork_context_digest=? WHERE owner_id=? AND history_id=?",
                        arrayOf(answer.getString("bytes").encodeToByteArray(), answer.getString("digest"), owner, history))
                    SavedContextStorage.writeBodies(db, owner, history, answer.getJSONArray("bodies"))
                    updated++
                }
            }
            val report = JSONObject().put("updated", updated).put("orphan_links", orphans)
                .put("other_schemas", otherSchemas).put("refused", refused)
            db.execSQL("INSERT INTO app_settings(key,value_json,updated_at) VALUES (?,?,?)", arrayOf<Any>(DONE_SETTING, report.toString(), now()))
            db.setTransactionSuccessful()
            return report
        } finally {
            db.endTransaction()
        }
    }

    companion object { const val DONE_SETTING = "saved_work_context_v2_compact_records" }
}
