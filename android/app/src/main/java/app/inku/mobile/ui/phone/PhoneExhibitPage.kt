package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import androidx.compose.runtime.DisposableEffect

/** The original on the whole screen with its Onpu. Stage D1 builds it; the Onpu follows the page here. */
@Composable
internal fun PhoneExhibitPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Exhibit) {
    DisposableEffect(route.workId) {
        session.enterExhibit(route.workId)
        onDispose { session.leaveExhibit() }
    }
    PhoneStubPage("Exhibit") { session.navigation.close(route) }
}
