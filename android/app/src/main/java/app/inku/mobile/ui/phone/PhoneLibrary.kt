package app.inku.mobile.ui.phone

import android.util.Log
import app.inku.mobile.data.PhoneLibraryStore
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneLibraryStrings
import app.inku.mobile.ui.withoutDdlTitleLines
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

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
    /** The parent's work, in the trash too; null for a first work or a parent deleted for good. */
    val parentId: String? = null,
    val derivationKind: String? = null,
    val derivationMetadataJson: String? = null,
)

/** The works just moved to the trash, so that 「元に戻す」 brings back these and no others. */
data class PhoneTrashNotice(val workIds: List<String>)

/** Works whose saved contexts are read at once: the newest come first, so the tiles in sight are right at the first emission. */
private const val PHOTO_CHUNK = 100

/**
 * The library by series, folded from the list the view model already holds
 * (Swift `librarySeries`). The flows compute off the main thread and repeat no
 * answer; they say nothing until the first list has been read.
 */
class PhoneLibrary internal constructor(
    private val works: StateFlow<List<HistoryListItem>>,
    /** Every trashed work, newest first. */
    val trashed: StateFlow<List<HistoryListItem>>,
    openStore: () -> PhoneLibraryStore,
    private val ui: StateFlow<InkuUiState>,
    private val scope: CoroutineScope,
    private val navigation: () -> PhoneNavigation,
) {
    internal constructor(session: PhoneSession, works: StateFlow<List<HistoryListItem>>, trashed: StateFlow<List<HistoryListItem>>) :
        this(works, trashed, { session.repository.phoneLibrary }, session.ui, session.scope, { session.navigation })

    private val store by lazy(openStore)

    private val mutableTrashNotice = MutableStateFlow<PhoneTrashNotice?>(null)
    val trashNotice: StateFlow<PhoneTrashNotice?> = mutableTrashNotice.asStateFlow()

    /** The library shows the starred works only. */
    val starredOnly = MutableStateFlow(false)

    /** Whether each work read so far was drawn from a photo; fixed once a work is saved. */
    private val photos = MutableStateFlow<Map<String, Boolean>>(emptyMap())
    private val readingPhotos = Mutex()

    /** The first instruction of each work without words, "" for none. The core reads it once. */
    private val firstInstructions = ConcurrentHashMap<String, String>()

    /** [works] starts empty before the first read, which must not look like an empty library. */
    private val read: Flow<List<HistoryListItem>> = works.transform { all -> if (all.isNotEmpty() || !store.hasWorks()) emit(all) }

    /** Newest first. With [starred], the newest starred work stands for its series; [PhoneSeries.count] stays the whole. */
    fun series(starred: Boolean): Flow<List<PhoneSeries>> = combine(
        read.transform { all ->
            do {
                val more = readPhotos(all.map(HistoryListItem::id))
                emit(all)
            } while (more)
        },
        photos,
        ui.map { it.uiLanguage }.distinctUntilChanged(),
    ) { all, _, language ->
        // The marks read before [all] was sent: the collected value may still be the one before them.
        val photos = photos.value
        phoneSeriesGroups(all, starred).map { group ->
            val item = group.representative
            PhoneSeries(group.key, item, group.count, title(item, photos, language), fromPhoto = photos[item.id] == true)
        }
    }.distinctUntilChanged().flowOn(Dispatchers.Default).conflate()

    /** The library's order as it is listed now. */
    fun listed(): List<PhoneViewingOrder.Entry> =
        phoneSeriesGroups(works.value, starredOnly.value).map { PhoneViewingOrder.Entry(it.key, it.representative.id) }

    /** The first work of the series, then the others from the oldest. Empty once the whole series is in the trash. */
    fun works(key: String): Flow<List<PhoneSeriesWork>> = read.map { phoneSeriesWorks(it, key) }.distinctUntilChanged()
        .map { members ->
            while (readPhotos(members.map(HistoryListItem::id))) Unit
            val edges = store.edgesOf(members.mapNotNull(HistoryListItem::lineageNodeId))
            members.map { item ->
                val edge = edges[item.lineageNodeId]
                PhoneSeriesWork(item, edge?.parentId, edge?.derivationKind, edge?.metadataJson)
            }
        }.distinctUntilChanged().flowOn(Dispatchers.Default).conflate()

    /** Null when the work is gone or in the trash. */
    suspend fun entryOf(workId: String): PhoneViewingOrder.Entry? {
        val key = store.seriesKeyOf(workId) ?: return null
        readPhotos(listOf(workId))
        return PhoneViewingOrder.Entry(key, workId)
    }

    /**
     * The same words on every page that names a work. 「写真から」 is known for a
     * work that [series], [works] or [entryOf] has given.
     */
    fun titleOf(item: HistoryListItem): PhoneTileTitle = title(item, photos.value, ui.value.uiLanguage)

    /** Moves what the series shows to the trash; a viewing goes on with the next series. */
    suspend fun trashSeries(key: String) = write {
        val moved = store.trashSeries(key)
        if (moved.isEmpty()) return@write
        mutableTrashNotice.value = PhoneTrashNotice(moved)
        val navigation = navigation()
        navigation.state.value.order?.entries?.firstOrNull { it.series == key }?.let { navigation.leaveTrashed(it.workId, null) }
    }

    /** Moves one work to the trash; the newest one left in its series takes its place in a viewing. */
    suspend fun trashWork(workId: String) = write {
        val moved = store.trashWork(workId) ?: return@write
        mutableTrashNotice.value = PhoneTrashNotice(listOf(workId))
        navigation().leaveTrashed(workId, moved.left?.let { PhoneViewingOrder.Entry(moved.series, it) })
    }

    /** Brings back the works of [trashNotice] and no others. */
    suspend fun undoTrash() = write {
        val notice = mutableTrashNotice.value ?: return@write
        store.restore(notice.workIds)
        mutableTrashNotice.compareAndSet(notice, null)
    }

    /** How many works 「全部戻す」 and 「空にする」 act on, which [trashed] can exceed: it also holds those only the lineage keeps. */
    val trashCount: Flow<Int> = trashed.map { if (it.isEmpty()) 0 else store.trashedIds().size }.distinctUntilChanged().flowOn(Dispatchers.Default)

    suspend fun trashedIds(): List<String> = store.trashedIds()

    suspend fun restoreAllTrashed() = write {
        store.restoreAll()
        clearTrashNotice()
    }

    fun clearTrashNotice() {
        mutableTrashNotice.value = null
    }

    /**
     * In the session's scope: the tile that asked leaves the screen with its
     * work, and its own scope would end before the notice is set. A failure is
     * said by that scope's handler.
     */
    private suspend fun write(block: suspend () -> Unit) = scope.launch { block() }.join()

    /** Reads the next [PHOTO_CHUNK] of [ids] not read yet; true when more are left. */
    private suspend fun readPhotos(ids: List<String>): Boolean = readingPhotos.withLock {
        val unread = ids.filter { it !in photos.value }
        if (unread.isEmpty()) return@withLock false
        try {
            val found = store.imageWorks(unread.take(PHOTO_CHUNK))
            photos.update { it + found }
            unread.size > PHOTO_CHUNK
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            // The tiles keep their words; the next list asks again.
            Log.w("PhoneLibrary", "the photo marks could not be read", error)
            false
        }
    }

    private fun title(item: HistoryListItem, photos: Map<String, Boolean>, language: UiLanguage): PhoneTileTitle {
        val strings = phoneLibraryStrings(language)
        if (photos[item.id] == true) return PhoneTileTitle(strings.fromPhoto, isWords = false)
        val words = item.sourceText ?: item.originalInput
        if (words.isNotBlank()) return PhoneTileTitle(words, isWords = true)
        val ddl = item.normalizedDdl.orEmpty()
        val instruction = if (ddl.isBlank()) "" else firstInstructions.getOrPut(item.id) { firstInstruction(ddl) }
        return PhoneTileTitle(instruction.ifEmpty { strings.untitled }, isWords = ddl.isBlank())
    }
}

