package app.inku.mobile.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import app.inku.mobile.data.CatalogModel
import app.inku.mobile.data.ModelCatalog
import app.inku.mobile.data.catalogRequest
import app.inku.mobile.data.strings
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.Dimens
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import org.json.JSONArray
import org.json.JSONObject

/** Matches the Web picker: purpose first, then the legacy score for old catalog rows. */
internal fun modelRecommendationStars(model: CatalogModel, purpose: String? = null, stage: String? = null): String {
    // The 0-3 tier is the core's (`selection.tiers`, same shape as `levels`).
    val p = purpose.takeIf { it == "llm" || it == "vision" } ?: "none"
    val s = stage.takeIf { it == "stage1" || it == "stage2" || it == "both" } ?: "none"
    val tier = model.selection.getJSONObject("tiers").getJSONObject(p).getInt(s)
    return if (tier == 0) "N/A" else "★".repeat(tier) + "☆".repeat(3 - tier)
}

/** Drawing quality (2026-12-05): the core's tier, shown beside fast & cheap; it never orders the list. */
internal fun modelDrawingStars(model: CatalogModel): String {
    val tier = model.selection.optJSONObject("drawing")?.optInt("tier", 0) ?: 0
    return if (tier == 0) "N/A" else "★".repeat(tier) + "☆".repeat(3 - tier)
}

/** Web `modelRecommendationLevel`: the stored 0-5 level that also orders the cards. */
internal fun modelRecommendationLevel(model: CatalogModel, purpose: String? = null, stage: String? = null): Double {
    val p = purpose.takeIf { it == "llm" || it == "vision" } ?: "none"
    val s = stage.takeIf { it == "stage1" || it == "stage2" || it == "both" } ?: "none"
    return model.selection.getJSONObject("levels").getJSONObject(p).getDouble(s)
}

private val purposeCache = ConcurrentHashMap<String, List<String>>()
private val costCache = ConcurrentHashMap<String, JSONObject>()

/**
 * The row the core's `provider_catalog` gives this model under [providerId], read
 * for its cost fields: a free or local provider's absent cost comes back 0 (the
 * author, 2026-12-08). The device never decides by the provider itself. For
 * display only, never saved. Without a provider, or a row there, the record's own.
 * The core gives 0 only for the purposes the row serves, so the author's saved
 * [ticked] purposes go in as [modelPurposes] puts them, matching the settings
 * the Server passes.
 */
internal fun modelCostRecord(model: CatalogModel, providerId: String?, ticked: List<String>? = null): JSONObject {
    val record = model.record
    if (providerId.isNullOrBlank()) return record
    return costCache.computeIfAbsent("$providerId\u0000$ticked\u0000$record") {
        val input = JSONObject(record.toString())
        if (ticked != null) input.put("purposes", JSONArray(ticked))
        val normalized = catalogRequest("normalize_models", JSONObject().put("models", JSONArray().put(input))).getJSONArray("models")
        // An explicit empty selection is a host preference, not missing catalog metadata.
        if (ticked != null && ticked.isEmpty()) normalized.getJSONObject(0).put("purposes", JSONArray())
        val provider = JSONObject().put("id", providerId).put("active", true).put("models", normalized)
        val settings = JSONObject().put("providers", JSONObject().put(providerId, provider))
        val groups = catalogRequest("provider_catalog", JSONObject().put("settings", settings)
            .put("order", JSONArray().put(providerId))).getJSONArray("providers")
        val rows = groups.optJSONObject(0)?.optJSONArray("models")
        rows?.let { (0 until it.length()).map(it::getJSONObject).firstOrNull { row -> row.optString("id") == model.id } } ?: record
    }
}

/**
 * One estimated cost as shown in model details: the money a person pays, down
 * to cents (the author, 2026-12-08). The 0 the core gives a row marked
 * `cost_free` (a free or local provider) is [free]; any other cost is "$" with
 * two decimals, rounded half-up from its decimal form (0.0102 → "$0.01",
 * 1.1205 → "$1.12", a stored 0 → "$0.00"). An absent, negative or non-finite
 * cost is [notAvailable].
 */
internal fun modelCostText(record: JSONObject, key: String, notAvailable: String, free: String): String {
    val value = if (record.has(key) && !record.isNull(key)) record.optDouble(key) else Double.NaN
    if (!value.isFinite() || value < 0) return notAvailable
    if (value == 0.0 && record.optBoolean("cost_free")) return free
    return "$" + java.math.BigDecimal.valueOf(value).setScale(2, java.math.RoundingMode.HALF_UP).toPlainString()
}

/**
 * The purposes a published model serves, as Server normalises them: the ones
 * the author [ticked] in the model picker, or the catalog's when none were.
 * A catalog row with neither purpose and nothing measured serves LLM.
 */
