package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The saijiki, read only. Stage D2 builds it. */
@Composable
internal fun PhoneSaijikiPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    PhoneStubPage("Saijiki") { session.navigation.close(PhoneRoute.Saijiki) }
}
