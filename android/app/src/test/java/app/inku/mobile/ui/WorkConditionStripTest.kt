package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** I-730 (2026-12-07): the strip above the canvas, Web's, and its catalog fallback mark. */
class WorkConditionStripTest {

    private val fellBackContext = JSONObject(
        """{"config":{"compiler":{"host":{"catalog_mode":"auto_fallback_default","resolved_catalog_id":"default"}}}}""",
    )

    @Test
    fun theRecordIsTheColumnsUnderTheCoresNamesWithTheResolvedMode() {
        val record = workConditionRecord(item(), fellBackContext)
        assertEquals("read_and_draw", record.getString("draw_route"))
        assertEquals("1", record.getString("sketch_requested"))
        assertEquals("0", record.getString("composition_requested"))
        assertEquals("1", record.getString("render_wild"))
        assertEquals("auto", record.getString("catalog_mode"))
        assertEquals("default", record.getString("render_color_catalog_id"))
        assertEquals("square", record.getString("render_canvas_aspect_id"))
        assertEquals("auto_fallback_default", record.getString("resolved_catalog_mode"))
        assertFalse(record.has("image_ddl"))
        assertFalse(record.has("kotei_requested"))
        val image = workConditionRecord(item(), JSONObject(fellBackContext.toString()).put("image_ddl", JSONObject()))
        assertTrue(image.getJSONObject("image_ddl").length() == 0)
        assertFalse(workConditionRecord(item(), null).has("resolved_catalog_mode"))
        assertNull(savedResolvedCatalogMode(JSONObject("{}")))
    }

    @Test
    fun theCoreMarksOnlyARequestedAutomaticChoiceThatFellBack() {
        assertTrue(catalogFellBack(workConditionOptions(item(), fellBackContext)))
        val image = JSONObject(fellBackContext.toString()).put("image_ddl", JSONObject())
        assertTrue(catalogFellBack(workConditionOptions(item(), image)))
        assertFalse(catalogFellBack(workConditionOptions(item(), null)))
        assertFalse(catalogFellBack(workConditionOptions(item().copy(catalogMode = "fixed"), fellBackContext)))
        val selected = JSONObject("""{"config":{"compiler":{"host":{"catalog_mode":"auto_selected"}}}}""")
        assertFalse(catalogFellBack(workConditionOptions(item(), selected)))
    }

    @Test
    fun theStripFollowsWebsOrderAndSaysAnAutomaticChoiceFellBack() {
        val options = JSONObject(
            """{"route":"read_and_draw","sketch":"on","composition":"off","kotei":null,"wild":"off",
               "catalog":{"id":"default","mode":"auto","fallback":true},"canvas_aspect":"square",
               "models":{"stage1":"anthropic:claude-sonnet-5-5","stage2":"anthropic:claude-sonnet-5-5"}}""",
        )
        val rows = workConditionRows(options, image = false, strings = InkuStringsJa, catalogName = { "inku Default" })
        assertEquals(WORK_CONDITION_ORDER - "placement", rows.map { it.key })
        assertEquals("inku Default (自動に失敗し、既定)", rows.first { it.key == "catalog" }.text)
        assertEquals("言葉で描く", rows.first { it.key == "route" }.text)
        assertEquals("anthropic:claude-sonnet-5-5", rows.first { it.key == "models" }.text)
        assertEquals("構図・法則・配色", rows.first { it.key == "composition" }.label)
        assertEquals("オフ", rows.first { it.key == "composition" }.text)
        // Web: the sketch is its state, then (On/Off); a missing state is "Not recorded", not Off.
        assertEquals("記録なし (オン)", rows.first { it.key == "sketch" }.text)
        assertEquals("通した (オン)", workConditionRows(options, false, InkuStringsJa, true, "supplemented").first { it.key == "sketch" }.text)
        assertEquals("No answer (On)", workConditionRows(options, false, InkuStringsEn, false, "fallback").first { it.key == "sketch" }.text)
        // Two stages with different models are two lines, as on Web.
        val split = JSONObject(options.toString()).put("models", JSONObject().put("stage1", "openai:a").put("stage2", "openai:b"))
        assertEquals("解釈 openai:a\n描画 openai:b", workConditionRows(split, false, InkuStringsJa).first { it.key == "models" }.text)
        val half = JSONObject(options.toString()).put("models", JSONObject().put("stage1", "openai:a").put("stage2", JSONObject.NULL))
        assertEquals("解釈 openai:a\n描画 -", workConditionRows(half, false, InkuStringsJa).first { it.key == "models" }.text)
        assertEquals(
            "inku Default (auto failed, default)",
            workConditionRows(options, false, InkuStringsEn, catalogName = { "inku Default" }).first { it.key == "catalog" }.text,
        )
        options.getJSONObject("catalog").remove("fallback")
        assertEquals("inku Default (記述から自動選択)", workConditionRows(options, false, InkuStringsJa, catalogName = { "inku Default" }).first { it.key == "catalog" }.text)
        val image = workConditionRows(options.put("models", JSONObject().put("vision", "openai:v")), true, InkuStringsJa)
        assertEquals(listOf("canvas_aspect", "models", "catalog", "wild"), image.map { it.key })
        assertEquals("画像を読むモデル", image.first { it.key == "models" }.label)
        assertTrue(workConditionRows(null, false, InkuStringsJa).all { it.text == "N/A" })
        assertEquals("1 KB", workConditionSize("<svg/>"))
        assertEquals("2026/12/7 13:05", workConditionCreated(java.util.GregorianCalendar(2026, 11, 7, 13, 5).timeInMillis, true))
        assertEquals("12/7/2026, 01:05 PM", workConditionCreated(java.util.GregorianCalendar(2026, 11, 7, 13, 5).timeInMillis, false))
    }

