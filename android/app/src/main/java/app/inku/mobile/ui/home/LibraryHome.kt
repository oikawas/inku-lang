package app.inku.mobile.ui.home

import app.inku.mobile.ui.icons.IconBeside
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.icons.InkuIconSlot
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.items as listItems
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.inku.mobile.data.db.DescriptionGroupFacts
import app.inku.mobile.data.db.HistoryIdSearch
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.AppTab
import app.inku.mobile.ui.ConfirmDialog
import app.inku.mobile.ui.HistoryArtworkPreview
import app.inku.mobile.ui.HistoryDisplayMode
import app.inku.mobile.ui.HistoryGroupMode
import app.inku.mobile.ui.HistorySortOrder
import app.inku.mobile.ui.ImeAwareOutlinedTextField
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.MascotWidget
import app.inku.mobile.ui.TRASH_DELETE_TAG
import app.inku.mobile.ui.TRASH_RESTORE_TAG
import app.inku.mobile.ui.TRASH_VIEW_TAG
import app.inku.mobile.ui.WorkNotice
import app.inku.mobile.ui.historyTitle
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PresentationCaptionInk
import app.inku.mobile.ui.theme.PresentationCaptionScrim
import app.inku.mobile.ui.theme.PresentationStarInk
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.ui.composition.CompositionFigure
import app.inku.mobile.ui.refinement.compositionFormChoices
import kotlinx.coroutines.CancellationException

internal const val HOME_DRAW_BAR_TAG = "home_draw_bar"
internal const val HOME_CAMERA_BUTTON_TAG = "home_camera_button"
internal const val HOME_SETTINGS_BUTTON_TAG = "home_settings_button"
internal const val HOME_MENU_BUTTON_TAG = "home_menu_button"
internal const val LIBRARY_MODEL_FILTER_BUTTON_TAG = "library_model_filter_button"
internal const val LIBRARY_MODEL_FILTER_MENU_TAG = "library_model_filter_menu"
internal const val LIBRARY_MODEL_FILTER_ALL_TAG = "library_model_filter_all"
internal const val LIBRARY_MODEL_FILTER_CHOICE_TAG_PREFIX = "library_model_filter_choice_"
/** The "by description" order's menu items, followed by the order's stored value. */
internal const val DESCRIPTION_ORDER_TAG_PREFIX = "description_order_"

private val S: InkuStrings
    @Composable @ReadOnlyComposable get() = LocalStrings.current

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

