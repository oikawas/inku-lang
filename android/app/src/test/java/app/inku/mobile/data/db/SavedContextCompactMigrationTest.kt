package app.inku.mobile.data.db

import java.security.MessageDigest
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SavedContextCompactMigrationTest {
    @Test fun refusedV1AndOrphansStayIntactAndDoneIsRecorded() {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE app_settings(key TEXT PRIMARY KEY,value_json TEXT,updated_at INTEGER)")
            db.execSQL("CREATE TABLE history_items(id TEXT PRIMARY KEY)")
            db.execSQL("CREATE TABLE pipeline_history_links(owner_id TEXT,history_id TEXT,variation_id TEXT,revision TEXT,ddl_digest TEXT,fork_context_bytes BLOB,fork_context_digest TEXT,PRIMARY KEY(owner_id,history_id))")
            InkuDatabase.MIGRATION_18_19.migrate(db)
            val original = JSONObject(productFile("persistence/fixtures/saved-context/v2-compact.request.json").readText()).getString("bytes")
            val bytes = original.encodeToByteArray()
            val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
            db.execSQL("INSERT INTO app_settings VALUES (?,?,?)", arrayOf<Any>(SavedWorkContextMigration.DONE_SETTING, "{}", 1))
            for (id in listOf("good", "bad", "other")) db.execSQL("INSERT INTO history_items VALUES (?)", arrayOf(id))
            for (id in listOf("good", "bad", "orphan")) db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)",
                arrayOf("owner", id, "v", "1", "d", bytes, if (id == "bad") "wrong" else digest))
            val other = """{"schema":"other"}""".encodeToByteArray()
            db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)", arrayOf("owner", "other", "v", "1", "d", other, "x"))
            val report = SavedContextCompactMigration().runOnce(db)!!
            assertEquals(1, report.getInt("updated")); assertEquals(1, report.getInt("refused"))
            assertEquals(1, report.getInt("orphan_links")); assertEquals(1, report.getInt("other_schemas"))
            db.query("SELECT fork_context_bytes,fork_context_digest FROM pipeline_history_links WHERE history_id='bad'").use {
                assertTrue(it.moveToFirst()); assertArrayEquals(bytes, it.getBlob(0)); assertEquals("wrong", it.getString(1))
            }
            assertNull(SavedContextCompactMigration().runOnce(db))
        }
    }
}
