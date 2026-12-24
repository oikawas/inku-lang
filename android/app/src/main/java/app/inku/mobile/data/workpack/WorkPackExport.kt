package app.inku.mobile.data.workpack

import androidx.room.withTransaction
import app.inku.mobile.BuildConfig
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.SavedContextStorage
import app.inku.mobile.data.model.canvasAspectForExport
import app.inku.mobile.pipeline.SavedWorkException
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.NativePipelineBridge
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.util.UUID
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import org.json.JSONObject

/** The size the reader takes, whole. */
internal const val WORK_PACK_LIMIT = 256L * 1024 * 1024

/** The kinds in the order a pack holds them; the header counts each, and the colophons this host has none of. */
private val WORK_PACK_KINDS = listOf("history", "lineage_node", "lineage_edge", "annotation", "refinement")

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

        val lines = WORK_PACK_KINDS.associateWith { mutableListOf<ByteArray>() }
        val emit = { kind: String, line: ByteArray -> lines.getValue(kind).add(line); Unit }
        val seenNodes = linkedSetOf<String>()
        items.forEach { work(it, seenNodes, emit) }
        edges(seenNodes, emit)

        val output = java.io.ByteArrayOutputStream()
        for (line in listOf(workPackHeader(lines.mapValues { it.value.size })) + lines.values.flatten()) {
            require(output.size().toLong() + line.size + 1 <= WORK_PACK_LIMIT)
            output.write(line); output.write('\n'.code)
        }
        output.toByteArray()
    }

    /**
     * Every work outside the trash, one in memory at a time. The caller writes
     * the spool out and closes it; null when there is no work. A work on paper
     * this app does not know refuses the whole pack, as in [many].
     */
    suspend fun all(cacheDir: File): WorkPackSpool? = spoolWorkPack(cacheDir) { emit ->
        database.withTransaction {
            val seenNodes = linkedSetOf<String>()
            for (id in database.phoneLibraryDao().listedWorkIds()) {
                val item = database.historyDao().getById(id) ?: continue
                validateWorkPackExportCanvases(listOf(item.canvasAspect))
                work(item, seenNodes, emit)
            }
            edges(seenNodes, emit)
        }
    }

    /** What the pack says of one work: itself, its node, its note and its saved context. */
    private suspend fun work(item: HistoryItemEntity, seenNodes: MutableSet<String>, emit: (String, ByteArray) -> Unit) {
        val metadata = JSONObject(item.renderMetadataJson)
        val node = item.lineageNodeId?.let { database.lineageDao().getNodeById(it) }
        val history = workPackHistory(item, node)
        emit("history", requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", history))))
        if (node != null && seenNodes.add(node.id)) {
            val record = JSONObject().put("id", node.id).put("history_id", node.historyId ?: JSONObject.NULL)
                .put("state", node.state).put("description_hash", node.descriptionHash ?: JSONObject.NULL)
                .put("render_hash", node.renderHash ?: JSONObject.NULL).put("at", node.at)
                .put("deleted_at", node.deletedAt ?: JSONObject.NULL).put("root_node_id", node.rootNodeId ?: JSONObject.NULL)
            emit("lineage_node", requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "lineage_node").put("record", record))))
        }
        database.workAnnotationDao().get(item.id)?.let { annotation ->
            val record = JSONObject()
                .put("history_id", annotation.historyId)
                .put("note", annotation.note ?: JSONObject.NULL)
                .put("for_revision", if (annotation.forRevision) 1 else 0)
            WorkPackEncoder.encode(JSONObject().put("kind", "annotation").put("record", record))?.let { emit("annotation", it) }
        }
        val link = database.sharedPipelineDao().getHistoryLink(AndroidWorkPipeline.OWNER_ID, item.id)
        if (link != null && database.sharedPipelineDao().getAuthority(AndroidWorkPipeline.OWNER_ID, link.variationId) != null) {
            val expected = JSONObject().put("digest", link.forkContextDigest).put("variation_id", link.variationId)
                .put("revision", link.revision).put("ddl_digest", link.ddlDigest).put("ddl", item.normalizedDdl)
            val work = JSONObject().put("id", item.id).put("catalog_mode", item.catalogMode ?: JSONObject.NULL)
                .put("draw_route", item.drawRoute ?: JSONObject.NULL).put("ui_lang", metadata.opt("ui_lang") ?: JSONObject.NULL)
            val reply = exportSavedRefinement(database.openHelper.readableDatabase, link, expected, work)
            if (reply.optString("outcome") == "ok") {
                WorkPackEncoder.encode(JSONObject().put("kind", "refinement").put("record", reply.getJSONObject("record")))
                    ?.let { emit("refinement", it) }
            } else require(reply.optString("outcome") == "omit") { "Unable to export saved context" }
        }
    }

    /** The edges between the works of the pack. */
    private suspend fun edges(nodes: Set<String>, emit: (String, ByteArray) -> Unit) {
        if (nodes.size <= 1) return
        val seenEdges = linkedSetOf<String>()
        // Under SQLite's variable limit.
        nodes.chunked(500).forEach { chunk ->
            database.lineageDao().getEdgesByChildIds(chunk).forEach { edge ->
                if (edge.parentNodeId in nodes && edge.childNodeId in nodes && seenEdges.add(edge.id)) {
                    val record = JSONObject()
                        .put("id", edge.id)
                        .put("parent_node_id", edge.parentNodeId)
                        .put("child_node_id", edge.childNodeId)
                        .put("derivation_kind", edge.derivationKind)
                        .put("metadata_json", edge.metadataJson)
                        .put("at", edge.at)
                    emit("lineage_edge", requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "lineage_edge").put("record", record))))
                }
            }
        }
    }
}

