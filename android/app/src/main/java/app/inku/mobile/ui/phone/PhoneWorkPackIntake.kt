package app.inku.mobile.ui.phone

import android.graphics.Bitmap
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.InkuApplication
import app.inku.mobile.data.workpack.WorkPack
import app.inku.mobile.data.workpack.WorkPackReader
import app.inku.mobile.render.RustArtworkRasterizer
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.PhoneSettingsStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.phoneSettingsStrings
import app.inku.mobile.ui.theme.PhoneSettingsTokens
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.getAndUpdate
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * The next pack to open, taken from [pending] once. While something draws it
 * stays there, [onWait] says so, and the newest one is taken after the end.
 */
internal suspend fun <T : Any> nextPhonePack(pending: MutableStateFlow<T?>, running: Flow<Boolean>, onWait: () -> Unit): T {
    while (true) {
        pending.filterNotNull().first()
        if (running.first()) {
            onWait()
            running.first { !it }
        }
        pending.getAndUpdate { null }?.let { return it }
    }
}

/** A few works of the pack, to tell which one it is. */
private class PhonePackSample(val picture: Bitmap, val words: String)

private class PhonePackOffer(val pack: WorkPack, val plan: JSONObject, val samples: List<PhonePackSample>) {
    val works: Int get() = plan.getJSONArray("works").length()
    val inTrash: Int get() = plan.optInt("skipped_trashed")
    val present: Int get() = plan.getInt("skipped") - inTrash
}

/** A `.inkupack` opened from outside or chosen in the settings (`InkuApplication.pendingWorkPackUri`), over whichever page is there. */
@Composable
internal fun PhoneWorkPackIntake(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val application = session.application as? InkuApplication ?: return
    var offer by remember { mutableStateOf<PhonePackOffer?>(null) }
    fun words() = phoneSettingsStrings(session.ui.value.uiLanguage)

    LaunchedEffect(offer == null) {
        while (offer == null) {
            val uri = nextPhonePack(application.pendingWorkPackUri, session.ui.map { it.isRunning }) { session.showMessage(words().waitingPack) }
            session.showMessage(words().readingPack)
            try {
                offer = readOffer(application, viewModel, uri)
                session.clearNotices()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                session.showMessage(messageFor(error, session.strings, words().packFailed))
            }
        }
    }
    DisposableEffect(offer) {
        val held = offer
        onDispose { held?.pack?.close() }
    }
    offer?.let { PhonePackWindow(it, session, state, viewModel, words()) { offer = null } }
}

private suspend fun readOffer(application: InkuApplication, viewModel: InkuViewModel, uri: Uri): PhonePackOffer {
    var pack: WorkPack? = null
    try {
        // Kept from inside: an answer that a cancellation overtakes would be lost with its file.
        withContext(Dispatchers.IO) {
            pack = checkNotNull(application.contentResolver.openInputStream(uri)).use { WorkPackReader.read(it, application.cacheDir) }
        }
        val read = checkNotNull(pack)
        return PhonePackOffer(read, viewModel.previewWorkPack(read), withContext(Dispatchers.IO) { samples(read) })
    } catch (error: Throwable) {
        pack?.close()
        throw error
    }
}

private const val SAMPLES = 4
/** A larger picture is only counted: this window is not worth its memory. */
private const val SAMPLE_SVG_LIMIT = 8 * 1024 * 1024

private fun samples(pack: WorkPack): List<PhonePackSample> = (0 until pack.entries.length()).asSequence()
    .map(pack.entries::getJSONObject).filter { it.getString("kind") == "history" }.take(SAMPLES)
    .mapNotNull { entry ->
        runCatching {
            val work = pack.row("history", entry.getString("key"))
            val svg = work.getString("svg")
            if (svg.length > SAMPLE_SVG_LIMIT) return@runCatching null
            val picture = RustArtworkRasterizer().rasterize(svg, targetHeight = PhoneSettingsTokens.SAMPLE_PIXELS)
            PhonePackSample(picture, if (work.isNull("source_text")) work.optString("input") else work.getString("source_text"))
        }.getOrNull()
    }.toList()

@Composable
private fun PhonePackWindow(offer: PhonePackOffer, session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel,
    words: PhoneSettingsStrings, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    var busy by remember(offer) { mutableStateOf(false) }
    AlertDialog(
        modifier = Modifier.testTag("PhoneWorkPack"),
        onDismissRequest = { if (!busy) onClose() },
        title = { Text(words.packTitle) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(PhoneSettingsTokens.rowGap)) {
                Text(words.packWorks(offer.works), style = MaterialTheme.typography.titleMedium)
                if (offer.present > 0) Text(words.packPresent(offer.present))
                if (offer.inTrash > 0) Text(words.packTrashed(offer.inTrash))
                if (state.isRunning) Text(words.packAfterDrawing)
                Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(PhoneSettingsTokens.rowGap)) {
                    offer.samples.forEach { sample ->
                        Column(Modifier.width(PhoneSettingsTokens.sample)) {
                            Image(sample.picture.asImageBitmap(), contentDescription = null, Modifier.size(PhoneSettingsTokens.sample))
                            Text(sample.words, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(enabled = !busy && !state.isRunning && offer.works > 0, onClick = {
                busy = true
                scope.launch {
                    try {
                        session.showMessage(words.packDone(viewModel.importWorkPack(offer.pack)))
                        onClose()
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (error: Exception) {
                        session.showMessage(messageFor(error, session.strings, words.packFailed))
                    } finally {
                        busy = false
                    }
                }
            }) { Text(words.packAccept) }
        },
        dismissButton = { TextButton(enabled = !busy, onClick = onClose) { Text(LocalStrings.current.close) } },
    )
}
