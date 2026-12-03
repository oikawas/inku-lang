package app.inku.mobile.ui.export

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ExtendedExportsTest {
    @Test
    fun contactSheetLayoutScalesColumnsAndCapsAt24() {
        val single = computeContactSheetLayout(1)
        assertEquals(1, single.columns)
        assertEquals(1, single.rows)

        val four = computeContactSheetLayout(4)
        assertEquals(2, four.columns)
        assertEquals(2, four.rows)

        val nine = computeContactSheetLayout(9)
        assertEquals(3, nine.columns)
        assertEquals(3, nine.rows)

        val capped = computeContactSheetLayout(40)
        assertEquals(4, capped.columns)
        assertEquals(6, capped.rows)
    }

    @Test
    fun manifestRegistersInkupackActionViewIntentFilter() {
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains("android.intent.action.VIEW"))
        assertTrue(manifest.contains(".inkupack"))
    }

    @Test
    fun workPackExportSupportsBulkManyAndExportSheetHasShareCard() {
        val exportSource = File("src/main/java/app/inku/mobile/data/workpack/WorkPackExport.kt").readText()
        assertTrue(exportSource.contains("suspend fun many("))
        val appSource = File("src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        assertTrue(appSource.contains("onExportShareCard"))
        assertTrue(appSource.contains("clipboardImageHeight"))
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
        val body = source.substring(start, source.indexOf("internal suspend fun shareContactSheetPng"))
        assertTrue(body.contains("composeShareCardSvg(item.displaySvg, shareCardHeadnote(item), seal = true)"))
        assertTrue(body.contains("ensureShareCardFont(context)"))
        assertTrue(body.contains("Dispatchers.IO"))
        assertTrue(!body.contains("Canvas"))
        assertTrue(body.contains("inku-card-"))
    }
}
