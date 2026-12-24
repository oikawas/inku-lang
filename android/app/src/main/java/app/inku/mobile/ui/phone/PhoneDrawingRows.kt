package app.inku.mobile.ui.phone

import app.inku.mobile.ui.finishedText
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.PhoneDrawingStrings
import app.inku.mobile.ui.stageName
import org.json.JSONObject

/** One row of what the drawing has read and written. */
internal data class PhoneDrawingRow(
    val id: String,
    val text: String,
    /** Seconds from the start; only the headings have one. */
    val seconds: Int? = null,
    /** The line of the instructions, from 1. */
    val line: Int? = null,
    /** From before the review: it may still change. */
    val provisional: Boolean = false,
)

/** The core's names for a composition's record; one it does not know is left out. */
internal class PhoneCompositionNames(namesJson: String, private val language: String) {
    private val tables = runCatching { JSONObject(namesJson) }.getOrDefault(JSONObject())

    fun form(id: String) = name("forms", "id", id)
    fun law(code: String) = name("laws", "code", code)
    fun colorLaw(code: String) = name("color_laws", "code", code)
    fun role(id: String) = name("roles", "id", id)
    fun place(id: String) = name("places", "id", id)

    private fun name(table: String, key: String, id: String): String? {
        val rows = tables.optJSONArray(table) ?: return null
        return (0 until rows.length()).firstNotNullOfOrNull { index ->
            rows.optJSONObject(index)?.takeIf { it.optString(key) == id }?.optJSONObject("name")?.optString(language)?.takeIf(String::isNotEmpty)
        }
    }
}

internal fun phoneDrawingRows(state: PhoneDrawingState, s: InkuStrings, texts: PhoneDrawingStrings, names: PhoneCompositionNames): List<PhoneDrawingRow> = buildList {
    val started = state.startedAt ?: 0
    fun at(time: Long?): Int? = time?.let { ((it - started) / 1_000).toInt().coerceAtLeast(0) }
    add(PhoneDrawingRow("description", if (state.photo != null) texts.photoReceived else texts.wordsReceived, seconds = 0))
    val material = state.material
    val answer = material?.answer
    state.progress?.finished.orEmpty().forEachIndexed { index, item ->
        val stage = stageName(item.action, s)
        // A stage without a name of its own is the host's work, not the drawing's.
        if (stage == item.action) return@forEachIndexed
        val key = "stage-$index"
        add(PhoneDrawingRow(key, if (item.outcome == "answered") stage else finishedText(item, s).takeIf { item.outcome in setOf("fallback", "retried") } ?: stage,
            seconds = at(state.milestones.getOrNull(index))))
        val details = when (item.action) {
            "generate_sketch" -> listOf(material?.sketch)
            "generate_normalized_ddl" -> listOf(material?.layerCount?.let(texts.layers), material?.support)
            "read_description" -> listOf(material?.sketch, material?.droppedCount?.takeIf { it > 0 }?.let(texts.droppedWords))
            "compose_description", "read_composition", "choose_laws" -> {
                val law = answer?.text("main_law") ?: item.facts.text("main_law")
                listOf(
                    answer?.text("thesis"),
                    listOfNotNull(answer?.text("form")?.let { names.form(it) ?: it }, law?.let(names::law)).joinToString(" · "),
                    (things(answer, names) + material?.targetLines.orEmpty() + listOfNotNull(answer?.text("reason"))).joinToString("\n"),
                )
            }
            "choose_colors" -> listOf(item.facts.text("main_law")?.let(names::colorLaw), material?.ground?.let(texts.groundNames::get)?.let(texts.ground))
            else -> emptyList()
        }
        details.filterNot(String?::isNullOrEmpty).take(3).forEachIndexed { offset, text -> add(PhoneDrawingRow("$key-$offset", text.orEmpty())) }
        if (item.action == "write_description_ddl" || item.action == "write_image_ddl") {
            material?.beforeReview?.split('\n')?.take(3)?.forEachIndexed { offset, text ->
                add(PhoneDrawingRow("$key-ddl-$offset", text, provisional = true))
            }
        }
    }
    material?.instructions?.let { source ->
        add(PhoneDrawingRow("instructions", texts.sceneInstructions, seconds = at(state.instructionsAt)))
        source.split('\n').forEachIndexed { index, text -> add(PhoneDrawingRow("line-${index + 1}", text, line = index + 1)) }
    }
    material?.instructionCount?.let { add(PhoneDrawingRow("score", texts.scoreReady(it), seconds = at(state.scoreAt))) }
}

private fun things(answer: JSONObject?, names: PhoneCompositionNames): List<String> {
    val rows = answer?.optJSONArray("things") ?: return emptyList()
    return (0 until rows.length()).mapNotNull(rows::optJSONObject).map { thing ->
        listOfNotNull(thing.opt("thing")?.takeIf { it is Number }?.toString(), thing.text("what"), thing.text("role")?.let { names.role(it) ?: it }, thing.text("quote"))
            .joinToString(" · ")
    }
}

private fun JSONObject.text(name: String): String? = (opt(name) as? String)?.takeIf(String::isNotEmpty)
