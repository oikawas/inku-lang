package app.inku.mobile.pipeline

import org.json.JSONArray
import org.json.JSONObject

/**
 * A saved work's composition record as the Swift host reads it
 * (`CompositionRecords.swift`, `compositionRecord`, `compositionWorkBoxes`,
 * `compositionPlace`): its own record, else the one the core's `walk` finds
 * it inheriting, the kind of the edge it was made by, and the configuration it
 * was saved with.
 */
data class WorkCompositionRecord(
    /** The work's own `description_ddl.composition`, unless its edge copies one. */
    val own: JSONObject?,
    /** The `description_ddl.composition` of the ancestor the walk names, when there is no own record. */
    val inheritedRecord: JSONObject?,
    /** The kind of the edge the work was made by. */
    val derivationKind: String?,
    /** The pipeline configuration the work was saved with, when its context keeps one. */
    val savedConfig: JSONObject?,
) {
    /** The record the core's `place` reads: the own one, else the inherited one. */
    val source: JSONObject? get() = own ?: inheritedRecord

    /** `{"owners", "things"}` from [source], as `compositionPlace` builds it, or null. */
    fun placeComposition(): JSONObject? {
        val record = source ?: return null
        val owners = record.optJSONArray("things") ?: return null
        val things = record.optJSONObject("answer")?.optJSONArray("things") ?: return null
        return JSONObject().put("owners", owners).put("things", things)
    }

    companion object {
        val NONE = WorkCompositionRecord(null, null, null, null)
    }
}

object CompositionRecords {
    fun ownRecord(context: JSONObject?, derivationKind: String?): JSONObject? =
        ownComposition(context?.optJSONObject("description_ddl")?.optJSONObject("composition"), derivationKind)

    /** [ownRecord] from the saved context's `description_ddl.composition` already read out. */
    fun ownComposition(composition: JSONObject?, derivationKind: String?): JSONObject? {
        if (app.inku.mobile.data.model.DerivationKindRegistry.copiesComposition(derivationKind)) return null
        return composition
    }

    /**
     * `InkuRepository.compositionRecordOf` for many works at once, from facts
     * read in bulk: [works] are the works asked for, [histories] every work on
     * their lineages by id (the asked ones included), [nodes] the lineage nodes
     * by id and [edges] the edge into each node by child node id. The walk is
     * the same: storage facts from each work up to its root, the core's `walk`
     * deciding what is inherited, and the inherited record read from the
     * ancestor the walk names. A work whose walk the core refuses shows no
     * inherited record rather than failing the others. [WorkCompositionRecord.savedConfig]
     * is not read here.
     */
    fun recordsOf(
        works: Collection<app.inku.mobile.data.db.CompositionHistoryFacts>,
        histories: Map<String, app.inku.mobile.data.db.CompositionHistoryFacts>,
        nodes: Map<String, app.inku.mobile.data.db.LineageNodeEntity>,
        edges: Map<String, app.inku.mobile.data.db.LineageEdgeEntity>,
        binding: (ByteArray) -> ByteArray,
    ): Map<String, WorkCompositionRecord> {
        // savedContextOf reads nothing for a work in the trash.
        fun compositionOf(historyId: String?): JSONObject? = historyId?.let(histories::get)
            ?.takeUnless { it.trashed }?.compositionJson?.let { runCatching { JSONObject(it) }.getOrNull() }
        return works.associate { work ->
            val start = work.lineageNodeId
                ?: return@associate work.id to WorkCompositionRecord(ownComposition(compositionOf(work.id), null), null, null, null)
            val chain = JSONArray()
            val seen = mutableSetOf<String>()
            var own: JSONObject? = null
            var ownKind: String? = null
            var nodeId: String? = start
            while (nodeId != null && seen.add(nodeId)) {
                val node = nodes[nodeId] ?: break
                val edge = edges[nodeId]
                val linked = node.historyId?.let(histories::get)
                val record = ownComposition(compositionOf(node.historyId), edge?.derivationKind)
                if (nodeId == start) {
                    own = record
                    ownKind = edge?.derivationKind
                }
                chain.put(
                    walkNode(
                        nodeId = nodeId,
                        historyId = node.historyId,
                        at = node.at,
                        state = node.state,
                        readable = linked != null && !linked.trashed && node.state == "active",
                        parentNodeId = edge?.parentNodeId,
                        derivationKind = edge?.derivationKind,
                        ddl = linked?.normalizedDdl,
                        composition = record,
                        metadata = edge?.let { runCatching { JSONObject(it.metadataJson) }.getOrNull() } ?: JSONObject(),
                    ),
                )
                nodeId = edge?.parentNodeId
            }
            val inheritedFrom = runCatching { inheritedHistoryId(binding, start, chain) }.getOrNull()
            work.id to WorkCompositionRecord(own, compositionOf(inheritedFrom), ownKind, null)
        }
    }

    /** One node of the core's `walk`, with the fields `composition_rules.rs` `Node` reads. */
    fun walkNode(
        nodeId: String,
        historyId: String?,
        at: Long,
        state: String,
        readable: Boolean,
        parentNodeId: String?,
        derivationKind: String?,
        ddl: String?,
        composition: JSONObject?,
        metadata: JSONObject,
    ): JSONObject = JSONObject()
        .put("node_id", nodeId)
        .put("history_id", historyId ?: JSONObject.NULL)
        .put("at", at)
        .put("state", state)
        .put("readable", readable)
        .put("edge_readable", true)
        .put("parent_node_id", parentNodeId ?: JSONObject.NULL)
        .put("derivation_kind", derivationKind ?: JSONObject.NULL)
        .put("ddl", ddl ?: JSONObject.NULL)
        .put("composition", composition ?: JSONObject.NULL)
        .put("metadata", metadata)

    /** The core's `chunk_moves` action `place`, with the inputs `compositionPlace` sends. */
    fun placeRequest(
        config: JSONObject,
        ddl: String,
        record: WorkCompositionRecord,
        chunk: String,
        at: String,
        score: JSONObject,
    ): JSONObject = JSONObject()
        .put("action", "place")
        .put("config", config)
        .put("ddl", ddl)
        .put("composition", record.placeComposition() ?: JSONObject.NULL)
        .put("chunk", chunk)
        .put("at", at)
        .put("derivation_kind", record.derivationKind ?: JSONObject.NULL)
        .put("score", score)

    /** The history the core's `walk` says [start] inherits its composition from, or null. */
    fun inheritedHistoryId(binding: (ByteArray) -> ByteArray, start: String, nodes: JSONArray): String? {
        val request = JSONObject().put("action", "walk").put("start", start).put("nodes", nodes)
        val answer = JSONObject(binding(request.toString().encodeToByteArray()).toString(Charsets.UTF_8))
        if (answer.optString("outcome") != "ok") {
            throw PipelineHostException(answer.optString("reason").ifBlank { "composition_walk_failed" })
        }
        val inherited = answer.optJSONObject("result")?.optJSONObject("composition_inherited") ?: return null
        return inherited.optString("history_id").takeIf { it.isNotBlank() && it != "null" }
    }
}
