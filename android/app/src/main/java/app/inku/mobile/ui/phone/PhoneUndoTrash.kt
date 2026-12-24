package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.phoneHomeStrings
import app.inku.mobile.ui.theme.PhoneHomeTokens
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val UNDO_MILLIS = 5_000L

/**
 * 「元に戻す」 over whichever page is on view after works went to the trash. It
 * also ends the notice, so the time runs on while the author goes from page to
 * page; the library shows the same line in its own foot.
 */
@Composable
internal fun PhoneUndoTrash(session: PhoneSession, route: PhoneRoute?, modifier: Modifier = Modifier) {
    val notice by session.library.trashNotice.collectAsState()
    val now = notice ?: return
    val accessibility = LocalAccessibilityManager.current
    LaunchedEffect(now) {
        delay(accessibility?.calculateRecommendedTimeoutMillis(UNDO_MILLIS, containsText = true, containsControls = true) ?: UNDO_MILLIS)
        if (session.library.trashNotice.value === now) session.library.clearTrashNotice()
    }
    if (phoneUndoOverPage(route)) {
        PhoneUndoTrashLine(session, now, modifier.safeDrawingPadding().padding(bottom = PhoneHomeTokens.undoAboveFoot))
    }
}

/** The library has the line in its foot, and nothing is written over a drawing or an exhibit. */
internal fun phoneUndoOverPage(route: PhoneRoute?): Boolean = route != null && route != PhoneRoute.Drawing && route !is PhoneRoute.Exhibit

@Composable
internal fun PhoneUndoTrashLine(session: PhoneSession, notice: PhoneTrashNotice, modifier: Modifier = Modifier) {
    val strings = phoneHomeStrings(LocalUiLanguage.current)
    Surface(
        modifier = modifier.fillMaxWidth().padding(horizontal = PhoneHomeTokens.undoInset).testTag("PhoneUndoTrash"),
        shape = RoundedCornerShape(PhoneHomeTokens.undoCorner),
        color = MaterialTheme.colorScheme.surfaceVariant,
        contentColor = MaterialTheme.colorScheme.onSurface,
        shadowElevation = PhoneHomeTokens.undoLift,
    ) {
        Row(
            modifier = Modifier.heightIn(min = PhoneHomeTokens.touch).padding(start = PhoneHomeTokens.undoSide),
            horizontalArrangement = Arrangement.spacedBy(PhoneHomeTokens.undoInset),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(strings.moved(notice.workIds.size), Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                style = MaterialTheme.typography.bodyMedium)
            // In the session's scope: the line leaves the screen with the notice.
            TextButton(onClick = { session.scope.launch { session.library.undoTrash() } }) { Text(strings.undo, fontWeight = FontWeight.SemiBold) }
        }
    }
}
