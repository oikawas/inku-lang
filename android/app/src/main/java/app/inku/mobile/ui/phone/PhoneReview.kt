package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.PipelineView
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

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
) {
    val executionId: String get() = view.executionId
}

/** The first row that holds decides (plan §3). Stage B adds the finished run that was not saved. */
internal fun phoneReviewStage(view: PipelineView): PhoneReviewStage = when {
    view.patchProposal != null -> PhoneReviewStage.Proposal
    view.coreCanResume == true -> PhoneReviewStage.Continue
    !view.coreHoleIssues.isNullOrEmpty() -> PhoneReviewStage.Holes
    else -> PhoneReviewStage.Blocked
}

/**
 * A run that waits for the author. Placeholder: stage B answers with the
 * repository (`approvePipelinePatch`, `declinePipelinePatch`,
 * `resumePipeline`) and ends the run in [finishReview].
 */
class PhoneReview internal constructor(private val session: PhoneSession) {
    private val mutableState = MutableStateFlow<PhoneReviewState?>(null)
    val state: StateFlow<PhoneReviewState?> = mutableState.asStateFlow()

    /** A drawing stopped here, or the start of the app found one that had. No screen moves. */
    fun present(view: PipelineView, savedWorkId: String? = null) {
        mutableState.value = PhoneReviewState(view, phoneReviewStage(view), savedWorkId)
    }

    fun approve() = Unit

    fun decline() = Unit

    fun resume() = Unit

    /**
     * The only way out. It must cancel the stopped run before the band goes
     * down (stage B): the mark alone would come back at the next start.
     */
    fun finishReview() {
        mutableState.value = null
    }
}
