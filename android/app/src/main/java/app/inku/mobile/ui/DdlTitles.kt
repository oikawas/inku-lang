package app.inku.mobile.ui

import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject

// DDL title lines are read from the shared core's `ddl_title_lines` through JNI; their positions come from `editor_text_spans`.

/** Where each title line stands in `text`, without its line break (the core's `editor_text_spans` UTF-16 offsets). */
internal fun ddlTitleLineSpans(text: String): List<IntRange> = runCatching {
    val titles = SavedWorkCore.call(JSONObject().put("action", "editor_text_spans").put("text", text)).getJSONArray("titles")
    (0 until titles.length()).map { index ->
        val title = titles.getJSONObject(index)
        title.getInt("start_utf16") until title.getInt("end_utf16")
    }
}.getOrDefault(emptyList())

/** `text` without its title lines. */
internal fun withoutDdlTitleLines(text: String): String =
    runCatching { NativePipelineBridge.withoutDdlTitleLines(text) }.getOrDefault(text)

/** One coloured vocabulary word in a DDL view: `token` indexes the word list. */
internal data class DdlKeywordSpan(val token: Int, val start: Int, val end: Int)

/** Every place a vocabulary word is coloured in `text`, in list order, the
 *  first word to reach a character keeping it, and none inside a title line. */
internal fun ddlKeywordSpans(text: String, words: List<String>, projected: Boolean = false): List<DdlKeywordSpan> {
    if (text.isBlank()) return emptyList()
    val occupied = BooleanArray(text.length)
    ddlTitleLineSpans(text).forEach { span -> for (i in span) occupied[i] = true }
    if (!projected) locations(text)?.marks?.filter { it.quoted }?.forEach { mark ->
        val wordsSpan = mark.row.getJSONObject("words_span")
        occupied.fill(true, wordsSpan.getInt("utf16_start"), wordsSpan.getInt("utf16_end"))
    }
    val spans = mutableListOf<DdlKeywordSpan>()
    words.forEachIndexed { index, word ->
        if (word.isBlank()) return@forEachIndexed
        var start = text.indexOf(word)
        while (start >= 0) {
            val end = start + word.length
            if ((start until end).none { occupied[it] }) {
                spans += DdlKeywordSpan(index, start, end)
                for (i in start until end) occupied[i] = true
            }
            start = text.indexOf(word, end)
        }
    }
    return spans
}
