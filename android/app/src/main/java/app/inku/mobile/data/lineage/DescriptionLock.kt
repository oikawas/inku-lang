package app.inku.mobile.data.lineage

import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONArray
import org.json.JSONObject

/** On the edge of the nearest work left below a deleted one: whether it was held, where the lineage no longer tells it. */
internal const val DESCRIPTION_LOCKED_KEY = "description_locked"

private fun keptHold(metadataJson: String): Boolean? = metadataJson.takeIf { "\"$DESCRIPTION_LOCKED_KEY\"" in it }
    ?.let { runCatching { JSONObject(it) }.getOrNull() }?.opt(DESCRIPTION_LOCKED_KEY) as? Boolean

/** The things moved by hand that made an edge's child (the server's `moves_by_hand`), or null when it was not made so. */
internal fun movesByHand(derivationKind: String, metadataJson: String): JSONArray? {
    if (derivationKind != "layout_change" || "\"moves\"" !in metadataJson) return null
    return runCatching { JSONObject(metadataJson) }.getOrNull()?.optJSONArray("moves")?.takeIf { moves ->
        (0 until moves.length()).any { index -> moves.optJSONObject(index)?.let { it.has("dx") && it.has("dy") } == true }
    }
}

/** Reads the available ancestry and asks core to decide which descriptions are held. */
object DescriptionLock {
    data class Node(val id: String, val historyId: String?)
    data class Edge(val parentNodeId: String, val childNodeId: String, val derivationKind: String, val metadataJson: String = "{}")
    data class HistoryDdl(val historyId: String, val ddl: String?, val ddlSourceOrigin: String?, val metadata: String? = null)
    data class HistoryLink(val ownerId: String, val historyId: String, val variationId: String, val context: ByteArray? = null)
    data class Authority(val ownerId: String, val variationId: String, val authority: String)

    interface Store {
        fun nodesOfHistories(historyIds: Collection<String>): List<Node>
        fun nodesByIds(nodeIds: Collection<String>): List<Node>
        fun edgesOfChildren(childNodeIds: Collection<String>): List<Edge>
        fun ddlOfHistories(historyIds: Collection<String>): List<HistoryDdl>
        fun historyLinks(historyIds: Collection<String>): List<HistoryLink>
        fun authorities(variationIds: Collection<String>): List<Authority>
    }

    fun lockedHistoryIds(store: Store, historyIds: Iterable<String>): Set<String> {
        val starts = historyIds.filter { it.isNotEmpty() }.distinct()
        if (starts.isEmpty()) return emptySet()
        val nodes = store.nodesOfHistories(starts).associateByTo(linkedMapOf()) { it.id }
        val edges = mutableMapOf<String, Edge>()
        var frontier = nodes.keys.toSet()
        val visited = mutableSetOf<String>()
        var complete = true
        while (frontier.isNotEmpty()) {
            visited.addAll(frontier)
            val batch = store.edgesOfChildren(frontier)
            batch.forEach { edges[it.childNodeId] = it }
            val parents = batch.map { it.parentNodeId }.filterNot { it in visited }.toSet()
            val found = if (parents.isEmpty()) emptyList() else store.nodesByIds(parents)
            found.forEach { nodes[it.id] = it }
            if (found.size < parents.size) complete = false
            frontier = found.map { it.id }.filterNot { it in visited }.toSet()
        }
        val histories = (starts + nodes.values.mapNotNull { it.historyId }).distinct()
        val ddls = store.ddlOfHistories(histories).associateBy { it.historyId }
        val links = store.historyLinks(histories).associateBy { it.historyId }
        val authorities = store.authorities(links.values.map { it.variationId }).associateBy { it.ownerId to it.variationId }
        fun facts(historyId: String?): JSONObject {
            val result = JSONObject()
            val id = historyId ?: return result
            val history = ddls[id]
            val link = links[id]
            val authority = link?.let { authorities[it.ownerId to it.variationId]?.authority }
            val context = link?.context?.let { runCatching { JSONObject(it.decodeToString()) }.getOrNull() }
            val metadata = history?.metadata?.let { runCatching { JSONObject(it) }.getOrNull() }
            result.put("history_id", id).put("ddl", history?.ddl ?: JSONObject.NULL)
                .put("ddl_source_origin", history?.ddlSourceOrigin ?: JSONObject.NULL)
                .put("variation_authority", authority ?: JSONObject.NULL)
                .put("image_ddl", context?.optJSONObject("image_ddl") != null || metadata?.optJSONObject("image_ddl") != null)
            return result
        }
        val startNodes = nodes.values.associateBy { it.historyId }
        val startRows = JSONArray()
        starts.forEach { id ->
            val start = facts(id).put("node_id", startNodes[id]?.id ?: JSONObject.NULL)
            start.remove("ddl")
            start.remove("ddl_source_origin")
            startRows.put(start)
        }
        val nodeRows = JSONArray()
        nodes.values.forEach { node ->
            val row = facts(node.historyId).put("node_id", node.id)
            var edge = edges[node.id]
            // What a permanent deletion kept is read while the edge's parent is deleted.
            val kept = edge?.takeIf { nodes[it.parentNodeId]?.historyId == null }?.let { keptHold(it.metadataJson) }
            if (kept == false) {
                // Not held when its parent was deleted: nothing of its own or above it says otherwise.
                row.put("variation_authority", JSONObject.NULL).put("image_ddl", false)
                edge = null
            } else if (kept == true || edge?.let { movesByHand(it.derivationKind, it.metadataJson) } != null) {
                row.put("variation_authority", "ddl_authoritative")
            }
            nodeRows.put(row.put("parent_node_id", edge?.parentNodeId ?: JSONObject.NULL)
                .put("derivation_kind", edge?.derivationKind ?: JSONObject.NULL))
        }
        val request = JSONObject().put("action", "description_lock").put("starts", startRows).put("nodes", nodeRows).put("complete", complete)
        val answer = JSONObject(NativePipelineBridge.compositionRules(request.toString().encodeToByteArray()).decodeToString())
        check(answer.getString("outcome") == "ok") { "description_lock_failed" }
        val locked = answer.getJSONObject("result").getJSONObject("locked")
        return starts.filterTo(mutableSetOf()) { locked.opt(it) == true }
    }

    fun nodeIsLocked(store: Store, nodeId: String): Boolean {
        val historyId = store.nodesByIds(listOf(nodeId)).firstOrNull()?.historyId ?: return false
        return historyId in lockedHistoryIds(store, listOf(historyId))
    }
}
