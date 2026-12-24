package app.inku.mobile.ui.phone

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.PhoneWorkStrings
import app.inku.mobile.ui.i18n.phoneWorkStrings
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.theme.PhoneWorkTokens
import app.inku.mobile.ui.trimDescription
import app.inku.mobile.ui.viewer.workViewerCanvasRatio
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Reading, starring and sharing a saved work do not wait for a drawing; the rest does (Swift `PhoneViewingPermissions`). */
internal data class PhoneWorkPermissions(val running: Boolean, val trashed: Boolean = false, val sharing: Boolean = false) {
    val canStar: Boolean get() = !trashed
    val canShare: Boolean get() = !trashed && !sharing
    val canWrite: Boolean get() = !running && !trashed
}

/** The work on view (`pages.order`): the picture, the words it came from, and the ways on from it. */
@Composable
internal fun PhoneWorkPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, pages: PhoneNavigationState) {
    val entry = pages.order?.current
    val works by viewModel.historyItems.collectAsState()
    // Every work is listed, not only the one its series shows, so the star is this work's own.
    val item = remember(works, entry) { works.firstOrNull { it.id == entry?.workId } }
    val read by rememberPhoneViewedWork(session, entry?.workId)
    val viewed = read?.takeIf { it.id == entry?.workId }
    val share = rememberPhoneShare(session)
    val allowed = PhoneWorkPermissions(state.isRunning, sharing = share.sharing)
    val texts = phoneWorkStrings(state.uiLanguage)
    val navigation = session.navigation
    var zoom by remember(entry?.workId) { mutableStateOf(PhoneZoom()) }
    val scroll = rememberSaveable(entry?.workId, saver = ScrollState.Saver) { ScrollState(0) }

    PhoneAllowsLandscape()
    PhoneBlackPage {
        BoxWithConstraints(Modifier.fillMaxSize().background(PhoneWorkTokens.page).safeDrawingPadding().testTag("PhonePage:Work")) {
            val work = viewed?.work
            if (pages.cover == PhoneCover.Replay && viewed != null && work != null) {
                PhoneReplay(session, viewed, work, state.drawMotionEnabled) { navigation.closeCover() }
                return@BoxWithConstraints
            }
            val landscape = maxWidth > maxHeight
            val alone = landscape || pages.cover == PhoneCover.Picture
            val ratio = viewed?.takeIf { it.work != null }?.ratio ?: item?.let { workViewerCanvasRatio(it.canvasAspect) } ?: 1f
            val pictureHeight = phonePictureHeight(maxWidth.value, maxHeight.value, ratio).dp
            Column(Modifier.fillMaxSize()) {
                if (!alone) TopBar(texts, item, allowed, hasPicture = !work?.displaySvg.isNullOrEmpty(),
                    onBack = { navigation.back() },
                    onReplay = { navigation.openCover(PhoneCover.Replay) },
                    onExhibit = { entry?.let { navigation.open(PhoneRoute.Exhibit(it.workId)) } },
                    onStar = { item?.let(viewModel::toggleStar) })
                WorkPicture(viewed, zoom, { zoom = it }, texts, alone,
                    if (alone) Modifier.weight(1f).fillMaxWidth()
                    else Modifier.fillMaxWidth().height(pictureHeight),
                    // Lying wide, the picture is alone whatever is pressed.
                    onTap = if (landscape) null else ({ if (alone) navigation.closeCover() else navigation.openCover(PhoneCover.Picture) }),
                    onSwipe = { swipe ->
                        when (swipe) {
                            PhoneWorkSwipe.Back -> navigation.close(PhoneRoute.Work)
                            is PhoneWorkSwipe.Move -> navigation.moveKeepingPicture(swipe.delta)
                        }
                    })
                if (!alone) {
                    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll)
                        .padding(horizontal = PhoneWorkTokens.wordsInset, vertical = PhoneWorkTokens.wordsTop),
                        Arrangement.spacedBy(PhoneWorkTokens.noticeGap)) {
                        val strings = LocalStrings.current
                        viewed?.notices.orEmpty().mapNotNull(strings::pipelineRenderNotice).forEach {
                            Text(it, color = MaterialTheme.colorScheme.error, style = phoneCaptionStyle())
                        }
                        Words(session, state, item) { section -> item?.let { navigation.open(PhoneRoute.Instructions(it.id, section)) } }
                    }
                    PhoneBand(session)
                    Row(Modifier.fillMaxWidth().padding(horizontal = PhoneWorkTokens.actionsInset).padding(bottom = PhoneWorkTokens.actionsBottom)) {
                        Action(texts.instructions, "label-ddl", enabled = !item?.normalizedDdl.isNullOrBlank()) {
                            item?.let { navigation.open(PhoneRoute.Instructions(it.id)) }
                        }
                        Action(texts.refine, "btn-refine", enabled = allowed.canWrite && entry != null) {
                            entry?.let { navigation.open(PhoneRoute.Series(it.series, it.workId)) }
                        }
                        Action(texts.share, "btn-share", enabled = allowed.canShare && entry != null) { entry?.let { share.share(it.workId) } }
                    }
                }
            }
        }
    }
}

