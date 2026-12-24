package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.DdlVocabularyPill
import app.inku.mobile.ui.DdlVocabularyToken
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SaijikiCategoryHeading
import app.inku.mobile.ui.SaijikiGroup
import app.inku.mobile.ui.WrapRow
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.rememberSaijikiPreviewEntries
import app.inku.mobile.ui.saijikiGroupBundles
import app.inku.mobile.ui.saijikiGroupColor
import app.inku.mobile.ui.saijikiGroups
import app.inku.mobile.ui.theme.PhoneReadingTokens

/** Every word of the saijiki, large, by category; a press explains it. */
@Composable
internal fun PhoneSaijikiPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val english = state.uiLanguage.isEnglish
    val groups = remember(state.uiLanguage) {
        saijikiGroupBundles(saijikiGroups(state.uiLanguage), state.uiLanguage).flatMap { it.groups }.filter { it.words.isNotEmpty() }
    }
    val plugins by rememberPhonePluginWords(session)
    val previews by rememberSaijikiPreviewEntries()
    var word by remember { mutableStateOf<PhoneOpenWord?>(null) }

    Column(Modifier.fillMaxSize().safeDrawingPadding().testTag("PhonePage:Saijiki")) {
        PhoneReadingBar(LocalStrings.current.saijiki, onBack = { session.navigation.close(PhoneRoute.Saijiki) })
        LazyColumn(
            modifier = Modifier.weight(1f),
            contentPadding = PaddingValues(PhoneReadingTokens.pageInset, PhoneReadingTokens.pageTop,
                PhoneReadingTokens.pageInset, PhoneReadingTokens.pageBottom),
            verticalArrangement = Arrangement.spacedBy(PhoneReadingTokens.categoryGap),
        ) {
            items(groups, key = { it.key }) { group ->
                Category(
                    title = { SaijikiCategoryHeading(group.key, if (english) group.en else group.label, style = phoneCaptionStyle()) },
                    words = group.words.map { DdlVocabularyToken(it, group, saijikiGroupColor(group.key)) },
                ) { word = PhoneOpenWord.Saijiki(it) }
            }
            if (plugins.isNotEmpty()) item(key = "plugin") {
                val color = MaterialTheme.colorScheme.primaryContainer
                val group = SaijikiGroup("plugin", "plugin", "Plugin", "Plugin", emptyList())
                val tokens = plugins.map { DdlVocabularyToken(phonePluginName(it, english), group, color) }
                Category(
                    title = { Text("Plugin", style = phoneCaptionStyle(), color = MaterialTheme.colorScheme.onSurfaceVariant) },
                    words = tokens,
                ) { pressed -> word = PhoneOpenWord.Plugin(plugins[tokens.indexOf(pressed)], english) }
            }
        }
    }
    word?.let { PhoneWordWindow(it, previews) { word = null } }
}

@Composable
private fun Category(title: @Composable () -> Unit, words: List<DdlVocabularyToken>, onOpen: (DdlVocabularyToken) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(PhoneReadingTokens.headingGap)) {
        Box(Modifier.semantics(mergeDescendants = true) { heading() }) { title() }
        // The pill of the editor, in the size of a page to read.
        val large = phoneReadingStyle(PhoneReadingTokens.word, PhoneReadingTokens.wordLine)
        MaterialTheme(typography = MaterialTheme.typography.copy(labelSmall = large)) {
            WrapRow(horizontal = PhoneReadingTokens.wordGap, vertical = PhoneReadingTokens.wordInset) {
                words.forEach { token ->
                    Box(Modifier.sizeIn(minWidth = PhoneReadingTokens.touch, minHeight = PhoneReadingTokens.touch),
                        contentAlignment = Alignment.CenterStart) {
                        DdlVocabularyPill(token) { onOpen(token) }
                    }
                }
            }
        }
    }
}
