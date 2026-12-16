package app.inku.mobile.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import org.json.JSONObject

/*
 * The strip above the canvas that names how the work on screen was drawn
 * (Web `CanvasPanel`'s `render-meta-strip`, made for Android on 2026-12-07,
 * I-730): canvas, model, color catalog, route, sketch, composition and the
 * stroke limit, in the order of Web's `INPUT_PANEL_ORDER`, then size and
 * creation. A picture shows no route, sketch or composition. The values are
 * the core's `options_of_work`, read from the work's columns the way the
 * iPhone's `DrawOptionsCore.recorded` reads them, and written as Web writes
 * them (`workConditionRows`).
 */

/** Web `INPUT_PANEL_ORDER`. */
internal val WORK_CONDITION_ORDER = listOf("canvas_aspect", "models", "catalog", "route", "sketch", "composition", "placement", "wild")

/** Web `TEXT_ONLY_OPTIONS` that the strip shows: a picture has no route, sketch or composition. */
private val TEXT_ONLY_CONDITIONS = setOf("route", "sketch", "composition", "placement")

internal fun PositionNotation.positionLabel(strings: InkuStrings): String = when (this) {
    PositionNotation.Words -> strings.positionWords
    PositionNotation.Numbers -> strings.positionNumbers
}

/** The catalog mode the work's run resolved (`config.compiler.host.catalog_mode` in its saved context). */
internal fun savedResolvedCatalogMode(savedContext: JSONObject?): String? =
    savedContext?.optJSONObject("config")?.optJSONObject("compiler")?.optJSONObject("host")
        ?.optString("catalog_mode")?.takeIf { it.isNotEmpty() }

/** A work made from a picture, as the hero card's route label read it. */
internal fun savedWorkIsImage(savedContext: JSONObject?): Boolean = savedContext?.optJSONObject("image_ddl") != null

/**
 * The record `options_of_work` reads (Swift `DrawOptionsCore.recorded`): the
 * columns under the core's names, a boolean as "1" or "0", `image_ddl` for a
 * picture, and the run's resolved catalog mode.
 */
internal fun workConditionRecord(item: HistoryItemEntity, savedContext: JSONObject?): JSONObject {
    fun flag(value: Boolean?): String? = value?.let { if (it) "1" else "0" }
    val record = JSONObject()
    record.putOpt("draw_route", item.drawRoute)
    record.putOpt("placement", PositionNotation.forWork(item.drawRoute, savedContext)?.wire)
    record.putOpt("sketch_requested", flag(item.sketchRequested))
    record.putOpt("composition_requested", flag(item.compositionRequested))
    record.putOpt("kotei_requested", flag(item.koteiRequested))
    record.putOpt("render_wild", flag(item.renderWild))
    record.putOpt("catalog_mode", item.catalogMode)
    record.putOpt("render_color_catalog_id", item.colorCatalogId)
    record.putOpt("render_canvas_aspect_id", item.canvasAspect)
    record.putOpt("stage1_model", item.stage1Model)
    record.putOpt("stage2_model", item.stage2Model)
    if (savedWorkIsImage(savedContext)) record.put("image_ddl", JSONObject())
    record.putOpt("resolved_catalog_mode", savedResolvedCatalogMode(savedContext))
    return record
}

/** The core's reading of the work's recorded choices; null when the core cannot be asked. */
internal fun workConditionOptions(item: HistoryItemEntity, savedContext: JSONObject?): JSONObject? = runCatching {
    app.inku.mobile.data.catalogRequest("options_of_work", JSONObject().put("record", workConditionRecord(item, savedContext)))
        .getJSONObject("options")
}.getOrNull()

/** Whether the work asked for an automatic catalog choice and its run fell back to the default. */
internal fun catalogFellBack(options: JSONObject?): Boolean =
    options?.optJSONObject("catalog")?.optBoolean("fallback", false) == true

