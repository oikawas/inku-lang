package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.data.model.workColorSnapshot
import app.inku.mobile.data.refinement.PaintSeeds
import app.inku.mobile.data.refinement.RefinementPlan
import app.inku.mobile.data.refinement.RefinementRoute
import app.inku.mobile.data.refinement.SavedColorArrangements
import app.inku.mobile.data.refinement.SeriesColorOption
import app.inku.mobile.data.refinement.SeriesColors
import app.inku.mobile.data.refinement.SeriesEdge
import app.inku.mobile.data.refinement.SeriesHistory
import app.inku.mobile.data.refinement.SeriesLook
import app.inku.mobile.data.refinement.SeriesReading
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.ui.i18n.InkuFailure
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.phone.PhoneRunTest.Disk
import app.inku.mobile.ui.phone.PhoneRunTest.Model
import app.inku.mobile.ui.phone.PhoneRunTest.Phone
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The refinement of a series, on the real pipeline in memory (the examples of Swift `PhoneSeriesRunTests` and `PhoneRefineTests`). */
class PhoneSeriesRunTest {
    init { CanvasAspects.installRegistry(NativePipelineBridge.canvasRegistry()) }

    /** What was saved under which parent. */
    private class Saves : PhoneRefiner {
        val saved = mutableListOf<Pair<String, PhoneCandidate>>()
        var fails = false
        var saving: CompletableDeferred<Unit>? = null
        var asked = 0
        override suspend fun colors(workId: String, seriesKey: String, count: Int) = error("the test gives its own options")
        override suspend fun touches(workId: String, seriesKey: String, count: Int, japanese: Boolean) =
            PhoneSeriesPlan(emptyList(), PhoneSeriesNotice.Nothing)
        override suspend fun composition(workId: String) = error("the test gives its own options")
        override suspend fun theses(workId: String, modelId: String) = error("the test gives its own options")
        override suspend fun read(workId: String, reading: SeriesReading, modelId: String, placement: PositionNotation) = error("the test gives its own options")
        override suspend fun words(workId: String, text: String, defaults: PaintRequest) = error("the test gives its own options")
        override suspend fun save(parentId: String, candidate: PhoneCandidate, elapsedMs: Long): String {
            asked++
            saving?.await()
            if (fails) error("disk full")
            saved += parentId to candidate
            return "child-${saved.size}"
        }
    }

