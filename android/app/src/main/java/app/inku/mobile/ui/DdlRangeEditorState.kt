package app.inku.mobile.ui

import androidx.compose.foundation.text.input.TextFieldBuffer
import androidx.compose.ui.text.TextRange

internal fun pluginCompletionMatches(entry: org.json.JSONObject, query: String): Boolean {
    fun normalized(value: String) = java.text.Normalizer.normalize(value, java.text.Normalizer.Form.NFKC).lowercase(java.util.Locale.ROOT)
    val needle = normalized(query)
    return listOf("surface_ja", "surface_en").any { key ->
        val names = entry.optJSONArray(key) ?: org.json.JSONArray()
        (0 until names.length()).any { normalized(names.optString(it)).contains(needle) }
    }
}

internal fun pluginCompletionEnd(source: String, cursor: Int): Int =
    cursor + if (source.getOrNull(cursor) == '}' || source.getOrNull(cursor) == '｝') 1 else 0

internal fun pluginKindLabel(kind: String, strings: app.inku.mobile.ui.i18n.InkuStrings): String =
    if (kind == "object") strings.bundledPluginObject else strings.bundledPluginScene

/** Selection events never republish stale text over an externally updated draft. */
internal class DdlEditorSynchronization(private var published: String) {
    fun adopt(source: String) { published = source }
    fun publish(source: String, editable: Boolean): String? {
        if (!editable || source == published) return null
        published = source
        return source
    }
    fun external(source: String, composing: Boolean): String? {
        if (composing || source == published) return null
        published = source
        return source
    }
}

internal data class DdlEditorSnapshot(
    val source: String,
    val selection: TextRange,
    val composition: TextRange? = null,
    val focused: Boolean = true,
    val editable: Boolean = true,
)

internal fun DdlNamedRange.contains(selection: TextRange): Boolean =
    if (selection.collapsed) selection.start > start && selection.start < end
    else selection.min < end && selection.max > start

internal fun DdlNamedRange.nameStart(source: String): Int =
    start + source.substring(start, end - numbers.length).lastIndexOf(name)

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

internal data class DdlEditorLabel(val range: DdlNamedRange, val start: Int, val end: Int, val dotted: Boolean)

internal data class DdlEditorCompletionTag(val offset: Int, val text: String, val markIndex: Int? = null, val start: Int = offset, val label: String = "")

internal fun completionRangeEditorTags(
    ranges: List<app.inku.mobile.pipeline.CompletionRangeState>,
    strings: app.inku.mobile.ui.i18n.InkuStrings,
): List<DdlEditorCompletionTag> = ranges.map { DdlEditorCompletionTag(it.end, " ［${strings.completionRangeState(it.state)}］", start = it.start) }

internal fun completionRangeEditorNote(
    ranges: List<app.inku.mobile.pipeline.CompletionRangeState>,
    strings: app.inku.mobile.ui.i18n.InkuStrings,
): String? = ranges.count { it.state == "words_changed" }.takeIf { it > 0 }?.let(strings::completionRangeWordsEdited)

/** Display only. Cached offsets never authorize a move, a draw or a provider call. */
internal data class DdlPresentation(
    val source: String,
    val ranges: List<DdlNamedRange>,
    val placements: List<DdlEditorCompletionTag>,
    val completions: List<DdlEditorCompletionTag> = emptyList(),
) {
    fun mapped(text: String): DdlPresentation {
        val edit = DdlSourceChange.between(source, text) ?: return this
        // Insertions at the left edge precede a phrase, those at the right follow it.
        fun untouched(start: Int, end: Int) = edit.end <= start || edit.start >= end
        fun tags(rows: List<DdlEditorCompletionTag>) = rows.mapNotNull { row ->
            if (!untouched(row.start, row.offset)) null else row.copy(
                start = edit.map(row.start, after = true), offset = edit.map(row.offset), markIndex = null)
        }
        val kept = ranges.mapNotNull { range ->
            if (!untouched(range.start, range.end)) return@mapNotNull null
            val shift = edit.map(range.start, after = true) - range.start
            range.copy(start = range.start + shift, end = range.end + shift,
                wordsStart = range.wordsStart?.plus(shift), wordsEnd = range.wordsEnd?.plus(shift), index = null)
        }
        return DdlPresentation(text, kept, tags(placements), tags(completions))
    }

    fun project(snapshot: DdlEditorSnapshot, table: CompositionRangeTable): DdlEditorProjection {
        val view = mapped(snapshot.source)
        return ddlEditorProjection(snapshot, table, view.completions + view.placements, ranges = view.ranges)
    }
}

