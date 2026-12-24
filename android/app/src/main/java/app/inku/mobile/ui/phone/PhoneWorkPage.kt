package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The work on view (`pages.order`) and its covers (`pages.cover`). Stage D1 builds it. */
@Composable
internal fun PhoneWorkPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, pages: PhoneNavigationState) {
    PhoneStubPage("Work") { session.navigation.close(PhoneRoute.Work) }
}
