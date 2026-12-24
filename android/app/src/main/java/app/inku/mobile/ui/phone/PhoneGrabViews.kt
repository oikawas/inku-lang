package app.inku.mobile.ui.phone

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import app.inku.mobile.pipeline.GrabBox
import app.inku.mobile.pipeline.GrabUnit
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.PhoneGrabStrings
import app.inku.mobile.ui.i18n.phoneGrabStrings
import app.inku.mobile.ui.theme.PhoneGrabTokens
import app.inku.mobile.ui.theme.PhoneWorkTokens
import kotlinx.coroutines.launch

internal val PHONE_GRAB_PLACES = listOf("golden_ul", "golden_ur", "golden_ll", "golden_lr", "third_top", "third_left", "third_right", "third_bottom", "center")

internal fun phoneGrabText(message: PhoneGrab.Message, texts: PhoneGrabStrings): String = when (message) {
    PhoneGrab.Message.CannotPlace -> texts.cannotPlace
    PhoneGrab.Message.AlreadyThere -> texts.alreadyThere
    PhoneGrab.Message.Busy -> texts.busy
    is PhoneGrab.Message.Failed -> message.reason
}

internal fun phoneGrabText(refusal: PhoneGrab.Refusal, texts: PhoneGrabStrings): String = when (refusal) {
    PhoneGrab.Refusal.NothingHere -> texts.nothingHere
    PhoneGrab.Refusal.Fitted -> texts.fitted
    PhoneGrab.Refusal.Unrecorded -> texts.unrecorded
}

/**
 * The picture in three parts over the saved one, where [PhonePicture] shows it;
 * until they are drawn, only the frame of what is held. A step of the finger
 * changes the place of the middle layer and nothing else.
 */
@Composable
internal fun PhoneGrabLayers(grab: PhoneGrab, zoom: PhoneZoom) {
    val picture = grab.picture
    val held = grab.held ?: return
    val accent = MaterialTheme.colorScheme.primary
    val shown by animateFloatAsState(if (picture != null) 1f else 0f, tween(FADE_MILLIS), label = "PhoneGrabLayers")
    val returned = grab.returned
    val back = remember(returned) { Animatable(if (returned == null) 0f else 1f) }
    LaunchedEffect(back) { back.animateTo(0f, tween(FADE_MILLIS)) }
    fun moved(rest: PhoneGrabMove?, drawnAt: PhoneGrabMove = PhoneGrabMove()) = Modifier.fillMaxSize().graphicsLayer {
        val move = (rest ?: grab.move) - drawnAt
        val way = if (rest == null && returned != null) back.value else 0f
        translationX = ((move.dx + way * (returned?.way?.dx ?: 0.0)) * size.width).toFloat()
        translationY = ((move.dy + way * (returned?.way?.dy ?: 0.0)) * size.height).toFloat()
    }
    BoxWithConstraints(Modifier.fillMaxSize().clipToBounds().clearAndSetSemantics {}, contentAlignment = Alignment.Center) {
        val width = minOf(maxWidth, maxHeight * grab.ratio)
        val paper = Modifier.size(width, width / grab.ratio)
            .graphicsLayer(scaleX = zoom.scale, scaleY = zoom.scale, translationX = zoom.x, translationY = zoom.y, clip = true)
        if (picture != null) Box(Modifier.fillMaxSize().graphicsLayer { alpha = shown }.background(PhoneWorkTokens.page), Alignment.Center) {
            Box(paper) {
                picture.below?.let { Part(it) }
                Box(moved(picture.rest, picture.drawnAt)) {
                    if (grab.canHold && picture.rest == null) picture.glow?.let {
                        Part(it.rim, PhoneGrabTokens.rim)
                        Part(it.color, accent)
                    }
                    Part(picture.held)
                }
                picture.above?.let { Part(it) }
            }
        }
        if (picture == null || picture.rest != null) Box(paper) { HeldFrame(held.piece.box, zoom.scale, accent, moved(null)) }
    }
}

@Composable
private fun Part(image: ImageBitmap, tint: Color? = null) =
    Image(image, null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds, colorFilter = tint?.let { ColorFilter.tint(it) })

@Composable
private fun HeldFrame(box: GrabBox, scale: Float, color: Color, modifier: Modifier) = Canvas(modifier) {
    val stroke = PhoneGrabTokens.frameStroke.toPx() / scale
    val from = Offset((box.left * size.width).toFloat(), (box.top * size.height).toFloat())
    val extent = Size(maxOf(stroke, ((box.right - box.left) * size.width).toFloat()), maxOf(stroke, ((box.bottom - box.top) * size.height).toFloat()))
    val corner = CornerRadius(PhoneGrabTokens.frameCorner.toPx() / scale)
    drawRoundRect(color, from, extent, corner, Stroke(PhoneGrabTokens.frameHalo.toPx() / scale), PhoneGrabTokens.HALO_ALPHA)
    drawRoundRect(color, from, extent, corner, Stroke(stroke))
}

/** Why a long press took nothing, at the picture's foot for a moment. */
@Composable
internal fun BoxScope.PhoneGrabRefusal(grab: PhoneGrab) {
    val texts = phoneGrabStrings(LocalUiLanguage.current)
    Crossfade(grab.refusal, Modifier.align(Alignment.BottomCenter), tween(FADE_MILLIS), label = "PhoneGrabRefusal") { refusal ->
        if (refusal != null) Text(phoneGrabText(refusal, texts), Modifier.padding(PhoneGrabTokens.refusalInset)
            .background(PhoneGrabTokens.refusalGround, RoundedCornerShape(PhoneGrabTokens.refusalCorner))
            .padding(horizontal = PhoneGrabTokens.refusalSide, vertical = PhoneGrabTokens.refusalVertical),
            color = PhoneWorkTokens.ink, textAlign = TextAlign.Center, style = phoneCaptionStyle())
    }
}

