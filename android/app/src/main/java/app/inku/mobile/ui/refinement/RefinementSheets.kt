package app.inku.mobile.ui.refinement

import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.CompositionLocalProvider
import app.inku.mobile.ui.icons.InkuIconSlot
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.data.refinement.RefinementElement
import app.inku.mobile.pipeline.Sketches
import app.inku.mobile.ui.ArtworkPreview
import app.inku.mobile.ui.COLOR_REFINE_ENTRY_TAG
import app.inku.mobile.ui.DDL_ENTRY_TAG
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.LAYOUT_REFINE_ENTRY_TAG
import app.inku.mobile.ui.MODEL_ENTRY_TAG
import app.inku.mobile.ui.RefinementCandidate
import app.inku.mobile.ui.RefinementCandidateImage
import app.inku.mobile.ui.RefinementSaveState
import app.inku.mobile.ui.RefinementSubview
import app.inku.mobile.ui.TOOL_CHANGE_ENTRY_TAG
import app.inku.mobile.ui.TRASH_ENTRY_TAG
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.savedWorkParityStrings
import app.inku.mobile.ui.settings.publishedModelIds
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors

/**
 * 3-group Refinement Bottom Sheet with LLM badges and lock reasons.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun WorkActionsBottomSheet(
    item: HistoryItemEntity,
    state: InkuUiState,
    viewModel: InkuViewModel,
    onRequestTrash: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val parity = savedWorkParityStrings(LocalUiLanguage.current)
    val noDescription = !app.inku.mobile.ui.hasDescription(item.sourceText ?: item.originalInput)
    val descriptionLocked = state.historyDescriptionLocked == true && state.selectedHistory?.id == item.id
    val compositionLocked = descriptionLocked && app.inku.mobile.data.model.DerivationKindRegistry.rereadsUnchanged(
        app.inku.mobile.pipeline.CompositionEdgeMetadata.COMPOSITION_FORM_CHANGE)
    val modelLocked = descriptionLocked && app.inku.mobile.data.model.DerivationKindRegistry.rereadsUnchanged(
        app.inku.mobile.data.refinement.MODEL_COMPARISON_KIND)
    val descriptionLockReason = when {
        noDescription -> if (isEn) "This work was drawn without a text description." else "記述のない作品のため利用できません。"
        descriptionLocked ->
            if (isEn) "Instructions lead this work; editing description forks a new branch." else "指示書が主導の作品です（記述編集は別枝になります）。"
        else -> null
    }

    ModalBottomSheet(onDismissRequest = viewModel::closeWorkActions) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        strings.reviseWork,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    if (item.renderHash != null) {
                        Text(
                            strings.editingWorkLabel(item.renderHashShort),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                TextButton(onClick = viewModel::closeWorkActions) { Text(strings.close) }
            }

            app.inku.mobile.ui.WorkPlacementActions(item, state, viewModel)

            // Group 1: Direct / non-LLM refinements
            ActionGroupHeader(if (isEn) "Refine artwork" else "絵を練り直す")
            ActionSheetRow(
                title = strings.layoutEditAction,
                icon = "btn-change-layout",
                subtitle = if (isEn) "Recompose layout without changing instructions" else "配置を組み立て直す",
                testTag = LAYOUT_REFINE_ENTRY_TAG,
                onClick = { viewModel.refineWork(item, RefinementElement.Layout) },
            )
            ActionSheetRow(
                title = if (isEn) "Move thing to place" else "物の置き場を変える",
                icon = null,
                subtitle = if (isEn) "Move one thing on the golden/thirds pad without LLM" else "黄金分割・三分割パッドで物の置き場を動かす",
                onClick = { viewModel.openWorkPlaceSheet(item) },
            )
            ActionSheetRow(
                title = strings.colorCatalogEditAction,
                icon = "color-catalog",
                subtitle = if (isEn) "Try other color catalogs" else "別の色カタログを試す",
                testTag = COLOR_REFINE_ENTRY_TAG,
                onClick = { viewModel.refineWork(item, RefinementElement.Color) },
            )
            ActionSheetRow(
                title = parity.colorArrangementAction,
                icon = "label-color-scheme",
                subtitle = if (isEn) "Shuffle color assignments within the catalog" else "カタログ内で色の割り当てを変える",
                testTag = "color-arrangement-entry",
                onClick = { viewModel.refineWork(item, RefinementSubview.ColorArrangement) },
            )
            ActionSheetRow(
                title = parity.groundAction,
                icon = "menu-ground",
                subtitle = if (isEn) "Change the ground color" else "地の色を変える",
                testTag = "ground-entry",
                onClick = { viewModel.refineWork(item, RefinementSubview.Ground) },
            )
            ActionSheetRow(
                title = strings.workActionTool,
                icon = "menu-tool",
                subtitle = if (isEn) "Change painting tools uniformly or per sentence" else "画材を一括または文ごとに変える",
                testTag = TOOL_CHANGE_ENTRY_TAG,
                onClick = { viewModel.openToolChange(item) },
            )
            ActionSheetRow(
                title = strings.instructionEditAction,
                icon = "btn-ddl-editor",
                subtitle = if (isEn) "Edit normalized DDL directly" else "正規化DDLを直接編集する",
                testTag = DDL_ENTRY_TAG,
                onClick = { viewModel.editWorkInstructions(item) },
            )
            ActionSheetRow(
                title = parity.replayAction,
                icon = null,
                subtitle = if (isEn) "Re-render with the current engine and compare" else "今のエンジンで再現して比べる",
                testTag = "replay-entry",
                onClick = { viewModel.openReplayComparison(item) },
            )

            HorizontalDivider(color = LocalInkuColors.current.cardHairline)

            // Group 2: LLM-assisted re-generation
            ActionGroupHeader(if (isEn) "Re-interpret with LLM" else "記述・モデルから描き直す")
            ActionSheetRow(
                title = strings.descriptionEditAction,
                icon = "tab-describe",
                subtitle = descriptionLockReason ?: (if (isEn) "Revise the text description and redraw" else "記述を書き直して描く"),
                usesLlm = true,
                locked = noDescription,
                onClick = { viewModel.editWorkDescription(item) },
            )
            ActionSheetRow(
                title = strings.workActionSketchRedraw,
                icon = "sketch",
                subtitle = if (noDescription) {
                    if (isEn) "Requires a text description." else "記述のない作品では利用できません。"
                } else {
                    if (isEn) "Toggle sketch from life or edit sketch notes" else "写生のあり/なしや写生文を変えて描く"
                },
                usesLlm = true,
                locked = noDescription,
                onClick = { viewModel.showWorkSketch(item) },
            )
            ActionSheetRow(
                title = if (isEn) "Change composition & laws" else "構図と法則を変える",
                icon = "btn-change-comp",
                subtitle = if (compositionLocked) descriptionLockReason!! else if (noDescription) {
                    if (isEn) "Requires a text description." else "記述のない作品では利用できません。"
                } else {
                    if (isEn) "Choose a picture form or main law and redraw" else "画の型や主の法則を指定して描き直す"
                },
                usesLlm = true,
                locked = noDescription || compositionLocked,
                onClick = { viewModel.openCompositionFormSheet(item) },
            )
            ActionSheetRow(
                title = strings.modelEditAction,
                icon = "drawing-model",
                subtitle = if (modelLocked) descriptionLockReason!! else if (noDescription) {
                    if (isEn) "Requires a text description." else "記述のない作品では利用できません。"
                } else {
                    if (isEn) "Compare up to 4 models side by side" else "最大4つのモデルで描き比べる"
                },
                usesLlm = true,
                locked = noDescription || modelLocked,
                testTag = MODEL_ENTRY_TAG,
                onClick = { viewModel.refineWork(item, RefinementSubview.Model) },
            )

            HorizontalDivider(color = LocalInkuColors.current.cardHairline)

            // Group 3: Work management
            ActionGroupHeader(if (isEn) "Manage work" else "作品管理")
            ActionSheetRow(
                title = strings.workLineage,
                icon = "btn-lineage-vertical",
                subtitle = if (isEn) "Inspect parent and derived generations" else "親作品や派生世代の系譜を見る",
                onClick = { viewModel.openWorkLineage(item) },
            )
            ActionSheetRow(
                title = strings.moveToTrash,
                icon = null,
                destructive = true,
                testTag = TRASH_ENTRY_TAG,
                onClick = onRequestTrash,
            )
        }
    }
}

@Composable
private fun ActionGroupHeader(title: String) {
    Text(
        title,
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        fontWeight = FontWeight.SemiBold,
    )
}

@Composable
private fun ActionSheetRow(
    title: String,
    /** Web `WorkActionMenu`'s ACTION_ICON for the same action; null leaves the room empty. */
    icon: String?,
    subtitle: String? = null,
    usesLlm: Boolean = false,
    locked: Boolean = false,
    destructive: Boolean = false,
    testTag: String? = null,
    onClick: () -> Unit,
) {
    val baseModifier = Modifier
        .fillMaxWidth()
        .then(if (testTag != null) Modifier.testTag(testTag) else Modifier)
    Surface(
        modifier = baseModifier.clickable(enabled = !locked, onClick = onClick),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = if (locked) MaterialTheme.colorScheme.surfaceVariant else MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            val titleColor = when {
                locked -> MaterialTheme.colorScheme.onSurfaceVariant
                destructive -> MaterialTheme.colorScheme.error
                else -> MaterialTheme.colorScheme.onSurface
            }
            CompositionLocalProvider(LocalContentColor provides titleColor) { InkuIconSlot(icon) }
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                Text(
                    title,
                    style = MaterialTheme.typography.bodyMedium,
                    fontWeight = FontWeight.Medium,
                    color = titleColor,
                )
                subtitle?.let {
                    Text(
                        it,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            if (usesLlm) {
                Surface(
                    shape = RoundedCornerShape(100),
                    color = MaterialTheme.colorScheme.primaryContainer,
                ) {
                    Text(
                        "LLM",
                        modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

/**
 * Independent bottom sheet for sketch redraws with model & Wild controls.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun WorkSketchBottomSheet(
    item: HistoryItemEntity,
    state: InkuUiState,
    viewModel: InkuViewModel,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    var draft by remember(item.id) { mutableStateOf(item.sketchText.orEmpty()) }
    // The switch starts from the work's record and is this window's alone.
    var wild by remember(item.id) { mutableStateOf(item.drawnWild) }
    var modelMenuOpen by remember { mutableStateOf(false) }
    val publishedModels = remember(state.providerSettings) {
        publishedModelIds(state.providerSettings)
    }

    ModalBottomSheet(onDismissRequest = viewModel::closeWorkSketch) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    strings.workActionSketchRedraw,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = viewModel::closeWorkSketch) { Text(strings.close) }
            }

            RefinementTargetWorkCard(item = item)

            Text(
                Sketches.stateNote(item.sketchState, !isEn),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            // Model & Wild settings inline
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(Dimens.radiusCard),
                color = MaterialTheme.colorScheme.surface,
                border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    Box {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    strings.conditionModel,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Text(
                                    state.selectedModelId,
                                    style = MaterialTheme.typography.bodySmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            TextButton(
                                onClick = { modelMenuOpen = true },
                                enabled = publishedModels.isNotEmpty() && !state.isRunning,
                            ) {
                                Text(strings.conditionChange)
                            }
                        }
                        DropdownMenu(expanded = modelMenuOpen, onDismissRequest = { modelMenuOpen = false }) {
                            publishedModels.forEach { modelId ->
                                DropdownMenuItem(
                                    text = { Text(modelId, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                    onClick = {
                                        modelMenuOpen = false
                                        viewModel.setSelectedModel(modelId)
                                    },
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            strings.wildToggle,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.weight(1f),
                        )
                        Switch(
                            checked = wild,
                            onCheckedChange = { wild = it },
                            enabled = !state.isRunning,
                        )
                    }
                }
            }

            item.sketchText?.takeIf { it.isNotBlank() }?.let {
                OutlinedTextField(
                    value = draft,
                    onValueChange = { draft = it },
                    label = { Text(strings.sketchTextEditLabel) },
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 3,
                )
                Button(
                    onClick = { viewModel.redrawWorkSketchText(item, draft, wild) },
                    enabled = draft.isNotBlank() && !state.isRunning,
                    shape = RoundedCornerShape(Dimens.radiusPill),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(strings.sketchTextRedraw)
                }
            }

            Sketches.MODES.forEach { mode ->
                OutlinedButton(
                    onClick = { viewModel.redrawWorkSketch(item, mode, wild) },
                    enabled = !state.isRunning,
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(strings.workActionSketchWithMode(Sketches.modeLabel(mode, !isEn)))
                }
            }
        }
    }
}

/**
 * Shared parent/target work card used at the top of RefinementPanel and ToolChangeDialog.
 */
@Composable
internal fun RefinementTargetWorkCard(
    item: HistoryItemEntity,
    modifier: Modifier = Modifier,
) {
    val catalogName = remember(item.colorCatalogId) {
        val id = item.renderingCatalogId
        ColorCatalogs.all.firstOrNull { it.id == id }?.name ?: id
    }
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surfaceVariant,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ArtworkPreview(
                item = item,
                fitArtwork = true,
                modifier = Modifier.size(Dimens.ddlEditorPreviewSize),
            )
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
            ) {
                if (item.renderHash != null) {
                    Text(
                        "F${item.renderHashShort}",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                Text(
                    catalogName,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (item.originalInput.isNotBlank()) {
                    Text(
                        item.originalInput,
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

/**
 * Enlarged side-by-side / stacked comparison dialog for a refinement candidate.
 */
@Composable
internal fun RefinementCandidateCompareDialog(
    parent: HistoryItemEntity?,
    candidate: RefinementCandidate,
    onSave: () -> Unit,
    onDismiss: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier.fillMaxSize().padding(Dimens.spaceL),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(Dimens.spaceL),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        candidate.label,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.weight(1f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    TextButton(onClick = onDismiss) { Text(strings.close) }
                }

                RefinementCandidateImage(
                    renderHash = candidate.renderHash,
                    svg = candidate.displaySvg,
                    modifier = Modifier.fillMaxWidth().aspectRatio(1f),
                )

                if (parent != null) {
                    HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    Text(
                        if (isEn) "Original work" else "元の作品",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    ArtworkPreview(
                        item = parent,
                        fitArtwork = true,
                        modifier = Modifier.fillMaxWidth().aspectRatio(1f),
                    )
                }

                if (candidate.saveState == RefinementSaveState.Unsaved) {
                    Button(
                        onClick = {
                            onSave()
                            onDismiss()
                        },
                        shape = RoundedCornerShape(Dimens.radiusPill),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(strings.save)
                    }
                }
            }
        }
    }
}
