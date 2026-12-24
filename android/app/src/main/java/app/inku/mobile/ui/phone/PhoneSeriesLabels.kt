package app.inku.mobile.ui.phone

import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.PhoneSeriesStrings
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneSeriesStrings
import app.inku.mobile.ui.refinement.placeSlotLabel
import org.json.JSONObject

/** A catalog and an arrangement are both the colors here (Swift `PhoneSeriesView.name`). */
internal fun phoneSeriesKind(kind: String?): String? = if (kind == "color_arrangement_change") "catalog_change" else kind

/** The second line of a tile: the tool, the model, the new words or what the composition went to (Swift `PhoneSeriesView.detail`). */
internal fun phoneSeriesDetail(
    work: PhoneSeriesWork,
    title: PhoneTileTitle,
    modelName: (String) -> String,
    names: PhoneCompositionNames,
    strings: InkuStrings,
    texts: PhoneSeriesStrings,
): String? {
    val metadata = runCatching { JSONObject(work.derivationMetadataJson.orEmpty()) }.getOrDefault(JSONObject())
    val english = strings.code == "en"
    return when (work.derivationKind) {
        "tool_change" -> phoneToolNames(metadata, english)
        "description_edit" -> title.text
        "model_comparison", "placement_change" -> work.item.stage1Model?.takeIf(String::isNotBlank)?.let(modelName)
        "layout_change" -> {
            val place = metadata.optJSONObject("place") ?: return null
            val to = place.text("at") ?: return null
            val from = place.text("at_from")?.let { placeSlotLabel(it, english) } ?: texts.offPlaces
            place.text("title")?.let { "$it: $from → ${placeSlotLabel(to, english)}" }
        }
        "composition_form_change" -> {
            fun change(term: String, from: String?, to: String?) = if (from == null || to == null) null else "$term: $from → $to"
            metadata.text("thesis_to")?.let { change(strings.compositionThesis, metadata.text("thesis_from")?.let(::head) ?: "—", head(it)) }
                ?: change(strings.compositionMainLaw, metadata.text("main_law_from")?.let { names.law(it) ?: it }, metadata.text("main_law_to")?.let { names.law(it) ?: it })
                ?: change(strings.compositionForm, metadata.text("form_from")?.let { names.form(it) ?: it }, metadata.text("form_to")?.let { names.form(it) ?: it })
        }
        else -> null
    }
}

private fun JSONObject.text(key: String): String? = (opt(key) as? String)?.trim()?.takeIf(String::isNotEmpty)

private const val HEAD = 14

private fun head(text: String): String =
    if (text.codePointCount(0, text.length) <= HEAD) text else text.substring(0, text.offsetByCodePoints(0, HEAD)) + "…"

/** The tools a `tool_change` gave, in the order of the sentences; a retired one has no name here. */
internal fun phoneToolNames(metadata: JSONObject, english: Boolean): String? {
    val tools = metadata.optJSONObject("tools") ?: return null
    val touches = SaijikiGenerated.CATEGORIES.first { it.key == "tezawari" }
    return tools.keys().asSequence().sortedBy { it.toIntOrNull() ?: 0 }.mapNotNull { key ->
        val index = touches.wordsEn.indexOfFirst { toolValue(it) == tools.opt(key) }
        (if (english) touches.wordsEn else touches.wordsJa).getOrNull(index)
    }.distinct().joinToString(phoneSeriesStrings(if (english) UiLanguage.En else UiLanguage.Ja).listSeparator).takeIf(String::isNotEmpty)
}

/** The Score's name of a touch, which the generated saijiki leaves out; `PhoneSeriesLabelsTest` holds it to the core's. */
private fun toolValue(word: String): String = if (word == "digital") "computer" else word.replace(' ', '_')
