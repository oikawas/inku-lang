package app.inku.mobile.ui.phone

import android.os.SystemClock
import app.inku.mobile.InkuApplication
import app.inku.mobile.data.model.CameraInputOrigin
import app.inku.mobile.data.model.CameraInputProvenance
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.llm.CameraDescriptionPrompts
import app.inku.mobile.llm.CameraDescriptionRequest
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.pipeline.DrawingMaterial
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PipelineInteractionRequired
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.pipeline.PreparedImageDdlInput
import app.inku.mobile.pipeline.RunProgress
import app.inku.mobile.pipeline.SketchInput
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.ui.DrawRoute
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.camera.CameraImageDdl
import app.inku.mobile.ui.hasDescription
import app.inku.mobile.ui.home.DrawingNotificationHelper
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.pipelineAttentionFromView
import app.inku.mobile.ui.resolvedDrawDefaultModel
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.resolveImageCanvasAspect
import app.inku.mobile.ui.trimDescription
import app.inku.mobile.ui.visionModelIds
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The camera's photo, kept in memory until its work is saved. */
class PhonePhoto(
    val image: PreparedImageDdlInput,
    /** The source note its Exif gave, by the setting. */
    val provenance: String,
)

/** A stage that has answered, and when. */
data class PhoneStageTime(val stage: PhoneScene, val at: Long)

data class PhoneCompletion(val workId: String, val savedAt: Long)

/** One drawing, from its start until the next one. Times are `SystemClock.elapsedRealtime()`. */
data class PhoneDrawingState(
    val running: Boolean = false,
    /** What is being drawn: these words, or [photo]. */
    val source: String = "",
    val photo: PhonePhoto? = null,
    val canvasAspect: String = "",
    val startedAt: Long? = null,
    val stage: PhoneScene = PhoneScene.Source,
    val stageTimes: List<PhoneStageTime> = emptyList(),
    val material: DrawingMaterial? = null,
    /** Why it ended without a work; a stop is [stopped]. */
    val failure: String? = null,
    val stopped: Boolean = false,
    /** Drawn, and not opened yet. */
    val completion: PhoneCompletion? = null,
    val executionId: String? = null,
    /** The stop was pressed and the run has not ended yet. */
    val stopping: Boolean = false,
    val progress: RunProgress? = null,
    /** When each of [progress]'s finished stages answered. */
    val milestones: List<Long> = emptyList(),
    val instructionsAt: Long? = null,
    val scoreAt: Long? = null,
    /** An on-device model looks at the photo before any stage the core reports. */
    val readingPhoto: Boolean = false,
    /** The work this drawing became; it stays after [completion] was opened. */
    val savedWorkId: String? = null,
    /** A photo that arrived while something else was drawn or waited for the author. */
    val waitingPhoto: PhonePhoto? = null,
) {
    /** The photos that still have to be drawn: this drawing's own first, then the one that waits. */
    internal val undrawnPhotos: List<PhonePhoto> get() = listOfNotNull(photo?.takeIf { !running && savedWorkId == null }, waitingPhoto)
    val undrawnPhoto: PhonePhoto? get() = undrawnPhotos.firstOrNull()

    internal fun received(progress: RunProgress, now: Long): PhoneDrawingState {
        val more = progress.finished.size - milestones.size
        // A resumed or repeated report never takes a stage back.
        if (more < 0) return this
        return copy(executionId = progress.executionId, progress = progress, milestones = milestones + List(more) { now },
            readingPhoto = readingPhoto && progress.finished.isEmpty() && progress.current == null)
    }

    internal fun received(material: DrawingMaterial, now: Long): PhoneDrawingState {
        val instructions = material.instructions != null
        val scene = when {
            instructions -> PhoneScene.Instructions
            PhoneStory.phrases(material.answer, source).isNotEmpty() -> PhoneScene.Phrases
            else -> PhoneScene.Source
        }.coerceAtLeast(stage)
        return copy(
            executionId = material.executionId,
            material = material,
            instructionsAt = instructionsAt ?: now.takeIf { instructions },
            scoreAt = scoreAt ?: now.takeIf { material.instructionCount != null },
        ).at(scene, now)
    }

    internal fun at(scene: PhoneScene, now: Long): PhoneDrawingState =
        if (scene == stage) this else copy(stage = scene, stageTimes = stageTimes + PhoneStageTime(scene, now))
}

