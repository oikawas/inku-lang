package app.inku.mobile.ui.camera

import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test

class CameraCaptureStateTest {

    @Test
    fun captureStateDistinguishesEveryVisiblePhase() {
        var source = File("src/main/java/app/inku/mobile/ui/camera/CameraCaptureState.kt")
        if (!source.isFile) source = File("app/src/main/java/app/inku/mobile/ui/camera/CameraCaptureState.kt")
        assertTrue("CameraCaptureState.kt must exist", source.isFile)

        val text = source.readText()
        // The development card's phases went with the card (2026-11-28); a
        // capture is drawn in the image tab with its own progress.
        listOf(
            "Capturing",
            "ReadyToEdit",
            "Failed",
        ).forEach { state ->
            assertTrue("missing camera state $state", text.contains(state))
        }
    }
}
