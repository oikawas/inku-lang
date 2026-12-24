package app.inku.mobile.ui.phone

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.MascotWidget
import app.inku.mobile.ui.currentWork
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.PhoneDrawingStrings
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.theme.PhoneDrawingTokens

/** One line at the foot of the library, a work, a series and the settings (Swift `PhoneRunBand`). */
sealed interface PhoneRunBand {
    data object Drawing : PhoneRunBand
    /** A run of another screen, such as a batch. */
    data object OtherRun : PhoneRunBand
    data object Review : PhoneRunBand
    data class Completed(val workId: String) : PhoneRunBand
    data class Failed(val reason: String, val photo: Boolean) : PhoneRunBand
    /** The refinement of a series, going on or ended without everything it was asked for. */
    data class Refining(val seriesKey: String, val workId: String) : PhoneRunBand
    data class RefinementFailed(val reason: String, val seriesKey: String, val workId: String) : PhoneRunBand
}

/**
 * The bands of now, in Swift's order: drawn, drawing, refining, another run,
 * the refinement's failure, the review, the failure or the photo not drawn.
 */
fun phoneBands(session: PhoneSession): List<PhoneRunBand> = phoneBandsOf(session.drawing.state.value, session.ui.value.isRunning,
    session.seriesRun.state.value, session.review.state.value != null, phoneDrawingStrings(session.ui.value.uiLanguage))

/** [running] is any run of the app; the phone's own two are named before it. */
internal fun phoneBandsOf(
    drawing: PhoneDrawingState,
    running: Boolean,
    series: PhoneSeriesRunState,
    needsReview: Boolean,
    texts: PhoneDrawingStrings,
): List<PhoneRunBand> {
    val bands = mutableListOf<PhoneRunBand>()
    drawing.completion?.let { bands += PhoneRunBand.Completed(it.workId) }
    if (drawing.running) return bands + PhoneRunBand.Drawing
    val seriesKey = series.seriesKey
    val parentId = series.parentId
    if (series.running && seriesKey != null && parentId != null) return bands + PhoneRunBand.Refining(seriesKey, parentId)
    if (running) return bands + PhoneRunBand.OtherRun
    if (seriesKey != null && parentId != null) phoneSeriesProblem(series)?.let { bands += PhoneRunBand.RefinementFailed(it, seriesKey, parentId) }
    if (needsReview) return bands + PhoneRunBand.Review
    val ownPhoto = drawing.photo != null && drawing.undrawnPhoto === drawing.photo
    drawing.failure?.let { bands += PhoneRunBand.Failed(it, photo = ownPhoto) }
    // Words that failed keep their own band beside a photo that waited for them.
    if (drawing.undrawnPhoto != null && (drawing.failure == null || !ownPhoto)) bands += PhoneRunBand.Failed(texts.photoNotDrawn, photo = true)
    return bands
}

/** Why the refinement ended without everything it was asked for; nothing while it goes on. */
internal fun phoneSeriesProblem(series: PhoneSeriesRunState): String? = if (series.running) null else
    (series.notice as? PhoneSeriesNotice.Failed)?.reason ?: series.lanes.firstNotNullOfOrNull { (it.state as? PhoneLane.State.Failed)?.reason }

/** The same rows at the foot of every page. */
@Composable
fun PhoneBand(session: PhoneSession, modifier: Modifier = Modifier) = PhoneBand(session, modifier) { true }

/** [shows] leaves out a band the page already says itself, such as a series its own refinement. */
@Composable
internal fun PhoneBand(session: PhoneSession, modifier: Modifier = Modifier, shows: (PhoneRunBand) -> Boolean) {
    val drawing by session.drawing.state.collectAsState()
    val ui by session.ui.collectAsState()
    val series by session.seriesRun.state.collectAsState()
    val review by session.review.state.collectAsState()
    val texts = phoneDrawingStrings(ui.uiLanguage)
    val bands = phoneBandsOf(drawing, ui.isRunning, series, review != null, texts).filter(shows)
    if (bands.isEmpty()) return
    val open = session.navigation::openBand
    Surface(modifier.fillMaxWidth().testTag("PhoneBand"), color = MaterialTheme.colorScheme.background) {
        Column {
            bands.forEach { band ->
                when (band) {
                    PhoneRunBand.Drawing -> RunningRow(session, ui.mascotKind, null, { open(band) },
                        stopEnabled = !drawing.stopping, onStop = session.drawing::stop)
                    // A run of the studio has no stop of its own here; the answer of a review has.
                    PhoneRunBand.OtherRun -> RunningRow(session, ui.mascotKind, null, null,
                        onStop = session.review::stop.takeIf { review?.answering == true })
                    is PhoneRunBand.Refining -> RunningRow(session, ui.mascotKind, texts.refining(series.done, series.total), { open(band) },
                        onStop = session.seriesRun::stop)
                    is PhoneRunBand.Completed -> BandRow(texts.drawn, texts.view, { open(band) })
                    PhoneRunBand.Review -> BandRow(texts.needsReview, texts.review, { open(band) })
                    is PhoneRunBand.RefinementFailed -> BandRow(band.reason, texts.view, { open(band) }, session.seriesRun::clearNotice)
                    is PhoneRunBand.Failed -> BandRow(band.reason, if (band.photo) texts.drawAgain else texts.retry, { open(band) },
                        if (band.photo) session.drawing::dismissPhoto else session.drawing::dismissFailure)
                }
            }
        }
    }
}

@Composable
private fun RunningRow(session: PhoneSession, mascot: String, text: String?, onOpen: (() -> Unit)?, stopEnabled: Boolean = true, onStop: (() -> Unit)? = null) {
    val strings = LocalStrings.current
    val progress by session.runner.progress.collectAsState()
    val attempt by session.runner.attempt.collectAsState()
    BandLine(if (onOpen == null) Modifier else Modifier.clickable(onClick = onOpen)) {
        MascotWidget(mascot, Modifier.size(PhoneDrawingTokens.mascot))
        Text(text ?: currentWork(progress?.current, strings.drawing, attempt, strings), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        onStop?.let { stop -> TextButton(onClick = stop, enabled = stopEnabled) { Text(strings.stop) } }
    }
}

@Composable
private fun BandRow(text: String, action: String, onOpen: () -> Unit, onDismiss: (() -> Unit)? = null) {
    val close = phoneDrawingStrings(LocalUiLanguage.current).close
    BandLine {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, maxLines = 3)
        TextButton(onClick = onOpen) { Text(action) }
        onDismiss?.let { dismiss ->
            TextButton(onClick = dismiss, modifier = Modifier.semantics { contentDescription = close }) { Text("×") }
        }
    }
}

@Composable
private fun BandLine(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) = Row(
    modifier = modifier.fillMaxWidth().heightIn(min = PhoneDrawingTokens.touch).padding(horizontal = PhoneDrawingTokens.inset),
    horizontalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.gap),
    verticalAlignment = Alignment.CenterVertically,
    content = content,
)
