package app.inku.mobile.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.OutputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.LocalUiTextScale
import app.inku.mobile.ui.theme.PillInkOnDark
import app.inku.mobile.ui.theme.PillInkOnLight
import app.inku.mobile.ui.theme.TypeScale
import androidx.compose.ui.text.style.TextDecoration
import kotlinx.coroutines.launch
import kotlinx.coroutines.yield

internal data class PluginEditorCall(val start: Int, val end: Int, val text: String, val status: String, val suggestion: String?, val candidates: List<String>)

/** Retain only the last committed display for this work. Read-only surfaces and
 * the editor share this path. No synchronous JNI is needed before a frame. */
@Composable
internal fun rememberDdlPresentation(
    source: String, analysis: app.inku.mobile.pipeline.PlacementEditor?, context: Any?,
    ja: Boolean, composing: Boolean = false,
): DdlPresentation? {
    val table = LocalCompositionRangeTable.current
    var previous by remember(context, table, ja) { mutableStateOf<DdlPresentation?>(null) }
    val next = remember(source, analysis, previous, composing) {
        val retained = previous?.mapped(source)
        val current = analysis?.takeIf { it.source == source }
        when {
            composing && retained != null -> retained
            current != null -> DdlPresentation(source,
                ddlNamedRanges(source, table, allQuotes = true, analysis = current), current.tags(ja))
            else -> retained
        }
    }
    androidx.compose.runtime.SideEffect { previous = next }
    return next
}

