package app.inku.mobile.ui.phone

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.TextUnit
import app.inku.mobile.data.PluginPackageWordInfo
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.DdlVocabularyToken
import app.inku.mobile.ui.PreviewEntry
import app.inku.mobile.ui.SaijikiCategoryHeading
import app.inku.mobile.ui.SaijikiPreviewCard
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneReadingStrings
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.pluginKindLabel
import app.inku.mobile.ui.previewForSaijikiWord
import app.inku.mobile.ui.theme.LocalUiTextScale
import app.inku.mobile.ui.theme.PhoneReadingTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A word whose explanation is open. A plugin word is named in the language it was written in. */
internal sealed interface PhoneOpenWord {
    data class Saijiki(val token: DdlVocabularyToken) : PhoneOpenWord
    data class Plugin(val word: PluginPackageWordInfo, val english: Boolean) : PhoneOpenWord
}

internal fun phonePluginName(word: PluginPackageWordInfo, english: Boolean): String =
    if (english) "{${word.english.first()}}" else "｛${word.japanese.first()}｝"

/** The words of the packages that are switched on; empty until read, and when they cannot be. */
@Composable
internal fun rememberPhonePluginWords(session: PhoneSession): State<List<PluginPackageWordInfo>> =
    produceState(emptyList(), session) {
        value = runCatching { session.repository.pluginPackageInfos().filter { it.enabled }.flatMap { it.words } }
            .getOrDefault(emptyList())
    }

/** One word: its picture, what it does and an example. The instructions and the saijiki open the same window. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneWordWindow(open: PhoneOpenWord, previews: Map<String, PreviewEntry>, onClose: () -> Unit) {
    val uiLanguage = LocalUiLanguage.current
    val name = when (open) {
        is PhoneOpenWord.Saijiki -> open.token.word
        is PhoneOpenWord.Plugin -> phonePluginName(open.word, open.english)
    }
    ModalBottomSheet(onDismissRequest = onClose, modifier = Modifier.semantics { paneTitle = name }.testTag("PhoneSheet:Word")) {
        Column(
            modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState())
                .padding(horizontal = PhoneReadingTokens.pageInset).padding(bottom = PhoneReadingTokens.windowBottom),
            verticalArrangement = Arrangement.spacedBy(PhoneReadingTokens.headingGap),
        ) {
            when (open) {
                is PhoneOpenWord.Saijiki -> {
                    val group = open.token.group
                    SaijikiCategoryHeading(group.key, if (uiLanguage.isEnglish) group.en else group.label, style = phoneCaptionStyle())
                    // The card of the editor, in the sizes of a page to read.
                    MaterialTheme(typography = MaterialTheme.typography.copy(
                        titleSmall = phoneReadingStyle(PhoneReadingTokens.wordHeading, PhoneReadingTokens.wordHeadingLine),
                        bodySmall = phoneBodyStyle(),
                        labelSmall = phoneBodyStyle(),
                    )) {
                        SaijikiPreviewCard(
                            previewForSaijikiWord(group, open.token.word, uiLanguage, phoneWordLanguage(open.token), previews),
                            uiLanguage,
                        )
                    }
                }
                is PhoneOpenWord.Plugin -> PluginWord(open.word, open.english, name, uiLanguage)
            }
        }
    }
}

/** The language a saijiki word is written in, which its example follows. */
internal fun phoneWordLanguage(token: DdlVocabularyToken): String {
    val category = SaijikiGenerated.CATEGORIES.firstOrNull { it.key == token.group.key }
    return if (category != null && token.word !in category.wordsJa && token.word in category.wordsEn) "en" else "ja"
}

@Composable
private fun PluginWord(word: PluginPackageWordInfo, english: Boolean, name: String, uiLanguage: UiLanguage) {
    val strings = phoneReadingStrings(uiLanguage)
    val picture by produceState<ImageBitmap?>(null, word) {
        value = withContext(Dispatchers.IO) {
            runCatching {
                (word.previewPng ?: word.previewFile?.readBytes())
                    ?.let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() }
            }.getOrNull()
        }
    }
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    Text("Plugin", style = phoneCaptionStyle(), color = muted)
    Text(name, modifier = Modifier.semantics { heading() },
        style = phoneReadingStyle(PhoneReadingTokens.wordHeading, PhoneReadingTokens.wordHeadingLine))
    picture?.let { Image(it, contentDescription = null, modifier = Modifier.fillMaxWidth(), contentScale = ContentScale.FillWidth) }
    val others = word.japanese.drop(1) + word.english.drop(1)
    if (others.isNotEmpty()) Text(strings.otherNames(others.joinToString(" / ")), style = phoneBodyStyle())
    Text(pluginKindLabel(word.kind, LocalStrings.current), style = phoneBodyStyle())
    val note = if (uiLanguage.isEnglish) word.englishNote else word.note
    if (note.isNotEmpty()) Text(note, style = phoneBodyStyle())
    val example = if (english) word.exampleEnglish else word.exampleJapanese
    if (!example.isNullOrEmpty()) Text(strings.example(example), style = phoneBodyStyle(), color = muted)
}

/** The bar of a page to read: back, the page's name, and at most one button. */
@Composable
internal fun PhoneReadingBar(title: String, onBack: () -> Unit, trailing: @Composable () -> Unit = {}) {
    val back = LocalStrings.current.back
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = PhoneReadingTokens.barInset).heightIn(min = PhoneReadingTokens.touch),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            TextButton(
                onClick = onBack,
                modifier = Modifier.sizeIn(minWidth = PhoneReadingTokens.touch, minHeight = PhoneReadingTokens.touch)
                    .semantics { contentDescription = back },
            ) { InkuIcon("nav-chevron-left", tint = MaterialTheme.colorScheme.onBackground) }
        }
        Text(title, modifier = Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { trailing() }
    }
}

@Composable
internal fun phoneReadingStyle(size: TextUnit, line: TextUnit): TextStyle {
    val scale = LocalUiTextScale.current
    return MaterialTheme.typography.bodyLarge.copy(fontSize = size * scale, lineHeight = line * scale)
}

@Composable
internal fun phoneBodyStyle(): TextStyle = phoneReadingStyle(PhoneReadingTokens.body, PhoneReadingTokens.bodyLine)

@Composable
internal fun phoneCaptionStyle(): TextStyle = phoneReadingStyle(PhoneReadingTokens.caption, PhoneReadingTokens.captionLine)
