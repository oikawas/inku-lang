package app.inku.mobile.pipeline

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The shared `provider-usage-cases.json`, through the core's `saved_work`. */
class ProviderUsageCasesTest {
    private val fixture = JSONObject(File(System.getProperty("inku.providerUsageCases")!!).readText())

    @Test
    fun usageAddAndTotalsFollowTheSharedCases() {
        val cases = fixture.getJSONArray("cases")
        assertEquals(16, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val name = case.getString("name")
            var usage = JSONObject()
            val steps = case.getJSONArray("steps")
            for (step in 0 until steps.length()) {
                val request = JSONObject(steps.getJSONObject(step).toString())
                    .put("action", "usage_add").put("provider_usage", usage)
                usage = SavedWorkCore.call(request).getJSONObject("provider_usage")
            }
            val expected = case.opt("provider_usage")
            if (expected == null || expected == JSONObject.NULL) assertEquals(name, 0, usage.length())
            else assertTrue(name, canonical(expected) == canonical(usage))
            val totals = SavedWorkCore.call(JSONObject().put("action", "usage_totals").put("provider_usage", usage))
            val wanted = case.getJSONObject("totals")
            for (key in wanted.keys()) assertEquals("$name $key", canonical(wanted.get(key)), canonical(totals.get(key)))
        }
    }

    @Test
    fun systemPromptRecordFollowsTheSharedCases() {
        val cases = fixture.getJSONArray("prompt_cases")
        assertEquals(20, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val actual = SavedWorkCore.call(case.getJSONObject("request"))
            val expected = case.getJSONObject("result")
            assertEquals(case.getString("name"), expected.getBoolean("recorded"), actual.getBoolean("recorded"))
            assertTrue(case.getString("name"), canonical(expected.getJSONObject("system_prompts")) == canonical(actual.getJSONObject("system_prompts")))
        }
    }

    /** Sorted-key text, so key order and Int/Long do not matter. */
    private fun canonical(value: Any?): String = when (value) {
        is JSONObject -> value.keys().asSequence().sorted().joinToString(",", "{", "}") { "$it:${canonical(value.get(it))}" }
        is org.json.JSONArray -> (0 until value.length()).joinToString(",", "[", "]") { canonical(value.get(it)) }
        is Number -> if (value.toDouble() == value.toLong().toDouble()) value.toLong().toString() else value.toString()
        else -> value.toString()
    }
}
