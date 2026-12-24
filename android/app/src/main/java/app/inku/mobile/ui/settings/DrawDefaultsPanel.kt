package app.inku.mobile.ui.settings

import app.inku.mobile.ui.SettingsHeadingTitle
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.ui.DrawDefaultModelPickerSheet
import app.inku.mobile.ui.drawDefaultModelName
import app.inku.mobile.ui.resolvedDrawDefaultModel
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.pipeline.SketchMode
import app.inku.mobile.ui.positionLabel
import app.inku.mobile.ui.DrawRoute
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DrawDefaultsSettingsPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier,
    /** The phone draws one work at a time and leaves the batches' saved defaults alone. */
    purposes: List<DrawDefaultPurpose> = DrawDefaultPurpose.entries,
    header: @Composable () -> Unit = { DrawDefaultsHeader(viewModel) },
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    var purpose by remember { mutableStateOf(DrawDefaultPurpose.Describe) }
    val entry = state.drawDefaults.forPurpose(purpose)

    var catalogMenuOpen by remember { mutableStateOf(false) }
    var canvasMenuOpen by remember { mutableStateOf(false) }
    var modelMenuOpen by remember { mutableStateOf(false) }

    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        header()

        // One tab for each purpose
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            purposes.forEach { tab ->
                val isSelected = purpose == tab
                Surface(
                    shape = RoundedCornerShape(100),
                    color = if (isSelected) MaterialTheme.colorScheme.primaryContainer else LocalInkuColors.current.chipSurface,
                    border = BorderStroke(
                        Dimens.hairline,
                        if (isSelected) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline,
                    ),
                    modifier = Modifier
                        .semantics { selected = isSelected }
                        .clickable(role = Role.Tab) { purpose = tab },
                ) {
                    Text(
                        purposeLabel(tab, isEn),
                        modifier = Modifier.padding(horizontal = Dimens.spaceL, vertical = Dimens.spaceM),
                        style = MaterialTheme.typography.labelMedium,
                        color = if (isSelected) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }

        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
        ) {
            Column(
                modifier = Modifier.padding(Dimens.spaceL),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
            ) {
                if (!purpose.isImageBased) {
                    DefaultSegments(
                        title = strings.drawRouteHeading,
                        options = listOf(
                            DrawRoute.ReadAndDraw to strings.drawRouteWords,
                            DrawRoute.Stages to strings.drawRoutePlan,
                        ),
                        value = entry.drawRoute,
                    ) { route ->
                        viewModel.updateDrawDefault(purpose, entry.copy(drawRoute = route))
                    }

                    DefaultSwitchRow(
                        title = strings.drawSketch,
                        checked = entry.sketchMode == SketchMode.On,
                        onCheckedChange = { on ->
                            viewModel.updateDrawDefault(
                                purpose,
                                entry.copy(sketchMode = if (on) SketchMode.On else SketchMode.Off),
                            )
                        },
                    )

                    DefaultSwitchRow(
                        title = strings.drawCompositionSwitch,
                        checked = entry.drawRoute == DrawRoute.Stages || entry.descriptionComposition,
                        enabled = entry.drawRoute != DrawRoute.Stages,
                        onCheckedChange = { on ->
                            viewModel.updateDrawDefault(purpose, entry.copy(descriptionComposition = on))
                        },
                    )

                    // The process words (P9, 2026-12-06): set only here, for
                    // the two tabs that draw from words.
                    DefaultSwitchRow(
                        title = strings.drawKoteiSwitch,
                        checked = entry.kotei,
                        onCheckedChange = { on ->
                            viewModel.updateDrawDefault(purpose, entry.copy(kotei = on))
                        },
                    )
                    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                        DefaultSegments(
                            title = strings.positionNotation,
                            options = PositionNotation.entries.map { it to it.positionLabel(strings) },
                            value = entry.placement,
                        ) { notation ->
                            viewModel.updateDrawDefault(purpose, entry.copy(placement = notation))
                        }
                        Text(strings.positionHelp, style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }

                DefaultSwitchRow(
                    title = strings.wildToggle,
                    checked = entry.renderWild,
                    onCheckedChange = { on ->
                        viewModel.updateDrawDefault(purpose, entry.copy(renderWild = on))
                    },
                )

                // Color catalog selector
                Box {
                    DefaultPickerRow(
                        label = strings.conditionCatalog,
                        value = catalogDisplayName(entry.catalogId, strings.colorCatalogAuto),
                        action = strings.conditionChange,
                        onClick = { catalogMenuOpen = true },
                    )
                    DropdownMenu(expanded = catalogMenuOpen, onDismissRequest = { catalogMenuOpen = false }) {
                        DropdownMenuItem(
                            text = { Text(strings.colorCatalogAuto) },
                            onClick = {
                                catalogMenuOpen = false
                                viewModel.updateDrawDefault(purpose, entry.copy(catalogId = CatalogSelection.AUTO_ID))
                            },
                        )
                        ColorCatalogs.all.forEach { cat ->
                            DropdownMenuItem(
                                text = { Text(cat.name) },
                                onClick = {
                                    catalogMenuOpen = false
                                    viewModel.updateDrawDefault(purpose, entry.copy(catalogId = cat.id))
                                },
                            )
                        }
                    }
                }

                // Canvas selector
                Box {
                    DefaultPickerRow(
                        label = strings.conditionCanvas,
                        value = canvasDisplayName(entry.canvasAspect, isEn),
                        action = strings.conditionChange,
                        onClick = { canvasMenuOpen = true },
                    )
                    DropdownMenu(expanded = canvasMenuOpen, onDismissRequest = { canvasMenuOpen = false }) {
                        if (purpose.isImageBased) {
                            DropdownMenuItem(
                                text = { Text(if (isEn) "Match image" else "画像に合わせる") },
                                onClick = {
                                    canvasMenuOpen = false
                                    viewModel.updateDrawDefault(purpose, entry.copy(canvasAspect = IMAGE_CANVAS_MATCH_ID))
                                },
                            )
                        }
                        CanvasAspects.all.forEach { aspect ->
                            DropdownMenuItem(
                                text = { Text("${aspect.label} (${aspect.ratioLabel})") },
                                onClick = {
                                    canvasMenuOpen = false
                                    viewModel.updateDrawDefault(purpose, entry.copy(canvasAspect = aspect.id))
                                },
                            )
                        }
                    }
                }

                // Model row, as the iPhone's: the name it draws with, opening
                // the model sheet (author 2026-11-27: "iphone版に寄せて").
                DefaultModelRow(
                    label = if (purpose.isImageBased) strings.drawDefaultsVisionModel else strings.drawDefaultsDrawingModel,
                    value = drawDefaultModelName(state, purpose),
                    onClick = { modelMenuOpen = true },
                )
                if (modelMenuOpen) {
                    DrawDefaultModelPickerSheet(
                        state = state,
                        purpose = if (purpose.isImageBased) "vision" else "llm",
                        initialModelId = resolvedDrawDefaultModel(state, purpose).orEmpty(),
                        onConfirm = { modelId ->
                            modelMenuOpen = false
                            viewModel.updateDrawDefault(purpose, entry.copy(modelId = modelId))
                        },
                        onDismiss = { modelMenuOpen = false },
                    )
                }

                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    OutlinedButton(
                        onClick = { viewModel.resetDrawDefault(purpose) },
                        shape = RoundedCornerShape(Dimens.radiusCard),
                    ) {
                        Text(strings.restoreDefaults, style = MaterialTheme.typography.labelMedium)
                    }
                }
            }
        }
    }
}

