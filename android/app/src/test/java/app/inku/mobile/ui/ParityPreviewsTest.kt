package app.inku.mobile.ui

import app.inku.mobile.data.CatalogModel
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.render.RustArtworkRasterizer
import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ParityPreviewsTest {
    private val generated: Map<String, PreviewEntry> by lazy {
        File(requireNotNull(System.getProperty("inku.saijikiPreviews"))).inputStream().use(SaijikiPreviewAssets::parse)
    }

    private fun description(key: String, word: String, language: UiLanguage): String? {
        val category = SaijikiGenerated.CATEGORIES.first { it.key == key }
        val index = category.wordsJa.indexOf(word)
        return (if (language.isEnglish) category.descriptionsEn else category.descriptionsJa)[index]
    }

    @Test fun generatedDescriptionsFollowUiLanguageIncludingRelations() {
        for ((key, word, english) in listOf(Triple("omote", "刷き", "sweep"), Triple("aida", "鏡写し", "mirrored"))) {
            for (ui in UiLanguage.entries) for (ddl in listOf("ja", "en")) {
                val preview = saijikiPreview(key, word, if (ddl == "ja") word else english, ui, ddl, generated)
                assertEquals(description(key, word, ui), preview.effect)
            }
        }
    }

    @Test fun nullDescriptionUsesLocalizedFallback() {
        for (ui in UiLanguage.entries) {
            assertEquals(null, description("ji", "画面比", ui))
            val preview = saijikiPreview("ji", "画面比", "aspect ratio", ui, "en", generated)
            assertEquals(stringsFor(ui).saijikiDescriptionFallback, preview.effect)
            assertEquals("Aspect ratio 16:9.", preview.example)
        }
    }
    @Test fun canvasRatioExampleFollowsTheDdlLanguageInTheGroundGroup() {
        for (uiLanguage in UiLanguage.entries) {
            for (ddlLanguage in listOf("ja", "en")) {
                val preview = saijikiPreview("ji", "画面比", if (uiLanguage.isEnglish) "aspect ratio" else "画面比", uiLanguage, ddlLanguage, generated)
                assertEquals(if (ddlLanguage == "ja") "画面比16:9。" else "Aspect ratio 16:9.", preview.example)
            }
        }
    }

    @Test fun saijikiEffectFollowsUiAndExampleFollowsDdl() {
        val jaUiEnglishDdl = saijikiPreview("omote", "刷き", "sweep", UiLanguage.Ja, "en", generated)
        assertEquals(description("omote", "刷き", UiLanguage.Ja), jaUiEnglishDdl.effect)
        assertEquals(generated.getValue("刷き").exampleEn, jaUiEnglishDdl.example)
        val sweepEn = saijikiPreview("omote", "刷き", "刷き", UiLanguage.En, "ja", generated)
        assertEquals(description("omote", "刷き", UiLanguage.En), sweepEn.effect)
        assertEquals(generated.getValue("刷き").exampleJa, sweepEn.example)
        assertEquals(jaUiEnglishDdl.svg, sweepEn.svg)
    }

    @Test fun everyGeneratedWordUsesItsExampleAndDrawing() {
        // Core's saijiki_previews_fresh.rs holds which words need a drawing; no count here.
        assertTrue(generated.isNotEmpty())
        assertTrue(SaijikiGenerated.CATEGORIES.flatMap { it.wordsJa }.containsAll(generated.keys))
        for ((word, entry) in generated) assertTrue(word, entry.svg.startsWith("<svg viewBox=\"0 0 180 92\""))
        val category = SaijikiGenerated.CATEGORIES.first { it.key != "ji" }
        for ((word, entry) in generated) {
            for (ddl in listOf("ja", "en")) {
                val preview = saijikiPreview(category.key, word, word, UiLanguage.Ja, ddl, generated)
                assertEquals(word, if (ddl == "ja") entry.exampleJa else entry.exampleEn, preview.example)
                assertEquals(word, entry.svg, preview.svg)
            }
        }
    }

    @Test fun jiWordsAndUnknownWordsGetTheGenericLineAndFallbackExample() {
        val ji = saijikiPreview("ji", "メゾチント", "メゾチント", UiLanguage.Ja, "ja", generated)
        assertEquals("メゾチント。", ji.example)
        assertTrue(ji.svg.startsWith("<svg viewBox=\"0 0 180 92\""))
        val unknown = saijikiPreview("omote", "存在しない語", "nonexistent", UiLanguage.En, "en", generated)
        assertEquals("Use \"nonexistent\"", unknown.example)
        assertEquals(ji.svg, unknown.svg)
        // A generated word under "ji" is still not looked up.
        val word = generated.keys.first()
        assertEquals(ji.svg, saijikiPreview("ji", word, word, UiLanguage.Ja, "ja", generated).svg)
    }

    @Test fun everyGeneratedDrawingRasterizesAtTheCardSize() {
        for ((word, entry) in generated) {
            val raster = RustArtworkRasterizer().rasterizeRaw(entry.svg, targetWidth = 432, targetHeight = 184)
            // The drawing is fitted inside 432x184; the few 16:9 ones are narrower.
            assertTrue(word, raster.width in 1..432 && raster.height in 1..184)
            assertTrue(word, raster.width == 432 || raster.height == 184)
        }
    }

    @Test fun recommendationUsesPurposeAndFallsBackToLegacyLevel() {
        val model = app.inku.mobile.data.ModelCatalog.EMPTY.classify(JSONObject().put("id", "test").put("recommendation_llm", 5)
            .put("recommendation_vision", 2).put("recommendation_level", 4))
        assertEquals("★★★", modelRecommendationStars(model, "llm"))
        assertEquals("★☆☆", modelRecommendationStars(model, "vision"))
        assertEquals("★★★", modelRecommendationStars(app.inku.mobile.data.ModelCatalog.EMPTY.classify(
            JSONObject().put("id", "legacy").put("recommendation_level", 4)), "vision"))
    }
}
