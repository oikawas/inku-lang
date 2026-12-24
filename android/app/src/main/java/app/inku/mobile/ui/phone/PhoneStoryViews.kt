package app.inku.mobile.ui.phone

import android.graphics.Bitmap
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import app.inku.mobile.ui.DdlVocabularyToken
import app.inku.mobile.ui.ddlKeywordSpans
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.PhoneDrawingStrings
import app.inku.mobile.ui.i18n.phoneDrawingStrings
import app.inku.mobile.ui.rememberDdlVocabularyTokens
import app.inku.mobile.ui.theme.LocalUiTextScale
import app.inku.mobile.ui.theme.PhoneDrawingTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** Which scene of the story is on. */
@Composable
internal fun PhoneStorySteps(story: PhoneStory, scene: PhoneScene, modifier: Modifier = Modifier) {
    val texts = phoneDrawingStrings(LocalUiLanguage.current)
    val current = story.scenes.indexOf(scene).coerceAtLeast(0)
    Row(modifier.padding(PhoneDrawingTokens.gap), horizontalArrangement = Arrangement.spacedBy(PhoneDrawingTokens.gap)) {
        story.scenes.forEachIndexed { index, step ->
            val ink = if (index == current) PhoneDrawingTokens.ink else if (index < current) PhoneDrawingTokens.passed else PhoneDrawingTokens.ahead
            if (index > 0) Text("→", color = PhoneDrawingTokens.ahead, fontSize = PhoneDrawingTokens.rowText.scaled())
            Column(Modifier.semantics { selected = index == current }, horizontalAlignment = Alignment.CenterHorizontally) {
                Text(step.label(story, texts), color = ink, fontSize = PhoneDrawingTokens.rowText.scaled(), maxLines = 1)
                Box(Modifier.size(PhoneDrawingTokens.markWidth, PhoneDrawingTokens.markHeight)
                    .background(if (index == current) ink else Color.Transparent, CircleShape))
            }
        }
    }
}

private fun PhoneScene.label(story: PhoneStory, texts: PhoneDrawingStrings) = when (this) {
    PhoneScene.Source -> if (story.fromPhoto) texts.scenePhoto else texts.sceneWords
    PhoneScene.Phrases -> texts.scenePhrases
    PhoneScene.Instructions -> texts.sceneInstructions
    PhoneScene.Picture -> texts.scenePicture
}

/**
 * One scene of the story in the box it is given. The picture belongs to the
 * page that shows it; [photo] is there only while it is at hand.
 */
@Composable
internal fun PhoneStorySceneView(
    story: PhoneStory,
    scene: PhoneScene,
    modifier: Modifier = Modifier,
    photo: Bitmap? = null,
    moving: Boolean = true,
    picture: @Composable () -> Unit,
) = Crossfade(scene, modifier.clipToBounds(), tween(if (moving) 400 else 0), label = "scene") { shown ->
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        when (shown) {
            PhoneScene.Source -> if (photo != null) {
                val image = remember(photo) { photo.asImageBitmap() }
                Image(image, contentDescription = null, modifier = Modifier.fillMaxSize())
            } else {
                val words = if (story.fromPhoto) phoneDrawingStrings(LocalUiLanguage.current).fromPhoto else story.words
                FittedText(words, Modifier.padding(horizontal = PhoneDrawingTokens.sceneInset))
            }
            PhoneScene.Phrases -> Column(Modifier.padding(horizontal = PhoneDrawingTokens.sceneInset),
                Arrangement.spacedBy(PhoneDrawingTokens.phraseGap), Alignment.CenterHorizontally) {
                story.phrases.forEachIndexed { index, phrase ->
                    FittedText(phrase, Modifier.weight(1f, fill = false).appearing(index, 350, moving))
                }
            }
            PhoneScene.Instructions -> InstructionsScene(story.instructions, moving)
            PhoneScene.Picture -> picture()
        }
    }
}

/** Long words get smaller until they fit: a scene does not scroll. */
@Composable
private fun FittedText(text: String, modifier: Modifier) = BasicText(
    text, modifier,
    style = TextStyle(color = PhoneDrawingTokens.ink, fontFamily = FontFamily.Serif, lineHeight = PhoneDrawingTokens.sourceLine, textAlign = TextAlign.Center),
    autoSize = TextAutoSize.StepBased(PhoneDrawingTokens.smallestSource, PhoneDrawingTokens.sourceText.scaled()),
)

@Composable
private fun InstructionsScene(source: String, moving: Boolean) {
    val lines by produceState(emptyList<PhoneStoryLine>(), source) { value = withContext(Dispatchers.Default) { PhoneStory.excerpt(source) } }
    val colored = phoneHighlightedLines(source)
    Column(Modifier.fillMaxSize().padding(horizontal = PhoneDrawingTokens.sceneInset), Arrangement.spacedBy(PhoneDrawingTokens.lineGap)) {
        lines.forEachIndexed { index, line ->
            Text(
                if (line.isTitle) AnnotatedString(line.text) else colored.getOrNull(line.index) ?: AnnotatedString(line.text),
                Modifier.appearing(index, 100, moving).padding(top = if (line.isTitle) PhoneDrawingTokens.gap else PhoneDrawingTokens.none),
                color = PhoneDrawingTokens.ink,
                fontSize = (if (line.isTitle) PhoneDrawingTokens.titleText else PhoneDrawingTokens.instructionText).scaled(),
                fontFamily = if (line.isTitle) FontFamily.Serif else null,
                fontWeight = if (line.isTitle) FontWeight.SemiBold else null,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun Modifier.appearing(index: Int, stepMillis: Int, moving: Boolean): Modifier {
    val shown = remember { Animatable(if (moving) 0f else 1f) }
    LaunchedEffect(Unit) {
        delay(index.toLong() * stepMillis)
        shown.animateTo(1f, tween(500))
    }
    return graphicsLayer {
        alpha = shown.value
        translationY = (1f - shown.value) * PhoneDrawingTokens.rise.toPx()
    }
}

/** The lines of [source] in the saijiki's colors, for a black page. */
@Composable
internal fun phoneHighlightedLines(source: String): List<AnnotatedString> {
    val tokens = rememberDdlVocabularyTokens(LocalUiLanguage.current)
    val lines by produceState(source.split('\n').map(::AnnotatedString), source, tokens) {
        value = withContext(Dispatchers.Default) { highlighted(source, tokens) }
    }
    return lines
}

private fun highlighted(source: String, tokens: List<DdlVocabularyToken>): List<AnnotatedString> {
    val text = AnnotatedString(source, ddlKeywordSpans(source, tokens.map { it.word }).map {
        AnnotatedString.Range(SpanStyle(color = readableOnBlack(tokens[it.token].color)), it.start, it.end)
    })
    var start = 0
    return source.split('\n').map { line -> text.subSequence(start, start + line.length).also { start += line.length + 1 } }
}

private fun readableOnBlack(color: Color): Color =
    if (color.luminance() < DARK_LUMINANCE) lerp(color, PhoneDrawingTokens.ink, 0.45f) else color

/** The text size setting reaches the sizes that do not come from the typography. */
@Composable
internal fun TextUnit.scaled(): TextUnit = this * LocalUiTextScale.current

private const val DARK_LUMINANCE = 0.2f
