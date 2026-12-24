package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.phoneSeamStrings
import app.inku.mobile.ui.theme.PhoneSeamTokens

/** The library: every series once, 「作る」 and the band. Stage C builds it; until then only the ways out of it. */
@Composable
internal fun PhoneHomePage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val strings = phoneSeamStrings(state.uiLanguage)
    Column(
        modifier = Modifier.fillMaxSize().safeDrawingPadding().padding(PhoneSeamTokens.pageInset).testTag("PhonePage:Home"),
        verticalArrangement = Arrangement.spacedBy(PhoneSeamTokens.gap),
    ) {
        TextButton(onClick = { session.navigation.open(PhoneRoute.Saijiki) }) { Text(LocalStrings.current.saijiki) }
        TextButton(onClick = { session.navigation.open(PhoneRoute.Settings()) }) { Text(LocalStrings.current.settings) }
        TextButton(onClick = session::make, enabled = !state.isRunning) { Text(strings.make) }
        PhoneBand(session)
    }
}
