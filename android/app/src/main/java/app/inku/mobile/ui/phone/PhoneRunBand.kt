package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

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
 * Placeholder: stage B reads the drawing and the review, stage E1 the series.
 */
fun phoneBands(session: PhoneSession): List<PhoneRunBand> = emptyList()

/** Stage B draws [phoneBands]; a press goes to `session.navigation.openBand`. */
@Composable
fun PhoneBand(session: PhoneSession, modifier: Modifier = Modifier) = Unit
