package app.inku.mobile.ui.phone

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import app.inku.mobile.InkuApplication
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings

/**
 * The phone's screens. Only the last page of the path is composed, so nothing
 * hidden is read out; the saveable state of the ones below is kept.
 */
@Composable
internal fun PhoneRoot(state: InkuUiState, viewModel: InkuViewModel) {
    val session = viewModel.phone
    val navigation = session.navigation
    val pages by navigation.state.collectAsState()
    val haptics by session.haptics.collectAsState()
    val feedback = LocalHapticFeedback.current
    val pageStates = rememberSaveableStateHolder()
    val route = pages.path.lastOrNull()

    LaunchedEffect(haptics) { if (haptics > 0) feedback.performHapticFeedback(HapticFeedbackType.LongPress) }
    PendingWork(session)
    PhoneWorkPackIntake(session, state, viewModel)
    PhoneNotificationQuestion(session, route)

    // A page of the settings is inside the settings: back goes to their list first.
    val settingsParent = if (route is PhoneRoute.Settings) phoneSettingsParent(phoneSettingsPane(state.settingsPane)) else null
    BackHandler(enabled = pages.canGoBack) {
        if (settingsParent != null && pages.sheet == null) viewModel.setSettingsPane(settingsParent) else navigation.back()
    }

    var known by remember { mutableStateOf(emptyList<String>()) }
    val keys = pages.path.mapIndexed { index, page -> "$index:$page" }
    LaunchedEffect(keys) {
        (known - keys.toSet()).forEach(pageStates::removeState)
        known = keys
    }

    // The surface also gives the text its color on this background.
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Box {
            pageStates.SaveableStateProvider(keys.lastOrNull() ?: "home") {
                when (route) {
                    null -> PhoneHomePage(session, state, viewModel)
                    PhoneRoute.Drawing -> PhoneDrawingPage(session, state, viewModel)
                    PhoneRoute.Work -> PhoneWorkPage(session, state, viewModel, pages)
                    is PhoneRoute.Instructions -> PhoneInstructionsPage(session, state, viewModel, route)
                    is PhoneRoute.Series -> PhoneSeriesPage(session, state, viewModel, route)
                    PhoneRoute.Saijiki -> PhoneSaijikiPage(session, state, viewModel)
                    is PhoneRoute.Settings -> PhoneSettingsPage(session, state, viewModel, route)
                    is PhoneRoute.Exhibit -> PhoneExhibitPage(session, state, viewModel, route)
                }
            }
            PhoneUndoTrash(session, route, Modifier.align(Alignment.BottomCenter))
            when (val sheet = pages.sheet) {
                null -> Unit
                PhoneSheet.Make -> PhoneMakeSheet(session, state, viewModel)
                PhoneSheet.Examples -> PhoneExamplesSheet(session, state, viewModel)
                is PhoneSheet.Guide -> PhoneGuideSheet(session, state, viewModel, sheet.purpose)
                PhoneSheet.Review -> PhoneReviewSheet(session, state, viewModel)
            }
            // The exhibit says its own short line under the picture.
            if (route !is PhoneRoute.Exhibit) {
                PhoneNotices(state, session::clearNotices, Modifier.align(Alignment.TopCenter).safeDrawingPadding())
            }
            if (state.pendingImageUploadConfirm != null) ImageUploadNotice(viewModel)
        }
    }
}

/** A notification's work opens once the screens are there to show it. */
@Composable
private fun PendingWork(session: PhoneSession) {
    val application = session.application as? InkuApplication ?: return
    val workId by application.pendingWorkId.collectAsState()
    LaunchedEffect(workId) {
        val id = workId ?: return@LaunchedEffect
        application.pendingWorkId.value = null
        session.openWork(id)
    }
}

/** Asked once, before the first photo goes to a service. */
@Composable
private fun ImageUploadNotice(viewModel: InkuViewModel) {
    val strings = LocalStrings.current
    AlertDialog(
        onDismissRequest = viewModel::cancelImageUploadNotice,
        title = { Text(strings.imageUploadNoticeTitle) },
        text = { Text(strings.imageUploadNoticeBody) },
        confirmButton = { TextButton(onClick = viewModel::confirmImageUploadNotice) { Text(strings.continueAction) } },
        dismissButton = { TextButton(onClick = viewModel::cancelImageUploadNotice) { Text(strings.cancel) } },
    )
}
