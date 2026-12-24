package app.inku.mobile.ui.phone

import android.os.SystemClock
import android.util.Log
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.refinement.RefinementPlan
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.PipelineInteractionRequired
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.pipelineAttentionFromView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** The card of an option that is not a saved work yet. */
data class PhoneLane(
    val id: Long,
    /** What it changes, as a derivation kind. */
    val kind: String,
    /** The tool, the model or the form it is drawn with. */
    val detail: String? = null,
    val state: State = State.Waiting,
    /** The work it was saved as; that work's own card takes its place. */
    val workId: String? = null,
) {
    sealed interface State {
        data object Waiting : State
        data object Drawing : State
        data object Saved : State
        data class Failed(val reason: String) : State
    }
}

/** A drawn option and what its save records. */
class PhoneCandidate(
    val plan: RefinementPlan,
    val result: PaintResult,
    val stage1ModelId: String? = null,
    val stage2ModelId: String? = null,
)

/** One option: what it changes and how it is drawn (`saveHistory = false`). */
class PhoneSeriesJob(val kind: String, val detail: String? = null, val draw: suspend () -> PhoneCandidate)

sealed interface PhoneSeriesNotice {
    /** Nothing of this kind can be changed. */
    data object Nothing : PhoneSeriesNotice
    /** Everything there is has been drawn. */
    data object AllDrawn : PhoneSeriesNotice
    data object Stopped : PhoneSeriesNotice
    data class Failed(val reason: String) : PhoneSeriesNotice
}

/** The options to draw, and what to say when there are fewer than asked for. */
class PhoneSeriesPlan(val jobs: List<PhoneSeriesJob>, val shortage: PhoneSeriesNotice? = null)

data class PhoneSeriesRunState(
    val running: Boolean = false,
    val seriesKey: String? = null,
    val parentId: String? = null,
    /** What the run changes, as a derivation kind. */
    val kind: String? = null,
    val lanes: List<PhoneLane> = emptyList(),
    val notice: PhoneSeriesNotice? = null,
    /** How many of [total] options have ended. */
    val done: Int = 0,
    val total: Int = 0,
    /** The stop was pressed and the option under way has not ended yet. */
    val stopping: Boolean = false,
)

/** How long a saved option's card waits for the work's own tile. */
private const val LISTED_MILLIS = 10_000L

/**
 * The refinement of one work of a series. The session owns it, so it goes on
 * when its page closes: each option is drawn after the other, saved as soon as
 * it is drawn, and stays when a later one fails or the run is stopped.
 */
class PhoneSeriesRun internal constructor(private val session: PhoneSession) {
    private val mutableState = MutableStateFlow(PhoneSeriesRunState())
    val state: StateFlow<PhoneSeriesRunState> = mutableState.asStateFlow()

    private val runner get() = session.runner
    private val refiner get() = session.refiner
    private val texts get() = phoneDrawingStrings(session.ui.value.uiLanguage)
    private var job: Job? = null
    private var laneIds = 0L

    /** 「色を変える」: the next three colors [workId] has not been given. */
    fun startColors(workId: String, seriesKey: String): Boolean =
        start(workId, seriesKey, "catalog_change", COUNT) { refiner.colors(workId, seriesKey, COUNT) }

    /** 「てざわりを変える」: the next three tools. */
    fun startTouches(workId: String, seriesKey: String): Boolean {
        val japanese = !session.ui.value.uiLanguage.isEnglish
        return start(workId, seriesKey, "tool_change", COUNT) { refiner.touches(workId, seriesKey, COUNT, japanese) }
    }

