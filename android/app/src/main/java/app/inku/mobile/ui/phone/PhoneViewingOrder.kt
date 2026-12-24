package app.inku.mobile.ui.phone

/**
 * A viewing keeps the order it was opened with even when the library changes underneath it
 * (Swift `PhoneViewingOrder`). It goes from series to series; each shows one work.
 */
@ConsistentCopyVisibility
data class PhoneViewingOrder private constructor(val entries: List<Entry>, private val currentSeries: String?) {
    data class Entry(val series: String, val workId: String)

    val ids: List<String> get() = entries.map(Entry::workId)
    val current: Entry? get() = entries.firstOrNull { it.series == currentSeries }
    val currentId: String? get() = current?.workId

    /** The neighbouring series; the ends stay. */
    fun move(delta: Int): PhoneViewingOrder {
        val index = entries.indexOfFirst { it.series == currentSeries }
        val next = entries.getOrNull(index + delta)
        return if (index < 0 || next == null) this else copy(currentSeries = next.series)
    }

    fun append(more: List<Entry>): PhoneViewingOrder {
        val known = entries.mapTo(HashSet(), Entry::series)
        return copy(entries = entries + more.filter { known.add(it.series) })
    }

    /** A newly saved work: its series shows it in place, or a new series comes first. */
    fun insertFirst(entry: Entry, select: Boolean): PhoneViewingOrder {
        val index = entries.indexOfFirst { it.series == entry.series }
        val next = if (index < 0) listOf(entry) + entries else entries.toMutableList().also { it[index] = entry }
        return PhoneViewingOrder(next, if (select) entry.series else currentSeries)
    }

    /** The next series takes the place of the one removed, or the last when there is none after it. */
    fun remove(workId: String): PhoneViewingOrder {
        val index = entries.indexOfFirst { it.workId == workId }
        if (index < 0) return this
        val left = entries.filterIndexed { at, _ -> at != index }
        val series = if (entries[index].series != currentSeries) currentSeries else left.getOrNull(minOf(index, left.lastIndex))?.series
        return PhoneViewingOrder(left, series)
    }

    companion object {
        /** [current] may show another work of its series than the listing does. */
        operator fun invoke(entries: List<Entry>, current: Entry): PhoneViewingOrder {
            val listed = entries.distinctBy(Entry::series)
            val index = listed.indexOfFirst { it.series == current.series }
            val all = if (index < 0) listed + current else listed.toMutableList().also { it[index] = current }
            return PhoneViewingOrder(all, current.series)
        }
    }
}
