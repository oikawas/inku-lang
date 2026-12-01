package app.inku.mobile.ui

import app.inku.mobile.pipeline.PipelineProviderFailure
import app.inku.mobile.pipeline.HoleCompletionResult
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.ui.i18n.InkuStrings
import org.json.JSONObject

internal data class ComposeScreenLayout(
    val showEditor: Boolean,
    val showPipelineStatus: Boolean,
    val presentationOnly: Boolean,
)

/** Answering a run is independent of whether its safe performance is already on screen. */
internal fun composeScreenLayout(state: InkuUiState): ComposeScreenLayout {
    val view = state.pipelineView
    val needsAnswer = view?.patchProposal != null || view?.phaseReason != null ||
        view?.phaseTag == "score_ready" || (view?.phaseTag == "completed" && !savedPipelineRevision(state))
    val showRunStatus = state.selectedHistory == null || state.descriptionEditing || state.composeMode == ComposeMode.Batch
    return ComposeScreenLayout(
        showEditor = true,
        showPipelineStatus = showRunStatus || needsAnswer,
        presentationOnly = state.canvasPresentationMode && !needsAnswer,
    )
}

internal data class PipelineStatusPresentation(val attentionText: String?, val canResume: Boolean)

internal fun pipelineStatusPresentation(state: InkuUiState, strings: InkuStrings): PipelineStatusPresentation {
    val view = state.pipelineView
    val attention = when {
        view?.interruptedSend == true -> strings.pipelineInterruptedSend
        view?.phaseReason != null -> pipelineAttentionFromView(view, strings)
        else -> null
    }
    val resume = if (view?.coreCanResume != null) view.coreCanResume else if (view?.coreSnapshotJson != null && view.coreHostFactsJson != null) {
        runCatching {
            val facts = JSONObject(view.coreHostFactsJson).put("saved_revision", savedPipelineRevision(state))
            app.inku.mobile.pipeline.SavedWorkCore.call(JSONObject().put("action", "pipeline_view")
                .put("snapshot", view.coreSnapshotJson).put("host_facts", facts)).getJSONObject("view").getBoolean("can_resume")
        }.getOrDefault(false)
    } else false
    return PipelineStatusPresentation(attentionText = attention, canResume = resume)
}

internal fun savedPipelineRevision(state: InkuUiState): Boolean = runCatching {
    val metadata = JSONObject(state.selectedHistory?.renderMetadataJson ?: "{}")
    metadata.optString("pipeline_execution_id") == state.pipelineView?.executionId &&
        metadata.optString("pipeline_revision") == state.pipelineView?.revision
}.getOrDefault(false)

internal fun pipelineAttentionFromView(view: PipelineView, strings: InkuStrings): String {
    val reason = view.phaseReason ?: return strings.pipelineNeedsAttention
    if (view.coreMessageKey == "imageDdlFailed") return "${strings.pipelineNeedsAttention} ${strings.pipelineAttentionReason(reason)}"
    if (reason == "svg_output_too_large" && view.svgOutputLimitMiB != null) return strings.svgOutputTooLarge(view.svgOutputLimitMiB)
    if (view.coreShowProviderCause == null) return pipelineAttentionText(reason, null, strings, view.svgOutputLimitMiB)
    val text = "${strings.pipelineNeedsAttention} ${strings.pipelineAttentionReason(view.coreMessageKey ?: reason)}"
    val failure = view.providerFailure.takeIf { view.coreShowProviderCause } ?: return text
    return text + strings.pipelineFailureCause(failure.failure, failure.attempt, failure.detail)
}

/** Format a reason already selected by core; callers supply its cause decision. */
fun pipelineAttentionText(reason: String, failure: PipelineProviderFailure?, strings: InkuStrings,
    svgOutputLimitMiB: Int? = null, showProviderCause: Boolean = false): String {
    if (reason == "svg_output_too_large" && svgOutputLimitMiB != null) return strings.svgOutputTooLarge(svgOutputLimitMiB)
    val base = "${strings.pipelineNeedsAttention} ${strings.pipelineAttentionReason(reason)}"
    if (!showProviderCause || failure == null) return base
    return base + strings.pipelineFailureCause(failure.failure, failure.attempt, failure.detail)
}

/** Explain incomplete holes only when completion stops or asks for approval. */
internal fun holeCompletionDetails(view: PipelineView?): List<HoleCompletionResult> = view?.coreHoleIssues.orEmpty()
