package app.inku.mobile.data.workpack

import androidx.room.withTransaction
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.SavedContextStorage
import app.inku.mobile.data.model.canvasAspectForExport
import app.inku.mobile.pipeline.SavedWorkException
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONObject

internal class WorkPackExport(private val database: InkuDatabase) {
    suspend fun one(id: String): ByteArray = many(listOf(id))

    suspend fun many(ids: Collection<String>): ByteArray = database.withTransaction {
        val uniqueIds = ids.distinct()
        require(uniqueIds.isNotEmpty()) { "No works selected" }
        val items = uniqueIds.mapNotNull { id ->
            database.historyDao().getById(id)?.takeUnless { it.trashed }
        }
        require(items.isNotEmpty()) { "Work is unavailable" }
        validateWorkPackExportCanvases(items.map { it.canvasAspect })

        val historyLines = mutableListOf<ByteArray>()
        val nodeLines = mutableListOf<ByteArray>()
        val edgeLines = mutableListOf<ByteArray>()
        val annotationLines = mutableListOf<ByteArray>()
        val refinementLines = mutableListOf<ByteArray>()
        val seenNodes = linkedSetOf<String>()

        for (item in items) {
            val metadata = JSONObject(item.renderMetadataJson)
            val node = item.lineageNodeId?.let { database.lineageDao().getNodeById(it) }
            val history = workPackHistory(item, node)
            historyLines.add(requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", history))))
            if (node != null && seenNodes.add(node.id)) {
                val record = JSONObject().put("id", node.id).put("history_id", node.historyId ?: JSONObject.NULL)
                    .put("state", node.state).put("description_hash", node.descriptionHash ?: JSONObject.NULL)
                    .put("render_hash", node.renderHash ?: JSONObject.NULL).put("at", node.at)
                    .put("deleted_at", node.deletedAt ?: JSONObject.NULL).put("root_node_id", node.rootNodeId ?: JSONObject.NULL)
                nodeLines.add(requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "lineage_node").put("record", record))))
            }
            database.workAnnotationDao().get(item.id)?.let { annotation ->
                val record = JSONObject()
                    .put("history_id", annotation.historyId)
                    .put("note", annotation.note ?: JSONObject.NULL)
                    .put("for_revision", if (annotation.forRevision) 1 else 0)
                val line = WorkPackEncoder.encode(JSONObject().put("kind", "annotation").put("record", record))
                if (line != null) annotationLines.add(line)
            }
            val link = database.sharedPipelineDao().getHistoryLink(AndroidWorkPipeline.OWNER_ID, item.id)
            if (link != null && database.sharedPipelineDao().getAuthority(AndroidWorkPipeline.OWNER_ID, link.variationId) != null) {
                val expected = JSONObject().put("digest", link.forkContextDigest).put("variation_id", link.variationId)
                    .put("revision", link.revision).put("ddl_digest", link.ddlDigest).put("ddl", item.normalizedDdl)
                val work = JSONObject().put("id", item.id).put("catalog_mode", item.catalogMode ?: JSONObject.NULL)
                    .put("draw_route", item.drawRoute ?: JSONObject.NULL).put("ui_lang", metadata.opt("ui_lang") ?: JSONObject.NULL)
                val reply = exportSavedRefinement(database.openHelper.readableDatabase, link, expected, work)
                if (reply.optString("outcome") == "ok") {
                    val line = WorkPackEncoder.encode(JSONObject().put("kind", "refinement").put("record", reply.getJSONObject("record")))
                    if (line != null) refinementLines.add(line)
                } else require(reply.optString("outcome") == "omit") { "Unable to export saved context" }
            }
        }

        if (seenNodes.size > 1) {
            val candidateEdges = database.lineageDao().getEdgesByChildIds(seenNodes)
            val seenEdges = linkedSetOf<String>()
            candidateEdges.forEach { edge ->
                if (edge.parentNodeId in seenNodes && edge.childNodeId in seenNodes && seenEdges.add(edge.id)) {
                    val record = JSONObject()
                        .put("id", edge.id)
                        .put("parent_node_id", edge.parentNodeId)
                        .put("child_node_id", edge.childNodeId)
                        .put("derivation_kind", edge.derivationKind)
                        .put("metadata_json", edge.metadataJson)
                        .put("at", edge.at)
                    edgeLines.add(requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "lineage_edge").put("record", record))))
                }
            }
        }

        val counts = JSONObject()
            .put("history", historyLines.size)
            .put("lineage_node", nodeLines.size)
            .put("lineage_edge", edgeLines.size)
            .put("annotation", annotationLines.size)
            .put("colophon", 0)
            .put("refinement", refinementLines.size)
        val producer = JSONObject().put("host", "android").put("app_version", BuildConfig.VERSION_NAME)
            .put("build", BuildConfig.BUILD_NUMBER).put("schema_version", InkuDatabase.SCHEMA_VERSION)
        val header = requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "header").put("counts", counts)
            .put("producer", producer).put("exported_at", System.currentTimeMillis())))
        val output = java.io.ByteArrayOutputStream()
        for (line in listOf(header) + historyLines + nodeLines + edgeLines + annotationLines + refinementLines) {
            require(output.size().toLong() + line.size + 1 <= 256L * 1024 * 1024)
            output.write(line); output.write('\n'.code)
        }
        output.toByteArray()
    }
}

