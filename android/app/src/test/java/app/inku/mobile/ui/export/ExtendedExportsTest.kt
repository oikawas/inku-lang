package app.inku.mobile.ui.export

import app.inku.mobile.data.db.HistoryItemEntity
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ExtendedExportsTest {
    @Test
    fun pngExportRejectsMissingOrUnknownCanvasBeforeRasterizing() {
        app.inku.mobile.data.model.installCanvasRegistryForJvmTest()
        assertEquals(2.0 / 3.0, app.inku.mobile.data.model.canvasRatioForExport("oban"), 0.00001)
        for (invalid in listOf(null, "", "unknown-format")) {
            try {
                app.inku.mobile.data.model.canvasRatioForExport(invalid)
                org.junit.Assert.fail("invalid canvas must be refused")
            } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
                assertEquals("unknown_canvas_format", failure.detail)
                assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.exportInvalidCanvas, failure.message)
            }
        }
    }

    @Test
    fun contactSheetLoadingStopsAfter24ExistingWorks() = runBlocking {
        val existingIds = (1..25).map { "work-$it" }
        val ids = existingIds.toMutableList().apply { add(5, "missing") }
        val requested = mutableListOf<String>()
        val works = loadContactSheetWorks(ids) { id ->
            requested.add(id)
            if (id == "missing") null else contactSheetWork(id)
        }

        assertEquals(existingIds.take(24), works.map { it.id })
        assertEquals(ids.dropLast(1), requested)
    }

    private fun contactSheetWork(id: String) = HistoryItemEntity(
        id = id,
        createdAt = 1,
        updatedAt = 1,
        originalInput = "",
        normalizedDdl = null,
        scoreJson = "{}",
        displaySvg = "<svg/>",
        stage1Model = null,
        stage2Model = null,
        renderMetadataJson = "{}",
        renderHash = null,
        renderHashShort = "",
        colorCatalogId = null,
        canvasAspect = null,
        starred = false,
        trashed = false,
        elapsedMs = null,
        tokenMetadataJson = null,
    )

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
