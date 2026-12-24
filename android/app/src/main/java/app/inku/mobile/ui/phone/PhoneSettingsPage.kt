package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.SettingsPanel
import app.inku.mobile.ui.theme.PhoneSeamTokens

/** The settings. Stage F builds the phone's; until then today's panel, whose own back buttons close the page. */
@Composable
internal fun PhoneSettingsPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Settings) {
    // Opened at a page, or at the list: once, so that going back to the list stays there.
    var arrived by rememberSaveable(route.pane) { mutableStateOf(false) }
    LaunchedEffect(route.pane) {
        if (!arrived) viewModel.setSettingsPane(route.pane ?: SettingsPane.Home)
        arrived = true
    }
    Column(Modifier.fillMaxSize().padding(PhoneSeamTokens.pageInset)) {
        SettingsPanel(state, viewModel, modifier = Modifier.weight(1f), runBars = false)
        PhoneBand(session)
    }
}
