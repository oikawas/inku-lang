package app.inku.mobile.pipeline

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The shared `authority-commit-check.json` cases, through the core's `saved_work`. */
class AuthorityCommitCheckCasesTest {
    @Test
    fun theCoreAnswersEverySharedCase() {
        val cases = JSONObject(File(System.getProperty("inku.authorityCommitCheckCases")!!).readText()).getJSONArray("cases")
        assertTrue(cases.length() >= 67)
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val name = case.getString("name")
            val expected = case.getJSONObject("result")
            val actual = JSONObject(
                NativePipelineBridge.savedWork(case.getJSONObject("request").toString().encodeToByteArray()).decodeToString(),
            )
            assertEquals(name, expected.getString("outcome"), actual.getString("outcome"))
            if (expected.getString("outcome") == "ok") assertEquals(name, expected.getString("step"), actual.getString("step"))
            else assertEquals(name, expected.getString("code"), actual.getString("code"))
        }
    }
}
