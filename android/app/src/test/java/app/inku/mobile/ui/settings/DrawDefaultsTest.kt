package app.inku.mobile.ui.settings

import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.ui.DrawRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DrawDefaultsTest {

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
}
