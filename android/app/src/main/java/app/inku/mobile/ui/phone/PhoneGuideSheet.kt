package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.settings.DrawDefaultPurpose

/** 「描く準備」: `phoneDrawGuide(state, purpose)`. Stage C builds it. */
@Composable
internal fun PhoneGuideSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, purpose: DrawDefaultPurpose) {
    PhoneStubSheet("Guide", session.navigation::closeSheet)
}