@Composable
internal fun LibraryHomeScreen(
    state: InkuUiState,
    history: List<HistoryListItem>,
    trashed: List<HistoryListItem>,
    viewModel: InkuViewModel,
    gridState: LazyGridState,
    onImportWorkPack: () -> Unit,
    workPackBusy: Boolean,
    onExportSelectedWorkPack: (Set<String>) -> Unit = {},
    onExportSelectedContactSheet: (Set<String>) -> Unit = {},
) {
    val activeItems = remember(history, trashed, state.historyTrashView, state.historySearchQuery, state.historyStarredOnly, state.historyRevisionOnly, state.historyModelFilter, state.historySortOrder) {
        if (state.historyTrashView) {
            when (state.historySortOrder) {
                HistorySortOrder.NewestFirst -> trashed
                HistorySortOrder.OldestFirst -> trashed.reversed()
            }
        } else {
            filterAndSortLibraryItems(
                history = history,
                searchQuery = state.historySearchQuery,
                starredOnly = state.historyStarredOnly,
                sortOrder = state.historySortOrder,
                revisionOnly = state.historyRevisionOnly,
                modelFilter = state.historyModelFilter,
            )
        }
    }
    // The model filter's choices count every work outside the trash, whatever
    // the other filters (Web `GET /api/history/models`). The core's display
    // name is asked once per distinct value, as the description columns do.
    val modelValues = remember(history) {
        history.flatMap { listOf(libraryModelValue(it.stage1Model), libraryModelValue(it.stage2Model)) }
            .filter { it.isNotEmpty() }
            .toSet()
    }
    val modelLabels = remember(modelValues, state.providerSettings, state.providerModelCandidates, state.uiLanguage) {
        modelValues.associateWith { model ->
            runCatching { app.inku.mobile.ui.modelLabelFor(state, model) }.getOrDefault(model)
        }
    }
    val unrecordedModelLabel = S.libraryDescriptionModelNoRecord
    val modelChoices = remember(history, modelLabels, state.historyModelFilter, unrecordedModelLabel) {
        libraryModelFilterChoices(
            works = history,
            displayName = { model -> modelLabels[model] ?: model },
            unrecordedLabel = unrecordedModelLabel,
            selected = state.historyModelFilter,
        )
    }
    val listState = rememberLazyListState()
    var searchRevealed by remember { mutableStateOf(state.historySearchQuery.isNotBlank()) }
    var focusSearch by remember { mutableStateOf(false) }
    val searchFocus = remember { FocusRequester() }
    var pendingBulkAction by remember { mutableStateOf<BulkConfirmAction?>(null) }

    LaunchedEffect(state.historyTrashView) {
        if (state.historyTrashView) searchRevealed = false
    }

    val pullToSearch = remember(gridState, listState, state.historyDisplayMode, state.historyTrashView, state.historySearchQuery) {
        object : NestedScrollConnection {
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (state.historyTrashView) return Offset.Zero
                val atTop = when (state.historyDisplayMode) {
                    HistoryDisplayMode.Grid -> gridState.firstVisibleItemIndex == 0 && gridState.firstVisibleItemScrollOffset == 0
                    HistoryDisplayMode.List -> listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0
                }
                if (atTop && available.y > 24f && !searchRevealed) {
                    searchRevealed = true
                    focusSearch = true
                } else if (searchRevealed && state.historySearchQuery.isBlank() && consumed.y < -24f) {
                    searchRevealed = false
                }
                return Offset.Zero
            }
        }
    }

    pendingBulkAction?.let { action ->
        val message = when (action) {
            is BulkConfirmAction.Trash -> S.libraryConfirmBulkTrash(action.ids.size)
            is BulkConfirmAction.Restore -> S.libraryConfirmBulkRestore(action.ids.size)
            is BulkConfirmAction.Delete -> S.libraryConfirmBulkDelete(action.ids.size)
            is BulkConfirmAction.EmptyTrash -> S.libraryConfirmEmptyTrash(action.ids.size)
        }
        ConfirmDialog(
            message = message,
            onConfirm = {
                when (action) {
                    is BulkConfirmAction.Trash -> viewModel.trashHistoryItems(action.ids)
                    is BulkConfirmAction.Restore -> viewModel.restoreHistoryItems(action.ids)
                    is BulkConfirmAction.Delete -> viewModel.deleteHistoryItemsPermanently(action.ids)
                    is BulkConfirmAction.EmptyTrash -> viewModel.deleteHistoryItemsPermanently(action.ids)
                }
                pendingBulkAction = null
            },
            onDismiss = { pendingBulkAction = null },
        )
    }

    Column(modifier = Modifier.fillMaxSize().statusBarsPadding()) {
        LibraryTopHeader(
            state = state,
            sourceCount = history.size,
            filteredCount = activeItems.size,
            trashedCount = trashed.size,
            modelChoices = modelChoices,
            viewModel = viewModel,
            onImportWorkPack = onImportWorkPack,
            workPackBusy = workPackBusy,
        )
        WorkNotice(state.workNotice, viewModel)
        if (!state.historyTrashView && (searchRevealed || state.historySearchQuery.isNotBlank())) {
            LibrarySearchBar(
                query = state.historySearchQuery,
                focusRequester = searchFocus,
                onQueryChange = viewModel::setHistorySearchQuery,
                onClearOrClose = {
                    if (state.historySearchQuery.isNotBlank()) {
                        viewModel.setHistorySearchQuery("")
                    } else {
                        searchRevealed = false
                    }
                },
            )
            LaunchedEffect(focusSearch) {
                if (focusSearch) {
                    searchFocus.requestFocus()
                    focusSearch = false
                }
            }
        }
        HorizontalDivider(color = LocalInkuColors.current.cardHairline)
        Box(modifier = Modifier.weight(1f).fillMaxWidth().nestedScroll(pullToSearch)) {
            when (state.historyDisplayMode) {
                HistoryDisplayMode.Grid -> LibraryPhotoGrid(
                    items = activeItems,
                    isEmptySource = if (state.historyTrashView) trashed.isEmpty() else history.isEmpty(),
                    state = state,
                    viewModel = viewModel,
                    gridState = gridState,
                    onRequestSingleTrash = { id -> pendingBulkAction = BulkConfirmAction.Trash(setOf(id)) },
                    onRequestSingleRestore = { id -> pendingBulkAction = BulkConfirmAction.Restore(setOf(id)) },
                    onRequestSingleDelete = { id -> pendingBulkAction = BulkConfirmAction.Delete(setOf(id)) },
                )
                HistoryDisplayMode.List -> LibraryListBody(
                    items = activeItems,
                    isEmptySource = if (state.historyTrashView) trashed.isEmpty() else history.isEmpty(),
                    state = state,
                    viewModel = viewModel,
                    listState = listState,
                    onRequestSingleTrash = { id -> pendingBulkAction = BulkConfirmAction.Trash(setOf(id)) },
                    onRequestSingleRestore = { id -> pendingBulkAction = BulkConfirmAction.Restore(setOf(id)) },
                    onRequestSingleDelete = { id -> pendingBulkAction = BulkConfirmAction.Delete(setOf(id)) },
                )
            }
        }
        if (state.quickDrawCompletionId != null) {
            DrawingCompletionBar(onOpen = viewModel::openCompletedQuickDrawWork)
        }
        state.homeNotice?.let { notice ->
            HomeNoticeBar(notice = notice, onDismiss = viewModel::dismissHomeNotice)
        }
        LibraryBottomFooter(
            state = state,
            visibleIds = activeItems.map { it.id },
            trashedCount = trashed.size,
            viewModel = viewModel,
            workPackBusy = workPackBusy,
            onExportSelectedWorkPack = onExportSelectedWorkPack,
            onExportSelectedContactSheet = onExportSelectedContactSheet,
            onRequestBulkTrash = { ids -> pendingBulkAction = BulkConfirmAction.Trash(ids) },
            onRequestBulkRestore = { ids -> pendingBulkAction = BulkConfirmAction.Restore(ids) },
            onRequestBulkDelete = { ids -> pendingBulkAction = BulkConfirmAction.Delete(ids) },
            onRequestEmptyTrash = {
                pendingBulkAction = BulkConfirmAction.EmptyTrash(trashed.mapTo(linkedSetOf()) { it.id })
            },
        )
    }
}

private sealed interface BulkConfirmAction {
    data class Trash(val ids: Set<String>) : BulkConfirmAction
    data class Restore(val ids: Set<String>) : BulkConfirmAction
    data class Delete(val ids: Set<String>) : BulkConfirmAction
    data class EmptyTrash(val ids: Set<String>) : BulkConfirmAction
}

