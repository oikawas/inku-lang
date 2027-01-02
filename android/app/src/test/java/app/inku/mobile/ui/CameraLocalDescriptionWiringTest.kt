package app.inku.mobile.ui

import java.io.File
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CameraLocalDescriptionWiringTest {

    private fun projectFile(relative: String): File {
        val candidates = listOf(
            File(relative),
            File(relative.removePrefix("app/")),
            File("android", relative),
        )
        return candidates.firstOrNull(File::isFile) ?: candidates.first()
    }

    @Test
    fun cameraUsesOnlyTheSystemCameraInARestrictedCachePath() {
        val app = projectFile("app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        val paths = projectFile("app/src/main/res/xml/file_paths.xml").readText()
        val manifest = projectFile("app/src/main/AndroidManifest.xml").readText()

        // The in-app CameraX capture went with the iPhone parity (2026-11-26,
        // the author's choice): the system camera is the only capture.
        assertFalse(app.contains("InAppCameraCapture("))
        assertTrue(app.contains("ActivityResultContracts.TakePicture"))
        assertFalse(app.contains("MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA"))
        assertTrue(paths.contains("name=\"camera\""))
        assertTrue(paths.contains("path=\"camera/\""))
        // An app that declares CAMERA without holding it cannot start the
        // system camera (ACTION_IMAGE_CAPTURE throws SecurityException), so
        // the declaration goes with the in-app capture that asked for it.
        assertFalse(manifest.contains("android.permission.CAMERA"))
        assertFalse(manifest.contains("READ_MEDIA_IMAGES"))
        assertFalse(manifest.contains("WRITE_EXTERNAL_STORAGE"))
    }

    @Test
    fun phonePhotoIsDeletedEvenWhenDrawingFails() {
        val viewModel = projectFile("app/src/main/java/app/inku/mobile/ui/InkuViewModel.kt").readText()
        val handoff = sourceSection(viewModel, "private fun handPhotoToPhone(", "private fun readinessMessage(")
        val cleanup = sourceSection(handoff, "finally {", "}")
        assertTrue(cleanup.contains("cameraFiles.delete(file)"))
    }

    @Test
    fun cameraPreflightsTheVisionModelAndTheUploadNoticeBeforeEmittingTheCaptureRequest() {
        val viewModel = projectFile("app/src/main/java/app/inku/mobile/ui/InkuViewModel.kt").readText()
        val start = sourceSection(viewModel, "fun requestCameraCaptureDirect()", "fun onCameraCaptureResult")
        val ready = start.indexOf("modelReadinessIssue(visionModelId, providers, assets)")
        val notice = start.indexOf("PendingImageUploadAction.Camera")
        val launch = start.indexOf("launchSystemCameraCapture()")
        val createFile = start.indexOf("cameraFiles.createPendingCapture()")
        val emit = start.indexOf("mutableCameraCaptureRequests.emit")

        assertTrue(ready >= 0)
        assertTrue(notice > ready)
        assertTrue(launch > notice)
        assertTrue(createFile > launch)
        assertTrue(emit > createFile)
    }

    @Test
    fun savingPhaseIsReportedBeforeTheFinalCancellationFenceAndTransaction() {
        val repository = projectFile("app/src/main/java/app/inku/mobile/data/InkuRepository.kt").readText()
        val compose = sourceSection(repository, "suspend fun composeFromDdl", "suspend fun generateDemoPrompt")
        val saving = compose.indexOf("onProgress(ComposeFromDdlProgress.Saving)")
        val fence = compose.indexOf("beforeSave()")
        val save = compose.indexOf("return saveResult(")

        assertTrue(saving >= 0)
        assertTrue(fence > saving)
        assertTrue(save > fence)
    }
}
