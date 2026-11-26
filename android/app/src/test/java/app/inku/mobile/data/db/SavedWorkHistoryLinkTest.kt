package app.inku.mobile.data.db

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SavedWorkHistoryLinkTest {
    @Test fun buildStoresCoreBytesAndReplayKeepsRecords() {
        val fixture = JSONObject(productFile("persistence/fixtures/saved-context/derive-records.request.json").readText())
        val parent = JSONObject(fixture.getString("parent"))
        val reading = JSONObject("""{"reading":{"note":"","brightness":{"value":"none","quote":""},"vividness":{"value":"none","quote":""},"warmth":{"value":"none","quote":""},"colors":[]},"dropped_axes":0,"dropped_colors":0,"reading_text":""}""")
        val snapshot = JSONObject(parent.toString()).put("catalog_reading", reading)
            .put("delivery", JSONObject().put("source_digest", parent.getString("ddl_digest")))
        val host = JSONObject().put("host_options", JSONObject()).put("color_maps", JSONObject())
            .put("macro_catalog", JSONObject().put("definition_locks", org.json.JSONArray()).put("diagnostics", org.json.JSONArray()))
        val canvas = parent.getJSONObject("render").getJSONObject("canvas")
        val ratio = canvas.getDouble("width") / canvas.getDouble("height")
        val item = HistoryItemEntity(
            id = "h", createdAt = 1, updatedAt = 1, originalInput = "", normalizedDdl = parent.getJSONObject("document").getString("source"),
            scoreJson = "{}", displaySvg = "", stage1Model = null, stage2Model = null,
            renderMetadataJson = JSONObject().put("render_canvas_aspect_ratio", ratio).toString(),
            renderHash = "hash", renderHashShort = "hash", colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
        )
        val input = ManagedHistoryLinkInput("owner", parent.getString("variation_id"), parent.getString("revision"),
            parent.getString("ddl_digest"), snapshot.toString(), host.toString(), parent.getJSONObject("diagnostics").toString())
        val stored = RoomSharedPipelineStore.buildSavedHistoryLink(item, input)
        val hostForCore = JSONObject().put("host_options", host.getJSONObject("host_options"))
            .put("color_maps", host.getJSONObject("color_maps"))
            .put("macro_catalog", JSONObject(host.getJSONObject("macro_catalog").toString()).apply { remove("definition_locks") })
        val render = JSONObject().put("canvas", JSONObject().put("width", Math.rint(1000.0 * ratio)).put("height", 1000))
            .put("clip", JSONObject().put("tolerance_pixels", 0.1).put("max_nodes", "50000")
                .put("max_path_elements", "200000").put("max_flattened_points", "200000")
                .put("max_work", "10000000").put("max_output_vertices", "200000"))
        val built = SavedWorkCore.call(JSONObject().put("action", "build").put("snapshot", snapshot).put("host", hostForCore)
            .put("render", render).put("diagnostics", parent.getJSONObject("diagnostics")))
        assertArrayEquals(built.getString("bytes").toByteArray(), stored.forkContextBytes)
        assertEquals(built.getString("digest"), stored.forkContextDigest)
        val child = SavedWorkCore.call(JSONObject().put("action", "derive").put("parent", stored.forkContextBytes.decodeToString())
            .put("changes", JSONObject()))
        val context = JSONObject(child.getString("bytes"))
        assertTrue(context.has("description_ddl"))
        assertTrue(context.has("catalog_reading"))
        assertEquals(reading.getString("reading_text"), context.getJSONObject("catalog_reading").getString("reading_text"))
    }
}