internal fun workPackHeader(counted: Map<String, Int>): ByteArray {
    val counts = JSONObject()
    WORK_PACK_KINDS.forEach { counts.put(it, counted[it] ?: 0) }
    counts.put("colophon", 0)
    val producer = JSONObject().put("host", "android").put("app_version", BuildConfig.VERSION_NAME)
        .put("build", BuildConfig.BUILD_NUMBER).put("schema_version", InkuDatabase.SCHEMA_VERSION)
    return requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "header").put("counts", counts)
        .put("producer", producer).put("exported_at", System.currentTimeMillis())))
}

/** The works do not fit in one pack: nothing was written. */
internal class WorkPackTooLarge : IOException("The works exceed the size of one work pack")

/**
 * A pack's lines in the cache until their number is known, which the first line
 * says. [close] deletes them; it is safe to call again.
 */
internal class WorkPackSpool(cacheDir: File, private val limit: Long = WORK_PACK_LIMIT) : Closeable {
    private val directory = File(cacheDir, "$SPOOL_PREFIX${UUID.randomUUID()}").also { check(it.mkdirs()) { "no room for the work pack" } }
    private val counts = linkedMapOf<String, Int>()
    private val files = WORK_PACK_KINDS.associateWith { File(directory, it) }
    private val outputs = mutableMapOf<String, OutputStream>()
    private var header = ByteArray(0)
    private var size = 0L

    val works: Int get() = counts["history"] ?: 0

    fun add(kind: String, line: ByteArray) {
        grow(line)
        val output = outputs.getOrPut(kind) { files.getValue(kind).outputStream().buffered() }
        output.write(line); output.write('\n'.code)
        counts[kind] = (counts[kind] ?: 0) + 1
    }

    /** No line comes after this. */
    fun finish() {
        closeOutputs()
        header = workPackHeader(counts).also(::grow)
    }

    /** [proceed] throws to stop between two pieces. */
    fun writeTo(output: OutputStream, proceed: () -> Unit = {}) {
        output.write(header); output.write('\n'.code)
        val piece = ByteArray(64 * 1024)
        files.values.filter(File::exists).forEach { file ->
            file.inputStream().use { input ->
                while (true) {
                    proceed()
                    val read = input.read(piece)
                    if (read < 0) break
                    output.write(piece, 0, read)
                }
            }
        }
    }

    override fun close() {
        try { closeOutputs() } finally { directory.deleteRecursively() }
    }

    private fun closeOutputs() {
        val open = outputs.values.toList()
        outputs.clear()
        open.forEach(OutputStream::close)
    }

    private fun grow(line: ByteArray) {
        size += line.size + 1
        if (size > limit) throw WorkPackTooLarge()
    }

    companion object {
        const val SPOOL_PREFIX = "inku-export-"
    }
}

/** Null when [rows] gave no work. The lines are deleted unless they are returned. */
internal suspend fun spoolWorkPack(cacheDir: File, limit: Long = WORK_PACK_LIMIT,
    rows: suspend (emit: (String, ByteArray) -> Unit) -> Unit): WorkPackSpool? {
    // Left by a process that died in the middle; one export runs at a time.
    cacheDir.listFiles { file -> file.name.startsWith(WorkPackSpool.SPOOL_PREFIX) }?.forEach(File::deleteRecursively)
    val spool = WorkPackSpool(cacheDir, limit)
    var kept = false
    try {
        rows(spool::add)
        spool.finish()
        currentCoroutineContext().ensureActive()
        kept = spool.works > 0
        return spool.takeIf { kept }
    } finally {
        if (!kept) spool.close()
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
