package app.inku.mobile.ui.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.export.shareWorkCardPng
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.PhoneHomeStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.phoneHomeStrings
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.theme.PhoneHomeTokens
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.launch

/** A library read at once shows no sign of waiting. */
private const val WAITING_SIGN_MILLIS = 400L

private sealed interface Shelf {
    /** Nothing has been read yet, which is not an empty library. */
    data object Loading : Shelf
    data object Failed : Shelf
    data class Ready(val starred: Boolean, val series: List<PhoneSeries>) : Shelf
}

/** The library: every series once, two a row with its words, and 「作る」 (Swift `PhoneHomeView`). */
@Composable
internal fun PhoneHomePage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val strings = phoneHomeStrings(state.uiLanguage)
    val starred by session.library.starredOnly.collectAsState()
    val grid = rememberLazyGridState()
    var attempt by remember { mutableIntStateOf(0) }
    val shelf by produceState<Shelf>(Shelf.Loading, starred, attempt) {
        session.library.series(starred).catch { value = Shelf.Failed }.collect { series ->
            val before = value as? Shelf.Ready
            // At the top the newest stays in sight; the grid would hold on to the series that led before it.
            if (before != null && (before.starred != starred || grid.atTop)) grid.requestScrollToItem(0)
            value = Shelf.Ready(starred, series)
        }
    }
    // Kept, so that the end of the library is still there when a page over it closes.
    var foot by rememberSaveable { mutableIntStateOf(0) }

    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout)).testTag("PhonePage:Home")) {
        Column(Modifier.fillMaxSize()) {
            TopBar(session, starred, strings)
            when (val now = shelf) {
                Shelf.Loading -> Waiting()
                Shelf.Failed -> Message(strings.unreadable, foot) { TextButton(onClick = { attempt++ }) { Text(strings.retry) } }
                is Shelf.Ready -> if (now.series.isEmpty()) Message(if (now.starred) strings.emptyStarred else strings.emptyLibrary, foot)
                    else Library(now.series, session, state, viewModel, strings, grid, foot)
            }
        }
        Foot(session, state, strings, Modifier.align(Alignment.BottomCenter).onSizeChanged { foot = it.height })
    }
}

private val LazyGridState.atTop: Boolean get() = firstVisibleItemIndex == 0 && firstVisibleItemScrollOffset == 0

@Composable
private fun TopBar(session: PhoneSession, starred: Boolean, strings: PhoneHomeStrings) {
    val words = LocalStrings.current
    val ink = MaterialTheme.colorScheme.onBackground
    Row(Modifier.fillMaxWidth().padding(horizontal = PhoneHomeTokens.barInset), verticalAlignment = Alignment.CenterVertically) {
        IconToggleButton(starred, onCheckedChange = { session.library.starredOnly.value = it },
            modifier = Modifier.semantics { contentDescription = strings.starredOnly }.testTag("PhoneHome:Starred")) {
            InkuIcon(if (starred) "btn-star-filled" else "btn-star", Modifier.size(PhoneHomeTokens.icon), tint = if (starred) PhoneHomeTokens.star else ink)
        }
        Spacer(Modifier.weight(1f))
        TextButton(onClick = { session.navigation.open(PhoneRoute.Saijiki) }, modifier = Modifier.sizeIn(minHeight = PhoneHomeTokens.touch)) {
            Text(words.saijiki, color = ink)
        }
        IconButton(onClick = { session.navigation.open(PhoneRoute.Settings()) }, modifier = Modifier.semantics { contentDescription = words.settings }) {
            InkuIcon("rail-settings", Modifier.size(PhoneHomeTokens.icon), tint = ink)
        }
    }
}

@Composable
private fun Waiting() {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(WAITING_SIGN_MILLIS)
        shown = true
    }
    if (shown) Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
}

@Composable
private fun Message(text: String, foot: Int, action: @Composable () -> Unit = {}) {
    val bottom = with(LocalDensity.current) { foot.toDp() }
    Column(
        Modifier.fillMaxSize().padding(bottom = bottom).padding(PhoneHomeTokens.messageInset),
        Arrangement.Center,
        Alignment.CenterHorizontally,
    ) {
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
        action()
    }
}

@Composable
private fun Library(
    series: List<PhoneSeries>,
    session: PhoneSession,
    state: InkuUiState,
    viewModel: InkuViewModel,
    strings: PhoneHomeStrings,
    grid: LazyGridState,
    foot: Int,
) {
    val context = LocalContext.current
    val words = LocalStrings.current
    val scope = rememberCoroutineScope()
    var sharing by remember { mutableStateOf(false) }
    val bottom = with(LocalDensity.current) { foot.toDp() } + PhoneHomeTokens.gridBottom

    fun share(workId: String) {
        if (sharing) return
        sharing = true
        scope.launch {
            try {
                session.repository.getHistoryById(workId)?.let { shareWorkCardPng(context, it, state.watermarkSettings) }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Throwable) {
                session.showMessage(messageFor(error, words, words.exportFailed("PNG")))
            } finally {
                sharing = false
            }
        }
    }

    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        modifier = Modifier.fillMaxSize().testTag("PhoneHome:Grid"),
        state = grid,
        contentPadding = PaddingValues(PhoneHomeTokens.gridInset, PhoneHomeTokens.gridTop, PhoneHomeTokens.gridInset, bottom),
        horizontalArrangement = Arrangement.spacedBy(PhoneHomeTokens.columnGap),
        verticalArrangement = Arrangement.spacedBy(PhoneHomeTokens.rowGap),
    ) {
        items(series, key = { it.key }) { one ->
            val work = one.representative
            PhoneHomeTile(one, strings, phoneHomeActions(work.starred, running = state.isRunning, sharing = sharing), onOpen = {
                session.drawing.opened(work.id)
                session.navigation.openWork(one.entry)
            }) { action ->
                when (action) {
                    PhoneHomeAction.Kind.Star, PhoneHomeAction.Kind.Unstar -> viewModel.toggleStar(work)
                    PhoneHomeAction.Kind.Refine -> session.navigation.open(PhoneRoute.Series(one.key, work.id))
                    PhoneHomeAction.Kind.Share -> share(work.id)
                    PhoneHomeAction.Kind.Trash -> session.scope.launch { session.library.trashSeries(one.key) }
                }
            }
        }
    }
}

@Composable
private fun Foot(session: PhoneSession, state: InkuUiState, strings: PhoneHomeStrings, modifier: Modifier) {
    val trashed by session.library.trashNotice.collectAsState()
    val paper = MaterialTheme.colorScheme.background
    Column(
        modifier.fillMaxWidth()
            .background(Brush.verticalGradient(0f to paper.copy(alpha = 0f), PhoneHomeTokens.FOOT_SOLID to paper))
            .padding(top = PhoneHomeTokens.footFade),
        Arrangement.spacedBy(PhoneHomeTokens.footGap),
        Alignment.CenterHorizontally,
    ) {
        trashed?.let { PhoneUndoTrashLine(session, it) }
        PhoneMainButton(strings.make, session::make, PhoneHomeTokens.makeHeight, PhoneHomeTokens.makeSide,
            Modifier.testTag("PhoneHome:Make"), enabled = !state.isRunning, lift = PhoneHomeTokens.makeLift)
        // Its own row even while empty, so the button keeps its distance from the edge.
        Box { PhoneBand(session) }
    }
}
