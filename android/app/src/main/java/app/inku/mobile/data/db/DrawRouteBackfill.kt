package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import org.json.JSONObject

/**
 * Fill the drawing route of works read and drawn before it was recorded, once per database.
 * The rule is the Server's `draw_route_backfill.py`: an absent route and a saved context
 * with a present `description_ddl` mean `read_and_draw`. The context bytes are kept.
 * In the stored context (`inku.saved-work-context.v2`) the marker is the object at
 * `config.description_ddl` (core `pipeline_manifest.rs` sets it for a read_and_draw work).
 * A non-null top-level `description_ddl` (the older shape) counts too.
 */
internal class DrawRouteBackfill(private val now: () -> Long = System::currentTimeMillis) {
    fun runOnce(db: SupportSQLiteDatabase): JSONObject? {
        fun done() = db.query("SELECT 1 FROM app_settings WHERE key = ?", arrayOf<Any>(DONE_SETTING))
            .use { it.moveToFirst() }
        if (done()) return null
        db.beginTransaction()
        try {
            if (done()) return null
            var candidates = 0
            var unreadable = 0
            var noDescription = 0
            val fill = mutableListOf<String>()
            db.query("""
                SELECT l.history_id, l.fork_context_bytes FROM pipeline_history_links l
                JOIN history_items h ON h.id = l.history_id
                WHERE h.draw_route IS NULL OR h.draw_route = ''
            """.trimIndent()).use { cursor ->
                while (cursor.moveToNext()) {
                    candidates++
                    val context = runCatching { JSONObject(cursor.getBlob(1).decodeToString()) }.getOrNull()
                    when {
                        context == null -> unreadable++
                        hasDescription(context) -> fill.add(cursor.getString(0))
                        else -> noDescription++
                    }
                }
            }
            var filled = 0
            for (id in fill) {
                db.execSQL("UPDATE history_items SET draw_route = ? WHERE id = ? AND (draw_route IS NULL OR draw_route = '')",
                    arrayOf<Any>(ROUTE, id))
                filled++
            }
            val report = JSONObject().put("candidates", candidates).put("unreadable_context", unreadable)
                .put("no_description_ddl", noDescription).put("filled", filled)
            db.execSQL("INSERT INTO app_settings(key,value_json,updated_at) VALUES (?,?,?)",
                arrayOf<Any>(DONE_SETTING, report.toString(), now()))
            db.setTransactionSuccessful()
            return report
        } finally {
            db.endTransaction()
        }
    }

    private fun hasDescription(context: JSONObject): Boolean =
        context.optJSONObject("config")?.optJSONObject("description_ddl") != null ||
            (context.has("description_ddl") && !context.isNull("description_ddl"))

    companion object {
        const val DONE_SETTING = "draw_route_backfill_v1"
        const val ROUTE = "read_and_draw"
    }
}
