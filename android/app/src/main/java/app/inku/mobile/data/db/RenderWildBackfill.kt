package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import org.json.JSONObject

/** Fill only absent column values from actual JSON booleans, once per database. */
internal class RenderWildBackfill(private val now: () -> Long = System::currentTimeMillis) {
    fun runOnce(db: SupportSQLiteDatabase): JSONObject? {
        fun done() = db.query("SELECT 1 FROM app_settings WHERE key = ?", arrayOf<Any>(DONE_SETTING))
            .use { it.moveToFirst() }
        if (done()) return null
        db.beginTransaction()
        try {
            if (done()) return null
            val updates = mutableListOf<Pair<String, Boolean>>()
            db.query("""
                SELECT h.id, p.render_metadata_json FROM history_items h
                JOIN history_payloads p ON p.id = h.id WHERE h.render_wild IS NULL
            """.trimIndent()).use { cursor ->
                while (cursor.moveToNext()) {
                    val value = runCatching { JSONObject(cursor.getString(1)).opt("render_wild") }.getOrNull()
                    if (value is Boolean) updates.add(cursor.getString(0) to value)
                }
            }
            for ((id, value) in updates) {
                db.execSQL("UPDATE history_items SET render_wild = ? WHERE id = ? AND render_wild IS NULL",
                    arrayOf<Any>(if (value) 1 else 0, id))
            }
            val report = JSONObject().put("updated", updates.size)
            db.execSQL("INSERT INTO app_settings(key,value_json,updated_at) VALUES (?,?,?)",
                arrayOf<Any>(DONE_SETTING, report.toString(), now()))
            db.setTransactionSuccessful()
            return report
        } finally {
            db.endTransaction()
        }
    }

    companion object { const val DONE_SETTING = "render_wild_column_backfill_v1" }
}