/** The first line that is neither a section's title nor blank (Swift `DdlTitles.firstSentenceLine`). */
private fun firstInstruction(ddl: String): String = withoutDdlTitleLines(ddl).lineSequence().firstOrNull(String::isNotBlank).orEmpty()

internal class PhoneSeriesGroup(val key: String, val representative: HistoryListItem, val count: Int)

/**
 * Each series once, the one drawn in last first. [starred] keeps the series
 * with a starred work and shows the newest of those; the count and the place
 * stay the whole series'.
 */
internal fun phoneSeriesGroups(all: List<HistoryListItem>, starred: Boolean): List<PhoneSeriesGroup> =
    all.groupBy(HistoryListItem::seriesKey).entries
        .sortedWith(compareByDescending<Map.Entry<String, List<HistoryListItem>>> { (_, members) -> members.maxOf { it.createdAt } }.thenBy { it.key })
        .mapNotNull { (key, members) ->
            members.filter { !starred || it.starred }.minWithOrNull(NEWEST)?.let { PhoneSeriesGroup(key, it, members.size) }
        }

private val NEWEST = compareByDescending(HistoryListItem::createdAt).thenBy(HistoryListItem::id)

/** An imported first work can be newer than its children; it still leads. */
internal fun phoneSeriesWorks(all: List<HistoryListItem>, key: String): List<HistoryListItem> =
    all.filter { it.seriesKey == key }
        .sortedWith(compareByDescending<HistoryListItem> { it.lineageNodeId == key }.thenBy { it.createdAt }.thenBy { it.id })
