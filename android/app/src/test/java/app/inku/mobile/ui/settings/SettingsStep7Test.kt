package app.inku.mobile.ui.settings

import app.inku.mobile.data.db.HistoryListItem
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsStep7Test {

    @Test
    fun recentDrawingLogItemsCapsAtOneHundredNewestFirst() {
        val items = (1..120).map { i ->
            HistoryListItem(
                id = "id-$i",
                createdAt = i.toLong() * 1000L,
                updatedAt = i.toLong() * 1000L,
                originalInput = "input $i",
                normalizedDdl = null,
                stage1Model = "openai:gpt-5",
                stage2Model = "openai:gpt-5",
                renderHash = "hash$i",
                renderHashShort = "h$i",
                colorCatalogId = "default",
                canvasAspect = "square",
                starred = false,
                trashed = false,
                thumbnailPath = null,
                thumbnailWidth = null,
                thumbnailHeight = null,
            )
        }
        val recent = recentDrawingLogItems(items)
        assertEquals(DRAWING_LOG_MAX_ITEMS, recent.size)
        assertEquals("id-120", recent.first().id)
        assertEquals("id-21", recent.last().id)
    }

    @Test
    fun formatElapsedMillisFormatsMillisecondsAndSeconds() {
        assertEquals("-", formatElapsedMillis(null))
        assertEquals("450ms", formatElapsedMillis(450L))
        assertEquals("2.5s", formatElapsedMillis(2500L))
    }

    @Test
    fun thirdPartyNoticesAndSettingsHomeAreWired() {
        assertTrue(THIRD_PARTY_NOTICES.size >= 5)
        var appFile = File("src/main/java/app/inku/mobile/ui/InkuApp.kt")
        if (!appFile.isFile) appFile = File("app/src/main/java/app/inku/mobile/ui/InkuApp.kt")
        val app = appFile.readText()
        assertTrue("SettingsHomePanel includes DrawingLog entry", app.contains("SettingsPane.DrawingLog"))
        assertTrue("VersionInfoPanel includes AboutInkuExtendedSections", app.contains("AboutInkuExtendedSections()"))
        assertTrue("MiscSettingsPanel includes text scale slider", app.contains("Slider("))
        assertTrue("ColorCatalogSelectionDialog uses ModalBottomSheet", app.contains("ModalBottomSheet(onDismissRequest = viewModel::cancelCatalogSelection)"))
    }
}
