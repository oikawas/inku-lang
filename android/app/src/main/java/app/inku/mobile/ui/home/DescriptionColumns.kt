package app.inku.mobile.ui.home

import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.pipeline.WorkCompositionRecord
import org.json.JSONObject
import java.text.Collator
import java.util.Locale

/**
 * How one description's works are laid out (Web `features/library/description-columns.ts`,
 * Swift `DescriptionColumns.swift`): in columns by form, in columns by drawing
 * model, or in one newest-first run. Remembered on the device; an unknown
 * stored value is the form.
 */
enum class DescriptionOrder(val storageValue: String) {
    Composition("composition"),
    Model("model"),
    Chronological("chronological"),
    ;

    companion object {
        /** Web `descriptionOrderOf`: a stored order, or the default (composition) for anything unknown. */
        fun fromStorage(raw: String?): DescriptionOrder = entries.firstOrNull { it.storageValue == raw } ?: Composition
    }
}

/** The stored form of [order] under `SETTING_KEY_HISTORY_DESCRIPTION_ORDER`. */
internal fun descriptionOrderSetting(order: DescriptionOrder): String = JSONObject().put("value", order.storageValue).toString()

/** A stored order read back: null when nothing is stored, the composition for a value it does not know. */
internal fun descriptionOrderFromSetting(stored: String?): DescriptionOrder? = stored?.let {
    DescriptionOrder.fromStorage(runCatching { JSONObject(it).optString("value") }.getOrNull())
}

/** The core's description groups, and each shown work's place in the composition columns by id. */
internal data class DescriptionLibrary(
    val groups: List<LibraryItemGroup>,
    val compositions: Map<String, DescriptionComposition>,
) {
    /** What the column rules read of [items] (Swift `DescriptionLibraryGroup.entries`). */
    fun entries(items: List<HistoryListItem>): List<DescriptionEntry> = items.map { item ->
        DescriptionEntry(item.id, item.createdAt, compositions[item.id]?.form, item.stage2Model)
    }

    /** The ids of every group's works in the order [order] shows them, groups in the core's order (Swift `visibleIDs`). */
    fun orderedIds(order: DescriptionOrder, knownForms: List<String>): List<String> =
        groups.flatMap { DescriptionColumns.orderedIds(entries(it.items), order, knownForms) }
}

/** The core's form ids (`composition_names` forms), in the names table's order (Web `formIds`). */
internal fun compositionFormIds(namesJson: String): List<String> =
    app.inku.mobile.ui.refinement.compositionFormChoices(namesJson).mapNotNull { it.id }

/**
 * What the column rules read from a work (Web `Work`: `id`, `at`, `stage2_model`,
 * and its shown record's form).
 */
internal data class DescriptionEntry(
    val id: String,
    val at: Long,
    val form: String? = null,
    val model: String? = null,
)

/** One column: its key (a form or a model; null is "no record") and the work ids in it, top to bottom. */
internal data class DescriptionColumn(
    val key: String?,
    val ids: List<String>,
)

/**
 * A work's place in the composition columns (Web `workComposition`): the form
 * of the record it shows, and the kind of the edge it inherits that record
 * through when the record is its ancestor's.
 */
internal data class DescriptionComposition(
    val form: String?,
    val inheritedVia: String?,
)

/**
 * Web `workComposition` over [WorkCompositionRecord]: the work's own record
 * counts only when the drawing used it (`state` "used"); an inherited record is
 * shown as used, as Web's `inheritedOf` reads `composition_inherited`. The form
 * is trimmed; an empty one is no record.
 */
internal fun descriptionCompositionOf(record: WorkCompositionRecord): DescriptionComposition {
    val own = record.own
    val answer: JSONObject? = when {
        own != null -> own.takeIf { it.optString("state") == "used" }?.optJSONObject("answer")
        else -> record.inheritedRecord?.optJSONObject("answer")
    }
    val form = (answer?.opt("form") as? String)?.trim()?.takeIf(String::isNotEmpty)
    val via = if (own == null && record.inheritedRecord != null) record.derivationKind else null
    return DescriptionComposition(form, via)
}

internal object DescriptionColumns {
    /** JavaScript's default string order (UTF-16 code units), which Web's `.sort()` and `<` use. */
    private val jsOrder: Comparator<String> = Comparator { a, b -> a.compareTo(b) }

    /** Web's `localeCompare` for the timeline's ties, as Swift's `compare(_:locale: en)`. */
    private val localeOrder: Comparator<String> = Collator.getInstance(Locale.ENGLISH).let { collator ->
        Comparator { a, b -> collator.compare(a, b) }
    }

    /** Oldest first; equal times keep the given order (JavaScript's sort is stable, and so is Kotlin's). */
    private fun oldestFirst(entries: List<DescriptionEntry>): List<String> = entries.sortedBy { it.at }.map { it.id }

    /** Web `descriptionColumns`: known forms in table order, then other forms by text, then no record. Oldest first in a column. */
    fun byForm(entries: List<DescriptionEntry>, knownForms: List<String>): List<DescriptionColumn> {
        val byForm = entries.groupBy { it.form }
        val order: List<String?> = knownForms.filter { it in byForm } +
            byForm.keys.filterNotNull().filterNot { it in knownForms }.sortedWith(jsOrder) +
            (if (null in byForm) listOf(null) else emptyList())
        return order.map { DescriptionColumn(it, oldestFirst(byForm[it].orEmpty())) }
    }

    /** Web `descriptionModelColumns`: most works first, equal counts by model text, no record last. Oldest first in a column. */
    fun byModel(entries: List<DescriptionEntry>): List<DescriptionColumn> {
        val byModel = entries.groupBy { entry -> entry.model?.takeIf { it.isNotBlank() } }
        val named = byModel.keys.filterNotNull().sortedWith(
            compareByDescending<String> { byModel[it]?.size ?: 0 }.then(jsOrder),
        )
        val order: List<String?> = named + (if (null in byModel) listOf(null) else emptyList())
        return order.map { DescriptionColumn(it, oldestFirst(byModel[it].orEmpty())) }
    }

    /** Web `descriptionTimeline`: all of a description's works in one run, newest first, equal times by id. */
    fun timeline(entries: List<DescriptionEntry>): List<String> =
        entries.sortedWith(compareByDescending<DescriptionEntry> { it.at }.then { a, b -> localeOrder.compare(a.id, b.id) })
            .map { it.id }

    /** Web `modelHeadParts`: a model's display text ("Provider / model") split for a two-line column head. */
    fun modelHeadParts(display: String): Pair<String, String?> {
        val at = display.indexOf(" / ")
        if (at < 0) return display to null
        val model = display.substring(at + 3).trim()
        val provider = display.substring(0, at).trim()
        return (model.ifEmpty { display }) to provider.ifEmpty { null }
    }

    /** Swift `orderedIDs`: the ids in the order the chosen layout shows them (columns left to right, top to bottom). */
    fun orderedIds(entries: List<DescriptionEntry>, order: DescriptionOrder, knownForms: List<String>): List<String> =
        when (order) {
            DescriptionOrder.Composition -> byForm(entries, knownForms).flatMap { it.ids }
            DescriptionOrder.Model -> byModel(entries).flatMap { it.ids }
            DescriptionOrder.Chronological -> timeline(entries)
        }
}