@Composable
private fun LibraryTopHeader(
    state: InkuUiState,
    sourceCount: Int,
    filteredCount: Int,
    trashedCount: Int,
    modelChoices: List<LibraryModelFilterChoice>,
    viewModel: InkuViewModel,
    onImportWorkPack: () -> Unit,
    workPackBusy: Boolean,
) {
    var menuOpen by remember { mutableStateOf(false) }
    val strings = S
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = Dimens.studioHeaderMinHeight)
            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        if (state.historySelectionMode) {
            Text(
                strings.librarySelectedCount(state.historySelectedIds.size),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = { viewModel.setHistorySelectionMode(false) }) {
                Text(strings.libraryDone)
            }
        } else if (state.historyTrashView) {
            TextButton(onClick = { viewModel.setHistoryTrashView(false) }) {
                Text("‹ ${strings.back}")
            }
            Text(
                strings.trashView(trashedCount),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = { viewModel.setHistorySelectionMode(true) }) {
                Text(strings.librarySelect)
            }
        } else {
            LibraryAllStarSegment(
                starredOnly = state.historyStarredOnly,
                onSelect = viewModel::setHistoryStarredOnly,
                modifier = Modifier.weight(1f),
            )
            LibraryModelFilterMenu(
                selected = state.historyModelFilter,
                choices = modelChoices,
                onSelect = viewModel::setHistoryModelFilter,
            )
            Box {
                TextButton(
                    onClick = { menuOpen = true },
                    modifier = Modifier
                        .size(Dimens.touchTarget)
                        .testTag(HOME_MENU_BUTTON_TAG)
                        .semantics { contentDescription = strings.libraryMenuDescription },
                    contentPadding = PaddingValues(0.dp),
                ) {
                    InkuIcon("btn-more")
                }
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot(null) },
                        text = {
                            Text(
                                strings.filteredOfTotal(filteredCount, sourceCount),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        },
                        enabled = false,
                        onClick = {},
                    )
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot(null) },
                        text = { Text(strings.librarySelect) },
                        onClick = {
                            menuOpen = false
                            viewModel.setHistorySelectionMode(true)
                        },
                    )
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot("btn-refine") },
                        text = {
                            val label = if (state.uiLanguage.isEnglish) "Marked for revision only" else "推敲マークのみ"
                            Text("${if (state.historyRevisionOnly) "✓ " else "   "}$label")
                        },
                        onClick = {
                            menuOpen = false
                            viewModel.setHistoryRevisionOnly(!state.historyRevisionOnly)
                        },
                    )
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot(null) },
                        text = { Text("${if (state.historySortOrder == HistorySortOrder.NewestFirst) "✓ " else "   "}${strings.libraryOrderNewest}") },
                        onClick = {
                            menuOpen = false
                            viewModel.setHistorySortOrder(HistorySortOrder.NewestFirst)
                        },
                    )
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot(null) },
                        text = { Text("${if (state.historySortOrder == HistorySortOrder.OldestFirst) "✓ " else "   "}${strings.libraryOrderOldest}") },
                        onClick = {
                            menuOpen = false
                            viewModel.setHistorySortOrder(HistorySortOrder.OldestFirst)
                        },
                    )
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot("lib-thumbs") },
                        text = { Text("${if (state.historyDisplayMode == HistoryDisplayMode.Grid) "✓ " else "   "}${strings.libraryLayoutGrid}") },
                        onClick = {
                            menuOpen = false
                            viewModel.setHistoryDisplayMode(HistoryDisplayMode.Grid)
                        },
                    )
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot("lib-list") },
                        text = { Text("${if (state.historyDisplayMode == HistoryDisplayMode.List) "✓ " else "   "}${strings.libraryLayoutList}") },
                        onClick = {
                            menuOpen = false
                            viewModel.setHistoryDisplayMode(HistoryDisplayMode.List)
                        },
                    )
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    val isEn = state.uiLanguage.isEnglish
                    listOf(
                        HistoryGroupMode.None to (if (isEn) "No grouping" else "グループなし"),
                        HistoryGroupMode.ByDescription to (if (isEn) "Group by description" else "記述ごとにまとめる"),
                        HistoryGroupMode.ByLineage to (if (isEn) "Group by lineage" else "系譜ごとにまとめる"),
                    ).forEach { (mode, label) ->
                        DropdownMenuItem(
                            leadingIcon = {
                                InkuIconSlot(
                                    when (mode) {
                                        HistoryGroupMode.None -> "lib-chronological"
                                        HistoryGroupMode.ByDescription -> "tab-describe"
                                        HistoryGroupMode.ByLineage -> "btn-lineage-vertical"
                                    },
                                )
                            },
                            text = { Text("${if (state.historyGroupMode == mode) "✓ " else "   "}$label") },
                            onClick = {
                                menuOpen = false
                                viewModel.setHistoryGroupMode(mode)
                            },
                        )
                    }
                    // Web's "Order" and Swift's iPhone picker: only while grouped by description.
                    if (state.historyGroupMode == HistoryGroupMode.ByDescription) {
                        HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                        DropdownMenuItem(
                            leadingIcon = { InkuIconSlot(null) },
                            text = {
                                Text(
                                    strings.libraryDescriptionOrder,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            },
                            enabled = false,
                            onClick = {},
                        )
                        listOf(
                            DescriptionOrder.Composition to strings.libraryOrderComposition,
                            DescriptionOrder.Model to strings.libraryOrderModel,
                            DescriptionOrder.Chronological to strings.libraryOrderChronological,
                        ).forEach { (order, label) ->
                            DropdownMenuItem(
                                leadingIcon = { InkuIconSlot(null) },
                                text = { Text("${if (state.historyDescriptionOrder == order) "✓ " else "   "}$label") },
                                modifier = Modifier.testTag("$DESCRIPTION_ORDER_TAG_PREFIX${order.storageValue}"),
                                onClick = {
                                    menuOpen = false
                                    viewModel.setHistoryDescriptionOrder(order)
                                },
                            )
                        }
                    }
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot(null) },
                        text = { Text(strings.trashView(trashedCount)) },
                        modifier = Modifier.testTag(TRASH_VIEW_TAG),
                        onClick = {
                            menuOpen = false
                            viewModel.setHistoryTrashView(true)
                        },
                    )
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot("lib-import-pack") },
                        text = { Text(strings.historyWorkPackImport) },
                        enabled = !workPackBusy && !state.isRunning,
                        onClick = {
                            menuOpen = false
                            onImportWorkPack()
                        },
                    )
                    DropdownMenuItem(
                        leadingIcon = { InkuIconSlot(null) },
                        text = { Text(strings.libraryRefresh) },
                        onClick = {
                            menuOpen = false
                            viewModel.refreshHistory()
                        },
                    )
                }
            }
            TextButton(
                onClick = { viewModel.setTab(AppTab.Settings) },
                modifier = Modifier
                    .size(Dimens.touchTarget)
                    .testTag(HOME_SETTINGS_BUTTON_TAG)
                    .semantics { contentDescription = strings.settings },
                contentPadding = PaddingValues(0.dp),
            ) {
                Text("⚙", style = MaterialTheme.typography.titleLarge)
            }
        }
    }
}

