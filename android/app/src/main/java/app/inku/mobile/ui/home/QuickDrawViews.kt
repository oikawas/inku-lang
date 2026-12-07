package app.inku.mobile.ui.home

import app.inku.mobile.ui.icons.InkuIcon
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.inku.mobile.ui.ImeAwareOutlinedTextField
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.MascotWidget
import app.inku.mobile.ui.currentWork
import app.inku.mobile.ui.finishedText
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PresentationCaptionInk
import app.inku.mobile.ui.theme.PresentationCaptionScrim
import app.inku.mobile.ui.theme.PresentationControlLabel
import app.inku.mobile.ui.theme.PresentationControlLabelMuted
import app.inku.mobile.ui.theme.PresentationControlOutline
import app.inku.mobile.ui.theme.PresentationControlsSurface
import app.inku.mobile.ui.theme.PresentationDarkBackground
import kotlinx.coroutines.delay

internal const val QUICK_DRAW_SHEET_TAG = "quick_draw_sheet"
internal const val QUICK_DRAW_SUBMIT_TAG = "quick_draw_submit"
internal const val QUICK_DRAW_DETAILS_TAG = "quick_draw_details"
internal const val DRAWING_WAIT_SCREEN_TAG = "drawing_wait_screen"
internal const val DRAWING_COMPLETION_BAR_TAG = "drawing_completion_bar"

private val S: InkuStrings
    @Composable @ReadOnlyComposable get() = LocalStrings.current

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun QuickDrawSheet(
    state: InkuUiState,
    viewModel: InkuViewModel,
) {
    val focusRequester = remember { FocusRequester() }
    val meter = remember(state.quickDrawText) { countDescriptionMeter(state.quickDrawText) }
    val strings = S

    ModalBottomSheet(
        onDismissRequest = viewModel::closeQuickDrawSheet,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .imePadding()
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceL)
                .testTag(QUICK_DRAW_SHEET_TAG),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TextButton(
                    onClick = viewModel::closeQuickDrawSheet,
                    modifier = Modifier.size(Dimens.touchTarget),
                    contentPadding = PaddingValues(0.dp),
                ) {
                    InkuIcon("btn-close", contentDescription = S.close)
                }
                Spacer(Modifier.weight(1f))
                TextButton(
                    onClick = viewModel::openStudioWithQuickDrawText,
                    modifier = Modifier.testTag(QUICK_DRAW_DETAILS_TAG),
                ) {
                    Text(strings.quickDrawDetails)
                }
            }
            ImeAwareOutlinedTextField(
                value = state.quickDrawText,
                onValueChange = viewModel::updateQuickDrawText,
                label = strings.homeDrawPlaceholder,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = Dimens.heroPreviewMaxHeight / 2)
                    .focusRequester(focusRequester),
                singleLine = false,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    strings.quickDrawMeter(meter.characters, meter.lines),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            state.quickDrawFailure?.let { failure ->
                Text(
                    failure,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
            Button(
                onClick = viewModel::startQuickDraw,
                enabled = app.inku.mobile.ui.hasDescription(state.quickDrawText) && !state.isRunning,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = Dimens.buttonHeightLarge)
                    .testTag(QUICK_DRAW_SUBMIT_TAG),
                shape = RoundedCornerShape(Dimens.radiusCard),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.secondary,
                    contentColor = MaterialTheme.colorScheme.onSecondary,
                ),
            ) {
                Text(strings.quickDrawSubmit, maxLines = 1)
            }
        }
        LaunchedEffect(Unit) {
            focusRequester.requestFocus()
        }
    }
}

