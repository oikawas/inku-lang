package app.inku.mobile.ui

import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.data.refinement.MODEL_COMPARISON_KIND
import app.inku.mobile.ui.i18n.InkuFailure

/** Guard both the entry and execution paths using the current saved-work state. */
internal suspend fun requireModelComparisonAllowed(readLock: suspend () -> Boolean) {
    if (DerivationKindRegistry.rereadsUnchanged(MODEL_COMPARISON_KIND) && readLock()) {
        throw InkuFailure { it.pipelineDdlAuthority }
    }
}
