package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel

/** The answer a stopped run waits for (`session.review`). Stage B builds it. */
@Composable
internal fun PhoneReviewSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    PhoneStubSheet("Review", session.navigation::closeSheet)
}
