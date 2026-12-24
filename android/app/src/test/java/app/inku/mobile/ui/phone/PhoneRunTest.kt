package app.inku.mobile.ui.phone

import android.app.Application
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.ManagedHistoryRead
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.db.RoomSharedPipelineStore
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.llm.CameraDescriptionRequest
import app.inku.mobile.llm.CameraDescriptionResult
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.llm.VisionAnalysisResult
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.AuthoringContext
import app.inku.mobile.pipeline.DrawingMaterial
import app.inku.mobile.pipeline.ImageDdlCanvas
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.PipelineCommitStore
import app.inku.mobile.pipeline.PipelineExecutionStore
import app.inku.mobile.pipeline.PipelineImageReference
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.pipeline.PluginInstallation
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.pipeline.PreparedImageDdlInput
import app.inku.mobile.pipeline.ProviderAttempt
import app.inku.mobile.pipeline.RunProgress
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.ui.DrawRoute
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.settings.DrawDefaultEntry
import app.inku.mobile.ui.settings.DrawDefaultsState
import app.inku.mobile.ui.settings.IMAGE_CANVAS_MATCH_ID
import app.inku.mobile.ui.withPhoneRun
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The phone's drawing and its review over the production pipeline and the
 * native core, with a scripted model and stores in memory. After every way out
 * the next picture can be drawn.
 */
class PhoneRunTest {
    init { CanvasAspects.installRegistry(NativePipelineBridge.canvasRegistry()) }

    internal enum class Model { Draws, Proposes, Unresolved, Fails, Waits }

    /** What outlives the app: a second [Phone] over it is the app started again. */
    internal class Disk {
        val executions = linkedMapOf<String, ByteArray>()
        val works = linkedMapOf<String, PaintResult>()
    }