@Composable
internal fun DrawingWaitScreen(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier,
) {
    val progress by viewModel.runProgress.collectAsState()
    val strings = S
    val stepIndex = remember(progress) { resolveWaitPrincipleStep(progress) }
    val scrollState = rememberScrollState()
    var elapsedSeconds by remember(state.quickDrawActive) { mutableLongStateOf(0L) }

    LaunchedEffect(state.isDrawing) {
        if (!state.isDrawing) return@LaunchedEffect
        val start = System.currentTimeMillis()
        while (state.isDrawing) {
            elapsedSeconds = ((System.currentTimeMillis() - start) / 1000L).coerceAtLeast(0L)
            delay(1000L)
        }
    }

    LaunchedEffect(progress?.finished?.size) {
        scrollState.animateScrollTo(scrollState.maxValue)
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(PresentationDarkBackground)
            .statusBarsPadding()
            .navigationBarsPadding()
            .testTag(DRAWING_WAIT_SCREEN_TAG),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Dimens.touchTarget)
                .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            TextButton(
                onClick = viewModel::hideQuickDrawWait,
                modifier = Modifier.size(Dimens.touchTarget),
                contentPadding = PaddingValues(0.dp),
            ) {
                Text("‹", style = MaterialTheme.typography.headlineSmall, color = PresentationControlLabel)
            }
            Spacer(Modifier.weight(1f))
            if (state.isDrawing) {
                OutlinedButton(
                    onClick = viewModel::stopDrawing,
                    shape = RoundedCornerShape(100),
                    border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.error),
                    colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                ) {
                    Text(strings.stop, maxLines = 1)
                }
            }
        }

        // Principle 4-step bar: 記述 → 指示書 → 楽譜 → 画
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val steps = listOf(
                strings.waitStepDescription,
                strings.waitStepInstructions,
                strings.waitStepScore,
                strings.waitStepPicture,
            )
            steps.forEachIndexed { idx, label ->
                val active = idx == stepIndex
                val done = idx < stepIndex
                Surface(
                    shape = RoundedCornerShape(100),
                    color = when {
                        active -> MaterialTheme.colorScheme.primary
                        done -> PresentationControlsSurface
                        else -> PresentationCaptionScrim
                    },
                    border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                ) {
                    Text(
                        label,
                        modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                        color = if (active) MaterialTheme.colorScheme.onPrimary else PresentationCaptionInk,
                    )
                }
                if (idx < steps.lastIndex) {
                    Text("→", style = MaterialTheme.typography.labelSmall, color = PresentationControlLabelMuted)
                }
            }
        }

        HorizontalDivider(color = PresentationControlOutline)

        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(scrollState)
                .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceL),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            val startedPrompt = state.quickDrawStartedText ?: state.prompt
            if (startedPrompt.isNotBlank()) {
                Surface(
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = PresentationControlsSurface,
                    border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        startedPrompt,
                        modifier = Modifier.padding(Dimens.spaceL),
                        style = MaterialTheme.typography.bodyLarge,
                        color = PresentationCaptionInk,
                    )
                }
            }

            progress?.finished.orEmpty().forEach { finished ->
                Text(
                    "✓ ${finishedText(finished, strings)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = PresentationControlLabelMuted,
                )
            }

            if (state.isDrawing) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    modifier = Modifier.padding(top = Dimens.spaceM),
                ) {
                    if (state.drawMotionEnabled) {
                        MascotWidget(mascotKind = state.mascotKind, modifier = Modifier.size(Dimens.controlSizeSmall))
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                        Text(
                            currentWork(progress?.current, strings.drawing, null, strings),
                            style = MaterialTheme.typography.bodyMedium,
                            color = PresentationCaptionInk,
                        )
                        Text(
                            "${elapsedSeconds}s",
                            style = MaterialTheme.typography.labelSmall,
                            color = PresentationControlLabelMuted,
                        )
                    }
                }
            }

            if (state.quickDrawNeedsReview) {
                Surface(
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = PresentationControlsSurface,
                    border = BorderStroke(Dimens.hairline, PresentationControlOutline),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(Dimens.spaceL),
                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    ) {
                        Text(strings.quickDrawNeedsReviewGuide, style = MaterialTheme.typography.bodyMedium, color = PresentationCaptionInk)
                        Button(
                            onClick = {
                                viewModel.hideQuickDrawWait()
                                viewModel.openStudio()
                            },
                            shape = RoundedCornerShape(100),
                        ) {
                            Text(strings.quickDrawOpenReview)
                        }
                    }
                }
            }

            state.quickDrawFailure?.let { failure ->
                Surface(
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = PresentationControlsSurface,
                    border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.error),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(Dimens.spaceL),
                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    ) {
                        Text(failure, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
                        Button(
                            onClick = viewModel::retryQuickDraw,
                            shape = RoundedCornerShape(100),
                        ) {
                            Text(strings.quickDrawRetry)
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun DrawingCompletionBar(
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .testTag(DRAWING_COMPLETION_BAR_TAG),
        color = MaterialTheme.colorScheme.primaryContainer,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(
                S.quickDrawCompletedBanner,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = FontWeight.Medium,
                color = MaterialTheme.colorScheme.onPrimaryContainer,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Button(
                onClick = onOpen,
                shape = RoundedCornerShape(100),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = MaterialTheme.colorScheme.onPrimary,
                ),
            ) {
                Text(S.quickDrawOpenWork, maxLines = 1)
            }
        }
    }
}

/**
 * Why the camera button stopped (`InkuUiState.homeNotice`), above the
 * library's draw bar. The library shows no `message`, so before this the
 * button did nothing that could be seen (Build 148522 screen check).
 */
@Composable
internal fun HomeNoticeBar(
    notice: String,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier.fillMaxWidth().testTag("HomeNoticeBar"),
        color = MaterialTheme.colorScheme.errorContainer,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(
                notice,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onErrorContainer,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onDismiss) {
                InkuIcon("btn-close", contentDescription = S.close, tint = MaterialTheme.colorScheme.onErrorContainer)
            }
        }
    }
}
