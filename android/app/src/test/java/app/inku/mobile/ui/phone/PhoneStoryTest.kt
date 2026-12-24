package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PipelinePatchProposal
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.pipeline.HoleCompletionResult
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The bands, the review's stage, the scenes and the frames, with the iPhone's own examples. */
class PhoneStoryTest {
    private fun bands(drawing: PhoneDrawingState = PhoneDrawingState(), running: Boolean = false, series: PhoneSeriesRunState = PhoneSeriesRunState(), review: Boolean = false) =
        phoneBandsOf(drawing, running, series, review, phoneDrawingStrings(UiLanguage.Ja))

    @Test
    fun theBandsStandInTheIPhonesOrder() {
        val done = PhoneRunBand.Completed("w")
        val completion = PhoneCompletion("w", 0)
        val series = PhoneSeriesRunState(running = true, seriesKey = "s", parentId = "p")
        assertEquals(emptyList<PhoneRunBand>(), bands())
        assertEquals(listOf(done, PhoneRunBand.Drawing), bands(PhoneDrawingState(running = true, completion = completion), running = true, review = true))
        assertEquals(listOf(done, PhoneRunBand.Refining("s", "p")), bands(PhoneDrawingState(completion = completion), running = true, series = series, review = true))
        assertEquals(listOf(PhoneRunBand.OtherRun), bands(running = true, review = true))
        val failed = series.copy(running = false, lanes = listOf(PhoneLane(1, "k", state = PhoneLane.State.Failed("lane"))))
        assertEquals(listOf(PhoneRunBand.RefinementFailed("lane", "s", "p"), PhoneRunBand.Review), bands(PhoneDrawingState(failure = "x"), series = failed, review = true))
        assertEquals(listOf(PhoneRunBand.RefinementFailed("notice", "s", "p"), PhoneRunBand.Failed("x", photo = false)),
            bands(PhoneDrawingState(failure = "x"), series = failed.copy(notice = PhoneSeriesNotice.Failed("notice"))))
        assertEquals("a stop is no problem", emptyList<PhoneRunBand>(), bands(series = series.copy(running = false, notice = PhoneSeriesNotice.Stopped)))
    }

    @Test
    fun theFirstRowThatHoldsNamesTheReview() {
        fun view(phase: String = "needs_user_edit", proposal: Boolean = false, resume: Boolean = false, holes: Boolean = false) = PipelineView(
            "e", "v", "1", "1", "", "", phase, null, null, null, null,
            if (proposal) PipelinePatchProposal("d", "1", "{}", "place one red circle.") else null,
            busy = false, terminal = false, eventsJson = "[]", coreCanResume = resume,
            coreHoleIssues = if (holes) listOf(HoleCompletionResult("h1", "x", "unresolved", "unsupported")) else emptyList())
        assertEquals(PhoneReviewStage.Proposal, phoneReviewStage(view(proposal = true, resume = true, holes = true)))
        assertEquals(PhoneReviewStage.Continue, phoneReviewStage(view(resume = true, holes = true)))
        assertEquals(PhoneReviewStage.Continue, phoneReviewStage(view(phase = "completed")))
        assertEquals(PhoneReviewStage.Holes, phoneReviewStage(view(holes = true)))
        assertEquals(PhoneReviewStage.Blocked, phoneReviewStage(view()))
        assertTrue(phoneRunFailed(view("failed"), null))
        assertTrue(!phoneRunFailed(view("failed"), "w") && !phoneRunFailed(view("failed", holes = true), null) && !phoneRunFailed(view(), null))
    }

    private fun work(input: String, ddl: String?) = HistoryItemEntity(id = "w", createdAt = 0, updatedAt = 0, originalInput = input, normalizedDdl = ddl,
        scoreJson = "{}", displaySvg = "", stage1Model = null, stage2Model = null, renderMetadataJson = "{}", renderHash = "", renderHashShort = "",
        colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)