/** What a run from words is drawn with: the describe default, and no parent. */
internal fun phoneWordsRequest(state: InkuUiState, words: String, modelId: String): PaintRequest {
    val defaults = state.drawDefaults.describe
    return PaintRequest(
        description = words,
        stage1Model = modelId,
        stage2Model = modelId,
        colorCatalogId = CatalogSelection.normalizedSelectionId(defaults.catalogId),
        canvasAspect = CanvasAspects.newSelectionOrDefault(defaults.canvasAspect),
        autoRepair = true,
        instructionLang = InstructionLanguages.AUTO,
        uiLang = state.uiLanguage.code,
        sketch = SketchInput(requested = defaults.sketchMode == SketchMode.On),
        renderWild = defaults.renderWild,
        // An on-device model draws by stages, whatever the default says.
        readAndDraw = defaults.drawRoute == DrawRoute.ReadAndDraw && !isLocalVisionModel(modelId),
        descriptionComposition = defaults.descriptionComposition,
        descriptionReview = modelId in visionModelIds(state),
        kotei = defaults.kotei,
        placement = defaults.placement,
    )
}

/** What a photo is drawn with: the image default. [description] is its note, or what an on-device model wrote. */
internal fun phonePhotoRequest(
    state: InkuUiState,
    image: PreparedImageDdlInput,
    description: String,
    modelId: String,
    provenance: CameraInputProvenance,
): PaintRequest {
    val defaults = state.drawDefaults.image
    return PaintRequest(
        description = description,
        stage1Model = modelId,
        stage2Model = modelId,
        colorCatalogId = CatalogSelection.normalizedSelectionId(defaults.catalogId),
        canvasAspect = resolveImageCanvasAspect(defaults.canvasAspect, image.nearestFormatId),
        autoRepair = true,
        instructionLang = InstructionLanguages.AUTO,
        uiLang = state.uiLanguage.code,
        sketch = SketchInput(),
        inputProvenance = provenance,
        renderWild = defaults.renderWild,
        canvasFit = CameraImageDdl.CANVAS_FIT.takeIf { CameraImageDdl.usesImageDdl(modelId) },
    )
}

/**
 * A run that stopped with nothing for the author to answer: a connection or a
 * model failed, and neither a work nor a hole is left of it.
 */
internal fun phoneRunFailed(view: PipelineView, savedWorkId: String?): Boolean =
    view.phaseTag in setOf("failed", "cancelled") && savedWorkId == null && view.patchProposal == null &&
        view.coreCanResume != true && view.coreHoleIssues.isNullOrEmpty()

private val MACHINE_CODE = Regex("[a-z][a-z0-9_:]*")

/** A bare machine code says nothing to the author. */
internal fun phoneFailureText(error: Throwable, strings: InkuStrings, couldNotDraw: String): String =
    messageFor(error, strings, couldNotDraw).ifBlank { couldNotDraw }.let { if (MACHINE_CODE.matches(it)) couldNotDraw else it }

/**
 * The phone's own drawing, from words or a photo. It calls the repository
 * itself, one run at a time over the whole app (`PhoneSession.begin`).
 */
class PhoneDrawing internal constructor(private val session: PhoneSession) {
    private val mutableState = MutableStateFlow(PhoneDrawingState())
    val state: StateFlow<PhoneDrawingState> = mutableState.asStateFlow()

    private val mutableWords = MutableStateFlow("")
    /** The draft of 「作る」: it stays through a stop and a failure. */
    val words: StateFlow<String> = mutableWords.asStateFlow()

