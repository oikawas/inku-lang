package app.inku.mobile.ui

/** Return the text between two required markers, in order. */
internal fun sourceSection(text: String, start: String, end: String): String {
    val from = text.indexOf(start)
    check(from >= 0) { "Missing start marker: $start" }
    val content = from + start.length
    val until = text.indexOf(end, content)
    check(until >= 0) { "Missing end marker after $start: $end" }
    return text.substring(content, until)
}
