package app.inku.mobile.data.workpack

import androidx.room.withTransaction
import androidx.sqlite.db.SupportSQLiteDatabase
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.data.db.LineageNodeEntity
import app.inku.mobile.data.db.PipelineHistoryLinkEntity
import app.inku.mobile.data.db.VariationAuthorityEntity
import app.inku.mobile.data.db.WorkAnnotationEntity
import app.inku.mobile.data.db.SavedContextStorage
import app.inku.mobile.data.db.insert
import app.inku.mobile.data.db.normalizeAnnotationNote
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.i18n.InkuFailure
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

internal class WorkPackImport(private val database: InkuDatabase) {
    suspend fun preview(pack: WorkPack): JSONObject {
        validateWorkPackCanvases(pack)
        return pack.planFor(database.openHelper.writableDatabase)
    }

    suspend fun apply(pack: WorkPack): List<HistoryItemEntity> = database.withTransaction {
        validateWorkPackCanvases(pack)
        applyWorkPack(pack, pack.planFor(database.openHelper.writableDatabase), object : WorkPackSink {
            override suspend fun discardStaleLinks(historyIds: List<String>) =
                SavedContextStorage.deleteHistoryLinks(database.openHelper.writableDatabase, historyIds)
            override suspend fun history(item: HistoryItemEntity) = database.historyDao().insert(item)
            override suspend fun authority(item: VariationAuthorityEntity) = database.sharedPipelineDao().insertAuthority(item)
            override suspend fun link(item: PipelineHistoryLinkEntity) {
                val answer = SavedContextStorage.compact(item.forkContextBytes.decodeToString())
                database.sharedPipelineDao().insertHistoryLink(SavedContextStorage.storageLink(item, answer))
                SavedContextStorage.writeBodies(database.openHelper.writableDatabase, item.ownerId, item.historyId, answer.getJSONArray("bodies"))
            }
            override suspend fun node(item: LineageNodeEntity) = database.lineageDao().insertNode(item)
            override suspend fun edge(item: LineageEdgeEntity) = database.lineageDao().insertEdge(item)
            override suspend fun edgeMetadata(parentNodeId: String, childNodeId: String, metadataJson: String) =
                restoreEdgeMetadata(database.openHelper.writableDatabase, parentNodeId, childNodeId, metadataJson)
            override suspend fun annotation(item: WorkAnnotationEntity) = database.workAnnotationDao().upsert(item)
        })
    }
}

/** Check all history records, including those the plan would skip. */
internal fun validateWorkPackCanvases(pack: WorkPack) {
    for (index in 0 until pack.entries.length()) {
        val entry = pack.entries.getJSONObject(index)
        if (entry.getString("kind") != "history") continue
        val row = pack.row("history", entry.getString("key"))
        try {
            CanvasAspects.normalize(row.text("render_canvas_aspect"))
        } catch (error: IllegalArgumentException) {
            if (error.message != "unknown_canvas_format") throw error
            throw InkuFailure("unknown_canvas_format") { it.historyWorkPackInvalidCanvas }
        }
    }
}

internal interface WorkPackSink {
    /** Drops what a permanent deletion on an older build left of these works' saved contexts. */
    suspend fun discardStaleLinks(historyIds: List<String>) {}
    suspend fun history(item: HistoryItemEntity)
    suspend fun authority(item: VariationAuthorityEntity)
    suspend fun link(item: PipelineHistoryLinkEntity)
    suspend fun node(item: LineageNodeEntity)
    suspend fun edge(item: LineageEdgeEntity)
    suspend fun edgeMetadata(parentNodeId: String, childNodeId: String, metadataJson: String) {}
    suspend fun annotation(item: WorkAnnotationEntity) {}
}

