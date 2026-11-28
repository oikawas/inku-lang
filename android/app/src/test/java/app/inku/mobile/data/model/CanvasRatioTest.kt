package app.inku.mobile.data.model

import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class CanvasRatioTest {
    @Test fun sharedDeclarations() {
        installCanvasRegistryForJvmTest()
        val cases = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/declared-canvas-ratio.json").readText()).getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val request = row.getJSONObject("request")
            val answer = JSONObject(NativePipelineBridge.compositionRules(request.toString().encodeToByteArray()).decodeToString())
            assertEquals(row.getString("id"),
                app.inku.mobile.pipeline.CoreIdentityJson.canonical(row.getJSONObject("result")),
                app.inku.mobile.pipeline.CoreIdentityJson.canonical(answer.getJSONObject("result")))
            val expected = row.getJSONObject("result").optJSONObject("declared")
            val result = canvasFitQuestion(request.getString("source"), null, null, "square", request.getString("language"))
            if (expected == null || expected.getInt("width_units") == expected.getInt("height_units")) {
                assertNull(row.getString("id"), result)
            } else {
                assertEquals(row.getString("id"), CanvasRatio(expected.getInt("width_units"), expected.getInt("height_units")), result?.basis)
            }
        }
    }

    @Test fun onlyUntouchedWorkFallsBackToItsPaper() {
        installCanvasRegistryForJvmTest()
        val plain = "青の円を1個置く。"
        assertNull(canvasFitQuestion(plain, null, null, "vertical", "ja"))
        assertNull(canvasFitQuestion(plain + "\n", plain, "square", "vertical", "ja"))
        assertEquals(CanvasRatio(1, 1), canvasFitQuestion(plain, plain, "square", "vertical", "ja")!!.basis)
    }
}
