package app.inku.mobile.ui

import app.inku.mobile.pipeline.SharedPipelineBinding
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SharedPipelineConfigBuilder
import app.inku.mobile.pipeline.SharedPipelineConfigRequest
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class DdlRangesTest {
    @Test fun articleBeforeMarkerUsesCoreSpansForFoldingAndNumericEdits() {
        val source = "place one red circle at the [composition] bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val range = ddlNamedRanges(source, table).single()
        assertEquals("place one red circle at the bottom right.", displayDdlRanges(source, table).text)
        val opened = DdlRangeEdit.open(source, range)
        val next = "(horizontal 0 to 1/3, vertical 0 to 1/3)"
        val typed = opened.typedSource(next)
        assertEquals(typed, displayDdlRanges(typed, table).text)
        assertEquals(typed.replace("bottom right", "top left"), opened.update(next, table).source)
        val outside = "(horizontal 0.6 to 1, vertical 0.6 to 1)"
        assertEquals(opened.typedSource(outside).replace("bottom right", "chosen place"), opened.update(outside, table).source)
    }

    // Small fake transport response. Production names and bounds come exclusively from core.
    private val table = CompositionRangeTable.load {
        """{"schema":"inku.composition-ranges.v1","ranges":[
          {"key":"cell-22","words":{"ja":"右下","en":"bottom right"},"bounds":[[2,3],[2,3],[1,1],[1,1]],"corner":false},
          {"key":"cell-00","words":{"ja":"左上","en":"top left"},"bounds":[[0,1],[0,1],[1,3],[1,3]],"corner":false},
          {"key":"cell-12","words":{"ja":"下中央","en":"bottom center"},"bounds":[[1,3],[2,3],[2,3],[1,1]],"corner":false}
        ]}"""
    }

    @Test
    fun legacyOrientationNeverAsksForPlacement() {
        for ((lang, phrases) in listOf(
            "ja" to listOf("「右」（）の", "「右」（回転45/2度）の", "回転30度の"),
            "en" to listOf("with orientation \"right\" ()", "with orientation \"right\" (rotated 45/2 degrees)", "rotated 30 degrees"),
        )) {
            val config = SharedPipelineConfigBuilder(NativePipelineBridge).build(
                SharedPipelineConfigRequest(lang, "square", "default", renderSeed = 7L),
            )
            val settings = JSONObject(config.configJson)
            assertFalse(settings.optBoolean("supports_place_words"))
            for (phrase in phrases) {
                val source = if (lang == "ja") "一辺0.1の${phrase}赤い四角を1個置く。"
                    else "Place one red square side length 0.1 $phrase."
                assertEquals(lang, InstructionLanguages.resolve(source, "auto"))
                val request = JSONObject().put("source", source).put("config", settings)
                val states = JSONObject(NativePipelineBridge.placementStates(request.toString().encodeToByteArray()).decodeToString())
                assertEquals(0, states.getInt("pending"))
                // DDL 40 exposes the numeric turn handle separately from placer targets.
                val handles = states.getJSONArray("placements")
                if (phrase.contains("（）") || phrase.contains("()")) {
                    assertEquals(phrase, 0, handles.length())
                } else {
                    assertEquals(phrase, 1, handles.length())
                    assertEquals(phrase, "angle", handles.getJSONObject(0).getString("kind"))
                }
                assertEquals(source, displayDdlRanges(source, table).text)
            }
        }
    }

    @Test
    fun legacyOrientationAndBareDegreesStayVisibleBesideRepeatedQuotedPlaces() {
        for (phrase in listOf("「右」（回転45/2度）の", "「右」（）の", "回転30度の",
            "with orientation \"right\" (rotated 22.5 degrees)", "with orientation \"right\" ()", "rotated 30 degrees")) {
            val source = "「川辺」（横1/3、縦0.5）に、$phrase\n「川辺」（横2/3、縦0.5）に、$phrase"
            assertEquals("「川辺」に、$phrase\n「川辺」に、$phrase", displayDdlRanges(source, table).text)
        }
    }

    @Test
    fun quotedPositionsKeepTheAuthorsWords() {
        for (text in listOf("「空」（横1/2、縦０．５）に", "「線」（横0、縦0から横1、縦1まで）に",
            "「右」（回転45/2度）の", "「右」（）の", "with orientation “right” (rotated 22.5 degrees)", "with orientation “right” ()",
            "「道」（横0、縦0から横1、縦1から横1、縦0まで）に", "「月」（）に",
            "at “月, on” (horizontal 0.4, vertical 0.5)", "on “line” (from horizontal 0, vertical 0 to horizontal 1, vertical 1)", "in “sky” ()")) {
            assertTrue(text, ddlNamedRanges(text, table).isEmpty())
        }
        for ((text, next) in listOf("「月を、（右）」（横0〜1、縦0〜1）に" to "（横0〜1/3、縦0〜1/3）",
            "in “月, at night” (horizontal 0 to 1, vertical 0 to 1)" to "(horizontal 0 to 1/3, vertical 0 to 1/3)")) {
            val range = ddlNamedRanges(text, table).single()
            assertNotNull(range.bounds)
            assertEquals(text.replace(range.numbers, next), DdlRangeEdit.open(text, range).update(next, table).source)
        }
    }

    @Test
    fun foldingRequiresTheNameAndExactBoundsAndKeepsTheOriginalSource() {
        val ja = "［構図］右下（横４／６～１、縦２／３~１）に、赤い円を置く。\n"
        val display = displayDdlRanges(ja, table)
        assertEquals("右下に、赤い円を置く。\n", display.text)
        assertEquals("右下", display.text.substring(display.spans.single().start, display.spans.single().nameEnd))
        assertTrue(display.spans.single().folded)
        assertEquals("［構図］右下（横４／６～１、縦２／３~１）に、赤い円を置く。\n", ja)

        val en = "Place a red circle at [composition] the top left (horizontal 0 to 2/6, vertical 0 to 1/3)."
        assertEquals("Place a red circle at the top left.", displayDdlRanges(en, table).text)
        val mismatched = "右下（横0.9〜1、縦0.1〜0.2）に、赤い円を置く。"
        assertEquals(mismatched, displayDdlRanges(mismatched, table).text)
        val saved = DdlRangeEdit.open(mismatched, ddlNamedRanges(mismatched, table).single())
        assertEquals(mismatched, saved.update(saved.numbers, table).source)
        val numbersOnly = "画面の横0.2〜0.5、縦0〜0.3の範囲に、円を置く。"
        assertEquals(numbersOnly, displayDdlRanges(numbersOnly, table).text)
        val approximate = "Place a circle at the top left (horizontal 0 to 0.333333, vertical 0 to 1/3)."
        assertEquals(approximate, displayDdlRanges(approximate, table).text)
    }

    @Test
    fun editingFollowsTheTableNameAndKeepsCustomNumbersAndTheLastValidFrame() {
        val source = "赤い円を、［構図］右下（横2/3〜1、縦2/3〜1）に置く。\r\n青い円を置く。"
        val editor = DdlRangeEdit.open(source, ddlNamedRanges(source, table).single())
        val matched = editor.update("（横0〜1/3、縦0〜1/3）", table)
        assertEquals("赤い円を、［構図］左上（横0〜1/3、縦0〜1/3）に置く。\r\n青い円を置く。", matched.source)
        assertTrue(displayDdlRanges(matched.source, table).spans.single().folded)
        val custom = matched.update("（横0.2〜0.5、縦0〜0.3）", table)
        assertTrue(custom.source.contains("指定の範囲（横0.2〜0.5、縦0〜0.3）"))
        assertFalse(displayDdlRanges(custom.source, table).spans.single().folded)
        val invalid = custom.update("（横0.2〜1.5、縦0〜0.3）", table)
        assertFalse(invalid.valid)
        assertEquals("指定の範囲", invalid.range.name)
        assertEquals(custom.lastValidBounds, invalid.lastValidBounds)
        assertTrue(invalid.source.endsWith("に置く。\r\n青い円を置く。"))
        val returned = custom.update("（横0〜1/3、縦0〜1/3）", table)
        assertEquals(matched.source, returned.source)
        assertTrue(displayDdlRanges(returned.source, table).spans.single().folded)
    }

    @Test
    fun customNamesReturnToTheirOpenedWordsAfterPassingATableRange() {
        val source = "月のあたり（横0〜0.5、縦0〜2/3）に、赤い円を置く。"
        val editor = DdlRangeEdit.open(source, ddlNamedRanges(source, table).single())
        val matched = editor.update("（横0〜1/3、縦0〜1/3）", table)
        assertEquals("左上に、赤い円を置く。", displayDdlRanges(matched.source, table).text)
        val returned = matched.update(editor.numbers, table)
        assertEquals(source, returned.source)
        assertTrue(returned.valid)
        assertFalse(displayDdlRanges(returned.source, table).spans.single().folded)
    }

    @Test
    fun englishTableNamesBecomeTheChosenPlaceAndReturnWhenTheNumbersMatch() {
        val source = "Place a red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val editor = DdlRangeEdit.open(source, ddlNamedRanges(source, table).single())
        val custom = editor.update("(horizontal 0 to 0.5, vertical 0 to 2/3)", table)
        assertEquals("Place a red circle at the chosen place (horizontal 0 to 0.5, vertical 0 to 2/3).", custom.source)
        assertTrue(custom.valid)
        assertEquals(custom.source, displayDdlRanges(custom.source, table).text)
        assertFalse(displayDdlRanges(custom.source, table).spans.single().folded)
        val returned = custom.update(editor.numbers, table)
        assertEquals(source, returned.source)
        assertEquals("Place a red circle at the bottom right.", displayDdlRanges(returned.source, table).text)
    }

    @Test
    fun japaneseHyphensWorkInTheRangeEditor() {
        val source = "右下（横2/3〜1、縦2/3〜1）に、赤い円を置く。"
        val editor = DdlRangeEdit.open(source, ddlNamedRanges(source, table).single())
        val expected = table.ranges.single { it.key == "cell-12" }.bounds
        val halfWidth = editor.update("（横1/3-2/3、縦2/3〜1）", table)
        assertTrue(halfWidth.valid)
        assertEquals(expected, halfWidth.lastValidBounds)
        assertEquals("下中央（横1/3-2/3、縦2/3〜1）に、赤い円を置く。", halfWidth.source)
        assertEquals("下中央に、赤い円を置く。", displayDdlRanges(halfWidth.source, table).text)
        val fullWidth = editor.update("（横1/3－2/3、縦2/3－1）", table)
        assertTrue(fullWidth.valid)
        assertEquals(expected, fullWidth.lastValidBounds)
        assertEquals("下中央に、赤い円を置く。", displayDdlRanges(fullWidth.source, table).text)
    }

    @Test
    fun englishHyphensWorkInTheRangeEditorAndTildeStaysInvalid() {
        val source = "Place a red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val editor = DdlRangeEdit.open(source, ddlNamedRanges(source, table).single())
        val expected = table.ranges.single { it.key == "cell-12" }.bounds
        val compact = editor.update("(horizontal 1/3-2/3, vertical 2/3–1)", table)
        assertTrue(compact.valid)
        assertEquals(expected, compact.lastValidBounds)
        assertEquals("Place a red circle at the bottom center (horizontal 1/3-2/3, vertical 2/3–1).", compact.source)
        assertEquals("Place a red circle at the bottom center.", displayDdlRanges(compact.source, table).text)

        val spaced = editor.update("(horizontal 1/3 - 2/3, vertical 2/3 – 1)", table)
        assertTrue(spaced.valid)
        assertEquals(expected, spaced.lastValidBounds)
        assertEquals("Place a red circle at the bottom center.", displayDdlRanges(spaced.source, table).text)
        val to = editor.update("(horizontal 1/3 to 2/3, vertical 2/3 to 1)", table)
        assertTrue(to.valid)
        assertEquals(expected, to.lastValidBounds)

        val tilde = compact.update("(horizontal 1/3~2/3, vertical 2/3~1)", table)
        assertFalse(tilde.valid)
        assertEquals(expected, tilde.lastValidBounds)
        assertNull(rangeNumbersBounds(tilde.numbers, "en"))
    }

    @Test
    fun olderBindingsLeaveThePlainDisplayUsable() {
        val binding = object : SharedPipelineBinding {
            override fun versionReport() = "{}"
            override fun step(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray) = byteArrayOf()
            override fun canvasRegistry() = "{}"
            override fun resolvePalette(inputBytes: ByteArray) = byteArrayOf()
            override fun resolveMacroCatalog(inputBytes: ByteArray) = byteArrayOf()
            override fun renderSaved(inputBytes: ByteArray) = byteArrayOf()
        }
        val source = "右下（横2/3〜1、縦2/3〜1）に、円を置く。"
        assertEquals(source, displayDdlRanges(source, CompositionRangeTable.load(binding::compositionRanges)).text)
        assertEquals(source, displayDdlRanges(source, CompositionRangeTable.load { throw UnsatisfiedLinkError() }).text)
    }

    @Test
    fun theFrameFollowsTheFittedAndRotatedImageInsteadOfItsLetterbox() {
        val bounds = table.ranges.first().bounds
        // A wide work rotated clockwise is a tall 200×400 bitmap centered in a 400×400 box.
        val frame = rangeFrame(bounds, 400f, 400f, 200f, 400f, 90)
        assertEquals(100f, frame.left, 0.001f)
        assertEquals(400f * 2 / 3, frame.top, 0.001f)
        assertEquals(100f + 200f / 3, frame.right, 0.001f)
        assertEquals(400f, frame.bottom, 0.001f)
    }
}
