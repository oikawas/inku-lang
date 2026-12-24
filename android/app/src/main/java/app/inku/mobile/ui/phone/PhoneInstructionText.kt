package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.locations
import org.json.JSONArray
import org.json.JSONObject

/** A title line of the instructions and the name it gives its section; the empty name only ends one. */
internal data class PhoneTitleLine(val range: IntRange, val name: String)

/** A plugin reference in the instructions, as the core reads it for the work. */
internal data class PhonePluginCall(val range: IntRange, val resolved: Boolean, val qualifiedName: String?)

/** What colours a word. [Saijiki.token] and [Place.token] index the vocabulary; a place may be no word of it. */
internal sealed interface PhoneInk {
    data class Saijiki(val token: Int) : PhoneInk
    data class Place(val token: Int?) : PhoneInk
    data class Plugin(val qualifiedName: String?) : PhoneInk
    data object Unknown : PhoneInk
}

/** [range] is in UTF-16 units: of the whole text, or of the row that holds the mark. */
internal data class PhoneInstructionMark(val range: IntRange, val ink: PhoneInk)

/** One line of the instructions, so that a long text is laid out as it is reached (Swift `PhoneInstructionText.Row`). */
internal data class PhoneInstructionRow(
    /** The line's number in the source. */
    val id: Int,
    val section: Int,
    val startsSection: Boolean,
    /** A section's title rather than a sentence. */
    val isTitle: Boolean,
    val text: String,
    val marks: List<PhoneInstructionMark> = emptyList(),
)

/** The page opens at this row: the title of [section], or the head when there is none. */
internal fun phoneSectionRow(rows: List<PhoneInstructionRow>, section: String?): Int? =
    rows.indexOfFirst { it.isTitle && it.text == section }.takeIf { it >= 0 }

/** Blank lines and the titles that only end a section leave no row. */
internal fun phoneInstructionRows(
    ddl: String,
    titles: List<PhoneTitleLine>,
    marks: List<PhoneInstructionMark>,
): List<PhoneInstructionRow> = buildList {
    val names = titles.associate { it.range to it.name }
    var offset = 0
    var section = 0
    var starts = false
    var next = 0
    ddl.split('\n').forEachIndexed { number, line ->
        val content = line.removeSuffix("\r")
        val range = offset until offset + content.length
        offset += line.length + 1
        val inLine = mutableListOf<PhoneInstructionMark>()
        while (next < marks.size && marks[next].range.first < range.first + content.length) {
            val mark = marks[next++]
            val from = maxOf(mark.range.first, range.first)
            val to = minOf(mark.range.last, range.last)
            if (from <= to) inLine += mark.copy(range = from - range.first..to - range.first)
        }
        val name = names[range]
        when {
            name != null -> {
                section += 1
                starts = name.isEmpty()
                if (name.isNotEmpty()) add(PhoneInstructionRow(number, section, startsSection = true, isTitle = true, text = name))
            }
            content.isNotBlank() -> {
                add(PhoneInstructionRow(number, section, starts, isTitle = false, text = content, marks = inLine))
                starts = false
            }
        }
    }
}

/**
 * The coloured words in source order, as the iPhone's `DdlHighlighter` finds
 * them: nothing in a title or in quoted words, then plugin references, place
 * names, and the saijiki's words, the longest first. An ASCII word stands
 * whole, in either case.
 *
 * [words] is ordered longest first; its indices are the tokens.
 */
