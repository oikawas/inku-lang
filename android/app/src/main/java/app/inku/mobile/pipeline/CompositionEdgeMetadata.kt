package app.inku.mobile.pipeline

import org.json.JSONObject

/**
 * The metadata a `layout_change` or `composition_form_change` edge records,
 * written by the core's composition rules (`composition_rules_json`, action
 * `metadata`), asked as the Server's `save_composition_form` and the Swift
 * host's `compositionMetadataForSaving` ask it.
 *
 * Android saves the edge with the drawing, so the candidate facts are those of
 * a drawing about to be made from [parentNodeId]; the core's checks that still
 * mean something here are the parent's presence, its description lock and the
 * shape of what the author chose.
 */
object CompositionEdgeMetadata {
    const val COMPOSITION_FORM_CHANGE = "composition_form_change"

    /**
     * @param settings what the author chose: `composition_form`,
     *   `composition_main_law`, or `derivation_metadata.place`.
     * @param parentAnswer the parent's own composition answer
     *   (`description_ddl.composition.answer`), or null when it has none.
     */
    fun request(
        derivationKind: String,
        settings: JSONObject,
        parentNodeId: String,
        parentAnswer: JSONObject?,
        historyFound: Boolean,
        descriptionLocked: Boolean,
    ): JSONObject = JSONObject()
        .put("action", "metadata")
        .put("derivation_kind", derivationKind)
        .put(
            "settings",
            JSONObject(settings.toString())
                .put("save_history", false)
                .put("derivation_kind", derivationKind)
                .put("lineage_parent_node_id", parentNodeId),
        )
        .put("parent_answer", parentAnswer ?: JSONObject())
        .put("fork_kind", if (derivationKind == "layout_change") "variation_ddl_fork" else JSONObject.NULL)
        .put(
            "candidate",
            JSONObject()
                .put("ready", true)
                .put("parent_matches", true)
                .put("history_found", historyFound)
                .put("description_locked", descriptionLocked)
                .put("requested_parent_node_id", parentNodeId),
        )

    /** The core's answer as the edge's metadata, or the core's reason thrown. */
    fun metadataOf(answer: JSONObject): Map<String, Any?> {
        val metadata = answer.optJSONObject("result")?.optJSONObject("metadata")
        if (answer.optString("outcome") != "ok" || metadata == null) {
            throw PipelineHostException(answer.optString("reason").ifBlank { "invalid_candidate" })
        }
        return metadata.keys().asSequence().associateWith { metadata.get(it) }
    }

    fun ask(binding: (ByteArray) -> ByteArray, request: JSONObject): Map<String, Any?> =
        metadataOf(JSONObject(binding(request.toString().encodeToByteArray()).toString(Charsets.UTF_8)))
}
