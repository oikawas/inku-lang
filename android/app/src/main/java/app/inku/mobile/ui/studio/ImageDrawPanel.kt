package app.inku.mobile.ui.studio

import app.inku.mobile.ui.icons.IconBeside
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.settings.IMAGE_CANVAS_MATCH_ID
import app.inku.mobile.ui.settings.canvasDisplayName
import app.inku.mobile.ui.settings.publishedModelIds
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors

@Composable
internal fun ImageDrawPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val photoPickerLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri ->
        if (uri != null) viewModel.selectImageFromUri(uri)
    }
    val filePickerLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) viewModel.selectImageFromUri(uri)
    }

    var canvasMenuOpen by remember { mutableStateOf(false) }
    var catalogMenuOpen by remember { mutableStateOf(false) }
    var modelMenuOpen by remember { mutableStateOf(false) }

    val publishedModels = remember(state.providerSettings) {
        publishedModelIds(state.providerSettings)
    }
    val previewBitmap = remember(state.imageTabSelection?.id) {
        viewModel.imageTabPreviewBitmap()
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        // Source picker buttons
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            OutlinedButton(
                onClick = {
                    photoPickerLauncher.launch(
                        PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                    )
                },
                enabled = !state.isRunning && !state.imageTabLoading,
                shape = RoundedCornerShape(Dimens.radiusCard),
                modifier = Modifier.weight(1f).heightIn(min = Dimens.buttonHeightSmall),
            ) {
                IconBeside("btn-choose-image") { Text(if (isEn) "Choose photo" else "写真を選ぶ", maxLines = 1) }
            }
            OutlinedButton(
                onClick = { filePickerLauncher.launch(arrayOf("image/*")) },
                enabled = !state.isRunning && !state.imageTabLoading,
                shape = RoundedCornerShape(Dimens.radiusCard),
                modifier = Modifier.weight(1f).heightIn(min = Dimens.buttonHeightSmall),
            ) {
                IconBeside("btn-choose-image") { Text(if (isEn) "Choose file" else "ファイルを選ぶ", maxLines = 1) }
            }
        }

        // Selected image preview card
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
        ) {
            val selection = state.imageTabSelection
            if (state.imageTabLoading) {
                Box(
                    modifier = Modifier.fillMaxWidth().padding(Dimens.spaceXl),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator()
                }
            } else if (selection == null) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(Dimens.spaceL),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                ) {
                    Text(
                        if (isEn) "No image selected" else "画像が選ばれていません",
                        style = MaterialTheme.typography.titleSmall,
                    )
                    Text(
                        if (isEn) {
                            "Pick a photo or image file, or tap Camera from the library. Original photos are not stored in the app."
                        } else {
                            "写真や画像ファイルを選ぶか、ライブラリのカメラから撮影できます。元写真はアプリ内に保存しません。"
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            } else {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    if (previewBitmap != null) {
                        val ratio = (selection.sentWidth.toFloat() / selection.sentHeight.coerceAtLeast(1).toFloat())
                            .coerceIn(0.5f, 2.0f)
                        Image(
                            bitmap = previewBitmap.asImageBitmap(),
                            contentDescription = if (isEn) "Selected image" else "選んだ画像",
                            contentScale = ContentScale.Crop,
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(max = Dimens.demoPreviewMaxHeight)
                                .aspectRatio(ratio)
                                .clip(RoundedCornerShape(Dimens.radiusCard))
                                .background(MaterialTheme.colorScheme.surfaceVariant),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                "${selection.originalWidth} × ${selection.originalHeight} → ${selection.sentWidth} × ${selection.sentHeight}",
                                style = MaterialTheme.typography.labelMedium,
                            )
                            Text(
                                if (isEn) {
                                    "Nearest canvas: ${CanvasAspects.labelFor(selection.nearestFormatId)}"
                                } else {
                                    "画像に近いキャンバス: ${CanvasAspects.labelFor(selection.nearestFormatId)}"
                                },
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        TextButton(
                            onClick = viewModel::clearImageTabSelection,
                            enabled = !state.isRunning,
                        ) {
                            Text(if (isEn) "Clear" else "クリア")
                        }
                    }
                }
            }
        }

        // Provenance note (editable)
        OutlinedTextField(
            value = state.imageTabProvenance,
            onValueChange = viewModel::setImageTabProvenance,
            enabled = !state.isRunning,
            label = { Text(if (isEn) "Source note (optional)" else "来歴メモ（任意）") },
            placeholder = { Text(if (isEn) "e.g., Morning window light" else "例：朝の窓辺") },
            // Two lines when a picture's name and Exif fill it (Swift and the Web wrap the note).
            minLines = 2,
            maxLines = 5,
            modifier = Modifier.fillMaxWidth(),
        )

        // Conditions
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
        ) {
            Column(
                modifier = Modifier.padding(Dimens.spaceM),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(strings.nextDrawConditions, style = MaterialTheme.typography.titleSmall)

                // Model picker
                Box {
                    // The tab's own choice, else the image drawing default; "Not set"
                    // when this device has no model that default can read with.
                    val effectiveModel = state.imageTabModelId.ifBlank {
                        app.inku.mobile.ui.drawDefaultModelName(state, app.inku.mobile.ui.settings.DrawDefaultPurpose.Image)
                    }
                    ImageConditionRow(
                        icon = "drawing-model",
                        label = if (isEn) "Vision model" else "Visionモデル",
                        value = effectiveModel,
                        action = strings.conditionChange,
                        enabled = !state.isRunning,
                        onClick = { modelMenuOpen = true },
                    )
                    DropdownMenu(expanded = modelMenuOpen, onDismissRequest = { modelMenuOpen = false }) {
                        DropdownMenuItem(
                            // An empty choice follows the image drawing default, not the studio's model.
                            text = { Text(if (isEn) "Drawing default" else "描くときのデフォルト") },
                            onClick = {
                                modelMenuOpen = false
                                viewModel.setImageTabModelId("")
                            },
                        )
                        publishedModels.forEach { modelId ->
                            DropdownMenuItem(
                                text = { Text(modelId, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                onClick = {
                                    modelMenuOpen = false
                                    viewModel.setImageTabModelId(modelId)
                                },
                            )
                        }
                    }
                }

                // Catalog picker
                Box {
                    val catalogLabel = if (state.imageTabCatalogId == CatalogSelection.AUTO_ID) {
                        strings.colorCatalogAuto
                    } else {
                        ColorCatalogs.all.firstOrNull { it.id == state.imageTabCatalogId }?.name ?: state.imageTabCatalogId
                    }
                    ImageConditionRow(
                        icon = "color-catalog",
                        label = strings.conditionCatalog,
                        value = catalogLabel,
                        action = strings.conditionChange,
                        enabled = !state.isRunning,
                        onClick = { catalogMenuOpen = true },
                    )
                    DropdownMenu(expanded = catalogMenuOpen, onDismissRequest = { catalogMenuOpen = false }) {
                        DropdownMenuItem(
                            text = { Text(strings.colorCatalogAuto) },
                            onClick = {
                                catalogMenuOpen = false
                                viewModel.setImageTabCatalogId(CatalogSelection.AUTO_ID)
                            },
                        )
                        ColorCatalogs.all.forEach { cat ->
                            DropdownMenuItem(
                                text = { Text(cat.name) },
                                onClick = {
                                    catalogMenuOpen = false
                                    viewModel.setImageTabCatalogId(cat.id)
                                },
                            )
                        }
                    }
                }

                // Canvas picker ("Match image" + aspects)
                Box {
                    ImageConditionRow(
                        icon = "canvas",
                        label = strings.conditionCanvas,
                        value = canvasDisplayName(state.imageTabCanvasAspect, isEn),
                        action = strings.conditionChange,
                        enabled = !state.isRunning,
                        onClick = { canvasMenuOpen = true },
                    )
                    DropdownMenu(expanded = canvasMenuOpen, onDismissRequest = { canvasMenuOpen = false }) {
                        DropdownMenuItem(
                            text = { Text(if (isEn) "Match image" else "画像に合わせる") },
                            onClick = {
                                canvasMenuOpen = false
                                viewModel.setImageTabCanvasAspect(IMAGE_CANVAS_MATCH_ID)
                            },
                        )
                        CanvasAspects.all.forEach { aspect ->
                            DropdownMenuItem(
                                text = { Text("${aspect.label} (${aspect.ratioLabel})") },
                                onClick = {
                                    canvasMenuOpen = false
                                    viewModel.setImageTabCanvasAspect(aspect.id)
                                },
                            )
                        }
                    }
                }
            }
        }

        // Draw button
        Button(
            onClick = viewModel::requestDrawFromImage,
            enabled = state.imageTabSelection != null && !state.isRunning && !state.imageTabLoading,
            shape = RoundedCornerShape(Dimens.radiusPill),
            modifier = Modifier.fillMaxWidth().height(Dimens.buttonHeightLarge),
        ) {
            Text(
                if (isEn) "Draw from image" else "画像から描く",
                style = MaterialTheme.typography.titleMedium,
            )
        }
    }
}

@Composable
private fun ImageConditionRow(
    icon: String,
    label: String,
    value: String,
    action: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            val labelColor = MaterialTheme.colorScheme.onSurfaceVariant
            IconBeside(icon, tint = labelColor) { Text(label, style = MaterialTheme.typography.labelMedium, color = labelColor) }
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onClick, enabled = enabled) { IconBeside("btn-change") { Text(action) } }
        }
        Text(value, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
