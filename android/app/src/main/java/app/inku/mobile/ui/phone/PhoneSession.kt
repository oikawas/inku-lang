package app.inku.mobile.ui.phone

import android.app.Application
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What the phone screens ask of the view model: the state it alone writes, the Onpu and the system camera. */
interface PhoneHost {
    fun beginRun(): Boolean
    fun endRun()
    fun showMessage(text: String)
    fun clearNotices()

    /**
     * Opens the system camera for the image drawing default. What stands in
     * the way (no model, no key) becomes a message, and the first photo for a
     * service asks before it is sent. The photo arrives at [PhoneDrawing.draw].
     */
    fun takePhoto()

    /** The work's Onpu plays while its exhibit is on screen. */
    fun enterExhibit(workId: String)
    fun toggleExhibitSound()
    fun leaveExhibit()
}

/**
 * Everything the phone screens own. The view model keeps one and hands it no
 * state of the studio: a drawing, a review and a refinement call the
 * repository themselves, so none of them stops at what another screen selected.
 */
class PhoneSession internal constructor(
    val scope: CoroutineScope,
    val repository: InkuRepository,
    val application: Application,
    /** Read only: the settings, the models and [InkuUiState.isRunning]. */
    val ui: StateFlow<InkuUiState>,
    works: StateFlow<List<HistoryListItem>>,
    trashed: StateFlow<List<HistoryListItem>>,
    private val host: PhoneHost,
    internal val runner: PhoneRunner = RepositoryPhoneRunner(repository),
    internal val refiner: PhoneRefiner = RepositoryPhoneRefiner(repository),
    internal val grabs: PhoneGrabStore = RepositoryPhoneGrabStore(repository),
    exampleStore: PhoneExampleStore = RepositoryPhoneExampleStore(repository),
) {
    val library = PhoneLibrary(this, works, trashed)
    val navigation = PhoneNavigation(listed = { library.listed() }, act = ::actOn)
    val drawing = PhoneDrawing(this)
    val review = PhoneReview(this)
    val seriesRun = PhoneSeriesRun(this)
    internal val grab = PhoneGrab(this)
    internal val examples = PhoneExamples(scope, exampleStore)

    private val mutableHaptics = MutableStateFlow(0)
    /** Goes up when the hand should feel something ended; [PhoneRoot] answers it. */
    val haptics: StateFlow<Int> = mutableHaptics.asStateFlow()

    val strings: InkuStrings get() = stringsFor(ui.value.uiLanguage)

    /**
     * One run at a time over the whole app. The owner that got `true` calls
     * [end] when its run ended in any way.
     */
    fun begin(): Boolean = host.beginRun()

    fun end() = host.endRun()

    fun showMessage(text: String) = host.showMessage(text)

    fun clearNotices() = host.clearNotices()

    fun haptic() = mutableHaptics.update { it + 1 }

    fun takePhoto() = host.takePhoto()

    fun enterExhibit(workId: String) = host.enterExhibit(workId)

    fun toggleExhibitSound() = host.toggleExhibitSound()

    fun leaveExhibit() = host.leaveExhibit()

    /** 「作る」: what is missing first, then a waiting review, then the words. */
    fun make() {
        val state = ui.value
        when (phoneMakeTarget(state.isRunning, review.state.value != null, phoneDrawGuide(state, DrawDefaultPurpose.Describe))) {
            PhoneMakeTarget.Guide -> navigation.openSheet(PhoneSheet.Guide(DrawDefaultPurpose.Describe))
            PhoneMakeTarget.Review -> navigation.openSheet(PhoneSheet.Review)
            PhoneMakeTarget.Words -> navigation.openSheet(PhoneSheet.Make)
            PhoneMakeTarget.Unavailable -> Unit
        }
    }

    /** The band, a notification and the review name a work by its id. */
    fun openWork(workId: String) {
        scope.launch {
            // Gone or in the trash: the band has nothing to offer either.
            drawing.opened(workId)
            val entry = library.entryOf(workId) ?: return@launch
            navigation.showWork(entry)
        }
    }

    /** A window closes for one page of the settings. Settings already on view turn to it: [setPane] is the view model's. */
    internal fun openSettings(pane: SettingsPane, setPane: (SettingsPane) -> Unit) {
        navigation.closeSheet()
        if (navigation.state.value.path.lastOrNull() is PhoneRoute.Settings) setPane(pane) else navigation.open(PhoneRoute.Settings(pane))
    }

    private fun actOn(band: PhoneRunBand) {
        when (band) {
            is PhoneRunBand.Completed -> openWork(band.workId)
            is PhoneRunBand.Failed -> if (band.photo) drawing.drawUndrawnPhoto() else drawing.retry()
            else -> Unit
        }
    }
}

enum class PhoneMakeTarget { Guide, Review, Words, Unavailable }

/** Where 「作る」 leads (Swift `PhoneDrawState.makeTarget`). */
internal fun phoneMakeTarget(running: Boolean, needsReview: Boolean, guide: PhoneDrawGuide): PhoneMakeTarget = when {
    running -> PhoneMakeTarget.Unavailable
    needsReview -> PhoneMakeTarget.Review
    !guide.ready -> PhoneMakeTarget.Guide
    else -> PhoneMakeTarget.Words
}
