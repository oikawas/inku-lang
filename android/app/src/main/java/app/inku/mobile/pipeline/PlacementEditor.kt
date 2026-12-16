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
    val hasWords = kind != "angle" && row.optString("words").isNotBlank()
    val badges = if (kind == "angle") emptyList() else
        listOfNotNull(state.takeIf { hasWords && it in setOf("words_changed", "unplaced", "numbers_changed") }) +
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

/** Never synthesize a partial record while the saved context is still loading. */
internal fun PlacementEditor?.moveNumbers(source: String, index: Int, opened: String): JSONObject? {
    if (this == null || this.source != source || !input.has("config")) return null
    return rewrite("move", index, opened = opened)
}

internal class PlacementDrags {
    private var index: Int? = null
    private var expected: String? = null
    private var opened = ""

    fun move(editor: PlacementEditor, target: Int, drag: List<Float>): JSONObject {
        if (index != target || expected != editor.source) opened = editor.source
        val result = editor.rewrite("move", target, drag, opened)
        index = target
        expected = result.getString("source")
        return result
    }
}

internal data class PlacementSubmission(
    val source: String,
    val record: String?,
    val indices: List<Int>? = null,
    val pending: Int = 0,
)
