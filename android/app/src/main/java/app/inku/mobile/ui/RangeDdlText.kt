package app.inku.mobile.ui

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.PillInkOnDark
import app.inku.mobile.ui.theme.PillInkOnLight

internal val LocalCompositionRangeTable = staticCompositionLocalOf { CompositionRangeTable.Empty }
internal val LocalDdlRangePreview = staticCompositionLocalOf<(DdlRangePreview?) -> Unit> { {} }

/** The nearest caret can be on either side of the glyph under the finger. */
internal fun TextLayoutResult.ddlCharacterAt(point: Offset): Int? {
    val caret = getOffsetForPosition(point)
    return (caret downTo caret - 1).firstOrNull { index ->
        index in layoutInput.text.indices && getBoundingBox(index).contains(point)
    }
}

/** A display projection; the copy/export/full editor keep using [source]. */
@Composable
internal fun RangeDdlText(
    source: String,
    modifier: Modifier = Modifier,
    style: TextStyle = MaterialTheme.typography.bodySmall,
    placement: app.inku.mobile.pipeline.PlacementEditor? = null,
    workKey: String? = null,
    failed: Boolean = false,
    onRecord: (String?) -> Unit = {},
    onEditSource: ((String) -> Unit)? = null,
    onOpenEditor: (() -> Unit)? = null,
    enabled: Boolean = true,
    editState: MutableState<DdlRangeEdit?> = remember(workKey) { mutableStateOf(null) },
    onTextTap: () -> Unit = {},
    preview: @Composable ((DdlRangeBounds?) -> Unit)? = null,
) {
    val table = LocalCompositionRangeTable.current
    val showPreview = LocalDdlRangePreview.current
    val strings = LocalStrings.current
    val tokens = rememberDdlVocabularyTokens(LocalUiLanguage.current)
    val placeColor = app.inku.mobile.ui.theme.SaijikiGroupMoss
    val placeInk = if (isLightColor(placeColor)) PillInkOnLight else PillInkOnDark
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    var edit by editState
    var hoveredBounds by remember { mutableStateOf<DdlRangeBounds?>(null) }
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    LaunchedEffect(source) {
        if (edit?.source != source) edit = null
        hoveredBounds = null
    }
    var standalone by remember(source) { mutableStateOf<app.inku.mobile.pipeline.PlacementEditor?>(null) }
    var readFinished by remember(source) { mutableStateOf(false) }
    LaunchedEffect(source, onEditSource == null) {
        if (onEditSource == null && placement == null) {
            standalone = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { locations(source) }
            readFinished = true
        }
    }
    val presentation = rememberDdlPresentation(source, placement ?: standalone,
        if (onEditSource == null) source else workKey, strings.code == "ja")
    if (presentation == null && !readFinished && !failed && source.isNotBlank() &&
        (onEditSource == null || app.inku.mobile.data.DdlSource.hasBody(source))) {
        Column(modifier) { androidx.compose.material3.LinearProgressIndicator() }
        return
    }
    val display = remember(source, table, edit?.range?.start, presentation) {
        displayDdlRanges(source, table, edit?.range?.start, presentation?.ranges.orEmpty())
    }
    val highlights = remember(display, tokens) {
        ddlKeywordSpans(display.text, tokens.map { it.word }, projected = true).filterNot { word ->
            display.spans.any { it.range.quoted && it.start < word.end && word.start < it.nameEnd }
        }
    }
    val normal = MaterialTheme.colorScheme.onSurface
    val text = remember(display, tokens, placeInk, muted, normal) {
        val highlighted = DdlKeywordHighlightTransformation(tokens, highlights).filter(AnnotatedString(display.text)).text
        AnnotatedString.Builder(highlighted).apply {
            display.spans.forEach { span ->
                if (span.range.quoted) addStyle(SpanStyle(color = normal), span.start, span.nameEnd)
                else addStyle(SpanStyle(background = placeColor, color = placeInk), span.start, span.nameEnd)
                if (!span.folded) addStyle(SpanStyle(color = muted), span.nameEnd, span.end)
            }
        }.toAnnotatedString()
    }
    fun at(offset: Int) = display.spans.firstOrNull { offset in it.start until it.end }
    fun show(bounds: DdlRangeBounds?, draft: String = source) {
        showPreview(bounds?.let { DdlRangePreview(draft, it) })
    }
    var pending by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(placement, pending) {
        val current = edit ?: return@LaunchedEffect
        if (pending != source || placement?.source != source || onEditSource == null) return@LaunchedEffect
        var record: String? = null
        val next = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) {
            current.update(current.numbers, table, placement) { record = it }
        }
        if (edit != current) return@LaunchedEffect
        pending = null
        edit = next
        record?.let(onRecord)
        if (next.source != source) onEditSource(next.source)
        show(next.lastValidBounds, next.source)
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        Text(
            text = text,
            style = style,
            modifier = Modifier.fillMaxWidth()
                .pointerInput(display, enabled, editState) {
                    if (!enabled) return@pointerInput
                    fun tap(position: Offset) {
                        onTextTap()
                        val offset = layout?.ddlCharacterAt(position)
                        val span = offset?.let { at(it) }
                        if (span == null && edit == null) {
                            onOpenEditor?.invoke()
                        } else {
                            val next = if (offset == null) null else span?.tap(source, edit, offset)
                            if (next != edit) {
                                pending = null
                                hoveredBounds = null
                                edit = next
                                show(next?.lastValidBounds)
                            }
                        }
                    }
                    // Two quick taps on different words still select the second phrase.
                    var firstPress: Offset? = null
                    detectTapGestures(
                        onPress = { if (firstPress == null) firstPress = it },
                        onLongPress = { firstPress = null },
                        onDoubleTap = { position ->
                            val first = firstPress
                            firstPress = null
                            if (first != null && (position - first).getDistance() > viewConfiguration.touchSlop * 2) tap(position)
                        },
                        onTap = {
                            firstPress = null
                            tap(it)
                        },
                    )
                }
                .pointerInput(display) {
                    awaitPointerEventScope {
                        while (true) {
                            val event = awaitPointerEvent()
                            when (event.type) {
                                PointerEventType.Enter, PointerEventType.Move -> {
                                    hoveredBounds = event.changes.firstOrNull()?.position?.let { layout?.ddlCharacterAt(it) }
                                        ?.let { at(it)?.range?.bounds }
                                    show(hoveredBounds ?: edit?.lastValidBounds)
                                }
                                PointerEventType.Exit -> {
                                    hoveredBounds = null
                                    show(edit?.lastValidBounds)
                                }
                            }
                        }
                    }
                }
                .drawBehind {
                    val result = layout ?: return@drawBehind
                    drawDdlKeywordHighlights(result, display.text, tokens, display.spans.filter { it.range.quoted }, highlights)
                    display.spans.forEach { span ->
                        var start = span.start
                        while (start < span.nameEnd) {
                            val line = result.getLineForOffset(start)
                            val end = minOf(span.nameEnd, result.getLineEnd(line))
                            if (end <= start) break
                            val first = result.getBoundingBox(start)
                            val last = result.getBoundingBox(end - 1)
                            if (!span.range.quoted) drawRect(placeColor, Offset(first.left, first.top), Size(last.right - first.left, first.bottom - first.top))
                            if (span.folded || edit?.range?.start == span.range.start) drawLine(
                                if (span.range.quoted) normal else placeInk, Offset(first.left, first.bottom), Offset(last.right, last.bottom),
                                strokeWidth = Dimens.hairline.toPx(), cap = StrokeCap.Round,
                                pathEffect = PathEffect.dashPathEffect(floatArrayOf(1f, 5f)),
                            )
                            start = end
                        }
                    }
                },
            onTextLayout = { layout = it },
        )
        presentation?.placements?.forEach { tag ->
            TextButton(onClick = { onOpenEditor?.invoke() }, enabled = enabled) {
                Text(tag.label + tag.text)
            }
        }
        if (edit != null || hoveredBounds != null) preview?.invoke(hoveredBounds ?: edit?.lastValidBounds)
        edit?.let { current ->
            if (onEditSource != null && current.range.kind == "range") {
                OutlinedTextField(
                    value = current.numbers,
                    onValueChange = { value ->
                        val typed = current.typedSource(value)
                        if (typed == source) return@OutlinedTextField
                        pending = typed
                        edit = current.copy(numbers = value, source = typed, valid = true)
                        onEditSource(typed)
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text(strings.rangeNumbers) },
                    textStyle = style.copy(color = muted),
                    isError = !current.valid,
                    supportingText = { Text(if (current.valid) strings.rangeEditNote else strings.rangeInvalid) },
                    enabled = enabled,
                    singleLine = true,
                )
            }
            TextButton(onClick = {
                pending = null
                edit = null
                show(null)
            }) { Text(strings.rangeClose) }
        }
    }
}