/** Presentation changes only. BasicTextField owns their bidirectional offset mapping. */
internal class DdlEditorProjection(
    val source: String,
    val deletions: List<DdlSourceChange>,
    val labels: List<DdlEditorLabel>,
    val tags: List<DdlEditorCompletionTag> = emptyList(),
) {
    fun applyTo(buffer: TextFieldBuffer) {
        (deletions + tags.map { DdlSourceChange(it.offset, it.offset, it.text) })
            .sortedBy { it.start }.asReversed().forEach { buffer.replace(it.start, it.end, it.replacement) }
    }

    fun displayOffset(original: Int): Int = original - deletions.sumOf {
        (original - it.start).coerceIn(0, it.end - it.start)
    } + tags.filter { it.offset < original }.sumOf { it.text.length }
}

internal fun ddlEditorProjection(
    snapshot: DdlEditorSnapshot,
    table: CompositionRangeTable,
    completionTags: List<DdlEditorCompletionTag> = emptyList(),
    ranges: List<DdlNamedRange> = ddlNamedRanges(snapshot.source, table, allQuotes = true),
): DdlEditorProjection {
    val deletions = mutableListOf<DdlSourceChange>()
    // Copy/cut use the presented text in Foundation. Keep every selected range raw,
    // including while a context menu has focus, so its ordinary clipboard actions are lossless.
    fun open(range: DdlNamedRange) = ((snapshot.focused || !snapshot.selection.collapsed) && range.contains(snapshot.selection)) ||
        snapshot.composition?.let(range::contains) == true
    ranges.filter { it.foldable && !open(it) }.forEach { range ->
        val nameStart = range.nameStart(snapshot.source)
        // Keep the actual article and name, so their character offsets remain precise.
        val prefix = snapshot.source.substring(range.start, nameStart)
        val articleStart = if (range.article.isEmpty()) nameStart else range.start + prefix.lastIndexOf(range.article)
        if (articleStart > range.start) deletions += DdlSourceChange(range.start, articleStart, "")
        val articleEnd = articleStart + range.article.length
        if (articleEnd < nameStart) deletions += DdlSourceChange(articleEnd, nameStart, "")
        deletions += DdlSourceChange(nameStart + range.name.length, range.end, "")
    }
    // Clipboard selections and in-progress IME text remain the author's raw text.
    val tags = if (!snapshot.selection.collapsed && snapshot.composition == null) emptyList() else
        completionTags.filter { tag ->
            tag.offset in 0..snapshot.source.length && snapshot.composition?.let {
                it.min < tag.offset && it.max > tag.start
            } != true
        }.groupBy { it.offset }.map { (end, group) ->
            DdlEditorCompletionTag(end, group.joinToString("") { it.text }, group.firstNotNullOfOrNull { it.markIndex })
        }.sortedBy { it.offset }
    val projection = DdlEditorProjection(snapshot.source, deletions.sortedBy { it.start }, emptyList(), tags)
    return DdlEditorProjection(snapshot.source, projection.deletions, ranges.filter { it.name.isNotEmpty() }.map { range ->
        val nameStart = range.nameStart(snapshot.source)
        DdlEditorLabel(range, projection.displayOffset(if (range.quoted) requireNotNull(range.wordsStart) else nameStart),
            projection.displayOffset(if (range.quoted) requireNotNull(range.wordsEnd) else nameStart + range.name.length),
            range.foldable || open(range))
    }, tags)
}

internal data class DdlEditorRangeStatus(
    val active: DdlNamedRange? = null,
    val bounds: DdlRangeBounds? = null,
    val invalid: Boolean = false,
)

internal data class DdlEditorUpdate(
    val snapshot: DdlEditorSnapshot,
    val names: List<DdlSourceChange>,
    val status: DdlEditorRangeStatus,
) {
    fun applyTo(buffer: TextFieldBuffer) {
        names.asReversed().forEach { buffer.replace(it.start, it.end, it.replacement) }
    }
}

/** Track incomplete edits and defer name changes until both the caret and IME leave them. */
internal class DdlRangeEditorSession(private val table: CompositionRangeTable) {
    private var previousRanges = emptyList<DdlNamedRange>()
    private var previous: DdlEditorSnapshot? = null
    private var status = DdlEditorRangeStatus()
    private var pendingNames = emptyMap<Int, String>()
    var onMove: (String, Int, String) -> String? = { source, index, opened ->
        runCatching { locations(source)?.rewrite("move", index, opened = opened)?.optString("source") }.getOrNull()
    }

