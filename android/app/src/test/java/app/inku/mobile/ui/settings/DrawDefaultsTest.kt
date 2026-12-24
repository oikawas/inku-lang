package app.inku.mobile.ui.settings

import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.ui.DrawRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DrawDefaultsTest {
    @Test fun placementDefaultsAreIndependentAndNeverReplaceEarlierChoices() {
        val old = DrawDefaultsState.fromJson("""{"describe":{"draw_route":"Stages","render_wild":true,"placement":"numbers"},
            "batch_text":{"kotei":true},"image":{"placement":"unknown"}}""")
        assertEquals(PositionNotation.Words, DrawDefaultsState.fromJson(null).describe.placement)
        assertEquals(PositionNotation.Numbers, old.describe.placement)
        assertEquals(PositionNotation.Words, old.batchText.placement)
        assertEquals(PositionNotation.Words, old.image.placement)
        val changed = old.withPurpose(DrawDefaultPurpose.BatchText, old.batchText.copy(placement = PositionNotation.Numbers))
        val restored = DrawDefaultsState.fromJson(changed.toJson())
        assertEquals(changed, restored)
        assertTrue(restored.batchText.kotei)
        assertTrue(restored.describe.renderWild)
        assertEquals(DrawRoute.Stages, restored.describe.drawRoute)
        assertEquals(PositionNotation.Words, DrawDefaultsState.defaultFor(DrawDefaultPurpose.BatchText).placement)
    }


    @Test
    fun defaultsUseMatchImageForImagePurposes() {
        val defaults = DrawDefaultsState()
        assertEquals(CanvasAspects.DEFAULT_ID, defaults.describe.canvasAspect)
        assertEquals(SketchMode.On, defaults.describe.sketchMode)
        assertEquals(IMAGE_CANVAS_MATCH_ID, defaults.image.canvasAspect)
        assertEquals(SketchMode.Off, defaults.image.sketchMode)
        assertEquals(IMAGE_CANVAS_MATCH_ID, defaults.batchImage.canvasAspect)
    }

    @Test
    fun jsonRoundTripPreservesAllFourPurposes() {
        val original = DrawDefaultsState(
            describe = DrawDefaultEntry(
                drawRoute = DrawRoute.Stages,
                sketchMode = SketchMode.Off,
                descriptionComposition = true,
                kotei = true,
                renderWild = true,
                catalogId = CatalogSelection.AUTO_ID,
                canvasAspect = "square",
                modelId = "openai:gpt-5",
            ),
            image = DrawDefaultEntry(
                drawRoute = DrawRoute.ReadAndDraw,
                sketchMode = SketchMode.Off,
                descriptionComposition = false,
                renderWild = true,
                catalogId = "ink_season",
                canvasAspect = IMAGE_CANVAS_MATCH_ID,
                modelId = "gemini:gemini-2.5-pro",
            ),
            batchText = DrawDefaultEntry(
                drawRoute = DrawRoute.ReadAndDraw,
                sketchMode = SketchMode.On,
                descriptionComposition = false,
                renderWild = false,
                catalogId = "default",
                canvasAspect = "square",
                modelId = "",
            ),
            batchImage = DrawDefaultEntry(
                drawRoute = DrawRoute.ReadAndDraw,
                sketchMode = SketchMode.Off,
                descriptionComposition = false,
                renderWild = false,
                catalogId = "moss_bark",
                canvasAspect = "square",
                modelId = "anthropic:claude-sonnet-4-5",
            ),
        )

        val restored = DrawDefaultsState.fromJson(original.toJson())
        assertEquals(original, restored)
        assertTrue(DrawDefaultPurpose.Image.isImageBased)
        assertTrue(DrawDefaultPurpose.BatchImage.isImageBased)
        assertFalse(DrawDefaultPurpose.Describe.isImageBased)
        assertFalse(DrawDefaultPurpose.BatchText.isImageBased)
    }

    /** P9 (2026-12-06): the process words are off by default, and a saved default without the key reads off. */
    @Test
    fun processWordsAreOffByDefaultAndAMissingKeyReadsOff() {
        assertFalse(DrawDefaultsState().describe.kotei)
        assertFalse(DrawDefaultsState().batchText.kotei)
        val saved = """{"describe":{"draw_route":"Stages","sketch_mode":"off","description_composition":true,"render_wild":true}}"""
        val restored = DrawDefaultsState.fromJson(saved)
        assertFalse(restored.describe.kotei)
        assertEquals(DrawRoute.Stages, restored.describe.drawRoute)
        assertTrue(restored.describe.renderWild)
        val on = DrawDefaultsState().withPurpose(DrawDefaultPurpose.BatchText, DrawDefaultEntry(kotei = true))
        assertTrue(DrawDefaultsState.fromJson(on.toJson()).batchText.kotei)
        assertFalse(DrawDefaultsState.fromJson(on.toJson()).describe.kotei)
    }

    @Test
    fun invalidJsonFallsBackToDefaults() {
        val restored = DrawDefaultsState.fromJson("{not-valid-json")
        assertEquals(DrawDefaultsState(), restored)
    }

    @Test
    fun resolveImageCanvasAspectMatchesNearestWhenConfigured() {
        assertEquals("square", resolveImageCanvasAspect(IMAGE_CANVAS_MATCH_ID, "square"))
        assertEquals("square", resolveImageCanvasAspect("square", "square"))
    }

    /** The core's reviewed defaults, field by field; the model of a new device is `coreDrawDefaultModel`'s. */
    @Test
    fun aDeviceThatSavedNothingStartsFromTheReleasedDefaults() {
        val tabs = org.json.JSONObject(app.inku.mobile.data.db.productFile("core/crates/inku-pipeline/data/release-defaults.json").readText()).getJSONObject("tabs")
        val start = DrawDefaultsState.fromJson(null)
        assertEquals(start, DrawDefaultsState.fromJson(" "))
        for ((purpose, tab) in listOf(DrawDefaultPurpose.Describe to "describe", DrawDefaultPurpose.Image to "image",
            DrawDefaultPurpose.BatchText to "batch_text", DrawDefaultPurpose.BatchImage to "batch_image")) {
            val released = tabs.getJSONObject(tab)
            val entry = start.forPurpose(purpose)
            assertEquals(entry, DrawDefaultsState.defaultFor(purpose))
            assertEquals("read_and_draw", released.getString("route"))
            assertEquals(DrawRoute.ReadAndDraw, entry.drawRoute)
            assertEquals(tab, released.getString("sketch") == "on", entry.sketchMode == SketchMode.On)
            assertEquals(tab, released.getString("composition") == "on", entry.descriptionComposition)
            assertEquals(tab, released.getString("kotei") == "on", entry.kotei)
            assertEquals(tab, released.getString("wild") == "on", entry.renderWild)
            assertEquals(tab, released.getString("placement") == "words", entry.placement == PositionNotation.Words)
            assertEquals("auto", released.getJSONObject("catalog").getString("mode"))
            assertEquals(CatalogSelection.AUTO_ID, entry.catalogId)
            assertEquals(released.getString("canvas_aspect").let { if (it == "image") IMAGE_CANVAS_MATCH_ID else it }, entry.canvasAspect)
            assertEquals("", entry.modelId)
        }
    }

    @Test
    fun defaultsAlreadySavedKeepTheirMeaning() {
        val whole = DrawDefaultsState().toJson()
        assertEquals(DrawDefaultsState(), DrawDefaultsState.fromJson(whole))
        // An older form without these fields has always meant no composition and the default colours.
        val part = DrawDefaultsState.fromJson("""{"describe":{"kotei":true}}""")
        assertEquals(DrawDefaultsState().describe.copy(kotei = true), part.describe)
        assertEquals(DrawDefaultsState().image, part.image)
        assertEquals(DrawDefaultsState(), DrawDefaultsState.fromJson("{}"))
        assertEquals(DrawDefaultsState(), DrawDefaultsState.fromJson("{broken"))
    }
}