@Composable
private fun LibraryAllStarSegment(
    starredOnly: Boolean,
    onSelect: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(100),
        color = LocalInkuColors.current.chipSurface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Row(
            modifier = Modifier.padding(Dimens.spaceXs),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            SegmentChoice(
                label = S.libraryAll,
                selected = !starredOnly,
                onClick = { onSelect(false) },
                modifier = Modifier.weight(1f),
            )
            SegmentChoice(
                label = S.libraryStarred,
                selected = starredOnly,
                icon = if (starredOnly) "btn-star-filled" else "btn-star",
                onClick = { onSelect(true) },
                modifier = Modifier.weight(1f),
            )
        }
    }
}

/**
 * The model filter (Web `LibraryModelFilterSelect`): a button naming the
 * current choice, opening every model with its count, then "no record".
 * Filled like a selected segment while a model is chosen.
 */
@Composable
private fun LibraryModelFilterMenu(
    selected: LibraryModelFilter?,
    choices: List<LibraryModelFilterChoice>,
    onSelect: (LibraryModelFilter?) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val strings = S
    val selectedKey = selected?.key
    fun choiceText(choice: LibraryModelFilterChoice): String =
        if (choice.count > 0) {
            strings.libraryModelFilterChoice(choice.filter.label, app.inku.mobile.ui.info.groupDigits(choice.count.toLong()))
        } else {
            choice.filter.label
        }
    val current = selectedKey?.let { key -> choices.firstOrNull { it.filter.key == key } }
    val buttonText = current?.let(::choiceText) ?: strings.libraryModelFilterAll
    val active = selectedKey != null
    val color = if (active) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurfaceVariant
    Box {
        app.inku.mobile.ui.InkuTooltip(strings.tooltipLibraryModelFilter) {
            Surface(
                onClick = { open = true },
                modifier = Modifier
                    .heightIn(min = Dimens.controlSizeSmall)
                    .widthIn(max = Dimens.libraryModelFilterMaxWidth)
                    .testTag(LIBRARY_MODEL_FILTER_BUTTON_TAG)
                    .semantics {
                        contentDescription = strings.libraryModelFilterLabel
                        stateDescription = buttonText
                    },
                shape = RoundedCornerShape(100),
                color = if (active) MaterialTheme.colorScheme.primary else LocalInkuColors.current.chipSurface,
                border = if (active) null else BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                ) {
                    // The funnel is filled while a model is chosen (extra-v6, as btn-star-filled is).
                    InkuIcon(if (active) "btn-filter-active" else "btn-filter", tint = color)
                    Text(
                        buttonText,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                        color = color,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Text("▾", style = MaterialTheme.typography.labelMedium, color = color)
                }
            }
        }
        DropdownMenu(
            expanded = open,
            onDismissRequest = { open = false },
            // A long list scrolls inside the menu.
            modifier = Modifier
                .heightIn(max = Dimens.libraryModelFilterMenuMaxHeight)
                .testTag(LIBRARY_MODEL_FILTER_MENU_TAG),
        ) {
            DropdownMenuItem(
                text = { Text("${if (selectedKey == null) "✓ " else "   "}${strings.libraryModelFilterAll}") },
                onClick = {
                    open = false
                    onSelect(null)
                },
                modifier = Modifier.testTag(LIBRARY_MODEL_FILTER_ALL_TAG),
            )
            choices.forEachIndexed { index, choice ->
                DropdownMenuItem(
                    text = {
                        Text(
                            "${if (choice.filter.key == selectedKey) "✓ " else "   "}${choiceText(choice)}",
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    },
                    onClick = {
                        open = false
                        onSelect(choice.filter)
                    },
                    modifier = Modifier.testTag("$LIBRARY_MODEL_FILTER_CHOICE_TAG_PREFIX$index"),
                )
            }
        }
    }
}

@Composable
private fun SegmentChoice(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: String? = null,
) {
    Surface(
        modifier = modifier
            .heightIn(min = Dimens.controlSizeSmall)
            .clickable(onClick = onClick),
        shape = RoundedCornerShape(100),
        color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface.copy(alpha = 0f),
    ) {
        Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = Dimens.spaceM)) {
            val color = if (selected) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurfaceVariant
            val words = @Composable {
                Text(
                    label,
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    color = color,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (icon == null) words() else IconBeside(icon, tint = color) { words() }
        }
    }
}

@Composable
private fun LibrarySearchBar(
    query: String,
    focusRequester: FocusRequester,
    onQueryChange: (String) -> Unit,
    onClearOrClose: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
    ) {
        ImeAwareOutlinedTextField(
            value = query,
            onValueChange = onQueryChange,
            label = S.searchPlaceholderLong,
            modifier = Modifier.weight(1f).focusRequester(focusRequester),
            singleLine = true,
        )
        TextButton(
            onClick = onClearOrClose,
            modifier = Modifier.size(Dimens.touchTarget),
            contentPadding = PaddingValues(0.dp),
        ) {
            InkuIcon("btn-close", contentDescription = S.close)
        }
    }
}