/** Under the picture while its things are moved: what moves together, and to keep the picture or not. */
@Composable
internal fun PhoneGrabBand(grab: PhoneGrab, canWrite: Boolean) {
    val texts = phoneGrabStrings(LocalUiLanguage.current)
    val saving = grab.phase != PhoneGrab.Phase.Placed
    Column(
        Modifier.fillMaxWidth().padding(horizontal = PhoneGrabTokens.bandInset, vertical = PhoneGrabTokens.bandVertical).testTag("PhoneGrabBand"),
        Arrangement.spacedBy(PhoneGrabTokens.bandGap),
        Alignment.CenterHorizontally,
    ) {
        if (grab.showsScope) Row(
            Modifier.fillMaxWidth().background(PhoneGrabTokens.scopeGround, CircleShape).padding(PhoneGrabTokens.scopeInset).selectableGroup(),
            Arrangement.spacedBy(PhoneGrabTokens.scopeGap),
        ) {
            Scope(grab, texts.withOverlaps, together = true)
            Scope(grab, texts.onlyThis, together = false)
        }
        grab.message?.let {
            Text(phoneGrabText(it, texts), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, textAlign = TextAlign.Center, style = phoneCaptionStyle())
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(PhoneGrabTokens.buttonGap)) {
            Capsule(Modifier.alpha(if (saving) PhoneGrabTokens.DISABLED else 1f).clip(CircleShape).background(PhoneGrabTokens.cancel)
                .clickable(enabled = !saving, role = Role.Button, onClick = grab::back)) { PhoneOneLine(texts.cancel, phoneBodyStyle()) }
            val ready = canWrite && grab.canKeep
            CompositionLocalProvider(LocalContentColor provides PhoneGrabTokens.keepInk) {
                Capsule(Modifier.alpha(if (saving || ready) 1f else PhoneGrabTokens.DISABLED).clip(CircleShape).background(PhoneGrabTokens.keep)
                    .clickable(enabled = ready, role = Role.Button) { grab.keep() }) {
                    // Still there while it is saved: it is the button's name.
                    Box(Modifier.alpha(if (saving) 0f else 1f)) { PhoneOneLine(texts.keep, phoneBodyStyle()) }
                    if (saving) CircularProgressIndicator(Modifier.size(PhoneGrabTokens.spinner), PhoneGrabTokens.keepInk, PhoneGrabTokens.spinnerStroke)
                }
            }
        }
    }
}

@Composable
private fun RowScope.Scope(grab: PhoneGrab, name: String, together: Boolean) {
    val selected = grab.held?.together == together
    Capsule(Modifier.clip(CircleShape).background(if (selected) PhoneGrabTokens.scopeChosen else Color.Transparent)
        .selectable(selected, enabled = grab.canChange, role = Role.RadioButton) { grab.setTogether(together) }) { PhoneOneLine(name, phoneBodyStyle()) }
}

@Composable
private fun RowScope.Capsule(modifier: Modifier, content: @Composable BoxScope.() -> Unit) =
    Box(Modifier.weight(1f).then(modifier).heightIn(min = PhoneGrabTokens.button).padding(horizontal = PhoneGrabTokens.buttonSide), Alignment.Center, content = content)

/** TalkBack's way: a thing by its name, then one of the nine places. The band takes over once it is there. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneGrabList(grab: PhoneGrab, workId: String, onClose: () -> Unit) {
    val language = LocalUiLanguage.current
    val texts = phoneGrabStrings(language)
    val close = LocalStrings.current.close
    val scope = rememberCoroutineScope()
    val units by produceState<List<GrabUnit>?>(null, workId) { value = grab.things(workId) }
    var chosen by remember { mutableStateOf<GrabUnit?>(null) }
    var moving by remember { mutableStateOf(false) }
    val names = remember(language) { PhoneCompositionNames(NativePipelineBridge.compositionNames(), if (language.isEnglish) "en" else "ja") }
    ModalBottomSheet(onDismissRequest = onClose) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = PhoneGrabTokens.listInset)
            .padding(bottom = PhoneGrabTokens.listBottom).testTag("PhoneSheet:Grab")) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(chosen?.name ?: texts.moveThing, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                TextButton(onClose, Modifier.sizeIn(minWidth = PhoneGrabTokens.row, minHeight = PhoneGrabTokens.row)
                    .semantics { contentDescription = close }) { Text("×", style = MaterialTheme.typography.titleLarge) }
            }
            val unit = chosen
            val found = units
            when {
                unit != null -> {
                    grab.message?.let { Text(phoneGrabText(it, texts), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = phoneCaptionStyle()) }
                    PHONE_GRAB_PLACES.forEach { place ->
                        ListRow(names.place(place) ?: place, enabled = !moving) {
                            moving = true
                            scope.launch {
                                if (grab.place(unit, place)) onClose()
                                moving = false
                            }
                        }
                    }
                }
                found == null -> CircularProgressIndicator()
                found.isEmpty() -> Text(texts.nothingToMove, style = phoneBodyStyle())
                else -> found.forEach { ListRow(it.name) { chosen = it } }
            }
        }
    }
}

private val GrabUnit.name: String get() = title ?: text

@Composable
private fun ListRow(name: String, enabled: Boolean = true, onClick: () -> Unit) =
    Box(Modifier.fillMaxWidth().clickable(enabled = enabled, role = Role.Button, onClick = onClick).heightIn(min = PhoneGrabTokens.row), Alignment.CenterStart) {
        Text(name, style = MaterialTheme.typography.bodyMedium)
    }

private const val FADE_MILLIS = 200
