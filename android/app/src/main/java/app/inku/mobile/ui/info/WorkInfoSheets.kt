package app.inku.mobile.ui.info

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import org.json.JSONObject

data class WorkExtraMetrics(
    val svgByteLength: Int,
    val scoreVersion: String?,
    val appBuild: String,
    val totalTokens: Int?,
    val originSummary: String?,
    /**
     * The stages with an answer cut at the output limit, in the rows' order:
     * from the saved `provider_usage`, or from `output_limits` on a work saved
     * between 2026-11-27 and I-762.
     */
    val outputLimits: List<OutputLimitRow> = emptyList(),
    /**
     * Whether the work keeps its token record (`tokens_in`/`tokens_out` and
     * `provider_usage`, I-762). A work drawn before has neither: its total
     * reads `- / -` and it has no step or thinking-level row, as on the Web.
     */
    val tokensRecorded: Boolean = false,
    val tokensIn: Long? = null,
    val tokensOut: Long? = null,
    /** The stages that sent, in Web's order, for the per-step rows. */
    val tokenStages: List<TokenStageRow> = emptyList(),
)

/** One stage's sends, as the work keeps them (`provider_usage`, Web's `ProviderStageUsage`). */
data class ProviderStageUsage(
    val sends: Int,
    val unreportedSends: Int,
    val inputTokens: Long?,
    val outputTokens: Long?,
    val cachedInputTokens: Long?,
    val outputLimitCuts: Int? = null,
    val reducedSends: Int? = null,
    val thinkingSent: List<String>? = null,
)

data class TokenStageRow(val stage: String, val usage: ProviderStageUsage)

/** A stage whose answer was cut at the output limit, and the retries sent with reduced thinking. */
data class OutputLimitRow(val stage: String, val cuts: Int, val reduced: Int)

/**
 * The stages in the order a work calls them, by the name the server times
 * them under, named as Web's generation information names them
 * (`generation-info-tokens.ts` `TOKEN_STAGES`, `ja.ts`/`en.ts`).
 */
private val TOKEN_STAGES = listOf(
    "read_and_draw" to ("言葉で描く" to "In words"),
    "image" to ("画像から書く" to "Written from a picture"),
    "stage1" to ("型を埋める・写生・色カタログ" to "Fill the plan, sketch from life and color catalog"),
    "composition" to ("構図の読み" to "Composition reading"),
    "laws" to ("法則" to "Laws"),
    "colors" to ("配色" to "Colors"),
    "stage2" to ("補完" to "Completion"),
)

/** The name of a stage's row; a stage the server adds later shows its own name. */
internal fun tokenStageLabel(stage: String, isEn: Boolean): String =
    TOKEN_STAGES.firstOrNull { it.first == stage }?.second?.let { if (isEn) it.second else it.first } ?: stage

private fun JSONObject.countOrNull(name: String): Long? =
    if (isNull(name)) null else (opt(name) as? Number)?.toLong()

private fun stageUsage(entry: JSONObject): ProviderStageUsage = ProviderStageUsage(
    sends = entry.optInt("sends", 0),
    unreportedSends = entry.optInt("unreported_sends", 0),
    inputTokens = entry.countOrNull("input_tokens"),
    outputTokens = entry.countOrNull("output_tokens"),
    cachedInputTokens = entry.countOrNull("cached_input_tokens"),
    outputLimitCuts = if (entry.has("output_limit_cuts")) entry.optInt("output_limit_cuts", 0) else null,
    reducedSends = if (entry.has("reduced_sends")) entry.optInt("reduced_sends", 0) else null,
    thinkingSent = entry.optJSONArray("thinking_sent")?.let { list -> (0 until list.length()).map { list.optString(it) } },
)

/**
 * Web's `tokenStageRows`: the stages that sent, known stages first in call
 * order, then any other by name. Stage 1, the sketch and the color catalog
 * share one row, their counts added and their thinking levels joined without
 * repeats. [requireSends] false reads an older `output_limits`, which kept no
 * count of sends.
 */
