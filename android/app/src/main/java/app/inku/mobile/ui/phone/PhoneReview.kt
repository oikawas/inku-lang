package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.PipelineInteractionRequired
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.ui.i18n.phoneDrawingStrings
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
import org.json.JSONObject

/** What a stopped run asks the author. */
enum class PhoneReviewStage {
    /** A patch to take or to leave. */
    Proposal,
    /** The run can go on, or it drew a work that was not saved. */
    Continue,
    /** Phrases the core could not fill. */
    Holes,
    /** It cannot be drawn as it is. */
    Blocked,
}

data class PhoneReviewState(
    val view: PipelineView,
    val stage: PhoneReviewStage,
    /** The work the run had saved before it stopped, if it had. */
    val savedWorkId: String? = null,
    val answering: Boolean = false,
    /** Why the last answer did not go through; the ways out are offered with it. */
    val problem: String? = null,
) {
    val executionId: String get() = view.executionId
}

/** The first row that holds decides (plan §3). */
internal fun phoneReviewStage(view: PipelineView): PhoneReviewStage = when {
    view.patchProposal != null -> PhoneReviewStage.Proposal
    // A finished run waits here only when its work was not saved.
    view.coreCanResume == true || view.phaseTag == "completed" -> PhoneReviewStage.Continue
    !view.coreHoleIssues.isNullOrEmpty() -> PhoneReviewStage.Holes
    else -> PhoneReviewStage.Blocked
}

/** The words the author wrote for [view]'s run; null for a photo, whose description is only its note. */
internal fun phoneReviewWords(view: PipelineView): String? {
    val options = runCatching { JSONObject(view.hostContextJson).optJSONObject("result_options") }.getOrNull()
    return view.description?.takeIf { options == null || options.isNull("input_provenance") }
}

/**
 * A run that waits for the author. Each answer goes to the repository; a run
 * that stops again after one is asked about again.
 */
class PhoneReview internal constructor(private val session: PhoneSession) {
    private val mutableState = MutableStateFlow<PhoneReviewState?>(null)
    val state: StateFlow<PhoneReviewState?> = mutableState.asStateFlow()

    private val runner get() = session.runner
    private val texts get() = phoneDrawingStrings(session.ui.value.uiLanguage)
    private var job: Job? = null

    /** A drawing stopped here, or the start of the app found one that had. No screen moves. */
    fun present(view: PipelineView, savedWorkId: String? = null) {
        mutableState.value = PhoneReviewState(view, phoneReviewStage(view), savedWorkId)
        if (savedWorkId != null) return
        session.scope.launch {
            val saved = savedWork(view) ?: return@launch
            mutableState.update { if (it?.executionId == view.executionId && it.savedWorkId == null) it.copy(savedWorkId = saved) else it }
        }
    }

    fun approve() = answer { view ->
        finishWith(runner.approve(view))
    }

    fun decline() = answer { view ->
        ask(runner.decline(view))
        // The instructions as written are drawn and saved: nothing is left to look at.
        val left = state.value
        if (left?.savedWorkId != null && left.stage != PhoneReviewStage.Proposal) leave(left, redraw = false)
    }

    fun resume() = answer { view ->
        finishWith(runner.resume(view.executionId))
    }

    /** Ends the answer under way; the review stays, with its ways out. */
    fun stop() {
        if (state.value?.answering == true) job?.cancel()
    }

    /**
     * The only way out. The stopped run ends before the band goes down: the
     * mark alone would come back at the next start. The saved work opens; or
     * else the words go back to their window, which [redraw] opens (or draws
     * the same photo again).
     */
    fun finishReview(redraw: Boolean = false) {
        val asked = state.value ?: return
        if (asked.answering) return
        mutableState.value = asked.copy(answering = true)
        session.scope.launch(start = CoroutineStart.UNDISPATCHED) { withContext(NonCancellable) { leave(asked, redraw) } }
    }

    private suspend fun leave(asked: PhoneReviewState, redraw: Boolean) {
        val saved = asked.savedWorkId ?: savedWork(asked.view)
        // A run that is already gone must not hold the next drawing.
        runCatching { runner.end(asked.executionId) }
        if (saved != null) return finishWith(saved)
        val photo = session.drawing.holdsPhotoOf(asked.executionId)
        close()
        val words = phoneReviewWords(asked.view)
        if (!photo && words != null && session.drawing.words.value.isBlank()) session.drawing.setWords(words)
        when {
            redraw && photo -> session.drawing.retry()
            redraw -> session.navigation.openSheet(PhoneSheet.Make)
            photo -> session.drawing.giveUp(asked.executionId)
        }
    }

    private fun finishWith(workId: String) {
        state.value?.let { session.drawing.settle(it.executionId, workId, it.view.description) }
        close()
        session.openWork(workId)
    }

    private fun close() {
        mutableState.value = null
        if (session.navigation.state.value.sheet == PhoneSheet.Review) session.navigation.closeSheet()
    }

    private suspend fun ask(view: PipelineView, problem: String? = null) {
        val saved = savedWork(view)
        mutableState.update { current ->
            current?.copy(view = view, stage = phoneReviewStage(view), savedWorkId = saved ?: current.savedWorkId, problem = problem)
        }
    }

    private fun answer(send: suspend (PipelineView) -> Unit) {
        val asked = state.value ?: return
        if (asked.answering) return
        if (!session.begin()) return session.showMessage(texts.anotherRun)
        mutableState.value = asked.copy(answering = true, problem = null)
        job = session.scope.launch(start = CoroutineStart.UNDISPATCHED) {
            try {
                send(asked.view)
            } catch (error: Throwable) {
                val stopped = error is CancellationException && !currentCoroutineContext().isActive
                withContext(NonCancellable) { notAnswered(asked, error, stopped) }
                if (stopped) throw error
            } finally {
                mutableState.update { if (it?.executionId == asked.executionId) it.copy(answering = false) else it }
                session.end()
            }
        }
    }

    private suspend fun notAnswered(asked: PhoneReviewState, error: Throwable, stopped: Boolean) {
        if (error is PipelineInteractionRequired) return ask(error.view)
        val view = runCatching { runner.view(asked.executionId) }.getOrNull() ?: asked.view
        // Saved in the moment it was stopped or failed: there is nothing left to ask.
        if (view.phaseTag == "completed") savedWork(view)?.let { return finishWith(it) }
        ask(view, if (stopped) session.strings.statusStopped else phoneFailureText(error, session.strings, texts.couldNotDraw))
    }

    private suspend fun savedWork(view: PipelineView): String? = runCatching { runner.savedWork(view) }.getOrNull()
}
