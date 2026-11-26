package app.inku.mobile.data.db

import app.inku.mobile.data.withRenderedWild
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.replayWild
import org.junit.Assert.*
import org.junit.Test

class RenderWildBackfillTest {
    @Test fun savedPaintResultWritesTheMetadataBooleanIntoTheColumn() {
        val item = HistoryItemEntity(
            id = "h", createdAt = 1, updatedAt = 1, originalInput = "work", normalizedDdl = null,
            scoreJson = "{}", displaySvg = "<svg/>", stage1Model = null, stage2Model = null,
            renderMetadataJson = "{}", renderHash = "hash", renderHashShort = "HASH",
            colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false,
            elapsedMs = null, tokenMetadataJson = null,
        )
        for (value in listOf(false, true)) {
            val result = PaintResult("work", null, "{}", "<svg/>",
                "{\"render_wild\":$value}", "hash", "HASH")
            val saved = item.withRenderedWild(result)
            assertEquals(value, saved.renderWild)
            assertEquals(value, saved.row().renderWild)
        }
        val parent = item.copy(renderWild = true)
        assertTrue(replayWild(null, parent))
        assertFalse(replayWild(false, parent))
        assertTrue(replayWild(true, parent.copy(renderWild = false)))
    }

    @Test fun fillsOnlyNullColumnsFromBooleanMetadataAndRunsOnce() {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE app_settings(key TEXT PRIMARY KEY, value_json TEXT, updated_at INTEGER)")
            db.execSQL("CREATE TABLE history_items(id TEXT PRIMARY KEY, render_wild INTEGER)")
            db.execSQL("CREATE TABLE history_payloads(id TEXT PRIMARY KEY, render_metadata_json TEXT)")
            val cases = listOf(
                Triple("true", null, "{\"render_wild\":true}"),
                Triple("false", null, "{\"render_wild\":false}"),
                Triple("kept", 1, "{\"render_wild\":false}"),
                Triple("missing", null, "{}"),
                Triple("string", null, "{\"render_wild\":\"true\"}"),
                Triple("number", null, "{\"render_wild\":1}"),
                Triple("invalid", null, "not json"),
            )
            for ((id, value, json) in cases) {
                db.execSQL("INSERT INTO history_items VALUES (?,?)", arrayOf<Any?>(id, value))
                db.execSQL("INSERT INTO history_payloads VALUES (?,?)", arrayOf<Any>(id, json))
            }
            val report = requireNotNull(RenderWildBackfill { 17 }.runOnce(db))
            assertEquals(2, report.getInt("updated"))
            assertEquals("[[\"false\",0],[\"invalid\",null],[\"kept\",1],[\"missing\",null],[\"number\",null],[\"string\",null],[\"true\",1]]",
                host.rows("SELECT id, render_wild FROM history_items ORDER BY id"))
            assertNull(RenderWildBackfill().runOnce(db))
            assertEquals("[[1]]", host.rows("SELECT count(*) FROM app_settings"))
        }
    }

    @Test fun failureRollsBackTheColumnUpdatesAndTheMarker() {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE app_settings(key TEXT PRIMARY KEY, value_json TEXT, updated_at INTEGER)")
            db.execSQL("CREATE TABLE history_items(id TEXT PRIMARY KEY, render_wild INTEGER)")
            db.execSQL("CREATE TABLE history_payloads(id TEXT PRIMARY KEY, render_metadata_json TEXT)")
            db.execSQL("INSERT INTO history_items VALUES ('a',NULL),('b',NULL)")
            db.execSQL("INSERT INTO history_payloads VALUES ('a','{\"render_wild\":true}'),('b','{\"render_wild\":false}')")
            db.execSQL("CREATE TRIGGER fail_wild BEFORE UPDATE ON history_items WHEN NEW.id='b' BEGIN SELECT RAISE(ABORT, 'failure'); END")
            assertThrows(IllegalStateException::class.java) { RenderWildBackfill().runOnce(db) }
            assertEquals("[[\"a\",null],[\"b\",null]]", host.rows("SELECT id, render_wild FROM history_items ORDER BY id"))
            assertEquals("[[0]]", host.rows("SELECT count(*) FROM app_settings"))
        }
    }
}
