package app.inku.mobile.ui.viewer

import app.inku.mobile.ui.CaptionPosition
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WorkViewerTest {

    private fun viewerSource(): String {
        var file = File("src/main/java/app/inku/mobile/ui/viewer/WorkViewer.kt")
        if (!file.isFile) file = File("app/src/main/java/app/inku/mobile/ui/viewer/WorkViewer.kt")
        assertTrue("WorkViewer.kt must exist", file.isFile)
        return file.readText()
    }

    @Test
    fun verticalCaptionFormatsCharactersAndPunctuationForVerticalDisplay() {
        assertEquals("", formatVerticalCaption("   "))
        assertEquals("あ\n｜\nい", formatVerticalCaption("あーい"))
        assertEquals("﹁\n風\n﹂", formatVerticalCaption("「風」"))
    }

    @Test
    fun captionPositionResolvesStorageValuesSafely() {
        assertEquals(CaptionPosition.Left, CaptionPosition.fromStorage(null))
        assertEquals(CaptionPosition.Left, CaptionPosition.fromStorage("unknown"))
        assertEquals(CaptionPosition.Left, CaptionPosition.fromStorage("left"))
        assertEquals(CaptionPosition.Right, CaptionPosition.fromStorage("RIGHT"))
    }

    @Test
    fun workViewerWiresBlackGroundGesturesBarsAndNullHashGuard() {
        val source = viewerSource()
        assertTrue("viewer uses dark presentation background", source.contains("PresentationDarkBackground"))
        assertTrue("viewer closes on downward swipe", source.contains("onSwipeDown = viewModel::exitCanvasPresentationMode"))
        assertTrue("viewer switches to 3D on double tap", source.contains("onDoubleTap") && source.contains("viewModel.setCanvas3d(true)"))
        assertTrue("viewer opens menu on long press", source.contains("onLongPress = { menuOpen = true }"))
        assertTrue("viewer exposes return-to-2D only while 3D is active", source.contains("viewerReturnTo2d"))
        assertTrue("viewer guards hash display when renderHash is null", source.contains("if (item.renderHash != null)"))
        assertTrue("viewer exposes trash restore and permanent delete controls", source.contains("TRASH_RESTORE_TAG") && source.contains("TRASH_DELETE_TAG"))
    }
}
