package app.inku.mobile.ui.i18n

import java.io.File
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

/** Every code in `render-refusal-codes.json` has its own sentence in both languages. */
class RenderRefusalCodesTest {
    @Test
    fun noCodeFallsBackToItsOwnSpelling() {
        val codes = JSONArray(File(System.getProperty("inku.renderRefusalCodes")!!).readText())
        assertEquals(10, codes.length())
        for (index in 0 until codes.length()) {
            val code = codes.getString(index)
            val spelled = code.replace('_', ' ')
            assertNotEquals(code, "このScoreは描けません: $spelled", InkuStringsJa.savedRenderRefused(code))
            assertNotEquals(code, "This Score cannot be drawn: $spelled", InkuStringsEn.savedRenderRefused(code))
        }
        assertEquals("このScoreは描けません: SVGの上限設定が正しくありません", InkuStringsJa.savedRenderRefused("invalid_svg_limit"))
        assertEquals("This Score cannot be drawn: the SVG size limit setting is not valid", InkuStringsEn.savedRenderRefused("invalid_svg_limit"))
    }
}
