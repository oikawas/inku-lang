package app.inku.mobile.data.refinement

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The shared `refinement-metadata-cases.json`, through `saved_variants`. */
class RefinementMetadataCasesTest {
    @Test
    fun theCoreAnswersEverySharedCase() {
        val cases = JSONObject(File(System.getProperty("inku.refinementMetadataCases")!!).readText()).getJSONArray("cases")
        assertEquals(9, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val name = case.getString("name")
            val request = case.getJSONObject("request")
            val fields = request.keys().asSequence().filter { it != "action" }
                .joinToString(",") { "${JSONObject.quote(it)}:${request.get(it).let { v -> if (v is String) JSONObject.quote(v) else v.toString() }}" }
            if (case.has("refused")) {
                val failure = runCatching { SharedSavedVariants.call("refinement_metadata", fields) }.exceptionOrNull()
                assertTrue(name, failure is IllegalArgumentException)
            } else {
                val actual = SharedSavedVariants.call("refinement_metadata", fields).value.getJSONObject("derivation_metadata")
                assertTrue(name, canonical(case.getJSONObject("result").getJSONObject("derivation_metadata")) == canonical(actual))
            }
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
