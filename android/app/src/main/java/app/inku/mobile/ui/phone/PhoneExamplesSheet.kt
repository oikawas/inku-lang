package app.inku.mobile.ui.phone

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.ChipButton
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SecondarySmallButton
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.WrapRow
import app.inku.mobile.ui.i18n.PhoneExamplesStrings
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneExamplesStrings
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PhoneExamplesTokens

/** The texts to start from. A press puts one in 「作る」, which this window goes back to however it closes. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneExamplesSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val strings = phoneExamplesStrings(state.uiLanguage)
    val examples by session.examples.state.collectAsState()
    var language by remember { mutableStateOf(state.uiLanguage) }
    /** The text that waits for the author to give up the writing. */
    var asked by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { session.examples.load() }

    ModalBottomSheet(onDismissRequest = session.navigation::closeExamples, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().testTag("PhoneSheet:Examples")) {
            Row(Modifier.fillMaxWidth().padding(start = PhoneExamplesTokens.inset), verticalAlignment = Alignment.CenterVertically) {
                Text(strings.title, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                TextButton(session.navigation::closeExamples, Modifier.sizeIn(minWidth = PhoneExamplesTokens.touch, minHeight = PhoneExamplesTokens.touch)
                    .semantics { contentDescription = strings.close }) { Text("×", style = MaterialTheme.typography.titleLarge) }
            }
            Column(Modifier.fillMaxWidth().padding(horizontal = PhoneExamplesTokens.inset), Arrangement.spacedBy(PhoneExamplesTokens.rowGap)) {
                Text(strings.pickerHint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                PhoneExampleTabs(state.uiLanguage, language, strings.languageName) { language = it }
            }
            // Another language starts at the head of its list.
            key(language) {
                Column(
                    Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState())
                        .padding(horizontal = PhoneExamplesTokens.inset, vertical = PhoneExamplesTokens.top),
                    Arrangement.spacedBy(PhoneExamplesTokens.rowGap),
                ) {
                    val texts = examples.lists?.saved?.get(language)
                    if (texts == null) PhoneExamplesMissing(examples.loadFailed, strings, session.examples::load)
                    else if (texts.isEmpty()) Text(strings.empty, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    else texts.forEach { text -> Example(text) { if (!session.chooseExample(text)) asked = text } }
                }
            }
            TextButton({ session.openSettings(SettingsPane.Examples, viewModel::setSettingsPane) }, Modifier.align(Alignment.End)
                .padding(horizontal = PhoneExamplesTokens.rowGap).padding(bottom = PhoneExamplesTokens.footBottom)
                .sizeIn(minHeight = PhoneExamplesTokens.touch).testTag("PhoneExamples:Edit")) { Text(strings.edit) }
        }
    }
    asked?.let { text ->
        AlertDialog(
            onDismissRequest = { asked = null },
            title = { Text(strings.replaceQuestion) },
            text = { Text(strings.replaceBody) },
            confirmButton = {
                TextButton({
                    asked = null
                    session.chooseExample(text, discard = true)
                }) { Text(strings.replaceConfirm, color = MaterialTheme.colorScheme.error) }
            },
            dismissButton = { TextButton({ asked = null }) { Text(strings.keepWriting) } },
        )
    }
}

@Composable
private fun Example(text: String, onClick: () -> Unit) {
    val shape = RoundedCornerShape(PhoneExamplesTokens.corner)
    Text(text, Modifier.fillMaxWidth().clip(shape).border(PhoneExamplesTokens.line, LocalInkuColors.current.cardHairline, shape)
        .clickable(role = Role.Button, onClick = onClick).heightIn(min = PhoneExamplesTokens.touch).padding(PhoneExamplesTokens.textInset),
        style = MaterialTheme.typography.bodyMedium)
}

/** The two languages, the screen's first. */
@Composable
internal fun PhoneExampleTabs(screen: UiLanguage, chosen: UiLanguage, name: (UiLanguage) -> String, onChoose: (UiLanguage) -> Unit) =
    WrapRow(Modifier.selectableGroup()) {
        phoneExampleLanguages(screen).forEach { language ->
            ChipButton(name(language), selected = language == chosen, modifier = Modifier.semantics {
                role = Role.Tab
                selected = language == chosen
            }.testTag("PhoneExamples:${language.code}"), onClick = { onChoose(language) })
        }
    }

/** In place of the texts while they are read, or when they cannot be. */
@Composable
internal fun PhoneExamplesMissing(failed: Boolean, strings: PhoneExamplesStrings, onLoad: () -> Unit) {
    Text(if (failed) strings.loadFailed else strings.loading, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        style = MaterialTheme.typography.bodyMedium, color = if (failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
    if (failed) SecondarySmallButton(strings.loadAgain, onLoad)
}