@Composable
private fun LibraryPhotoGrid(
    items: List<HistoryListItem>,
    isEmptySource: Boolean,
    state: InkuUiState,
    viewModel: InkuViewModel,
    gridState: LazyGridState,
    onRequestSingleTrash: (String) -> Unit,
    onRequestSingleRestore: (String) -> Unit,
    onRequestSingleDelete: (String) -> Unit,
) {
    val describing = !state.historyTrashView && state.historyGroupMode == HistoryGroupMode.ByDescription
    // The core groups off the main thread, and the composition records are
    // read in bulk with them, again only when the shown works change.
    val descriptionLibrary by produceState<DescriptionLibrary?>(null, items, describing) {
        value = if (!describing) null else try {
            viewModel.descriptionLibrary(items)
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            android.util.Log.w("LibraryHome", "description groups failed", error)
            null
        }
    }
    val groups = remember(items, state.historyTrashView, state.historyGroupMode, state.historyRootById, descriptionLibrary) {
        when {
            state.historyTrashView || state.historyGroupMode == HistoryGroupMode.None -> listOf(LibraryItemGroup("all", "", items))
            // Until the core answers, or if it refused, the works show ungrouped.
            state.historyGroupMode == HistoryGroupMode.ByDescription -> descriptionLibrary?.groups ?: listOf(LibraryItemGroup("all", "", items))
            else -> groupLibraryItems(items, state.historyGroupMode, state.historyRootById)
        }
    }
    // By description, the works' order on screen, which is also the order a
    // presentation steps through (Swift `visibleIDs`).
    val knownForms = remember { compositionFormIds(NativePipelineBridge.compositionNames()) }
    val columnsLibrary = descriptionLibrary?.takeIf { describing }
    val order = state.historyDescriptionOrder
    val viewingOrder = remember(items, columnsLibrary, order) {
        columnsLibrary?.orderedIds(order, knownForms) ?: items.map { it.id }
    }
    val onTapWork: (HistoryListItem) -> Unit = { item ->
        if (state.historySelectionMode) {
            viewModel.toggleHistorySelection(item.id)
        } else {
            viewModel.openHistoryPresentation(item, viewingOrder)
        }
    }
    LazyVerticalGrid(
        columns = GridCells.Fixed(3),
        state = gridState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(Dimens.spaceXs),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
    ) {
        if (items.isEmpty()) {
            item(key = "empty", span = { GridItemSpan(maxLineSpan) }) {
                LibraryEmptyMessage(isTrash = state.historyTrashView, isEmptySource = isEmptySource)
            }
        }
        groups.forEach { group ->
            if (group.title.isNotEmpty()) {
                item(key = "grp_${group.key}", span = { GridItemSpan(maxLineSpan) }) {
                    Text(
                        text = "${group.title} (${group.items.size})",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                    )
                }
            }
            val tile: @Composable (HistoryListItem) -> Unit = { item ->
                LibraryPhotoTile(
                    item = item,
                    selectionMode = state.historySelectionMode,
                    checked = item.id in state.historySelectedIds,
                    isTrash = state.historyTrashView,
                    isRunning = state.isRunning,
                    onTap = { onTapWork(item) },
                    onToggleStar = { viewModel.toggleStar(item) },
                    onOpenLineage = { viewModel.openWorkLineage(item) },
                    onOpenActions = { viewModel.openWorkActionsById(item.id) },
                    onTrash = { onRequestSingleTrash(item.id) },
                    onRestore = { onRequestSingleRestore(item.id) },
                    onDelete = { onRequestSingleDelete(item.id) },
                )
            }
            when {
                columnsLibrary == null -> gridItems(group.items, key = { it.id }) { tile(it) }
                // Timeline: no columns, newest first, in the 3-column tiles.
                order == DescriptionOrder.Chronological -> {
                    val byId = group.items.associateBy { it.id }
                    val ids = DescriptionColumns.timeline(columnsLibrary.entries(group.items))
                    gridItems(ids.mapNotNull(byId::get), key = { it.id }) { item ->
                        Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                            tile(item)
                            DescriptionChildMark(columnsLibrary.compositions[item.id])
                        }
                    }
                }
                else -> item(key = "cols_${group.key}", span = { GridItemSpan(maxLineSpan) }) {
                    DescriptionColumnsRow(
                        items = group.items,
                        library = columnsLibrary,
                        order = order,
                        knownForms = knownForms,
                        state = state,
                        tile = tile,
                    )
                }
            }
        }
    }
}

/**
 * One description's works in columns (Swift `DescriptionLibraryGroup`, the
 * iPhone's layout): columns of a fixed width side by side, scrolled sideways
 * inside the group; each column a head and its works top to bottom. A work
 * that shows its ancestor's composition record carries "<kind> child" under it.
 */
