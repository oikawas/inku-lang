package app.inku.mobile.ui.phone

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import android.os.SystemClock
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.core.content.ContextCompat
import app.inku.mobile.InkuApplication
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.ui.ArtworkBitmapCache
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.MascotWidget
import app.inku.mobile.ui.SwatchStrip
import app.inku.mobile.ui.currentWork
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.theme.PhoneDrawingTokens
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** The drawing under way: words, phrases, instructions, picture. When it is drawn, its work opens. */
@Composable
internal fun PhoneDrawingPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val drawing by session.drawing.state.collectAsState()
    val review by session.review.state.collectAsState()
    val moving = state.drawMotionEnabled
    val close = { session.navigation.close(PhoneRoute.Drawing) }
    var frames by remember { mutableStateOf<Deferred<List<PhoneAssemblyFrame>>?>(null) }
    var frame by remember { mutableStateOf<PhoneAssemblyFrame?>(null) }
    var whole by remember { mutableStateOf<Bitmap?>(null) }

    // Stopped, answered or opened elsewhere: there is nothing of it left to watch.
    val over = !drawing.running && drawing.completion == null && drawing.failure == null && review == null
    LaunchedEffect(over) { if (over) close() }

    // The frames are made while the picture is still being saved.
    val request = drawing.material?.assemblyRequest
    DisposableEffect(request, moving) {
        val made = if (moving && request != null) PhoneAssembly.begin(request, PhoneAssembly.PIXELS) else null
        frames = made
        onDispose { made?.cancel() }
    }
    val completion = drawing.completion.takeIf { !drawing.running }
    LaunchedEffect(completion?.workId) {
        val done = completion ?: return@LaunchedEffect
        val left = PhoneAssembly.FINISHED_LIMIT_MILLIS - (SystemClock.elapsedRealtime() - done.savedAt)
        val shown = PhoneAssembly.ready(frames, left)
        for (next in shown) {
            frame = next
            delay(PhoneAssembly.interval(shown.size))
        }
        if (shown.isEmpty() && moving) {
            whole = savedPicture(session, done.workId)
            delay(APPEAR_MILLIS)
        }
        session.openWork(done.workId)
    }
    // Left for another app while the picture was put together: the band offers it on the way back.
    LaunchedEffect(completion != null) {
        if (completion == null) return@LaunchedEffect
        (session.application as? InkuApplication)?.activityForeground?.filter { !it }?.first() ?: return@LaunchedEffect
        close()
    }

    val photo by produceState<Bitmap?>(null, drawing.photo) {
        value = drawing.photo?.image?.jpeg?.let { bytes ->
            withContext(Dispatchers.Default) { runCatching { BitmapFactory.decodeByteArray(bytes, 0, bytes.size) }.getOrNull() }
        }
    }
    val story = remember(drawing) { PhoneStory.of(drawing) }
    val scene = if (frame != null || completion != null) PhoneScene.Picture else drawing.stage
    val aspect = CanvasAspects.ratioFor(drawing.canvasAspect).toFloat()

    BoxWithConstraints(Modifier.fillMaxSize().background(PhoneDrawingTokens.page).safeDrawingPadding().testTag("PhonePage:Drawing")) {
        val landscape = maxWidth > maxHeight
        val side = minOf(maxWidth, if (landscape) maxHeight - PhoneDrawingTokens.header else maxHeight * PICTURE_SHARE)
        val picture: @Composable (Modifier) -> Unit = { modifier ->
            PhoneStorySceneView(story, scene, modifier, photo, moving) {
                val shown = frame?.image ?: whole
                if (shown != null) {
                    val image = remember(shown) { shown.asImageBitmap() }
                    Image(image, contentDescription = null, modifier = Modifier.width(side * minOf(1f, aspect)).height(side / maxOf(1f, aspect)))
                }
            }
        }
        val account: @Composable (Modifier) -> Unit = { modifier ->
            Column(modifier) {
                PhoneStorySteps(story, scene)
                // Only a catalog the model chose for this drawing is news.
                val chosen = drawing.material?.catalogId?.takeIf {
                    drawing.progress?.finished.orEmpty().any { it.action in CATALOG_STAGES }
                }?.let(ColorCatalogs::find)
                AnimatedVisibility(chosen != null) {
                    Column(
                        Modifier.padding(horizontal = PhoneDrawingTokens.inset, vertical = PhoneDrawingTokens.gap),
                        verticalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.gap),
                    ) {
                        Text(chosen?.name.orEmpty(), style = MaterialTheme.typography.bodySmall, maxLines = 1)
                        SwatchStrip(chosen?.swatches.orEmpty())
                    }
                }
                Account(session, state, drawing, frame, moving, review != null, Modifier.weight(1f))
            }
        }
        Column(Modifier.fillMaxSize()) {
            Header(drawing, close, session.drawing::stop)
            if (landscape) Row(horizontalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.sideGap)) {
                picture(Modifier.size(side))
                account(Modifier.weight(1f).fillMaxHeight())
            } else {
                picture(Modifier.fillMaxWidth().height(side))
                account(Modifier.weight(1f).fillMaxWidth())
            }
        }
    }
}

