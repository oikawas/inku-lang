package app.inku.mobile.ui.phone

import androidx.compose.runtime.Composable
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.hasDescription

/** The refinements that ask the author, and then a model, in the order of the menu. */
internal enum class PhoneRefineKind(val icon: String) {
    Composition("btn-change-comp"),
    Words("tab-describe"),
    Models("drawing-model"),
}

/** What a window is opened with: the whole work it branches from. Drawing starts `session.seriesRun` and calls [close]. */
internal class PhoneRefineChoice(val work: HistoryItemEntity, val seriesKey: String, val close: () -> Unit)

internal fun interface PhoneRefineWindow {
    @Composable
    fun Show(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, choice: PhoneRefineChoice)
}

/** Stage E2 puts its three windows here. The menu offers no kind without one. */
internal val phoneRefineWindows: Map<PhoneRefineKind, PhoneRefineWindow> = emptyMap()

/** Reading the words again needs words, and instructions that do not stand in their place ([locked]). */
internal fun phoneRefineKinds(work: HistoryItemEntity, locked: Boolean, offered: Set<PhoneRefineKind> = phoneRefineWindows.keys): List<PhoneRefineKind> =
    if (locked || !hasDescription(work.sourceText ?: work.originalInput)) emptyList() else PhoneRefineKind.entries.filter(offered::contains)
