package app.inku.mobile.ui

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BatchInputTest {
    @Test fun coreFixtureAndDescriptionWhitespaceAgree() {
        val cases = JSONObject(File(requireNotNull(System.getProperty("inku.batchLinesCases"))).readText()).getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            if (!row.has("result")) continue
            assertEquals(row.getString("id"), row.getJSONObject("result").getString("text"),
                normalizeBatchText(row.getJSONObject("request").getString("text")))
            if (row.getString("id") == "whitespace-set-and-non-whitespace") {
                val raw = row.getJSONObject("request").getString("text").split('\n')
                val space = raw[0].substringBefore("雪")
                val nonSpace = raw[1].replace("雪", "")
                for (c in space) assertFalse("U+${c.code.toString(16)}", hasDescription(c.toString()))
                for (c in nonSpace) assertTrue("U+${c.code.toString(16)}", hasDescription(c.toString()))
                assertEquals("雪", trimDescription(raw[0]))
                assertEquals(raw[1], trimDescription(raw[1]))
                assertFalse(hasDescription(space + "\n\r\u0085\u2028\u2029"))
                assertTrue(hasDescription("\u001c"))
            }
        }
    }
}
