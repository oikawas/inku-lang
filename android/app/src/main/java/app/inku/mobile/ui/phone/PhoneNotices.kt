package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.camera.CameraCaptureState
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.phoneSeamStrings
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.PhoneSeamTokens
import kotlinx.coroutines.delay

private const val NOTICE_MILLIS = 6_000L

/** The one line to say now. The camera's launch failure is a state, not a message. */
internal fun phoneNotice(state: InkuUiState, strings: InkuStrings): String? =
    (state.workNotice ?: state.message ?: strings.cameraCaptureUnavailable.takeIf { state.cameraCaptureState is CameraCaptureState.Failed })
        ?.takeIf(String::isNotBlank)

/** What the Onpu, the camera, the restore and a write to the library have to say, over every page. */
@Composable
internal fun PhoneNotices(state: InkuUiState, onClear: () -> Unit, modifier: Modifier = Modifier) {
    val text = phoneNotice(state, LocalStrings.current) ?: return
    val strings = phoneSeamStrings(state.uiLanguage)
    LaunchedEffect(text) {
        delay(NOTICE_MILLIS)
        onClear()
    }
    Surface(
        modifier = modifier.fillMaxWidth().padding(PhoneSeamTokens.pageInset).testTag("PhoneNotice"),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.inverseSurface,
        contentColor = MaterialTheme.colorScheme.inverseOnSurface,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = PhoneSeamTokens.pageInset).heightIn(min = PhoneSeamTokens.touch),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text, modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium)
            TextButton(onClick = onClear, modifier = Modifier.semantics { contentDescription = strings.closeNotice }) {
                Text("×", color = MaterialTheme.colorScheme.inverseOnSurface)
            }
        }
    }
}