    /**
     * Shows [count] cards of [kind] while [plan] names the options, then draws
     * and saves them. False when another run is going. [plan] and each draw run
     * off the main thread.
     */
    fun start(workId: String, seriesKey: String, kind: String, count: Int, plan: suspend () -> PhoneSeriesPlan): Boolean =
        run(workId, seriesKey, kind, count) {
            val planned = io(plan)
            val lanes = planned.jobs.map { lane(it.kind, it.detail) }
            mutableState.update { it.copy(lanes = lanes, total = lanes.size) }
            planned.jobs.forEachIndexed { index, option ->
                drawAndSave(workId, seriesKey, lanes[index].id, option)
                mutableState.update { it.copy(done = it.done + 1) }
            }
            planned.shortage
        }

    /**
     * One option that saves its own work: the edited words, which may stop for
     * [PhoneReview] as any drawing does. False also while a review waits.
     */
    fun startSaving(workId: String, seriesKey: String, kind: String, draw: suspend () -> HistoryItemEntity): Boolean {
        if (session.review.state.value != null) return false
        return run(workId, seriesKey, kind, 1) {
            val lane = state.value.lanes.single().id
            set(lane) { it.copy(state = PhoneLane.State.Drawing) }
            val before = reported()
            try {
                saved(seriesKey, lane, io(draw).id)
            } catch (error: Throwable) {
                val stopped = stoppedBy(error)
                withContext(NonCancellable) { notSaved(error, stopped, seriesKey, lane, before) }
                if (stopped) throw error
            }
            mutableState.update { it.copy(done = 1) }
            null
        }
    }

    /** What was saved stays. The option under way ends first; its picture is thrown away. */
    fun stop() {
        if (!state.value.running) return
        mutableState.update { it.copy(stopping = true) }
        job?.cancel()
    }

    /** The band's ×: the notice and the failed cards. */
    fun clearNotice() = mutableState.update { if (it.running) it else PhoneSeriesRunState() }

    /** The page's × beside the notice; the failed cards have their own. */
    fun dismissNotice() = mutableState.update { if (it.running) it else it.copy(notice = null) }

    fun dismissLane(id: Long) = mutableState.update { if (it.running) it else it.copy(lanes = it.lanes.filterNot { lane -> lane.id == id }) }

    private fun run(workId: String, seriesKey: String, kind: String, count: Int, draw: suspend () -> PhoneSeriesNotice?): Boolean {
        if (!session.begin()) return false
        mutableState.value = PhoneSeriesRunState(running = true, seriesKey = seriesKey, parentId = workId, kind = kind,
            lanes = List(count) { lane(kind) }, total = count)
        session.clearNotices()
        // Undispatched, so that a stop pressed at once still finds the run's own end.
        job = session.scope.launch(start = CoroutineStart.UNDISPATCHED) {
            var notice: PhoneSeriesNotice? = PhoneSeriesNotice.Stopped
            try {
                notice = draw()
            } catch (error: Throwable) {
                if (stoppedBy(error)) throw error
                notice = PhoneSeriesNotice.Failed(reason(error))
            } finally {
                ended(notice)
                session.end()
            }
        }
        return true
    }

    private fun ended(notice: PhoneSeriesNotice?) {
        mutableState.update { state ->
            state.copy(running = false, stopping = false, notice = notice,
                lanes = state.lanes.filter { it.workId != null || it.state is PhoneLane.State.Failed })
        }
        val saved = state.value.lanes.filter { it.workId != null }
        val seriesKey = state.value.seriesKey
        if (saved.isEmpty() || seriesKey == null) return
        // A saved card stays until its tile is listed, or the place would be empty for a moment.
        session.scope.launch {
            val works = saved.mapNotNull(PhoneLane::workId)
            runCatching {
                withTimeoutOrNull(LISTED_MILLIS) {
                    session.library.works(seriesKey).first { listed -> listed.map { it.item.id }.containsAll(works) }
                }
            }
            val ids = saved.map(PhoneLane::id)
            mutableState.update { state -> state.copy(lanes = state.lanes.filterNot { it.id in ids }) }
        }
    }

