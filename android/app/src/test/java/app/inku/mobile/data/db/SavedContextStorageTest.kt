package app.inku.mobile.data.db

import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.data.workpack.exportSavedRefinement
import app.inku.mobile.pipeline.SavedWorkCore
import java.security.MessageDigest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SavedContextStorageTest {
    @Test fun writeReadAndWorkPackRefinementKeepTheUseForm() {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE pipeline_history_links(owner_id TEXT NOT NULL,history_id TEXT NOT NULL,variation_id TEXT NOT NULL,revision TEXT NOT NULL,ddl_digest TEXT NOT NULL,fork_context_bytes BLOB NOT NULL,fork_context_digest TEXT NOT NULL,PRIMARY KEY(owner_id,history_id))")
            InkuDatabase.MIGRATION_18_19.migrate(db)
            val original = JSONObject(productFile("persistence/fixtures/saved-context/v2-compact.request.json").readText()).getString("bytes")
            val context = JSONObject(original)
            val digest = MessageDigest.getInstance("SHA-256").digest(original.encodeToByteArray()).joinToString("") { "%02x".format(it) }
            val link = PipelineHistoryLinkEntity("owner", "work", context.getString("variation_id"), context.getString("revision"), context.getString("ddl_digest"), original.encodeToByteArray(), digest)
            val expected = JSONObject().put("digest", digest).put("variation_id", link.variationId).put("revision", link.revision)
                .put("ddl_digest", link.ddlDigest).put("ddl", context.getJSONObject("document").getString("source"))
            val work = JSONObject().put("id", "work").put("catalog_mode", "auto")
            val before = exportSavedRefinement(db, link, expected, work)
            val compact = SavedContextStorage.compact(original)
            val written = SavedContextStorage.storageLink(link, compact)
            db.beginTransaction()
            db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)", arrayOf(written.ownerId, written.historyId, written.variationId, written.revision, written.ddlDigest, written.forkContextBytes, written.forkContextDigest))
            SavedContextStorage.writeBodies(db, written.ownerId, written.historyId, compact.getJSONArray("bodies"))
            val stored = db.query("SELECT fork_context_bytes,fork_context_digest FROM pipeline_history_links WHERE owner_id='owner' AND history_id='work'").use {
                assertTrue(it.moveToFirst()); link.copy(forkContextBytes = it.getBlob(0), forkContextDigest = it.getString(1))
            }
            assertEquals("inku.saved-work-context.v2", JSONObject(stored.forkContextBytes.decodeToString()).getString("schema"))
            val storedExpected = JSONObject(expected.toString()).put("digest", stored.forkContextDigest)
            val answer = SavedContextStorage.read(db, stored, storedExpected)
            val expanded = JSONObject(SavedContextStorage.usableBytes(answer, stored))
            val withoutCatalogs = JSONObject(original).also { it.getJSONObject("config").put("catalogs", JSONArray()) }
            assertEquals(LineagePlanner.canonicalJson(withoutCatalogs), LineagePlanner.canonicalJson(expanded))
            val after = exportSavedRefinement(db, stored, storedExpected, work)
            assertEquals("ok", before.getString("outcome")); assertEquals("ok", after.getString("outcome"))
            before.getJSONObject("record").getJSONObject("config").put("catalogs", JSONArray())
            assertEquals(LineagePlanner.canonicalJson(before.getJSONObject("record")), LineagePlanner.canonicalJson(after.getJSONObject("record")))
            db.setTransactionSuccessful(); db.endTransaction()
        }
    }
}
