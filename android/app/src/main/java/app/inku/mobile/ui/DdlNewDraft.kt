package app.inku.mobile.ui

import app.inku.mobile.pipeline.ImportedPluginDefinition

/**
 * The 指示書から新規作成 window's own input (Swift `NewDdlAuthoringSheet`'s
 * `@State draft` / `importedDocument` / `importError`, Web `DdlEditorDialog`
 * in its `new` mode). It is held apart from the studio's `ddl`, `prompt`,
 * selected work and run: opening the window, typing in it and reading a file
 * into it leave the studio as it was. `null` on [InkuUiState.ddlNew] is the
 * window closed, and a closed window keeps no draft.
 */
data class DdlNewDraft(
    val text: String = "",
    /** Definitions read with an `inku.ddl-export.v2` file, for the work this window draws. */
    val importedPlugins: List<ImportedPluginDefinition> = emptyList(),
    val importedPluginNames: List<String> = emptyList(),
    /** The import's notice: the plugins, the old-Saijiki rewrites and the near words. */
    val importNotice: String? = null,
    val importError: String? = null,
    /** Why the last drawing from this window failed; the window stays open with it. */
    val drawError: String? = null,
)

/** Swift `newDDLHeading` / `onNewDDL`, Web `newAction={work.inputMode === 'single' ? ...}`: the description tab only. */
internal fun InkuUiState.ddlNewAvailable(): Boolean = composeMode == ComposeMode.Write

/** The conditions `drawFromDdl` refuses in: the entry cannot be pressed while one holds. */
internal fun InkuUiState.ddlNewBlocked(): Boolean =
    isRunning || canvasFitQuestion != null || replayBusy || replaySaving

internal fun InkuUiState.openDdlNew(): InkuUiState =
    if (ddlNew != null || ddlNewBlocked() || !ddlNewAvailable()) this else copy(ddlNew = DdlNewDraft())

/** Cancel: the draft goes with the window. Refused while this window's drawing runs (Web `closeDdlDialog`). */
internal fun InkuUiState.closeDdlNew(): InkuUiState = if (isDrawing) this else copy(ddlNew = null)

internal fun InkuUiState.withDdlNewText(text: String): InkuUiState =
    ddlNew?.let { copy(ddlNew = it.copy(text = text)) } ?: this

/** A file read into the window replaces its text and its definitions, and nothing of the studio. */
internal fun InkuUiState.withDdlNewImport(
    text: String,
    plugins: List<ImportedPluginDefinition>,
    names: List<String>,
    notice: String?,
): InkuUiState = ddlNew?.let {
    copy(ddlNew = it.copy(text = text, importedPlugins = plugins, importedPluginNames = names,
        importNotice = notice, importError = null))
} ?: this

internal fun InkuUiState.withDdlNewImportError(error: String): InkuUiState =
    ddlNew?.let { copy(ddlNew = it.copy(importError = error)) } ?: this

/**
 * The state the draw is handed: the window's text as a work of its own. No
 * description, no parent, no run to join, no refinement preview, and the
 * definitions read into this window. The paper, the catalog, the model and
 * Wild stay the studio's, as Swift `drawNewDDL` and Web `drawNewDdl` take them.
 */
internal fun InkuUiState.ddlNewDrawSnapshot(draft: DdlNewDraft): InkuUiState = copy(
    prompt = "",
    ddl = draft.text,
    placementDraft = null,
    selectedHistory = null,
    lineageDetached = true,
    pipelineView = null,
    importedPlugins = draft.importedPlugins,
    refinementOpen = false,
)

/** How a drawing from the window ended. */
internal enum class DdlNewDrawOutcome {
    /** Drawn and saved: the studio shows the new work. */
    Saved,
    /** A proposal or a hole to fill was handed to the studio (Swift `shouldReturnToCreation`, Web `drawn`). */
    HandedToStudio,
    Failed,
    Stopped,
    /** The aspect question was answered with 「やめる」. */
    FitDeclined,
}

/** The window closes, and its draft goes, only when the studio has taken the drawing over. */
internal fun InkuUiState.afterDdlNewDraw(outcome: DdlNewDrawOutcome, error: String? = null): InkuUiState = when (outcome) {
    DdlNewDrawOutcome.Saved, DdlNewDrawOutcome.HandedToStudio -> copy(ddlNew = null)
    DdlNewDrawOutcome.Failed -> ddlNew?.let { copy(ddlNew = it.copy(drawError = error)) } ?: this
    DdlNewDrawOutcome.Stopped, DdlNewDrawOutcome.FitDeclined -> this
}
