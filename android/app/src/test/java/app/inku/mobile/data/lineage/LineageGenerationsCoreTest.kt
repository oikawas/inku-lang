package app.inku.mobile.data.lineage

import app.inku.mobile.pipeline.NativePipelineBridge
import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class LineageGenerationsCoreTest {
    @Test
    fun matchesTheSharedGenerationFixtures() {
        val path = requireNotNull(System.getProperty("inku.lineageGenerationsFixture"))
        val cases = JSONArray(File(path).readText())
        assertEquals(16, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val input = case.getJSONObject("input").toString().encodeToByteArray()
            val actual = JSONObject(NativePipelineBridge.lineageGenerations(input).decodeToString())
            assertEquals(
                case.getString("name"),
                canonical(case.getJSONObject("expected")),
                canonical(actual),
            )
        }
    }

    private fun canonical(value: Any): Any = when (value) {
        is JSONObject -> value.keys().asSequence().associateWith { canonical(value.get(it)) }
        else -> value
    }
}