internal fun tokenStageRows(record: JSONObject?, requireSends: Boolean = true): List<TokenStageRow> {
    if (record == null) return emptyList()
    val stages = record.keys().asSequence().mapNotNull { name -> record.optJSONObject(name)?.let { name to stageUsage(it) } }.toMap()
    val combined = listOf("stage1", "sketch", "catalog").mapNotNull { stages[it] }
    fun sumNullable(value: (ProviderStageUsage) -> Long?): Long? =
        combined.mapNotNull(value).takeIf { it.isNotEmpty() }?.sum()
    val stage1 = when (combined.size) {
        0 -> null
        1 -> combined.single()
        else -> ProviderStageUsage(
            sends = combined.sumOf { it.sends },
            unreportedSends = combined.sumOf { it.unreportedSends },
            inputTokens = sumNullable { it.inputTokens },
            outputTokens = sumNullable { it.outputTokens },
            cachedInputTokens = sumNullable { it.cachedInputTokens },
            outputLimitCuts = if (combined.any { it.outputLimitCuts != null }) combined.sumOf { it.outputLimitCuts ?: 0 } else null,
            reducedSends = if (combined.any { it.reducedSends != null }) combined.sumOf { it.reducedSends ?: 0 } else null,
            thinkingSent = if (combined.any { it.thinkingSent != null }) combined.flatMap { it.thinkingSent.orEmpty() }.distinct() else null,
        )
    }
    val display = stages - "sketch" - "catalog" - "stage1" + (stage1?.let { mapOf("stage1" to it) } ?: emptyMap())
    val known = TOKEN_STAGES.map { it.first }
    val names = known.filter { it in display } + display.keys.filter { it !in known }.sorted()
    return names.map { TokenStageRow(it, display.getValue(it)) }.filter { !requireSends || it.usage.sends > 0 }
}

/**
 * Web's `outputLimitRows`: the stages with an answer cut at the output limit,
 * in the rows' order. Shown whatever the token detail choice (2026-11-27).
 */
internal fun outputLimitRows(record: JSONObject?, requireSends: Boolean = true): List<OutputLimitRow> =
    tokenStageRows(record, requireSends)
        .filter { (it.usage.outputLimitCuts ?: 0) > 0 }
        .map { OutputLimitRow(it.stage, it.usage.outputLimitCuts ?: 0, it.usage.reducedSends ?: 0) }

/**
 * Web's "Output limit" row: each stage with an answer cut at the output limit,
 * and the sends made again with less thinking (2026-11-27).
 */
internal fun outputLimitText(rows: List<OutputLimitRow>, isEn: Boolean): String =
    rows.joinToString(if (isEn) "; " else "。") { row ->
        val name = tokenStageLabel(row.stage, isEn)
        val cuts = row.cuts
        val reduced = row.reduced
        if (isEn) "$name: cut $cuts ${if (cuts == 1) "time" else "times"}" +
            (if (reduced > 0) ", sent again with less thinking $reduced ${if (reduced == 1) "time" else "times"}" else "")
        else "$name：$cuts 回切れた" + (if (reduced > 0) "、思考を浅くして $reduced 回送り直した" else "")
    }

/** Web's `groupDigits`: thousands grouped as en-US writes them, in both languages. */
internal fun groupDigits(value: Long): String = String.format(java.util.Locale.US, "%,d", value)

private fun tokenCount(value: Long?): String = value?.let(::groupDigits) ?: "-"

/** Web's "tokens in / out" value: the work's totals, `-` where a count was not reported. */
internal fun tokenTotalText(tokensIn: Long?, tokensOut: Long?): String = "${tokenCount(tokensIn)} / ${tokenCount(tokensOut)}"

/**
 * One step's row as Web writes it: `in / out（N sends…）`, then
 * ` · Thinking level: …` when the stage's sends carried one (I-757, the
 * label 「思考レベル」 of §12-2). The total row never names a thinking level.
 */