/** Reject the whole selection before constructing any output if a work has unknown paper. */
internal fun validateWorkPackExportCanvases(aspects: Collection<String?>) {
    aspects.forEach(::canvasAspectForExport)
}

internal fun exportSavedRefinement(db: androidx.sqlite.db.SupportSQLiteDatabase,
    link: app.inku.mobile.data.db.PipelineHistoryLinkEntity, expected: JSONObject, work: JSONObject): JSONObject {
    val readable = try {
        SavedContextStorage.read(db, link, expected)
    } catch (error: SavedWorkException) {
        if (error.code == "definition_missing" || error.code == "definition_mismatch") throw error
        return JSONObject().put("outcome", "omit")
    }
    val request = JSONObject().put("action", "export_refinement")
        .put("bytes", SavedContextStorage.usableBytes(readable, link)).put("history", work)
    return JSONObject(NativePipelineBridge.savedWork(request.toString().encodeToByteArray()).decodeToString())
}

internal fun workPackHistory(item: app.inku.mobile.data.db.HistoryItemEntity, node: app.inku.mobile.data.db.LineageNodeEntity?): JSONObject {
    val metadata = JSONObject(item.renderMetadataJson)
    val history = JSONObject()
    fun put(name: String, value: Any?) {
        history.put(name, if (value is Boolean) if (value) 1 else 0 else value ?: JSONObject.NULL)
    }
    put("id", item.id); put("at", item.createdAt); put("input", item.originalInput)
    put("source_text", item.sourceText); put("ddl", item.normalizedDdl); put("ddl_source_origin", item.ddlSourceOrigin)
    put("score", item.scoreJson); put("svg", item.displaySvg); put("elapsed_ms", item.elapsedMs)
    put("stage1_model", item.stage1Model); put("stage2_model", item.stage2Model); put("catalog_id", item.colorCatalogId)
    for (key in listOf("render_engine_id", "render_engine_version", "render_color_catalog_id", "render_color_catalog_name",
        "render_color_catalog_sub", "render_color_profile", "render_color_map", "render_canvas_aspect_id", "render_canvas_aspect_ratio")) {
        val value = metadata.opt(key)
        put(key, if (value is JSONObject) value.toString() else value)
    }
    put("render_canvas_aspect", item.canvasAspect); put("render_seed", item.renderSeed); put("render_wild", item.renderWild)
    put("composition_seed", item.compositionSeed); put("interpretation_seed", item.interpretationSeed)
    put("variation_amplitude", item.variationAmplitude); put("variation_seed", item.variationSeed); put("seed_text", item.seedText)
    put("instruction_lang_requested", item.instructionLangRequested); put("instruction_lang_resolved", item.instructionLangResolved)
    put("sketch_text", item.sketchText); put("sketch_grain", item.sketchGrain); put("sketch_state", item.sketchState)
    put("render_hash", item.renderHash); put("starred", item.starred); put("trashed", item.trashed)
    put("history_visibility", if (node?.state == "lineage_only") "lineage_only" else "normal"); put("lineage_node_id", item.lineageNodeId)
    put("draw_route", item.drawRoute); put("sketch_requested", item.sketchRequested)
    put("composition_requested", item.compositionRequested); put("catalog_mode", item.catalogMode)
    // Written only when recorded, as the Server writes it (P9): a pack of works
    // without the record keeps its bytes.
    item.koteiRequested?.let { put("kotei_requested", it) }
    // The device and build that drew the work (2026-12-07): written only when
    // recorded, never as null or "", so a pack of older works keeps its bytes.
    for (key in listOf("render_platform", "render_build_number")) {
        (metadata.opt(key) as? String)?.takeIf { it.isNotEmpty() }?.let { put(key, it) }
    }
    metadata.optJSONObject("migration_placement")?.let { put("migration_placement", it) }
    put("description_hash", node?.descriptionHash)
    return history
}
