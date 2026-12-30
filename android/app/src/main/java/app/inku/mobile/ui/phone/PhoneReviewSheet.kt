package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import app.inku.mobile.ui.DdlRangeEdit
import androidx.compose.ui.platform.testTag
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.MascotWidget
import app.inku.mobile.ui.RangeDdlText
import app.inku.mobile.ui.currentWork
import app.inku.mobile.ui.holeCompletionDetails
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.pipelineAttentionFromView
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.PhoneDrawingTokens

/** The answer a stopped run waits for (`session.review`). Closing it leaves the question in the band. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneReviewSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val review = session.review
    val asked by review.state.collectAsState()
    val strings = LocalStrings.current
    val texts = phoneDrawingStrings(state.uiLanguage)
    // While an answer is sent, the window stays: its stop is here.
    val held by rememberUpdatedState(asked?.answering == true)
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true, confirmValueChange = { it != SheetValue.Hidden || !held })
    val now = asked
    if (now == null) {
        LaunchedEffect(Unit) { session.navigation.closeSheet() }
        return
    }
    val phrases = remember(now.executionId, now.stage) { ReviewPhrases() }
    ModalBottomSheet(onDismissRequest = { if (!held) session.navigation.closeSheet() }, sheetState = sheet) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Dimens.spaceL).padding(bottom = Dimens.spaceXl)
                .testTag("PhoneSheet:Review")
                .pointerInput(phrases, phrases.isOpen) {
                    if (phrases.isOpen) detectTapGestures(onLongPress = {}, onTap = { phrases.close() })
                },
            Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(texts.review, style = MaterialTheme.typography.titleMedium)
            if (now.answering) Answering(session, state)
            now.problem?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium) }
            when (now.stage) {
                PhoneReviewStage.Proposal -> Proposal(now, review, state, phrases)
                PhoneReviewStage.Continue -> {
                    Text(if (now.view.phaseTag == "completed") texts.drawnNotSaved else texts.canContinue,
                        style = MaterialTheme.typography.bodyLarge)
                    Button(review::resume, Modifier.fillMaxWidth(), enabled = !now.answering) { Text(strings.pipelineResume) }
                }
                PhoneReviewStage.Holes -> Holes(now)
                // Nothing says whether the send of a run cut off by the end of the app was answered: it is not sent again.
                PhoneReviewStage.Blocked -> if (now.view.interruptedSend) Text(strings.pipelineInterruptedSend, style = MaterialTheme.typography.bodyLarge) else {
                    Text(texts.cannotDrawInstructions, style = MaterialTheme.typography.titleSmall)
                    Text(pipelineAttentionFromView(now.view, strings, state.chatGptPlan.runFailures[now.executionId]), style = MaterialTheme.typography.bodyMedium)
                }
            }
            // A proposal is answered first; one that cannot be must not hold the next drawing.
            if (now.stage != PhoneReviewStage.Proposal || now.problem != null) Exits(session, now)
        }
    }
}

@Composable
private fun Answering(session: PhoneSession, state: InkuUiState) {
    val strings = LocalStrings.current
    val progress by session.runner.progress.collectAsState()
    val attempt by session.runner.attempt.collectAsState()
    Row(horizontalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.gap), verticalAlignment = Alignment.CenterVertically) {
        MascotWidget(state.mascotKind, Modifier.size(PhoneDrawingTokens.mascot))
        Text(currentWork(progress?.current, phoneDrawingStrings(state.uiLanguage).answering, attempt, strings), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        TextButton(onClick = session.review::stop) { Text(strings.stop) }
    }
}

private class ReviewPhrases {
    val original = mutableStateOf<DdlRangeEdit?>(null)
    val proposed = mutableStateOf<DdlRangeEdit?>(null)
    val isOpen get() = original.value != null || proposed.value != null

    fun close() {
        original.value = null
        proposed.value = null
    }
}

@Composable
private fun Proposal(now: PhoneReviewState, review: PhoneReview, state: InkuUiState, phrases: ReviewPhrases) {
    val strings = LocalStrings.current
    val proposal = now.view.patchProposal ?: return
    Text(strings.pipelineProposal, style = MaterialTheme.typography.titleSmall)
    Text(strings.pipelineOriginalDdl, style = MaterialTheme.typography.labelSmall)
    RangeDdlText(now.view.visibleDdl.orEmpty(), editState = phrases.original, onTextTap = { phrases.proposed.value = null })
    Text(strings.pipelineProposedDdl, style = MaterialTheme.typography.labelSmall)
    RangeDdlText(proposal.candidateDdl, editState = phrases.proposed, onTextTap = { phrases.original.value = null })
    if (proposal.unreadWordsNotKept.isNotEmpty()) {
        Text(strings.pipelineUnreadNotKeptTitle, style = MaterialTheme.typography.labelMedium)
        Text(strings.pipelineUnreadNotKeptHint, style = MaterialTheme.typography.bodySmall)
        Text(proposal.unreadWordsNotKept.joinToString(if (state.uiLanguage.isEnglish) ", " else "、"), style = MaterialTheme.typography.bodySmall)
    }
    Holes(now)
    Button(review::approve, Modifier.fillMaxWidth().heightIn(min = PhoneDrawingTokens.touch), enabled = !now.answering) { Text(strings.pipelineApprove) }
    OutlinedButton(review::decline, Modifier.fillMaxWidth().heightIn(min = PhoneDrawingTokens.touch), enabled = !now.answering) { Text(strings.pipelineDecline) }
}

@Composable
private fun Holes(now: PhoneReviewState) {
    val strings = LocalStrings.current
    val holes = holeCompletionDetails(now.view)
    if (holes.isEmpty()) return
    Text(strings.pipelineUncompletedHoles, style = MaterialTheme.typography.labelMedium)
    holes.forEach { hole ->
        if (hole.source.isNotEmpty()) Text(hole.source, style = MaterialTheme.typography.bodySmall)
        Text(strings.pipelineHoleCompletionReason(hole.reason.orEmpty()), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun Exits(session: PhoneSession, now: PhoneReviewState) {
    val texts = phoneDrawingStrings(LocalUiLanguage.current)
    val review = session.review
    val wide = Modifier.fillMaxWidth().heightIn(min = PhoneDrawingTokens.touch)
    if (now.savedWorkId != null) {
        Button({ review.finishReview() }, wide, enabled = !now.answering) { Text(texts.viewWork) }
        return
    }
    val photo = session.drawing.holdsPhotoOf(now.executionId)
    // Going on is offered above; drawing it all again would throw that away.
    if (now.stage != PhoneReviewStage.Continue) {
        Button({ review.finishReview(redraw = true) }, wide, enabled = !now.answering) { Text(if (photo) texts.drawPhotoAgain else texts.editWords) }
    }
    OutlinedButton({ review.finishReview() }, wide, enabled = !now.answering) { Text(texts.giveUp) }
}
