package app.inku.mobile.ui

import app.inku.mobile.ui.i18n.InkuStrings

internal data class LineageEntryText(val label: String, val tooltip: String)

internal fun lineageEntryText(
    strings: InkuStrings,
    hasWork: Boolean,
    pending: Boolean,
    maximum: Int?,
    current: Int?,
): LineageEntryText {
    if (!hasWork || pending) return LineageEntryText(strings.lineage, strings.tooltipLineage)
    val generation = current ?: 1
    val highest = maxOf(maximum ?: 1, generation)
    return LineageEntryText(
        strings.lineageGenerations(highest, generation),
        strings.tooltipLineageGenerations(highest, generation),
    )
}