internal fun tokenStageText(usage: ProviderStageUsage, isEn: Boolean): String {
    val sends = usage.sends
    val unreported = usage.unreportedSends
    val sendText = if (isEn) "$sends ${if (sends == 1) "send" else "sends"}" + (if (unreported > 0) ", $unreported without a count" else "")
    else "送信 $sends 回" + (if (unreported > 0) "、うち $unreported 回は数の報告なし" else "")
    val thinking = usage.thinkingSent?.takeIf { it.isNotEmpty() }
        ?.let { " · ${if (isEn) "Thinking level" else "思考レベル"}: ${it.joinToString(", ")}" }.orEmpty()
    return "${tokenCount(usage.inputTokens)} / ${tokenCount(usage.outputTokens)}（$sendText）$thinking"
}

fun formatByteSize(bytes: Int): String = when {
    bytes <= 0 -> "0 B"
    bytes < 1024 -> "$bytes B"
    bytes < 1024 * 1024 -> String.format(java.util.Locale.US, "%.1f KB", bytes / 1024.0)
    else -> String.format(java.util.Locale.US, "%.2f MB", bytes / (1024.0 * 1024.0))
}

/**
 * The build that drew a work, with the device it ran on, as Web's
 * `buildWithPlatform` (`web/src/lib/renderBuild.ts`) shows it: `148533 (android)`.
 * Each device numbers its builds separately, so the number is read with the
 * device. A work with only the device shows the device; one with neither
 * shows nothing.
 */
internal fun buildWithPlatform(platform: String?, build: String?): String {
    if (build.isNullOrEmpty()) return platform.orEmpty()
    return if (platform.isNullOrEmpty()) build else "$build ($platform)"
}

private fun JSONObject.recordedText(key: String): String? =
    if (has(key) && !isNull(key)) opt(key)?.toString() else null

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
    // The work's own record (2026-12-07), not the running app's build.
    val build = buildWithPlatform(meta?.recordedText("render_platform"), meta?.recordedText("render_build_number"))
    // A work saved since I-762 keeps the server's totals and `provider_usage`;
    // one saved before keeps only `output_limits`, read here for that row alone.
    val tokensRecorded = meta != null && meta.has("tokens_in") && meta.has("tokens_out")
    val providerUsage = meta?.optJSONObject("provider_usage")
    return WorkExtraMetrics(
        svgByteLength = svgBytes,
        scoreVersion = scoreVersion,
        appBuild = build,
        totalTokens = tokens,
        originSummary = origin,
        outputLimits = if (tokensRecorded) outputLimitRows(providerUsage)
        else outputLimitRows(meta?.optJSONObject("output_limits"), requireSends = false),
        tokensRecorded = tokensRecorded,
        tokensIn = if (tokensRecorded) meta?.countOrNull("tokens_in") else null,
        tokensOut = if (tokensRecorded) meta?.countOrNull("tokens_out") else null,
        tokenStages = if (tokensRecorded) tokenStageRows(providerUsage) else emptyList(),
    )
}

@Composable
internal fun GenerationInfoExtrasCard(metrics: WorkExtraMetrics, tokenDetail: Boolean = false) {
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
            // Web's rows: the total on every work (`- / -` on one drawn before the
            // record), then a row for each step that sent when the setting asks.
            MetricRow("tokens in / out", tokenTotalText(metrics.tokensIn, metrics.tokensOut))
            if (tokenDetail) {
                metrics.tokenStages.forEach { row ->
                    MetricRow(tokenStageLabel(row.stage, isEn), tokenStageText(row.usage, isEn), indent = true)
                }
            }
            if (metrics.outputLimits.isNotEmpty()) {
                MetricRow(if (isEn) "Output limit" else "出力の上限", outputLimitText(metrics.outputLimits, isEn))
            }
            metrics.originSummary?.let { MetricRow(if (isEn) "Origin" else "由来", it) }
        }
    }
}

@Composable
private fun MetricRow(label: String, value: String, indent: Boolean = false) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
    ) {
        Text(
            label,
            // A step's row sits under the total, as Web indents it by 1em.
            modifier = Modifier.weight(0.42f).then(if (indent) Modifier.padding(start = Dimens.spaceM) else Modifier),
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
