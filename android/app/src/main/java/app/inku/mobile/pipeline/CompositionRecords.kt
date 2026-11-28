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
    /** A Score replay carries a copied authoring record; it is not this child's own execution. */
    val COPIED_KINDS: Set<String> = setOf(
        "replay", "tool_change", "ground_change", "catalog_change", "color_arrangement_change", "canvas_fit",
    )

    fun ownRecord(context: JSONObject?, derivationKind: String?): JSONObject? {
        if (derivationKind in COPIED_KINDS) return null
        return context?.optJSONObject("description_ddl")?.optJSONObject("composition")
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