internal fun modelPurposes(model: CatalogModel, ticked: List<String>? = null): List<String> {
    val record = JSONObject(model.record.toString())
    if (ticked != null) record.put("purposes", JSONArray(ticked))
    return purposeCache.computeIfAbsent(record.toString()) {
        val normalized = catalogRequest("normalize_models", JSONObject().put("models", JSONArray().put(record))).getJSONArray("models")
        // An explicit empty selection is a host preference, not missing catalog metadata.
        if (ticked != null && ticked.isEmpty()) normalized.getJSONObject(0).put("purposes", JSONArray())
        val provider = JSONObject().put("id", "android").put("active", true).put("models", normalized)
        val settings = JSONObject().put("providers", JSONObject().put("android", provider))
        val groups = catalogRequest("provider_catalog", JSONObject().put("settings", settings)
            .put("order", JSONArray().put("android"))).getJSONArray("providers")
        groups.getJSONObject(0).getJSONArray("models").getJSONObject(0).optJSONArray("purposes").strings()
    }
}

/**
 * Web `isModelUnselectable`: a label that keeps it from publication. No
 * response when measured no longer does (2026-10-26).
 */
internal fun isModelUnselectable(model: CatalogModel): Boolean = model.selection.getBoolean("unselectable")

/**
 * Web `sortModels`: selectable first, then those that answered the purpose when
 * measured, then by the purpose's level, then by name.
 */
internal fun <T> sortModels(models: List<T>, purpose: String, catalog: (T) -> CatalogModel, @Suppress("UNUSED_PARAMETER") name: (T) -> String, stage: String? = null): List<T> {
    val key = purpose.takeIf { it == "llm" || it == "vision" } ?: "none"
    val stageKey = stage.takeIf { it == "stage1" || it == "stage2" || it == "both" } ?: "none"
    return models.sortedBy { catalog(it).selection.getJSONObject("sort_keys").getJSONObject(key).getString(stageKey) }
}

/** Place beside ModelLabelWithSupportMark in a model choice heading. */
@Composable
internal fun ModelRecommendationStars(model: CatalogModel, purpose: String, modifier: Modifier = Modifier) {
    val drawing = if (purpose == "vision") "" else "  ${LocalStrings.current.modelDrawingQuality} ${modelDrawingStars(model)}"
    Text("${LocalStrings.current.modelRecommendation} ${modelRecommendationStars(model, purpose)}" + drawing, modifier = modifier.testTag("ModelRecommendation:${model.id}"),
        style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
}

/**
 * A model choice card's status labels. The catalog's figures (recommendation,
 * seconds, cost, comment) are not shown where a model is chosen: they are read
 * in model administration's details (the author, 2026-11-12: "モデルの選択時に
 * 出るフロートは全て廃止", Web's evaluation card).
 */
@Composable
internal fun ModelCatalogDetails(model: CatalogModel, strings: InkuStrings) {
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs), modifier = Modifier.testTag("CatalogDetails:${model.id}")) {
        model.labels.forEach { label -> ModelLabelText(label, strings) }
    }
}

/** The colour of a status badge, from the theme's roles (the author, 2026-12-05). */
@Composable
internal fun modelBadgeColor(id: String, publishable: Boolean): Color {
    val scheme = MaterialTheme.colorScheme
    return when {
        !publishable -> scheme.error
        id == "measured" -> scheme.primary
        else -> scheme.onSurfaceVariant
    }
}

/**
 * Web's `ModelStatusBadges`: Measured is a filled pill (a faint primary ground, a solid
 * primary border, a check); Unmeasured is an unfilled pill with a dashed muted border and an
 * empty circle; End of life is an error
 * outline. All three share one height, text size and corner radius.
 */
@Composable
private fun ModelLabelText(label: app.inku.mobile.data.ModelCatalogLabel, strings: InkuStrings) {
    val color = modelBadgeColor(label.id, label.publishable)
    val shape = RoundedCornerShape(percent = 50)
    val dashed = label.id == "unmeasured"
    val mark = when (label.id) { "measured" -> "✓"; "unmeasured" -> "○"; else -> "×" }
    val ground = if (label.id == "measured") color.copy(alpha = 0.12f) else Color.Transparent
    val outline = if (dashed) color.copy(alpha = 0.6f) else color
    Row(
        modifier = Modifier.heightIn(min = Dimens.modelBadgeMinHeight).clip(shape).background(ground, shape)
            .then(if (dashed) Modifier.drawBehind {
                drawRoundRect(outline, cornerRadius = CornerRadius(size.height / 2),
                    style = Stroke(width = Dimens.hairline.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 4f))))
            } else Modifier.border(Dimens.hairline, outline, shape))
            .padding(horizontal = Dimens.spaceM).testTag("ModelBadge:${label.id}"),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
    ) {
        Text(mark, style = MaterialTheme.typography.labelSmall, color = color)
        Text(label.name(strings.code == "en"), style = MaterialTheme.typography.labelSmall,
            fontWeight = if (dashed) FontWeight.Normal else FontWeight.SemiBold, color = color)
    }
}