    private val runner get() = session.runner
    private val texts get() = phoneDrawingStrings(session.ui.value.uiLanguage)
    private var job: Job? = null

    fun setWords(text: String) {
        mutableWords.value = text
    }

    /** The example put in last. It outlives a drawing, whose failure or review brings the words back. */
    private var example = ""

    /** Until 「作る」 shows the example just put in: from its beginning, without the keyboard. */
    internal var exampleArrived = false

    internal fun putExample(text: String) {
        setWords(text)
        example = text
        exampleArrived = true
    }

    /** The author's own words are in 「作る」: an example can be chosen again and is not among them. */
    internal val hasWriting: Boolean get() = trimDescription(words.value).let { it.isNotEmpty() && it != trimDescription(example) }

    fun draw(words: String) {
        val text = trimDescription(words)
        if (!hasDescription(text)) return session.showMessage(session.strings.promptEmpty)
        mutableWords.value = words
        if (session.review.state.value != null) return session.navigation.openSheet(PhoneSheet.Review)
        val ui = session.ui.value
        val modelId = readyModel(ui, DrawDefaultPurpose.Describe) ?: return
        val request = phoneWordsRequest(ui, text, modelId)
        start(PhoneDrawingState(source = text, canvasAspect = request.canvasAspect, waitingPhoto = state.value.undrawnPhoto)) {
            runner.paint(request)
        }
    }

    /**
     * Also where [PhoneHost.takePhoto] hands the photo over. The camera holds
     * no run while it prepares one, so other words may be drawing by now: the
     * photo then waits, and the band draws it later.
     */
    fun draw(photo: PhonePhoto) {
        if (state.value.running) return keep(photo, texts.photoWaits)
        if (session.review.state.value != null) {
            // The photo the review is about is already kept.
            if (state.value.photo !== photo) keep(photo)
            return session.navigation.openSheet(PhoneSheet.Review)
        }
        val ui = session.ui.value
        val modelId = readyModel(ui, DrawDefaultPurpose.Image) ?: return keep(photo)
        val canvas = resolveImageCanvasAspect(ui.drawDefaults.image.canvasAspect, photo.image.nearestFormatId)
        val started = start(PhoneDrawingState(photo = photo, canvasAspect = canvas,
            waitingPhoto = state.value.undrawnPhotos.firstOrNull { it !== photo })) { drawPhoto(ui, photo, modelId) }
        if (!started) keep(photo)
    }

    /** The same photo again; words come back to their window. A photo that only waited is drawn too. */
    fun retry() {
        val now = state.value
        now.undrawnPhoto?.takeIf { it === now.photo || now.failure == null }?.let { return draw(it) }
        dismissFailure()
        session.navigation.close(PhoneRoute.Drawing)
        session.navigation.openSheet(PhoneSheet.Make)
    }

    /** Ends the run and waits for it in the background; the words and the photo stay. */
    fun stop() {
        if (!state.value.running) return
        mutableState.update { it.copy(stopping = true) }
        job?.cancel()
    }

    /** The work was seen, so the band no longer offers it. */
    fun opened(workId: String) =
        mutableState.update { if (it.completion?.workId == workId) it.copy(completion = null, photo = null) else it }

    /** The photo the band offers. */
    internal fun drawUndrawnPhoto() {
        state.value.undrawnPhoto?.let(::draw)
    }

    /** The band's ×: the drawing that failed goes with its photo; or else the photo that waited. */
    fun dismissFailure() = mutableState.update {
        when {
            it.running -> it.copy(waitingPhoto = null)
            it.failure != null || it.undrawnPhoto !== it.waitingPhoto -> PhoneDrawingState(completion = it.completion, waitingPhoto = it.waitingPhoto)
            else -> it.copy(waitingPhoto = null)
        }
    }

    /** The band's × beside a photo that waits. */
    internal fun dismissPhoto() = mutableState.update { if (it.photo != null && it.undrawnPhoto === it.photo) it.copy(photo = null, failure = null) else it.copy(waitingPhoto = null) }

