package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The words and the camera. Stage C builds it. */
@Composable
internal fun PhoneMakeSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    PhoneStubSheet("Make", session.navigation::closeSheet)
}
