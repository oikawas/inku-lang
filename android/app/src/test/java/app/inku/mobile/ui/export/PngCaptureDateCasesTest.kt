package app.inku.mobile.ui.export

import java.io.File
import java.time.ZoneId
import java.util.Base64
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

/** The shared `png-capture-date.json` bytes, written through the core. */
class PngCaptureDateCasesTest {
    @Test
    fun everySharedCaseIsByteForByte() {
        val fixture = JSONObject(File(System.getProperty("inku.pngCaptureDateCases")!!).readText())
        val input = Base64.getDecoder().decode(fixture.getString("input_png_base64"))
        val cases = fixture.getJSONArray("cases")
        assertEquals(6, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val actual = PngCaptureDate.stamp(input, case.getLong("epoch_ms"), ZoneId.of(case.getString("zone")))
            assertArrayEquals(case.getString("name"), Base64.getDecoder().decode(case.getString("expected_png_base64")), actual)
        }
    }

    /** Stamping again replaces only the pair the core wrote right after IHDR. */
    @Test
    fun everyRestampCaseIsByteForByte() {
        val fixture = JSONObject(File(System.getProperty("inku.pngCaptureDateCases")!!).readText())
        val cases = fixture.getJSONArray("restamp_cases")
        assertEquals(4, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val input = Base64.getDecoder().decode(case.getString("input_png_base64"))
            val actual = PngCaptureDate.stamp(input, case.getLong("epoch_ms"), ZoneId.of(case.getString("zone")))
            assertArrayEquals(case.getString("name"), Base64.getDecoder().decode(case.getString("expected_png_base64")), actual)
        }
    }
}
