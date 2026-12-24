package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryListItem
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.map

/** The lines under a picture: its words, 「写真から」, or its first instruction (Swift `PhoneTileTitle`). */
data class PhoneTileTitle(val text: String, val isWords: Boolean)

/** One series of the library: the work that stands for it, how many it has, and its words. */
data class PhoneSeries(
    val key: String,
    val representative: HistoryListItem,
    val count: Int,
    val title: PhoneTileTitle,
    val fromPhoto: Boolean,
) {
    val entry: PhoneViewingOrder.Entry get() = PhoneViewingOrder.Entry(key, representative.id)
}

/** One work of a series and what its edge says it changed. */
data class PhoneSeriesWork(
    val item: HistoryListItem,
    val parentId: String? = null,
    val derivationKind: String? = null,
    val derivationMetadataJson: String? = null,
)

/** The works just moved to the trash, so that 「元に戻す」 brings back these and no others. */
data class PhoneTrashNotice(val workIds: List<String>)

/**
 * The library by series. Placeholder: until stage A reads the series
 * (`data/PhoneLibraryStore.kt`), every work is a series of its own and the
 * trash does nothing.
 */
class PhoneLibrary internal constructor(
    private val session: PhoneSession,
    private val works: StateFlow<List<HistoryListItem>>,
    /** Every trashed work, newest first. */
    val trashed: StateFlow<List<HistoryListItem>>,
) {
    private val mutableTrashNotice = MutableStateFlow<PhoneTrashNotice?>(null)
    val trashNotice: StateFlow<PhoneTrashNotice?> = mutableTrashNotice.asStateFlow()

    /** The library shows the starred works only. */
    val starredOnly = MutableStateFlow(false)

    /** Newest first. With [starred], the newest starred work stands for its series; [PhoneSeries.count] stays the whole. */
    fun series(starred: Boolean): Flow<List<PhoneSeries>> = works.map { all -> seriesOf(all, starred) }

    /** The library's order as it is listed now. */
    fun listed(): List<PhoneViewingOrder.Entry> = seriesOf(works.value, starredOnly.value).map(PhoneSeries::entry)

    /** The first work of the series, then the others from the oldest. */
    fun works(key: String): Flow<List<PhoneSeriesWork>> =
        works.map { all -> all.filter { it.id == key }.map { PhoneSeriesWork(it) } }

    /** Null when the work is gone or in the trash. */
    suspend fun entryOf(workId: String): PhoneViewingOrder.Entry? =
        session.repository.getHistoryById(workId)?.takeUnless { it.trashed }?.let { PhoneViewingOrder.Entry(it.id, it.id) }

    /** The same words on every page that names a work. */
    fun titleOf(item: HistoryListItem): PhoneTileTitle =
        PhoneTileTitle(item.originalInput, isWords = item.originalInput.isNotBlank())

    suspend fun trashSeries(key: String) = Unit

    suspend fun trashWork(workId: String) = Unit

    suspend fun undoTrash() = Unit

    suspend fun restoreAllTrashed() = Unit

    fun clearTrashNotice() {
        mutableTrashNotice.value = null
    }

    private fun seriesOf(all: List<HistoryListItem>, starred: Boolean): List<PhoneSeries> =
        all.filter { !starred || it.starred }.map { PhoneSeries(it.id, it, count = 1, title = titleOf(it), fromPhoto = false) }
}
