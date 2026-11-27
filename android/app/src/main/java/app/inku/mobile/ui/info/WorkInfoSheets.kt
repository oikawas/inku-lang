package app.inku.mobile.ui.info

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.renderingCanvasAspect
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.ui.ArtworkPreview
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import java.text.DateFormat
import java.util.Date
import org.json.JSONObject

enum class GenerationInfoTab {
    Details,
    Prompt,
    ScoreJson,
}

data class WorkExtraMetrics(
    val svgByteLength: Int,
    val scoreVersion: String?,
    val appBuild: String,
    val totalTokens: Int?,
    val originSummary: String?,
    /** The saved `output_limits`: stages whose answer was cut at the output limit (2026-11-27). */
    val outputLimits: JSONObject? = null,
)

/** The stages in the order a work calls them, named as Web's generation information names them. */
private val OUTPUT_LIMIT_STAGES = listOf(
    "read_and_draw" to ("言葉で描く" to "In words"),
    "image" to ("画像から書く" to "Written from a picture"),
    "stage1" to ("型を埋める・写生・色カタログ" to "Fill the plan, sketch from life and color catalog"),
    "composition" to ("構図の読み" to "Composition reading"),
    "laws" to ("法則" to "Laws"),
    "colors" to ("配色" to "Colors"),
    "stage2" to ("補完" to "Completion"),
)

/**
 * Web's "Output limit" row: each stage with an answer cut at the output limit,
 * and the sends made again with less thinking (2026-11-27).
 */
internal fun outputLimitText(limits: JSONObject, isEn: Boolean): String {
    val known = OUTPUT_LIMIT_STAGES.map { it.first }
    val stages = known.filter { limits.has(it) } + limits.keys().asSequence().filter { it !in known }.sorted()
    return stages.mapNotNull { stage ->
        val entry = limits.optJSONObject(stage) ?: return@mapNotNull null
        val cuts = entry.optInt("output_limit_cuts", 0).takeIf { it > 0 } ?: return@mapNotNull null
        val reduced = entry.optInt("reduced_sends", 0)
        val name = OUTPUT_LIMIT_STAGES.firstOrNull { it.first == stage }?.second?.let { if (isEn) it.second else it.first } ?: stage
        if (isEn) "$name: cut $cuts ${if (cuts == 1) "time" else "times"}" +
            (if (reduced > 0) ", sent again with less thinking $reduced ${if (reduced == 1) "time" else "times"}" else "")
        else "$name：$cuts 回切れた" + (if (reduced > 0) "、思考を浅くして $reduced 回送り直した" else "")
    }.joinToString(if (isEn) "; " else "。")
}

fun formatByteSize(bytes: Int): String = when {
    bytes <= 0 -> "0 B"
    bytes < 1024 -> "$bytes B"
    bytes < 1024 * 1024 -> String.format(java.util.Locale.US, "%.1f KB", bytes / 1024.0)
    else -> String.format(java.util.Locale.US, "%.2f MB", bytes / (1024.0 * 1024.0))
}