internal suspend fun applyWorkPack(pack: WorkPack, plan: JSONObject, sink: WorkPackSink): List<HistoryItemEntity> {
        val saved = mutableListOf<HistoryItemEntity>()
        val works = plan.getJSONArray("works")
        val refinements = plan.getJSONArray("refinements").strings().toSet()
        // No work the plan accepts has a stored row, so a link kept under its ID is a leftover
        // of a permanent deletion; written over, it would fail the whole import on its key.
        sink.discardStaleLinks(works.strings())
        for (id in works.strings()) {
            val row = pack.row("history", id)
            val refinement = if (id in refinements) pack.row("refinement", id) else null
            val imported = SavedWorkCore.call(JSONObject().put("action", "import_work").put("history", row)
                .put("refinement", refinement ?: JSONObject.NULL).put("variation_id", UUID.randomUUID().toString())
                .put("render_defaults", JSONObject().put("canvas_height", 1000).put("clip", clipPolicy())))
            require(imported.optString("context_skipped") != "edition_not_migrated") { "saijiki_migration_required" }
            val fields = imported.getJSONObject("history")
            val metadata = JSONObject()
            // A transported marker takes precedence, including an already consumed U.
            (row.optJSONObject("migration_placement") ?: imported.optJSONObject("migration_placement"))
                ?.let { metadata.put("migration_placement", it) }
            for (key in listOf("render_engine_id", "render_engine_version", "render_color_catalog_id", "render_color_catalog_name",
                "render_color_catalog_sub", "render_color_profile", "render_color_map", "render_canvas_aspect_id", "render_canvas_aspect_ratio",
                // The device and build that drew the work, kept as the pack has them;
                // never this device's own (2026-12-07).
                "render_platform", "render_build_number")) {
                if (row.has(key) && !row.isNull(key)) {
                    val value = row.get(key)
                    metadata.put(key, if (key in setOf("render_color_profile", "render_color_map") && value is String) JSONObject(value) else value)
                }
            }
            fields.optJSONObject("image_provenance")?.let { metadata.put("input_provenance", it) }
            fields.optJSONObject("image_ddl")?.let { metadata.put("image_ddl", it) }
            fields.text("ui_lang")?.let { metadata.put("ui_lang", it) }
            val hash = row.text("render_hash")
            val item = HistoryItemEntity(
                id = id, createdAt = row.getLong("at"), updatedAt = row.getLong("at"), originalInput = row.getString("input"),
                normalizedDdl = fields.text("ddl") ?: row.text("ddl"), ddlSourceOrigin = row.text("ddl_source_origin"),
                scoreJson = row.getString("score"), displaySvg = row.getString("svg"),
                stage1Model = row.text("stage1_model"), stage2Model = row.text("stage2_model"),
                renderMetadataJson = metadata.toString(), renderHash = hash, renderHashShort = hash?.takeLast(4)?.uppercase().orEmpty(),
                colorCatalogId = row.text("catalog_id"), catalogMode = fields.text("catalog_mode"),
                canvasAspect = row.text("render_canvas_aspect"), starred = row.boolean("starred") ?: false,
                trashed = row.boolean("trashed") ?: false, elapsedMs = row.long("elapsed_ms"), tokenMetadataJson = null,
                lineageNodeId = row.text("lineage_node_id"), renderSeed = row.text("render_seed"),
                compositionSeed = row.text("composition_seed"), interpretationSeed = row.text("interpretation_seed"),
                variationAmplitude = row.text("variation_amplitude"), variationSeed = row.text("variation_seed"),
                seedText = row.text("seed_text"), instructionLangRequested = row.text("instruction_lang_requested"),
                instructionLangResolved = row.text("instruction_lang_resolved"), sourceText = row.text("source_text"),
                sketchText = row.text("sketch_text"), sketchGrain = row.text("sketch_grain"), sketchState = row.text("sketch_state"),
                renderWild = row.boolean("render_wild"), drawRoute = fields.text("draw_route"),
                sketchRequested = fields.boolean("sketch_requested"), compositionRequested = fields.boolean("composition_requested"),
                // Carried as the pack has it; the core does not derive it (P9).
                koteiRequested = row.boolean("kotei_requested"),
            )
            sink.history(item)
            val context = imported.optJSONObject("context")
            val variation = imported.optJSONObject("variation")
            if (context != null && variation != null) {
                sink.authority(VariationAuthorityEntity(
                    ownerId = AndroidWorkPipeline.OWNER_ID, variationId = variation.getString("variation_id"),
                    protocolVersion = variation.getString("protocol_version"), revision = variation.getString("revision"),
                    origin = variation.getString("origin"), authority = variation.getString("authority"),
                    source = variation.getString("source"), documentJson = variation.getString("document_json"),
                    ddlDigest = variation.getString("ddl_digest"), authorityDigest = variation.getString("authority_digest"),
                    description = item.sourceText ?: item.originalInput, derivationKind = "new",
                    parentLegacyHistoryId = null, parentVariationId = null, updatedAt = System.currentTimeMillis(),
                ))
                sink.link(PipelineHistoryLinkEntity(
                    ownerId = AndroidWorkPipeline.OWNER_ID, historyId = id, variationId = context.getString("variation_id"),
                    revision = context.getString("revision"), ddlDigest = context.getString("ddl_digest"),
                    forkContextBytes = context.getString("bytes").encodeToByteArray(), forkContextDigest = context.getString("digest"),
                ))
            }
            saved.add(item)
        }
        val roots = plan.getJSONObject("node_roots")
        // A tombstone the core brings back is among them; insertNode replaces it whole with
        // the pack's live row (state, work, hashes, no deleted_at) under its stored root.
        for (id in roots.keys()) {
            val row = pack.row("lineage_node", id)
            sink.node(LineageNodeEntity(id = id, historyId = row.text("history_id"),
                state = row.getString("state"), descriptionHash = row.text("description_hash"), renderHash = row.text("render_hash"),
                at = row.getLong("at"), deletedAt = row.long("deleted_at"), rootNodeId = roots.getString(id)))
        }
        for (id in plan.getJSONArray("edges").strings()) {
            val row = pack.row("lineage_edge", id)
            sink.edge(LineageEdgeEntity(id, row.getString("parent_node_id"), row.getString("child_node_id"),
                row.getString("derivation_kind"), row.getString("metadata_json"), row.getLong("at")))
        }
        // The permanent deletion emptied the metadata of the stored edges touching the node;
        // the lineage itself stays as stored.
        plan.optJSONArray("restored_edges")?.strings()?.forEach { id ->
            val row = pack.row("lineage_edge", id)
            sink.edgeMetadata(row.getString("parent_node_id"), row.getString("child_node_id"), row.getString("metadata_json"))
        }
        plan.optJSONArray("annotations")?.strings()?.forEach { id ->
            val row = pack.row("annotation", id)
            val note = normalizeAnnotationNote(row.text("note"))
            val forRevision = row.boolean("for_revision") ?: false
            if (note != null || forRevision) {
                sink.annotation(
                    WorkAnnotationEntity(
                        historyId = id,
                        note = note,
                        forRevision = forRevision,
                        updatedAt = System.currentTimeMillis(),
                    ),
                )
            }
        }
        return saved
}

internal fun restoreEdgeMetadata(db: SupportSQLiteDatabase, parentNodeId: String, childNodeId: String, metadataJson: String) =
    db.execSQL("UPDATE lineage_edges SET metadata_json = ? WHERE parent_node_id = ? AND child_node_id = ?",
        arrayOf(metadataJson, parentNodeId, childNodeId))

internal fun clipPolicy() = JSONObject().put("tolerance_pixels", 0.1).put("max_nodes", "50000")
    .put("max_path_elements", "200000").put("max_flattened_points", "200000")
    .put("max_work", "10000000").put("max_output_vertices", "200000")

internal fun JSONArray.strings(): List<String> = (0 until length()).map(::getString)
internal fun JSONObject.text(name: String): String? = opt(name)?.takeUnless { it == JSONObject.NULL }?.toString()
internal fun JSONObject.long(name: String): Long? = text(name)?.toLongOrNull()
internal fun JSONObject.boolean(name: String): Boolean? = when (text(name)) {
    "true", "1" -> true
    "false", "0" -> false
    else -> null
}
