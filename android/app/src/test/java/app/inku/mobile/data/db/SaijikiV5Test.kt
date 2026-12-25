package app.inku.mobile.data.db

import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SaijikiV5Test {
    @Test fun refusedSentenceWithDefinitionAndUnresolvedSentenceAreTerminal() {
        val definition = JSONObject("""{
            "schema":"inku.macro-definition.v1","namespace":"Scene","heading":"枯草",
            "version":"1.0.0","parameters":{},"components":{},
            "body":[{"op":"emit","binding":null,"fields":{
                "shape":{"expr":"semantic_ref","category":"shape","id":"circle"},
                "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                "color":{"expr":"semantic_ref","category":"color","id":"red"},
                "position_x":{"expr":"exact_decimal","value":"0.5"},
                "position_y":{"expr":"exact_decimal","value":"0.5"},
                "radius":{"expr":"exact_decimal","value":"0.1"}
            }}]}""")
        val definitions = org.json.JSONArray().put(definition)
        val identity = JSONObject(NativePipelineBridge.migrateSaijikiV4(
            JSONObject().put("definitions", definitions).toString().encodeToByteArray()).decodeToString())
            .getJSONArray("definitions").getJSONObject(0)
        val lock = JSONObject().put("qualified_name", identity.getString("qualified_name"))
            .put("version", identity.getString("version")).put("digest", identity.getString("digest"))
        for ((source, expected) in listOf("下端に｛枯草｝を2個置く。" to "R", "中心に。" to "K")) {
            val doc = JSONObject().put("saijiki", "inku.saijiki.v4").put("language", "ja")
                .put("source", source).put("macro_locks", org.json.JSONArray().put(lock))
            val answer = JSONObject(NativePipelineBridge.migrateSaijikiV4(
                SaijikiV5.input(doc, definitions.toString(), "23", "square")).decodeToString()).getJSONObject("document")
            val metadata = JSONObject()
            assertEquals(expected, SaijikiV5.record(metadata, answer))
            assertEquals(source, answer.getJSONObject("document").getString("source"))
            if (expected == "R") assertEquals("score_mismatch", metadata.getJSONObject("saijiki_migration").getString("reason"))
        }
    }

    @Test fun markerAndRecordsRollbackTogetherAndRetryOnce() {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE app_settings(key TEXT PRIMARY KEY,value_json TEXT,updated_at INTEGER)")
            db.execSQL("INSERT INTO app_settings VALUES ('saijiki_v4_saved_records','{}',0)")
            db.execSQL("INSERT INTO app_settings VALUES ('saved_work_context_v1_saved_records','{}',0)")
            db.execSQL("CREATE TABLE history_items(id TEXT,normalized_ddl TEXT,instruction_lang_resolved TEXT,composition_seed TEXT,canvas_aspect TEXT)")
            db.execSQL("CREATE TABLE history_payloads(id TEXT,render_metadata_json TEXT)")
            db.execSQL("CREATE TABLE pipeline_history_links(owner_id TEXT,history_id TEXT,variation_id TEXT,revision TEXT,ddl_digest TEXT,fork_context_bytes BLOB,fork_context_digest TEXT)")
            db.execSQL("CREATE TABLE variation_authority(document_json TEXT)")
            // Left for its forks by a permanent deletion.
            db.execSQL("INSERT INTO variation_authority VALUES ('{}')")
            val works = listOf("中心に、赤い小さな円を1個置く。", "隅に、青い円を1個置く。")
            works.forEachIndexed { i, text ->
                db.execSQL("INSERT INTO history_items VALUES (?,?,'ja','18446744073709551615','square')", arrayOf("$i", text))
                db.execSQL("INSERT INTO history_payloads VALUES (?,'{}')", arrayOf("$i"))
            }
            var calls = 0
            fun run() = SaijikiMigration(NativePipelineBridge::migrateSaijikiV1, discardExecutions = false, migrateV4 = {
                assertTrue(it.decodeToString().contains("\"composition_seed\":18446744073709551615"))
                if (++calls == 2) error("injected failure")
                NativePipelineBridge.migrateSaijikiV4(it)
            }).runOnce(db)
            assertThrows(IllegalStateException::class.java) { run() }
            assertFalse(SaijikiMigration.alreadyWritten(db))
            assertTrue(host.rows("SELECT normalized_ddl FROM history_items").contains(works.first()))
            val classes = run()!!.getJSONObject("classes")
            assertEquals(1, classes.getInt("N"))
            assertEquals(1, classes.getInt("U"))
            db.query("SELECT render_metadata_json FROM history_payloads ORDER BY id").use {
                for (word in listOf(null, "隅")) {
                    assertTrue(it.moveToNext())
                    val marker = JSONObject(it.getString(0)).getJSONObject("migration_placement")
                    assertTrue(marker.getBoolean("legacy_redraw"))
                    assertFalse(marker.getBoolean("consumed"))
                    assertEquals(word, marker.getJSONArray("words").opt(0))
                }
            }
            assertNull(run())
            assertEquals(4, calls)
        }
    }
}