    private suspend fun drawAndSave(workId: String, seriesKey: String, lane: Long, option: PhoneSeriesJob) {
        currentCoroutineContext().ensureActive()
        set(lane) { it.copy(state = PhoneLane.State.Drawing) }
        val before = reported()
        var candidate: PhoneCandidate? = null
        try {
            val started = SystemClock.elapsedRealtime()
            val drawn = io(option.draw)
            candidate = drawn
            val elapsed = SystemClock.elapsedRealtime() - started
            // A stop that comes while a picture is saved does not cut it.
            withContext(NonCancellable) { saved(seriesKey, lane, io { refiner.save(workId, drawn, elapsed) }) }
        } catch (error: Throwable) {
            // The option's own run ends with it: the next start would bring it back.
            val left = (error as? PipelineInteractionRequired)?.view?.executionId ?: candidate?.result?.pipelineView?.executionId ?: begunSince(before)
            withContext(NonCancellable) { end(left) }
            if (stoppedBy(error)) throw error
            Log.w("PhoneSeriesRun", "an option could not be drawn", error)
            set(lane) { it.copy(state = PhoneLane.State.Failed(reason(error))) }
        }
    }

    /** As a drawing of 「作る」 ends without its work (`PhoneDrawing`). */
    private suspend fun notSaved(error: Throwable, stopped: Boolean, seriesKey: String, lane: Long, before: Set<String>) {
        val waiting = (error as? PipelineInteractionRequired)?.view
        val executionId = waiting?.executionId ?: begunSince(before)
        val view = if (stopped) end(executionId) else waiting ?: executionId?.let { runCatching { runner.view(it) }.getOrNull() }
        val saved = view?.let { runCatching { runner.savedWork(it) }.getOrNull() }
        // It was saved in the moment it was stopped or failed.
        if (saved != null && waiting == null && view.phaseTag == "completed") return saved(seriesKey, lane, saved)
        if (stopped) return
        val unsaved = waiting == null && view?.phaseTag == "completed"
        if (view != null && (unsaved || (waiting != null && !phoneRunFailed(view, saved)))) return session.review.present(view, saved)
        end(executionId)
        set(lane) { it.copy(state = PhoneLane.State.Failed(reason(error))) }
    }

    private fun saved(seriesKey: String, lane: Long, workId: String) {
        set(lane) { it.copy(state = PhoneLane.State.Saved, workId = workId) }
        session.navigation.insertSaved(PhoneViewingOrder.Entry(seriesKey, workId))
    }

    private suspend fun end(executionId: String?): PipelineView? = executionId?.let { runCatching { runner.end(it) }.getOrNull() }

    /** The flows keep the last run's report; one that began since has another id. */
    private fun reported(): Set<String> = setOfNotNull(runner.progress.value?.executionId, runner.material.value?.executionId)

    private fun begunSince(before: Set<String>): String? =
        listOfNotNull(runner.progress.value?.executionId, runner.material.value?.executionId).firstOrNull { it !in before }

    private fun lane(kind: String, detail: String? = null) = PhoneLane(++laneIds, kind, detail)

    private fun set(id: Long, change: (PhoneLane) -> PhoneLane) =
        mutableState.update { state -> state.copy(lanes = state.lanes.map { if (it.id == id) change(it) else it }) }

    private fun reason(error: Throwable): String = when {
        // Nobody is asked about one option: it could not be drawn.
        error is PipelineInteractionRequired && !phoneRunFailed(error.view, null) -> session.strings.refinementFailed
        error is PipelineInteractionRequired ->
            pipelineAttentionFromView(error.view, session.strings, session.ui.value.chatGptPlan.runFailures[error.view.executionId])
        // A refusal or a broken precondition speaks to the developer.
        error is IllegalArgumentException -> texts.couldNotDraw
        else -> phoneFailureText(error, session.strings, texts.couldNotDraw)
    }

    private suspend fun stoppedBy(error: Throwable) = error is CancellationException && !currentCoroutineContext().isActive

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

    companion object {
        /** How many colors or touches one press draws. */
        const val COUNT = 3
    }
}
