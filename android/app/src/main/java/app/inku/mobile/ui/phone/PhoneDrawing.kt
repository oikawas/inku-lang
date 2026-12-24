package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.DrawingMaterial
import app.inku.mobile.pipeline.PreparedImageDdlInput
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** The camera's photo, kept in memory until its work is saved. */
class PhonePhoto(
    val image: PreparedImageDdlInput,
    /** The source note its Exif gave, by the setting. */
    val provenance: String,
)

/** A stage that has answered, and when. */
data class PhoneStageTime(val stage: PhoneScene, val at: Long)

data class PhoneCompletion(val workId: String, val savedAt: Long)

/** One drawing, from its start until the next one. Times are `SystemClock.elapsedRealtime()`. */
data class PhoneDrawingState(
    val running: Boolean = false,
    /** What is being drawn: these words, or [photo]. */
    val source: String = "",
    val photo: PhonePhoto? = null,
    val canvasAspect: String = "",
    val startedAt: Long? = null,
    val stage: PhoneScene = PhoneScene.Source,
    val stageTimes: List<PhoneStageTime> = emptyList(),
    val material: DrawingMaterial? = null,
    /** Why it ended without a work; a stop is [stopped]. */
    val failure: String? = null,
    val stopped: Boolean = false,
    /** Drawn, and not opened yet. */
    val completion: PhoneCompletion? = null,
)

/**
 * The phone's own drawing, from words or a photo. Placeholder: stage B draws
 * here (`PhoneSession.begin`, then `InkuRepository.paint` or
 * `interpretImage` and `composeFromDdl`). Until then a draw says so and ends.
 */
class PhoneDrawing internal constructor(private val session: PhoneSession) {
    private val mutableState = MutableStateFlow(PhoneDrawingState())
    val state: StateFlow<PhoneDrawingState> = mutableState.asStateFlow()

    private val mutableWords = MutableStateFlow("")
    /** The draft of 「作る」: it stays through a stop and a failure. */
    val words: StateFlow<String> = mutableWords.asStateFlow()

    fun setWords(text: String) {
        mutableWords.value = text
    }

    fun draw(words: String) = notYet()

    /** Also where [PhoneHost.takePhoto] hands the photo over. */
    fun draw(photo: PhonePhoto) = notYet()

    /** The same photo again; words come back to their window. */
    fun retry() = notYet()

    fun stop() = Unit

    /** The work was seen, so the band no longer offers it. */
    fun opened(workId: String) =
        mutableState.update { if (it.completion?.workId == workId) it.copy(completion = null) else it }

    private fun notYet() = session.showMessage(app.inku.mobile.ui.i18n.phoneSeamStrings(session.ui.value.uiLanguage).notBuiltYet)
}
