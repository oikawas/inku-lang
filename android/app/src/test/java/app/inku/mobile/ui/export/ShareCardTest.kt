package app.inku.mobile.ui.export

import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.render.RustArtworkRasterizer
import java.io.File
import java.security.MessageDigest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ShareCardTest {
    private fun fixture(property: String) = JSONObject(File(requireNotNull(System.getProperty(property))).readText())

    private fun sha256(file: File): String =
        MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }

    @Test
    fun cardSvgMatchesTheSharedFixtureByteForByte() {
        val cases = fixture("inku.cardSvgCases").getJSONArray("cases")
        assertEquals(8, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val reply = SavedWorkCore.call(case.getJSONObject("request"))
            assertEquals(case.getString("id"), case.getString("svg"), reply.getString("svg"))
            assertEquals(case.getString("id"), case.getInt("width"), reply.getInt("width"))
            assertEquals(case.getString("id"), case.getInt("height"), reply.getInt("height"))
        }
    }

    @Test
    fun headnoteLinesMatchTheSharedFixture() {
        val cases = fixture("inku.cardHeadnoteWrapCases").getJSONArray("cases")
        assertEquals(17, cases.length())
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val request = JSONObject()
                .put("action", "card_headnote_lines")
                .put("text", case.getString("text"))
                .put("max_em", case.get("max_em"))
            if (case.has("max_lines")) request.put("max_lines", case.get("max_lines"))
            val reply = SavedWorkCore.call(request)
            val name = case.getString("name")
            assertEquals(name, strings(case.getJSONArray("lines")), strings(reply.getJSONArray("lines")))
            assertEquals(name, case.getBoolean("truncated"), reply.getBoolean("truncated"))
        }
    }

    @Test
    fun bundledFontIsTheApplePackageFileWithThePinnedHash() {
        val source = File(requireNotNull(System.getProperty("inku.shareCardFontSourceDir")))
        val pinned = Regex("[0-9a-f]{64}").find(File(source, "FONT-PROVENANCE.md").readText())!!.value
        assertEquals(pinned, sha256(File(source, SHARE_CARD_FONT_FILE)))
        val generated = File(requireNotNull(System.getProperty("inku.shareCardFontDir")))
        assertEquals(pinned, sha256(File(generated, SHARE_CARD_FONT_FILE)))
        assertTrue(File(generated, "OFL.txt").isFile)
        assertTrue(File(generated, "FONT-PROVENANCE.md").isFile)
    }

    @Test
    fun headnoteBandHoldsTextOnlyWhenTheFontIsGiven() {
        val case = fixture("inku.cardSvgCases").getJSONArray("cases").getJSONObject(0)
        val card = composeShareCardSvg(
            case.getJSONObject("request").getString("work_svg"),
            case.getJSONObject("request").getString("headnote"),
        )
        val font = File(requireNotNull(System.getProperty("inku.shareCardFontDir")), SHARE_CARD_FONT_FILE).absolutePath
        val with = rasterizeShareCard(card, listOf(font))
        val without = RustArtworkRasterizer().rasterizeRaw(card.svg, targetWidth = card.width, targetHeight = card.height)
        assertEquals(1080, with.width)
        assertEquals(card.height, with.height)
        val withCount = groundDifferences(with)
        val withoutCount = groundDifferences(without)
        println("share card headnote band non-ground pixels: with font=$withCount without font=$withoutCount")
        assertTrue("text must be drawn with the font", withCount > 50)
        assertEquals(0, withoutCount)
    }

    /** Pixels of the headnote band (y 1095..1130, x 12..520) that differ from the ground #fbfaf7. */
    private fun groundDifferences(output: app.inku.mobile.render.NativeRasterOutput): Int {
        var count = 0
        for (y in 1095 until 1130) for (x in 12 until 520) {
            val offset = y * output.stride + x * 4
            val p = output.pixels
            if ((p[offset].toInt() and 255) != 0xfb || (p[offset + 1].toInt() and 255) != 0xfa || (p[offset + 2].toInt() and 255) != 0xf7) count++
        }
        return count
    }

    private fun strings(array: JSONArray) = (0 until array.length()).map { array.getString(it) }
}
