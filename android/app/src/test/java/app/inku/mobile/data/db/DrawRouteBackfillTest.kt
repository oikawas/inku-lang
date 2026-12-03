package app.inku.mobile.data.db

import org.junit.Assert.*
import org.junit.Test

class DrawRouteBackfillTest {
    @Test fun fillsOnlyReadableContextsWithADescriptionAndRunsOnce() {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE app_settings(key TEXT PRIMARY KEY, value_json TEXT, updated_at INTEGER)")
            db.execSQL("CREATE TABLE history_items(id TEXT PRIMARY KEY, draw_route TEXT)")
            db.execSQL("CREATE TABLE pipeline_history_links(owner_id TEXT, history_id TEXT, fork_context_bytes BLOB)")
            val cases = listOf(
                Triple("null", null, "{\"description_ddl\":\"赤い円。\"}"),
                Triple("empty", "", "{\"description_ddl\":\"\"}"),
                Triple("kept", "stages", "{\"description_ddl\":\"赤い円。\"}"),
                Triple("none", null, "{\"schema\":\"x\"}"),
                Triple("nulled", null, "{\"description_ddl\":null}"),
                Triple("unreadable", null, "not json"),
                Triple("v2", null, "{\"schema\":\"inku.saved-work-context.v2\",\"config\":{\"description_ddl\":{\"review\":true,\"colors\":true}}}"),
                Triple("v2none", "", "{\"schema\":\"inku.saved-work-context.v2\",\"config\":{\"colors\":{}}}"),
                Triple("v2null", null, "{\"schema\":\"inku.saved-work-context.v2\",\"config\":{\"description_ddl\":null}}"),
            )
            for ((id, route, json) in cases) {
                db.execSQL("INSERT INTO history_items VALUES (?,?)", arrayOf<Any?>(id, route))
                db.execSQL("INSERT INTO pipeline_history_links VALUES ('o',?,?)", arrayOf<Any>(id, json.encodeToByteArray()))
            }
            val report = requireNotNull(DrawRouteBackfill { 17 }.runOnce(db))
            assertEquals(8, report.getInt("candidates"))
            assertEquals(1, report.getInt("unreadable_context"))
            assertEquals(4, report.getInt("no_description_ddl"))
            assertEquals(3, report.getInt("filled"))
            assertEquals("[[\"empty\",\"read_and_draw\"],[\"kept\",\"stages\"],[\"none\",null],[\"null\",\"read_and_draw\"],[\"nulled\",null],[\"unreadable\",null],[\"v2\",\"read_and_draw\"],[\"v2none\",\"\"],[\"v2null\",null]]",
                host.rows("SELECT id, draw_route FROM history_items ORDER BY id"))
            assertNull(DrawRouteBackfill().runOnce(db))
            assertEquals("[[1]]", host.rows("SELECT count(*) FROM app_settings"))
        }
    }
}
