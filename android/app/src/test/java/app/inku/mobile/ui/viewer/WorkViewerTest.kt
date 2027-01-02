package app.inku.mobile.ui.viewer

import app.inku.mobile.ui.CaptionPosition
import app.inku.mobile.data.model.installCanvasRegistryForJvmTest
import org.junit.Assert.assertEquals
import org.junit.Test

class WorkViewerTest {

    @Test
    fun viewerRefusesMissingAndUnknownCanvasWithoutGuessing() {
        installCanvasRegistryForJvmTest()
        assertEquals(null, workViewerCanvasRatio(null))
        assertEquals(null, workViewerCanvasRatio("unknown-format"))
        assertEquals(2f / 3f, workViewerCanvasRatio("oban")!!, 0.0001f)
        assertEquals(9f / 5f, workViewerCanvasRatio("pixel9_landscape_safe")!!, 0.0001f)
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
}
