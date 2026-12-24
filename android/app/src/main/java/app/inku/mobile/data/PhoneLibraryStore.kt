package app.inku.mobile.data

import app.inku.mobile.data.db.DescriptionGroupFacts
import app.inku.mobile.data.db.PhoneLibraryDao
import app.inku.mobile.data.db.PhoneSeriesEdge
import app.inku.mobile.data.db.PhoneTrashedWork

/** What `PhoneLibrary` reads and writes beyond the list of works the view model already holds. */
class PhoneLibraryStore internal constructor(
    private val dao: PhoneLibraryDao,
    private val facts: suspend (Collection<String>) -> Map<String, DescriptionGroupFacts>,
) {
    suspend fun hasWorks(): Boolean = dao.hasListedWorks()

    /** Null when the work is gone or in the trash. */
    suspend fun seriesKeyOf(workId: String): String? = dao.activeSeriesKeyOf(workId)

    /** For each id, whether the work was drawn from a photo. */
    suspend fun imageWorks(ids: Collection<String>): Map<String, Boolean> {
        val read = facts(ids)
        return ids.associateWith { read[it]?.imageWork == true }
    }

    /** By the child's node. */
    suspend fun edgesOf(nodeIds: List<String>): Map<String, PhoneSeriesEdge> =
        nodeIds.chunked(500).flatMap { dao.seriesEdges(it) }.associateBy { it.childNodeId }

    suspend fun trashSeries(key: String): List<String> = dao.trashSeries(key, System.currentTimeMillis())

    suspend fun trashWork(workId: String): PhoneTrashedWork? = dao.trashWork(workId, System.currentTimeMillis())

    suspend fun restore(workIds: List<String>) = dao.restoreTrashed(workIds, System.currentTimeMillis())

    /** The works the trash shows; one only the lineage keeps is not among them. */
    suspend fun trashedIds(): List<String> = dao.trashedWorkIds()

    suspend fun restoreAll() {
        dao.restoreAllTrashed(System.currentTimeMillis())
    }
}
