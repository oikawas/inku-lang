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

    private fun libraryHomeSource(): String {
        var file = File("src/main/java/app/inku/mobile/ui/home/LibraryHome.kt")
        if (!file.isFile) file = File("app/src/main/java/app/inku/mobile/ui/home/LibraryHome.kt")
        assertTrue("LibraryHome.kt must exist", file.isFile)
        return file.readText()
    }

    @Test
    fun libraryIsTheRootShellWithoutPersistentBottomNav() {
        val app = appSource()
        val home = libraryHomeSource()

        assertEquals("default startup tab is History (Library)", AppTab.History, InkuUiState().tab)
        assertFalse("persistent bottom bar is removed from Scaffold", app.contains("BottomNavigationBar(state.tab"))
        assertTrue("library home opens quick draw sheet from bottom draw bar", home.contains("viewModel.openQuickDrawSheet()"))
        assertTrue("library home launches camera directly", home.contains("viewModel::requestCameraCaptureDirect"))
        assertTrue("library home opens settings from header", home.contains("AppTab.Settings"))
        assertTrue("library home uses 3-column photo grid", home.contains("GridCells.Fixed(3)"))
        assertTrue("library home keeps workpack import entry", home.contains("historyWorkPackImport"))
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
        val source = appSource()
        assertEquals(listOf(ComposeMode.Write, ComposeMode.Image, ComposeMode.Batch), ComposeMode.entries)
        assertTrue("Studio renders 3-tab input switcher", source.contains("StudioInputTabs("))
        assertTrue("Studio renders ImageDrawPanel for Image tab", source.contains("ImageDrawPanel("))
    }
}
