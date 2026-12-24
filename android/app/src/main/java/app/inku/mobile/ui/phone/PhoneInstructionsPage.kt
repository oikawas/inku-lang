package app.inku.mobile.ui.phone

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import app.inku.mobile.data.DdlSource
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.InstructionLanguages
import app.inku.mobile.ui.DdlVocabularyToken
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.phoneReadingStrings
import app.inku.mobile.ui.isLightColor
import app.inku.mobile.ui.rememberDdlVocabularyTokens
import app.inku.mobile.ui.rememberSaijikiPreviewEntries
import app.inku.mobile.ui.theme.PhoneReadingTokens
import app.inku.mobile.ui.theme.PillInkOnDark
import app.inku.mobile.ui.theme.PillInkOnLight
import app.inku.mobile.ui.theme.SaijikiGroupMoss
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

private const val ARRIVAL_MILLIS = 900L
private const val ARRIVAL_FADE_MILLIS = 600

private sealed interface Reading {
    data object Loading : Reading
    data object Gone : Reading
    data object Trashed : Reading
    data object Empty : Reading
    data object Failed : Reading
    data class Ready(val rows: List<PhoneInstructionRow>) : Reading
}

/** A work's instructions to read: the titles large, the numbers faint, and each coloured word opens its explanation. */
@Composable
internal fun PhoneInstructionsPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Instructions) {
    val strings = phoneReadingStrings(state.uiLanguage)
    val tokens = rememberDdlVocabularyTokens(state.uiLanguage)
    val plugins by rememberPhonePluginWords(session)
    val previews by rememberSaijikiPreviewEntries()
    val trashedWorks by session.library.trashed.collectAsState()
    val trashed = trashedWorks.any { it.id == route.workId }
    var word by remember { mutableStateOf<PhoneOpenWord?>(null) }

    val reading by produceState<Reading>(Reading.Loading, route.workId, trashed, state.uiLanguage) {
        try {
            val work = session.repository.getHistoryById(route.workId)
            val ddl = work?.normalizedDdl
            value = when {
                work == null -> Reading.Gone
                work.trashed -> Reading.Trashed
                ddl == null || !DdlSource.hasBody(ddl) -> Reading.Empty
                else -> {
                    val words = tokens.map { it.word }
                    val rows = withContext(Dispatchers.Default) { readPhoneInstructions(ddl, words) }
                    if (rows.isEmpty()) Reading.Empty else {
                        value = Reading.Ready(rows)
                        // The plugin words take the work's own packages, which are read after the page is up.
                        val calls = pluginCalls(session, work, ddl, state.uiLanguage.code)
                        if (calls.isEmpty()) value
                        else Reading.Ready(withContext(Dispatchers.Default) { readPhoneInstructions(ddl, words, calls) })
                    }
                }
            }
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            if (value !is Reading.Ready) value = Reading.Failed
        }
    }

    Column(Modifier.fillMaxSize().safeDrawingPadding().testTag("PhonePage:Instructions")) {
        PhoneReadingBar(strings.instructions, onBack = { session.navigation.close(route) }) {
            TextButton(
                onClick = { session.navigation.open(PhoneRoute.Saijiki) },
                modifier = Modifier.semantics { contentDescription = strings.openSaijiki },
            ) { Text(LocalStrings.current.saijiki) }
        }
        when (val now = reading) {
            Reading.Loading -> Unit
            is Reading.Ready -> InstructionRows(now.rows, route.section, tokens, plugins.map { it.qualifiedName }.toSet(), Modifier.weight(1f)) { ink, surface ->
                word = when (ink) {
                    is PhoneInk.Saijiki -> PhoneOpenWord.Saijiki(tokens[ink.token])
                    is PhoneInk.Place -> ink.token?.let { PhoneOpenWord.Saijiki(tokens[it]) }
                    is PhoneInk.Plugin -> plugins.firstOrNull { it.qualifiedName == ink.qualifiedName }
                        ?.let { PhoneOpenWord.Plugin(it, english = '｛' !in surface) }
                    PhoneInk.Unknown -> null
                }
            }
            Reading.Gone -> Notice(strings.workGone, strings.library, session.navigation::home)
            Reading.Trashed -> Notice(strings.workTrashed, strings.library, session.navigation::home)
            Reading.Empty -> Notice(strings.noInstructions, strings.library, session.navigation::home)
            Reading.Failed -> Notice(strings.unreadable, strings.library, session.navigation::home)
        }
    }
    word?.let { PhoneWordWindow(it, previews) { word = null } }
}

private suspend fun pluginCalls(session: PhoneSession, work: HistoryItemEntity, ddl: String, uiLanguage: String): List<PhonePluginCall> {
    if ('{' !in ddl && '｛' !in ddl) return emptyList()
    return withContext(Dispatchers.Default) {
        val language = InstructionLanguages.ofDdl(ddl, work.normalizedDdl, work.instructionLangResolved, uiLanguage)
        phonePluginCalls(session.repository.pluginEditorAnalysis(ddl, language, null, work.id, emptyList()), ddl)
    }
}

@Composable
private fun Notice(text: String, action: String, onAction: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(PhoneReadingTokens.pageInset),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(PhoneReadingTokens.titleGap, Alignment.CenterVertically),
    ) {
        Text(text, style = phoneBodyStyle(), textAlign = TextAlign.Center)
        TextButton(onClick = onAction) { Text(action) }
    }
}

