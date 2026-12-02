package app.inku.mobile.data.db

import java.security.MessageDigest
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SavedWorkContextMigrationTest {
    private fun sha(bytes: ByteArray) =
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    private fun prepare(host: HostSqlite, invalid: Boolean) {
        val db = host.db
        listOf(
            "CREATE TABLE app_settings(key TEXT PRIMARY KEY, value_json TEXT, updated_at INTEGER)",
            "CREATE TABLE history_items(id TEXT PRIMARY KEY, normalized_ddl TEXT, sketch_state TEXT, catalog_mode TEXT, canvas_aspect TEXT, draw_route TEXT, sketch_requested INTEGER, composition_requested INTEGER)",
            "CREATE TABLE history_payloads(id TEXT PRIMARY KEY, render_metadata_json TEXT)",
            "CREATE TABLE variation_authority(owner_id TEXT, variation_id TEXT, revision TEXT, origin TEXT, authority TEXT, document_json TEXT)",
            "CREATE TABLE pipeline_history_links(owner_id TEXT, history_id TEXT, variation_id TEXT, revision TEXT, ddl_digest TEXT, fork_context_bytes BLOB, fork_context_digest TEXT)",
        ).forEach(db::execSQL)
        val fixture = JSONObject(productFile("persistence/fixtures/saved-context/upgrade-android-v2.request.json").readText())
        val facts = fixture.getJSONObject("facts")
        val link = facts.getJSONObject("link")
        val history = facts.getJSONObject("history")
        val variation = facts.getJSONObject("variation")
        val context = fixture.getJSONObject("context").toString().toByteArray()
        db.execSQL("INSERT INTO history_items VALUES (?,?,?,?,?,?,?,?)",
            arrayOf<Any?>("h", history.getString("ddl"), history.optString("sketch_state"), history.optString("catalog_mode"), "square", null, null, null))
        db.execSQL("INSERT INTO history_payloads VALUES (?,?)", arrayOf<Any>("h", history.getString("render_metadata")))
        db.execSQL("INSERT INTO variation_authority VALUES (?,?,?,?,?,?)", arrayOf<Any>("u", link.getString("variation_id"),
            variation.getString("revision"), variation.getString("origin"), variation.getString("authority"), variation.getString("document_json")))
        db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)", arrayOf<Any>("u", "h", link.getString("variation_id"),
            link.getString("revision"), link.getString("ddl_digest"), context, sha(context)))
        if (invalid) {
            db.execSQL("INSERT INTO history_items SELECT 'bad', normalized_ddl, sketch_state, catalog_mode, canvas_aspect, draw_route, sketch_requested, composition_requested FROM history_items WHERE id='h'")
            db.execSQL("INSERT INTO history_payloads SELECT 'bad', render_metadata_json FROM history_payloads WHERE id='h'")
            db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)", arrayOf<Any>("u", "bad", link.getString("variation_id"),
                link.getString("revision"), link.getString("ddl_digest"), context, "invalid"))
        }
        db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)", arrayOf<Any>("u", "orphan", "v", "1", "d", byteArrayOf(1), "d"))
    }

    @Test fun oldDatabaseWithoutV1MarkerUpgradesBeforeCompactAndRemainsReadable() {
        HostSqlite().use { host ->
            prepare(host, false)
            InkuDatabase.MIGRATION_18_19.migrate(host.db)
            assertNull(SavedContextCompactMigration().runOnce(host.db))
            assertEquals(1, SavedWorkContextMigration().runOnce(host.db)!!.getInt("updated"))
            val report = SavedContextCompactMigration().runOnce(host.db)!!
            assertEquals(1, report.getInt("updated"))
            assertEquals(1, report.getInt("orphan_links"))
            host.db.query("SELECT owner_id,history_id,variation_id,revision,ddl_digest,fork_context_bytes,fork_context_digest FROM pipeline_history_links WHERE history_id='h'").use {
                assertTrue(it.moveToFirst())
                val link = PipelineHistoryLinkEntity(it.getString(0), it.getString(1), it.getString(2), it.getString(3), it.getString(4), it.getBlob(5), it.getString(6))
                val answer = SavedContextStorage.read(host.db, link, JSONObject().put("digest", link.forkContextDigest))
                assertEquals("inku.saved-work-context.v1", answer.getJSONObject("context").getString("schema"))
            }
            assertNull(SavedContextCompactMigration().runOnce(host.db))
        }
    }

    @Test fun upgradesAndFillsColumnsWhileKeepingOrphans() {
        HostSqlite().use { host ->
            prepare(host, false)
            val report = SavedWorkContextMigration().runOnce(host.db)!!
            assertEquals(1, report.getInt("updated"))
            assertEquals(1, report.getInt("orphan_links"))
            assertEquals(0, report.getJSONArray("refused_records").length())
            host.db.query("SELECT draw_route, sketch_requested, composition_requested FROM history_items WHERE id='h'").use {
                assertTrue(it.moveToFirst())
                assertEquals("read_and_draw", it.getString(0))
                assertEquals(1, it.getInt(1))
                assertEquals(0, it.getInt(2))
            }
            host.db.query("SELECT fork_context_bytes, fork_context_digest FROM pipeline_history_links WHERE history_id='h'").use {
                assertTrue(it.moveToFirst())
                assertEquals("inku.saved-work-context.v1", JSONObject(it.getBlob(0).decodeToString()).getString("schema"))
                assertEquals(sha(it.getBlob(0)), it.getString(1))
            }
            host.db.query("SELECT count(*) FROM pipeline_history_links").use { assertTrue(it.moveToFirst()); assertEquals(2, it.getInt(0)) }
            assertNull(SavedWorkContextMigration().runOnce(host.db))
        }
    }

    @Test fun oneRefusalWritesNothingAndLeavesOrphan() {
        HostSqlite().use { host ->
            prepare(host, true)
            val before = host.rows("SELECT * FROM pipeline_history_links ORDER BY history_id")
            val report = SavedWorkContextMigration().runOnce(host.db)!!
            assertEquals(1, report.getJSONArray("refused_records").length())
            assertEquals("context_digest_mismatch", report.getJSONArray("refused_records").getJSONObject(0).getString("code"))
            assertEquals(1, report.getInt("orphan_links"))
            assertEquals(before, host.rows("SELECT * FROM pipeline_history_links ORDER BY history_id"))
            host.db.query("SELECT draw_route FROM history_items").use { assertTrue(it.moveToFirst()); assertTrue(it.isNull(0)) }
            host.db.query("SELECT count(*) FROM app_settings").use { assertTrue(it.moveToFirst()); assertEquals(0, it.getInt(0)) }
        }
    }
}