    private fun phone(model: Model = Model.Draws, test: suspend (Phone, Saves) -> Unit) = runBlocking {
        val scope = CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]) + CoroutineExceptionHandler { _, _ -> })
        val saves = Saves()
        try {
            test(Phone(Disk(), scope, model, saves), saves)
        } finally {
            scope.cancel()
        }
    }

    private val Phone.run get() = session.seriesRun
    private val Phone.now get() = run.state.value
    private suspend fun Phone.ended() = until { !ui.value.isRunning && !now.running }

    private suspend fun Phone.candidate(ddl: String = DDL): PhoneCandidate {
        val result = pipeline.composeFromDdl(ddl, REQUEST)
        return PhoneCandidate(RefinementPlan(null, RefinementRoute.ComposeFromDdl, "default", "square", PaintSeeds(), "catalog_change", emptyMap()), result)
    }

    private fun Phone.job(draw: suspend () -> PhoneCandidate = { candidate() }) = PhoneSeriesJob("catalog_change", draw = draw)

    private fun Phone.start(vararg jobs: PhoneSeriesJob, shortage: PhoneSeriesNotice? = null) =
        run.start("parent", "series", "catalog_change", 3) { PhoneSeriesPlan(jobs.toList(), shortage) }

    @Test
    fun threeOptionsAreSavedOneAfterTheOtherAndTheNextPictureIsDrawn() = phone { phone, saves ->
        phone.session.navigation.showWork(PhoneViewingOrder.Entry("series", "parent"))
        phone.session.navigation.open(PhoneRoute.Series("series", "parent"))
        val seen = mutableListOf<List<PhoneLane.State>>()
        val job = phone.job { seen += phone.now.lanes.map { it.state }; phone.candidate() }
        assertTrue(phone.start(job, job, job))
        assertEquals("the cards are there at once", List(3) { PhoneLane.State.Waiting }, phone.now.lanes.map { it.state })
        assertEquals(listOf(PhoneRunBand.Refining("series", "parent")), phone.bands)
        assertFalse("one run at a time", phone.start(job))
        phone.session.drawing.draw("a red circle")
        assertFalse(phone.session.drawing.state.value.running)
        // The page closes; the run goes on.
        phone.session.navigation.close(PhoneRoute.Series("series", "parent"))
        phone.ended()
        val (waits, draws, saved) = listOf(PhoneLane.State.Waiting, PhoneLane.State.Drawing, PhoneLane.State.Saved)
        assertEquals(listOf(listOf(draws, waits, waits), listOf(saved, draws, waits), listOf(saved, saved, draws)), seen)
        assertEquals(List(3) { "parent" }, saves.saved.map { it.first })
        assertEquals(3, phone.now.done)
        assertNull(phone.now.notice)
        assertEquals("the series shows its newest work in place", "child-3", phone.session.navigation.state.value.order?.currentId)
        assertTrue(phone.bands.isEmpty())
        phone.until { phone.now.lanes.isEmpty() }
        phone.drawsNext()
    }

    @Test
    fun oneFailureStaysOnItsCardAndTheOthersAreSaved() = phone { phone, saves ->
        phone.start(phone.job(), phone.job { throw InkuFailure { it.refinementFailed } }, phone.job { require(false) { "a developer's words" }; phone.candidate() }, phone.job())
        phone.ended()
        assertEquals(2, saves.saved.size)
        phone.until { phone.now.lanes.none { it.workId != null } }
        val reasons = phone.now.lanes.map { (it.state as PhoneLane.State.Failed).reason }
        assertEquals(listOf(InkuStringsJa.refinementFailed, "描画できませんでした。もう一度お試しください。"), reasons)
        assertEquals(listOf(PhoneRunBand.RefinementFailed(reasons[0], "series", "parent")), phone.bands)
        phone.run.dismissLane(phone.now.lanes[0].id)
        assertEquals(1, phone.now.lanes.size)
        phone.run.clearNotice()
        assertEquals(PhoneSeriesRunState(), phone.now)
        phone.drawsNext()
    }

    @Test
    fun stoppingKeepsWhatIsSavedAndClearsTheWaitingCards() = phone { phone, saves ->
        val waits = CompletableDeferred<Unit>()
        phone.start(phone.job(), phone.job { waits.complete(Unit); awaitCancellation() }, phone.job())
        waits.await()
        assertEquals(1, phone.now.done)
        phone.run.stop()
        assertTrue(phone.now.stopping)
        phone.ended()
        assertEquals(1, saves.saved.size)
        assertEquals(PhoneSeriesNotice.Stopped, phone.now.notice)
        phone.until { phone.now.lanes.isEmpty() }
        assertTrue("a stop is no failure", phone.bands.isEmpty())
        phone.run.dismissNotice()
        assertNull(phone.now.notice)
        phone.drawsNext()
    }

    @Test
    fun aStopDuringASaveKeepsThatWorkAndDrawsNoOther() = phone { phone, saves ->
        saves.saving = CompletableDeferred()
        phone.start(phone.job(), phone.job())
        phone.until { saves.asked == 1 }
        phone.run.stop()
        saves.saving!!.complete(Unit)
        phone.ended()
        assertEquals(1, saves.saved.size)
        assertEquals(PhoneSeriesNotice.Stopped, phone.now.notice)
        phone.drawsNext()
    }

    @Test
    fun aStopWhileTheOptionsAreNamedDrawsNothing() = phone { phone, saves ->
        phone.run.start("parent", "series", "tool_change", 3) { awaitCancellation() }
        phone.run.stop()
        phone.ended()
        assertTrue(saves.saved.isEmpty() && phone.now.lanes.isEmpty())
        assertEquals(PhoneSeriesNotice.Stopped, phone.now.notice)
        phone.drawsNext()
    }

    /** Nobody is asked about one option of several: its run ends, and the next start does not bring it back. */
    @Test
    fun anOptionThatWouldWaitForTheAuthorFailsAndEndsItsRun() = phone(Model.Proposes) { phone, saves ->
        phone.start(phone.job { phone.candidate(HOLE) }, phone.job())
        phone.ended()
        assertEquals(1, saves.saved.size)
        assertEquals(listOf(InkuStringsJa.refinementFailed), phone.now.lanes.mapNotNull { (it.state as? PhoneLane.State.Failed)?.reason })
        assertNull(phone.session.review.state.value)
        for (id in phone.disk.executions.keys.toList()) assertTrue(phone.pipeline.restore(id).terminal)
        phone.drawsNext()
    }

    @Test
    fun anOptionThatIsDrawnAndNotSavedLeavesNoDraft() = phone { phone, saves ->
        saves.fails = true
        phone.start(phone.job())
        phone.ended()
        assertEquals("disk full", (phone.now.lanes.single().state as PhoneLane.State.Failed).reason)
        assertTrue(phone.disk.executions.isEmpty())
        phone.drawsNext()
    }

    @Test
    fun aShortageAndAPlanThatFailsAreSaid() = phone { phone, saves ->
        phone.start(phone.job(), shortage = PhoneSeriesNotice.AllDrawn)
        phone.ended()
        assertEquals(1, phone.now.total)
        assertEquals(PhoneSeriesNotice.AllDrawn, phone.now.notice)
        assertEquals("fewer is no failure", emptyList<PhoneRunBand>(), phone.bands)
        assertTrue(phone.run.startTouches("parent", "series"))
        phone.ended()
        assertEquals(PhoneSeriesNotice.Nothing to "tool_change", phone.now.notice to phone.now.kind)
        phone.run.start("parent", "series", "catalog_change", 3) { throw InkuFailure { it.refinementNoOtherCatalog } }
        phone.ended()
        assertEquals(PhoneSeriesNotice.Failed(InkuStringsJa.refinementNoOtherCatalog), phone.now.notice)
        assertTrue(phone.now.lanes.isEmpty())
        assertEquals(listOf(PhoneRunBand.RefinementFailed(InkuStringsJa.refinementNoOtherCatalog, "series", "parent")), phone.bands)
        assertEquals(1, saves.saved.size)
        phone.drawsNext()
    }

    // --- The option that saves its own work ---------------------------------

    private fun Phone.words(ddl: String = DDL) = run.startSaving("parent", "series", "description_edit") {
        val id = paint(REQUEST.copy(saveHistory = true).also { direct = ddl })
        work(disk.works.getValue(id), id)
    }

    @Test
    fun editedWordsBecomeTheNextTile() = phone { phone, _ ->
        phone.session.navigation.showWork(PhoneViewingOrder.Entry("series", "parent"))
        assertTrue(phone.words())
        assertEquals(PhoneLane.State.Drawing, phone.now.lanes.single().state)
        phone.ended()
        assertNull(phone.now.notice)
        assertEquals(phone.disk.works.keys.single(), phone.session.navigation.state.value.order?.currentId)
        phone.drawsNext()
    }

    @Test
    fun editedWordsThatStopAreAskedAboutAndHoldTheNext() = phone(Model.Proposes) { phone, _ ->
        phone.words(HOLE)
        phone.ended()
        assertEquals(PhoneReviewStage.Proposal, phone.session.review.state.value?.stage)
        assertEquals(PhoneSeriesRunState(seriesKey = "series", parentId = "parent", kind = "description_edit", done = 1, total = 1), phone.now)
        assertEquals(listOf(PhoneRunBand.Review), phone.bands)
        assertFalse("one review at a time", phone.words())
        assertFalse(phone.ui.value.isRunning)
        phone.session.review.approve()
        phone.drawsNext()
    }

    @Test
    fun editedWordsThatFailOrAreStoppedSaveNothing() = phone(Model.Fails) { phone, _ ->
        fun words() = phone.run.startSaving("parent", "series", "description_edit") { work(phone.pipeline.paint(REQUEST.copy(saveHistory = true)), "unsaved") }
        words()
        phone.ended()
        assertTrue(phone.now.lanes.single().state is PhoneLane.State.Failed)
        assertNull(phone.session.review.state.value)
        phone.model = Model.Waits
        phone.asked.clear()
        words()
        phone.until { phone.asked.isNotEmpty() }
        phone.run.stop()
        phone.ended()
        assertEquals(PhoneSeriesNotice.Stopped, phone.now.notice)
        assertTrue(phone.now.lanes.isEmpty())
        assertNull(phone.session.review.state.value)
        phone.start()
        assertNull("the next start finds nothing waiting", phone.session.review.state.value)
        phone.drawsNext()
    }

    @Test
    fun nothingStartsBesideAnotherRun() = phone { phone, _ ->
        phone.ui.update { it.copy(phoneRunning = true) }
        assertFalse(phone.start(phone.job()))
        assertFalse(phone.words())
        assertEquals(PhoneSeriesRunState(), phone.now)
        phone.ui.update { it.copy(phoneRunning = false) }
        phone.drawsNext()
    }

    // --- Which colors -------------------------------------------------------

    /** Two presses on a drawn work take both kinds, and nothing twice; the same series is given the same three. */
    @Test
    fun theNextPressDrawsOtherColors() = phone { phone, _ ->
        val work = work(phone.pipeline.composeFromDdl("$DDL\n青の円を1個置く。", REQUEST), "parent")
        val colors = workColorSnapshot(work.renderMetadataJson)!!
        val saved = SavedColorArrangements.fromSaved(work.displaySvg, colors.colorMap, work.id)
        suspend fun press(looks: List<SeriesLook>, edges: List<SeriesEdge>): List<SeriesColorOption> {
            val history = SeriesHistory(looks, edges, "node")
            val options = ColorCatalogs.all.filter { it.id !in history.catalogs }.map { SeriesColorOption.Catalog(it.id, it.renderMap) } +
                SeriesColors.unusedArrangements(history.arrangements, saved::page).map { SeriesColorOption.Arrangement(it, colors.catalogId, saved.render(it, colors.catalogId).colorMap) }
            return SeriesColors.choose(work.scoreJson, work.displaySvg, colors, work.renderSeed, options, looks, PhoneSeriesRun.COUNT)
        }
        val own = SeriesLook.of(work.renderMetadataJson)
        assertNotNull(own.colorMap)
        val first = press(listOf(own), emptyList())
        assertEquals(first, press(listOf(own), emptyList()))
        assertEquals(setOf(true, false), first.map { it is SeriesColorOption.Catalog }.toSet())
        // One of the three is in the trash: only its edge is left to say it was drawn.
        val looks = first.drop(1).map { SeriesLook(it.catalogId, JSONObject(it.colorMap)) } + own
        val edges = first.map {
            when (it) {
                is SeriesColorOption.Catalog -> SeriesEdge("catalog_change", "node", """{"catalog_id_to":"${it.catalogId}"}""")
                is SeriesColorOption.Arrangement -> SeriesEdge("color_arrangement_change", "node", """{"color_arrangement_index":${it.index}}""")
            }
        }
        val both = first + press(looks, edges)
        assertEquals(6, both.map { if (it is SeriesColorOption.Arrangement) it.index.toString() else it.catalogId }.toSet().size)
    }

    private companion object {
        const val DDL = "赤の円を1個置く。"
        const val HOLE = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val REQUEST = PaintRequest(description = "words", stage1Model = "openai:gpt-6.1-terra", stage2Model = "openai:gpt-6.1-terra",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, saveHistory = false)

        fun work(result: PaintResult, id: String) = HistoryItemEntity(id = id, createdAt = 1, updatedAt = 1, originalInput = "words",
            normalizedDdl = result.normalizedDdl, scoreJson = result.scoreJson, displaySvg = result.displaySvg, stage1Model = null, stage2Model = null,
            renderMetadataJson = result.renderMetadataJson, renderHash = result.renderHash, renderHashShort = result.renderHashShort,
            colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
            renderSeed = result.renderSeed?.let { java.lang.Long.toUnsignedString(it) })
    }
}
