package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntSize
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.pipeline.RenderWarning
import app.inku.mobile.pipeline.renderNoticeKindsFor
import app.inku.mobile.ui.ArtworkDisplayStatus
import app.inku.mobile.ui.ArtworkPreview
import app.inku.mobile.ui.ArtworkPreviewStatus
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.phoneReadingStrings
import app.inku.mobile.ui.svgAspectRatio
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PhoneWorkTokens
import app.inku.mobile.ui.theme.inkuColorScheme
import app.inku.mobile.ui.theme.inkuExtendedColors
import app.inku.mobile.ui.viewer.workViewerCanvasRatio
import kotlin.math.abs
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** The one work a page holds with its picture; [work] is null when it is gone. */
internal class PhoneViewedWork(
    val id: String,
    val work: HistoryItemEntity?,
    /** Width over height of the paper it was drawn on. */
    val ratio: Float = 1f,
    /** What the core drew around because the work is of a version this app does not know. */
    val notices: List<String> = emptyList(),
    val fromPhoto: Boolean = false,
)

/** Reads [workId] off the main thread. The one before is let go first: its picture may be large. */
@Composable
internal fun rememberPhoneViewedWork(session: PhoneSession, workId: String?): State<PhoneViewedWork?> =
    produceState<PhoneViewedWork?>(null, workId) {
        value = null
        val id = workId ?: return@produceState
        value = try {
            withContext(Dispatchers.Default) {
                val work = session.repository.getHistoryById(id)?.takeUnless { it.trashed } ?: return@withContext PhoneViewedWork(id, null)
                PhoneViewedWork(
                    id = id,
                    work = work,
                    ratio = workViewerCanvasRatio(work.renderingCanvasAspect) ?: svgAspectRatio(work.displaySvg) ?: 1f,
                    notices = runCatching { renderNoticeKindsFor(RenderWarning.listFrom(JSONObject(work.renderMetadataJson))) }.getOrDefault(emptyList()),
                    fromPhoto = session.repository.phoneLibrary.imageWorks(listOf(id))[id] == true,
                )
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            android.util.Log.w("InkuPhone", "the work could not be read", error)
            PhoneViewedWork(id, null)
        }
    }

/** How far a picture is enlarged about the middle of its place, and moved from there, in pixels (Swift `CanvasViewport`). */
internal data class PhoneZoom(val scale: Float = 1f, val x: Float = 0f, val y: Float = 0f) {
    /** What stood in the middle stays there. */
    fun pinched(factor: Float): PhoneZoom {
        val next = (scale * factor).coerceIn(SMALLEST, LARGEST)
        return PhoneZoom(next, x * next / scale, y * next / scale)
    }

    /** Only an enlarged picture moves. */
    fun moved(dx: Float, dy: Float) = if (scale <= 1f) this else copy(x = x + dx, y = y + dy)

    /** On the way back to the fitted picture. */
    fun towardsFit(part: Float) = PhoneZoom(scale + (1f - scale) * part, x * (1f - part), y * (1f - part))

    companion object {
        const val SMALLEST = 0.25f
        const val LARGEST = 10f
    }
}

/** What a finger's way over the picture asks for (Swift `PhoneWorkSwipe`). */
internal sealed interface PhoneWorkSwipe {
    data object Back : PhoneWorkSwipe
    data class Move(val delta: Int) : PhoneWorkSwipe

    companion object {
        /** In dp. An enlarged picture moves instead. */
        fun of(dx: Float, dy: Float, scale: Float): PhoneWorkSwipe? = when {
            scale > 1.01f -> null
            dy > 90 && dy > abs(dx) * 1.4f -> Back
            abs(dx) > 70 && abs(dx) > abs(dy) * 1.4f -> Move(if (dx < 0) 1 else -1)
            else -> null
        }
    }
}

/** The picture takes the page's width; a tall one stops where the words still have room under it. */
internal fun phonePictureHeight(width: Float, height: Float, ratio: Float): Float =
    minOf(width / (if (ratio.isFinite() && ratio > 0) ratio else 1f), height * 0.6f).coerceAtLeast(1f)

/** [viewed] fitted into the place it is given, upright, on black. */
@Composable
internal fun PhonePicture(
    viewed: PhoneViewedWork?,
    modifier: Modifier = Modifier,
    zoom: PhoneZoom = PhoneZoom(),
    /** The pixels the picture is drawn with. */
    onSize: (IntSize) -> Unit = {},
    onStatus: (workId: String, ArtworkPreviewStatus) -> Unit = { _, _ -> },
) {
    var status by remember(viewed) { mutableStateOf(ArtworkPreviewStatus(loading = true)) }
    BoxWithConstraints(modifier.clipToBounds(), contentAlignment = Alignment.Center) {
        val work = viewed?.work
        if (viewed != null && work == null) {
            Text(phoneReadingStrings(LocalUiLanguage.current).workGone, style = phoneBodyStyle(), textAlign = TextAlign.Center)
            return@BoxWithConstraints
        }
        if (work != null) {
            val width = minOf(maxWidth, maxHeight * viewed.ratio)
            key(work.id) {
                ArtworkPreview(
                    item = work,
                    modifier = Modifier.size(width, width / viewed.ratio).onSizeChanged(onSize)
                        .graphicsLayer(scaleX = zoom.scale, scaleY = zoom.scale, translationX = zoom.x, translationY = zoom.y),
                    presentationMode = true,
                    presentationBackground = PhoneWorkTokens.page,
                    zoom = zoom.scale,
                    panX = zoom.x,
                    panY = zoom.y,
                    viewportSize = IntSize(constraints.maxWidth, constraints.maxHeight),
                    onStatus = {
                        status = it
                        onStatus(work.id, it)
                    },
                )
            }
        }
        ArtworkDisplayStatus(status, Modifier.align(Alignment.Center))
    }
}

/** The pages around a picture are black in both themes, and so is what stands on them. */
@Composable
internal fun PhoneBlackPage(content: @Composable () -> Unit) {
    val colors = remember { inkuExtendedColors(darkTheme = true) }
    CompositionLocalProvider(LocalInkuColors provides colors) {
        MaterialTheme(colorScheme = remember { inkuColorScheme(darkTheme = true) }) {
            CompositionLocalProvider(LocalContentColor provides PhoneWorkTokens.ink, content = content)
        }
    }
}
