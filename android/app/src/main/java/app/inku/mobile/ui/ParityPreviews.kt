package app.inku.mobile.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.inku.mobile.ui.theme.LocalInkuColors
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import app.inku.mobile.render.RustArtworkRasterizer
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.ServerCanvasPaperColor
import app.inku.mobile.ui.theme.LightSaijikiPreviewPaper
import app.inku.mobile.ui.theme.LightSaijikiPreviewBorder
import app.inku.mobile.ui.theme.SaijikiPreviewBorder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Built-in saijiki preview. Effect is UI prose; example is a DDL fragment. */
internal data class SaijikiPreview(
    val categoryKey: String,
    val word: String,
    val canonicalWord: String,
    val effect: String,
    val example: String,
    val svg: String,
)

internal data class PreviewEntry(
    val exampleJa: String,
    val exampleEn: String,
    val svg: String,
)

private const val INK = "#2b2b2b"
// Web `.saijiki-preview-art`: --canvas-paper / --border per theme (web/src/routes/+page.svelte:3804,3824,3848,3867), --r 4px (:3767).
/** Same 180x92 generic mark as the Web's lineSvg; shown contained in the 216:92 frame. */
private val genericLine = "<svg viewBox=\"0 0 180 92\" aria-hidden=\"true\"><rect width=\"180\" height=\"92\" rx=\"6\" fill=\"#fffdf8\"/>" +
    "<path d=\"M22 56 C56 26 95 76 158 38\" fill=\"none\" stroke=\"$INK\" stroke-width=\"5\" stroke-linecap=\"round\"/></svg>"
private val fallbackExamples = mapOf(
    "点" to ("点を置く" to "Place a point"),
    "紙" to ("紙。" to "Paper."), "和紙" to ("和紙。" to "Washi."),
    "薄墨地" to ("薄墨地。" to "Ink wash ground."), "木炭地" to ("木炭地。" to "Charcoal ground."),
    "カンバス" to ("カンバス。" to "Canvas."), "画用紙" to ("画用紙。" to "Drawing paper."),
    "メゾチント" to ("メゾチント。" to "Mezzotint."),
    "画面比" to ("画面比16:9。" to "Aspect ratio 16:9."),
    "ゆるやかに" to ("ゆるやかに揺れる線" to "A loosely swaying line"),
    "小刻みに" to ("小刻みに揺れる線" to "A tightly swaying line"),
)

/**
 * Canonical Japanese word comes from SaijikiGenerated.wordsJa at the display word's index.
 * Chooses as the Web does: a "ji" word never takes a generated preview; a word the
 * generated table has uses its example and drawing; any other gets the generic mark.
 */
internal fun saijikiPreview(
    categoryKey: String,
    canonicalWord: String,
    displayWord: String,
    uiLanguage: UiLanguage,
    ddlLanguage: String,
    generated: Map<String, PreviewEntry>,
): SaijikiPreview {
    val wordIsJapanese = ddlLanguage != "en"
    val entry = if (categoryKey == "ji") null else generated[canonicalWord]
    val fallback = fallbackExamples[canonicalWord]
    val category = SaijikiGenerated.CATEGORIES.firstOrNull { it.key == categoryKey }
    val index = category?.wordsJa?.indexOf(canonicalWord) ?: -1
    val descriptions = if (uiLanguage.isEnglish) category?.descriptionsEn else category?.descriptionsJa
    val effect = descriptions?.getOrNull(index)?.takeIf { it.isNotEmpty() }
        ?: stringsFor(uiLanguage).saijikiDescriptionFallback
    val example = if (wordIsJapanese) entry?.exampleJa ?: fallback?.first ?: "${displayWord}を使う"
        else entry?.exampleEn ?: fallback?.second ?: "Use \"$displayWord\""
    return SaijikiPreview(categoryKey, displayWord, canonicalWord, effect, example, entry?.svg ?: genericLine)
}

private val previewBitmapCache = SharedRenderCache<String, ImageBitmap>(
    12L * 1024 * 1024, { it.width.toLong() * it.height * 4L }, 2,
)

/** Preview card for both the saijiki panel and the DDL vocabulary bar. */
@Composable
internal fun SaijikiPreviewCard(preview: SaijikiPreview?, uiLanguage: UiLanguage, modifier: Modifier = Modifier) {
    Surface(modifier = modifier.fillMaxWidth().testTag("SaijikiPreview"), color = MaterialTheme.colorScheme.surfaceVariant) {
        if (preview == null) {
            Text(if (uiLanguage.isEnglish) "Tap a word to preview how it affects the drawing."
                else "語彙をタップすると、描画への効き方を表示します。", modifier = Modifier.padding(Dimens.spaceM),
                style = MaterialTheme.typography.labelSmall)
        } else {
            val bitmap = produceState<ImageBitmap?>(initialValue = null, key1 = preview.svg) {
                value = try {
                    withContext(Dispatchers.Default) {
                        previewBitmapCache.get(preview.svg) {
                            RustArtworkRasterizer().rasterize(preview.svg, targetWidth = 432, targetHeight = 184).asImageBitmap()
                        }
                    }
                } catch (_: Exception) {
                    null
                }
            }.value
            Column(modifier = Modifier.padding(Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                val isDark = LocalInkuColors.current.isDark
                val frameShape = RoundedCornerShape(Dimens.saijikiPreviewFrameCorner)
                Box(modifier = Modifier.fillMaxWidth().aspectRatio(216f / 92f)
                    .clip(frameShape)
                    .background(if (isDark) ServerCanvasPaperColor else LightSaijikiPreviewPaper)
                    .border(Dimens.hairline, if (isDark) SaijikiPreviewBorder else LightSaijikiPreviewBorder, frameShape)) {
                    if (bitmap != null) Image(bitmap, contentDescription = null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize())
                }
                Text(preview.word, style = MaterialTheme.typography.titleSmall)
                Text(preview.effect, style = MaterialTheme.typography.bodySmall)
                Text((if (uiLanguage.isEnglish) "Example instructions: " else "指示書の例：") + preview.example,
                    style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}
