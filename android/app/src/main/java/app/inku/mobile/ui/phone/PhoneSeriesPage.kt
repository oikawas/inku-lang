package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The works of a series and what can be refined. Stage E1 builds it; stage E2 adds its windows. */
@Composable
internal fun PhoneSeriesPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Series) {
    PhoneStubPage("Series") { session.navigation.close(route) }
}
