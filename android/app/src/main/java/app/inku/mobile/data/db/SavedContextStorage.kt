package app.inku.mobile.data.db

import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONArray
import org.json.JSONObject

/** Storage-only v2; callers and downstream core actions use v1 text. */
internal object SavedContextStorage {
    fun createTables(db: SupportSQLiteDatabase) {
        db.execSQL("CREATE TABLE IF NOT EXISTS `saved_context_bodies` (`sha256` TEXT NOT NULL, `text` TEXT NOT NULL, PRIMARY KEY(`sha256`))")
        db.execSQL("CREATE TABLE IF NOT EXISTS `saved_context_body_refs` (`owner_id` TEXT NOT NULL, `history_id` TEXT NOT NULL, `sha256` TEXT NOT NULL, PRIMARY KEY(`owner_id`, `history_id`, `sha256`), FOREIGN KEY(`owner_id`, `history_id`) REFERENCES `pipeline_history_links`(`owner_id`, `history_id`) ON UPDATE NO ACTION ON DELETE CASCADE, FOREIGN KEY(`sha256`) REFERENCES `saved_context_bodies`(`sha256`) ON UPDATE NO ACTION ON DELETE RESTRICT)")
        db.execSQL("CREATE INDEX IF NOT EXISTS `index_saved_context_body_refs_sha256` ON `saved_context_body_refs` (`sha256`)")
    }

    fun compact(bytes: String): JSONObject = SavedWorkCore.call(JSONObject().put("action", "compact").put("bytes", bytes))

    fun storageLink(link: PipelineHistoryLinkEntity, answer: JSONObject): PipelineHistoryLinkEntity =
        link.copy(forkContextBytes = answer.getString("bytes").encodeToByteArray(), forkContextDigest = answer.getString("digest"))

    fun writeBodies(db: SupportSQLiteDatabase, owner: String, history: String, bodies: JSONArray) {
        for (index in 0 until bodies.length()) {
            val body = bodies.getJSONObject(index)
            val hash = body.getString("sha256")
            db.execSQL("INSERT OR IGNORE INTO saved_context_bodies(sha256,text) VALUES (?,?)", arrayOf(hash, body.getString("text")))
            db.execSQL("INSERT OR IGNORE INTO saved_context_body_refs(owner_id,history_id,sha256) VALUES (?,?,?)", arrayOf(owner, history, hash))
        }
    }

    fun read(db: SupportSQLiteDatabase, link: PipelineHistoryLinkEntity, expected: JSONObject, diagnostics: JSONObject? = null): JSONObject {
        val bodies = JSONArray()
        db.query("SELECT b.sha256,b.text FROM saved_context_body_refs r JOIN saved_context_bodies b ON b.sha256=r.sha256 WHERE r.owner_id=? AND r.history_id=?",
            arrayOf(link.ownerId, link.historyId)).use { cursor ->
            while (cursor.moveToNext()) bodies.put(JSONObject().put("sha256", cursor.getString(0)).put("text", cursor.getString(1)))
        }
        val request = JSONObject().put("action", "read").put("bytes", link.forkContextBytes.decodeToString())
            .put("expected", expected).put("bodies", bodies)
        if (diagnostics != null) request.put("diagnostics", diagnostics)
        return SavedWorkCore.call(request)
    }

    fun usableBytes(answer: JSONObject, link: PipelineHistoryLinkEntity): String =
        if (answer.has("bytes")) answer.getString("bytes") else link.forkContextBytes.decodeToString()

    /**
     * Removes these works' links to their authoring revisions, with every owner's,
     * and their body refs, as the server's permanent deletion does
     * (`HistoryPermanentDeleteWriter`). A body goes only when no ref is left, so
     * another work that shares it keeps it. The refs are deleted by hand as well
     * as by the cascade, so the result does not hang on `PRAGMA foreign_keys`.
     */
    fun deleteHistoryLinks(db: SupportSQLiteDatabase, historyIds: Collection<String>) {
        if (historyIds.isEmpty()) return
        historyIds.chunked(500).forEach { chunk ->
            val marks = chunk.joinToString(",", "(", ")") { "?" }
            val args = chunk.toTypedArray()
            db.execSQL("DELETE FROM saved_context_body_refs WHERE history_id IN $marks", args)
            db.execSQL("DELETE FROM pipeline_history_links WHERE history_id IN $marks", args)
        }
        deleteUnreferencedBodies(db)
    }

    fun deleteUnreferencedBodies(db: SupportSQLiteDatabase) {
        db.execSQL("DELETE FROM saved_context_bodies WHERE NOT EXISTS (SELECT 1 FROM saved_context_body_refs r WHERE r.sha256=saved_context_bodies.sha256)")
    }
}