    fun reset() {
        previousRanges = emptyList()
        previous = null
        status = DdlEditorRangeStatus()
        pendingNames = emptyMap()
    }

    fun update(snapshot: DdlEditorSnapshot, analysis: app.inku.mobile.pipeline.PlacementEditor? = locations(snapshot.source)): DdlEditorUpdate {
        val change = previous?.let { DdlSourceChange.between(it.source, snapshot.source) }
        fun mapped(range: DdlNamedRange?) = range?.let {
            it.copy(start = change?.map(it.start) ?: it.start, end = change?.map(it.end, after = true) ?: it.end)
        }
        val oldActive = mapped(status.active)
        val ranges = ddlNamedRanges(snapshot.source, table, analysis = analysis)
        pendingNames = pendingNames.mapKeys { change?.map(it.key) ?: it.key }
        if (change != null) {
            previousRanges.forEach { old ->
                val start = change.map(old.start)
                val next = ranges.firstOrNull { it.start == start }
                if (next != null && next.name.isNotEmpty() && old.name != next.name) pendingNames = pendingNames - start
                else if ((next != null && old.numbers != next.numbers) ||
                    (status.active?.start == old.start && change.start >= old.end - old.numbers.length && change.start < old.end)) {
                    if (start !in pendingNames) pendingNames = pendingNames + (start to requireNotNull(previous).source)
                }
            }
        }

        val names = mutableListOf<DdlSourceChange>()
        if (snapshot.composition == null && snapshot.editable) {
            pendingNames.toList().forEach { (start, opened) ->
                val range = ranges.firstOrNull { it.start == start }
                val editing = range?.contains(snapshot.selection) ?: oldActive?.takeIf { it.start == start }?.let {
                    it.contains(snapshot.selection) || (snapshot.selection.collapsed && snapshot.selection.start == it.end)
                } ?: false
                if (snapshot.focused && editing) return@forEach
                if (range?.bounds != null && range.index != null) {
                    val moved = onMove(snapshot.source, range.index, opened)
                    // The rewrite may only replace this name. Keep the article, numbers and
                    // surrounding text verbatim without querying the entire returned DDL again.
                    val from = range.nameStart(snapshot.source)
                    val to = from + range.name.length
                    if (moved != null && moved != snapshot.source && moved.startsWith(snapshot.source.substring(0, from)) &&
                        moved.endsWith(snapshot.source.substring(to))) {
                        val end = to + moved.length - snapshot.source.length
                        if (end > from) names += DdlSourceChange(from, to, moved.substring(from, end))
                    }
                }
                pendingNames = pendingNames - start
            }
        }
        names.sortBy { it.start }
        var source = snapshot.source
        var selection = snapshot.selection
        var fallback = oldActive
        names.asReversed().forEach { edit ->
            source = source.replaceRange(edit.start, edit.end, edit.replacement)
            selection = TextRange(edit.map(selection.start, after = true), edit.map(selection.end, after = true))
            fallback = fallback?.let { it.copy(start = edit.map(it.start), end = edit.map(it.end, after = true)) }
            pendingNames = pendingNames.mapKeys { edit.map(it.key) }
        }
        val updated = snapshot.copy(source = source, selection = selection)
        val finalRanges = names.asReversed().fold(ranges) { current, edit ->
            current.map { range ->
                range.copy(start = edit.map(range.start), end = edit.map(range.end, after = true),
                    name = if (edit.start in range.start until range.end) edit.replacement else range.name)
            }
        }
        val active = if (!snapshot.focused) null else finalRanges.firstOrNull { it.name.isNotEmpty() && it.contains(selection) }
            ?: fallback?.takeIf { candidate ->
                finalRanges.none { it.name.isNotEmpty() && it.start == candidate.start } && candidate.end > candidate.start &&
                    (candidate.contains(selection) || (selection.collapsed && selection.start == candidate.end))
            }?.copy(bounds = null, foldable = false)
        val bounds = active?.bounds ?: status.bounds.takeIf { active != null && active.start == fallback?.start }
        status = DdlEditorRangeStatus(active, bounds, finalRanges.any { it.bounds == null } || (active != null && active.bounds == null))
        previousRanges = finalRanges
        previous = updated
        return DdlEditorUpdate(updated, names, status)
    }
}
