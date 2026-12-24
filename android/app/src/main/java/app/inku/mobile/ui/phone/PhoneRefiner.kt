package app.inku.mobile.ui.phone

import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.refinement.SeriesColorOption
import app.inku.mobile.data.refinement.SeriesOptions
import app.inku.mobile.data.refinement.ToolChangeOption
import app.inku.mobile.ui.i18n.inkuError

/** What a refinement asks of the repository, off the main thread (`PhoneSeriesRun`). A test answers in its place. */
internal interface PhoneRefiner {
    /** The next [count] colors [workId] has not been given in its series. */
    suspend fun colors(workId: String, seriesKey: String, count: Int): PhoneSeriesPlan

    /** The next [count] tools no child of [workId] was drawn with throughout. */
    suspend fun touches(workId: String, seriesKey: String, count: Int, japanese: Boolean): PhoneSeriesPlan

    /** Saves [candidate] as it was drawn, as a child of [parentId], and returns its id. */
    suspend fun save(parentId: String, candidate: PhoneCandidate, elapsedMs: Long): String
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