/** Web's `model-metadata-editor` figures: recommendation, seconds, cost and comment. */
@Composable
private fun ModelCatalogFigures(model: CatalogModel, strings: InkuStrings, providerId: String?, ticked: List<String>?) {
    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        val record = model.record
        val costs = remember(model, providerId, ticked) { modelCostRecord(model, providerId, ticked) }
        listOf("llm" to "LLM", "stage1" to strings.modelInstructionsStage, "stage2" to strings.modelCompletionStage, "vision" to "Vision").forEach { (key, name) ->
            if (record.has("recommendation_$key")) Text("${strings.modelRecommendation} $name: ${"★".repeat(record.optInt("recommendation_$key").coerceIn(0, 5))}", style = MaterialTheme.typography.labelSmall)
        }
        if (record.has("recommendation_level")) Text("${strings.modelRecommendation}: ${record.get("recommendation_level")}", style = MaterialTheme.typography.labelSmall)
        listOf("llm" to "LLM", "vision" to "Vision").forEach { (key, name) ->
            if (record.has("speed_${key}_seconds")) Text("${strings.modelAverageSeconds} $name: ${record.get("speed_${key}_seconds")} s", style = MaterialTheme.typography.labelSmall)
            // Web shows both cost fields for every model, N/A when one is absent.
            Text("${strings.modelEstimatedCost} $name: ${modelCostText(costs, "cost_usd_$key", strings.modelCostNotAvailable, strings.modelCostFree)}", style = MaterialTheme.typography.labelSmall)
        }
        val speed = record.optString("speed_label")
        if (speed.isNotBlank()) Text(speed, style = MaterialTheme.typography.labelSmall)
        val comment = record.optString(if (strings.code == "en") "comment_en" else "comment_ja")
        if (comment.isNotBlank()) Text(comment, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/**
 * Web's `model-purpose-controls`: LLM and Vision pressed or not for one model.
 * A pressed one is filled and ticked, an unpressed one only outlined, so the
 * two cannot be mistaken at a glance (the author, 2026-10-26: Material's tinted
 * FilterChip was hard to read).
 */
@Composable
internal fun ModelPurposeToggles(model: CatalogModel, ticked: List<String>, enabled: Boolean, strings: InkuStrings,
                                 modifier: Modifier = Modifier, onToggle: (String) -> Unit) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        listOf("llm" to "LLM", "vision" to "Vision").forEach { (purpose, label) ->
            PurposeToggle(label, pressed = purpose in ticked, enabled = enabled,
                modifier = Modifier.testTag("CatalogPurpose:${model.id}:$purpose")) { onToggle(purpose) }
        }
    }
}

@Composable
private fun PurposeToggle(label: String, pressed: Boolean, enabled: Boolean,
                          modifier: Modifier = Modifier, onToggle: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val accent = scheme.primary
    Surface(
        shape = RoundedCornerShape(Dimens.radiusPill),
        color = if (pressed) accent else Color.Transparent,
        contentColor = if (pressed) scheme.onPrimary else scheme.onSurfaceVariant,
        border = BorderStroke(Dimens.hairline, if (pressed) accent else scheme.outline),
        modifier = modifier.heightIn(min = Dimens.controlSizeSmall).alpha(if (enabled) 1f else 0.4f)
            .toggleable(value = pressed, enabled = enabled, role = Role.Checkbox, onValueChange = { onToggle() }),
    ) {
        Box(Modifier.padding(horizontal = Dimens.spaceL), contentAlignment = Alignment.Center) {
            Text(if (pressed) "✓ $label" else label, style = MaterialTheme.typography.labelLarge,
                fontWeight = if (pressed) FontWeight.Bold else FontWeight.Normal)
        }
    }
}

