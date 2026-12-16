package app.inku.mobile.pipeline

import org.json.JSONArray
import org.json.JSONObject

internal data class PlacementMark(val row: JSONObject) {
    val index = row.getInt("index")
    val kind = row.getString("kind")
    val quoted = row.getBoolean("quoted")
    val start = row.getJSONObject("span").getInt("utf16_start")
    val end = row.getJSONObject("span").getInt("utf16_end")
    val label = row.optString("label")
    val state = row.getString("state")
    val flags = row.getJSONArray("flags").let { flags -> List(flags.length()) { flags.getString(it) } }
    val badges = if (kind == "angle") emptyList() else
        listOfNotNull(state.takeIf { quoted && it in setOf("words_changed", "unplaced", "numbers_changed") }) +
            flags.filter { it in setOf("law_fitted", "off_law", "reference_moved") }
}

internal class PlacementEditor(
    val input: JSONObject,
    private val binding: SharedPipelineBinding = NativePipelineBridge,
) {
    val source = input.getString("source")
    val answer = JSONObject(binding.placementStates(input.toString().encodeToByteArray()).decodeToString())
    init { require(answer.optString("schema") == "inku.placement-states.v1") }
    val pending = answer.getInt("pending")
    val marks = answer.getJSONArray("placements").let { rows ->
        List(rows.length()) { PlacementMark(rows.getJSONObject(it)) }
    }
    val record get() = input.optJSONObject("placement_record")?.toString()

    fun rewrite(operation: String, index: Int?, drag: List<Float>? = null, opened: String = source): JSONObject {
        val request = JSONObject(input.toString()).put("operation", operation).put("index", index)
        if (operation == "move" && marks.any { it.index == index && it.kind == "range" }) {
            request.put("opened_source", opened)
        }
        if (drag != null) request.put("drag", JSONArray(drag))
        val out = JSONObject(binding.placementRewrite(request.toString().encodeToByteArray()).decodeToString())
        require(out.optString("schema") == "inku.placement-rewrite.v1")
        return out
    }
}

internal data class PlacementSubmission(
    val source: String,
    val record: String?,
    val indices: List<Int>? = null,
    val pending: Int = 0,
)
