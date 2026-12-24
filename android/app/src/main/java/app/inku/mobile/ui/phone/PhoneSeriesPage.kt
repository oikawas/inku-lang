package app.inku.mobile.ui.phone

import android.util.Log
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.ui.HistoryThumbnailCache
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.derivationKindIcon
import app.inku.mobile.ui.derivationKindLabel
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.PhoneSeriesStrings
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.i18n.phoneSeriesStrings
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.modelLabelFor
import app.inku.mobile.ui.theme.PhoneSeriesTokens
import app.inku.mobile.ui.theme.PresentationStarInk
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val NOTICE_MILLIS = 5_000L
private const val BREATH_MILLIS = 1_000
private const val COLUMNS = 2

/** The menu of one tile, with what its work can be refined by. */
private class TileMenu(val workId: String, val kinds: List<PhoneRefineKind>)

private class OpenWindow(val window: PhoneRefineWindow, val choice: PhoneRefineChoice)

/**
 * Every work of a series, the first one first, each named by what it changed.
 * A press opens a work; a long press branches from it. The options being drawn
 * wait at the end (Swift `PhoneSeriesView`).
 */
@Composable
internal fun PhoneSeriesPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Series) {
    val texts = phoneSeriesStrings(state.uiLanguage)
    val listed by remember(route.key) { session.library.works(route.key) }.collectAsState(null)
    val run by session.seriesRun.state.collectAsState()
    val own = run.seriesKey == route.key
    var window by remember { mutableStateOf<OpenWindow?>(null) }

    val empty = listed?.isEmpty() == true
    // The library offers to undo it.
    LaunchedEffect(empty) { if (empty) session.navigation.home() }

    Column(Modifier.fillMaxSize().safeDrawingPadding().testTag("PhonePage:Series")) {
        PhoneReadingBar(texts.refine, onBack = { session.navigation.close(route) })
        Text(
            texts.hint,
            Modifier.fillMaxWidth().padding(horizontal = PhoneSeriesTokens.hintInset).padding(bottom = PhoneSeriesTokens.hintBottom),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Box(Modifier.weight(1f)) {
            listed?.let { works -> Tiles(session, state, viewModel, route, works, if (own) run else PhoneSeriesRunState()) { window = it } }
        }
        Foot(session, state, run, own, route.key, texts)
    }
    window?.let { it.window.Show(session, state, viewModel, it.choice) }
}

@Composable
private fun Tiles(
    session: PhoneSession,
    state: InkuUiState,
    viewModel: InkuViewModel,
    route: PhoneRoute.Series,
    works: List<PhoneSeriesWork>,
    run: PhoneSeriesRunState,
    onWindow: (OpenWindow?) -> Unit,
) {
    val strings = LocalStrings.current
    val texts = phoneSeriesStrings(state.uiLanguage)
    val names = remember(state.uiLanguage) { PhoneCompositionNames(NativePipelineBridge.compositionNames(), state.uiLanguage.code) }
    val scope = rememberCoroutineScope()
    val grid = rememberLazyGridState()
    var menu by remember { mutableStateOf<TileMenu?>(null) }
    // The work's own tile takes the place of its card.
    val ids = remember(works) { works.mapTo(HashSet()) { it.item.id } }
    val lanes = run.lanes.filter { it.workId !in ids }

    // Seen from the top of a long series, the cards of a new run would be out of sight.
    LaunchedEffect(run.running) { if (run.running && lanes.isNotEmpty()) grid.animateScrollToItem(works.size + lanes.lastIndex) }

    LazyVerticalGrid(
        columns = GridCells.Fixed(COLUMNS),
        state = grid,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(PhoneSeriesTokens.pageInset, PhoneSeriesTokens.pageTop, PhoneSeriesTokens.pageInset, PhoneSeriesTokens.pageBottom),
        horizontalArrangement = Arrangement.spacedBy(PhoneSeriesTokens.columnGap),
        verticalArrangement = Arrangement.spacedBy(PhoneSeriesTokens.rowGap),
    ) {
        itemsIndexed(works, key = { _, work -> work.item.id }) { index, work ->
            val id = work.item.id
            val detail = remember(work, state.uiLanguage, state.providerSettings) {
                phoneSeriesDetail(work, session.library.titleOf(work.item), { modelLabelFor(state, it) }, names, strings, texts)
            }
            Tile(
                work, detail, texts.picture(index + 1, works.size), current = id == route.workId, texts,
                onOpen = { session.navigation.showWork(PhoneViewingOrder.Entry(route.key, id)) },
                onHold = { scope.launch { menu = TileMenu(id, refineKinds(session, id)) } },
            ) {
                DropdownMenu(expanded = menu?.workId == id, onDismissRequest = { menu = null }) {
                    val reviewing by session.review.state.collectAsState()
                    MenuRows(
                        work.item, menu?.takeIf { it.workId == id }?.kinds.orEmpty(), state.isRunning, reviewing != null, texts,
                        close = { menu = null },
                        onColors = { session.seriesRun.startColors(id, route.key) },
                        onTouches = { session.seriesRun.startTouches(id, route.key) },
                        onKind = { kind -> session.scope.launch { onWindow(openWindow(session, kind, id, route.key) { onWindow(null) }) } },
                        onStar = { viewModel.toggleStar(work.item) },
                        onTrash = { session.scope.launch { session.library.trashWork(id) } },
                    )
                }
            }
        }
        // A saved card keeps its place under the key its tile will have.
        items(lanes, key = { it.workId ?: it.id }) { lane -> Lane(lane, run.running, strings, texts) { session.seriesRun.dismissLane(lane.id) } }
    }
}

/** Read for the work that was held, whichever work is on view; none when it cannot be read. */
private suspend fun refineKinds(session: PhoneSession, workId: String): List<PhoneRefineKind> {
    if (phoneRefineWindows.isEmpty()) return emptyList()
    return try {
        withContext(Dispatchers.IO) {
            session.repository.getHistoryById(workId)?.let { phoneRefineKinds(it, session.repository.isDescriptionLocked(it)) }.orEmpty()
        }
    } catch (error: CancellationException) {
        throw error
    } catch (error: Exception) {
        Log.w("PhoneSeriesPage", "the refinements could not be read", error)
        emptyList()
    }
}

private suspend fun openWindow(session: PhoneSession, kind: PhoneRefineKind, workId: String, seriesKey: String, close: () -> Unit): OpenWindow? {
    val window = phoneRefineWindows[kind] ?: return null
    val work = session.repository.getHistoryById(workId)?.takeUnless { it.trashed } ?: return null
    return OpenWindow(window, PhoneRefineChoice(work, seriesKey, close))
}

// --- Cards ------------------------------------------------------------------

@Composable
private fun Tile(
    work: PhoneSeriesWork,
    detail: String?,
    name: String,
    current: Boolean,
    texts: PhoneSeriesStrings,
    onOpen: () -> Unit,
    onHold: () -> Unit,
    menu: @Composable () -> Unit,
) {
    Box {
        Column(
            Modifier.fillMaxWidth().combinedClickable(onLongClickLabel = texts.branch, onLongClick = onHold, onClick = onOpen)
                .semantics { selected = current }.testTag("PhoneSeriesTile:${work.item.id}"),
            Arrangement.spacedBy(PhoneSeriesTokens.labelGap),
        ) {
            val ring = if (current) Modifier.border(PhoneSeriesTokens.ringWidth, MaterialTheme.colorScheme.onBackground, RoundedCornerShape(PhoneSeriesTokens.ringCorner)) else Modifier
            Box(ring.padding(PhoneSeriesTokens.ringGap)) {
                Picture {
                    Thumbnail(work.item, name)
                    if (work.item.starred) {
                        InkuIcon("btn-star-filled", Modifier.align(Alignment.BottomStart).padding(PhoneSeriesTokens.markInset),
                            contentDescription = LocalStrings.current.libraryStarred, tint = PresentationStarInk)
                    }
                }
            }
            Label(work.derivationKind, detail)
        }
        menu()
    }
}

@Composable
private fun Picture(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) =
    Box(modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(PhoneSeriesTokens.pictureCorner)), content = content)