@Composable
private fun DescriptionColumnsRow(
    items: List<HistoryListItem>,
    library: DescriptionLibrary,
    order: DescriptionOrder,
    knownForms: List<String>,
    state: InkuUiState,
    tile: @Composable (HistoryListItem) -> Unit,
) {
    val strings = S
    val byId = remember(items) { items.associateBy { it.id } }
    val entries = remember(items, library) { library.entries(items) }
    val columns = remember(entries, order, knownForms) {
        if (order == DescriptionOrder.Model) DescriptionColumns.byModel(entries) else DescriptionColumns.byForm(entries, knownForms)
    }
    val formNames = remember { compositionFormChoices(NativePipelineBridge.compositionNames()).associateBy { it.id } }
    // The core's display name ("provider / model"), as Web's `shortModel`; the reference itself if the core has none.
    val modelNames = remember(columns, order, state.providerSettings, state.providerModelCandidates, state.uiLanguage) {
        if (order != DescriptionOrder.Model) emptyMap() else columns.mapNotNull { it.key }.associateWith { model ->
            runCatching { app.inku.mobile.ui.modelLabelFor(state, model) }.getOrDefault(model)
        }
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceM),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        columns.forEach { column ->
            Column(
                modifier = Modifier.width(Dimens.descriptionColumnWidth),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
            ) {
                if (order == DescriptionOrder.Model) {
                    val full = column.key?.let { modelNames[it] ?: it }
                    val (model, provider) = full?.let(DescriptionColumns::modelHeadParts)
                        ?: (strings.libraryDescriptionModelNoRecord to null)
                    val head: @Composable () -> Unit = {
                        Column(modifier = Modifier.fillMaxWidth()) {
                            DescriptionColumnHead(model)
                            if (provider != null) {
                                Text(
                                    provider,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.outline,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                    // Web's title (`historyModelFull`, the same display name) on a long press.
                    if (full != null) app.inku.mobile.ui.LineageEntryTooltip(full, head) else head()
                } else {
                    val form = column.key
                    val name = form?.let {
                        formNames[it]?.let { choice -> if (state.uiLanguage.isEnglish) choice.labelEn else choice.labelJa } ?: it
                    } ?: strings.libraryDescriptionNoRecord
                    // Web `description-column-head`: the form's figure (16) before its name; "no record" is words only.
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                    ) {
                        if (form != null) {
                            CompositionFigure(
                                form,
                                MaterialTheme.colorScheme.onSurfaceVariant,
                                Modifier.size(Dimens.compositionFigureSize),
                            )
                        }
                        DescriptionColumnHead(name)
                    }
                }
                column.ids.forEach { id ->
                    val item = byId[id] ?: return@forEach
                    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                        Box(modifier = Modifier.size(Dimens.descriptionCardSize)) { tile(item) }
                        DescriptionChildMark(library.compositions[id])
                    }
                }
            }
        }
    }
}

/**
 * "<kind> child" under a work that shows its ancestor's composition record
 * (Web `historyDescriptionChildOf(derivationKindLabel(...))`), in every order
 * as on Swift. The edge's words are `derivationLabel`, which holds Web's
 * `derivation.ts` table word for word (DescriptionColumnsTest reads it); a walk
 * only passes the kinds that keep the DDL, all of which are in it.
 */
@Composable
private fun DescriptionChildMark(composition: DescriptionComposition?) {
    val kind = composition?.inheritedVia ?: return
    Text(
        S.libraryDescriptionChildOf(S.derivationLabel(kind)),
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
private fun DescriptionColumnHead(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.labelMedium,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun LibraryPhotoTile(
    item: HistoryListItem,
    selectionMode: Boolean,
    checked: Boolean,
    isTrash: Boolean,
    isRunning: Boolean,
    onTap: () -> Unit,
    onToggleStar: () -> Unit,
    onOpenLineage: () -> Unit,
    onOpenActions: () -> Unit,
    onTrash: () -> Unit,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
) {
    var contextOpen by remember { mutableStateOf(false) }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(1f)
            .combinedClickable(
                onClick = onTap,
                onLongClick = { if (!selectionMode) contextOpen = true },
            )
            .border(
                if (checked) Dimens.selectionRingWidth else Dimens.hairline,
                if (checked) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline,
                RoundedCornerShape(0.dp),
            ),
    ) {
        HistoryArtworkPreview(item, modifier = Modifier.fillMaxSize())
        if (item.starred) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(Dimens.spaceXs)
                    .background(PresentationCaptionScrim, RoundedCornerShape(100))
                    .padding(horizontal = Dimens.spaceXs),
            ) {
                InkuIcon("btn-star-filled", contentDescription = S.libraryStarred, tint = PresentationStarInk)
            }
        }
        if (item.forRevision) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(Dimens.spaceXs)
                    .background(PresentationCaptionScrim, RoundedCornerShape(100))
                    .padding(horizontal = Dimens.spaceXs),
            ) {
                Text("✎", style = MaterialTheme.typography.labelSmall, color = PresentationCaptionInk)
            }
        }
        if (selectionMode) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(Dimens.spaceXs)
                    .size(Dimens.badgeSize)
                    .background(
                        if (checked) MaterialTheme.colorScheme.primary else PresentationCaptionScrim,
                        RoundedCornerShape(100),
                    )
                    .border(Dimens.hairline, PresentationCaptionInk, RoundedCornerShape(100)),
                contentAlignment = Alignment.Center,
            ) {
                if (checked) {
                    Text("✓", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onPrimary)
                }
            }
        }
        LibraryItemContextMenu(
            expanded = contextOpen,
            isTrash = isTrash,
            starred = item.starred,
            isRunning = isRunning,
            onDismiss = { contextOpen = false },
            onToggleStar = onToggleStar,
            onOpenLineage = onOpenLineage,
            onOpenActions = onOpenActions,
            onTrash = onTrash,
            onRestore = onRestore,
            onDelete = onDelete,
        )
    }
}