    @Test
    fun theScenesFollowWhatTheWorkRecorded() {
        val drawn = work("a red circle, a blue one", "place one red circle.")
        val all = listOf(PhoneScene.Source, PhoneScene.Phrases, PhoneScene.Instructions, PhoneScene.Picture)
        assertEquals(all - PhoneScene.Phrases, PhoneStory.of(drawn, null, fromPhoto = false).scenes)
        val context = JSONObject("""{"description_ddl":{"composition":{"answer":{"things":[{"what":"blue","quote":"a blue one"},{"what":"red","quote":"a red circle"},{"what":"red","quote":"a red circle"}]}}}}""")
        val phrased = PhoneStory.of(drawn, context, fromPhoto = false)
        assertEquals(all, phrased.scenes)
        assertEquals(listOf("a red circle", "a blue one"), phrased.phrases)
        assertEquals(listOf(PhoneScene.Picture), PhoneStory.of(work("", null), null, fromPhoto = false).scenes)
        assertEquals(listOf(PhoneScene.Source, PhoneScene.Picture), PhoneStory.of(work("", null), null, fromPhoto = true).scenes)
        assertTrue(all.sumOf(PhoneStory::millis) + PhoneAssembly.interval(8) * 8 <= 11_000)
    }

    @Test
    fun anExcerptShowsEveryTitledPart() {
        val lines = PhoneStory.excerpt("「Snow」\none.\ntwo.\nthree.\n\n「Camellia」\nfour.\nfive.", limit = 6)
        assertEquals(listOf("Snow", "one.", "two.", "Camellia", "four.", "five."), lines.map { it.text })
        assertEquals(listOf("Snow", "Camellia"), lines.filter { it.isTitle }.map { it.text })
        assertEquals(listOf("one.", "two."), PhoneStory.excerpt("one.\ntwo.\nthree.", limit = 2).map { it.text })
    }

    private fun vectors(count: Int) = (0 until count).map { PhoneVectorFrame("", it + 1, listOf(it..it)) }

    @Test
    fun theFramesPlayForAtMostSixSecondsAndLoseNoLine() {
        for (count in 1..24) assertTrue(PhoneAssembly.interval(count) * count <= 6_000)
        assertEquals(emptyList<PhoneVectorFrame>(), PhoneAssembly.chosen(vectors(2)))
        assertEquals(3, PhoneAssembly.chosen(vectors(3)).size)
        val chosen = PhoneAssembly.chosen(vectors(25))
        assertEquals(8, chosen.size)
        assertEquals(listOf(0..0), chosen.first().lines)
        assertEquals((0..24).toList(), chosen.flatMap { frame -> frame.lines.flatten() })
        assertEquals(25, chosen.last().instructionCount)
    }

    @Test
    fun lateFramesAreNotWaitedFor() = runBlocking {
        assertEquals(emptyList<PhoneAssemblyFrame>(), PhoneAssembly.ready(null, 1_500))
        val slow = CompletableDeferred<List<PhoneAssemblyFrame>>()
        assertEquals(emptyList<PhoneAssemblyFrame>(), PhoneAssembly.ready(slow, 0))
        assertTrue("no more work on them", slow.isCancelled)
        val stuck = CompletableDeferred<List<PhoneAssemblyFrame>>()
        withTimeout(1_000) { assertEquals(emptyList<PhoneAssemblyFrame>(), PhoneAssembly.ready(stuck, 20)) }
    }

    @Test
    fun theCoresNamesAreShownInTheAuthorsLanguage() {
        val json = NativePipelineBridge.compositionNames()
        assertEquals("一角", PhoneCompositionNames(json, "ja").form("one_corner"))
        assertEquals("One corner", PhoneCompositionNames(json, "en").form("one_corner"))
        assertTrue(PhoneCompositionNames(json, "ja").law("B1") != null && PhoneCompositionNames(json, "ja").colorLaw("D5") != null)
        assertNull(PhoneCompositionNames(json, "ja").law("nothing"))
    }
}