/** Web `catalogFallbackNote`: the record's note after the catalog, the description's or the picture's. */
internal fun catalogFallbackNote(options: JSONObject?, image: Boolean, strings: InkuStrings): String? {
    val catalog = options?.optJSONObject("catalog") ?: return null
    if (catalog.optString("mode") != "auto" || !catalogFellBack(options)) return null
    return if (image) strings.workConditionCatalogAutoFailedImage else strings.workConditionCatalogAutoFailedDescription
}

internal data class WorkConditionRow(val key: String, val label: String, val text: String)

/**
 * Web `StatusLineIcon`'s SHAPE_OF: the Inku icon drawn in place of each item's
 * written label (the author, 2026-12-06), plus the size and created items.
 */
internal val WORK_CONDITION_ICON: Map<String, String> = mapOf(
    "canvas_aspect" to "canvas",
    "models" to "drawing-model",
    "catalog" to "color-catalog",
    "route" to "draw-route",
    "sketch" to "sketch",
    "composition" to "composition",
    "placement" to "btn-change-layout",
    "wild" to "lift-stroke-limit",
    "svg_size" to "svg-size",
    "created" to "created",
)

/**
 * Web `CanvasPanel`'s strip, item by item over `drawOptionRows` with
 * `INPUT_PANEL_ORDER`: the canvas by its name, the model by its short name
 * (two lines, Interpretation and Performance, when the two stages differ),
 * the catalog as "name (mode)", the sketch as its state and "(On/Off)", and the
 * rest as On, Off or the route's name. An unrecorded item reads N/A.
 */
internal fun workConditionRows(
    options: JSONObject?,
    image: Boolean,
    strings: InkuStrings,
    isJapanese: Boolean = true,
    sketchState: String? = null,
    catalogName: (String) -> String = { it },
    canvasName: (String) -> String = { it },
    modelName: (String) -> String = { it },
): List<WorkConditionRow> {
    val unavailable = strings.workConditionUnavailable
    fun text(value: Any?): String? = (value as? String)?.takeIf { it.isNotEmpty() }
    // Web `statusStage1ModelOnly`: the short name, or "-" for a stage the work did not record.
    fun model(ref: Any?): String = text(ref)?.let(modelName) ?: "-"
    val placement = PositionNotation.recorded(options?.optString("placement"))
    return WORK_CONDITION_ORDER.filter { (!image || it !in TEXT_ONLY_CONDITIONS) &&
        (it != "placement" || placement != null) }.map { key ->
        val label = when (key) {
            "canvas_aspect" -> strings.workConditionCanvas
            "models" -> if (image) strings.workConditionVisionModel else strings.workConditionModel
            "catalog" -> strings.workConditionCatalog
            "route" -> strings.workConditionRoute
            "sketch" -> strings.workConditionSketch
            "composition" -> strings.workConditionComposition
            "placement" -> strings.positionNotation
            else -> strings.workConditionWild
        }
        val raw = options?.opt(key)?.takeIf { it != JSONObject.NULL }
        val plain = when (text(raw)) {
            "on" -> strings.workConditionOn
            "off" -> strings.workConditionOff
            "read_and_draw" -> strings.workConditionRead
            "stages" -> strings.workConditionStages
            null -> unavailable
            else -> text(raw)!!
        }
        val value = when {
            key == "placement" -> requireNotNull(placement).positionLabel(strings)
            key == "canvas_aspect" -> text(raw)?.let(canvasName) ?: unavailable
            key == "catalog" && raw is JSONObject -> {
                val name = text(raw.opt("id"))?.let(catalogName) ?: unavailable
                val mode = when (text(raw.opt("mode"))) {
                    "auto" -> if (raw.optBoolean("fallback", false)) strings.workConditionCatalogAutoFailed else strings.workConditionCatalogAuto
                    "fixed" -> strings.workConditionFixed
                    else -> unavailable
                }
                "$name ($mode)"
            }
            key == "models" && raw is JSONObject &&
                (text(raw.opt("vision")) != null || text(raw.opt("stage1")) != null || text(raw.opt("stage2")) != null) -> when {
                text(raw.opt("vision")) != null -> model(raw.opt("vision"))
                text(raw.opt("stage1")) == text(raw.opt("stage2")) -> model(raw.opt("stage1"))
                else -> "${strings.workConditionStage1Short} ${model(raw.opt("stage1"))}\n${strings.workConditionStage2Short} ${model(raw.opt("stage2"))}"
            }
            key == "models" -> unavailable
            key == "sketch" && text(raw) != null ->
                "${app.inku.mobile.pipeline.Sketches.stateShort(sketchState, isJapanese)} ($plain)"
            else -> plain
        }
        WorkConditionRow(key, label, value)
    }
}

