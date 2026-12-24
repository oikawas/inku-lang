package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.refinement.RefinementPlan
import app.inku.mobile.pipeline.PaintResult
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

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
    val lanes: List<PhoneLane> = emptyList(),
    val notice: PhoneSeriesNotice? = null,
    /** How many of [total] options have ended. */
    val done: Int = 0,
    val total: Int = 0,
)

/**
 * The refinement of one work of a series. The session owns it, so it goes on
 * when its page closes: each option is drawn after the other and saved as soon
 * as it is drawn. Placeholder: stage E1 runs it; stage E2 only makes the jobs.
 */
class PhoneSeriesRun internal constructor(private val session: PhoneSession) {
    private val mutableState = MutableStateFlow(PhoneSeriesRunState())
    val state: StateFlow<PhoneSeriesRunState> = mutableState.asStateFlow()

    /**
     * Shows [count] cards of [kind] while [plan] names the options, then draws
     * and saves them. False when another run is going.
     */
    fun start(workId: String, seriesKey: String, kind: String, count: Int, plan: suspend () -> PhoneSeriesPlan): Boolean = false

    /**
     * One option that saves its own work: the edited words, which may stop for
     * [PhoneReview] as any drawing does.
     */
    fun startSaving(workId: String, seriesKey: String, kind: String, draw: suspend () -> HistoryItemEntity): Boolean = false

    /** What was saved stays. */
    fun stop() = Unit

    fun clearNotice() {
        mutableState.value = PhoneSeriesRunState()
    }
}
