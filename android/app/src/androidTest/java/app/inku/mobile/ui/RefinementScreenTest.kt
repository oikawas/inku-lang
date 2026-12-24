package app.inku.mobile.ui

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.printToLog
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.data.refinement.PaintSeeds
import app.inku.mobile.data.refinement.RefinementElement
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import app.inku.mobile.testing.pipelineFixtureResponse
import app.inku.mobile.ui.i18n.InkuStringsJa
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * T-6 and T-10: the screen's side of the refinement.
 *
 * Built the way [LineageScreenTest] builds its own: the view model lives in a
 * `ViewModelStore` so its work is cancelled with the test, and the real screen
 * is composed on top of it so that `state` -- shared with `WhileSubscribed` --
 * has a collector at all.
 */
@RunWith(AndroidJUnit4::class)
class RefinementScreenTest {

    @get:Rule
    val composeTestRule = createAndroidComposeRule<ComponentActivity>()

    private lateinit var database: InkuDatabase
    private lateinit var repository: InkuRepository
    private lateinit var application: Application
    private var viewModel: InkuViewModel? = null
    private var store: ViewModelStore? = null

    /**
     * Stands in for Stage 1 and Stage 2 and takes its time about it.
     *
     * The stop button only exists while there is something to stop, and a
     * candidate drawn from the fallback rules is finished long before three
     * seconds. So the run is made slow on purpose rather than hoped to be.
     */
    private class SlowModel(private val delayMs: Long) : ModelProvider {
        override val providerId: String = "test-slow"

        override suspend fun generate(request: ModelRequest): ModelResponse {
            delay(delayMs)
            return pipelineFixtureResponse(request)
        }
    }

    private val score = """
        {"version":"0.1.0","canvas":"square","background":"white","instructions":[
          {"primitive":"line","from":[0.2,0.5],"to":[0.8,0.5],"color":"red","weight":"brush_thick"}
        ]}
    """.trimIndent()

    @Before
    fun setUp() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        application = context.applicationContext as Application
        database = Room.inMemoryDatabaseBuilder(context, InkuDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        repository = InkuRepository(context, database)
    }

