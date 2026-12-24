package app.inku.mobile.ui.phone

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import app.inku.mobile.ui.export.shareWorkCardPng
import app.inku.mobile.ui.i18n.messageFor
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * 「共有」: the share card of a saved work, handed to the system's share
 * window. It needs only the work's id and reads what is saved, so it also works
 * while a drawing runs. A failure is said by the phone's notice.
 */
internal class PhoneShare(private val session: PhoneSession, private val scope: CoroutineScope, private val context: Context) {
    /** A card is being made; another press does nothing. */
    var sharing by mutableStateOf(false)
        private set

    fun share(workId: String) {
        if (sharing) return
        sharing = true
        scope.launch {
            try {
                val work = session.repository.getHistoryById(workId)?.takeIf { !it.trashed && it.displaySvg.isNotEmpty() }
                    ?: error("the work to share is gone")
                session.ui.value.let { shareWorkCardPng(context, work, it.watermarkSettings, it.shareCardSettings) }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                session.showMessage(messageFor(error, session.strings, session.strings.exportFailed("PNG")))
            } finally {
                sharing = false
            }
        }
    }
}

/** Leaving the page that asked stops the card being made. */
@Composable
internal fun rememberPhoneShare(session: PhoneSession): PhoneShare {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    return remember(session, scope, context) { PhoneShare(session, scope, context) }
}
