package app.inku.mobile.ui.phone

import app.inku.mobile.data.refinement.DESCRIPTION_EDIT_KIND
import app.inku.mobile.data.refinement.MODEL_COMPARISON_KIND
import app.inku.mobile.data.refinement.SeriesReading
import app.inku.mobile.pipeline.CompositionEdgeMetadata
import app.inku.mobile.pipeline.CompositionTheses
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PositionNotation

/** What the composition window changes (Swift `CompositionFormModel.Change`). */
internal sealed interface PhoneCompositionChange {
    data class Form(val id: String) : PhoneCompositionChange
    data class MainLaw(val code: String) : PhoneCompositionChange
    data class WrittenThesis(val text: String) : PhoneCompositionChange
    data object ProposedTheses : PhoneCompositionChange
}

/** The most models one press draws with, and the longest thesis the core takes, in characters. */
internal const val PHONE_MODELS_AT_ONCE = 4
internal const val PHONE_THESIS_LENGTH = 400
private const val LABEL_LENGTH = 14

/** A written thesis is drawn once, and proposed ones four times. */
internal fun PhoneCompositionChange.allows(count: Int): Boolean = when (this) {
    is PhoneCompositionChange.Form, is PhoneCompositionChange.MainLaw -> count == 1 || count == CompositionTheses.COUNT
    is PhoneCompositionChange.WrittenThesis -> count == 1 && text.isNotBlank() && text.codePointCount(0, text.length) <= PHONE_THESIS_LENGTH
    PhoneCompositionChange.ProposedTheses -> count == CompositionTheses.COUNT
}

internal fun phoneFirstCharacters(text: String, count: Int): String =
    if (text.codePointCount(0, text.length) <= count) text else text.substring(0, text.offsetByCodePoints(0, count))

private fun numbered(index: Int, thesis: String): String {
    val text = thesis.trim()
    val head = phoneFirstCharacters(text, LABEL_LENGTH)
    return "${index + 1}. $head" + if (head == text) "" else "…"
}

/** Composes the description again [count] times. The theses are asked for first, inside the run, so that a stop ends that too. */
internal fun PhoneSeriesRun.startComposition(
    refiner: PhoneRefiner,
    workId: String,
    seriesKey: String,
    change: PhoneCompositionChange,
    count: Int,
    modelId: String,
    placement: PositionNotation,
    names: PhoneCompositionNames,
): Boolean {
    if (!change.allows(count)) return false
    val kind = CompositionEdgeMetadata.COMPOSITION_FORM_CHANGE
    return start(workId, seriesKey, kind, count) {
        val options: List<Pair<String, SeriesReading>> = when (change) {
            is PhoneCompositionChange.Form -> List(count) { (names.form(change.id) ?: change.id) to SeriesReading.Form(change.id) }
            is PhoneCompositionChange.MainLaw -> {
                val form = refiner.composition(workId).form
                List(count) { (names.law(change.code) ?: change.code) to SeriesReading.MainLaw(change.code, form) }
            }
            is PhoneCompositionChange.WrittenThesis -> change.text.trim().let { listOf(it to SeriesReading.Thesis(it)) }
            PhoneCompositionChange.ProposedTheses -> {
                val proposed = refiner.theses(workId, modelId)
                proposed.theses.mapIndexed { index, thesis -> numbered(index, thesis) to SeriesReading.Thesis(thesis, proposed.promptDigest) }
            }
        }
        PhoneSeriesPlan(options.map { (detail, reading) -> PhoneSeriesJob(kind, detail) { refiner.read(workId, reading, modelId, placement) } })
    }
}

/** Reads the description again with each of [models]. */
internal fun PhoneSeriesRun.startModels(
    refiner: PhoneRefiner,
    workId: String,
    seriesKey: String,
    models: List<PhoneModel>,
    placement: PositionNotation,
): Boolean {
    if (models.isEmpty() || models.size > PHONE_MODELS_AT_ONCE) return false
    return start(workId, seriesKey, MODEL_COMPARISON_KIND, models.size) {
        PhoneSeriesPlan(models.map { model ->
            PhoneSeriesJob(MODEL_COMPARISON_KIND, model.name) { refiner.read(workId, SeriesReading.Model, model.id, placement) }
        })
    }
}

/** Draws the edited words. They save their own work, and may stop for the review. */
internal fun PhoneSeriesRun.startWords(refiner: PhoneRefiner, workId: String, seriesKey: String, text: String, defaults: PaintRequest): Boolean =
    startSaving(workId, seriesKey, DESCRIPTION_EDIT_KIND) { refiner.words(workId, text, defaults) }