/**
 * One model of the publication picker, as Web's `model-picker-entry`: a card
 * with the publish box, the name, its ID and labels, then the purpose toggles
 * and the folded model details (figures).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ModelCatalogEntry(
    model: CatalogModel,
    name: String,
    checked: Boolean,
    selectable: Boolean,
    strings: InkuStrings,
    onSelect: (Boolean) -> Unit,
    detailsOpen: Boolean,
    onToggleDetails: () -> Unit,
    toggles: (@Composable (Modifier) -> Unit)?,
    providerId: String?,
    savedPurposes: List<String>?,
) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = if (checked) LocalInkuColors.current.activeRowTint else scheme.surface,
        border = BorderStroke(Dimens.hairline, if (checked) scheme.primary else scheme.outlineVariant),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(end = Dimens.spaceM, bottom = Dimens.spaceXs)) {
            Row(modifier = Modifier.fillMaxWidth().testTag("CatalogRow:${model.id}")
                .clickable(enabled = selectable) { onSelect(!checked) }.padding(top = Dimens.spaceXs),
                verticalAlignment = Alignment.Top) {
                Checkbox(checked = checked, enabled = selectable,
                    onCheckedChange = onSelect, modifier = Modifier.testTag("CatalogSelect:${model.id}"))
                Column(Modifier.weight(1f).padding(top = Dimens.spaceM), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                    Text(name, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Bold)
                    Text(model.id, style = MaterialTheme.typography.labelSmall, color = scheme.onSurfaceVariant)
                    if (model.labels.isNotEmpty()) FlowRow(Modifier.testTag("CatalogDetails:${model.id}"),
                        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                        model.labels.forEach { label -> ModelLabelText(label, strings) }
                    }
                }
            }
            Column(Modifier.padding(start = Dimens.spaceL), verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    toggles?.invoke(Modifier.weight(1f))
                    if (toggles == null) Box(Modifier.weight(1f))
                    TextButton(onClick = onToggleDetails, modifier = Modifier.testTag("CatalogMore:${model.id}")) {
                        Text("${strings.modelDetails} ${if (detailsOpen) "▾" else "▸"}", style = MaterialTheme.typography.labelMedium)
                    }
                }
                if (detailsOpen) {
                    ModelCatalogFigures(model, strings, providerId, savedPurposes)
                }
            }
        }
    }
}

/** Folds come only from the canonical label table and start closed. */
@Composable
internal fun ModelCatalogRows(
    catalog: ModelCatalog,
    models: List<CatalogModel>,
    selected: Set<String>,
    strings: InkuStrings,
    onSelect: (String, Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    names: Map<String, String> = emptyMap(),
    offeredForSelection: Set<String>? = null,
    /** The purposes ticked per model (Server's model picker); null leaves the toggles out. */
    purposes: Map<String, List<String>>? = null,
    onTogglePurpose: ((String, String) -> Unit)? = null,
    /** The provider whose costs the core gives in the details (display only). */
    providerId: String? = null,
    /** The author's saved purposes per model, as the Server's stored settings carry them (costs only). */
    savedPurposes: Map<String, List<String>> = emptyMap(),
) {
    var expanded by remember(catalog) { mutableStateOf(emptySet<String>()) }
    // Web folds each model's details away; they open one model at a time here too.
    var detailsOpen by remember(catalog) { mutableStateOf(emptySet<String>()) }
    val grouped = models.groupBy { it.fold }
    LazyColumn(modifier = modifier, verticalArrangement = Arrangement.spacedBy(Dimens.spaceM)) {
        fun androidx.compose.foundation.lazy.LazyListScope.rows(rows: List<CatalogModel>) {
            items(rows, key = { "model:${it.id}" }) { model ->
                val checked = model.id in selected
                val offered = enabled && model.publishable && (offeredForSelection == null || model.id in offeredForSelection)
                // Web: a model with no purpose to serve is not published.
                val hasPurpose = purposes == null || purposes[model.id].orEmpty().isNotEmpty() || modelPurposes(model).isNotEmpty()
                val withToggles = purposes != null && onTogglePurpose != null
                ModelCatalogEntry(
                    model = model, name = names[model.id] ?: model.name, checked = checked,
                    selectable = offered && hasPurpose, strings = strings,
                    onSelect = { onSelect(model.id, it) },
                    detailsOpen = model.id in detailsOpen,
                    onToggleDetails = { detailsOpen = if (model.id in detailsOpen) detailsOpen - model.id else detailsOpen + model.id },
                    toggles = if (withToggles) { rowModifier ->
                        ModelPurposeToggles(model, purposes!![model.id].orEmpty(), enabled = offered, strings = strings,
                            modifier = rowModifier) { purpose -> onTogglePurpose!!(model.id, purpose) }
                    } else null,
                    providerId = providerId,
                    savedPurposes = savedPurposes[model.id],
                )
            }
        }
        rows(grouped[null].orEmpty())
        // Only the end of life folds; the other labels are badges on each row.
        catalog.labels.filter { it.id == "eol" }.forEach { label ->
            val rows = grouped[label.id].orEmpty()
            item(key = "fold:${label.id}") {
                TextButton(onClick = { expanded = if (label.id in expanded) expanded - label.id else expanded + label.id },
                    modifier = Modifier.fillMaxWidth().testTag("CatalogFold:${label.id}")) {
                    Text("${if (label.id in expanded) "▼" else "▶"} ${label.name(strings.code == "en")} (${rows.size})")
                }
            }
            if (label.id in expanded) rows(rows)
        }
    }
}
