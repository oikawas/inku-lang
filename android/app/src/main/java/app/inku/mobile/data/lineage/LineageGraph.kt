package app.inku.mobile.data.lineage

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.data.db.LineageNodeEntity
import org.json.JSONException
import org.json.JSONObject
import org.json.JSONArray
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.pipeline.PositionNotation

/**
 * One work in the graph.
 *
 * Split in two rather than given nullable fields, because the server does not
 * emit `description_hash` / `render_hash` / `history` for a tombstone at all --
 * the keys are absent, not null (`db.py:1137-1142`). A single class with three
 * nullable properties would say "present and empty", which is a different
 * statement; here a tombstone has no such member to read.
 */
sealed interface LineageGraphNode {
    val id: String
    val state: String
    val at: Long
    val deletedAt: Long?
    val childCount: Int

    /** A node the server describes in full. */
    data class Work(
        override val id: String,
        override val state: String,
        override val at: Long,
        override val deletedAt: Long?,
        override val childCount: Int,
        val descriptionHash: String?,
        val renderHash: String?,
        /** Absent when no history row answers to the node's `history_id`. */
        val history: LineageGraphHistory?,
    ) : LineageGraphNode

    /** A deleted node: the five keys `db.py:1130-1136` writes, and no more. */
    data class Tombstone(
        override val id: String,
        override val state: String,
        override val at: Long,
        override val deletedAt: Long?,
        override val childCount: Int,
    ) : LineageGraphNode
}

/**
 * The history row a node stands for.
 *
 * The generation sits here rather than on the node because that is where the
 * server puts it (`payload["history"]["lineage_generation"]`, `db.py:1141`): a
 * node with no history row carries no generation either. Nullable for the same
 * reason the server's `generations.get(node.id)` can be `None`.
 */
data class LineageGraphHistory(
    val item: HistoryItemEntity,
    val lineageGeneration: Int?,
    val placement: PositionNotation? = null,
)

/** One derivation. `db.py:956` (`_lineage_edge_to_dict`). */
data class LineageGraphEdge(
    val id: String,
    val parentNodeId: String,
    val childNodeId: String,
    val derivationKind: String,
    val metadata: JSONObject,
    val at: Long,
)

/**
 * What `db.get_lineage` returns, plus the two clamped arguments.
 *
 * The effective values are carried because the clamps cannot be seen in the
 * graph itself: `descendant_depth` -1 and 0 produce the same edges, and
 * `node_limit` 0 and 1 produce the same JSON, so a port that dropped the
 * clamping would still match every expectation. They are the only way an
 * acceptance test can look at the clamp rather than at its shadow.
 */
data class LineageGraphResult(
    val focusNodeId: String,
    val nodes: List<LineageGraphNode>,
    val edges: List<LineageGraphEdge>,
    val effectiveDescendantDepth: Int,
    val effectiveNodeLimit: Int,
    val truncated: Boolean = false,
)

/**
 * Builds the lineage graph around one work. Core selects the window; Android
 * attaches its stored node metadata and counts children over the full graph.
 */
object LineageGraph {

    /** `db.py:1069` -- the signature's own defaults. */
    const val DEFAULT_DESCENDANT_DEPTH = 2
    const val DEFAULT_NODE_LIMIT = 200

    private const val MAX_DESCENDANT_DEPTH = 200
    private const val MAX_NODE_LIMIT = 200

    /** `db.py:1070` -- `max(0, min(descendant_depth, 200))`. */
    fun effectiveDescendantDepth(requested: Int): Int =
        maxOf(0, minOf(requested, MAX_DESCENDANT_DEPTH))

    /** `db.py:1071` -- `max(1, min(node_limit, 200))`. */
    fun effectiveNodeLimit(requested: Int): Int =
        maxOf(1, minOf(requested, MAX_NODE_LIMIT))

