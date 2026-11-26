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
        assertEquals(8, COMPOSITION_FORM_CHOICES.size)
        assertTrue(COMPOSITION_MAIN_LAW_CHOICES.size >= 8)
        assertEquals(0.5f to 0.5f, placeSlotPoint("center"))
        assertEquals(0.382f to 0.382f, placeSlotPoint("golden_ul"))
    }
}