/** One native text field: raw text, IME and selections remain in TextFieldState. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun DdlRangeEditor(
    state: TextFieldState,
    focused: Boolean,
    onFocusChanged: (Boolean) -> Unit,
    tokens: List<DdlVocabularyToken>,
    modifier: Modifier = Modifier,
    readOnly: Boolean = false,
    onWordTap: () -> Unit = {},
    presentation: DdlPresentation,
    onBadge: (Int) -> Unit = {},
    selectedPlacement: app.inku.mobile.pipeline.PlacementMark? = null,
    pluginCalls: List<PluginEditorCall> = emptyList(),
) {
    val table = LocalCompositionRangeTable.current
    val focusRequester = remember { FocusRequester() }
    val bringIntoView = remember { BringIntoViewRequester() }
    val scope = rememberCoroutineScope()
    val scroll = rememberScrollState()
    var getLayout by remember { mutableStateOf<(() -> TextLayoutResult?)?>(null) }
    val snapshot = DdlEditorSnapshot(state.text.toString(), state.selection, state.composition, focused, !readOnly)
    val projection = remember(snapshot, table, presentation) { presentation.project(snapshot, table) }
    val badgeTap by rememberUpdatedState(onBadge)
    val currentProjection by rememberUpdatedState(projection)
    val currentPresentation by rememberUpdatedState(presentation)
    val currentPluginCalls by rememberUpdatedState(pluginCalls)
    val currentFocused by rememberUpdatedState(focused)
    val wordTap by rememberUpdatedState(onWordTap)
    val placeColor = app.inku.mobile.ui.theme.SaijikiGroupMoss
    val placeInk = if (isLightColor(placeColor)) PillInkOnLight else PillInkOnDark
    val normal = MaterialTheme.colorScheme.onSurface
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    val tagColor = MaterialTheme.colorScheme.primaryContainer
    val tagInk = MaterialTheme.colorScheme.onPrimaryContainer
    val output = remember(state, table, selectedPlacement, tokens, placeColor, placeInk, muted, tagColor, tagInk) {
        OutputTransformation {
            val displayed = currentPresentation.project(DdlEditorSnapshot(
                state.text.toString(), state.selection, state.composition, currentFocused,
            ), table)
            displayed.applyTo(this)
            val text = asCharSequence().toString()
            ddlTitleLineSpans(text).forEach { span ->
                addStyle(SpanStyle(fontWeight = FontWeight.Bold), span.first, span.last + 1)
            }
            ddlKeywordSpans(text, tokens.map { it.word }, projected = true).forEach { (index, start, end) ->
                if (displayed.labels.any { it.range.quoted && it.start < end && start < it.end }) return@forEach
                val color = tokens[index].color
                addStyle(SpanStyle(
                    background = color,
                    color = if (isLightColor(color)) PillInkOnLight else PillInkOnDark,
                ), start, end)
            }
            currentPluginCalls.forEach { call ->
                val start = displayed.displayOffset(call.start)
                val end = displayed.displayOffset(call.end)
                if (start >= 0 && end > start && end <= text.length) addStyle(
                    if (call.status == "resolved") SpanStyle(background = tagColor, color = tagInk)
                    else SpanStyle(color = muted, textDecoration = TextDecoration.Underline), start, end)
            }
            displayed.labels.forEach { label ->
                if (!label.range.quoted) addStyle(SpanStyle(background = placeColor, color = placeInk), label.start, label.end)
                val start = displayed.displayOffset(label.range.end - label.range.numbers.length)
                val end = displayed.displayOffset(label.range.end)
                if (end > start) {
                    addStyle(SpanStyle(color = muted), start, end)
                }
            }
            selectedPlacement?.let { mark ->
                val start = displayed.displayOffset(mark.start)
                val end = displayed.displayOffset(mark.end)
                if (start in 0 until end && end <= text.length)
                    addStyle(SpanStyle(textDecoration = TextDecoration.Underline, fontWeight = FontWeight.Bold), start, end)
            }
            displayed.tags.forEach { tag ->
                val start = displayed.displayOffset(tag.offset)
                addStyle(SpanStyle(background = tagColor, color = tagInk), start, start + tag.text.length)
            }
        }
    }

    // Observe before BasicTextField moves the caret. Leave the gesture to the field
    // so its drag, long press and double tap selections still work.
    val taps = Modifier.pointerInput(state) {
        var previousUp: PointerInputChange? = null
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val doubleTap = previousUp?.let {
                down.uptimeMillis - it.uptimeMillis <= viewConfiguration.doubleTapTimeoutMillis &&
                    (down.position - it.position).getDistance() <= viewConfiguration.touchSlop * 2
            } == true
            previousUp = null
            if (state.composition != null) return@awaitEachGesture
            val view = currentProjection
            val point = down.position + Offset(0f, scroll.value.toFloat())
            val offset = getLayout?.invoke()?.ddlCharacterAt(point)
            val badge = view.tags.firstOrNull { tag ->
                val start = view.displayOffset(tag.offset)
                offset != null && offset in start until start + tag.text.length
            }?.markIndex
            val range = view.labels.firstOrNull { offset != null && offset in it.start until it.end }?.range
            val wasOpen = currentFocused && range?.contains(state.selection) == true
            var change: PointerInputChange
            do {
                change = awaitPointerEvent(PointerEventPass.Initial).changes.singleOrNull() ?: return@awaitEachGesture
                if (change.id != down.id || (change.position - down.position).getDistance() > viewConfiguration.touchSlop ||
                    change.uptimeMillis - down.uptimeMillis >= viewConfiguration.longPressTimeoutMillis) return@awaitEachGesture
            } while (change.pressed)
            if (!doubleTap) previousUp = change
            scope.launch {
                // Let the field finish handling this up event before placing the caret.
                yield()
                if (state.composition != null || state.text.toString() != view.source) return@launch
                if (doubleTap) {
                    // A word selected across a folded suffix can include the hidden
                    // coordinates and the next particle when mapped back to raw text.
                    if (range != null && !wasOpen && range.foldable && !range.quoted) {
                        val selected = range.selectedWord(view.source, state.selection)
                        if (selected != state.selection) state.edit { selection = selected }
                    }
                    return@launch
                }
                if (!state.selection.collapsed) return@launch
                if (badge != null) badgeTap(badge)
                else if (range != null) {
                    focusRequester.requestFocus()
                    state.edit { selection = range.tapSelection(wasOpen) }
                } else if (currentProjection.labels.none { it.range.contains(state.selection) }) wordTap()
            }
        }
    }
    Box(modifier
        .bringIntoViewRequester(bringIntoView)
        .background(LocalInkuColors.current.inputWellSurface, RoundedCornerShape(Dimens.radiusCard))
        .border(Dimens.hairline, MaterialTheme.colorScheme.outline, RoundedCornerShape(Dimens.radiusCard))
        .padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs)) {
        BasicTextField(
            state = state,
            readOnly = readOnly,
            modifier = Modifier.fillMaxSize().testTag("ddl-range-input").focusRequester(focusRequester).then(taps)
                .onFocusChanged {
                    onFocusChanged(it.isFocused)
                    if (it.isFocused) scope.launchImeBringIntoViewGuard(bringIntoView)
                }
                .drawWithContent {
                    drawContent()
                    val layout = getLayout?.invoke() ?: return@drawWithContent
                    projection.labels.filter { it.dotted }.forEach { label ->
                        if (label.end > layout.layoutInput.text.length) return@forEach
                        var start = label.start
                        while (start < label.end) {
                            val line = layout.getLineForOffset(start)
                            val end = minOf(label.end, layout.getLineEnd(line, visibleEnd = true))
                            if (end <= start) break
                            val first = layout.getBoundingBox(start)
                            val last = layout.getBoundingBox(end - 1)
                            val y = first.bottom - scroll.value
                            drawLine(if (label.range.quoted) normal else placeInk, Offset(first.left, y), Offset(last.right, y),
                                strokeWidth = Dimens.hairline.toPx(), cap = StrokeCap.Round,
                                pathEffect = PathEffect.dashPathEffect(floatArrayOf(1f, 5f)))
                            start = end
                        }
                    }
                },
            textStyle = MaterialTheme.typography.bodySmall.copy(
                color = MaterialTheme.colorScheme.onSurface,
                fontSize = TypeScale.editorBody * LocalUiTextScale.current,
                lineHeight = TypeScale.editorLineHeight * LocalUiTextScale.current,
            ),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            outputTransformation = output,
            onTextLayout = { getLayout = it },
            lineLimits = TextFieldLineLimits.MultiLine(minHeightInLines = 1),
            scrollState = scroll,
        )
    }
}
