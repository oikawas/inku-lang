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

    @Test
    fun parsePlaceBoxesResponseReadsUnitsAndRefusals() {
        val ok = parsePlaceBoxesResponse(
            """{"schema":"inku.chunk-moves.v1","outcome":"ok","free_lines":true,"units":[{"title":"灯台","at":"golden_ul","places":{"golden_ul":"ok","center":"clamped","third_bottom":"blocked"}}]}""",
        )
        assertNull(ok.error)
        assertTrue(ok.freeLines)
        assertEquals(1, ok.units.size)
        assertEquals("灯台", ok.units[0].title)
        assertEquals("golden_ul", ok.units[0].at)
        assertEquals("clamped", ok.units[0].places["center"])

        val refused = parsePlaceBoxesResponse("""{"outcome":"refused","reason":"no_units","detail":"none"}""")
        assertEquals("none", refused.error)
        assertTrue(refused.units.isEmpty())
    }

    @Test
    fun compositionChoicesAndPlaceSlotsAreComplete() {
        val forms = compositionFormChoices(app.inku.mobile.pipeline.NativePipelineBridge.compositionNames())
        assertEquals(8, forms.size)
        assertNull(forms[0].id)
        assertEquals("one_corner", forms[1].id)
        assertEquals("分ける線", forms.first { it.id == "dividing_line" }.labelJa)
        assertEquals("All over", forms.first { it.id == "all_over" }.labelEn)
        assertTrue(COMPOSITION_MAIN_LAW_CHOICES.size >= 8)
        assertEquals(0.5f to 0.5f, placeSlotPoint("center"))
        assertEquals(0.382f to 0.382f, placeSlotPoint("golden_ul"))
    }
}
