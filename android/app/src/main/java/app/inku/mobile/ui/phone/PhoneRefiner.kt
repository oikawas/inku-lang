package app.inku.mobile.ui.phone

import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.refinement.SeriesColorOption
import app.inku.mobile.data.refinement.SeriesOptions
import app.inku.mobile.data.refinement.SeriesReading
import app.inku.mobile.data.refinement.ToolChangeOption
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.pipeline.ProposedTheses
import app.inku.mobile.ui.i18n.inkuError
import org.json.JSONObject

/** What a refinement asks of the repository, off the main thread (`PhoneSeriesRun`). A test answers in its place. */
internal interface PhoneRefiner {
    /** The next [count] colors [workId] has not been given in its series. */
    suspend fun colors(workId: String, seriesKey: String, count: Int): PhoneSeriesPlan

    /** The next [count] tools no child of [workId] was drawn with throughout. */
    suspend fun touches(workId: String, seriesKey: String, count: Int, japanese: Boolean): PhoneSeriesPlan

    /** The composition [workId] shows, which the window marks as the one now. */
    suspend fun composition(workId: String): PhoneComposition

    /** Four theses unlike the one [workId] has, by one send, or by two when the first answer is refused. */
    suspend fun theses(workId: String, modelId: String): ProposedTheses

    /** Draws [workId]'s description again with [modelId]. */
    suspend fun read(workId: String, reading: SeriesReading, modelId: String, placement: PositionNotation): PhoneCandidate

    /** Draws and saves [workId]'s description as [text]; [defaults] is what new words would be drawn with. */
    suspend fun words(workId: String, text: String, defaults: PaintRequest): HistoryItemEntity

    /** Saves [candidate] as it was drawn, as a child of [parentId], and returns its id. */
    suspend fun save(parentId: String, candidate: PhoneCandidate, elapsedMs: Long): String
}

/** [canPropose]: the work keeps the reading that other theses are asked for with. */
internal data class PhoneComposition(val form: String?, val mainLaw: String?, val recorded: Boolean, val canPropose: Boolean) {
    companion object {
        fun of(answer: JSONObject?, canPropose: Boolean) =
            PhoneComposition(answer?.opt("form") as? String, answer?.opt("main_law") as? String, answer != null, canPropose)
    }
}

internal class RepositoryPhoneRefiner(private val repository: InkuRepository) : PhoneRefiner {
    override suspend fun colors(workId: String, seriesKey: String, count: Int): PhoneSeriesPlan {
        val found = repository.seriesColorOptions(workId, seriesKey, count)
        return plan(found, count) { option ->
            PhoneSeriesJob(if (option is SeriesColorOption.Catalog) "catalog_change" else "color_arrangement_change") {
                val (plan, result) = repository.renderSeriesColor(found.parent, option)
                PhoneCandidate(plan, result)
            }
        }
    }

    override suspend fun touches(workId: String, seriesKey: String, count: Int, japanese: Boolean): PhoneSeriesPlan {
        val found = repository.seriesToolOptions(workId, seriesKey, count)
        return plan(found, count) { option ->
            PhoneSeriesJob("tool_change", phoneToolName(option, japanese)) {
                val (plan, result) = repository.renderSeriesTool(found.parent, option) ?: inkuError { it.refinementFailed }
                PhoneCandidate(plan, result)
            }
        }
    }

    override suspend fun composition(workId: String) =
        PhoneComposition.of(repository.seriesCompositionOf(workId), repository.canProposeSeriesTheses(workId))

    override suspend fun theses(workId: String, modelId: String) = repository.proposeSeriesTheses(workId, modelId)

    override suspend fun read(workId: String, reading: SeriesReading, modelId: String, placement: PositionNotation): PhoneCandidate {
        val (plan, result) = repository.renderSeriesReading(workId, reading, modelId, placement)
        return PhoneCandidate(plan, result, modelId, modelId)
    }

    override suspend fun words(workId: String, text: String, defaults: PaintRequest) = repository.paintSeriesWords(workId, text, defaults)

    override suspend fun save(parentId: String, candidate: PhoneCandidate, elapsedMs: Long): String =
        repository.saveSeriesCandidate(parentId, candidate.plan, candidate.result, elapsedMs, candidate.stage1ModelId, candidate.stage2ModelId).id

    private fun <T> plan(found: SeriesOptions<T>, count: Int, job: (T) -> PhoneSeriesJob) =
        PhoneSeriesPlan(found.options.map(job), phoneShortage(found.options.size, count, found.tried))
}

/** Fewer than asked for: either nothing of this kind can change, or everything there is was drawn. */
internal fun phoneShortage(found: Int, count: Int, tried: Boolean): PhoneSeriesNotice? = when {
    found >= count -> null
    found == 0 && !tried -> PhoneSeriesNotice.Nothing
    else -> PhoneSeriesNotice.AllDrawn
}

private fun phoneToolName(option: ToolChangeOption, japanese: Boolean): String? =
    option.tools.values.firstOrNull()?.let { value -> option.source.tools.firstOrNull { it.value == value }?.label(japanese) }
