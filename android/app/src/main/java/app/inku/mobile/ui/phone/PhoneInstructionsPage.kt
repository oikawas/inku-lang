package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The instructions, read only. Stage D2 builds it. */
@Composable
internal fun PhoneInstructionsPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Instructions) {
    PhoneStubPage("Instructions") { session.navigation.close(route) }
}