@Composable
private fun DrawDefaultsHeader(viewModel: InkuViewModel) {
    val isEn = LocalUiLanguage.current.isEnglish
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = Dimens.spaceXs),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Surface(
            shape = RoundedCornerShape(100),
            color = LocalInkuColors.current.chipSurface,
            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            modifier = Modifier.clickable { viewModel.setSettingsPane(SettingsPane.Home) },
        ) {
            Text(
                "‹",
                modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                style = MaterialTheme.typography.titleMedium,
            )
        }
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
            SettingsHeadingTitle(SettingsPane.DrawDefaults, if (isEn) "Drawing defaults" else "描くときのデフォルト")
            Text(
                if (isEn) "Saved immediately and applied to new works and camera shots" else "即時保存され、新規作成やカメラ撮影に反映されます",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun <T> DefaultSegments(
    title: String,
    options: List<Pair<T, String>>,
    value: T,
    onSelect: (T) -> Unit,
) {
    val shape = RoundedCornerShape(Dimens.radiusCard)
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        Text(title, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .selectableGroup()
                .border(Dimens.hairline, MaterialTheme.colorScheme.outlineVariant, shape)
                .padding(Dimens.spaceXs),
        ) {
            options.forEach { (option, label) ->
                val isSelected = value == option
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .background(if (isSelected) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent, shape)
                        .selectable(selected = isSelected, role = Role.RadioButton) { onSelect(option) }
                        .padding(Dimens.spaceM),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(label, style = MaterialTheme.typography.labelMedium, textAlign = TextAlign.Center)
                }
            }
        }
    }
}

@Composable
private fun DefaultSwitchRow(
    title: String,
    checked: Boolean,
    enabled: Boolean = true,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(
            title,
            style = MaterialTheme.typography.bodyMedium,
            color = if (enabled) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.weight(1f),
        )
        Switch(checked = checked, onCheckedChange = onCheckedChange, enabled = enabled)
    }
}

/** The iPhone's model row: the label, the model's name in up to two lines, and a chevron. */
@Composable
private fun DefaultModelRow(
    label: String,
    value: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onClick).padding(vertical = Dimens.spaceM),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(label, style = MaterialTheme.typography.bodyMedium)
        Text(
            value,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.End,
            modifier = Modifier.weight(1f),
        )
        Text("›", style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun DefaultPickerRow(
    label: String,
    value: String,
    action: String,
    onClick: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onClick) { Text(action) }
        }
        Text(value, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

private fun purposeLabel(purpose: DrawDefaultPurpose, isEn: Boolean): String = when (purpose) {
    DrawDefaultPurpose.Describe -> if (isEn) "Description" else "記述"
    DrawDefaultPurpose.Image -> if (isEn) "Image" else "画像"
    DrawDefaultPurpose.BatchText -> if (isEn) "Text batch" else "記述バッチ"
    DrawDefaultPurpose.BatchImage -> if (isEn) "Image folder" else "画像フォルダ"
}

private fun catalogDisplayName(catalogId: String, autoLabel: String): String {
    if (catalogId == CatalogSelection.AUTO_ID) return autoLabel
    return ColorCatalogs.all.firstOrNull { it.id == catalogId }?.name ?: catalogId
}

internal fun canvasDisplayName(canvasAspect: String, isEn: Boolean): String {
    if (canvasAspect == IMAGE_CANVAS_MATCH_ID) return if (isEn) "Match image" else "画像に合わせる"
    return CanvasAspects.labelFor(canvasAspect)
}
