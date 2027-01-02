package app.inku.mobile.ui


internal fun pluginKindLabel(kind: String, strings: app.inku.mobile.ui.i18n.InkuStrings): String =
    if (kind == "object") strings.bundledPluginObject else strings.bundledPluginScene

internal data class DdlSourceChange(val start: Int, val end: Int, val replacement: String) {
    fun map(position: Int, after: Boolean = false): Int = when {
        position < start -> position
        position > end -> position + replacement.length - (end - start)
        start == end -> start + if (after) replacement.length else 0
        position == end -> start + replacement.length
        position == start -> start
        else -> start + if (after) replacement.length else 0
    }

    companion object {
        fun between(before: String, after: String): DdlSourceChange? {
            if (before == after) return null
            var start = 0
            while (start < minOf(before.length, after.length) && before[start] == after[start]) start++
            var suffix = 0
            while (suffix < minOf(before.length, after.length) - start &&
                before[before.lastIndex - suffix] == after[after.lastIndex - suffix]) suffix++
            return DdlSourceChange(start, before.length - suffix, after.substring(start, after.length - suffix))
        }
    }
}

internal data class DdlEditorPlacementTag(val offset: Int, val text: String, val markIndex: Int? = null, val start: Int = offset, val label: String = "")

/** Display only. Cached offsets never authorize a move, a draw or a provider call. */
internal data class DdlPresentation(
    val source: String,
    val ranges: List<DdlNamedRange>,
    val placements: List<DdlEditorPlacementTag>,
) {
    fun mapped(text: String): DdlPresentation {
        val edit = DdlSourceChange.between(source, text) ?: return this
        // Insertions at the left edge precede a phrase, those at the right follow it.
        fun untouched(start: Int, end: Int) = edit.end <= start || edit.start >= end
        fun tags(rows: List<DdlEditorPlacementTag>) = rows.mapNotNull { row ->
            if (!untouched(row.start, row.offset)) null else row.copy(
                start = edit.map(row.start, after = true), offset = edit.map(row.offset), markIndex = null)
        }
        val kept = ranges.mapNotNull { range ->
            if (!untouched(range.start, range.end)) return@mapNotNull null
            val shift = edit.map(range.start, after = true) - range.start
            range.copy(start = range.start + shift, end = range.end + shift,
                wordsStart = range.wordsStart?.plus(shift), wordsEnd = range.wordsEnd?.plus(shift), index = null)
        }
        return DdlPresentation(text, kept, tags(placements))
    }

}
