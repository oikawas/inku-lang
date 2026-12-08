package app.inku.mobile.ui.home

import app.inku.mobile.data.db.HistoryListItem

// The library's model filter (Web `features/library/model-filter.ts`,
// 2026-12-08). A work is listed for a model when its instruction step or its
// drawing step used it. Values that resolve to one display name are one
// choice, which matches all of them; "no record" is the last choice. Not kept
// between visits, like the star and revision filters.

/**
 * A chosen filter (Web `LibraryModelFilter`): the display text it was chosen
 * by, the stored values it matches, and whether it asks for works with no
 * model recorded.
 */
data class LibraryModelFilter(
    val label: String,
    val models: List<String>,
    val unrecorded: Boolean,
) {
    /** Web `modelFilterKey`: the same filter gives the same key; an empty filter gives null. */
    val key: Pair<List<String>, Boolean>?
        get() = if (models.isEmpty() && !unrecorded) null else models.sorted() to unrecorded
}

/** One entry of the menu (Web `ModelFilterChoice`), with the number of works counted for it. */
data class LibraryModelFilterChoice(
    val filter: LibraryModelFilter,
    val count: Int,
)

/**
 * A work's model value as the Server reads it (`persistence/model_filter.py`
 * `_value`, `MODEL_BLANK = " \t\r\n"`): the column without surrounding blank
 * space, "" when none.
 */
internal fun libraryModelValue(raw: String?): String = raw?.trim(' ', '\t', '\r', '\n').orEmpty()

/**
 * Whether [item] passes [filter] (Server `ModelFilter`): its instruction or
 * drawing model equals one of the chosen values, or, for "no record", neither
 * step recorded one. Both asked together, a work meeting either passes. No
 * filter, or an empty one, passes every work.
 */
internal fun matchesLibraryModelFilter(item: HistoryListItem, filter: LibraryModelFilter?): Boolean {
    if (filter?.key == null) return true
    val first = libraryModelValue(item.stage1Model)
    val second = libraryModelValue(item.stage2Model)
    if (filter.unrecorded && first.isEmpty() && second.isEmpty()) return true
    return (first.isNotEmpty() && first in filter.models) || (second.isNotEmpty() && second in filter.models)
}

/**
 * The menu's choices (Web `modelFilterChoices` over the Server's
 * `GET /api/history/models`): one per display name, most works first, equal
 * counts by display name, then "no record" when any work has none.
 *
 * [works] are all the works outside the trash; the star, revision and search
 * filters do not narrow the counts. A work that used two values counts once
 * under each; one value for both steps counts once. A choice's count adds the
 * counts of its values. [displayName] is asked once per distinct value. A
 * [selected] filter no choice carries any more stays, last, with 0, so the
 * menu can still say what is on.
 */
internal fun libraryModelFilterChoices(
    works: List<HistoryListItem>,
    displayName: (String) -> String,
    unrecordedLabel: String,
    selected: LibraryModelFilter? = null,
): List<LibraryModelFilterChoice> {
    val counts = HashMap<String, Int>()
    var unrecordedCount = 0
    for (item in works) {
        val values = listOf(libraryModelValue(item.stage1Model), libraryModelValue(item.stage2Model))
            .filter { it.isNotEmpty() }
            .toSet()
        if (values.isEmpty()) unrecordedCount += 1
        for (value in values) counts[value] = (counts[value] ?: 0) + 1
    }
    // The Server's order (count, then value), which Web merges in.
    val ordered = counts.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
    val models = LinkedHashMap<String, MutableList<String>>()
    val totals = HashMap<String, Int>()
    for ((value, count) in ordered) {
        val label = displayName(value).ifEmpty { value }
        models.getOrPut(label) { mutableListOf() }.add(value)
        totals[label] = (totals[label] ?: 0) + count
    }
    val named = models.entries
        .map { (label, values) -> LibraryModelFilterChoice(LibraryModelFilter(label, values.toList(), false), totals.getValue(label)) }
        .sortedWith(compareByDescending<LibraryModelFilterChoice> { it.count }.thenBy { it.filter.label })
    val choices = if (unrecordedCount > 0) {
        named + LibraryModelFilterChoice(LibraryModelFilter(unrecordedLabel, emptyList(), true), unrecordedCount)
    } else {
        named
    }
    val selectedKey = selected?.key ?: return choices
    return if (choices.any { it.filter.key == selectedKey }) choices else choices + LibraryModelFilterChoice(selected, 0)
}