fun extractWorkExtraMetrics(item: HistoryItemEntity): WorkExtraMetrics {
    val svgBytes = item.displaySvg.toByteArray(Charsets.UTF_8).size
    val meta = runCatching { JSONObject(item.renderMetadataJson) }.getOrNull()
    val score = runCatching { JSONObject(item.scoreJson) }.getOrNull()
    val tokenMeta = runCatching { item.tokenMetadataJson?.let(::JSONObject) }.getOrNull()
    val scoreVersion = score?.optString("schema")?.takeIf { it.isNotBlank() }
        ?: score?.optString("version")?.takeIf { it.isNotBlank() }
        ?: meta?.optString("score_version")?.takeIf { it.isNotBlank() }
    val usage = tokenMeta ?: meta?.optJSONObject("usage") ?: meta?.optJSONObject("token_usage")
    val tokens = usage?.let { u ->
        val total = u.optInt("total_tokens", -1)
        if (total >= 0) total else {
            val inp = u.optInt("input_tokens", -1)
            val out = u.optInt("output_tokens", -1)
            if (inp >= 0 && out >= 0) inp + out else null
        }
    }
    val origin = meta?.optJSONObject("input_provenance")?.optString("origin")?.takeIf { it.isNotBlank() }
        ?: if (item.originalInput.isNotBlank()) "description" else "ddl"
    val build = "${BuildConfig.VERSION_NAME} (${BuildConfig.BUILD_NUMBER})"
    return WorkExtraMetrics(
        svgByteLength = svgBytes,
        scoreVersion = scoreVersion,
        appBuild = build,
        totalTokens = tokens,
        originSummary = origin,
        outputLimits = meta?.optJSONObject("output_limits")?.takeIf { limits ->
            limits.keys().asSequence().any { (limits.optJSONObject(it)?.optInt("output_limit_cuts", 0) ?: 0) > 0 }
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun WorkInfoSheet(
    item: HistoryItemEntity,
    viewModel: InkuViewModel,
    onOpenGenerationInfo: () -> Unit,
    onDismiss: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val clipboard = LocalClipboardManager.current
    val annotation by remember(item.id) { viewModel.observeWorkAnnotation(item.id) }.collectAsState(initial = null)
    var noteDraft by remember(item.id) { mutableStateOf("") }
    var forRevisionDraft by remember(item.id) { mutableStateOf(false) }
    var annotationSavedNotice by remember(item.id) { mutableStateOf(false) }
    LaunchedEffect(annotation?.historyId, annotation?.updatedAt) {
        noteDraft = annotation?.note.orEmpty()
        forRevisionDraft = annotation?.forRevision ?: false
    }
    val metrics = remember(item.id, item.renderMetadataJson, item.scoreJson) {
        extractWorkExtraMetrics(item)
    }
    val createdText = remember(item.createdAt) {
        DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(item.createdAt))
    }
    val catalogName = remember(item.colorCatalogId) {
        val id = item.renderingCatalogId
        ColorCatalogs.all.firstOrNull { it.id == id }?.name ?: id
    }
    val canvasLabel = remember(item.canvasAspect) {
        CanvasAspects.labelFor(item.renderingCanvasAspect)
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
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(
                    if (isEn) "Work info" else "作品情報",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onDismiss) { Text(strings.close) }
            }

            // Summary card with thumbnail
            Surface(
                modifier = Modifier.fillMaxWidth(),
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
                        modifier = Modifier.size(Dimens.lineageThumbSize),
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
                            createdText,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(
                            "$canvasLabel · $catalogName",
                            style = MaterialTheme.typography.bodySmall,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        item.stage1Model?.takeIf { it.isNotBlank() }?.let { model ->
                            Text(
                                model,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }

            // Description preview
            if (item.originalInput.isNotBlank()) {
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
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                strings.description,
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Spacer(Modifier.weight(1f))
                            TextButton(onClick = { clipboard.setText(AnnotatedString(item.originalInput)) }) {
                                Text(strings.copy)
                            }
                        }
                        Text(item.originalInput, style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }

            // Annotation: comment & revision mark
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
                    Text(
                        if (isEn) "Comment & revision mark" else "コメント・推敲の印",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    OutlinedTextField(
                        value = noteDraft,
                        onValueChange = {
                            noteDraft = it.take(app.inku.mobile.data.db.WORK_ANNOTATION_MAX_LENGTH)
                            annotationSavedNotice = false
                        },
                        label = { Text(if (isEn) "Comment (up to 240 chars)" else "コメント（最大240文字）") },
                        minLines = 2,
                        maxLines = 4,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            if (isEn) "Mark for revision" else "推敲の印を付ける",
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.weight(1f),
                        )
                        Switch(
                            checked = forRevisionDraft,
                            onCheckedChange = { checked ->
                                forRevisionDraft = checked
                                annotationSavedNotice = false
                                viewModel.saveWorkAnnotation(item.id, noteDraft, checked)
                            },
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (annotationSavedNotice) {
                            Text(
                                strings.saved,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                        Spacer(Modifier.weight(1f))
                        TextButton(
                            onClick = {
                                viewModel.saveWorkAnnotation(item.id, noteDraft, forRevisionDraft)
                                annotationSavedNotice = true
                            },
                        ) {
                            Text(strings.save)
                        }
                    }
                }
            }

            // Technical metrics summary
            GenerationInfoExtrasCard(metrics = metrics)

            HorizontalDivider(color = LocalInkuColors.current.cardHairline)

            Button(
                onClick = {
                    onDismiss()
                    onOpenGenerationInfo()
                },
                shape = RoundedCornerShape(Dimens.radiusPill),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    if (isEn) "Open provenance (Details / Prompt / Score JSON)" else "生成情報を開く（詳細 / プロンプト / Score JSON）",
                )
            }
        }
    }
}

@Composable
internal fun GenerationInfoExtrasCard(metrics: WorkExtraMetrics) {
    val isEn = LocalUiLanguage.current.isEnglish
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
            MetricRow(if (isEn) "SVG size" else "SVG サイズ", formatByteSize(metrics.svgByteLength))
            metrics.scoreVersion?.let { MetricRow("Score version", it) }
            MetricRow("Build", metrics.appBuild)
            metrics.totalTokens?.let { MetricRow("Tokens", it.toString()) }
            metrics.outputLimits?.let { MetricRow(if (isEn) "Output limit" else "出力の上限", outputLimitText(it, isEn)) }
            metrics.originSummary?.let { MetricRow(if (isEn) "Origin" else "由来", it) }
        }
    }
}

@Composable
private fun MetricRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(
            label,
            modifier = Modifier.weight(0.42f),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            value,
            modifier = Modifier.weight(0.58f),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
    }
}
