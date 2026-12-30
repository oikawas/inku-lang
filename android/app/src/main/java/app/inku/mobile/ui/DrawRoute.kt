package app.inku.mobile.ui

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject
import app.inku.mobile.ui.i18n.InkuStrings

enum class DrawRoute { ReadAndDraw, Stages }

internal enum class DrawFlowKind { End, Switch, Fixed }
internal data class DrawFlowStep(val label: String, val kind: DrawFlowKind)

/** The core's `draw_flow` steps (`[[id, kind], ...]`); the words come from the id. An id with no word throws. */
internal fun drawFlow(route: DrawRoute, sketch: Boolean, composition: Boolean, strings: InkuStrings): List<DrawFlowStep> {
    val reply = SavedWorkCore.call(
        JSONObject().put("action", "draw_flow")
            .put("route", if (route == DrawRoute.Stages) "stages" else "read_and_draw")
            .put("sketch", sketch).put("composition", composition),
    )
    val steps = reply.getJSONArray("steps")
    return (0 until steps.length()).map { index ->
        val step = steps.getJSONArray(index)
        val id = step.getString(0)
        val label = when (id) {
            "description" -> strings.flowDescription
            "sketch" -> strings.flowSketch
            "fill" -> strings.flowFillPlan
            "composition" -> strings.flowComposition
            "colors" -> strings.flowColors
            "write" -> strings.flowWrite
            "review" -> strings.flowReview
            "picture" -> strings.flowPicture
            else -> throw IllegalStateException("draw_flow step without a word: $id")
        }
        val kind = when (val kindId = step.getString(1)) {
            "end" -> DrawFlowKind.End
            "switch" -> DrawFlowKind.Switch
            "fixed" -> DrawFlowKind.Fixed
            else -> throw IllegalStateException("draw_flow kind without a meaning: $kindId")
        }
        DrawFlowStep(label, kind)
    }
}

/**
 * The Inku icon before a row of [descriptionDetails], by the row's name: the
 * composition record's terms, as Web `CompositionSection.svelte` draws them
 * (form, main law, laws, colours, reason, things). The other rows have none.
 */
internal fun descriptionDetailIcon(name: String, strings: InkuStrings): String? = when (name) {
    strings.compositionForm -> "label-comp-form"
    strings.compositionMainLaw -> "label-main-law"
    strings.compositionMeasure -> "label-laws"
    strings.flowColors -> "label-color-scheme"
    strings.compositionReason -> "label-reason"
    strings.compositionThings -> "label-things"
    else -> null
}

internal fun descriptionDetails(record: JSONObject, strings: InkuStrings): List<Pair<String, String>> {
    fun JSONObject.string(key: String) = optString(key).takeUnless { it.isBlank() || it == "null" }.orEmpty()
    fun arrayItems(array: org.json.JSONArray?): List<JSONObject> =
        if (array == null) emptyList() else (0 until array.length()).mapNotNull { array.optJSONObject(it) }
    val rows = mutableListOf<Pair<String, String>>()
    val reading = when (record.string("reading_state")) {
        "read" -> strings.readingRead
        "supplied" -> strings.readingSupplied
        "fallback" -> strings.readingFallback
        else -> strings.readingOff
    }
    rows += strings.readingLabel to reading
    fun review(row: JSONObject) = row.string("stage") in setOf("review_description_ddl", "review_image_ddl")
    val rounds = arrayItems(record.optJSONArray("rounds"))
    val stops = arrayItems(record.optJSONArray("stops")).filter(::review)
    rows += strings.flowReview to when {
        rounds.count(::review) > stops.count { it.string("reason") == "undrawable" } -> strings.reviewCorrected
        stops.isEmpty() -> strings.reviewAbsent
        else -> strings.reviewStopped(stops.last().string("reason"))
    }
    record.string("reading_text").takeIf(String::isNotEmpty)?.let { rows += strings.readingText to it }
    val dropped = arrayItems(record.optJSONArray("dropped_items")).map { listOf(it.string("kind"), it.string("quote"), it.string("image")).filter(String::isNotEmpty).joinToString(" · ") }.toMutableList()
    record.optJSONObject("dropped_quotes")?.let { quotes -> quotes.keys().forEach { dropped += "$it: ${quotes.optString(it)}" } }
    if (dropped.isNotEmpty()) rows += strings.readingDropped to dropped.joinToString("\n")
    rounds.forEachIndexed { index, round ->
        val stage = if (review(round)) strings.roundReviewed else strings.roundWritten
        val again = if (round.optBoolean("asked_again")) strings.roundAskedAgain else ""
        val figures = arrayItems(round.optJSONArray("figures")).joinToString(", ") { "${it.string("who")}: ${it.string("what")}" }
        rows += "${strings.roundLabel} ${index + 1}" to "$stage$again · ${strings.roundInstructions} ${round.optInt("instructions")} · ${strings.roundProblems} ${round.optInt("problems")}${if (figures.isEmpty()) "" else " · $figures"}"
    }
    record.optJSONObject("composition")?.let { composition ->
        rows += strings.flowComposition to listOf(composition.string("state"), composition.string("fallback")).filter(String::isNotEmpty).joinToString(" · ")
        composition.optJSONObject("answer")?.let { answer ->
            listOf("thesis" to strings.compositionThesis, "form" to strings.compositionForm, "main_law" to strings.compositionMainLaw, "reason" to strings.compositionReason).forEach { (key, name) -> answer.string(key).takeIf(String::isNotEmpty)?.let { rows += name to it } }
            val things = arrayItems(answer.optJSONArray("things")).map { listOf(it.string("thing"), it.string("what"), it.string("role"), it.string("kind"), it.string("quote")).filter(String::isNotEmpty).joinToString(" · ") }
            if (things.isNotEmpty()) rows += strings.compositionThings to things.joinToString("\n")
        }
        val measures = arrayItems(composition.optJSONArray("measures"))
        measures.lastOrNull()?.let { measure ->
            val results = arrayItems(measure.optJSONArray("after")).map { listOf(it.string("law"), it.string("thing"), it.string("state"), it.string("detail")).filter(String::isNotEmpty).joinToString(" · ") }
            if (results.isNotEmpty()) rows += strings.compositionMeasure to results.joinToString("\n")
        }
        composition.optJSONObject("colors")?.let { colors ->
            // 2026-12-07: the reason colors with nothing to choose are left as they are, in words.
            val fallback = colors.string("fallback").let { if (it == "nothing_to_choose") strings.colorsNothingToChoose else it }
            rows += strings.flowColors to listOf(colors.string("state"), fallback, colors.string("main_law")).filter(String::isNotEmpty).joinToString(" · ")
            val changes = arrayItems(colors.optJSONArray("changes")).map { listOf(it.string("line"), it.string("how"), it.string("before"), it.optJSONArray("after")?.toString().orEmpty()).filter(String::isNotEmpty).joinToString(" · ") }
            if (changes.isNotEmpty()) rows += strings.compositionChangedLines to changes.joinToString("\n")
        }
    }
    return rows
}
