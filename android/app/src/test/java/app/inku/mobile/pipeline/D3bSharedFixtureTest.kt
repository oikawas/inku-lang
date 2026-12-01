package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class D3bSharedFixtureTest {
    private fun matches(expected: Any?, actual: Any?): Boolean = when {
        expected == null || expected === JSONObject.NULL -> actual == null || actual === JSONObject.NULL
        expected is JSONObject && actual is JSONObject -> expected.keys().asSequence().all { actual.has(it) && matches(expected.get(it), actual.get(it)) }
        expected is JSONArray && actual is JSONArray -> expected.length() == actual.length() && (0 until expected.length()).all { matches(expected.get(it), actual.get(it)) }
        expected is Number && actual is Number -> expected.toDouble() == actual.toDouble()
        else -> expected == actual
    }

    @Test fun sharedRenderHashesMatchCoreBuild() {
        val rows = JSONObject(productFile("persistence/fixtures/d3b-row-cases.json").readText()).getJSONArray("cases")
        val cases = JSONObject(productFile("persistence/fixtures/d3b-render-hash-cases.json").readText()).getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i); val performance = case.getJSONObject("performance")
            val request = JSONObject(CoreIdentityJson.encode(rows.getJSONObject(0).getJSONObject("request")))
            request.getJSONObject("snapshot").getJSONObject("delivery").put("score", performance.getJSONObject("score"))
            val rowInput = request.getJSONObject("row_input"); val options = performance.getJSONObject("options")
            rowInput.getJSONObject("host_options").put("render_seed", options.get("render_seed"))
            rowInput.getJSONObject("performance_options").put("wild", options.getBoolean("wild"))
            rowInput.put("render_metadata", performance.getJSONObject("metadata"))
            val answer = JSONObject(NativePipelineBridge.savedWork(CoreIdentityJson.encode(request).encodeToByteArray()).decodeToString())
            assertEquals(case.getString("id"), case.getString("expected"), answer.getJSONObject("row_facts").getString("render_hash"))
        }
    }

    @Test fun sharedRowsInheritanceAndEditDecisions() {
        for (file in listOf("d3b-row-cases.json", "d3b-inherit-cases.json", "edit-decision-cases.json")) {
            val cases = JSONObject(productFile("persistence/fixtures/$file").readText()).getJSONArray("cases")
            for (i in 0 until cases.length()) {
                val row = cases.getJSONObject(i)
                val result = JSONObject(NativePipelineBridge.savedWork(CoreIdentityJson.encode(row.getJSONObject("request")).encodeToByteArray()).decodeToString())
                assertEquals(row.getString("id"), "ok", result.getString("outcome"))
                val actual = when (file) {
                    "d3b-row-cases.json" -> result.getJSONObject("row_facts")
                    "d3b-inherit-cases.json" -> result.getJSONObject("inherit")
                    else -> result.getString("decision")
                }
                if (row.has("expected")) {
                    val expected = row.get("expected")
                    assertTrue("$file ${row.getString("id")}: expected $expected, got $actual", matches(expected, actual))
                }
                if (row.has("expected_plugin_diagnostic")) {
                    val diagnostics = (actual as JSONObject).getJSONObject("pipeline_diagnostics").getJSONArray("plugin_diagnostics")
                    assertTrue((0 until diagnostics.length()).any { matches(row.get("expected_plugin_diagnostic"), diagnostics.get(it)) })
                }
                if (row.has("expected_diagnostics")) assertTrue(matches(row.get("expected_diagnostics"), result.get("diagnostics")))
            }
        }
    }
}