    internal class Phone(val disk: Disk, val scope: CoroutineScope, var model: Model = Model.Draws, refiner: PhoneRefiner? = null,
        grabs: PhoneGrabStore = NoPhoneGrabStore) : PhoneRunner, PhoneHost {
        val ui = MutableStateFlow(readyState())
        val asked = mutableListOf<String>()
        val drawn = mutableListOf<PaintRequest>()
        val messages = mutableListOf<String>()
        /** Instructions drawn in place of the model's, which are checked before they reach the completion. */
        var direct: String? = null
        var saveFails = false
        /** Stands still between a photo's instructions and their picture. */
        var cutBeforeDrawing = false
        /** Answers in place of [model]; null leaves the send to it. */
        var answers: suspend (ModelRequest) -> String? = { null }
        /** The saved work a child is drawn from. */
        var history: suspend (String) -> ManagedHistoryRead? = { null }
        override val progress = MutableStateFlow<RunProgress?>(null)
        override val attempt = MutableStateFlow<ProviderAttempt?>(null)
        override val material = MutableStateFlow<DrawingMaterial?>(null)

        val pipeline = AndroidWorkPipeline(NativePipelineBridge, object : ModelProvider {
            override val providerId = "openai"
            override suspend fun generate(request: ModelRequest): ModelResponse {
                val action = request.pipelineAction.orEmpty()
                asked += action
                yield()
                answers(request)?.let { return ModelResponse(it, request.modelId) }
                if (model == Model.Waits) awaitCancellation()
                if (model == Model.Fails) error("no connection")
                val answer = when (action) {
                    "generate_normalized_ddl" -> """{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5.\nplace one blue circle at horizontal 0.2, vertical 0.2."}"""
                    "write_image_ddl", "review_image_ddl" -> """{"ddl":"赤の円を1個置く。"}"""
                    "complete_visible_ddl_holes" -> completion(request.prompt)
                    else -> error("unexpected $action")
                }
                return ModelResponse(answer, request.modelId)
            }
        }, object : PipelineCommitStore {
            override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String {
                val action = JSONObject(actionJson)
                val payload = action.getJSONObject("payload")
                return JSONObject().put("tag", "visible_normalized_ddl_committed").put("identity", action.getJSONObject("identity"))
                    .put("ddl_digest", payload.getString("ddl_digest"))
                    .put("revision", payload.getJSONObject("authority").getJSONObject("next_state").get("revision"))
                    .put("authority_digest", payload.getString("authority_digest")).toString()
            }
        }, object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
                disk.executions[executionId] = stateBytes.copyOf()
            }
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean {
                disk.executions[executionId] = stateBytes.copyOf()
                return true
            }
            override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String, expectedState: ByteArray, nextState: ByteArray): Boolean {
                if (disk.executions[executionId]?.contentEquals(expectedState) != true) return false
                disk.executions[executionId] = nextState.copyOf()
                return true
            }
            override suspend fun claimMigrationSend(ownerId: String, executionId: String, sequence: String, expectedState: ByteArray, nextState: ByteArray, parentId: String) = false
            override suspend fun load(ownerId: String, executionId: String) = disk.executions[executionId]?.copyOf()
        }, { history(it) }, plugins = { PluginInstallation.bundled(false) }, imageReviewPng = { _, _, _ -> "a review drawing".encodeToByteArray() },
            onProviderAttempt = { _, value -> attempt.value = value },
            onRunProgress = { _, value -> if (value != null) progress.value = value },
            saveSafePerformance = { save(it) },
            onDrawingMaterial = { told -> material.update { told.after(it) } })

        private fun completion(prompt: String): String {
            val hole = JSONObject(prompt.substring(prompt.indexOf('{'))).getJSONArray("selected_holes").getJSONObject(0)
            val item = JSONObject().put("id", hole.getString("id"))
            if (model == Model.Unresolved) item.put("status", "unresolved").put("reason", "unsupported")
            else item.put("status", "proposed").put("replacement", hole.getString("source").replace(" randomly", ""))
            return JSONObject().put("results", JSONArray().put(item)).toString()
        }

        /** As the repository names a work: a finished run by its step, one that stopped by its revision. */
        private fun workId(view: PipelineView) =
            if (view.phaseTag == "completed") "${view.executionId}:${view.sequence}" else "safe:${view.executionId}:${view.revision}"

        private fun save(result: PaintResult): String {
            if (saveFails) error("disk full")
            return workId(requireNotNull(result.pipelineView)).also { disk.works[it] = result }
        }

        override suspend fun paint(request: PaintRequest): String {
            drawn += request
            yield()
            return save(direct?.let { pipeline.composeFromDdl(it, request) } ?: pipeline.paint(request))
        }
        override suspend fun requireCamera(modelId: String) = Unit
        override suspend fun warmUp(modelId: String) = Unit
        override suspend fun interpretImage(image: PreparedImageDdlInput, request: PaintRequest) =
            pipeline.interpretImage(request, image).also { drawn += request }
        override suspend fun observe(request: VisionAnalysisRequest): VisionAnalysisResult = error("no on-device model here")
        override suspend fun describe(request: CameraDescriptionRequest): CameraDescriptionResult = error("no on-device model here")
        override suspend fun interpret(request: PaintRequest) = pipeline.interpret(request)
        override suspend fun compose(ddl: String, request: PaintRequest): String {
            if (cutBeforeDrawing) awaitCancellation()
            return save(pipeline.composeFromDdl(ddl, request))
        }
        override suspend fun approve(view: PipelineView): String {
            yield()
            return save(pipeline.approvePatch(view.executionId, view.revision, view.patchProposal!!.proposalDigest))
        }
        override suspend fun decline(view: PipelineView) = pipeline.declinePatch(view.executionId, view.patchProposal!!.proposalDigest)
        override suspend fun resume(executionId: String): String {
            yield()
            return save(pipeline.resume(executionId))
        }
        override suspend fun view(executionId: String) = pipeline.view(executionId)
        override suspend fun savedWork(view: PipelineView): String? =
            workId(view).takeIf(disk.works::containsKey) ?: disk.works.keys.lastOrNull { it.startsWith("safe:${view.executionId}:") }
        override suspend fun end(executionId: String): PipelineView = pipeline.cancel(executionId).also {
            if (it.phaseTag == "completed" && savedWork(it) == null) disk.executions -= executionId
        }

        override fun beginRun(): Boolean {
            ui.value = ui.value.withPhoneRun() ?: return false
            return true
        }
        override fun endRun() = ui.update { it.copy(phoneRunning = false) }
        override fun showMessage(text: String) { messages += text }
        override fun clearNotices() = Unit
        override fun takePhoto() = Unit
        override fun enterExhibit(workId: String) = Unit
        override fun toggleExhibitSound() = Unit
        override fun leaveExhibit() = Unit

        val session = PhoneSession(scope, repository(), Application(), ui, MutableStateFlow(emptyList()), MutableStateFlow(emptyList()), this, this,
            refiner ?: RepositoryPhoneRefiner(repository()), grabs)

        /** What the start of the app finds waiting, by the rule of `restoreActivePipeline`. */
        suspend fun start() {
            val view = pipeline.restore(disk.executions.keys.lastOrNull() ?: return)
            val waits = if (view.phaseTag == "completed") savedWork(view) == null else !view.terminal
            if (waits) session.review.present(view)
        }

        val bands get() = phoneBands(session)
        suspend fun settled() = until { !ui.value.isRunning && !session.drawing.state.value.running && session.review.state.value?.answering != true }
        suspend fun until(condition: () -> Boolean) = withTimeout(30_000) { while (!condition()) delay(5) }

        /** Every test ends here: nothing left behind stops the next picture. */
        suspend fun drawsNext() {
            settled()
            assertNull(session.review.state.value)
            assertFalse(bands.contains(PhoneRunBand.Review))
            model = Model.Draws
            direct = null
            saveFails = false
            answers = { null }
            val before = disk.works.size
            session.drawing.draw("a red circle")
            assertTrue(messages.toString(), session.drawing.state.value.running)
            settled()
            assertNull(session.drawing.state.value.failure)
            assertEquals(before + 1, disk.works.size)
            assertNotNull(session.drawing.state.value.savedWorkId)
        }
    }

    private fun phone(model: Model = Model.Draws, disk: Disk = Disk(), test: suspend (Phone) -> Unit) = runBlocking {
        // The repository behind the library is a hollow object: opening a work ends there.
        val scope = CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]) + CoroutineExceptionHandler { _, _ -> })
        try {
            test(Phone(disk, scope, model))
        } finally {
            scope.cancel()
        }
    }

    private suspend fun review(phone: Phone, ddl: String) {
        phone.direct = ddl
        phone.session.drawing.draw("orange circles")
        phone.settled()
        assertNull(phone.session.drawing.state.value.failure)
        assertEquals(PhoneRunBand.Review, phone.bands.last())
        // Closed without an answer, the band keeps it and nothing else is drawn.
        val sent = phone.drawn.size
        phone.session.navigation.closeSheet()
        phone.session.drawing.setWords("orange circles")
        phone.session.drawing.draw("orange circles")
        assertEquals(PhoneSheet.Review, phone.session.navigation.state.value.sheet)
        assertEquals(sent, phone.drawn.size)
    }

    @Test
    fun wordsAreDrawnOpenedAndNotDrawnAgain() = phone { phone ->
        phone.session.drawing.setWords("a red circle")
        phone.session.drawing.draw("a red circle")
        assertEquals(listOf(PhoneRunBand.Drawing), phone.bands)
        assertEquals(PhoneRoute.Drawing, phone.session.navigation.state.value.path.last())
        phone.settled()
        val state = phone.session.drawing.state.value
        assertEquals(state.savedWorkId, state.completion?.workId)
        assertEquals("", phone.session.drawing.words.value)
        assertEquals("the page itself opens a drawing that was watched", 0, phone.session.haptics.value)
        assertEquals(PhoneScene.entries.minus(PhoneScene.Phrases), state.stageTimes.map { it.stage })
        assertEquals(2, state.material?.instructionCount)
        assertEquals(2, PhoneAssembly.vectors(NativePipelineBridge.lineAnimation(state.material!!.assemblyRequest!!.encodeToByteArray()).decodeToString()).last().instructionCount)
        phone.drawsNext()
    }

    /** ▶ puts a saved work together from its own records. */
    @Test
    fun aSavedWorkIsPutTogetherAgain() = phone { phone ->
        phone.session.drawing.draw("a red circle")
        phone.settled()
        val result = phone.disk.works.values.single()
        val link = result.managedHistoryLink!!
        val work = HistoryItemEntity(id = "w", createdAt = 1, updatedAt = 1, originalInput = "a red circle", normalizedDdl = result.normalizedDdl,
            scoreJson = result.scoreJson, displaySvg = result.displaySvg, stage1Model = MODEL, stage2Model = MODEL,
            renderMetadataJson = result.renderMetadataJson, renderHash = result.renderHash, renderHashShort = result.renderHashShort,
            colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
            renderSeed = result.renderSeed?.toString(), compositionSeed = result.compositionSeed?.toString())
        val context = RoomSharedPipelineStore.buildSavedHistoryLink(work, link).forkContextBytes.decodeToString()
        val answer = NativePipelineBridge.lineAnimation(phone.pipeline.savedAssemblyRequest(work, context)!!.encodeToByteArray()).decodeToString()
        assertEquals(2, PhoneAssembly.vectors(answer).last().instructionCount)
        assertEquals("the last frame is the saved picture", work.displaySvg, PhoneAssembly.vectors(answer).last().svg)
    }

    @Test
    fun aDrawingLeftForAnotherPageStaysInTheBandUntilItIsOpened() = phone { phone ->
        phone.session.drawing.draw("a red circle")
        phone.session.navigation.home()
        phone.settled()
        assertEquals(1, phone.session.haptics.value)
        val workId = phone.session.drawing.state.value.savedWorkId!!
        assertEquals(listOf(PhoneRunBand.Completed(workId)), phone.bands)
        phone.session.navigation.openBand(phone.bands.single())
        phone.until { phone.bands.isEmpty() }
        phone.drawsNext()
    }

    @Test
    fun aPhotoIsDrawnAndThenTheWords() = phone { phone ->
        val photo = PhonePhoto(photo(), "a note")
        phone.session.drawing.setWords("a red circle")
        phone.session.drawing.draw(photo)
        phone.settled()
        val state = phone.session.drawing.state.value
        assertNull(state.failure)
        assertNotNull(state.savedWorkId)
        assertNull(state.undrawnPhoto)
        assertEquals("the words of 「作る」 are not the photo's", "a red circle", phone.session.drawing.words.value)
        assertEquals(listOf("write_image_ddl", "review_image_ddl"), phone.asked)
        phone.session.make()
        assertEquals(PhoneSheet.Make, phone.session.navigation.state.value.sheet)
        phone.drawsNext()
        assertNull(phone.session.drawing.state.value.photo)
    }

    @Test
    fun aPhotoThatFailedOrWasStoppedIsKeptAndDrawnAgain() = phone(Model.Fails) { phone ->
        val photo = PhonePhoto(photo(), "")
        phone.session.drawing.draw(photo)
        phone.settled()
        assertTrue(phone.bands.toString(), (phone.bands.single() as PhoneRunBand.Failed).photo)
        assertSame(photo, phone.session.drawing.state.value.undrawnPhoto)

        phone.model = Model.Waits
        phone.asked.clear()
        phone.session.navigation.openBand(phone.bands.single())
        phone.until { phone.asked.isNotEmpty() }
        assertEquals(listOf(PhoneRunBand.Drawing), phone.bands)
        phone.session.drawing.stop()
        phone.settled()
        assertEquals(listOf(PhoneRunBand.Failed("写真はまだ描かれていません。", photo = true)), phone.bands)

        phone.model = Model.Draws
        phone.session.drawing.retry()
        phone.settled()
        assertNotNull(phone.session.drawing.state.value.savedWorkId)
        assertNull(phone.session.drawing.state.value.undrawnPhoto)
        phone.drawsNext()
    }

    /** The camera holds no run while it prepares the photo, so words may already be drawing when it arrives. */
    @Test
    fun aPhotoThatArrivesDuringADrawingWaitsAndIsNotDrawnBesideIt() = phone(Model.Waits) { phone ->
        phone.session.drawing.draw("a red circle")
        phone.until { phone.asked.isNotEmpty() }
        val photo = PhonePhoto(photo(), "")
        phone.session.drawing.draw(photo)
        assertEquals(1, phone.asked.size)
        assertEquals("a red circle", phone.session.drawing.state.value.source)
        assertEquals(1, phone.messages.size)
        phone.session.drawing.stop()
        phone.settled()
        assertEquals(listOf(PhoneRunBand.Failed("写真はまだ描かれていません。", photo = true)), phone.bands)
        phone.model = Model.Draws
        phone.session.navigation.openBand(phone.bands.single())
        phone.settled()
        assertSame(photo, phone.session.drawing.state.value.photo)
        assertNotNull(phone.session.drawing.state.value.savedWorkId)
        phone.drawsNext()
    }

    @Test
    fun aStoppedDrawingLeavesTheWordsAndLetsTheNextBeDrawn() = phone(Model.Waits) { phone ->
        phone.session.drawing.setWords("orange circles")
        phone.session.drawing.draw("orange circles")
        phone.until { phone.asked.isNotEmpty() }
        phone.session.drawing.stop()
        phone.settled()
        assertTrue(phone.session.drawing.state.value.stopped)
        assertEquals("orange circles", phone.session.drawing.words.value)
        assertEquals(emptyList<PhoneRunBand>(), phone.bands)
        assertEquals(emptyList<PhoneRoute>(), phone.session.navigation.state.value.path)
        // The next start finds nothing waiting.
        phone.start()
        assertNull(phone.session.review.state.value)
        phone.drawsNext()
    }

    @Test
    fun aConnectionThatFailedIsAFailureAndNotAReview() = phone(Model.Fails) { phone ->
        phone.session.drawing.setWords("orange circles")
        phone.session.drawing.draw("orange circles")
        phone.settled()
        assertFalse((phone.bands.single() as PhoneRunBand.Failed).photo)
        assertNull(phone.session.review.state.value)
        assertEquals("orange circles", phone.session.drawing.words.value)
        phone.start()
        assertNull(phone.session.review.state.value)
        phone.session.navigation.openBand(phone.bands.single())
        assertEquals(PhoneSheet.Make, phone.session.navigation.state.value.sheet)
        assertEquals(emptyList<PhoneRunBand>(), phone.bands)
        phone.drawsNext()
    }

    @Test
    fun aProposalTakenLetsTheNextBeDrawn() = phone(Model.Proposes) { phone ->
        review(phone, HOLE)
        assertEquals(PhoneReviewStage.Proposal, phone.session.review.state.value?.stage)
        phone.session.review.approve()
        assertTrue(phone.ui.value.isRunning)
        phone.settled()
        assertFalse(phone.disk.works[phone.session.drawing.state.value.savedWorkId]!!.normalizedDdl!!.contains("randomly"))
        assertEquals("the words of a saved work are not drawn again", "", phone.session.drawing.words.value)
        phone.drawsNext()
    }

    @Test
    fun aProposalLeftKeepsTheInstructionsAndLetsTheNextBeDrawn() = phone(Model.Proposes) { phone ->
        review(phone, HOLE)
        phone.session.review.decline()
        phone.settled()
        assertTrue(phone.disk.works[phone.session.drawing.state.value.savedWorkId]!!.normalizedDdl!!.contains("randomly"))
        phone.drawsNext()
    }

    @Test
    fun aReviewClosedAndTheAppStartedAgainStillAsksAndHasAWayOut() {
        val disk = Disk()
        phone(Model.Proposes, disk) { phone -> review(phone, HOLE) }
        phone(Model.Proposes, disk) { phone ->
            phone.start()
            assertEquals("no page moves", emptyList<PhoneRoute>(), phone.session.navigation.state.value.path)
            assertEquals(listOf(PhoneRunBand.Review), phone.bands)
            assertEquals(PhoneReviewStage.Proposal, phone.session.review.state.value?.stage)
            phone.until { phone.session.review.state.value?.savedWorkId != null }
            phone.session.review.finishReview()
            phone.until { phone.session.review.state.value == null }
        }
        phone(Model.Draws, disk) { phone ->
            phone.start()
            assertNull("an answered review does not come back", phone.session.review.state.value)
            phone.drawsNext()
        }
    }

    /** The app ends during [draw]: what the disk held then is what the next start reads. */
    private fun cutOff(disk: Disk, model: Model, draw: suspend (Phone) -> Unit) = phone(model, disk) { phone ->
        draw(phone)
        val left = LinkedHashMap(disk.executions)
        phone.session.drawing.stop()
        phone.settled()
        disk.executions.clear()
        disk.executions.putAll(left)
    }

    @Test
    fun aRunCutOffBeforeItsPictureGoesOnFromThere() {
        val disk = Disk()
        cutOff(disk, Model.Draws) { phone ->
            phone.cutBeforeDrawing = true
            phone.session.drawing.draw(PhonePhoto(photo(), ""))
            phone.until { phone.drawn.isNotEmpty() }
        }
        phone(Model.Draws, disk) { phone ->
            phone.start()
            assertEquals(PhoneReviewStage.Continue, phone.session.review.state.value?.stage)
            assertEquals(listOf(PhoneRunBand.Review), phone.bands)
            phone.session.review.resume()
            assertTrue(phone.ui.value.isRunning)
            phone.settled()
            assertEquals(phone.session.review.state.value?.problem, 1, disk.works.size)
            phone.drawsNext()
        }
    }

    @Test
    fun aRunCutOffDuringASendReturnsTheWords() {
        val disk = Disk()
        cutOff(disk, Model.Waits) { phone ->
            phone.session.drawing.draw("orange circles")
            phone.until { phone.asked.isNotEmpty() }
        }
        phone(Model.Draws, disk) { phone ->
            phone.start()
            assertTrue(phone.session.review.state.value!!.view.interruptedSend)
            assertEquals(PhoneReviewStage.Blocked, phone.session.review.state.value?.stage)
            phone.session.review.finishReview()
            phone.until { phone.session.review.state.value == null }
            assertEquals("orange circles", phone.session.drawing.words.value)
            phone.start()
            assertNull(phone.session.review.state.value)
            phone.drawsNext()
        }
    }

    @Test
    fun aPictureThatWasNotSavedIsSavedByGoingOn() = phone { phone ->
        phone.saveFails = true
        phone.session.drawing.draw("a red circle")
        phone.settled()
        assertEquals(PhoneReviewStage.Continue, phone.session.review.state.value?.stage)
        phone.session.review.resume()
        phone.settled()
        assertNotNull("the way out stays when the answer fails", phone.session.review.state.value?.problem)
        phone.saveFails = false
        phone.session.review.resume()
        phone.settled()
        assertEquals(1, phone.disk.works.size)
        phone.drawsNext()
    }

    @Test
    fun partsNotFilledCloseWithTheSavedWork() = phone(Model.Unresolved) { phone ->
        review(phone, HOLE)
        val asked = phone.session.review.state.value!!
        assertEquals(PhoneReviewStage.Holes, asked.stage)
        assertNotNull(asked.savedWorkId)
        phone.session.review.finishReview()
        phone.until { phone.session.review.state.value == null }
        assertEquals("", phone.session.drawing.words.value)
        phone.drawsNext()
    }

    @Test
    fun instructionsThatCannotBeDrawnLeaveTheWords() = phone(Model.Fails) { phone ->
        phone.direct = "qwzx."
        phone.session.drawing.setWords("orange circles")
        phone.session.drawing.draw("orange circles")
        phone.settled()
        assertEquals(phone.session.drawing.state.value.failure, PhoneReviewStage.Blocked, phone.session.review.state.value?.stage)
        assertNull(phone.session.review.state.value?.savedWorkId)
        phone.session.review.finishReview(redraw = true)
        phone.until { phone.session.review.state.value == null }
        assertEquals(PhoneSheet.Make, phone.session.navigation.state.value.sheet)
        assertEquals("orange circles", phone.session.drawing.words.value)
        phone.drawsNext()
    }

    @Test
    fun nothingIsDrawnBesideAnotherRunOrWithoutWords() = phone { phone ->
        phone.session.drawing.draw("  ")
        phone.ui.update { it.copy(isDrawing = true) }
        phone.session.drawing.draw("a red circle")
        assertEquals(0, phone.drawn.size)
        assertEquals(2, phone.messages.size)
        assertEquals(listOf(PhoneRunBand.OtherRun), phone.bands)
        phone.ui.update { it.copy(isDrawing = false) }
        phone.drawsNext()
    }

    /** Beside `runSubmit` without a parent: the same values from the describe default. */
    @Test
    fun wordsAreSentWithTheDescribeDefault() {
        val entry = DrawDefaultEntry(drawRoute = DrawRoute.ReadAndDraw, sketchMode = SketchMode.Off, descriptionComposition = true, kotei = true,
            renderWild = true, catalogId = "auto", canvasAspect = "portrait", modelId = MODEL, placement = PositionNotation.Numbers)
        val state = readyState().copy(drawDefaults = DrawDefaultsState(describe = entry), selectedModelId = "openai:other")
        val request = phoneWordsRequest(state, "words", MODEL)
        assertEquals("words", request.description)
        assertEquals(listOf(MODEL, MODEL), listOf(request.stage1Model, request.stage2Model))
        assertEquals("auto", request.colorCatalogId)
        assertEquals(CanvasAspects.newSelectionOrDefault("portrait"), request.canvasAspect)
        assertEquals("auto", request.instructionLang)
        assertEquals("ja", request.uiLang)
        assertFalse(request.sketch.requested)
        assertTrue(request.autoRepair && request.readAndDraw && request.descriptionComposition && request.descriptionReview)
        assertEquals(listOf(true, true), listOf(request.renderWild, request.kotei))
        assertEquals(PositionNotation.Numbers, request.placement)
        assertNull(request.parentHistoryId)
        assertNull(request.inputProvenance)
        // An on-device model draws by stages.
        assertFalse(phoneWordsRequest(state, "words", "local-litert-lm:gemma").readAndDraw)
    }

    private companion object {
        const val MODEL = "openai:gpt-6.1-terra"
        const val HOLE = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."

        fun readyState() = InkuUiState(
            message = null,
            providerSettings = listOf(ProviderSettingEntity("openai", "OpenAI", "openai", "https://api.openai.com/v1", "kept",
                """["gpt-6.1-terra"]""", isEnabled = true, isDefaultLocal = false, updatedAt = 0)),
            modelPurposes = mapOf("openai" to mapOf("gpt-6.1-terra" to listOf("llm", "vision"))),
            drawDefaults = DrawDefaultsState(
                describe = DrawDefaultEntry(modelId = MODEL, drawRoute = DrawRoute.Stages, sketchMode = SketchMode.Off),
                image = DrawDefaultEntry(modelId = MODEL, sketchMode = SketchMode.Off, canvasAspect = IMAGE_CANVAS_MATCH_ID)),
        )

        fun repository(): InkuRepository = Class.forName("sun.misc.Unsafe").let { type ->
            val unsafe = type.getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null)
            type.getMethod("allocateInstance", Class::class.java).invoke(unsafe, InkuRepository::class.java) as InkuRepository
        }

        fun photo(): PreparedImageDdlInput {
            val jpeg = "a photo".encodeToByteArray()
            val canvas = ImageDdlCanvas.of(NativePipelineBridge, 800, 600)
            return PreparedImageDdlInput(jpeg, PipelineImageReference.of(jpeg, "image/jpeg", canvas.sentWidth, canvas.sentHeight), 800, 600, canvas.nearestFormatId)
        }
    }
}

/** No work can be moved. */
internal object NoPhoneGrabStore : PhoneGrabStore {
    override suspend fun open(workId: String): PhoneGrabDraft = throw app.inku.mobile.pipeline.GrabRefused("grab_unavailable")
    override suspend fun save(draft: PhoneGrabDraft): app.inku.mobile.data.db.HistoryItemEntity = throw app.inku.mobile.pipeline.GrabRefused("grab_unavailable")
}