/** The saved picture over the whole square; until it is made, the same ground as a card that waits. */
@Composable
private fun Thumbnail(item: HistoryListItem, name: String) {
    val context = LocalContext.current
    val image by produceState<ImageBitmap?>(null, item.id, item.renderHash, item.thumbnailPath) {
        value = HistoryThumbnailCache.get(context, item.renderHash ?: item.id, item.thumbnailPath)
    }
    val ground = Modifier.fillMaxSize().semantics { contentDescription = name }
        .background(MaterialTheme.colorScheme.onBackground.copy(alpha = PhoneSeriesTokens.WAITING_ALPHA))
    when (val picture = image) {
        null -> Box(ground)
        else -> Image(picture, contentDescription = null, modifier = ground, contentScale = ContentScale.Crop)
    }
}

@Composable
private fun Label(kind: String?, detail: String?) {
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.fillMaxWidth().padding(horizontal = PhoneSeriesTokens.ringGap), Arrangement.spacedBy(PhoneSeriesTokens.lineGap)) {
        Row(horizontalArrangement = Arrangement.spacedBy(PhoneSeriesTokens.iconGap), verticalAlignment = Alignment.CenterVertically) {
            val shown = phoneSeriesKind(kind)
            InkuIcon(derivationKindIcon(shown), tint = quiet)
            Text(derivationKindLabel(shown), style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        detail?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = quiet, maxLines = 2, overflow = TextOverflow.Ellipsis) }
    }
}