    /** True while a review of [executionId] is about the photo at hand. */
    internal fun holdsPhotoOf(executionId: String): Boolean =
        state.value.let { it.photo != null && it.savedWorkId == null && it.executionId == executionId }

    /** A review ended with [workId]: what it drew is not drawn again. */
    internal fun settle(executionId: String, workId: String, description: String?) {
        val drawn = state.value.takeIf { it.executionId == executionId }
        if (drawn?.photo == null) clearDraft(drawn?.source ?: description.orEmpty())
        if (drawn != null) mutableState.update { it.copy(savedWorkId = workId, failure = null) }
    }

    /** A review was given up: its photo goes, one that waits stays. */
    internal fun giveUp(executionId: String) =
        mutableState.update { if (it.executionId == executionId && !it.running) it.copy(photo = null, failure = null) else it }

    /** The model of [purpose], or null after opening what is missing. */
    private fun readyModel(ui: InkuUiState, purpose: DrawDefaultPurpose): String? {
        val model = resolvedDrawDefaultModel(ui, purpose)?.takeIf { phoneDrawGuide(ui, purpose).ready }
        if (model == null) session.navigation.openSheet(PhoneSheet.Guide(purpose))
        return model
    }

    private fun keep(photo: PhonePhoto, message: String? = null) {
        // One photo waits at a time: the last one taken.
        mutableState.update { if (it.photo === photo && !it.running) it else it.copy(waitingPhoto = photo) }
        message?.let(session::showMessage)
    }

    private fun start(first: PhoneDrawingState, run: suspend () -> String): Boolean {
        if (!session.begin()) {
            session.showMessage(texts.anotherRun)
            return false
        }
        // The flows keep the last run's report; this one's has another id.
        val before = setOfNotNull(runner.progress.value?.executionId, runner.material.value?.executionId)
        val now = now()
        mutableState.value = first.copy(running = true, startedAt = now, stageTimes = listOf(PhoneStageTime(PhoneScene.Source, now)))
        session.clearNotices()
        session.navigation.showDrawing()
        // Undispatched, so that a stop pressed at once still finds the run's own end.
        job = session.scope.launch(start = CoroutineStart.UNDISPATCHED) {
            val following = launch { follow(before) }
            try {
                val workId = run()
                withContext(NonCancellable) { finished(workId, before) }
            } catch (error: Throwable) {
                val stopped = error is CancellationException && !currentCoroutineContext().isActive
                withContext(NonCancellable) { ended(error, stopped, before) }
                if (stopped) throw error
            } finally {
                following.cancel()
                session.end()
            }
        }
        return true
    }

    private suspend fun follow(before: Set<String>) = kotlinx.coroutines.coroutineScope {
        launch {
            runner.progress.collect { report ->
                if (report != null && report.executionId !in before) mutableState.update { if (it.running) it.received(report, now()) else it }
            }
        }
        launch {
            runner.material.collect { material ->
                if (material != null && material.executionId !in before) mutableState.update { if (it.running) it.received(material, now()) else it }
            }
        }
    }

    private suspend fun drawPhoto(ui: InkuUiState, photo: PhonePhoto, modelId: String): String {
        runner.requireCamera(modelId)
        val image = photo.image
        val request: PaintRequest
        val written = if (CameraImageDdl.usesImageDdl(modelId)) {
            request = phonePhotoRequest(ui, image, photo.provenance.trim(), modelId,
                CameraImageDdl.provenance(CameraInputOrigin.Camera, modelId, image))
            runner.interpretImage(image, request)
        } else {
            mutableState.update { it.copy(readingPhoto = true) }
            runner.warmUp(modelId)
            val observation = VisionAnalysisRequest(normalizedJpeg = image.jpeg, width = image.reference.width,
                height = image.reference.height, languageCode = ui.uiLanguage.code, modelId = modelId)
            val analysis = runner.observe(observation)
            if (analysis.text.isBlank()) throw IllegalStateException(session.strings.cameraEmptyResult)
            val described = runner.describe(CameraDescriptionRequest(observation = analysis.text.trim(), modelId = modelId,
                languageCode = ui.uiLanguage.code))
            request = phonePhotoRequest(ui, image, described.text, modelId,
                CameraInputProvenance.fromAnalysis(observation, analysis, CameraInputOrigin.Camera)
                    .copy(descriptionModelId = described.modelId, descriptionPromptVersion = CameraDescriptionPrompts.VERSION))
            runner.interpret(request)
        }
        return runner.compose(written.normalizedDdl, request.copy(executionId = written.executionId))
    }

