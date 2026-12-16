package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import java.io.File
import app.inku.mobile.ui.tags
import app.inku.mobile.ui.ddlKeywordSpans
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class PlacementExamplesTest {
    @Test fun quoteColorsAndTagsUseOriginalUtf16Spans() {
        for ((source, token) in listOf("😀\n「円の左」（横1/3、縦0.5）に、赤い円を1個置く。" to "円",
            "😀\nplace one red circle at \"by the circle\" (horizontal 1/3, vertical 0.5)." to "circle")) {
            assertEquals(1, ddlKeywordSpans(source, listOf(token)).size)
            val editor = PlacementEditor(JSONObject().put("source", source))
            assertEquals(1, editor.marks.size)
            assertEquals(emptyList<String>(), editor.marks.single().badges)
        }
    }

    @Test fun moveRequiresTheCurrentSavedContext() {
        val source = "「川辺」（横0.1〜0.4、縦0.1〜0.4）に、赤い円を1個置く。"
        val loading: PlacementEditor? = null
        assertEquals(null, loading.moveNumbers(source, 0, source))
        val unconfigured = PlacementEditor(JSONObject().put("source", source))
        assertEquals(null, unconfigured.moveNumbers(source, 0, source))
        assertEquals(null, unconfigured.moveNumbers(source + "。", 0, source))
        assertEquals(true, app.inku.mobile.ui.locations(source) === app.inku.mobile.ui.locations(source))
    }

    @Test fun replaySharedExamples() {
        val path = System.getenv("INKU_PLACEMENT_EXAMPLES") ?: return
        val doc = JSONObject(File(path).readText())
        val root = JSONObject(productFile(doc.getString("config_path")).readText())
        val config = doc.getString("config_pointer").trim('/').split('/').fold(root) { obj, field -> obj.getJSONObject(field) }
        val cases = doc.getJSONArray("cases")
        val ids = mutableSetOf<String>()
        val drags = PlacementDrags()
        repeat(cases.length()) { i ->
            val sample = cases.getJSONObject(i)
            val id = sample.getString("id")
            check(ids.add(id))
            val bytes = sample.getJSONObject("input").put("config", config.put("language", sample.getString("language")))
                .toString().encodeToByteArray()
            val answer = when (sample.getString("api")) {
                "placement_states" -> NativePipelineBridge.placementStates(bytes)
                "placement_rewrite" -> NativePipelineBridge.placementRewrite(bytes)
                "recompose" -> NativePipelineBridge.recompose(bytes)
                else -> error(id)
            }
            val expected = sample.getJSONObject("output")
            compare(id, expected, JSONObject(answer.decodeToString()))
            if (id.contains("-drag-author-")) {
                val input = JSONObject(bytes.decodeToString()).apply { remove("opened_source") }
                val drag = input.getJSONArray("drag")
                val moved = drags.move(PlacementEditor(input), input.getInt("index"), List(6) { drag.getDouble(it).toFloat() })
                assertEquals(id, expected.getString("source"), moved.getString("source"))
            }
            if (expected.has("pending")) {
                val editor = PlacementEditor(JSONObject(bytes.decodeToString()))
                val ja = sample.getString("language") == "ja"
                assertEquals(id, expected.getInt("pending"), editor.pending)
                val rows = expected.getJSONArray("placements")
                val labels = mapOf("words_changed" to ("言葉を直した" to "words edited"),
                    "unplaced" to ("まだ置いていない" to "not placed yet"),
                    "numbers_changed" to ("言葉から離れた" to "moved from the words"),
                    "law_fitted" to ("法則が合わせた" to "fitted by a law"),
                    "off_law" to ("法則から外れた" to "off the law"),
                    "reference_moved" to ("参照先が動いた" to "reference moved"))
                val tags = editor.tags(ja)
                repeat(rows.length()) { at ->
                    val row = rows.getJSONObject(at)
                    val flags = row.getJSONArray("flags")
                    val keys = listOfNotNull(row.getString("state").takeIf { row.getString("words").isNotBlank() && row.getString("kind") != "angle" }) +
                        List(flags.length()) { flags.getString(it) }
                    val label = keys.mapNotNull(labels::get).joinToString("") { " ［${if (ja) it.first else it.second}］" }
                    val tag = tags.singleOrNull { it.markIndex == row.getInt("index") }
                    assertEquals(id, label, tag?.text.orEmpty())
                    if (tag != null) assertEquals(id, row.getJSONObject("span").getInt("utf16_end"), tag.offset)
                }
            }
        }
        assertEquals(107, ids.size)
    }

    private fun compare(path: String, expected: Any, actual: Any) {
        when (expected) {
            is JSONObject -> {
                actual as JSONObject
                assertEquals(path, expected.keys().asSequence().toSet(), actual.keys().asSequence().toSet())
                expected.keys().forEach { compare("$path.$it", expected.get(it), actual.get(it)) }
            }
            is JSONArray -> {
                actual as JSONArray
                assertEquals(path, expected.length(), actual.length())
                repeat(expected.length()) { compare("$path[$it]", expected.get(it), actual.get(it)) }
            }
            is Number -> assertEquals(path, expected.toDouble(), (actual as Number).toDouble(), 0.0)
            else -> assertEquals(path, expected, actual)
        }
    }
}