@Composable
private fun InstructionRows(
    rows: List<PhoneInstructionRow>,
    section: String?,
    tokens: List<DdlVocabularyToken>,
    plugins: Set<String>,
    modifier: Modifier,
    onOpen: (PhoneInk, String) -> Unit,
) {
    // The list starts at the title itself. Back from a page over this one, it stays where it was read.
    val target = remember { phoneSectionRow(rows, section) }
    val list = rememberLazyListState(initialFirstVisibleItemIndex = target ?: 0)
    var arriving by rememberSaveable { mutableStateOf(target != null) }
    LaunchedEffect(Unit) {
        delay(ARRIVAL_MILLIS)
        arriving = false
    }
    val asked = target?.let { rows.getOrNull(it)?.section }
    val shade = MaterialTheme.colorScheme.onBackground
    val wash by animateColorAsState(
        shade.copy(alpha = if (arriving) PhoneReadingTokens.ARRIVAL_ALPHA else 0f),
        tween(ARRIVAL_FADE_MILLIS),
        label = "arrival",
    )
    LazyColumn(
        state = list,
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(top = PhoneReadingTokens.pageTop, bottom = PhoneReadingTokens.pageBottom),
    ) {
        items(rows, key = { it.id }, contentType = { it.isTitle }) { row ->
            val place = Modifier.fillMaxWidth()
                .then(if (asked != null && row.section == asked) Modifier.background(wash) else Modifier)
                .padding(horizontal = PhoneReadingTokens.pageInset)
                .padding(top = if (row.startsSection) PhoneReadingTokens.sectionGap else 0.dp)
            if (row.isTitle) {
                Text(
                    row.text,
                    modifier = place.padding(bottom = PhoneReadingTokens.titleGap).semantics { heading() },
                    style = phoneReadingStyle(PhoneReadingTokens.title, PhoneReadingTokens.titleLine)
                        .copy(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold),
                )
            } else {
                Sentence(row, tokens, plugins, place.padding(bottom = PhoneReadingTokens.sentenceGap), onOpen)
            }
        }
    }
}

@Composable
private fun Sentence(
    row: PhoneInstructionRow,
    tokens: List<DdlVocabularyToken>,
    plugins: Set<String>,
    modifier: Modifier,
    onOpen: (PhoneInk, String) -> Unit,
) {
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    val pluginColor = MaterialTheme.colorScheme.primaryContainer
    val open by rememberUpdatedState(onOpen)
    val colors = remember(row, tokens, pluginColor) {
        row.marks.map { mark ->
            when (val ink = mark.ink) {
                is PhoneInk.Saijiki -> tokens[ink.token].color
                is PhoneInk.Place -> SaijikiGroupMoss
                is PhoneInk.Plugin -> pluginColor
                PhoneInk.Unknown -> null
            }
        }
    }
    val text = remember(row, colors, plugins, muted) {
        AnnotatedString.Builder(row.text).apply {
            phoneNumberRanges(row).forEach { addStyle(SpanStyle(color = muted), it.first, it.last + 1) }
            row.marks.forEachIndexed { index, mark ->
                val color = colors[index]
                val style = if (color == null) SpanStyle(color = muted, textDecoration = TextDecoration.Underline)
                else SpanStyle(color = if (isLightColor(color)) PillInkOnLight else PillInkOnDark)
                val opens = when (val ink = mark.ink) {
                    is PhoneInk.Saijiki -> true
                    is PhoneInk.Place -> ink.token != null
                    is PhoneInk.Plugin -> ink.qualifiedName in plugins
                    PhoneInk.Unknown -> false
                }
                val start = mark.range.first
                val end = mark.range.last + 1
                if (!opens) addStyle(style, start, end)
                else addLink(
                    LinkAnnotation.Clickable(
                        tag = "word",
                        styles = TextLinkStyles(style, focusedStyle = style.copy(textDecoration = TextDecoration.Underline)),
                    ) { open(mark.ink, row.text.substring(start, end)) },
                    start, end,
                )
            }
        }.toAnnotatedString()
    }
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    Text(
        text,
        modifier = modifier.drawBehind {
            val result = layout ?: return@drawBehind
            row.marks.forEachIndexed { index, mark -> colors[index]?.let { wordGround(result, mark.range, it) } }
        },
        style = phoneBodyStyle(),
        onTextLayout = { layout = it },
    )
}

/** A word's colour behind its letters only: a span's background would fill the wide lines and join them. */
private fun DrawScope.wordGround(layout: TextLayoutResult, range: IntRange, color: Color) {
    if (range.last >= layout.layoutInput.text.length) return
    val size = layout.layoutInput.style.fontSize.toPx()
    val inset = PhoneReadingTokens.wordInset.toPx()
    for (line in layout.getLineForOffset(range.first)..layout.getLineForOffset(range.last)) {
        val from = maxOf(range.first, layout.getLineStart(line))
        val to = minOf(range.last, layout.getLineEnd(line, visibleEnd = true) - 1)
        if (to < from) continue
        val left = layout.getBoundingBox(from).left - inset
        val right = layout.getBoundingBox(to).right + inset
        val baseline = layout.getLineBaseline(line)
        drawRoundRect(
            color,
            topLeft = Offset(left, baseline - size * PhoneReadingTokens.WORD_ABOVE),
            size = Size(right - left, size * (PhoneReadingTokens.WORD_ABOVE + PhoneReadingTokens.WORD_BELOW)),
            cornerRadius = CornerRadius(PhoneReadingTokens.wordCorner.toPx()),
        )
    }
}