    @Test
    fun theCatalogIsNamedAsWebsStripNamesIt() {
        val colors = """{"render_color_map":{"red":"#ff0000"},"render_color_catalog_id":"default"}"""
        assertEquals("inku Default", workConditionCatalogName("default", colors, InkuStringsJa))
        assertEquals("inku Default（当時の色は記録がない）", workConditionCatalogName("default", "{}", InkuStringsJa))
        assertEquals("gone (retired, no record of its colors)", workConditionCatalogName("gone", "{}", InkuStringsEn))
    }

    @Test
    fun theRecordSaysWhyByTheWorksSource() {
        val fell = JSONObject("""{"catalog":{"id":"default","mode":"auto","fallback":true}}""")
        assertEquals("記述からの自動選択に失敗し、既定にした", catalogFallbackNote(fell, false, InkuStringsJa))
        assertEquals("画像からの自動選択に失敗し、既定にした", catalogFallbackNote(fell, true, InkuStringsJa))
        assertEquals("automatic selection from the description failed, so the default was used", catalogFallbackNote(fell, false, InkuStringsEn))
        assertEquals("automatic selection from the image failed, so the default was used", catalogFallbackNote(fell, true, InkuStringsEn))
        assertNull(catalogFallbackNote(JSONObject("""{"catalog":{"id":"default","mode":"auto"}}"""), false, InkuStringsJa))
        assertNull(catalogFallbackNote(JSONObject("""{"catalog":{"id":"default","mode":"fixed","fallback":true}}"""), false, InkuStringsJa))
        assertNull(catalogFallbackNote(null, false, InkuStringsJa))
        // The author's sample: the name, then why; no id in brackets and no "(auto failed, default)".
        fun catalogRow(note: String?) = generationInfoSections(item(), null, note).flatMap { it.rows }
            .first { it.field == GenerationInfoField.ColorCatalog }.value
        assertEquals("inku Default — 記述からの自動選択に失敗し、既定にした", catalogRow("記述からの自動選択に失敗し、既定にした"))
        assertEquals("inku Default — automatic selection from the image failed, so the default was used",
            catalogRow("automatic selection from the image failed, so the default was used"))
        assertEquals(generationInfoColorCatalogValue("{}", "default"), catalogRow(null))
    }

    @Test
    fun theFirstRowNoLongerNamesTheRouteAndTheStripSitsAboveTheCanvas() {
        val source = File("src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        val hero = source.substring(source.indexOf("private fun CanvasHeroCard("), source.indexOf("Surface(", source.indexOf("private fun CanvasHeroCard(")))
        assertFalse(hero.contains("Text(routeLabel"))
        assertTrue(hero.contains("item?.let { WorkConditionStrip(it, savedWorkContext"))
    }

    @Test fun onlyTheRecordedNotationAppearsInConditionsAndWorkInformation() {
        val work = item().copy(drawRoute = "read_and_draw")
        fun context(value: String) = JSONObject("""{"config":{"description_ddl":{"placement":"$value"}}}""")
        fun fields(item: HistoryItemEntity, saved: JSONObject?) = generationInfoSections(item, saved)
            .flatMap { it.rows }.filter { it.field == GenerationInfoField.PositionNotation }
        for ((wire, ja, en) in listOf(Triple("words", "言葉と数", "Words and coordinates"),
            Triple("numbers", "数だけ", "Coordinates only"))) {
            val saved = context(wire)
            for ((strings, label) in listOf(InkuStringsJa to ja, InkuStringsEn to en)) {
                val options = workConditionOptions(work, saved)
                assertEquals(label, workConditionRows(options, false, strings).single { it.key == "placement" }.text)
                assertEquals(label, generationInfoDisplayValue(fields(work, saved).single(), strings))
            }
            assertTrue(fields(work.copy(drawRoute = "stages"), saved).isEmpty())
            assertTrue(fields(work, saved.put("image_ddl", JSONObject())).isEmpty())
        }
        for (saved in listOf(null, JSONObject(), context("unknown"))) {
            assertTrue(fields(work, saved).isEmpty())
            assertFalse(workConditionRows(workConditionOptions(work, saved), false, InkuStringsJa).any { it.key == "placement" })
        }
    }

    private fun item(): HistoryItemEntity = HistoryItemEntity(
        id = "f50a44a7",
        createdAt = 1_796_000_000_000L,
        updatedAt = 1_796_000_000_000L,
        originalInput = "朝日",
        normalizedDdl = null,
        scoreJson = "{}",
        displaySvg = "<svg/>",
        stage1Model = "anthropic:claude-sonnet-5-5",
        stage2Model = "anthropic:claude-sonnet-5-5",
        renderMetadataJson = "{}",
        renderHash = null,
        renderHashShort = "",
        colorCatalogId = "default",
        catalogMode = "auto",
        canvasAspect = "square",
        starred = false,
        trashed = false,
        elapsedMs = null,
        tokenMetadataJson = null,
        renderWild = true,
        drawRoute = "read_and_draw",
        sketchRequested = true,
        compositionRequested = false,
    )
}
