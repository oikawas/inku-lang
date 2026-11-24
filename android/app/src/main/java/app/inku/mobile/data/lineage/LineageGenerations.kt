package app.inku.mobile.data.lineage

import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONArray
import org.json.JSONObject

data class WorkLineageGenerations(val maximum: Int, val current: Int)

internal object LineageGenerations {
    data class Counts(val generations: Map<String, Int>, val maxima: Map<String, Int>)

    fun count(
        nodes: List<String>,
        edges: Collection<LineageEdgeEntity>,
        treeRoot: String? = null,
    ): Counts {
        val members = JSONArray(nodes)
        val parents = JSONArray()
        edges.forEach { edge ->
            parents.put(JSONObject().put("child", edge.childNodeId).put("parent", edge.parentNodeId))
        }
        val request = JSONObject().put("action", "generations").put("nodes", members).put("edges", parents)
        if (treeRoot != null) {
            request.put("trees", JSONArray().put(JSONObject().put("root", treeRoot).put("nodes", members)))
        }
        val reply = JSONObject(NativePipelineBridge.lineageGenerations(request.toString().encodeToByteArray()).decodeToString())
        check(reply.getString("outcome") == "ok") {
            "Core refused lineage generations: ${reply.optString("code")} (${reply.optString("reason")})"
        }
        return Counts(
            generations = reply.getJSONObject("generations").toCounts(),
            maxima = if (treeRoot == null) emptyMap() else reply.getJSONObject("max_generations").toCounts(),
        )
    }

    private fun JSONObject.toCounts(): Map<String, Int> = keys().asSequence().associateWith { getInt(it) }
}
