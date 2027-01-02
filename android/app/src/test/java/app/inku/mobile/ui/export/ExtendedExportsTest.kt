package app.inku.mobile.ui.export

import app.inku.mobile.data.db.HistoryItemEntity
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ExtendedExportsTest {
    @Test
    fun workPackExportRejectsMissingOrUnknownCanvas() {
        app.inku.mobile.data.model.installCanvasRegistryForJvmTest()
        assertEquals("oban", app.inku.mobile.data.model.canvasAspectForExport("oban"))
        for (invalid in listOf(null, "", "unknown-format")) {
            try {
                app.inku.mobile.data.model.canvasAspectForExport(invalid)
                org.junit.Assert.fail("invalid canvas must be refused")
            } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
                assertEquals("unknown_canvas_format", failure.detail)
                assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.exportInvalidCanvas, failure.message)
            }
        }
    }

    @Test
    fun manifestRegistersInkupackActionViewIntentFilter() {
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains("android.intent.action.VIEW"))
        assertTrue(manifest.contains(".inkupack"))
    }

    @Test
    fun headnoteIsSourceTextWhenNotEmptyOtherwiseOriginalInputUntrimmed() {
        assertEquals(" src \n", shareCardHeadnote(" src \n", "orig"))
        assertEquals(" orig ", shareCardHeadnote("", " orig "))
        assertEquals(" orig ", shareCardHeadnote(null, " orig "))
        assertEquals(" ", shareCardHeadnote(" ", "orig"))
    }

    @Test
    fun shareCardIsComposedByTheCoreAndDrawnWithBundledFontNotByCanvas() {
        val source = File("src/main/java/app/inku/mobile/ui/export/ExtendedExports.kt").readText()
        val start = source.indexOf("internal suspend fun shareWorkCardPng")
        val body = source.substring(start, source.indexOf("private fun sharePngFile"))
        assertTrue(body.contains("composeShareCardSvg(item, cardSettings)"))
        val card = File("src/main/java/app/inku/mobile/ui/export/ShareCard.kt").readText()
        assertTrue(card.contains("shareCardHeadnote(item),\n    seal = settings.seal,"))
        assertTrue(!card.substringAfter("composeShareCardSvg(item: HistoryItemEntity").substringBefore("\n)").contains("title"))
        // The phone's Share hands its settings over.
        assertTrue(File("src/main/java/app/inku/mobile/ui/phone/PhoneShare.kt").readText().contains("it.shareCardSettings"))
        assertTrue(body.contains("ensureShareCardFont(context)"))
        assertTrue(body.contains("Dispatchers.IO"))
        assertTrue(!body.contains("Canvas"))
        assertTrue(body.contains("inku-card-"))
    }

    @Test
    fun theCardStartsWithTheSealAloneAndKeepsWhatWasChosen() {
        assertEquals(ShareCardSettings(seal = true, includeDate = false, includeModel = false), ShareCardSettings.fromJson(null))
        assertEquals(ShareCardSettings(), ShareCardSettings.fromJson("{broken"))
        val chosen = ShareCardSettings(seal = false, includeDate = true, includeModel = true)
        assertEquals(chosen, ShareCardSettings.fromJson(chosen.toJson().toString()))
        assertEquals("1970.01.02", shareCardDate(86_400_000))
        assertEquals("", shareCardDate(0))
        assertEquals("gpt-6.2-sol", shareCardModel("openai:first", " chatgpt:gpt-6.2-sol "))
        assertEquals("first", shareCardModel("openai:first", ""))
        assertEquals("vendor:unknown", shareCardModel(null, "vendor:unknown"))
        assertEquals("", shareCardModel(null, null))
    }
}
