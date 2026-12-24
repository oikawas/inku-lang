package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.saijikiDetectionWords
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The iPhone's `PhoneInstructionTextTests`, with Android's own vocabulary. */
class PhoneInstructionTextTest {
    /** As `rememberDdlVocabularyTokens` orders them. */
    private val words = saijikiDetectionWords(UiLanguage.Ja).map { it.first }.distinct().sortedByDescending { it.length }

    private fun coloured(row: PhoneInstructionRow) =
        row.marks.filter { it.ink is PhoneInk.Saijiki }.map { row.text.substring(it.range) }

    @Test
    fun rowsKeepEveryLineAndTheirSections() {
        val rows = readPhoneInstructions(
            "背景を白で埋める。\r\n\r\n「丘」\r\n中央に円を置く。\r\n\r\n「」\r\n線を引く。\n\n\"\"\n", words)
        assertEquals(listOf("背景を白で埋める。", "丘", "中央に円を置く。", "線を引く。"), rows.map { it.text })
        assertEquals(listOf(false, true, false, false), rows.map { it.isTitle })
        assertEquals(listOf(0, 1, 1, 2), rows.map { it.section })
        assertEquals(listOf(false, true, false, true), rows.map { it.startsSection })
    }

    @Test
    fun thePageOpensAtTheTitleOrAtTheHead() {
        val rows = readPhoneInstructions("背景を白で埋める。\n丘\n\n「丘」\n中央に円を置く。\n\n「海」\n線を引く。", words)
        // A sentence with the same words is not the title.
        assertEquals(2, phoneSectionRow(rows, "丘"))
        assertEquals(4, phoneSectionRow(rows, "海"))
        assertNull(phoneSectionRow(rows, "空"))
        assertNull(phoneSectionRow(rows, null))
        assertNull(phoneSectionRow(readPhoneInstructions("中央に円を置く。", words), "円"))
        assertTrue(readPhoneInstructions("", words).isEmpty())
        assertTrue(readPhoneInstructions("「」\n\n", words).isEmpty())
    }

    @Test
    fun wordsAreColouredInBothLanguagesAndNotInsideOthers() {
        val rows = readPhoneInstructions("円を置く。\nplace one Circle.\nencircled\n「円」\n円", words)
        assertTrue("円" in coloured(rows[0]))
        assertTrue("Circle" in coloured(rows[1]))
        assertTrue(coloured(rows[2]).isEmpty())
        assertTrue(rows[3].isTitle && rows[3].marks.isEmpty())
        assertEquals(listOf("円"), coloured(rows[4]))
    }

    @Test
    fun everyWordOfTheSaijikiIsColouredWhole() {
        for (word in SaijikiGenerated.CATEGORIES.flatMap { it.wordsJa + it.wordsEn }.distinct()) {
            val marks = phoneInstructionMarks(word, words, emptyList(), emptyList(), emptyList(), emptyList())
            assertEquals(word, listOf(PhoneInstructionMark(word.indices, PhoneInk.Saijiki(words.indexOf(word)))), marks)
        }
    }

    @Test
    fun aReferenceAndAPlaceComeBeforeTheWordsAndQuotesHaveNone() {
        val ddl = "｛赤い葉｝を中央に、「赤」と赤。"
        fun span(part: String, from: Int = 0) = ddl.indexOf(part, from).let { it until it + part.length }
        val marks = phoneInstructionMarks(
            ddl, listOf("中央", "赤"), titles = emptyList(), quoted = listOf(span("赤", ddl.indexOf('「'))),
            places = listOf(span("中央")), calls = listOf(PhonePluginCall(span("｛赤い葉｝"), true, "Nature.leaf")),
        )
        assertEquals(listOf(
            PhoneInstructionMark(span("｛赤い葉｝"), PhoneInk.Plugin("Nature.leaf")),
            PhoneInstructionMark(span("中央"), PhoneInk.Place(0)),
            PhoneInstructionMark(span("赤", ddl.indexOf('と')), PhoneInk.Saijiki(1)),
        ), marks)
    }

    @Test
    fun marksMoveIntoTheirLine() {
        val ddl = "白\n\n赤と白"
        val marks = phoneInstructionMarks(ddl, listOf("赤", "白"), emptyList(), emptyList(), emptyList(), emptyList())
        val rows = phoneInstructionRows(ddl, emptyList(), marks)
        assertEquals(listOf(0, 2), rows.map { it.id })
        assertEquals(listOf(listOf(0..0), listOf(0..0, 2..2)), rows.map { row -> row.marks.map { it.range } })
    }

    @Test
    fun numbersStandBackUnlessAWordHoldsThem() {
        val row = PhoneInstructionRow(0, 0, false, false, "横0.25、縦0.5〜0.75、赤2。", listOf(PhoneInstructionMark(16..17, PhoneInk.Unknown)))
        assertEquals("赤2", row.text.substring(16..17))
        assertEquals(listOf("0.25", "0.5〜0.75"), phoneNumberRanges(row).map(row.text::substring))
    }

    @Test
    fun onlyCallsInsideTheTextAreRead() {
        fun call(start: Int, end: Int, status: String) =
            JSONObject().put("start_utf16", start).put("end_utf16", end).put("status", status).put("qualified_name", "Nature.leaf")
        val answer = JSONObject().put("schema", "inku.plugin-calls.v1")
            .put("calls", JSONArray(listOf(call(0, 3, "resolved"), call(0, 2, "unknown"), call(2, 9, "resolved"), call(1, 1, "resolved"))))
        assertEquals(listOf(PhonePluginCall(0..2, true, "Nature.leaf"), PhonePluginCall(0..1, false, "Nature.leaf")),
            phonePluginCalls(answer, "｛葉｝"))
        assertTrue(phonePluginCalls(JSONObject(answer.toString()).put("error", "x"), "｛葉｝").isEmpty())
        assertTrue(phonePluginCalls(JSONObject(), "｛葉｝").isEmpty())
    }
}
