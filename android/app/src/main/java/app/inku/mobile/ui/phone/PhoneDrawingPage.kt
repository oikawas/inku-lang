package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The drawing under way: words, phrases, instructions, picture. Stage B builds it. */
@Composable
internal fun PhoneDrawingPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    PhoneStubPage("Drawing") { session.navigation.close(PhoneRoute.Drawing) }
}
