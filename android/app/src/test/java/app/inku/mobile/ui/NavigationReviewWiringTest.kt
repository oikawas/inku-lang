package app.inku.mobile.ui

import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The wiring behind the 2026-10-18 navigation review (ANDROID_SPEC). Each of
 * these was a path the screen could reach that ended somewhere the author did
 * not ask to go; the view model needs a device to run, so the wiring is read.
 */
class NavigationReviewWiringTest {
    private fun projectFile(relative: String): File {
        val candidates = listOf(File(relative), File(relative.removePrefix("app/")), File("android", relative))
        return candidates.firstOrNull(File::isFile) ?: candidates.first()
    }

    private val viewModel by lazy { projectFile("app/src/main/java/app/inku/mobile/ui/InkuViewModel.kt").readText() }

    @Test
    fun cameraChecksReadinessBeforeCapture() {
        val start = sourceSection(viewModel, "fun requestCameraCaptureDirect()", "mutableCameraCaptureRequests.emit(")
        val ready = start.indexOf("modelReadinessIssue(visionModelId")
        val capture = start.indexOf("CameraCaptureState.Capturing")
        assertTrue(ready >= 0 && capture >= 0)
        assertTrue(ready < capture)
    }

    @Test
    fun aStoppedChatGptCallIsACancellationNotATransportFailure() {
        val manager = projectFile("app/src/main/java/app/inku/mobile/llm/ChatGptPlanManager.kt").readText()
        val generate = sourceSection(manager, "override suspend fun generate", "private fun reportFailure")
        val cancel = generate.indexOf("if (!currentCoroutineContext().isActive) throw CancellationException")
        val report = generate.indexOf("reportFailure(ref, safe.code, request.executionId)")
        assertTrue(cancel >= 0 && report >= 0)
        assertTrue(cancel < report)
    }
}
