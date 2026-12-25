package app.inku.mobile.ui.phone

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.SecondarySmallButton
import app.inku.mobile.ui.WrapRow
import app.inku.mobile.ui.i18n.PhoneExamplesStrings
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneExamplesStrings
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PhoneExamplesTokens

/** 「例文」 of the settings: both languages' texts, kept only by 「保存」, which stays in sight below them. */
@Composable
internal fun PhoneExamplesPage(session: PhoneSession, screen: UiLanguage, modifier: Modifier) {
    val strings = phoneExamplesStrings(screen)
    val examples = session.examples
    val state by examples.state.collectAsState()
    var language by remember { mutableStateOf(screen) }
    LaunchedEffect(Unit) { examples.load() }

    Column(modifier) {
        Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()).padding(top = PhoneExamplesTokens.top, bottom = PhoneExamplesTokens.bottom),
            Arrangement.spacedBy(PhoneExamplesTokens.gap)) {
            Note(strings.settingsHint)
            PhoneExampleTabs(screen, language, { one ->
                strings.languageName(one).let { if (state.lists?.changed(one) == true) strings.unsavedTab(it) else it }
            }) { language = it }
            val lists = state.lists
            if (lists == null) PhoneExamplesMissing(state.loadFailed, strings, examples::load)
            else Texts(examples, lists, language, strings, enabled = !state.saving)
        }
        if (state.lists != null) SaveRow(examples, state, strings)
    }
}

@Composable
private fun Texts(examples: PhoneExamples, lists: PhoneExampleLists, language: UiLanguage, strings: PhoneExamplesStrings, enabled: Boolean) {
    val rows = lists.rows.getValue(language)
    val name = strings.languageName(language)
    var added by remember { mutableStateOf<Int?>(null) }
    Text(strings.count(name, rows.size, lists.rules.count), Modifier.semantics { heading() }, style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
    Note(strings.settingsNote)
    if (rows.isEmpty()) Text(strings.none, style = MaterialTheme.typography.bodyMedium)
    rows.forEachIndexed { index, row ->
        key(row.id) {
            val focus = remember { FocusRequester() }
            val problem = if (lists.tooLong(row)) strings.tooLong(lists.rules.length) else null
            Column {
                PhoneRefineField(row.text, strings.textLabel(index + 1), MaterialTheme.typography.bodyMedium, PhoneExamplesTokens.fieldHeight,
                    Modifier.focusRequester(focus).then(if (problem == null) Modifier else Modifier.semantics { error(problem) }
                        .border(PhoneExamplesTokens.line, MaterialTheme.colorScheme.error, RoundedCornerShape(PhoneExamplesTokens.corner))),
                    enabled = enabled) { examples.setText(language, row.id, it) }
                problem?.let {
                    Text(it, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    // The sideways arrows of the icon table, turned.
                    Arrow("nav-arrow-left", strings.up(index + 1), enabled && index > 0) { examples.move(language, row.id, -1) }
                    Arrow("nav-arrow-right", strings.down(index + 1), enabled && index < rows.lastIndex) { examples.move(language, row.id, 1) }
                    Spacer(Modifier.weight(1f))
                    TextButton({ examples.remove(language, row.id) }, Modifier.sizeIn(minHeight = PhoneExamplesTokens.touch)
                        .semantics { contentDescription = strings.remove(index + 1) }, enabled) { Text(strings.delete) }
                }
            }
            LaunchedEffect(Unit) {
                if (row.id == added) {
                    added = null
                    focus.requestFocus()
                }
            }
        }
    }
    WrapRow {
        SecondarySmallButton(strings.add, { added = examples.add(language) }, enabled && rows.size < lists.rules.count, Modifier.testTag("PhoneExamples:Add"))
        SecondarySmallButton(strings.putBack(name), { examples.putBack(language) }, enabled && !lists.isFirst(language), Modifier.testTag("PhoneExamples:PutBack"))
    }
}

@Composable
private fun Arrow(icon: String, name: String, enabled: Boolean, onClick: () -> Unit) =
    IconButton(onClick, Modifier.sizeIn(minWidth = PhoneExamplesTokens.touch, minHeight = PhoneExamplesTokens.touch).semantics { contentDescription = name }, enabled) {
        InkuIcon(icon, Modifier.size(PhoneExamplesTokens.icon).rotate(90f))
    }

/** Ten texts are taller than the page. */
@Composable
private fun SaveRow(examples: PhoneExamples, state: PhoneExamplesState, strings: PhoneExamplesStrings) {
    val dirty = state.lists?.dirty == true
    val notice = when {
        state.saveFailed -> strings.saveFailed
        dirty -> strings.unsaved
        state.justSaved -> strings.saved
        else -> null
    }
    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
    Column(Modifier.fillMaxWidth().padding(top = PhoneExamplesTokens.footTop, bottom = PhoneExamplesTokens.footBottom), Arrangement.spacedBy(PhoneExamplesTokens.rowGap)) {
        notice?.let {
            Text(it, Modifier.semantics { liveRegion = LiveRegionMode.Polite }.testTag("PhoneExamples:Notice"), style = MaterialTheme.typography.bodySmall,
                color = if (state.saveFailed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface)
        }
        WrapRow {
            PhoneMainButton(strings.save, examples::save, PhoneExamplesTokens.touch, PhoneExamplesTokens.saveSide, Modifier.testTag("PhoneExamples:Save"), state.canSave)
            TextButton(examples::discard, Modifier.sizeIn(minHeight = PhoneExamplesTokens.touch).testTag("PhoneExamples:Discard"), dirty && !state.saving) { Text(strings.discard) }
        }
    }
}

@Composable
private fun Note(text: String) = Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
