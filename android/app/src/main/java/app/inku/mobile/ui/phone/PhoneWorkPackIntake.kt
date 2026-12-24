package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** A `.inkupack` opened from outside (`InkuApplication.pendingWorkPackUri`). Stage F takes it in here; until then it waits. */
@Composable
internal fun PhoneWorkPackIntake(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
}