    /**
     * @param nodes every `lineage_nodes` row the graph may draw on. Ancestors
     *   are climbed and child counts are taken over what is handed in, so a
     *   caller that pre-filters changes the answer.
     * @param edges likewise for `lineage_edges`. Child counts use the full list;
     *   generation JNI receives selected edges plus their ancestor paths.
     * @param histories the history rows by `history_id`.
     * @return null when the focus node is not among [nodes], which is the
     *   server's `if focus is None: return None` (`db.py:1078`).
     */
    fun build(
        focusNodeId: String,
        nodes: List<LineageNodeEntity>,
        edges: List<LineageEdgeEntity>,
        histories: Map<String, HistoryItemEntity> = emptyMap(),
        descendantDepth: Int = DEFAULT_DESCENDANT_DEPTH,
        nodeLimit: Int = DEFAULT_NODE_LIMIT,
        pathOnly: Boolean = false,
        placements: Map<String, PositionNotation> = emptyMap(),
    ): LineageGraphResult? {
        val nodeById = nodes.associateBy { it.id }
        val focus = nodeById[focusNodeId] ?: return null
        val edgeByChild = edges.associateBy { it.childNodeId }
        val edgeById = edges.associateBy { it.id }
        val wireEdges = JSONArray()
        edges.forEach { wireEdges.put(JSONObject().put("id", it.id).put("parent", it.parentNodeId).put("child", it.childNodeId)) }
        val window = SavedWorkCore.call(JSONObject().put("action", "lineage_window").put("focus", focus.id)
            .put("edges", wireEdges).put("descendant_depth", descendantDepth).put("node_limit", nodeLimit).put("path_only", pathOnly))
        val ids = window.getJSONArray("nodes")
        val selectedIds = (0 until ids.length()).map { ids.getString(it) }.toSet()
        val selectedNodes = (0 until ids.length()).mapNotNull { nodeById[ids.getString(it)] }
        val selectedWireEdges = window.getJSONArray("edges")
        val selectedEdges = (0 until selectedWireEdges.length()).map { edgeById.getValue(selectedWireEdges.getJSONObject(it).getString("id")) }

        // db.py:1119-1127 -- counted over every edge, not over the selected
        // ones: a node the limit truncated still reports all of its children.
        val childCounts = edges.groupingBy { it.parentNodeId }.eachCount()
        // Pass the window and only its missing ancestor paths to core, which
        // remains responsible for the absolute generation rule.
        val generationEdges = generationEdgesForWindow(selectedIds, selectedEdges, edgeByChild)
        val generations = LineageGenerations.count(selectedNodes.map { it.id }, generationEdges).generations

        val payloads = selectedNodes.map { node ->
            val childCount = childCounts[node.id] ?: 0
            if (node.state == "tombstone") {
                LineageGraphNode.Tombstone(
                    id = node.id,
                    state = node.state,
                    at = node.at,
                    deletedAt = node.deletedAt,
                    childCount = childCount,
                )
            } else {
                LineageGraphNode.Work(
                    id = node.id,
                    state = node.state,
                    at = node.at,
                    deletedAt = node.deletedAt,
                    childCount = childCount,
                    descriptionHash = node.descriptionHash,
                    renderHash = node.renderHash,
                    history = histories[node.historyId ?: ""]?.let {
                        LineageGraphHistory(item = it, lineageGeneration = generations[node.id], placement = placements[it.id])
                    },
                )
            }
        }

        // db.py:1145-1149 -- both sorted by `(at, id)`. The second key only ever
        // decides between rows saved in the same millisecond, which is why it is
        // easy to drop and hard to notice.
        return LineageGraphResult(
            focusNodeId = focus.id,
            nodes = if (pathOnly) payloads else payloads.sortedWith(compareBy({ it.at }, { it.id })),
            edges = selectedEdges
                .sortedWith(compareBy({ it.at }, { it.id }))
                .map { toGraphEdge(it) },
            effectiveDescendantDepth = window.getInt("descendant_depth"),
            effectiveNodeLimit = window.getInt("node_limit"),
            truncated = window.getBoolean("truncated"),
        )
    }

    /**
     * `_lineage_edge_to_dict` (`db.py:956`): unparsable metadata becomes an
     * empty object, and so does metadata that parsed into anything other than an
     * object -- a stored array is not passed through.
     */
    private fun toGraphEdge(edge: LineageEdgeEntity): LineageGraphEdge = LineageGraphEdge(
        id = edge.id,
        parentNodeId = edge.parentNodeId,
        childNodeId = edge.childNodeId,
        derivationKind = edge.derivationKind,
        metadata = try {
            // `row.metadata_json or "{}"`: an empty string is falsy in Python.
            JSONObject(edge.metadataJson.ifEmpty { "{}" })
        } catch (invalid: JSONException) {
            JSONObject()
        },
        at = edge.at,
    )
}

internal fun generationEdgesForWindow(
    selectedIds: Set<String>,
    selectedEdges: List<LineageEdgeEntity>,
    edgeByChild: Map<String, LineageEdgeEntity>,
): Collection<LineageEdgeEntity> {
    val needed = selectedEdges.associateByTo(linkedMapOf()) { it.id }
    val windowChildren = selectedEdges.mapTo(mutableSetOf()) { it.childNodeId }
    for (root in selectedIds - windowChildren) {
        var cursor = root
        val visited = mutableSetOf<String>()
        while (visited.add(cursor)) {
            val edge = edgeByChild[cursor] ?: break
            if (needed.putIfAbsent(edge.id, edge) != null) break
            cursor = edge.parentNodeId
        }
    }
    return needed.values
}