/** An option that is not a work yet. A failed one says why, and a press clears it. */
@Composable
private fun Lane(lane: PhoneLane, running: Boolean, strings: InkuStrings, texts: PhoneSeriesStrings, onDismiss: () -> Unit) {
    val close = phoneDrawingStrings(LocalUiLanguage.current).close
    val failed = lane.state as? PhoneLane.State.Failed
    val waits = lane.state == PhoneLane.State.Waiting
    Column(
        if (failed != null) Modifier.fillMaxWidth().clickable(enabled = !running, onClickLabel = close, onClick = onDismiss)
        else Modifier.fillMaxWidth().semantics(mergeDescendants = true) { stateDescription = if (waits) texts.waiting else texts.drawing },
        Arrangement.spacedBy(PhoneSeriesTokens.labelGap),
    ) {
        Box(Modifier.padding(PhoneSeriesTokens.ringGap)) {
            if (failed != null) Picture(Modifier.background(MaterialTheme.colorScheme.surfaceVariant)) {
                Text(failed.reason, Modifier.align(Alignment.Center).padding(PhoneSeriesTokens.reasonInset), textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, overflow = TextOverflow.Ellipsis)
                Text("×", Modifier.align(Alignment.TopEnd).padding(horizontal = PhoneSeriesTokens.footGap).clearAndSetSemantics {},
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else Picture { if (waits) Box(Modifier.fillMaxSize().background(waitingInk(PhoneSeriesTokens.WAITING_ALPHA))) else Breathing() }
        }
        Label(lane.kind, lane.detail)
    }
}

@Composable
private fun waitingInk(alpha: Float): Color = MaterialTheme.colorScheme.onBackground.copy(alpha = alpha)

/** The picture being drawn. The system's animation scale stills it. */
@Composable
private fun Breathing() {
    val breath = rememberInfiniteTransition(label = "drawing")
    val alpha by breath.animateFloat(PhoneSeriesTokens.WAITING_ALPHA, PhoneSeriesTokens.DRAWING_ALPHA,
        infiniteRepeatable(tween(BREATH_MILLIS), RepeatMode.Reverse), label = "breath")
    Box(Modifier.fillMaxSize().background(waitingInk(alpha)))
}

// --- The long press ---------------------------------------------------------

@Composable
private fun MenuRows(
    item: HistoryListItem,
    kinds: List<PhoneRefineKind>,
    running: Boolean,
    reviewing: Boolean,
    texts: PhoneSeriesStrings,
    close: () -> Unit,
    onColors: () -> Unit,
    onTouches: () -> Unit,
    onKind: (PhoneRefineKind) -> Unit,
    onStar: () -> Unit,
    onTrash: () -> Unit,
) {
    @Composable
    fun row(title: String, icon: String, note: String? = null, enabled: Boolean = true, danger: Boolean = false, action: () -> Unit) {
        val error = MaterialTheme.colorScheme.error
        DropdownMenuItem(
            text = {
                Column {
                    Text(title)
                    note?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
                }
            },
            leadingIcon = { InkuIcon(icon) },
            enabled = enabled,
            colors = if (danger) MenuDefaults.itemColors(textColor = error, leadingIconColor = error) else MenuDefaults.itemColors(),
            onClick = {
                close()
                action()
            },
        )
    }
    row(texts.changeColors, "color-catalog", texts.threeAtOnce, !running, action = onColors)
    row(texts.changeTouch, "menu-tool", texts.threeAtOnce, !running, action = onTouches)
    kinds.forEach { kind ->
        val title = when (kind) {
            PhoneRefineKind.Composition -> texts.changeComposition
            PhoneRefineKind.Words -> texts.changeWords
            PhoneRefineKind.Models -> texts.changeModel
        }
        // New words may stop for a review, and there is one at a time.
        row(title, kind.icon, texts.modelDraws, !running && !(kind == PhoneRefineKind.Words && reviewing)) { onKind(kind) }
    }
    HorizontalDivider()
    row(if (item.starred) texts.removeStar else texts.addStar, if (item.starred) "btn-star-filled" else "btn-star", action = onStar)
    row(texts.trash, "btn-delete-all", enabled = !running, danger = true, action = onTrash)
}

// --- The foot ---------------------------------------------------------------

@Composable
private fun Foot(session: PhoneSession, state: InkuUiState, run: PhoneSeriesRunState, own: Boolean, seriesKey: String, texts: PhoneSeriesStrings) {
    val strings = LocalStrings.current
    val drawing = phoneDrawingStrings(state.uiLanguage)
    val trashed by session.library.trashNotice.collectAsState()
    if (own) run.notice?.let { notice ->
        // Why a run ended early stays until it is closed or another one starts.
        val passing = notice == PhoneSeriesNotice.Nothing || notice == PhoneSeriesNotice.AllDrawn
        LaunchedEffect(notice) {
            if (!passing) return@LaunchedEffect
            delay(NOTICE_MILLIS)
            session.seriesRun.dismissNotice()
        }
        FootRow(phoneSeriesNoticeText(notice, run.kind, strings, texts), "×", session.seriesRun::dismissNotice, actionName = drawing.close)
    }
    trashed?.let { notice ->
        LaunchedEffect(notice) {
            delay(NOTICE_MILLIS)
            session.library.clearTrashNotice()
        }
        FootRow(texts.trashed(notice.workIds.size), texts.undo, { session.scope.launch { session.library.undoTrash() } })
    }
    if (own && run.running) FootRow(drawing.refining(run.done, run.total), strings.stop, session.seriesRun::stop, enabled = !run.stopping)
    // The tiles and the row above say what this series' own refinement does.
    PhoneBand(session) { band ->
        !(band is PhoneRunBand.Refining && band.seriesKey == seriesKey) && !(band is PhoneRunBand.RefinementFailed && band.seriesKey == seriesKey)
    }
}

@Composable
private fun FootRow(text: String, action: String, onAction: () -> Unit, actionName: String? = null, enabled: Boolean = true) {
    Surface(
        Modifier.fillMaxWidth().padding(horizontal = PhoneSeriesTokens.footInset).padding(bottom = PhoneSeriesTokens.footGap),
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.surfaceVariant,
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Row(Modifier.heightIn(min = PhoneSeriesTokens.touch).padding(start = PhoneSeriesTokens.footInset), verticalAlignment = Alignment.CenterVertically) {
            Text(text, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium)
            TextButton(onAction, if (actionName == null) Modifier else Modifier.semantics { contentDescription = actionName }, enabled = enabled) { Text(action) }
        }
    }
}

internal fun phoneSeriesNoticeText(notice: PhoneSeriesNotice, kind: String?, strings: InkuStrings, texts: PhoneSeriesStrings): String = when (notice) {
    PhoneSeriesNotice.Nothing -> when (phoneSeriesKind(kind)) {
        "catalog_change" -> texts.noColors
        "tool_change" -> texts.noTouch
        else -> texts.nothing
    }
    PhoneSeriesNotice.AllDrawn -> texts.allDrawn
    PhoneSeriesNotice.Stopped -> strings.statusStopped
    is PhoneSeriesNotice.Failed -> notice.reason
}