    /**
     * Swaps in a repository whose model calls are slow. Call before [openPanel].
     *
     * The one it replaces is closed: a repository keeps a coroutine scope that
     * writes thumbnails, and one left running goes on writing to a database the
     * test has already closed -- which takes the whole process down with it.
     */
    private fun useSlowModel(delayMs: Long) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        runBlocking { repository.close() }
        repository = InkuRepository(context, database, modelProviderOverride = SlowModel(delayMs))
    }

    /** Answers with the prompt as plain text, which the pipeline refuses. */
    private fun useEchoModel() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        runBlocking { repository.close() }
        repository = InkuRepository(
            context,
            database,
            modelProviderOverride = object : ModelProvider {
                override val providerId: String = "test-echo"
                override suspend fun generate(request: ModelRequest): ModelResponse =
                    ModelResponse(text = request.prompt, modelId = request.modelId)
            },
        )
    }

    /** A color generation must not read the description through any model. */
    private fun useNoModel() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        runBlocking { repository.close() }
        repository = InkuRepository(context, database, modelProviderOverride = object : ModelProvider {
            override val providerId = "fixture-no-model"
            override suspend fun generate(request: ModelRequest): ModelResponse = error("color must replay the saved Score")
        })
    }

    /** The remaining model comparison can exercise slow-run guards. */
    private fun selectModelCandidate() {
        vm().setRefinementSubview(RefinementSubview.Model)
        vm().toggleModelCompareSelection("local-litert-lm:gemma-4-e2b")
    }

    /**
     * Reads a setting off the main thread.
     *
     * `runBlocking` inside `waitUntil` would block the main looper, and
     * `viewModelScope` dispatches there: the write being waited for could never
     * run, so the wait could only ever time out.
     */
    private fun settingOffMainThread(key: String): String? {
        var value: String? = null
        val worker = Thread { value = runBlocking { repository.getSetting(key) } }
        worker.start()
        worker.join(5_000)
        return value
    }

    @After
    fun tearDown() = runBlocking {
        store?.let { withContext(Dispatchers.Main) { it.clear() } }
        // Cancels the thumbnail scope before the database goes away.
        repository.close()
        delay(300)
        database.close()
    }

    private fun vm(): InkuViewModel = requireNotNull(viewModel) { "openPanel() was not called" }

    /**
     * A work drawn from [score]. A replay keeps no DDL of its own, and every
     * element but colour needs one (web's `refineNeedsDdl`), so [ddl] is
     * written into the saved row the way a described work carries it; `null`
     * leaves the work without one.
     */
    private fun paintParent(description: String = "赤い線を引く", ddl: String? = "赤い線を一本引く。"): HistoryItemEntity = runBlocking {
        val drawn = repository.renderFromScore(
            description = description,
            scoreJson = score,
            catalogId = "ink_season",
            canvasAspect = "square",
            stage1ModelId = "s1",
            stage2ModelId = "s2",
            seeds = PaintSeeds(renderSeed = 4242L),
        )
        if (ddl == null) return@runBlocking drawn
        withContext(Dispatchers.IO) {
            database.openHelper.writableDatabase.execSQL(
                "UPDATE history_items SET normalized_ddl = ? WHERE id = ?",
                arrayOf<Any>(ddl, drawn.id),
            )
        }
        requireNotNull(repository.getHistoryById(drawn.id))
    }

    private fun openPanel(description: String = "赤い線を引く", ddl: String? = "赤い線を一本引く。", fullApp: Boolean = false): HistoryItemEntity {
        val parent = paintParent(description, ddl)
        val created = ViewModelStore()
        store = created
        val factory = object : ViewModelProvider.Factory {
            @Suppress("UNCHECKED_CAST")
            override fun <T : ViewModel> create(modelClass: Class<T>): T =
                InkuViewModel(application, repositoryOverride = repository) as T
        }
        viewModel = ViewModelProvider(created, factory)[InkuViewModel::class.java]
        composeTestRule.setContent {
            if (fullApp) {
                InkuApp(vm(), legacy = true)
            } else {
                val state by vm().state.collectAsState()
                LineageScreen(state, vm())
            }
        }
        composeTestRule.runOnIdle {
            if (fullApp) vm().openWorkActions(parent) else vm().openRefinement(parent)
        }
        awaitState("the panel to open") { if (fullApp) it.workActionsTarget?.id == parent.id else it.refinementOpen }
        return parent
    }

    private fun awaitState(what: String, condition: (InkuUiState) -> Boolean) {
        try {
            composeTestRule.waitUntil(30_000) { condition(vm().state.value) }
        } catch (timeout: Throwable) {
            val state = vm().state.value
            throw AssertionError(
                "timed out waiting for $what; busy=${state.refinementBusy} " +
                    "candidates=${state.refinementCandidates.size} status=${state.refinementStatus}",
                timeout,
            )
        }
    }

    /**
     * Lets the screen catch up with a state change, then counts what is on it.
     *
     * `waitForIdle` alone can read the tree a frame early, and a `waitUntil`
     * whose condition queries semantics deadlocks here -- the query waits for
     * idle from inside the wait that is driving it. `runOnIdle` runs a pass and
     * comes back, which is all that is needed.
     */
    private fun nodesWithTag(tag: String, unmerged: Boolean = false): Int {
        // A state change that arrives between frames needs a frame to be drawn;
        // `waitForIdle` alone does not schedule one.
        composeTestRule.mainClock.advanceTimeByFrame()
        composeTestRule.waitForIdle()
        return composeTestRule.onAllNodesWithTag(tag, useUnmergedTree = unmerged).fetchSemanticsNodes().size
    }

    private fun countRows(table: String): Int {
        database.openHelper.readableDatabase.query("SELECT COUNT(*) FROM $table").use { cursor ->
            cursor.moveToFirst()
            return cursor.getInt(0)
        }
    }

    /**
     * 「候補は2列…で表示する」and SPEC.ja.md :644 -- the colour change draws the
     * same Score in every catalogue but the parent's, in the catalogue list's
     * order, each named after its catalogue, whatever count was chosen.
     */
    @Test
    fun t10_theColourChangeDrawsEveryOtherCatalogueInListOrder() {
        openPanel()
        val expected = ColorCatalogs.all.map { it.id }.filter { it != "ink_season" }
        composeTestRule.runOnIdle {
            vm().setRefinementElement(RefinementElement.Color)
            // The count does not apply to the colour change.
            vm().setRefinementCount(1)
            vm().generateRefinementCandidates()
        }
        awaitState("every other catalogue") { it.refinementCandidates.size == expected.size && !it.refinementBusy }
        composeTestRule.waitForIdle()

        // Two to a row, and the panel scrolls: a card clipped entirely out of
        // the window is not in the semantics tree, so what the screen can be
        // asked is that the grid is really laid out in rows of two. How many
        // there are is read off the state, which is where the count is.
        assertTrue("the grid rows are on the screen", nodesWithTag(REFINE_CANDIDATE_TAG) >= 2)
        val candidates = vm().state.value.refinementCandidates
        assertEquals("every other catalogue, in the list's order", expected, candidates.map { it.plan.catalogId })
        assertEquals(
            "each is named after its catalogue",
            expected.map { ColorCatalogs.currentDisplayCatalog(it)?.name ?: it },
            candidates.map { it.label },
        )
    }

    /**
     * 「候補生成中は他の生成・描画操作を禁止し」. The two drawing entry points are asked
     * while the refinement is running and have to refuse. The state is read, not
     * the screen: a greyed-out button is not the same as an operation that
     * cannot start.
     */
    @Test
    fun t10_noOtherGenerationStartsWhileCandidatesAreBeingMade() {
        // A model comparison keeps the run busy for seconds.
        // A colour run makes no model call and can end before drawing is asked.
        useSlowModel(2_000)
        openPanel()
        composeTestRule.runOnIdle {
            selectModelCandidate()
            vm().setRefinementCount(4)
            vm().generateRefinementCandidates()
        }
        awaitState("the run to be busy") { it.refinementBusy }

        // On the UI thread without waiting for idle: `runOnIdle` would let the
        // candidates finish first, and the drawing would then rightly start.
        composeTestRule.runOnUiThread {
            assertTrue("the run is still busy when drawing is asked", vm().state.value.refinementBusy)
            vm().draw()
            vm().run { drawFromDdl(app.inku.mobile.pipeline.PlacementSubmission(state.value.ddl, state.value.placementDraft)) }
        }
        awaitState("the refusal") { it.message == "推敲の候補を生成中です。" }
        assertTrue("the run is still busy after the refusal", vm().state.value.refinementBusy)
        assertFalse("no drawing started", vm().state.value.isDrawing)
        awaitState("the run to finish") { !it.refinementBusy }
    }

    /**
     * 「開始3秒後から共通デザインの停止ボタンで…中断できる」. Both halves: nothing to press
     * in the first moment, and pressing it really ends the run.
     */
    @Test
    fun t10_theStopAppearsAfterThreeSecondsAndActuallyStops() {
        useSlowModel(4_000)
        openPanel()
        composeTestRule.runOnIdle {
            selectModelCandidate()
            vm().setRefinementCount(4)
            vm().generateRefinementCandidates()
        }
        composeTestRule.runOnIdle {
            assertFalse("no stop in the first moment", vm().state.value.refinementCanAbort)
        }
        awaitState("the stop to appear") { it.refinementCanAbort }
        composeTestRule.waitForIdle()

        // Waited for on the tree, not on the state: `waitUntil` with a
        // semantics condition is what drives recomposition here, and a plain
        // `waitForIdle` after a state change leaves the screen a frame behind.
        assertEquals("the stop button is on the screen", 1, nodesWithTag(REFINE_STOP_TAG))
        composeTestRule.onNodeWithText("停止").performClick()
        awaitState("the run to stop") { !it.refinementBusy }
        assertEquals("停止しました。", vm().state.value.refinementStatus)
    }

    /**
     * A candidate that stops for the author's attention fails in the panel, as
     * web's grid does (`failGrid`), and leaves no drawing to be restored at the
     * next start.
     */
    @Test
    fun aCandidateThatNeedsAttentionFailsInThePanel() {
        useEchoModel()
        openPanel()
        composeTestRule.runOnIdle {
            selectModelCandidate()
            vm().setRefinementCount(1)
            vm().generateRefinementCandidates()
        }
        awaitState("the failure") { !it.refinementBusy && it.refinementStatus != null }

        val state = vm().state.value
        assertTrue("the refinement stays open", state.refinementOpen)
        assertEquals(InkuStringsJa.refinementFailed, state.refinementStatus)
        assertNull("no drawing is left to restore", runBlocking { repository.restoreActivePipeline() })
    }

    /**
     * T-6 on the screen: unsaved → saved, and a second press writes no second row.
     * The first colour candidate replays the Score without asking a model.
     */
    @Test
    fun t6_theSaveGoesUnsavedThenSavedAndRefusesASecondPress() {
        openPanel()
        composeTestRule.runOnIdle {
            vm().setRefinementElement(RefinementElement.Color)
            vm().setRefinementCount(1)
            vm().generateRefinementCandidates()
        }
        awaitState("colour candidates") { it.refinementCandidates.isNotEmpty() && !it.refinementBusy }
        val candidate = vm().state.value.refinementCandidates.first()
        assertEquals(RefinementSaveState.Unsaved, candidate.saveState)

        val before = countRows("history_items")
        val nodesBefore = countRows("lineage_nodes")
        composeTestRule.runOnIdle { vm().saveRefinementCandidate(candidate.id) }
        awaitState("the candidate to be saved") {
            it.refinementCandidates.first().saveState == RefinementSaveState.Saved
        }
        assertEquals("one work was added", before + 1, countRows("history_items"))
        assertEquals("and one node", nodesBefore + 1, countRows("lineage_nodes"))
        val savedNode = vm().state.value.refinementCandidates.first().savedNodeId
        assertNotNull(savedNode)

        // 「保存済み候補は再保存できない」. Counted in both tables, because a save
        // that got through would show in both: it mints a fresh node, and it
        // writes a fresh history row now that the same render hash no longer
        // replaces the row it matches.
        composeTestRule.runOnIdle { vm().saveRefinementCandidate(candidate.id) }
        composeTestRule.waitForIdle()
        assertEquals("nothing more was written", before + 1, countRows("history_items"))
        assertEquals("no second node was minted", nodesBefore + 1, countRows("lineage_nodes"))
        assertEquals("the candidate still points at the first save", savedNode, vm().state.value.refinementCandidates.first().savedNodeId)
        assertEquals(RefinementSaveState.Saved, vm().state.value.refinementCandidates.first().saveState)
    }

    /** 「推敲要素の選択は前回値を…記憶する」-- here the device remembers it. */
    @Test
    fun theChosenElementIsRemembered() {
        openPanel()
        composeTestRule.runOnIdle { vm().setRefinementElement(RefinementElement.Layout) }
        composeTestRule.waitUntil(20_000) {
            settingOffMainThread(SETTING_KEY_REFINEMENT_ELEMENT) != null
        }

        // A second view model, as if the app had been opened again. `state` is
        // shared with `WhileSubscribed`, so without a collector it would sit at
        // the initial value for ever and the restore would be invisible.
        val second = InkuViewModel(application, repositoryOverride = repository)
        val subscriber = kotlinx.coroutines.CoroutineScope(Dispatchers.Default)
        subscriber.launch { second.state.collect { } }
        try {
            composeTestRule.waitUntil(30_000) {
                second.state.value.refinementElement == RefinementElement.Layout
            }
            assertTrue(second.state.value.refinementElement == RefinementElement.Layout)
        } finally {
            subscriber.cancel()
        }
    }

    /** Retired controls stay absent, while color replays the work without Stage 1. */
    @Test
    fun onlyColorAndLayoutRemainAfterARetiredReadingSelection() {
        useNoModel()
        runBlocking { repository.saveSetting(SETTING_KEY_REFINEMENT_ELEMENT, """{"value":"reading"}""") }
        val parent = openPanel(fullApp = true)
        composeTestRule.onNodeWithText("描画パラメータの編集").assertDoesNotExist()
        composeTestRule.onNodeWithText("配置を変える").assertExists()
        composeTestRule.onNodeWithText("色カタログを変える").assertExists()
        saveScreen("menu")
        composeTestRule.onAllNodesWithTag(LAYOUT_REFINE_ENTRY_TAG)[0].performClick()
        awaitState("the remaining refinement") { it.refinementOpen && it.refinementElement == RefinementElement.Layout }
        composeTestRule.onNodeWithText("読み取り").assertDoesNotExist()
        composeTestRule.onNodeWithText("色カタログ").assertExists()
        composeTestRule.onNodeWithText("配置").assertExists()
        composeTestRule.onNodeWithText("タッチ").assertDoesNotExist()
        composeTestRule.onNodeWithText("タッチを変える言葉").assertDoesNotExist()
        assertEquals("the retired stored value is not erased", """{"value":"reading"}""", settingOffMainThread(SETTING_KEY_REFINEMENT_ELEMENT))
        assertTrue("opening makes no candidates", vm().state.value.refinementCandidates.isEmpty())
        assertEquals(RefinementElement.Layout, vm().state.value.refinementElement)
        saveScreen("elements")
        composeTestRule.runOnIdle {
            vm().setRefinementElement(RefinementElement.Color)
            vm().generateRefinementCandidates()
        }
        val expected = ColorCatalogs.all.map { it.id }.filter { it != parent.colorCatalogId }
        awaitState("color candidates without a model") { !it.refinementBusy && it.refinementCandidates.size == expected.size }
        assertEquals(expected, vm().state.value.refinementCandidates.map { it.plan.catalogId })
        assertTrue(vm().state.value.refinementCandidates.all { it.scoreJson == parent.scoreJson })
    }

    private fun saveScreen(name: String) {
        composeTestRule.waitForIdle()
        // Compose idle does not wait for Android's dialog-window exit animation.
        InstrumentationRegistry.getInstrumentation().uiAutomation.waitForIdle(500, 5_000)
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val screenshot = java.io.File(context.getExternalFilesDir(null), "reading-removal-$name-${System.currentTimeMillis()}.png")
        screenshot.outputStream().use {
            assertTrue(InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
                .compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it))
        }
        android.util.Log.i("ReadingRemovalCheck", "screen=${screenshot.absolutePath}")
    }

    /** A work drawn from hand-written DDL has no description to refine from; say so, as web does. */
    @Test
    fun aWorkWithoutADescriptionSaysWhyNoCandidateIsMade() {
        openPanel(description = "")
        composeTestRule.runOnIdle {
            selectModelCandidate()
            vm().generateRefinementCandidates()
        }
        awaitState("the refusal") { it.refinementStatus != null && !it.refinementBusy }
        composeTestRule.runOnIdle {
            assertEquals(
                "この作品には記述が無いため、推敲の候補を作れません。記述から描いた作品を選んでください。",
                vm().state.value.refinementStatus,
            )
            assertTrue("nothing was drawn", vm().state.value.refinementCandidates.isEmpty())
        }
    }

    /**
     * A colour change replays the saved Score, so a work with no description
     * still offers it, as web does since `2e9984c8`.
     */
    @Test
    fun aWorkWithoutADescriptionStillChangesItsColour() {
        openPanel(description = "")
        composeTestRule.runOnIdle {
            vm().setRefinementElement(RefinementElement.Color)
            vm().generateRefinementCandidates()
        }
        awaitState("the colour candidates") { !it.refinementBusy && it.refinementCandidates.isNotEmpty() }
        composeTestRule.runOnIdle {
            assertNull("nothing was refused", vm().state.value.refinementStatus)
        }
    }

    /** A layout draws the saved DDL; a work without one says so in web's words. */
    @Test
    fun aWorkWithoutDdlSaysWhyNoLayoutIsMade() {
        openPanel(description = "", ddl = null)
        composeTestRule.runOnIdle {
            vm().setRefinementElement(RefinementElement.Layout)
            vm().generateRefinementCandidates()
        }
        awaitState("the refusal") { it.refinementStatus != null && !it.refinementBusy }
        composeTestRule.runOnIdle {
            assertEquals(
                "この作品には指示書が無いため、推敲の候補を作れません。",
                vm().state.value.refinementStatus,
            )
            assertTrue("nothing was drawn", vm().state.value.refinementCandidates.isEmpty())
        }
    }

    /** The entry SPEC :618 puts on a lineage card reaches the panel. */
    @Test
    fun theLineageCardOpensTheRefinement() {
        val parent = paintParent()
        val created = ViewModelStore()
        store = created
        val factory = object : ViewModelProvider.Factory {
            @Suppress("UNCHECKED_CAST")
            override fun <T : ViewModel> create(modelClass: Class<T>): T =
                InkuViewModel(application, repositoryOverride = repository) as T
        }
        viewModel = ViewModelProvider(created, factory)[InkuViewModel::class.java]
        composeTestRule.setContent {
            InkuApp(vm(), legacy = true)
        }
        composeTestRule.runOnIdle {
            vm().selectHistory(parent)
            vm().setTab(AppTab.Lineage)
            // Picking a work does not fetch its graph; the screen asks for it.
            vm().refreshLineage()
        }
        awaitState("the graph") { it.lineageGraph?.nodes?.isNotEmpty() == true }
        composeTestRule.waitForIdle()

        composeTestRule.onAllNodesWithTag(LINEAGE_MENU_TAG)[0].performClick()
        assertEquals("the layout entry is in the card menu", 1, nodesWithTag(LAYOUT_REFINE_ENTRY_TAG))
        composeTestRule.onAllNodesWithTag(LAYOUT_REFINE_ENTRY_TAG)[0].performClick()
        awaitState("the panel to open") { it.refinementOpen }
        assertEquals(parent.id, vm().state.value.refinementParent?.id)
    }
}
