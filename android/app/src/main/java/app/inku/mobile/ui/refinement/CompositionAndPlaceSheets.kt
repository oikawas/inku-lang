package app.inku.mobile.ui.refinement

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import org.json.JSONObject

data class CompositionChoice(
    val id: String?,
    val labelJa: String,
    val labelEn: String,
)

/** "Auto" plus the core's forms (`composition_names` forms[].name.ja/en), in the core's order. */
internal fun compositionFormChoices(namesJson: String): List<CompositionChoice> {
    val auto = CompositionChoice(null, "おまかせ", "Auto")
    val forms = runCatching { JSONObject(namesJson).getJSONArray("forms") }.getOrNull() ?: return listOf(auto)
    return listOf(auto) + (0 until forms.length()).mapNotNull { index ->
        val form = forms.optJSONObject(index) ?: return@mapNotNull null
        val name = form.optJSONObject("name") ?: return@mapNotNull null
        val id = form.optString("id").takeIf(String::isNotEmpty) ?: return@mapNotNull null
        CompositionChoice(id, name.optString("ja"), name.optString("en"))
    }
}

internal val COMPOSITION_MAIN_LAW_CHOICES: List<CompositionChoice> = listOf(
    CompositionChoice(null, "おまかせ", "Auto"),
    CompositionChoice("B1", "B1 黄金分割", "B1 Golden section"),
    CompositionChoice("B2", "B2 三分割", "B2 Rule of thirds"),
    CompositionChoice("B3", "B3 対角線", "B3 Diagonal"),
    CompositionChoice("B4", "B4 水平垂直", "B4 Grid axes"),
    CompositionChoice("B5", "B5 対称", "B5 Symmetry"),
    CompositionChoice("B6", "B6 放射", "B6 Radial"),
    CompositionChoice("B8", "B8 疎密", "B8 Density contrast"),
    CompositionChoice("B10", "B10 孤立と群れ", "B10 Stray & flock"),
)

data class PlaceUnitView(
    val title: String,
    val at: String?,
    val places: Map<String, String>,
)

data class PlaceBoxesView(
    val units: List<PlaceUnitView>,
    val freeLines: Boolean,
    val error: String? = null,
)

internal fun parsePlaceBoxesResponse(rawJson: String): PlaceBoxesView {
    val obj = runCatching { JSONObject(rawJson) }.getOrNull()
        ?: return PlaceBoxesView(emptyList(), false, "Invalid response")
    if (obj.optString("outcome") != "ok") {
        val reason = obj.optString("detail").ifBlank { obj.optString("reason").ifBlank { obj.optString("error", "unavailable") } }
        return PlaceBoxesView(emptyList(), false, reason)
    }
    val arr = obj.optJSONArray("units")
    val units = if (arr == null) emptyList() else (0 until arr.length()).mapNotNull { i ->
        val u = arr.optJSONObject(i) ?: return@mapNotNull null
        val title = u.optString("title").takeIf { it.isNotBlank() } ?: return@mapNotNull null
        val at = u.optString("at").takeIf { it.isNotBlank() && it != "null" }
        val placesObj = u.optJSONObject("places")
        val places = buildMap {
            if (placesObj != null) {
                placesObj.keys().forEach { k -> put(k, placesObj.optString(k)) }
            }
        }
        PlaceUnitView(title = title, at = at, places = places)
    }
    return PlaceBoxesView(units = units, freeLines = obj.optBoolean("free_lines", false))
}

internal fun placeSlotPoint(slotId: String): Pair<Float, Float> = when (slotId) {
    "golden_ul" -> 0.382f to 0.382f
    "golden_ur" -> 0.618f to 0.382f
    "golden_ll" -> 0.382f to 0.618f
    "golden_lr" -> 0.618f to 0.618f
    "third_top" -> 0.5f to (1f / 3f)
    "third_bottom" -> 0.5f to (2f / 3f)
    "third_left" -> (1f / 3f) to 0.5f
    "third_right" -> (2f / 3f) to 0.5f
    else -> 0.5f to 0.5f
}

internal fun placeSlotLabel(slotId: String, isEn: Boolean): String = when (slotId) {
    "golden_ul" -> if (isEn) "Golden upper-left" else "黄金分割・左上"
    "golden_ur" -> if (isEn) "Golden upper-right" else "黄金分割・右上"
    "golden_ll" -> if (isEn) "Golden lower-left" else "黄金分割・左下"
    "golden_lr" -> if (isEn) "Golden lower-right" else "黄金分割・右下"
    "third_top" -> if (isEn) "Upper third" else "三分割・上"
    "third_bottom" -> if (isEn) "Lower third" else "三分割・下"
    "third_left" -> if (isEn) "Left third" else "三分割・左"
    "third_right" -> if (isEn) "Right third" else "三分割・右"
    "center" -> if (isEn) "Center" else "中心"
    else -> slotId
}