internal fun phoneInstructionMarks(
    ddl: String,
    words: List<String>,
    titles: List<IntRange>,
    quoted: List<IntRange>,
    places: List<IntRange>,
    calls: List<PhonePluginCall>,
): List<PhoneInstructionMark> = buildList {
    val byFirst = words.indices.filter { words[it].isNotEmpty() }.groupBy { words[it].first().lowercaseChar() }
    val skipped = (titles + quoted).filterNot(IntRange::isEmpty).associateBy(IntRange::first)
    val placeAt = places.filterNot(IntRange::isEmpty).associateBy(IntRange::first)
    val callAt = calls.filterNot { it.range.isEmpty() }.associateBy { it.range.first }

    fun put(range: IntRange, ink: PhoneInk): Int {
        add(PhoneInstructionMark(range, ink))
        return range.last + 1
    }

    var index = 0
    while (index < ddl.length) {
        val skip = skipped[index]
        val call = callAt[index]
        val place = placeAt[index]
        index = when {
            skip != null -> skip.last + 1
            call != null -> put(call.range, if (call.resolved) PhoneInk.Plugin(call.qualifiedName) else PhoneInk.Unknown)
            place != null -> {
                val surface = ddl.substring(place)
                put(place, PhoneInk.Place(words.indexOfFirst { it.equals(surface, ignoreCase = true) }.takeIf { it >= 0 }))
            }
            else -> {
                val token = byFirst[ddl[index].lowercaseChar()]?.firstOrNull { standsAt(ddl, index, words[it]) }
                if (token == null) index + 1 else put(index until index + words[token].length, PhoneInk.Saijiki(token))
            }
        }
    }
}

private fun standsAt(text: String, index: Int, word: String): Boolean {
    if (word.any { it.code !in 0x20..0x7e }) return text.startsWith(word, index)
    fun joins(at: Int) = text.getOrNull(at)?.let { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it == '-' } == true
    return text.regionMatches(index, word, 0, word.length, ignoreCase = true) && !joins(index - 1) && !joins(index + word.length)
}

private val numbers = Regex("[0-9０-９]+(?:[.．:：/〜~][0-9０-９]+)*")

/** The numbers outside the coloured words: they stand back, so that the words can be read. */
internal fun phoneNumberRanges(row: PhoneInstructionRow): List<IntRange> =
    numbers.findAll(row.text).map { it.range }.filter { number ->
        row.marks.none { it.range.first <= number.last && number.first <= it.range.last }
    }.toList()

/** The instructions in rows, their titles, quotes and place names read by the core. */
internal fun readPhoneInstructions(ddl: String, words: List<String>, calls: List<PhonePluginCall> = emptyList()): List<PhoneInstructionRow> {
    if (ddl.isBlank()) return emptyList()
    val titles = SavedWorkCore.call(JSONObject().put("action", "editor_text_spans").put("text", ddl))
        .getJSONArray("titles").objects().map {
            PhoneTitleLine(it.getInt("start_utf16") until it.getInt("end_utf16"), it.optString("value"))
        }
    val syntax = locations(ddl)
    fun JSONObject.span(name: String): IntRange? =
        optJSONObject(name)?.let { it.getInt("utf16_start") until it.getInt("utf16_end") }
    val quoted = syntax?.marks.orEmpty().filter { it.quoted }.mapNotNull { it.row.span("words_span") }
    val places = syntax?.answer?.optJSONArray("ranges")?.objects().orEmpty()
        .filterNot { it.optBoolean("quoted") }.mapNotNull { it.span("name_span") }
    return phoneInstructionRows(ddl, titles, phoneInstructionMarks(ddl, words, titles.map { it.range }, quoted, places, calls))
}

/** `inku.plugin-calls.v1`; another answer, or a call outside [ddl], names nothing. */
internal fun phonePluginCalls(answer: JSONObject, ddl: String): List<PhonePluginCall> {
    if (answer.optString("schema") != "inku.plugin-calls.v1" || answer.has("error")) return emptyList()
    return answer.optJSONArray("calls")?.objects().orEmpty().mapNotNull { call ->
        val start = call.optInt("start_utf16", -1)
        val end = call.optInt("end_utf16", -1)
        if (start < 0 || end <= start || end > ddl.length) return@mapNotNull null
        PhonePluginCall(start until end, call.optString("status") == "resolved", call.opt("qualified_name") as? String)
    }
}

private fun JSONArray.objects(): List<JSONObject> = (0 until length()).mapNotNull(::optJSONObject)
