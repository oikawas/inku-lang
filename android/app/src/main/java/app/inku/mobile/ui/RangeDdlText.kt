package app.inku.mobile.ui

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.minimumInteractiveComponentSize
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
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

/** The nearest caret can be on either side of the glyph under the finger. */
internal fun TextLayoutResult.ddlCharacterAt(point: Offset): Int? {
    val caret = getOffsetForPosition(point)
    return (caret downTo caret - 1).firstOrNull { index ->
        index in layoutInput.text.indices && getBoundingBox(index).contains(point)
    }
}

/** Read-only phrases in the proposal and its original. */
@Composable
internal fun RangeDdlText(
    source: String,
    modifier: Modifier = Modifier,
    style: TextStyle = MaterialTheme.typography.bodySmall,
    editState: MutableState<DdlRangeEdit?> = remember { mutableStateOf(null) },
    onTextTap: () -> Unit = {},
) {
    val table = LocalCompositionRangeTable.current
    val strings = LocalStrings.current
    val tokens = rememberDdlVocabularyTokens(LocalUiLanguage.current)
    val placeColor = app.inku.mobile.ui.theme.SaijikiGroupMoss
    val placeInk = if (isLightColor(placeColor)) PillInkOnLight else PillInkOnDark
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    var edit by editState
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    LaunchedEffect(source) {
        if (edit?.source != source) edit = null
    }
    var standalone by remember(source) { mutableStateOf<app.inku.mobile.pipeline.PlacementEditor?>(null) }
    var readFinished by remember(source) { mutableStateOf(false) }
    LaunchedEffect(source) {
        standalone = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { locations(source) }
        readFinished = true
    }
    val presentation = rememberDdlPresentation(source, standalone, source, strings.code == "ja")
    if (presentation == null && !readFinished && source.isNotBlank()) {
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
    Column(modifier, verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        Text(
            text = text,
            style = style,
            modifier = Modifier.fillMaxWidth()
                .pointerInput(display, editState) {
                    detectTapGestures(onLongPress = {}, onTap = { position ->
                        onTextTap()
                        val offset = layout?.ddlCharacterAt(position)
                        edit = offset?.let { at(it)?.tap(source, edit, it) }
                    })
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
            Box(
                modifier = Modifier.minimumInteractiveComponentSize()
                    .defaultMinSize(ButtonDefaults.MinWidth, ButtonDefaults.MinHeight)
                    .padding(ButtonDefaults.TextButtonContentPadding),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    tag.label + tag.text,
                    color = MaterialTheme.colorScheme.primary,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        if (edit != null) TextButton(onClick = { edit = null }) { Text(strings.rangeClose) }
    }
}