/** The next work is shown as the last one was: with its words, or the picture alone. */
internal fun PhoneNavigation.moveKeepingPicture(delta: Int) {
    val alone = state.value.cover == PhoneCover.Picture
    move(delta)
    if (alone) openCover(PhoneCover.Picture)
}

@Composable
private fun TopBar(
    texts: PhoneWorkStrings,
    item: HistoryListItem?,
    allowed: PhoneWorkPermissions,
    hasPicture: Boolean,
    onBack: () -> Unit,
    onReplay: () -> Unit,
    onExhibit: () -> Unit,
    onStar: () -> Unit,
) = Row(Modifier.fillMaxWidth().padding(horizontal = PhoneWorkTokens.barInset), verticalAlignment = Alignment.CenterVertically) {
    val strings = LocalStrings.current
    val icon = Modifier.size(PhoneWorkTokens.icon)
    IconButton(onBack, Modifier.size(PhoneWorkTokens.touch).semantics { contentDescription = strings.back }) { InkuIcon("nav-chevron-left", icon) }
    Spacer(Modifier.weight(1f))
    IconButton(onReplay, Modifier.size(PhoneWorkTokens.touch).semantics { contentDescription = texts.replay }, enabled = hasPicture) { PlayMark(icon) }
    IconButton(onExhibit, Modifier.size(PhoneWorkTokens.touch).semantics {
        contentDescription = texts.exhibit
        // A running drawing keeps the music from being made.
        if (!allowed.canWrite) stateDescription = strings.tooltipCanvasListenDrawing
    }, enabled = allowed.canWrite && hasPicture) { InkuIcon("btn-exhibit", icon) }
    IconToggleButton(item?.starred == true, { onStar() }, Modifier.size(PhoneWorkTokens.touch).semantics { contentDescription = texts.star },
        enabled = allowed.canStar && item != null, colors = IconButtonDefaults.iconToggleButtonColors(checkedContentColor = PhoneWorkTokens.star)) {
        InkuIcon(if (item?.starred == true) "btn-star-filled" else "btn-star", icon)
    }
}

/** ▶ without words. The letter itself may come out as a coloured emoji. */
@Composable
private fun PlayMark(modifier: Modifier) {
    val ink = LocalContentColor.current
    Canvas(modifier) {
        val mark = Path().apply {
            moveTo(size.width * 0.26f, size.height * 0.16f)
            lineTo(size.width * 0.84f, size.height * 0.5f)
            lineTo(size.width * 0.26f, size.height * 0.84f)
            close()
        }
        drawPath(mark, ink, style = Stroke(PhoneWorkTokens.playStroke.toPx(), join = StrokeJoin.Round))
    }
}