    private fun finished(workId: String, before: Set<String>) {
        val now = now()
        val watching = watching()
        mutableState.update { running ->
            // The last report may not have been collected yet.
            val reported = runner.progress.value?.takeIf { it.executionId !in before }?.let { running.received(it, now) } ?: running
            val told = runner.material.value?.takeIf { it.executionId !in before }?.let { reported.received(it, now) } ?: reported
            told.copy(running = false, stopping = false, readingPhoto = false, savedWorkId = workId, completion = PhoneCompletion(workId, now))
                .at(PhoneScene.Picture, now)
        }
        if (state.value.photo == null) clearDraft(state.value.source)
        // Seen, the page puts the picture together and opens the work itself.
        if (watching) return
        session.navigation.close(PhoneRoute.Drawing)
        if (foreground()) session.haptic()
        else DrawingNotificationHelper.notifyDrawingCompleted(session.application, session.strings.quickDrawNotificationTitle,
            session.strings.quickDrawNotificationBody, workId)
    }

    private suspend fun ended(error: Throwable, stopped: Boolean, before: Set<String>) {
        val waiting = (error as? PipelineInteractionRequired)?.view
        val executionId = waiting?.executionId
            ?: listOfNotNull(runner.material.value?.executionId, runner.progress.value?.executionId).firstOrNull { it !in before }
        if (stopped) {
            // Between writing a photo's instructions and drawing them no call is under way to cancel its run.
            val view = executionId?.let { runCatching { runner.end(it) }.getOrNull() }
            // It was saved in the moment of the stop: a work is never thrown away unseen.
            val saved = view?.takeIf { it.phaseTag == "completed" }?.let { runCatching { runner.savedWork(it) }.getOrNull() }
            if (saved != null) return finished(saved, before)
            idle { it.copy(stopped = true) }
            return session.navigation.close(PhoneRoute.Drawing)
        }
        val view = waiting ?: executionId?.let { runCatching { runner.view(it) }.getOrNull() }
        val saved = view?.let { runCatching { runner.savedWork(it) }.getOrNull() }
        // Its picture is drawn and only the save failed: it can go on from there.
        val unsaved = waiting == null && view?.phaseTag == "completed" && saved == null
        if (view != null && (unsaved || (waiting != null && !phoneRunFailed(view, saved)))) {
            idle { it.copy(executionId = view.executionId) }
            return session.review.present(view, saved)
        }
        val reason = if (waiting != null) {
            pipelineAttentionFromView(waiting, session.strings, session.ui.value.chatGptPlan.runFailures[waiting.executionId])
        } else phoneFailureText(error, session.strings, texts.couldNotDraw)
        executionId?.let { runCatching { runner.end(it) } }
        idle { it.copy(failure = reason) }
    }

    private fun idle(change: (PhoneDrawingState) -> PhoneDrawingState) =
        mutableState.update { change(it.copy(running = false, stopping = false, readingPhoto = false)) }

    private fun clearDraft(drawn: String) = mutableWords.update { if (trimDescription(it) == trimDescription(drawn)) "" else it }

    /** The page is on view, with the app in front: also a page left open behind another app is not watched. */
    private fun watching() = session.navigation.state.value.path.lastOrNull() == PhoneRoute.Drawing && foreground()

    private fun foreground() = (session.application as? InkuApplication)?.activityForeground?.value != false

    private fun now() = SystemClock.elapsedRealtime()
}
