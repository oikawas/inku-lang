package app.inku.mobile.ui.settings

import app.inku.mobile.ui.SettingsHeadingTitle
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.info.GenerationInfoExtrasCard
import app.inku.mobile.ui.info.extractWorkExtraMetrics
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import java.text.DateFormat
import java.util.Date

internal const val DRAWING_LOG_MAX_ITEMS = 100

internal fun recentDrawingLogItems(items: List<HistoryListItem>): List<HistoryListItem> =
    items.sortedByDescending { it.createdAt }.take(DRAWING_LOG_MAX_ITEMS)

internal fun formatElapsedMillis(ms: Long?): String {
    if (ms == null || ms < 0L) return "-"
    return if (ms < 1000L) "${ms}ms" else String.format(java.util.Locale.US, "%.1fs", ms / 1000.0)
}

@Composable
private fun DrawingLogHeader(viewModel: InkuViewModel, count: Int) {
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
            SettingsHeadingTitle(SettingsPane.DrawingLog, if (isEn) "Drawing log" else "描画ログ")
            Text(
                if (isEn) "Latest ${count} of up to $DRAWING_LOG_MAX_ITEMS runs" else "直近 ${count} 件（最大 ${DRAWING_LOG_MAX_ITEMS} 件）",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
internal fun DrawingLogSettingsPanel(
    state: InkuUiState,
    viewModel: InkuViewModel,
    modifier: Modifier = Modifier,
    /** Given the number of entries. */
    header: @Composable (Int) -> Unit = { DrawingLogHeader(viewModel, it) },
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val history by viewModel.historyItems.collectAsState()
    val entries = remember(history) { recentDrawingLogItems(history) }
    var selectedItemId by remember { mutableStateOf<String?>(null) }

    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Dimens.spaceXs),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        header(entries.size)

        if (entries.isEmpty()) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(Dimens.radiusCard),
                color = MaterialTheme.colorScheme.surface,
                border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            ) {
                Text(
                    if (isEn) "No recorded drawings yet." else "描画ログはまだありません。",
                    modifier = Modifier.padding(Dimens.spaceL),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        } else {
            entries.forEach { entry ->
                DrawingLogRow(entry = entry, onClick = { selectedItemId = entry.id })
            }
        }
    }

    selectedItemId?.let { id ->
        DrawingLogDetailSheet(
            historyId = id,
            viewModel = viewModel,
            onDismiss = { selectedItemId = null },
        )
    }
}

@Composable
private fun DrawingLogRow(
    entry: HistoryListItem,
    onClick: () -> Unit,
) {
    val dateText = remember(entry.createdAt) {
        DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(entry.createdAt))
    }
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(
                    if (entry.renderHash != null) "F${entry.renderHashShort}" else entry.id.take(8),
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    dateText,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.weight(1f))
                entry.stage1Model?.takeIf { it.isNotBlank() }?.let { model ->
                    Text(
                        model.substringAfter(':'),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (entry.originalInput.isNotBlank()) {
                Text(
                    entry.originalInput,
                    style = MaterialTheme.typography.bodySmall,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DrawingLogDetailSheet(
    historyId: String,
    viewModel: InkuViewModel,
    onDismiss: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val clipboard = LocalClipboardManager.current
    val entity by produceState<HistoryItemEntity?>(null, historyId) {
        value = viewModel.loadHistoryEntity(historyId)
    }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    if (isEn) "Run details" else "描画ログ詳細",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onDismiss) { Text(strings.close) }
            }

            val item = entity
            if (item == null) {
                CircularProgressIndicator()
            } else {
                val metrics = remember(item.id, item.renderMetadataJson, item.scoreJson) {
                    extractWorkExtraMetrics(item)
                }
                val dateText = remember(item.createdAt) {
                    DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.MEDIUM).format(Date(item.createdAt))
                }
                val catalogName = remember(item.colorCatalogId) {
                    val id = item.renderingCatalogId
                    ColorCatalogs.all.firstOrNull { it.id == id }?.name ?: id
                }
                val canvasLabel = remember(item.canvasAspect) {
                    CanvasAspects.labelFor(item.renderingCanvasAspect)
                }

                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(Dimens.radiusCard),
                    color = MaterialTheme.colorScheme.surface,
                    border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                        verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                    ) {
                        LogDetailRow(if (isEn) "Work ID" else "作品 ID", item.id)
                        if (item.renderHash != null) {
                            LogDetailRow(if (isEn) "Hash" else "ハッシュ", "F${item.renderHashShort}")
                        }
                        LogDetailRow(if (isEn) "Created" else "作成日時", dateText)
                        LogDetailRow(if (isEn) "Elapsed" else "処理時間", formatElapsedMillis(item.elapsedMs))
                        LogDetailRow(if (isEn) "Stage 1 model" else "指示書モデル", item.stage1Model ?: "-")
                        LogDetailRow(if (isEn) "Stage 2 model" else "補完モデル", item.stage2Model ?: "-")
                        LogDetailRow(strings.conditionCatalog, catalogName)
                        LogDetailRow(strings.conditionCanvas, canvasLabel)
                    }
                }

                val tokenDetail by viewModel.generationInfoTokenDetail.collectAsState()
                GenerationInfoExtrasCard(metrics = metrics, tokenDetail = tokenDetail)

                HorizontalDivider(color = LocalInkuColors.current.cardHairline)

                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    TextButton(onClick = { clipboard.setText(AnnotatedString(item.id)) }) {
                        Text(if (isEn) "Copy Work ID" else "作品 ID をコピー")
                    }
                }
            }
        }
    }
}

@Composable
private fun LogDetailRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(
            label,
            modifier = Modifier.weight(0.38f),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            value,
            modifier = Modifier.weight(0.62f),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
    }
}