private suspend fun savedPicture(session: PhoneSession, workId: String): Bitmap? = withTimeoutOrNull(PhoneAssembly.FINISHED_LIMIT_MILLIS) {
    runCatching {
        withContext(Dispatchers.IO) { session.repository.getHistoryById(workId) }?.let { work ->
            ArtworkBitmapCache.frames(work.displaySvg, IntSize(PhoneAssembly.PIXELS, PhoneAssembly.PIXELS), 0).first().bitmap
        }
    }.getOrNull()
}

@Composable
private fun Header(drawing: PhoneDrawingState, onClose: () -> Unit, onStop: () -> Unit) {
    val strings = LocalStrings.current
    Row(Modifier.fillMaxWidth().height(PhoneDrawingTokens.header).padding(horizontal = PhoneDrawingTokens.headerInset),
        verticalAlignment = Alignment.CenterVertically) {
        TextButton(onClick = onClose, modifier = Modifier.semantics { contentDescription = strings.back }) {
            Text("‹", color = PhoneDrawingTokens.ink, style = MaterialTheme.typography.titleLarge)
        }
        Spacer(Modifier.weight(1f))
        if (drawing.running) TextButton(onClick = onStop, enabled = !drawing.stopping) {
            Text(if (drawing.stopping) phoneDrawingStrings(LocalUiLanguage.current).stopping else strings.stop,
                color = PhoneDrawingTokens.ink)
        }
    }
}

/** What was read and written, with the stage under way at its foot. It follows the newest row until a hand moves it. */
@Composable
private fun Account(session: PhoneSession, state: InkuUiState, drawing: PhoneDrawingState, frame: PhoneAssemblyFrame?, moving: Boolean, needsReview: Boolean, modifier: Modifier) {
    val strings = LocalStrings.current
    val texts = phoneDrawingStrings(state.uiLanguage)
    val names = remember(state.uiLanguage) { PhoneCompositionNames(NativePipelineBridge.compositionNames(), state.uiLanguage.code) }
    val rows = remember(drawing, strings, names) { phoneDrawingRows(drawing, strings, texts, names) }
    val instructions = phoneHighlightedLines(drawing.material?.instructions.orEmpty())
    val list = rememberLazyListState()
    val dragged by list.interactionSource.collectIsDraggedAsState()
    var held by remember { mutableStateOf(false) }
    var shown by remember { mutableIntStateOf(1) }
    val whole = !moving || !drawing.running
    val visible = if (whole) rows.size else shown.coerceIn(1, rows.size)

    LaunchedEffect(rows.size, whole) {
        while (!whole && shown < rows.size) {
            delay(if (rows.size - shown > 5) 100 else 400)
            shown++
        }
    }
    LaunchedEffect(dragged) {
        if (dragged) held = true
        else if (held) {
            delay(HELD_MILLIS)
            held = false
        }
    }
    LaunchedEffect(visible, held, drawing.failure, needsReview) { if (!held && frame == null) list.scrollToItem(visible) }
    LaunchedEffect(frame) {
        val line = frame?.lines?.firstOrNull()?.first ?: return@LaunchedEffect
        val index = rows.indexOfFirst { it.line == line }
        if (index >= 0) list.animateScrollToItem(index, -list.layoutInfo.viewportSize.height / 2)
    }

    LazyColumn(modifier.fillMaxWidth().padding(horizontal = PhoneDrawingTokens.inset), list,
        verticalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.rowGap)) {
        items(rows.take(visible), key = { it.id }) { row ->
            val line = row.line
            when {
                line != null -> Text(instructions.getOrNull(line - 1)?.takeIf { it.text == row.text } ?: AnnotatedString(row.text),
                    Modifier.alpha(if (frame == null || frame.lines.any { line in it }) 1f else OTHER_LINES),
                    color = PhoneDrawingTokens.ink, fontSize = PhoneDrawingTokens.rowText.scaled())
                row.provisional -> Text(row.text, Modifier.padding(start = PhoneDrawingTokens.detailIndent),
                    color = PhoneDrawingTokens.passed, fontSize = PhoneDrawingTokens.rowText.scaled())
                row.seconds != null -> Row(horizontalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.gap)) {
                    Clock(row.seconds)
                    Text(row.text, Modifier.alignByBaseline(), color = PhoneDrawingTokens.ink, fontSize = PhoneDrawingTokens.rowTitle.scaled(), fontWeight = FontWeight.SemiBold)
                }
                else -> Detail(row.text, texts.moreText)
            }
        }
        item(key = "now") {
            when {
                drawing.running -> CurrentStage(session, state, drawing, visible >= rows.size)
                drawing.failure != null -> Column {
                    Text(drawing.failure, color = PhoneDrawingTokens.ink, fontSize = PhoneDrawingTokens.rowTitle.scaled())
                    TextButton(onClick = session.drawing::retry) {
                        Text(if (drawing.photo != null) texts.drawPhotoAgain else texts.retry, color = PhoneDrawingTokens.ink)
                    }
                }
                needsReview && drawing.completion == null -> Column {
                    Text(texts.needsReview, color = PhoneDrawingTokens.ink, fontSize = PhoneDrawingTokens.rowTitle.scaled())
                    TextButton(onClick = { session.navigation.openSheet(PhoneSheet.Review) }) { Text(texts.open, color = PhoneDrawingTokens.ink) }
                }
            }
        }
    }
}

