package app.inku.mobile.pipeline

import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Gate 0 (plan stage 2) on the app's own code: a plugin package's examples
 * are drawn without saving, as Swift `PluginPackageRepository.check` does, by
 * [PluginExamples] over memory stores and a provider that refuses.
 */
class PluginExampleGateTest {
    private fun call(input: JSONObject): JSONObject {
        val answer = JSONObject(NativePipelineBridge.pluginPackage(input.toString().toByteArray()).decodeToString())
        check(!answer.has("error")) { answer.getString("error") }
        return answer
    }

    @Test
    fun anExampleThatCannotBeDrawnStillGivesAReason() = runBlocking {
        val pipeline = PluginExamples.pipeline(PluginInstallation.DEFAULT)
        val expected = listOf(
            "｛存在しない語｝を置く。" to listOf("macro_resolution_missing_lock", "upstream_unknown"),
            "あいうえお" to listOf("upstream_unknown"),
            "赤の円を置く。？を置く。" to listOf("missing_action_entity"),
            "{undefined word}." to listOf("macro_resolution_missing_lock"),
        )
        for ((i, pair) in expected.withIndex()) {
            val (ddl, reasons) = pair
            val drawing = PluginExamples.drawOne(pipeline, "x$i", "ja", ddl, emptyList())
            assertEquals("x$i", drawing.getString("id"))
            val got = drawing.getJSONArray("reasons").let { a -> (0 until a.length()).map { a.get(it).toString() } }
            assertEquals(ddl, reasons, got)
        }
        // Drawn in part: the drawable sentence still leaves a drawing and a mark.
        val partial = PluginExamples.drawOne(pipeline, "p", "ja", "赤の円を置く。？を置く。", emptyList())
        assertTrue(partial.getString("svg").startsWith("<svg"))
        assertEquals(1, partial.getInt("marks"))
    }

    @Test
    fun reasonsReadStringAndObjectReasonsOnly() {
        val delivery = JSONObject()
            .put("upstream_diagnostics", JSONArray().put(JSONObject().put("reason", "a")).put(JSONObject().put("reason", "")))
            .put("downstream_diagnostics", JSONArray().put(JSONObject().put("reason", JSONObject().put("type", "b"))).put(JSONObject().put("reason", 4)))
            .put("resource_omissions", JSONArray().put(JSONObject().put("cause", JSONObject().put("reason", "c"))))
        assertEquals("[\"a\",{\"type\":\"b\"},\"c\"]", PluginExamples.reasons(delivery).toString())
        assertEquals(0, PluginExamples.reasons(null).length())
    }

    @Test
    fun bundledNatureExamplesDrawWithoutSavingAndFinish() = runBlocking {
        val bundle = call(JSONObject().put("action", "bundled_nature"))
        val started = call(JSONObject().put("action", "check_start").put("document", bundle.getString("text")).put("taken_names", JSONObject()))
        assertEquals(started.toString().take(400), "ok", started.getString("outcome"))
        val stores = MemoryPipelineStores()
        val drawings = PluginExamples.draw(started, PluginExamples.pipeline(PluginInstallation.DEFAULT, stores))
        val draw = started.getJSONArray("draw")
        assertEquals(draw.length(), drawings.length())
        for (i in 0 until drawings.length()) {
            val drawing = drawings.getJSONObject(i)
            assertEquals(draw.getJSONObject(i).getString("id"), drawing.getString("id"))
            assertTrue(drawing.getString("id"), drawing.getString("svg").startsWith("<svg"))
            assertTrue(drawing.getInt("marks") > 0)
            assertEquals(0, drawing.getJSONArray("reasons").length())
        }
        // Every authoring commit stayed in memory; no paper ratio was declared.
        assertEquals(draw.length(), stores.commits)
        val finished = call(JSONObject().put("action", "check_finish").put("state", started.getJSONObject("state")).put("drawings", drawings))
        assertEquals("ok", finished.getString("outcome"))
        val report = finished.getJSONObject("report")
        assertEquals("Nature.leaves", report.getString("id"))
        assertEquals(draw.length() / 2, finished.getJSONObject("pictures").length())
        // A bundled text given as a document has no zip for its pictures: the expected refusal.
        assertFalse(report.getBoolean("ok"))
        val words = report.getJSONArray("words")
        for (i in 0 until words.length()) {
            val problems = words.getJSONObject(i).getJSONArray("problems")
            assertEquals(1, problems.length())
            assertEquals("preview_needs_zip", problems.getJSONObject(0).getString("code"))
        }
    }

    @Test
    fun anExampleIsDrawnWithoutThePapersDeclaration() = runBlocking {
        val pipeline = PluginExamples.pipeline(PluginInstallation.DEFAULT)
        val request = PaintRequest("", stage1Model = "plugin-example:none", stage2Model = "plugin-example:none",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = false, renderSeed = 1L, compositionSeed = 1L,
            instructionLang = "ja", renderWild = false, saveHistory = false, declareCanvas = false)
        val result = pipeline.composeFromDdl("｛若葉｝。", request)
        assertEquals("｛若葉｝。", result.normalizedDdl)
    }
}
