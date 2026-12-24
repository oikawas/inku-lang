package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneSeriesStrings
import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** What a tile of a series says it changed, and what its menu offers. */
class PhoneSeriesLabelsTest {
    private fun detail(kind: String, metadata: String, language: UiLanguage = UiLanguage.Ja, model: String? = "openai:a"): String? {
        val item = HistoryListItem(id = "w", createdAt = 1, updatedAt = 1, originalInput = "雪の朝", normalizedDdl = null, stage1Model = model, stage2Model = model,
            renderHash = null, renderHashShort = "", colorCatalogId = null, canvasAspect = null, starred = false, trashed = false,
            thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null)
        return phoneSeriesDetail(PhoneSeriesWork(item, "p", kind, metadata), PhoneTileTitle("雪の朝", isWords = true), { "name of $it" },
            PhoneCompositionNames(NativePipelineBridge.compositionNames(), language.code), if (language.isEnglish) InkuStringsEn else InkuStringsJa, phoneSeriesStrings(language))
    }

    @Test
    fun everyToolOfNowIsNamedAsTheCoreNamesIt() {
        val labels = JSONObject(File(System.getProperty("inku.phoneSeriesChoices")!!).readText()).getJSONArray("tool_labels")
        val now = SaijikiGenerated.CATEGORIES.first { it.key == "tezawari" }.wordsJa
        val rows = (0 until labels.length()).map(labels::getJSONObject)
        assertEquals("the retired ones stand after them", now, rows.take(now.size).map { it.getString("ja") })
        rows.forEachIndexed { index, row ->
            val metadata = JSONObject().put("tools", JSONObject().put("0", row.getString("value")))
            assertEquals(row.getString("ja").takeIf { index < now.size }, phoneToolNames(metadata, english = false))
            assertEquals(row.getString("en").takeIf { index < now.size }, phoneToolNames(metadata, english = true))
        }
    }

    @Test
    fun aTileNamesWhatItsEdgeRecorded() {
        assertEquals("チョーク・鉛筆", detail("tool_change", """{"tools":{"10":"pencil","2":"chalk","3":"chalk"}}"""))
        assertEquals("雪の朝", detail("description_edit", "{}"))
        assertEquals("name of openai:a", detail("model_comparison", "{}"))
        assertNull(detail("model_comparison", "{}", model = null))
        assertEquals("月: 置き場の外 → 中心", detail("layout_change", """{"place":{"title":"月","at":"center"}}"""))
        assertEquals("moon: Upper third → Center", detail("layout_change", """{"place":{"title":"moon","at_from":"third_top","at":"center"}}""", UiLanguage.En))
        assertNull(detail("layout_change", """{"composition_seed":3}"""))
        assertEquals("Thesis: — → abcdefghijklmn…", detail("composition_form_change", """{"thesis_to":"abcdefghijklmnop"}""", UiLanguage.En)?.replaceBefore(":", "Thesis"))
        val names = PhoneCompositionNames(NativePipelineBridge.compositionNames(), "ja")
        assertEquals("${InkuStringsJa.compositionMainLaw}: ${names.law("B1")} → ${names.law("B2")}", detail("composition_form_change", """{"main_law_from":"B1","main_law_to":"B2"}"""))
        assertNull(detail("catalog_change", """{"catalog_id_to":"x"}"""))
        assertNull(detail("tool_change", "not json"))
        assertEquals(listOf("catalog_change", "catalog_change", "tool_change", null),
            listOf("catalog_change", "color_arrangement_change", "tool_change", null).map(::phoneSeriesKind))
    }

    @Test
    fun theWindowsNeedWordsThatAreNotHeldByTheirInstructions() {
        fun work(source: String?, input: String = "") = HistoryItemEntity(id = "w", createdAt = 1, updatedAt = 1, originalInput = input, sourceText = source,
            normalizedDdl = "", scoreJson = "{}", displaySvg = "", stage1Model = null, stage2Model = null, renderMetadataJson = "{}", renderHash = "",
            renderHashShort = "", colorCatalogId = null, canvasAspect = null, starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        val all = PhoneRefineKind.entries.toSet()
        assertEquals(PhoneRefineKind.entries, phoneRefineKinds(work("雪"), locked = false, all))
        assertEquals(PhoneRefineKind.entries, phoneRefineKinds(work(null, "雪"), locked = false, all))
        assertEquals(emptyList<PhoneRefineKind>(), phoneRefineKinds(work("雪"), locked = true, all))
        assertEquals(emptyList<PhoneRefineKind>(), phoneRefineKinds(work(" ", "雪"), locked = false, all))
        assertEquals("a kind without a window is not offered", listOf(PhoneRefineKind.Words), phoneRefineKinds(work("雪"), locked = false, setOf(PhoneRefineKind.Words)))
    }

    @Test
    fun aShortageSaysWhichWay() {
        assertNull(phoneShortage(3, 3, tried = false))
        assertEquals(PhoneSeriesNotice.AllDrawn, phoneShortage(2, 3, tried = false))
        assertEquals(PhoneSeriesNotice.AllDrawn, phoneShortage(0, 3, tried = true))
        assertEquals(PhoneSeriesNotice.Nothing, phoneShortage(0, 3, tried = false))
        val texts = phoneSeriesStrings(UiLanguage.Ja)
        assertEquals("替えられる色がありません", phoneSeriesNoticeText(PhoneSeriesNotice.Nothing, "catalog_change", InkuStringsJa, texts))
        assertEquals("替えられる筆致がありません", phoneSeriesNoticeText(PhoneSeriesNotice.Nothing, "tool_change", InkuStringsJa, texts))
        assertEquals("a reason", phoneSeriesNoticeText(PhoneSeriesNotice.Failed("a reason"), "tool_change", InkuStringsJa, texts))
    }
}
