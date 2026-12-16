package app.inku.mobile.ui

import app.inku.mobile.pipeline.InstructionLanguages
import org.json.JSONObject
import app.inku.mobile.pipeline.PlacementEditor

/** Display arithmetic only. The compiler still owns the meaning of the instructions. */
data class RangeFraction private constructor(val numerator: Long, val denominator: Long) {
    val value: Float get() = numerator.toFloat() / denominator
    fun below(other: RangeFraction): Boolean = numerator * other.denominator < other.numerator * denominator

    companion object {
        fun of(numerator: Long, denominator: Long): RangeFraction? {
            if (numerator !in 0..1_000_000 || denominator !in 1..1_000_000) return null
            var a = numerator
            var b = denominator
            while (b != 0L) { val rest = a % b; a = b; b = rest }
            return RangeFraction(numerator / a, denominator / a)
        }

    }
}

data class DdlRangeBounds(
    val left: RangeFraction, val top: RangeFraction,
    val right: RangeFraction, val bottom: RangeFraction,
) {
    val valid: Boolean get() = listOf(left, top, right, bottom).all { it.numerator <= it.denominator } &&
        left.below(right) && top.below(bottom)
}

internal data class CompositionRangeName(val key: String, val ja: String, val en: String, val bounds: DdlRangeBounds) {
    fun words(language: String): String = if (language == "en") en else ja
}

/** The table is always supplied by core, never copied into the Android source. */
internal class CompositionRangeTable(val ranges: List<CompositionRangeName>) {
    fun at(bounds: DdlRangeBounds): CompositionRangeName? = ranges.firstOrNull { it.bounds == bounds }
    fun matches(name: String, language: String, bounds: DdlRangeBounds?): Boolean =
        bounds != null && ranges.any { it.bounds == bounds && it.words(language).equals(name, ignoreCase = language == "en") }

    companion object {
        val Empty = CompositionRangeTable(emptyList())
        fun load(fetch: () -> String): CompositionRangeTable = try {
            val root = JSONObject(fetch())
            require(root.getString("schema") == "inku.composition-ranges.v1")
            val entries = root.getJSONArray("ranges")
            CompositionRangeTable((0 until entries.length()).map { index ->
                val entry = entries.getJSONObject(index)
                val words = entry.getJSONObject("words")
                val array = entry.getJSONArray("bounds")
                require(array.length() == 4)
                val values = (0..3).map {
                    val pair = array.getJSONArray(it)
                    require(pair.length() == 2)
                    requireNotNull(RangeFraction.of(pair.getLong(0), pair.getLong(1)))
                }
                val bounds = DdlRangeBounds(values[0], values[1], values[2], values[3])
                require(bounds.valid)
                CompositionRangeName(entry.getString("key"), words.getString("ja"), words.getString("en"), bounds)
            })
        } catch (_: Exception) { Empty } catch (_: LinkageError) { Empty }
    }
}

internal data class DdlNamedRange(
    val start: Int, val end: Int, val language: String, val name: String,
    val article: String, val numbers: String, val bounds: DdlRangeBounds?, val foldable: Boolean,
    val wordsStart: Int? = null, val wordsEnd: Int? = null,
    val index: Int? = null, val quoted: Boolean = false, val kind: String = "range",
) {
    val label: String get() = article + name
}

internal fun rangeNumbersBounds(numbers: String, language: String): DdlRangeBounds? {
    val source = if (language == "en") "Place one circle at the top $numbers." else "上${numbers}に、円を置く。"
    return locations(source)?.answer?.getJSONArray("ranges")?.optJSONObject(0)?.bounds()
}

// Retain only a few adjacent edits. Configured work records never enter this cache.
private val recentLocations = object : LinkedHashMap<String, PlacementEditor?>(4, .75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, PlacementEditor?>?) = size > 4
}

internal fun locations(source: String): PlacementEditor? = synchronized(recentLocations) {
    if (recentLocations.containsKey(source)) return recentLocations[source]
    val result = try {
        PlacementEditor(JSONObject().put("source", source))
    } catch (_: Exception) { null } catch (_: LinkageError) { null }
    recentLocations[source] = result
    result
}

private fun JSONObject.bounds(): DdlRangeBounds? {
    if (!optBoolean("valid")) return null
    val values = getJSONArray("numbers")
    val parts = List(4) { index ->
        val n = values.getString(index)
        RangeFraction.of(n.substringBefore('/').toLong(), n.substringAfter('/', "1").toLong()) ?: return null
    }
    return DdlRangeBounds(parts[0], parts[2], parts[1], parts[3])
}

