package app.inku.mobile.ui.refinement

import app.inku.mobile.pipeline.buildCompositionRequestJson
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CompositionAndPlaceTest {

    @Test
    fun buildCompositionRequestJsonFormatsModeFormAndMainLaw() {
        assertNull(buildCompositionRequestJson(enabled = false, form = "grid", mainLaw = "B1"))

        val onOnly = JSONObject(buildCompositionRequestJson(enabled = true, form = null, mainLaw = null)!!)
        assertEquals("on", onOnly.getString("mode"))
        assertTrue(!onOnly.has("form"))
        assertTrue(!onOnly.has("main_law"))

        val full = JSONObject(buildCompositionRequestJson(enabled = true, form = "bands", mainLaw = "B10")!!)
        assertEquals("on", full.getString("mode"))
        assertEquals("bands", full.getString("form"))
        assertEquals("B10", full.getString("main_law"))
    }

    /** A thesis adds its own key; without one the bytes are those sent before there was any. */
    @Test
    fun aThesisIsAddedToTheRequestAndNothingElseChanges() {
        for ((form, law) in listOf(null to null, "bands" to null, null to "B10", "bands" to "B10")) {
            val before = JSONObject().put("mode", "on").apply {
                form?.let { put("form", it) }
                law?.let { put("main_law", it) }
            }.toString()
            for (none in listOf(null, " ")) {
                assertEquals(before, buildCompositionRequestJson(enabled = true, form = form, mainLaw = law, thesis = none))
            }
        }
        assertNull(buildCompositionRequestJson(enabled = false, form = null, mainLaw = null, thesis = "妹を左上に置く。"))
        val thesis = JSONObject(buildCompositionRequestJson(enabled = true, form = null, mainLaw = null, thesis = " 妹を左上に置く。 ")!!)
        assertEquals(setOf("mode", "thesis"), thesis.keys().asSequence().toSet())
        assertEquals("妹を左上に置く。", thesis.getString("thesis"))
    }
}
