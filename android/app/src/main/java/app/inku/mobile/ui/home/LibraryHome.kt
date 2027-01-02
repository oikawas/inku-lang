package app.inku.mobile.ui.home

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import app.inku.mobile.data.db.DescriptionGroupFacts
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.HistoryGroupMode
import app.inku.mobile.ui.HistorySortOrder

internal data class LibraryItemGroup(
    val key: String,
    val title: String,
    val items: List<HistoryListItem>,
)

internal fun groupLibraryItems(
    items: List<HistoryListItem>,
    mode: HistoryGroupMode,
    historyRootById: Map<String, String>,
    descriptionFacts: Map<String, DescriptionGroupFacts> = emptyMap(),
): List<LibraryItemGroup> {
    when (mode) {
        HistoryGroupMode.None -> return listOf(LibraryItemGroup("all", "", items))
        HistoryGroupMode.ByDescription -> return groupLibraryItemsByDescription(items, descriptionFacts)
        HistoryGroupMode.ByLineage -> Unit
    }
    val grouped = LinkedHashMap<String, MutableList<HistoryListItem>>()
    items.forEach { item ->
        grouped.getOrPut(historyRootById[item.id] ?: item.id) { mutableListOf() }.add(item)
    }
    return grouped.entries.map { (key, list) ->
        val title = list.first().originalInput.trim().lineSequence().firstOrNull()?.take(36).orEmpty()
            .ifBlank { key.take(8) }
        LibraryItemGroup(key = key, title = title, items = list)
    }
}

internal fun filterAndSortLibraryItems(
    history: List<HistoryListItem>,
    searchQuery: String,
    starredOnly: Boolean,
    sortOrder: HistorySortOrder,
    revisionOnly: Boolean = false,
    modelFilter: LibraryModelFilter? = null,
): List<HistoryListItem> {
    val plan = app.inku.mobile.data.db.LibrarySearchPlan.forQuery(searchQuery)
    val filtered = history.filter { item ->
        (!starredOnly || item.starred) &&
            (!revisionOnly || item.forRevision) &&
            matchesLibraryModelFilter(item, modelFilter) &&
            plan.matches(item)
    }
    return when (sortOrder) {
        HistorySortOrder.NewestFirst -> filtered
        HistorySortOrder.OldestFirst -> filtered.reversed()
    }
}
