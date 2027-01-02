package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.home.filterAndSortLibraryItems
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppMenuNavigationTest {

    private fun appSource(): String {
        var file = File("src/main/java/app/inku/mobile/ui/InkuApp.kt")
        if (!file.isFile) file = File("app/src/main/java/app/inku/mobile/ui/InkuApp.kt")
        assertTrue("InkuApp.kt must exist", file.isFile)
        return file.readText()
    }

    @Test
    fun libraryIsTheDefaultTab() {
        assertEquals("default startup tab is History (Library)", AppTab.History, InkuUiState().tab)
    }

    @Test
    fun libraryFilterAndSortPreservesOrderAndStarredFilter() {
        val older = HistoryListItem(
            id = "a1", createdAt = 100L, updatedAt = 100L, originalInput = "alpha",
            normalizedDdl = null, stage1Model = null, stage2Model = null,
            renderHash = null, renderHashShort = "", colorCatalogId = null, canvasAspect = null,
            starred = true, trashed = false, thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null,
        )
        val newer = older.copy(id = "b2", createdAt = 200L, updatedAt = 200L, originalInput = "beta", starred = false)
        val source = listOf(newer, older)

        assertEquals(listOf("b2", "a1"), filterAndSortLibraryItems(source, "", false, HistorySortOrder.NewestFirst).map { it.id })
        assertEquals(listOf("a1", "b2"), filterAndSortLibraryItems(source, "", false, HistorySortOrder.OldestFirst).map { it.id })
        assertEquals(listOf("a1"), filterAndSortLibraryItems(source, "", true, HistorySortOrder.NewestFirst).map { it.id })
        assertEquals(listOf("b2"), filterAndSortLibraryItems(source, "beta", false, HistorySortOrder.NewestFirst).map { it.id })
    }

    @Test
    fun cameraUsesSystemTakePictureOnlyWithoutInAppCameraOrDevelopmentSurface() {
        val source = appSource()
        assertFalse("the fire-and-forget camera skeleton must be removed", source.contains("MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA"))
        assertTrue("camera action must receive a full-image result", source.contains("ActivityResultContracts.TakePicture"))
        assertTrue("the result contract must be registered by Compose", source.contains("rememberLauncherForActivityResult"))
        assertFalse("in-app CameraX capture is retired in favor of system camera", source.contains("InAppCameraCapture("))
        assertFalse("camera development card overlay is retired", source.contains("CameraDevelopmentSurface(state, viewModel)"))
    }

    @Test
    fun studioProvidesThreeInputTabsForWriteImageAndBatch() {
        assertEquals(listOf(ComposeMode.Write, ComposeMode.Image, ComposeMode.Batch), ComposeMode.entries)
    }
}