internal fun ddlNamedRanges(source: String, table: CompositionRangeTable, allQuotes: Boolean = false,
    analysis: PlacementEditor? = locations(source)): List<DdlNamedRange> {
    if (table.ranges.isEmpty()) return emptyList()
    val editor = analysis?.takeIf { it.source == source } ?: return emptyList()
    val rows = editor.answer.getJSONArray("ranges")
    val language = InstructionLanguages.resolve(source, "auto")
    val marks = editor.marks.associateBy { it.index }
    return buildList {
        repeat(rows.length()) { i ->
            val row = rows.getJSONObject(i)
            val body = row.getJSONObject("body_span")
            val span = row.optJSONObject("span")
            val start = span?.getInt("utf16_start") ?: (body.getInt("utf16_start") - 1)
            val end = span?.getInt("utf16_end") ?: (body.getInt("utf16_end") + 1)
            val mark = marks[row.optInt("index", -1)]
            val quoted = row.optBoolean("quoted")
            val raw = row.optJSONObject("name_span")
            if (raw == null && !quoted && row.optBoolean("valid")) return@repeat
            var from = raw?.getInt("utf16_start") ?: start
            val until = raw?.getInt("utf16_end") ?: mark?.row?.optInt("fold_from", start) ?: start
            // Older Android documents also put the English marker after the article.
            val legacy = language == "en" && source.startsWith("the [composition] ", start) && from == start + 4
            if (legacy) from += "[composition] ".length
            val prefix = if (legacy) "the " else source.substring(row.optJSONObject("marker_span")?.getInt("utf16_end") ?: start, from)
            add(DdlNamedRange(start, end, language, source.substring(from, until), prefix,
                source.substring(body.getInt("utf16_start") - 1, end), row.bounds(),
                (mark != null && !mark.row.isNull("fold_from")) ||
                    (legacy && table.matches(source.substring(from, until), language, row.bounds())), mark?.row?.getJSONObject("words_span")?.getInt("utf16_start"),
                mark?.row?.getJSONObject("words_span")?.getInt("utf16_end"), mark?.index, quoted))
        }
        if (allQuotes) editor.marks.filter { it.quoted && it.kind != "range" }.forEach { mark ->
            val fold = mark.row.getInt("fold_from")
            add(DdlNamedRange(mark.start, mark.end, language, source.substring(mark.start, fold), "",
                source.substring(fold, mark.end), null, true, mark.row.getJSONObject("words_span").getInt("utf16_start"),
                mark.row.getJSONObject("words_span").getInt("utf16_end"), mark.index, true, mark.kind))
        }
    }.sortedBy { it.start }
}

internal data class RangeDisplaySpan(
    val range: DdlNamedRange, val start: Int, val nameEnd: Int, val end: Int, val folded: Boolean,
)
internal data class RangeDisplay(val text: String, val spans: List<RangeDisplaySpan>)

internal fun displayDdlRanges(source: String, table: CompositionRangeTable, expandedStart: Int? = null,
    analysis: PlacementEditor? = locations(source)): RangeDisplay {
    val spans = mutableListOf<RangeDisplaySpan>()
    val display = buildString {
        var cursor = 0
        ddlNamedRanges(source, table, allQuotes = true, analysis = analysis).forEach { range ->
            append(source.substring(cursor, range.start))
            val start = length
            val folded = range.foldable && range.start != expandedStart
            if (folded) append(range.label) else {
                val original = source.substring(range.start, range.end)
                append(original.dropLast(range.numbers.length))
            }
            val nameEnd = length
            if (!folded) append(range.numbers)
            val left = if (range.quoted) start + requireNotNull(range.wordsStart) - range.start else start
            val right = if (range.quoted) start + requireNotNull(range.wordsEnd) - range.start else nameEnd
            spans += RangeDisplaySpan(range, left, right, length, folded)
            cursor = range.end
        }
        append(source.substring(cursor))
    }
    return RangeDisplay(display, spans)
}

/** One in-place editor. Outside this span the source bytes are retained verbatim. */
internal data class DdlRangeEdit(
    val before: String, val after: String, val range: DdlNamedRange,
    val numbers: String, val source: String, val lastValidBounds: DdlRangeBounds?, val valid: Boolean,
    val openedSource: String = source,
) {
    fun typedSource(value: String) = before + range.article + range.name + (if (range.language == "en") " " else "") + value + after

    fun update(value: String, table: CompositionRangeTable,
        analysis: PlacementEditor? = locations(typedSource(value)), onRecord: (String) -> Unit = {}): DdlRangeEdit {
        val typed = typedSource(value)
        val candidate = ddlNamedRanges(typed, table, analysis = analysis)
            .firstOrNull { it.start == before.length && it.bounds != null && it.index == range.index }
        val answer = candidate?.index?.let { index ->
            runCatching { analysis?.rewrite("move", index, opened = openedSource) }.getOrNull()
        }
        answer?.optJSONObject("placement_record")?.let { onRecord(it.toString()) }
        val updated = answer?.optString("source") ?: typed
        val changed = if (updated == typed) candidate else
            ddlNamedRanges(updated, table).firstOrNull { it.start == before.length && it.bounds != null }
        return copy(range = changed ?: range, numbers = value, source = updated,
            lastValidBounds = changed?.bounds ?: lastValidBounds, valid = changed != null)
    }

    companion object {
        fun open(source: String, range: DdlNamedRange) = DdlRangeEdit(
            source.substring(0, range.start), source.substring(range.end), range,
            range.numbers, source, range.bounds, range.bounds != null,
        )
    }
}

data class DdlRangePreview(val source: String, val bounds: DdlRangeBounds)
internal data class RangeFrame(val left: Float, val top: Float, val right: Float, val bottom: Float)

/** Coordinates follow the fitted image, including letterboxing and presentation rotation. */
internal fun rangeFrame(bounds: DdlRangeBounds, width: Float, height: Float, imageWidth: Float,
    imageHeight: Float, rotationDegrees: Int = 0): RangeFrame {
    val rotation = ((rotationDegrees % 360) + 360) % 360
    val l = bounds.left.value; val t = bounds.top.value; val r = bounds.right.value; val b = bounds.bottom.value
    val rotated = when (rotation) {
        90 -> RangeFrame(1 - b, l, 1 - t, r)
        180 -> RangeFrame(1 - r, 1 - b, 1 - l, 1 - t)
        270 -> RangeFrame(t, 1 - r, b, 1 - l)
        else -> RangeFrame(l, t, r, b)
    }
    val scale = minOf(width / imageWidth, height / imageHeight)
    val w = imageWidth * scale; val h = imageHeight * scale
    val x = (width - w) / 2; val y = (height - h) / 2
    return RangeFrame(x + w * rotated.left, y + h * rotated.top, x + w * rotated.right, y + h * rotated.bottom)
}
