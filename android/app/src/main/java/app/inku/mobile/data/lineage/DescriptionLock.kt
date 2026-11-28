package app.inku.mobile.data.lineage

import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONArray
import org.json.JSONObject

/** Reads the available ancestry and asks core to decide which descriptions are held. */
object DescriptionLock {
    data class Node(val id: String, val historyId: String?)
    data class Edge(val parentNodeId: String, val childNodeId: String, val derivationKind: String)
    data class HistoryDdl(val historyId: String, val ddl: String?, val ddlSourceOrigin: String?, val metadata: String? = null)
    data class HistoryLink(val ownerId: String, val historyId: String, val variationId: String, val context: ByteArray? = null)
    data class Authority(val ownerId: String, val variationId: String, val authority: String)

    interface Store {
        suspend fun nodesOfHistories(historyIds: Collection<String>): List<Node>
        suspend fun nodesByIds(nodeIds: Collection<String>): List<Node>
        suspend fun edgesOfChildren(childNodeIds: Collection<String>): List<Edge>
        suspend fun ddlOfHistories(historyIds: Collection<String>): List<HistoryDdl>
        suspend fun historyLinks(historyIds: Collection<String>): List<HistoryLink>
        suspend fun authorities(variationIds: Collection<String>): List<Authority>
    }

    suspend fun lockedHistoryIds(store: Store, historyIds: Iterable<String>): Set<String> {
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
            val edge = edges[node.id]
            nodeRows.put(facts(node.historyId).put("node_id", node.id)
                .put("parent_node_id", edge?.parentNodeId ?: JSONObject.NULL)
                .put("derivation_kind", edge?.derivationKind ?: JSONObject.NULL))
        }
        val request = JSONObject().put("action", "description_lock").put("starts", startRows).put("nodes", nodeRows).put("complete", complete)
        val answer = JSONObject(NativePipelineBridge.compositionRules(request.toString().encodeToByteArray()).decodeToString())
        check(answer.getString("outcome") == "ok") { "description_lock_failed" }
        val locked = answer.getJSONObject("result").getJSONObject("locked")
        return starts.filterTo(mutableSetOf()) { locked.opt(it) == true }
    }

    suspend fun nodeIsLocked(store: Store, nodeId: String): Boolean {
        val historyId = store.nodesByIds(listOf(nodeId)).firstOrNull()?.historyId ?: return false
        return historyId in lockedHistoryIds(store, listOf(historyId))
    }
}