/**
 * Web `statusCatalogName`: the catalog's current name for the id or its new id,
 * else the name recorded with the work (marked retired), with a note when the
 * work recorded no colors of its own.
 */
internal fun workConditionCatalogName(id: String, renderMetadataJson: String, strings: InkuStrings): String {
    val snapshot = app.inku.mobile.data.model.workColorSnapshot(renderMetadataJson)
    val current = ColorCatalogs.currentDisplayCatalog(id)
    val name = current?.name ?: snapshot?.catalogName?.trim()?.takeIf { it.isNotEmpty() } ?: id
    val notes = listOfNotNull(
        strings.workConditionCatalogRetired.takeIf { current == null },
        strings.workConditionCatalogNoRecord.takeIf { snapshot == null },
    )
    return if (notes.isEmpty()) name else strings.workConditionCatalogNote(name, notes)
}

/** Web `currentRenderedAt`: `toLocaleString` with numeric date and 2-digit time, ja-JP or en-US. */
internal fun workConditionCreated(at: Long, isJapanese: Boolean): String =
    java.text.SimpleDateFormat(if (isJapanese) "yyyy/M/d HH:mm" else "M/d/yyyy, hh:mm a", java.util.Locale.US)
        .format(java.util.Date(at))

/** Web `formatCanvasCapacity`: whole kilobytes, at least 1. */
internal fun workConditionSize(svg: String): String {
    val kilobytes = maxOf(1L, Math.round(svg.toByteArray(Charsets.UTF_8).size / 1024.0))
    return "%,d KB".format(java.util.Locale.US, kilobytes)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun WorkConditionStrip(
    item: HistoryItemEntity,
    savedContext: JSONObject?,
    modelName: (String) -> String,
    modifier: Modifier = Modifier.fillMaxWidth(),
) {
    val strings = LocalStrings.current
    val isJapanese = !LocalUiLanguage.current.isEnglish
    val image = savedWorkIsImage(savedContext)
    val options = remember(item.id, item.updatedAt, savedContext) { workConditionOptions(item, savedContext) }
    val rows = remember(options, image, strings, isJapanese, item.sketchState, item.renderMetadataJson) {
        workConditionRows(
            options, image, strings, isJapanese, item.sketchState,
            catalogName = { id -> workConditionCatalogName(id, item.renderMetadataJson, strings) },
            canvasName = { id -> CanvasAspects.labelFor(id) },
            modelName = modelName,
        )
    }
    val size = remember(item.id, item.displaySvg.length) { workConditionSize(item.displaySvg) }
    val created = remember(item.createdAt, isJapanese) { workConditionCreated(item.createdAt, isJapanese) }
    // As on Web, a glyph stands in place of each label, and the written label
    // stays as the glyph's name for a screen reader (Web's aria-label).
    FlowRow(
        modifier = modifier.semantics { contentDescription = strings.workConditionsLabel },
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
    ) {
        rows.forEach { WorkConditionField(WORK_CONDITION_ICON.getValue(it.key), it.label, it.text) }
        WorkConditionField(WORK_CONDITION_ICON.getValue("svg_size"), strings.workConditionSize, size)
        WorkConditionField(WORK_CONDITION_ICON.getValue("created"), strings.workConditionCreated, created)
    }
}

@Composable
private fun WorkConditionField(icon: String, label: String, value: String) {
    Row(
        modifier = Modifier.semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        InkuIcon(icon, contentDescription = label, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        // The model's two stages are two lines, as on Web.
        Text(value, style = MaterialTheme.typography.labelSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}
