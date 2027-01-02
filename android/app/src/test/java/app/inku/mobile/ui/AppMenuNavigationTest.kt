package app.inku.mobile.ui

import java.io.File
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
    fun cameraUsesSystemTakePictureOnlyWithoutInAppCameraOrDevelopmentSurface() {
        val source = appSource()
        assertFalse("the fire-and-forget camera skeleton must be removed", source.contains("MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA"))
        assertTrue("camera action must receive a full-image result", source.contains("ActivityResultContracts.TakePicture"))
        assertTrue("the result contract must be registered by Compose", source.contains("rememberLauncherForActivityResult"))
        assertFalse("in-app CameraX capture is retired in favor of system camera", source.contains("InAppCameraCapture("))
        assertFalse("camera development card overlay is retired", source.contains("CameraDevelopmentSurface(state, viewModel)"))
    }
}
