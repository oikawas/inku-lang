package app.inku.mobile.ui.phone

import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.InkuApplication
import app.inku.mobile.data.workpack.WorkPackExport
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SecondarySmallButton
import app.inku.mobile.ui.SettingsCard
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.WrapRow
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.PhoneSettingsStrings
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.phoneSettingsStrings
import app.inku.mobile.ui.settings.DataManagementPanel
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PhoneSettingsTokens
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.launch

/** 「データ」: the trash, the work packs, the drawing log, and the backup under them (Swift `phoneData`). */
@Composable
internal fun PhoneDataPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, modifier: Modifier) {
    val words = phoneSettingsStrings(state.uiLanguage)
    val export = rememberPhoneLibraryExport(session)
    DataManagementPanel(state, viewModel, modifier = modifier, worksInUse = export.step != null, header = {
        Trash(session, state, viewModel, words, enabled = !state.isRunning && export.step == null)
        Packs(session, state, words, export)
        Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(PhoneSettingsTokens.corner), color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(PhoneSettingsTokens.line, LocalInkuColors.current.cardHairline)) {
            PhoneSettingsRow(LocalStrings.current.drawingLogTitle) { viewModel.setSettingsPane(SettingsPane.DrawingLog) }
        }
    })
}

/** It has no list: it comes back whole or is emptied. */
@Composable
private fun Trash(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, words: PhoneSettingsStrings, enabled: Boolean) {
    val count by session.library.trashCount.collectAsState(0)
    var asking by remember { mutableStateOf(false) }
    SettingsCard(words.trash, words.trashCount(count), "") {
        WrapRow {
            SecondarySmallButton(words.restoreAll, enabled = enabled && count > 0, onClick = {
                session.scope.launch { session.library.restoreAllTrashed() }
            })
            SecondarySmallButton(words.empty, enabled = enabled && count > 0, onClick = { asking = true })
        }
    }
    if (asking) AlertDialog(
        onDismissRequest = { asking = false },
        title = { Text(words.emptyQuestion) },
        text = { Text(words.emptyBody) },
        confirmButton = {
            TextButton(enabled = !state.isRunning, onClick = {
                asking = false
                session.scope.launch {
                    val ids = session.library.trashedIds().toSet()
                    session.library.clearTrashNotice()
                    viewModel.deleteHistoryItemsPermanently(ids)
                }
            }) { Text(words.emptyConfirm, color = MaterialTheme.colorScheme.error) }
        },
        dismissButton = { TextButton(onClick = { asking = false }) { Text(LocalStrings.current.cancel) } },
    )
}

@Composable
private fun Packs(session: PhoneSession, state: InkuUiState, words: PhoneSettingsStrings, export: PhoneLibraryExport) {
    val context = LocalContext.current
    val strings = LocalStrings.current
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        // The same way in as a pack opened from another app.
        if (uri != null) (session.application as? InkuApplication)?.pendingWorkPackUri?.value = uri
    }
    val saver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(PACK_TYPE)) { uri: Uri? ->
        export.write(uri?.let { place -> { context.openForWriting(place) } })
    }
    SettingsCard(words.packs, words.packsHint, "") {
        WrapRow {
            SecondarySmallButton(words.importPack, onClick = { picker.launch(arrayOf("*/*")) })
            SecondarySmallButton(words.exportAll, enabled = !state.isRunning && export.step == null, onClick = {
                export.start { saver.launch("inku-works-${LocalDate.now().format(DateTimeFormatter.BASIC_ISO_DATE)}.inkupack") }
            })
        }
        val step = export.step
        if (step != null) Row(horizontalArrangement = Arrangement.spacedBy(PhoneSettingsTokens.rowGap), verticalAlignment = Alignment.CenterVertically) {
            Text(if (step == PhoneLibraryExport.Step.Writing) words.writing else words.preparing,
                Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium)
            TextButton(export::stop) { Text(words.stop) }
        }
        export.outcome?.let { outcome ->
            Text(outcome.text(words, strings), Modifier.semantics { liveRegion = LiveRegionMode.Polite }.testTag("PhoneSettings:ExportOutcome"),
                color = if (outcome is PhoneLibraryExport.Outcome.Written) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodyMedium)
        }
    }
}

private const val PACK_TYPE = "application/octet-stream"

private fun Context.openForWriting(place: Uri) =
    checkNotNull(contentResolver.openOutputStream(place, "w")) { "the chosen place cannot be written" }

private fun PhoneLibraryExport.Outcome.text(words: PhoneSettingsStrings, strings: InkuStrings): String = when (this) {
    is PhoneLibraryExport.Outcome.Written -> words.exported(works)
    PhoneLibraryExport.Outcome.NoWorks -> words.nothingToExport
    PhoneLibraryExport.Outcome.TooLarge -> words.tooLarge
    is PhoneLibraryExport.Outcome.Failed -> error?.let { messageFor(it, strings, words.exportFailed) } ?: words.exportFailed
}

/** Leaving the page stops an export. */
@Composable
private fun rememberPhoneLibraryExport(session: PhoneSession): PhoneLibraryExport {
    val scope = rememberCoroutineScope()
    val export = remember(session, scope) {
        val application = session.application as InkuApplication
        PhoneLibraryExport(scope) { WorkPackExport(application.database).all(application.cacheDir) }
    }
    DisposableEffect(export) { onDispose(export::stop) }
    return export
}
