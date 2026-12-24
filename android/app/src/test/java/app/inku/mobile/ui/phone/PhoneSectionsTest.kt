package app.inku.mobile.ui.phone

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The words and the sections, on the examples the iPhone reads too (`fixtures/phone-series-choices.json`). */
class PhoneSectionsTest {
    @Test
    fun everySharedExampleIsAnsweredAsWritten() {
        val cases = JSONObject(File(System.getProperty("inku.phoneSeriesChoices")!!).readText()).getJSONArray("instruction_sections")
        assertTrue(cases.length() > 0)
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val input = case.getJSONObject("input")
            val expected = case.getJSONObject("expected")
            val answer = phoneSections(input.getString("description"), input.getString("ddl"))
            val names = expected.getJSONArray("sections")
            val phrases = expected.getJSONArray("phrases")
            assertEquals(case.getString("name"), (0 until names.length()).map(names::getString), answer.names)
            assertEquals(case.getString("name"), (0 until phrases.length()).map(phrases::getJSONObject).map {
                PhonePhrase(it.getInt("start_utf16") until it.getInt("end_utf16"), it.getString("section"))
            }, answer.phrases)
        }
    }
}