@Composable
private fun LibraryListBody(
    items: List<HistoryListItem>,
    isEmptySource: Boolean,
    state: InkuUiState,
    viewModel: InkuViewModel,
    listState: LazyListState,
    onRequestSingleTrash: (String) -> Unit,
    onRequestSingleRestore: (String) -> Unit,
    onRequestSingleDelete: (String) -> Unit,
) {
    LazyColumn(
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(vertical = Dimens.spaceXs),
    ) {
        if (items.isEmpty()) {
            item(key = "empty") {
                LibraryEmptyMessage(isTrash = state.historyTrashView, isEmptySource = isEmptySource)
            }
        }
        listItems(items, key = { it.id }) { item ->
            LibraryListRow(
                item = item,
                selectionMode = state.historySelectionMode,
                checked = item.id in state.historySelectedIds,
                isTrash = state.historyTrashView,
                isRunning = state.isRunning,
                onTap = {
                    if (state.historySelectionMode) {
                        viewModel.toggleHistorySelection(item.id)
                    } else {
                        viewModel.openHistoryPresentation(item, items.map { it.id })
                    }
                },
                onToggleStar = { viewModel.toggleStar(item) },
                onOpenLineage = { viewModel.openWorkLineage(item) },
                onOpenActions = { viewModel.openWorkActionsById(item.id) },
                onTrash = { onRequestSingleTrash(item.id) },
                onRestore = { onRequestSingleRestore(item.id) },
                onDelete = { onRequestSingleDelete(item.id) },
            )
            HorizontalDivider(color = LocalInkuColors.current.cardHairline)
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun LibraryListRow(
    item: HistoryListItem,
    selectionMode: Boolean,
    checked: Boolean,
    isTrash: Boolean,
    isRunning: Boolean,
    onTap: () -> Unit,
    onToggleStar: () -> Unit,
    onOpenLineage: () -> Unit,
    onOpenActions: () -> Unit,
    onTrash: () -> Unit,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
) {
    var contextOpen by remember { mutableStateOf(false) }
    val dateText = remember(item.createdAt) { formatLibraryTimestamp(item.createdAt) }
    val modelText = item.stage1Model ?: item.stage2Model ?: ""
    Box {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(if (checked) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.background)
                .combinedClickable(
                    onClick = onTap,
                    onLongClick = { if (!selectionMode) contextOpen = true },
                )
                .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            if (selectionMode) {
                Box(
                    modifier = Modifier
                        .size(Dimens.badgeSize)
                        .background(
                            if (checked) MaterialTheme.colorScheme.primary else LocalInkuColors.current.chipSurface,
                            RoundedCornerShape(100),
                        )
                        .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(100)),
                    contentAlignment = Alignment.Center,
                ) {
                    if (checked) {
                        Text("✓", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onPrimary)
                    }
                }
            }
            Box(
                modifier = Modifier
                    .size(Dimens.buttonHeightLarge)
                    .border(Dimens.hairline, LocalInkuColors.current.cardHairline, RoundedCornerShape(0.dp)),
            ) {
                HistoryArtworkPreview(item, modifier = Modifier.fillMaxSize())
            }
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
            ) {
                Text(
                    historyTitle(item),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    Text(dateText, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (item.starred) {
                        InkuIcon("btn-star-filled", contentDescription = S.libraryStarred, tint = PresentationStarInk)
                    }
                    if (modelText.isNotBlank()) {
                        Text(
                            modelText,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
        LibraryItemContextMenu(
            expanded = contextOpen,
            isTrash = isTrash,
            starred = item.starred,
            isRunning = isRunning,
            onDismiss = { contextOpen = false },
            onToggleStar = onToggleStar,
            onOpenLineage = onOpenLineage,
            onOpenActions = onOpenActions,
            onTrash = onTrash,
            onRestore = onRestore,
            onDelete = onDelete,
        )
    }
}

@Composable
private fun LibraryItemContextMenu(
    expanded: Boolean,
    isTrash: Boolean,
    starred: Boolean,
    isRunning: Boolean,
    onDismiss: () -> Unit,
    onToggleStar: () -> Unit,
    onOpenLineage: () -> Unit,
    onOpenActions: () -> Unit,
    onTrash: () -> Unit,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
) {
    DropdownMenu(expanded = expanded, onDismissRequest = onDismiss) {
        if (isTrash) {
            DropdownMenuItem(
                text = { Text(S.restoreWork) },
                leadingIcon = { InkuIconSlot(null) },
                enabled = !isRunning,
                modifier = Modifier.testTag(TRASH_RESTORE_TAG),
                onClick = { onDismiss(); onRestore() },
            )
            DropdownMenuItem(
                text = { Text(S.deleteForGood, color = MaterialTheme.colorScheme.error) },
                leadingIcon = { InkuIcon("btn-delete-all", tint = MaterialTheme.colorScheme.error) },
                enabled = !isRunning,
                modifier = Modifier.testTag(TRASH_DELETE_TAG),
                onClick = { onDismiss(); onDelete() },
            )
        } else {
            DropdownMenuItem(
                text = { Text(S.libraryStarred) },
                leadingIcon = { InkuIcon(if (starred) "btn-star-filled" else "btn-star") },
                onClick = { onDismiss(); onToggleStar() },
            )
            DropdownMenuItem(
                text = { Text(S.workLineage) },
                leadingIcon = { InkuIcon("btn-lineage-vertical") },
                onClick = { onDismiss(); onOpenLineage() },
            )
            DropdownMenuItem(
                text = { Text(S.libraryOpenWorkActions) },
                leadingIcon = { InkuIcon("btn-refine") },
                enabled = !isRunning,
                onClick = { onDismiss(); onOpenActions() },
            )
            DropdownMenuItem(
                text = { Text(S.moveToTrash, color = MaterialTheme.colorScheme.error) },
                leadingIcon = { InkuIconSlot(null) },
                enabled = !isRunning,
                onClick = { onDismiss(); onTrash() },
            )
        }
    }
}

@Composable
private fun LibraryEmptyMessage(isTrash: Boolean, isEmptySource: Boolean) {
    val text = when {
        isTrash -> S.trashEmpty
        !isEmptySource -> S.noMatchingWorks
        else -> S.homeDrawPlaceholder
    }
    Text(
        text,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceXl),
    )
}

@Composable
private fun LibraryBottomFooter(
    state: InkuUiState,
    visibleIds: List<String>,
    trashedCount: Int,
    viewModel: InkuViewModel,
    workPackBusy: Boolean,
    onExportSelectedWorkPack: (Set<String>) -> Unit,
    onExportSelectedContactSheet: (Set<String>) -> Unit,
    onRequestBulkTrash: (Set<String>) -> Unit,
    onRequestBulkRestore: (Set<String>) -> Unit,
    onRequestBulkDelete: (Set<String>) -> Unit,
    onRequestEmptyTrash: () -> Unit,
) {
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding(),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.bottomNavDivider),
    ) {
        when {
            state.historySelectionMode -> {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(
                        enabled = visibleIds.isNotEmpty(),
                        onClick = { viewModel.selectAllHistory(visibleIds) },
                    ) { IconBeside("btn-select-all") { Text(S.librarySelectAll) } }
                    TextButton(
                        enabled = state.historySelectedIds.isNotEmpty(),
                        onClick = viewModel::clearHistorySelection,
                    ) { Text(S.libraryClearSelection) }
                    if (state.historyTrashView) {
                        TextButton(
                            enabled = state.historySelectedIds.isNotEmpty() && !state.isRunning,
                            modifier = Modifier.testTag(TRASH_RESTORE_TAG),
                            onClick = { onRequestBulkRestore(state.historySelectedIds) },
                        ) { Text("${S.restoreWork} (${state.historySelectedIds.size})") }
                        TextButton(
                            enabled = state.historySelectedIds.isNotEmpty() && !state.isRunning,
                            modifier = Modifier.testTag(TRASH_DELETE_TAG),
                            onClick = { onRequestBulkDelete(state.historySelectedIds) },
                        ) {
                            IconBeside("btn-delete-all", tint = MaterialTheme.colorScheme.error) {
                                Text("${S.deleteForGood} (${state.historySelectedIds.size})", color = MaterialTheme.colorScheme.error)
                            }
                        }
                        if (trashedCount > 0) {
                            TextButton(
                                enabled = !state.isRunning,
                                onClick = onRequestEmptyTrash,
                            ) { Text(S.libraryEmptyTrash, color = MaterialTheme.colorScheme.error) }
                        }
                    } else {
                        TextButton(
                            enabled = state.historySelectedIds.isNotEmpty() && !state.isRunning && !workPackBusy,
                            onClick = { onExportSelectedWorkPack(state.historySelectedIds) },
                        ) { Text(if (state.uiLanguage.isEnglish) "Work pack" else "パック書出") }
                        TextButton(
                            enabled = state.historySelectedIds.isNotEmpty() && !state.isRunning && !workPackBusy,
                            onClick = { onExportSelectedContactSheet(state.historySelectedIds) },
                        ) { Text(if (state.uiLanguage.isEnglish) "Contact sheet" else "一覧画像") }
                        TextButton(
                            enabled = state.historySelectedIds.isNotEmpty() && !state.isRunning,
                            onClick = { onRequestBulkTrash(state.historySelectedIds) },
                        ) { Text("${S.moveToTrash} (${state.historySelectedIds.size})", color = MaterialTheme.colorScheme.error) }
                    }
                }
            }
            state.isRunning -> {
                CompactRunStatusBar(
                    state = state,
                    onOpen = {
                        if (state.quickDrawActive) viewModel.showQuickDrawWait() else viewModel.openStudio()
                    },
                    onStop = viewModel::stopDrawing,
                )
            }
            !state.historyTrashView -> {
                val modelValidationError = remember(state.selectedModelId, state.selectedStage2ModelId, state.providerSettings) {
                    viewModel.quickDrawModelValidationError()
                }
                val barState = remember(state, modelValidationError) {
                    resolveQuickDrawBarState(state, modelValidationError)
                }
                val guideText = quickDrawStatusGuide(barState, state.quickDrawText, S)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    Surface(
                        modifier = Modifier
                            .weight(1f)
                            .heightIn(min = Dimens.touchTarget)
                            .testTag(HOME_DRAW_BAR_TAG)
                            .clickable {
                                when (barState) {
                                    QuickDrawBarState.Ready,
                                    is QuickDrawBarState.Failed,
                                    -> viewModel.openQuickDrawSheet()
                                    QuickDrawBarState.Running -> {
                                        if (state.quickDrawActive) viewModel.showQuickDrawWait() else viewModel.openStudio()
                                    }
                                    QuickDrawBarState.NeedsReview -> viewModel.openStudio()
                                    QuickDrawBarState.HasCandidates -> viewModel.setTab(AppTab.Lineage)
                                    is QuickDrawBarState.ModelUnavailable -> {
                                        viewModel.setTab(AppTab.Settings)
                                        viewModel.setSettingsPane(barState.destination)
                                    }
                                }
                            },
                        shape = RoundedCornerShape(Dimens.radiusCard),
                        color = LocalInkuColors.current.inputWellSurface,
                        border = BorderStroke(
                            Dimens.hairline,
                            if (barState is QuickDrawBarState.Failed || barState is QuickDrawBarState.ModelUnavailable) {
                                MaterialTheme.colorScheme.error
                            } else {
                                LocalInkuColors.current.cardHairline
                            },
                        ),
                    ) {
                        Box(
                            modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            Text(
                                guideText,
                                style = MaterialTheme.typography.bodyMedium,
                                color = when {
                                    barState is QuickDrawBarState.Failed || barState is QuickDrawBarState.ModelUnavailable -> MaterialTheme.colorScheme.error
                                    barState == QuickDrawBarState.Ready && !app.inku.mobile.ui.hasDescription(state.quickDrawText) -> MaterialTheme.colorScheme.onSurfaceVariant
                                    else -> MaterialTheme.colorScheme.onSurface
                                },
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    val cameraLabel = S.camera
                    Surface(
                        modifier = Modifier
                            .size(Dimens.touchTarget)
                            .testTag(HOME_CAMERA_BUTTON_TAG)
                            .clickable(onClick = viewModel::requestCameraCaptureDirect)
                            .semantics { contentDescription = cameraLabel },
                        shape = RoundedCornerShape(100),
                        color = MaterialTheme.colorScheme.secondary,
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            // Decorative: the button keeps its name, cameraLabel, above.
                            InkuIcon("btn-camera", tint = MaterialTheme.colorScheme.onSecondary)
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun CompactRunStatusBar(
    state: InkuUiState,
    onOpen: () -> Unit,
    onStop: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .heightIn(min = Dimens.touchTarget)
                .clickable(onClick = onOpen),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            MascotWidget(mascotKind = state.mascotKind, modifier = Modifier.size(Dimens.controlSizeSmall))
            Text(
                S.drawing,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurface,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        OutlinedButton(
            onClick = onStop,
            shape = RoundedCornerShape(100),
            border = BorderStroke(Dimens.hairline, MaterialTheme.colorScheme.error),
            colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
        ) {
            Text(S.stop, maxLines = 1)
        }
    }
}

private fun formatLibraryTimestamp(epochMillis: Long): String {
    if (epochMillis <= 0L) return ""
    return SimpleDateFormat("yyyy/MM/dd HH:mm", Locale.getDefault()).format(Date(epochMillis))
}