/** The picture and its gestures. A long press is left alone: moving the things of a picture will use it. */
@Composable
private fun WorkPicture(
    viewed: PhoneViewedWork?,
    zoom: PhoneZoom,
    onZoom: (PhoneZoom) -> Unit,
    texts: PhoneWorkStrings,
    alone: Boolean,
    modifier: Modifier,
    onTap: (() -> Unit)?,
    onSwipe: (PhoneWorkSwipe) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    val now by rememberUpdatedState(zoom)
    val setZoom by rememberUpdatedState(onZoom)
    val tap by rememberUpdatedState(onTap)
    val swipe by rememberUpdatedState(onSwipe)
    val gestures = Modifier.pointerInput(viewed?.id) {
        var settling: Job? = null
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            settling?.cancel()
            // Kept here too: two events can come between two compositions.
            var held = now
            var way = Offset.Zero
            var wandered = false
            var pinched = false
            var taken: Boolean
            var upAt: Long
            do {
                val event = awaitPointerEvent()
                taken = event.changes.any { it.isConsumed }
                upAt = event.changes.maxOf { it.uptimeMillis }
                val pan = event.calculatePan()
                if (event.changes.count { it.pressed } > 1) {
                    pinched = true
                    held = held.pinched(event.calculateZoom())
                } else if (!pinched) way += pan
                if (way.getDistance() > viewConfiguration.touchSlop) wandered = true
                if (wandered || pinched) {
                    held = held.moved(pan.x, pan.y)
                    setZoom(held)
                    event.changes.forEach { if (it.positionChanged()) it.consume() }
                }
            } while (event.changes.any { it.pressed })
            when {
                // The system took the finger, for its own back gesture.
                taken -> Unit
                pinched -> Unit
                wandered -> with(density) { PhoneWorkSwipe.of(way.x.toDp().value, way.y.toDp().value, held.scale) }?.let(swipe)
                upAt - down.uptimeMillis < viewConfiguration.longPressTimeoutMillis -> tap?.invoke()
            }
            if (held.scale < 1f) settling = scope.launch { animate(0f, 1f, animationSpec = tween(FIT_MILLIS)) { part, _ -> setZoom(held.towardsFit(part)) } }
        }
    }
    PhonePicture(viewed, modifier.then(gestures).semantics(mergeDescendants = true) {
        contentDescription = texts.work
        onTap?.let { press ->
            role = Role.Button
            onClick(if (alone) texts.showWords else texts.pictureOnly) { press(); true }
        }
        customActions = listOf(
            CustomAccessibilityAction(texts.nextWork) { onSwipe(PhoneWorkSwipe.Move(1)); true },
            CustomAccessibilityAction(texts.previousWork) { onSwipe(PhoneWorkSwipe.Move(-1)); true },
        )
    }, zoom)
}

private class PhoneWords(val id: String, val text: String, val isWords: Boolean, val phrases: List<PhonePhrase>)

/** The words of the work, with a line under those a section of the instructions came from; pressing them opens it. */
@Composable
private fun Words(session: PhoneSession, state: InkuUiState, item: HistoryListItem?, onSection: (String) -> Unit) {
    val open by rememberUpdatedState(onSection)
    val read by produceState<PhoneWords?>(null, item?.id, item?.normalizedDdl, state.uiLanguage) {
        val work = item ?: return@produceState
        try {
            // A neighbour the library has not read yet: whether it came from a photo.
            session.library.entryOf(work.id)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            android.util.Log.w("InkuPhone", "the photo mark could not be read", error)
        }
        value = withContext(Dispatchers.Default) {
            val title = session.library.titleOf(work)
            val text = if (title.isWords) trimDescription(title.text) else title.text
            val ddl = work.normalizedDdl.orEmpty()
            val phrases = if (!title.isWords || ddl.isBlank()) emptyList() else runCatching { phoneSections(text, ddl).phrases }.getOrDefault(emptyList())
            PhoneWords(work.id, text, title.isWords, phrases)
        }
    }
    val words = read?.takeIf { it.id == item?.id } ?: return
    val text = remember(words) { phoneLinkedWords(words.text, words.phrases) { open(it) } }
    if (words.isWords) Text(text, style = phoneReadingStyle(PhoneWorkTokens.words, PhoneWorkTokens.wordsLine).copy(fontFamily = FontFamily.Serif))
    else Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = phoneBodyStyle())
}

internal fun phoneLinkedWords(text: String, phrases: List<PhonePhrase>, onSection: (String) -> Unit): AnnotatedString =
    AnnotatedString.Builder(text).apply {
        val line = TextLinkStyles(SpanStyle(textDecoration = TextDecoration.Underline))
        phrases.forEach { phrase ->
            addLink(LinkAnnotation.Clickable(phrase.section, line) { onSection(phrase.section) }, phrase.range.first, phrase.range.last + 1)
        }
    }.toAnnotatedString()

@Composable
private fun RowScope.Action(name: String, icon: String, enabled: Boolean, onClick: () -> Unit) = Column(
    Modifier.weight(1f).alpha(if (enabled) 1f else DISABLED).clickable(enabled = enabled, role = Role.Button, onClick = onClick)
        .heightIn(min = PhoneWorkTokens.actionHeight),
    Arrangement.spacedBy(PhoneWorkTokens.actionGap, Alignment.CenterVertically),
    Alignment.CenterHorizontally,
) {
    InkuIcon(icon, Modifier.size(PhoneWorkTokens.icon))
    PhoneOneLine(name, phoneCaptionStyle())
}

/** A button's name on one line; large letters get smaller until it fits. */
@Composable
internal fun PhoneOneLine(text: String, style: TextStyle) = BasicText(text, style = style.copy(color = LocalContentColor.current), maxLines = 1,
    autoSize = TextAutoSize.StepBased(PhoneWorkTokens.smallestLabel, style.fontSize))

private const val FIT_MILLIS = 200
private const val DISABLED = 0.38f