@Composable
private fun RowScope.Clock(seconds: Int) = Text(clock(seconds), Modifier.alignByBaseline(),
    color = PhoneDrawingTokens.passed, fontSize = PhoneDrawingTokens.clockText.scaled(), style = MaterialTheme.typography.labelSmall)

private fun clock(seconds: Int) = "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}"

/** Three lines of a long answer; a press shows the rest. */
@Composable
private fun Detail(text: String, more: String) {
    var open by remember(text) { mutableStateOf(false) }
    Box(Modifier.fillMaxWidth().heightIn(min = PhoneDrawingTokens.touch).clickable(onClickLabel = more) { open = !open }
        .padding(start = PhoneDrawingTokens.detailIndent), contentAlignment = Alignment.CenterStart) {
        Text(text, color = PhoneDrawingTokens.ink, fontSize = PhoneDrawingTokens.rowText.scaled(),
            maxLines = if (open) Int.MAX_VALUE else 3, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun CurrentStage(session: PhoneSession, state: InkuUiState, drawing: PhoneDrawingState, showMascot: Boolean) {
    val strings = LocalStrings.current
    val texts = phoneDrawingStrings(state.uiLanguage)
    val attempt by session.runner.attempt.collectAsState()
    val seconds by produceState(0, drawing.startedAt) {
        while (true) {
            value = ((SystemClock.elapsedRealtime() - (drawing.startedAt ?: SystemClock.elapsedRealtime())) / 1_000).toInt()
            delay(1_000)
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.gap)) {
        if (showMascot) MascotWidget(state.mascotKind, Modifier.size(PhoneDrawingTokens.mascot))
        Column {
            val now = attempt?.takeIf { it.executionId == drawing.executionId }
            val stage = if (drawing.readingPhoto) texts.readingPhoto else currentWork(drawing.progress?.current, strings.drawing, now, strings)
            Text(if (now != null && now.attempt > 1) texts.nthTry(stage, now.attempt) else stage,
                color = PhoneDrawingTokens.ink, fontSize = PhoneDrawingTokens.rowTitle.scaled())
            Row { Clock(seconds) }
        }
    }
}

/**
 * Whether the app may say that a drawing is ready. Asked once ever, after the
 * first picture was shown, so that the question has a reason.
 */
@Composable
internal fun PhoneNotificationQuestion(session: PhoneSession, route: PhoneRoute?) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
    val drawing by session.drawing.state.collectAsState()
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    val seen = route == PhoneRoute.Work && drawing.savedWorkId != null && drawing.completion == null
    LaunchedEffect(seen) {
        if (!seen || ContextCompat.checkSelfPermission(session.application, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return@LaunchedEffect
        val asked = withContext(Dispatchers.IO) {
            (session.repository.getSetting(ASKED_KEY) != null).also { if (!it) session.repository.saveSetting(ASKED_KEY, "{\"asked\":true}") }
        }
        if (!asked) launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
}

private const val ASKED_KEY = "phone_notification_asked"
private const val PICTURE_SHARE = 0.55f
private const val APPEAR_MILLIS = 180L
private const val HELD_MILLIS = 3_000L
private const val OTHER_LINES = 0.36f
private val CATALOG_STAGES = setOf("select_description_catalog", "select_image_catalog")
