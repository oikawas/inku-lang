package app.inku.mobile.ui

import java.io.File
import org.junit.Assert.assertFalse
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

    private fun body(start: String, end: String): String {
        val from = viewModel.indexOf(start)
        val to = viewModel.indexOf(end, from)
        assertTrue("$start not found", from >= 0 && to > from)
        return viewModel.substring(from, to)
    }

    @Test
    fun aCandidateIsTheParentOnlyOfADrawingFromTheWorkItWasRefinedOutOf() {
        val swap = body("private suspend fun withPreviewParent", "fun acceptModelLicense()")
        assertTrue(swap.contains("if (!current.refinementOpen) return declaration"))
        assertTrue(swap.contains("if (declaration.parentNodeId != refinedFrom) return declaration"))
        val select = body("private fun applyHistorySelection", "private fun adoptSavedHistory")
        assertTrue(select.contains("refinementPreviewId = null"))
    }

    @Test
    fun movingToAnotherWorkDoesNotStopARunningDrawing() {
        val adjacent = body("private fun selectAdjacentHistory", "private fun showPresentationHistory")
        val guard = adjacent.indexOf("if (viewer.isRunning) return")
        // After the full screen opened from Works, which does not stop the run.
        assertTrue(guard > adjacent.indexOf("showPresentationHistory(viewer.presentationSequence[next])"))
        assertTrue(body("fun selectLatestHistory", "private fun selectAdjacentHistory").contains("if (viewer.isRunning) return"))
        assertTrue(body("fun selectLineageNode", "fun selectPreviousHistory").contains("if (localState.value.isRunning) return"))
    }

    @Test
    fun paintAsksBeforeReplacingInstructionsEditedByHand() {
        val draw = body("fun draw()", "fun cancelDdlOverwrite()")
        val ask = draw.indexOf("confirmDdlOverwrite = true")
        assertTrue(ask >= 0)
        assertTrue(ask < draw.indexOf("runSubmit(current, cameraProvenance)"))
    }

    @Test
    fun aBatchLineOrDemoCycleThePipelineStopsIsAFailureAndTheRunGoesOn() {
        val batch = body("private fun runBatchSnapshot", "private fun rememberBatchPrompt")
        assertFalse(batch.contains("presentPipelineInteraction(error)"))
        assertTrue(batch.contains("abandonPipelineInteraction(error)"))
        val demo = body("fun startDemo()", "fun stopDrawing()")
        assertFalse(demo.contains("presentPipelineInteraction(error)"))
        assertTrue(demo.contains("abandonPipelineInteraction(error)"))
    }

    @Test
    fun theCameraTakesAChatGptPlanModelThroughTheImageRun() {
        // Until 2026-10-24 the camera refused a ChatGPT plan model before the
        // shutter; the shared core's image run now sends it the photo.
        val start = body("fun requestCameraCaptureDirect()", "mutableCameraCaptureRequests.emit(")
        assertFalse(start.contains("startsWith(\"chatgpt:\")"))
        assertTrue(start.indexOf("modelReadinessIssue(visionModelId") < start.indexOf("CameraCaptureState.Capturing"))
        val app = projectFile("app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        assertFalse(app.contains("state.modelSelectionForCamera && it.providerId == \"chatgpt\""))
        assertFalse(app.contains("(state.modelSelectionForCamera || !includeChatGpt)"))
    }

    @Test
    fun changeDescriptionOpensAnEditableDescription() {
        assertTrue(body("fun editWorkDescription", "fun editWorkInstructions").contains("descriptionForkRequested = true"))
    }

    @Test
    fun droppingUnsavedCandidatesAsksFirstAndALongPressDoesNotStar() {
        assertTrue(body("fun requestCloseRefinement()", "fun closeRefinement()").contains("askBeforeDroppingCandidates(::closeRefinement)"))
        assertTrue(body("fun closeToolChange(", "fun discardToolChangeCandidate").contains("askBeforeDroppingCandidates(::closeRefinement)"))
        assertTrue(body("fun openStudio()", "fun closeSettings()").contains("askBeforeDroppingCandidates(::openStudio)"))
        val app = projectFile("app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        assertFalse(app.contains("viewModel::closeRefinement"))
        assertFalse(app.contains("onLongClick = onToggleStar"))
    }

    @Test
    fun backClosesTheLineageMapAfterRefinementAndBeforeTheWorkContext() {
        // Web's Esc order (Build 1592): 推敲, then the map, one per press.
        val app = projectFile("app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
        val from = app.indexOf("val backTarget: (() -> Unit)? = when {")
        val back = app.substring(from, app.indexOf("BackHandler(enabled = backTarget != null)", from))
        val refinement = back.indexOf("state.tab == AppTab.Lineage && state.refinementOpen -> viewModel::requestCloseRefinement")
        val map = back.indexOf("viewModel::closeLineageOverview")
        val context = back.indexOf("state.workContextId != null && state.tab != AppTab.History -> viewModel::closeWorkContext")
        assertTrue(refinement >= 0 && map > refinement && context > map)
        // The map's state is the view model's, so back can see it; the chip only opens it.
        assertFalse(app.contains("overviewMode"))
        assertTrue(app.contains("onClick = viewModel::openLineageOverview"))
        // Opening a work on the canvas closes the map (the Web's openNodeInCanvas).
        assertTrue(body("private fun applyHistorySelection", "private fun adoptSavedHistory").contains("lineageOverviewOpen = if (tab == AppTab.Compose) false else current.lineageOverviewOpen"))
        // So does re-entering the work context the work is already in, which skips that selection.
        val reentry = body("private fun enterWorkContext", "val returnTo = authoringReturnState")
        assertTrue(reentry.contains("presentationSequence = emptyList(), lineageOverviewOpen = false)"))
    }

    @Test
    fun aStoppedChatGptCallIsACancellationNotATransportFailure() {
        val manager = projectFile("app/src/main/java/app/inku/mobile/llm/ChatGptPlanManager.kt").readText()
        val generate = manager.substring(manager.indexOf("override suspend fun generate"), manager.indexOf("private fun reportFailure"))
        assertTrue(generate.indexOf("if (!currentCoroutineContext().isActive) throw CancellationException") < generate.indexOf("reportFailure(ref, safe.code, request.executionId)"))
    }
}
