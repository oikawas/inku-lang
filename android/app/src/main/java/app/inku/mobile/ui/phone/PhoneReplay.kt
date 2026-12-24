package app.inku.mobile.ui.phone

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntSize
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.ui.ArtworkBitmapCache
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.phoneWorkStrings
import app.inku.mobile.ui.theme.PhoneWorkTokens
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What ▶ shows at a moment; without a [frame] the picture scene shows the whole picture. */
internal data class PhoneReplayShot<F>(val story: PhoneStory, val scene: PhoneScene, val frame: F? = null)

/**
 * Runs ▶ to its end. [first] needs only the work, so it is on at once, while
 * [recorded] reads what the work kept and [frames] gets the picture ready; what
 * these do not give is left out. [drawn] returns once there is a whole picture.
 */
internal suspend fun <F> playPhoneReplay(
    first: PhoneStory,
    recorded: suspend () -> PhoneStory,
    frames: suspend () -> List<F>,
    drawn: suspend () -> Unit,
    pause: suspend (Long) -> Unit = { delay(it) },
    show: (PhoneReplayShot<F>) -> Unit,
) = coroutineScope {
    val opening = first.scenes.first()
    show(PhoneReplayShot(first, opening))
    // Reading the records is part of the first scene's time.
    val stay = launch { pause(PhoneStory.millis(opening)) }
    val story = recorded()
    // The records may name an earlier scene than the one already on; the story goes on from that one.
    for (scene in story.scenes.dropWhile { it != opening }) {
        if (scene == PhoneScene.Picture) break
        if (scene == opening) stay.join() else {
            show(PhoneReplayShot(story, scene))
            pause(PhoneStory.millis(scene))
        }
    }
    stay.cancel()
    val made = frames()
    // The first frame is a picture already; without frames the scene before stays until there is one.
    if (made.isEmpty()) drawn()
    made.forEach {
        show(PhoneReplayShot(story, PhoneScene.Picture, it))
        pause(PhoneAssembly.interval(made.size))
    }
    drawn()
    show(PhoneReplayShot(story, PhoneScene.Picture))
    pause(PhoneStory.millis(PhoneScene.Picture))
}

/** ▶: how a saved work was drawn, from its own records. It sends nothing. A press goes on to the picture at once. */
@Composable
internal fun PhoneReplay(session: PhoneSession, viewed: PhoneViewedWork, work: HistoryItemEntity, moving: Boolean, onFinish: () -> Unit) {
    val finish by rememberUpdatedState(onFinish)
    val first = remember(viewed) { PhoneStory.of(work, null, viewed.fromPhoto) }
    var shot by remember(viewed) { mutableStateOf(PhoneReplayShot<PhoneAssemblyFrame>(first, first.scenes.first())) }
    var whole by remember(viewed) { mutableStateOf<Bitmap?>(null) }
    val texts = phoneWorkStrings(LocalUiLanguage.current)
    val density = LocalDensity.current

    BoxWithConstraints(
        Modifier.fillMaxSize().testTag("PhoneCover:Replay")
            .clickable(interactionSource = null, indication = null, onClickLabel = texts.toPicture, role = Role.Button) { finish() },
        contentAlignment = Alignment.Center,
    ) {
        val side = minOf(maxWidth, maxHeight * PICTURE_SHARE)
        val width = side * minOf(1f, viewed.ratio)
        val height = side / maxOf(1f, viewed.ratio)
        val paper = with(density) { IntSize(width.roundToPx().coerceAtLeast(1), height.roundToPx().coerceAtLeast(1)) }
        val paperNow by rememberUpdatedState(paper)

        // Not keyed by the size: turning the phone does not begin the story again.
        LaunchedEffect(viewed) {
            val picture = launch {
                try {
                    ArtworkBitmapCache.frames(work.displaySvg, paperNow, 0).collect { whole = it.bitmap }
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    android.util.Log.w("InkuPhone", "the replay's picture could not be drawn", error)
                }
            }
            val making = async {
                val request = if (moving) session.repository.savedAssemblyRequest(work) else null
                val frames = request?.let { PhoneAssembly.begin(it, minOf(PhoneAssembly.PIXELS, maxOf(paperNow.width, paperNow.height))) }
                    ?: return@async emptyList()
                try { frames.await() } finally { frames.cancel() }
            }
            playPhoneReplay(
                first = first,
                recorded = { PhoneStory.of(work, savedContext(session, work.id), viewed.fromPhoto) },
                frames = { PhoneAssembly.ready(making, PhoneAssembly.REPLAY_LIMIT_MILLIS) },
                drawn = { picture.join() },
            ) { shot = it }
            finish()
        }

        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(PhoneWorkTokens.sceneGap)) {
            PhoneStorySteps(shot.story, shot.scene)
            PhoneStorySceneView(shot.story, shot.scene, Modifier.fillMaxWidth().height(side), moving = moving) {
                (shot.frame?.image ?: whole)?.let { bitmap ->
                    val image = remember(bitmap) { bitmap.asImageBitmap() }
                    Image(image, contentDescription = texts.work, modifier = Modifier.size(width, height))
                }
            }
        }
    }
}

private suspend fun savedContext(session: PhoneSession, workId: String) = try {
    session.repository.savedDrawingContext(workId)
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (error: Exception) {
    android.util.Log.w("InkuPhone", "the drawing's records could not be read", error)
    null
}

private const val PICTURE_SHARE = 0.8f
