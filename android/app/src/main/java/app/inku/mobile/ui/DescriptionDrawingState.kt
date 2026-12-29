package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryItemEntity

/** The saved work a description run starts from, independent of its displayed result. */
internal val InkuUiState.descriptionDrawingParent: HistoryItemEntity?
    get() = (selectedHistory ?: pendingDescriptionParent).takeUnless { lineageDetached }

/** Clear the displayed result when Stage 1 starts. */
internal fun InkuUiState.beginDescriptionDrawing(
    parent: HistoryItemEntity? = descriptionDrawingParent,
    message: String? = null,
): InkuUiState = copy(
    isDrawing = true,
    pendingDescriptionParent = parent,
    selectedHistory = null,
    ddl = "",
    ddlEditedAfterGeneration = false,
    confirmDdlOverwrite = false,
    pipelineView = null,
    historyAuthority = null,
    historyDescriptionLocked = null,
    message = message,
)

/**
 * A stopped run shows its own stroke limit, which its answers and edits go on
 * with. For a run [ofWork], a saved work, that value is the work's or its
 * window's: the field's own is kept beside it until the run is left.
 */
internal fun InkuUiState.withRunWild(wild: Boolean?, ofWork: Boolean): InkuUiState = when {
    wild == null -> this
    ofWork -> copy(renderWild = wild, ownRenderWild = ownRenderWild ?: renderWild)
    else -> copy(renderWild = wild, ownRenderWild = null)
}

/** The field's own stroke limit again, once such a run is saved, dropped or left. */
internal fun InkuUiState.withOwnWild(): InkuUiState =
    ownRenderWild?.let { copy(renderWild = it, ownRenderWild = null) } ?: this
